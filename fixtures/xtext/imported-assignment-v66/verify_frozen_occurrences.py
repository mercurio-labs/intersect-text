"""Replay pinned Xtext reference occurrences through the paired frozen loader."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib


FIXTURE = Path(__file__).resolve().parent
TEXT = FIXTURE.parents[2]
RUST = """
#[path = %s]
mod fixture;

pub fn verify() { fixture::verify(); }

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn replay() { verify(); }
"""
NODE = """
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
new WebAssembly.Instance(module).exports.replay();
"""


def replay(model, target):
    workspace = tomllib.loads((TEXT / "Cargo.toml").read_text(encoding="utf-8"))
    version = workspace["workspace"]["package"]["version"]
    rust_version = workspace["workspace"]["package"]["rust-version"]
    toolchain = tomllib.loads((TEXT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    with tempfile.TemporaryDirectory(prefix="intersect-frozen-reference-occurrences-") as directory:
        scratch = Path(directory).resolve()
        crate = Path("crates/intersect-load")
        shutil.copytree(TEXT / crate, scratch / crate)
        subprocess.run(["git", "apply", str(FIXTURE / "frozen-reference-occurrences.patch")],
                       cwd=scratch, check=True)
        quote = json.dumps
        model_crate = quote(str(model / "crates/intersect-model"))
        text_crate = quote(str(TEXT / "crates/intersect-text"))
        manifest = scratch / "Cargo.toml"
        manifest.write_text(f"""
[workspace]
members = ["crates/intersect-load"]
resolver = "3"

[workspace.package]
version = "{version}"
rust-version = "{rust_version}"
edition = "2024"
license = "MIT"

[workspace.dependencies]
intersect-model = {{ path = {model_crate} }}
intersect-text = {{ path = {text_crate} }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"

[package]
name = "frozen-reference-occurrences"
version = "0.0.0"
edition = "2024"

[lib]
crate-type = ["rlib", "cdylib"]

[dependencies]
intersect-load = {{ path = "crates/intersect-load" }}
intersect-model.workspace = true
intersect-text.workspace = true
serde_json = "1"

[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {model_crate} }}
intersect-build-support = {{ path = {quote(str(model / "crates/intersect-build-support"))} }}
""", encoding="utf-8")
        src = scratch / "src"
        src.mkdir()
        (src / "lib.rs").write_text(RUST % quote(str(FIXTURE / "frozen_reference_occurrences.rs")))
        (src / "main.rs").write_text("fn main() { frozen_reference_occurrences::verify(); }\n")
        runner = scratch / "run.mjs"
        runner.write_text(NODE)
        target = target or scratch / "target"
        env = dict(os.environ, RUSTUP_TOOLCHAIN=toolchain)
        subprocess.run(["cargo", "generate-lockfile", "--offline", "--manifest-path", str(manifest)],
                       check=True, cwd=TEXT, env=env)
        args = ["--release", "--offline", "--locked", "--manifest-path", str(manifest),
                "--target-dir", str(target)]
        compiler = [sys.executable, "-B", str(model / "tools/compiler_build.py"), "--"]
        subprocess.run([*compiler, "run", *args], check=True, cwd=TEXT, env=env)
        subprocess.run([*compiler, "build", *args, "--lib", "--target", "wasm32-unknown-unknown"],
                       check=True, cwd=TEXT, env=env)
        wasm = target / "wasm32-unknown-unknown/release/frozen_reference_occurrences.wasm"
        subprocess.run(["node", str(runner), str(wasm)], check=True)
    print("Verified frozen reference occurrences on native Rust and zero-import WASM.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True, type=Path)
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    replay(args.model.resolve(), args.target_dir and args.target_dir.resolve())
