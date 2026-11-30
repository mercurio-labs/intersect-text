"""Run the date policy regression against a locally paired Model and Text."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


FIXTURE = Path(__file__).resolve().parent
TEXT = FIXTURE.parents[2]


def replay(work, model, target):
    text = work / "text"
    crate = Path("crates/intersect-text")
    shutil.copytree(TEXT / crate, text / crate)
    (text / "fixtures").symlink_to(TEXT / "fixtures", target_is_directory=True)
    workspace = (TEXT / "Cargo.toml").read_text(encoding="utf-8")
    (text / "Cargo.toml").write_text("".join(
        '"members" = ["crates/intersect-text"]\n' if line.startswith('"members" = ') else line
        for line in workspace.splitlines(keepends=True)
    ), encoding="utf-8")
    subprocess.run(["git", "apply", str(FIXTURE / "native-v82-date-policy.patch")], cwd=text, check=True)

    def quote(path):
        return json.dumps(str(path))

    manifest = work / "Cargo.toml"
    model_crate = quote(model / "crates/intersect-model")
    manifest.write_text(f"""[package]
name = "date-policy-replay"
version = "0.0.0"
edition = "2024"
[lib]
crate-type = ["rlib", "cdylib"]
[dependencies]
intersect-text = {{ path = {quote(text / crate)} }}
intersect-model = {{ path = {model_crate} }}
serde_json = "1"
[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {model_crate} }}
intersect-build-support = {{ path = {quote(model / "crates/intersect-build-support")} }}
""", encoding="utf-8")
    src = work / "src"
    src.mkdir()
    (src / "lib.rs").write_text(f"""
#[path = {quote(FIXTURE / "date_policy_replay.rs")}]
mod replay;
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn verify_date_policy() -> u32 {{ replay::verify() }}
""", encoding="utf-8")
    (src / "main.rs").write_text(
        'fn main() { println!("{}", date_policy_replay::verify_date_policy()); }\n',
        encoding="utf-8",
    )
    cargo = ["--offline", "--release", "--manifest-path", str(manifest), "--target-dir", str(target)]
    native = subprocess.check_output(["cargo", "run", *cargo], text=True).strip()
    assert native == "32", native
    subprocess.run([
        "cargo", "rustc", *cargo, "--lib", "--target", "wasm32-unknown-unknown", "--",
        "-C", "link-arg=-zstack-size=33554432",
    ], check=True)
    module = target / "wasm32-unknown-unknown/release/date_policy_replay.wasm"
    subprocess.run(["node", "--input-type=module", "-e", """
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[1]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const {exports} = new WebAssembly.Instance(module);
assert.equal(exports.verify_date_policy(), Number(process.argv[2]));
""", str(module), native], check=True)
    print(f"Verified {native} date conversions on native Rust and zero-import WASM.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="intersect-date-policy-") as directory:
        work = Path(directory)
        replay(work, args.model.resolve(), (args.target_dir or work / "target").resolve())
