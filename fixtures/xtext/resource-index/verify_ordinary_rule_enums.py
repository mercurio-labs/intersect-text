"""Compare ordinary rule-only enums with a local Model checkout on native and WASM."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib


HERE = Path(__file__).resolve().parent
TEXT = HERE.parents[2]


def run(model, target):
    quote = lambda path: json.dumps(str(path))
    with tempfile.TemporaryDirectory(prefix="intersect-ordinary-rule-enums-") as temporary:
        workspace = Path(temporary)
        src = workspace / "src"
        src.mkdir()
        for name in ("palette.ecore", "ordinary-rule-enum-observations.json"):
            shutil.copyfile(HERE / name, src / name)
        shutil.copyfile(HERE / "ordinary_rule_enums.rs", src / "main.rs")
        shutil.copyfile(
            TEXT / "fixtures/definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext",
            src / "Terminals.xtext",
        )
        (workspace / "Cargo.toml").write_text(f"""
[package]
name = "ordinary-rule-enums"
version = "0.1.0"
edition = "2024"
[dependencies]
intersect-text = {{ path = {quote(TEXT / "crates/intersect-text")} }}
intersect-model = {{ path = {quote(model / "crates/intersect-model")} }}
serde_json = "1"
[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {quote(model / "crates/intersect-model")} }}
intersect-build-support = {{ path = {quote(model / "crates/intersect-build-support")} }}
[profile.dev]
debug = 0
opt-level = 1
""")
        toolchain = tomllib.loads((TEXT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        cargo = ["cargo", f"+{toolchain}"]
        target = target or workspace / "target"
        options = ["--offline", "--manifest-path", workspace / "Cargo.toml", "--target-dir", target]
        subprocess.run([*cargo, "run", *options], check=True)
        subprocess.run([*cargo, "build", *options, "--target", "wasm32-unknown-unknown"], check=True)
        subprocess.run(["node", "-e", """
const assert = require('node:assert/strict');
const module = new WebAssembly.Module(require('node:fs').readFileSync(process.argv[1]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
assert.equal(new WebAssembly.Instance(module, {}).exports.check(), 20);
console.log('20 ordinary rule-enum comparisons passed in zero-import WASM');
""", target / "wasm32-unknown-unknown/debug/ordinary-rule-enums.wasm"], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True, type=Path)
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    run(args.model.resolve(), args.target_dir.resolve() if args.target_dir else None)
