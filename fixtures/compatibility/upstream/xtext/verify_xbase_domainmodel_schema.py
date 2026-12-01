"""Check feature-call flags on the unchanged Xbase schema with paired Model."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import tomllib
from zipfile import ZipFile

from verify_constructor_choice import HERE, xbase_classpath


TEXT = HERE.parents[3]
NAME = "xbase-unchanged-schema"


def stage_sources(src, cache, xbase_jar):
    inventory = json.loads((HERE / "Domainmodel.derived-features.json").read_bytes())
    version = inventory["xtext"]
    classpath = xbase_classpath(cache, xbase_jar, version, inventory["xbase_jar_sha256"])
    jars = [Path(entry) for entry in classpath.split(os.pathsep)]
    common_types = next(jar for jar in jars if jar.name == f"org.eclipse.xtext.common.types-{version}.jar")
    for jar, entries in [
        (jars[0], [
            "model/Xbase.ecore", "model/Xtype.ecore",
            "org/eclipse/xtext/xbase/Xbase.xtext", "org/eclipse/xtext/xbase/Xtype.xtext",
        ]),
        (common_types, ["model/JavaVMTypes.ecore"]),
    ]:
        with ZipFile(jar) as archive:
            for entry in entries:
                name = Path(entry).name
                data = archive.read(entry)
                if name.endswith(".ecore"):
                    assert sha256(data).hexdigest() == inventory["ecore_sha256"][name], name
                (src / name).write_bytes(data)
    for name in [
        "Domainmodel.xtext", "xbase_feature_call_flags.rs", "xbase_feature_call_flags_checks.rs",
        "XbaseFeatureCallFlags.observations.json", "XbaseFeatureCallFlags.rcore",
        "XbaseImplicitCall.observations.json", "xbase_implicit_calls.rs",
        "XbaseValidFeature.rcore", "JvmEnumerationLiterals.rcore",
        "Domainmodel.observations.json", "Domainmodel.control-flow.json", "xbase_domainmodel_construction.rs",
        "DomainmodelLibraryLinks.observations.json", "Domainmodel.type-links.json", "xbase_library.rs",
    ]:
        shutil.copyfile(HERE / name, src / name)
    shutil.copyfile(HERE / "xbase_domainmodel_schema.rs", src / "main.rs")


def replay(scratch, target, model):
    model_crate = json.dumps(str(model / "crates/intersect-model"))
    build_support = json.dumps(str(model / "crates/intersect-build-support"))
    text_crate = json.dumps(str(TEXT / "crates/intersect-text"))
    manifest = scratch / "Cargo.toml"
    manifest.write_text(f"""
[package]
name = "{NAME}"
version = "0.1.0"
edition = "2024"

[dependencies]
intersect-text = {{ path = {text_crate} }}
intersect-model = {{ path = {model_crate} }}
serde_json = "1"

[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {model_crate} }}
intersect-build-support = {{ path = {build_support} }}

[profile.dev]
debug = 0
opt-level = 1
""", encoding="utf-8")
    toolchain = tomllib.loads((TEXT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    cargo_args = [
        "--offline", "--manifest-path", str(manifest), "--target-dir", str(target),
    ]
    for action, options in [("run", []), ("build", ["--target", "wasm32-unknown-unknown"])]:
        subprocess.run(["cargo", f"+{toolchain}", action, *cargo_args, *options], check=True)
    node = """
const assert = require("node:assert/strict");
const artifact = new WebAssembly.Module(require("node:fs").readFileSync(process.argv[1]));
assert.deepEqual(WebAssembly.Module.imports(artifact), []);
const count = Number(process.argv[2]);
assert.equal(new WebAssembly.Instance(artifact, {}).exports.check(), count);
console.log(`${count} unchanged-schema checks completed on zero-import WASM`);
"""
    wasm = target / "wasm32-unknown-unknown" / "debug" / f"{NAME}.wasm"
    cases = sum(len(json.loads((scratch / "src" / name).read_bytes()))
                for name in ("Domainmodel.observations.json", "Domainmodel.control-flow.json"))
    links = sum(len(json.loads((scratch / "src" / name).read_bytes()))
                for name in ("DomainmodelLibraryLinks.observations.json", "Domainmodel.type-links.json"))
    subprocess.run(["node", "-e", node, str(wasm), str(39 + cases + links)], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--maven-cache", required=True, type=Path)
    parser.add_argument("--model", required=True, type=Path)
    parser.add_argument("--xbase-jar", type=Path)
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="intersect-xbase-schema-") as directory:
        scratch = Path(directory)
        src = scratch / "src"
        src.mkdir()
        stage_sources(src, args.maven_cache, args.xbase_jar)
        target = args.target_dir.resolve() if args.target_dir else scratch / "target"
        replay(scratch, target, args.model.resolve())


if __name__ == "__main__":
    main()
