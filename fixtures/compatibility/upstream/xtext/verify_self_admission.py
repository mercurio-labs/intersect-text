"""Compare the unchanged Xtext grammar on Java, native Rust and WASM."""

import argparse
from collections import Counter
from difflib import unified_diff
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib


HERE = Path(__file__).resolve().parent
TEXT = HERE.parents[3]
STACK = TEXT / "fixtures/xtext/full-generated-lexical/inputs/stack.json"
XTEXT = TEXT / "fixtures/definition-conformance/upstream/xtext/org/eclipse/xtext/Xtext.xtext"
TERMINALS = XTEXT.parent / "common/Terminals.xtext"
STATEMACHINE = HERE / "Statemachine.xtext"
SITEMAP = HERE.parent / "openhab-sitemap/Sitemap.xtext"
OPENHAB_MODELS = HERE.parent / "openhab-models"
ENUM_COMPOSITION = TEXT / "fixtures/xtext/enum-composition"
LOCAL_REFERENCE = TEXT / "fixtures/xtext/terminal-references/LocalReferenceScope.xtext"
SHORTHAND_SUPER = TEXT / "fixtures/xtext/terminal-overrides/ShorthandSuperScope.xtext"
PARAMETER_SCOPE = TEXT / "fixtures/xtext/inference-parameters/ParameterScope.xtext"

RUST = """
pub fn probe() -> Result<Vec<String>, String> {
    fixture::replay()
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn projection() -> u64 {
    static ROWS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let rows = ROWS.get_or_init(|| probe().unwrap().join("\\n"));
    ((rows.len() as u64) << 32) | rows.as_ptr() as u64
}
"""

NODE = """
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { exports } = new WebAssembly.Instance(module);
const slice = exports.projection();
const data = new Uint8Array(exports.memory.buffer, Number(slice & 0xffffffffn), Number(slice >> 32n));
console.log(new TextDecoder().decode(data));
"""


def output(command):
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{command[0]} exited with {result.returncode}\n{result.stderr}")
    return result.stdout.splitlines()


def java_rows(jdk, cache):
    jars = []
    for entry in json.loads(STACK.read_text())["jars"]:
        jar = cache / entry["path"]
        if sha256(jar.read_bytes()).hexdigest() != entry["sha256"]:
            raise ValueError(f"Dependency digest mismatch for {jar}")
        jars.append(str(jar))
    java = jdk / "bin" / ("java.exe" if os.name == "nt" else "java")
    admission, *rows = output([
        str(java), "--class-path", os.pathsep.join(jars), str(HERE / "XtextSelfAdmission.java"),
        str(XTEXT), str(HERE / "SelfHostTiny.xtext"), "linked", str(TERMINALS),
        str(STATEMACHINE), str(SITEMAP),
        *(str(OPENHAB_MODELS / f"{name}.xtext") for name in ("Thing", "Items", "Persistence")),
        str(ENUM_COMPOSITION / "EnumScope.xtext"), str(ENUM_COMPOSITION / "model.ecore"),
        str(LOCAL_REFERENCE), str(SHORTHAND_SUPER), str(PARAMETER_SCOPE),
    ])
    if admission != "org.eclipse.xtext.Xtext admitted with all four canonical Ecore cross-reference sites.":
        raise ValueError(admission)
    return rows


def compare_rows(expected, actual, label):
    if actual != expected:
        raise ValueError("\n".join(unified_diff(expected, actual, "java", label, n=2)))


def rust_rows(model, scratch, target, grammar_only):
    def quote(path):
        return json.dumps(str(path), ensure_ascii=False)

    model_crate = quote(model / "crates/intersect-model")
    (scratch / "Cargo.toml").write_text(f"""
[package]
name = "xtext-self-admission"
version = "0.0.0"
edition = "2024"

[lib]
crate-type = ["rlib", "cdylib"]

[features]
default = ["live-getter-controls"]
live-getter-controls = []

[dependencies]
intersect-text = {{ path = {quote(TEXT / "crates/intersect-text")} }}
intersect-model = {{ path = {model_crate} }}
serde_json = "1"

[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {model_crate} }}
intersect-build-support = {{ path = {quote(model / "crates/intersect-build-support")} }}
""", encoding="utf-8")
    src = scratch / "src"
    src.mkdir()
    (src / "lib.rs").write_text(
        f'#[path = {quote(HERE / "xtext_self_admission.rs")}]\nmod fixture;\n' + RUST,
        encoding="utf-8",
    )
    (src / "main.rs").write_text(
        'fn main() { for row in xtext_self_admission::probe().unwrap() { println!("{row}"); } }\n'
    )
    runner = scratch / "run.mjs"
    runner.write_text(NODE)
    toolchain = tomllib.loads((TEXT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    cargo = ["cargo", f"+{toolchain}"]
    args = ["--release", "--offline", "--manifest-path", str(scratch / "Cargo.toml"),
            "--target-dir", str(target)]
    if grammar_only:
        args.append("--no-default-features")
    native = output([*cargo, "run", *args])
    subprocess.run([*cargo, "build", *args, "--lib", "--target", "wasm32-unknown-unknown"],
                   check=True)
    wasm = output(["node", str(runner), str(target / "wasm32-unknown-unknown/release/xtext_self_admission.wasm")])
    return native, wasm


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", required=True, type=Path)
    parser.add_argument("--maven-cache", required=True, type=Path)
    parser.add_argument("--model", required=True, type=Path, help="Paired Intersect Model checkout")
    parser.add_argument("--target-dir", type=Path, help="Optional Cargo cache for repeated replays")
    parser.add_argument("--grammar-only", action="store_true",
                        help="Compare every grammar row without the separate live Model getter controls")
    args = parser.parse_args()
    java = java_rows(args.jdk.resolve(), args.maven_cache.resolve())
    with tempfile.TemporaryDirectory(prefix="intersect-xtext-self-") as directory:
        scratch = Path(directory)
        target = args.target_dir.resolve() if args.target_dir else scratch / "target"
        native, wasm = rust_rows(args.model.resolve(), scratch, target, args.grammar_only)
    for label, rows in (("native", native), ("wasm", wasm)):
        compare_rows(java, rows, label)
    counts = Counter(row.split("\t", 1)[0] for row in java)
    print(f"Verified all {len(java)} rows on native Rust and WASM against Java Xtext 2.38.0.")
    if not args.grammar_only:
        print("Passed strict grammar compilation and live Ecore getter controls on both targets.")
    print(f'{counts["linked-object"]} linked objects, {counts["reference"]} authored references, '
          f'{counts["implicit-reference"]} implicit references.')
    print(f'Common Terminals has {counts["terminal-linked-object"]} linked objects, '
          f'{counts["terminal-reference"]} authored references and '
          f'{counts["terminal-implicit-reference"]} implicit references.')
    for label in ("Statemachine", "Sitemap", "Thing", "Items", "Persistence"):
        prefix = label.lower() + "-"
        print(f'{label} has {counts[prefix + "linked-object"]} linked objects, '
              f'{counts[prefix + "reference"]} authored references and '
              f'{counts[prefix + "implicit-reference"]} implicit references.')
    enum_literals = sum(
        row.startswith("enum-scope-reference\t") and "\tenumLiteral\t" in row for row in java
    )
    print(f'Enum scope has {counts["enum-scope-reference"]} authored references, including '
          f'{enum_literals} enum literal targets.')
    print(f'Local reference scope has {counts["local-reference-reference"]} authored references '
          f'and {counts["local-reference-implicit-reference"]} implicit references.')
    print(f'Shorthand super scope has {counts["shorthand-super-reference"]} authored references '
          f'and {counts["shorthand-super-implicit-reference"]} implicit references.')
    print(f'Parameter scope has {counts["parameter-scope-reference"]} authored references '
          f'and {counts["parameter-scope-implicit-reference"]} implicit references.')


if __name__ == "__main__":
    main()
