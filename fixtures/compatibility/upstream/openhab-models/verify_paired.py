"""Compare unchanged openHAB and protobuf-dt grammars on Rust, WASM and Xtext."""

import argparse
import json
from pathlib import Path
import struct
import subprocess
import tempfile

FIXTURE = Path(__file__).resolve().parent
TEXT = FIXTURE.parents[3]


def graph(nodes, classes=None, literals=(), *, float_bits=False):
    positions = {node["id"]: i for i, node in enumerate(nodes)} if classes else {}

    def project(value):
        if isinstance(value, list):
            return [project(item) for item in value]
        if isinstance(value, str) and value in positions:
            return {"object": positions[value], "class": classes[nodes[positions[value]]["class"]]}
        if classes and isinstance(value, str) and value.startswith("?"):
            return {"unresolved": True}
        if isinstance(value, dict):
            if "object" in value:
                return dict(value)
            if "external" in value:
                return {"unresolved": True}
            if value.get("kind") == "converted":
                return {"lexical": value["value"]}
            if value.get("kind") == "enum":
                return next(label for wire, label in literals if wire == value)
            if value.get("kind") == "int64":
                return int(value["value"])
            if value.get("kind") in ("float32", "float64"):
                if float_bits:
                    return value
                fmt = ">f" if value["kind"] == "float32" else ">d"
                return struct.unpack(fmt, bytes.fromhex(value["bits"]))[0]
            if "instance_class" in value and "lexical" in value:
                return {"lexical": value["lexical"]}
        return value

    def class_name(node):
        return classes[node["class"]] if classes else node["class"]

    # Project to containment order independent of generated feature storage order.
    order = {}
    result = []

    def visit(index):
        if index in order:
            return
        order[index] = len(result)
        node = nodes[index]
        values = {name: project(value) for name, value in sorted(node["values"].items())}
        result.append({"class": class_name(node), "values": values})
        for value in values.values():
            for item in value if isinstance(value, list) else [value]:
                if isinstance(item, dict) and "object" in item:
                    visit(item["object"])

    if not nodes:
        return []
    visit(0)
    assert len(order) == len(nodes), "Projection must reach all objects from the root"
    for node in result:
        for value in node["values"].values():
            for item in value if isinstance(value, list) else [value]:
                if isinstance(item, dict) and "object" in item:
                    item["object"] = order[item["object"]]
    return result


def compare(replays, observation_files=("observations.json", "Persistence.observations.json"),
            *, protobuf_only=False):
    fixture = FIXTURE.parent / "google-protobuf-dt" if protobuf_only else FIXTURE
    groups = [
        group for filename in observation_files
        for group in json.loads((fixture / filename).read_bytes())
    ]
    admission_matches = 0
    verdict_matches = 0
    differences = []
    for group in groups:
        name = group["grammar"].removesuffix(".xtext").rsplit(".", 1)[-1]
        assert group["source"].encode() == (fixture / f"{name}.xtext").read_bytes()
        replay = replays.pop(name)
        if "admission" in replay:
            differences.append({"grammar": name, "dimension": "admission", "java": "accepted",
                                "rust": replay["admission"]})
            continue
        admission_matches += 1
        if "archive" in replay:
            differences.append({"grammar": name, "dimension": "retained sources",
                                "rust": replay["archive"]})
            continue
        if "document_preparation" in replay:
            differences.append({"grammar": name, "dimension": "document preparation",
                                "rust": replay["document_preparation"]})
            continue
        assert replay.get("declarations") == 128, replay
        float_bits = group.get("float_bits_projection", False)
        for oracle, native in zip(group["cases"], replay["cases"], strict=True):
            text = oracle["text"]
            assert text == native["text"]
            document = native["document"]
            assert "error" not in document, native
            nodes = document["recovered"]
            if nodes is None:
                nodes = document["model"]["model"]["elements"]
                if native["strict"] is not None:
                    strict = native["strict"]["model"]["elements"]
                    assert graph(
                        nodes, replay["classes"], replay["literals"], float_bits=float_bits
                    ) == graph(
                        strict, replay["classes"], replay["literals"], float_bits=float_bits
                    ), native
            expected = oracle["accepted"] and not oracle.get("link_diagnostics")
            actual = bool(nodes) and (
                not document["syntax"] if protobuf_only else document["valid"]
            )
            verdict_matches += expected == actual
            if expected != actual:
                dimension = "parse verdict" if protobuf_only else "publication"
                differences.append({"grammar": name, "text": text, "dimension": dimension,
                                    "java": expected, "rust": actual,
                                    "diagnostics": document["diagnostics"]})
            expected = graph(oracle["model"] or [], float_bits=float_bits)
            actual = graph(nodes, replay["classes"], replay["literals"], float_bits=float_bits)
            if actual != expected:
                differences.append({"grammar": name, "text": text, "dimension": "graph",
                                    "java": expected, "rust": actual})
            expected = [(d["utf16_start"], d["utf16_end"]) for d in oracle["syntax_diagnostics"]]
            actual = [(d["start"], d["end"]) for d in document["syntax"]]
            if expected != actual:
                differences.append({"grammar": name, "text": text, "dimension": "syntax ranges",
                                    "java": expected, "rust": actual})
            if oracle.get("compare_syntax_messages"):
                expected = [d["message"] for d in oracle["syntax_diagnostics"]]
                actual = [d["message"] for d in document["syntax"]]
                if expected != actual:
                    differences.append({"grammar": name, "text": text,
                                        "dimension": "syntax messages",
                                        "java": expected, "rust": actual})
            if "link_diagnostics" in oracle:
                encoded = text.encode()

                def utf16(offset):
                    return len(encoded[:offset].decode().encode("utf-16-le")) // 2

                expected = sorted(
                    (d["utf16_start"], d["utf16_end"]) for d in oracle["link_diagnostics"]
                )
                actual = sorted(
                    (utf16(d["start"]), utf16(d["end"])) for d in document["diagnostics"]
                    if d["message"].startswith(("Unresolved reference ", "Ambiguous reference "))
                )
                if expected != actual:
                    differences.append({"grammar": name, "text": text, "dimension": "link ranges",
                                        "java": expected, "rust": actual})
    assert not replays
    return {"admission_matches": admission_matches, "verdict_matches": verdict_matches,
            "differences": differences}


def maintained_model():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--offline", "--locked", "--format-version", "1", "--no-deps"],
        cwd=TEXT,
    ))
    text = next(package for package in metadata["packages"] if package["name"] == "intersect-text")
    dependency = next(item for item in text["dependencies"] if item["name"] == "intersect-model")
    remote, revision = dependency["source"].removeprefix("git+").split("?rev=", 1)
    return f'{{ git = {json.dumps(remote)}, rev = {json.dumps(revision)} }}'


def replay(model, target, persistence_only=False, *, protobuf_only=False, explicit_ecore_source=False):
    quote = lambda path: json.dumps(str(path))
    with tempfile.TemporaryDirectory(prefix="intersect-openhab-replay-") as directory:
        work = Path(directory)
        manifest = work / "Cargo.toml"
        if model is None:
            dependency = maintained_model()
            patch = ""
        else:
            model_crate = quote(model / "crates/intersect-model")
            dependency = f"{{ path = {model_crate} }}"
            patch = f"""
[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {model_crate} }}
intersect-build-support = {{ path = {quote(model / "crates/intersect-build-support")} }}
"""
        manifest.write_text(f"""[workspace]
[package]
name = "openhab-model-replay"
version = "0.0.0"
edition = "2024"
[lib]
path = {quote(FIXTURE / "paired_probe.rs")}
crate-type = ["rlib", "cdylib"]
[[bin]]
name = "openhab-model-replay"
path = "main.rs"
[dependencies]
intersect-text = {{ path = {quote(TEXT / "crates/intersect-text")} }}
intersect-model = {dependency}
serde_json = "1"
[features]
persistence-only = []
protobuf-only = []
explicit-ecore-source = []
{patch}""")
        (work / "main.rs").write_text(
            "fn main() { serde_json::to_writer(std::io::stdout().lock(), "
            "&openhab_model_replay::probe()).unwrap(); }\n"
        )
        runner = work / "run.mjs"
        runner.write_text("""
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { exports } = new WebAssembly.Instance(module);
const words = exports.projection();
process.stdout.write(new Uint8Array(exports.memory.buffer, Number(words & 0xffffffffn), Number(words >> 32n)));
""")
        target = target or work / "target"
        args = ["--release", "--offline", "--manifest-path", str(manifest), "--target-dir", str(target)]
        if persistence_only:
            args += ["--features", "persistence-only"]
        if protobuf_only:
            args += ["--features", "protobuf-only"]
        if explicit_ecore_source:
            args += ["--features", "explicit-ecore-source"]
        native = subprocess.check_output(["cargo", "run", *args], cwd=TEXT)
        subprocess.run(
            ["cargo", "build", *args, "--lib", "--target", "wasm32-unknown-unknown", "--config",
             'target.wasm32-unknown-unknown.rustflags=["-C","link-arg=-zstack-size=16777216"]'],
            cwd=TEXT, check=True,
        )
        wasm = target / "wasm32-unknown-unknown/release/openhab_model_replay.wasm"
        browser = subprocess.check_output(["node", str(runner), str(wasm)], cwd=TEXT)
        assert native == browser, "Native and WASM projections differ"
        if protobuf_only:
            return compare(json.loads(native), ("observations.json",), protobuf_only=True)
        if persistence_only:
            return compare(json.loads(native), ("Persistence.observations.json",))
        return compare(json.loads(native))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, help="Override the maintained Model pin with local source")
    suite = parser.add_mutually_exclusive_group()
    suite.add_argument("--persistence-only", action="store_true")
    suite.add_argument("--protobuf-only", action="store_true")
    parser.add_argument("--explicit-ecore-source", action="store_true",
                        help="Include the installed Ecore source as a grammar dependency")
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    if args.model is None and not (args.persistence_only or args.protobuf_only):
        parser.error("--model is required for the Things and Items conversion provider")
    report = replay(
        args.model and args.model.resolve(), args.target_dir and args.target_dir.resolve(),
        args.persistence_only, protobuf_only=args.protobuf_only,
        explicit_ecore_source=args.explicit_ecore_source,
    )
    print(json.dumps(report, indent=2))
    raise SystemExit(bool(report["differences"]))
