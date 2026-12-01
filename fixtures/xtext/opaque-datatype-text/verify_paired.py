"""Replay the frozen Xtext cases with paired local Model and Text sources."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


TEXT = Path(__file__).resolve().parents[3]
STAGER = TEXT / "fixtures/compatibility/upstream/xtext/stage_model_candidate.py"
TEXT_PATCH = Path(__file__).with_name("native-v82-deferred-opaque.patch").resolve()
REPLAYS = {
    "opaque-datatypes": "native_v82_opaque_datatype_text_match_generated_xtext",
    "isolated-strings": "native_v82_isolated_string_assignment_matches_generated_xtext",
    "nullable-assignments": "native_v82_nullable_assignments_match_generated_xtext",
    "nullable-nominals": "native_v82_nullable_nominals_match_generated_xtext",
    "font-name-empty-family": "unchanged_eclipse_gef_dot_font_name_preserves_empty_family",
    "font-name-default": "unchanged_eclipse_gef_dot_font_name_default_preserves_empty_family",
}


def stage_deferred_opaque_text(scratch):
    text = scratch / "text"
    crate = Path("crates/intersect-text")
    shutil.copytree(TEXT / crate, text / crate)
    (text / "fixtures").symlink_to(TEXT / "fixtures", target_is_directory=True)
    workspace = (TEXT / "Cargo.toml").read_text(encoding="utf-8")
    lines = workspace.splitlines(keepends=True)
    (text / "Cargo.toml").write_text(
        "".join(
            '"members" = ["crates/intersect-text"]\n'
            if line.startswith('"members" = ')
            else line
            for line in lines
        ),
        encoding="utf-8",
    )
    subprocess.run(["git", "apply", str(TEXT_PATCH)], cwd=text, check=True)
    return text


def stage_model_revision(model, revision, scratch):
    commit = subprocess.check_output(
        ["git", "rev-parse", "--verify", "--end-of-options", f"{revision}^{{commit}}"],
        cwd=model,
        text=True,
    ).strip()
    print(f"Replaying with Model commit {commit}", flush=True)
    archive = scratch / "model.tar"
    subprocess.run(["git", "archive", "--output", str(archive), commit], cwd=model, check=True)
    staged = scratch / "model"
    staged.mkdir()
    subprocess.run(["tar", "-xf", str(archive), "-C", str(staged)], check=True)
    return staged


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True, type=Path)
    revision = parser.add_mutually_exclusive_group()
    revision.add_argument("--model-revision", help="Replay an exact commit from the Model repository")
    revision.add_argument("--stage-pinned-model", action="store_true",
                          help="Apply the recorded opaque datatype patches to Text's pinned Model revision")
    parser.add_argument("--target-dir", type=Path)
    parser.add_argument("--case", choices=REPLAYS, default="opaque-datatypes")
    args = parser.parse_args()
    if args.stage_pinned_model and args.case != "opaque-datatypes":
        parser.error("--stage-pinned-model requires --case opaque-datatypes")
    model = args.model.resolve()

    receipt = None
    with tempfile.TemporaryDirectory(prefix="intersect-opaque-datatypes-") as directory:
        scratch = Path(directory)
        if args.stage_pinned_model:
            candidate = scratch / "candidate"
            subprocess.run(
                [sys.executable, "-B", str(STAGER), "--model", str(model),
                 "--opaque-datatypes", "--out", str(candidate)],
                stdout=subprocess.DEVNULL, check=True,
            )
            receipt = json.loads((candidate / "candidate.json").read_bytes())
            model = candidate / "model"
            shutil.copyfile(TEXT / "Cargo.lock", scratch / "Cargo.lock")
        elif args.model_revision is not None:
            model = stage_model_revision(model, args.model_revision, scratch)
        text = stage_deferred_opaque_text(scratch) if args.case == "opaque-datatypes" else TEXT
        target = args.target_dir.resolve() if args.target_dir else scratch / "target"
        manifest = scratch / "Cargo.toml"
        quote = lambda path: json.dumps(str(path))
        model_crate = quote(model / "crates/intersect-model")
        manifest.write_text(f"""
[package]
name = "opaque-datatype-replay"
version = "0.0.0"
edition = "2024"
[lib]
crate-type = ["rlib", "cdylib"]
[dependencies]
intersect-text = {{ path = {quote(text / "crates/intersect-text")} }}
intersect-model = {{ path = {model_crate} }}
serde_json = "1"
[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {model_crate} }}
intersect-build-support = {{ path = {quote(model / "crates/intersect-build-support")} }}
""", encoding="utf-8")
        src = scratch / "src"
        src.mkdir()
        cases = [REPLAYS[args.case]]
        if args.case == "opaque-datatypes":
            cases.append("check_full_eclipse_gef_dot")
        checks = "\n    ".join(f"cases::{case}();" for case in cases)
        (src / "lib.rs").write_text(f"""
#[path = {quote(text / "crates/intersect-text/tests/general_text.rs")}]
#[allow(dead_code, unused_imports)]
mod cases;
#[unsafe(no_mangle)]
pub extern "C-unwind" fn replay() {{
    {checks}
}}
""", encoding="utf-8")
        (src / "main.rs").write_text(
            "fn main() { opaque_datatype_replay::replay(); }\n", encoding="utf-8")
        runner = scratch / "run.mjs"
        runner.write_text("""
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
new WebAssembly.Instance(module).exports.replay();
""", encoding="utf-8")
        build = ["--offline", "--release", "--manifest-path", str(manifest),
                 "--target-dir", str(target)]
        subprocess.run(["cargo", "run", *build], cwd=TEXT, check=True)
        subprocess.run(["cargo", "build", *build, "--locked", "--lib", "--target",
                        "wasm32-unknown-unknown"], cwd=TEXT, check=True)
        wasm = target / "wasm32-unknown-unknown/release/opaque_datatype_replay.wasm"
        subprocess.run(["node", str(runner), str(wasm)], check=True)
        if receipt is not None:
            print(json.dumps({
                "model_candidate": receipt,
                "text_patch_sha256": sha256(TEXT_PATCH.read_bytes()).hexdigest(),
                "replay_lock_sha256": sha256((scratch / "Cargo.lock").read_bytes()).hexdigest(),
            }, indent=2))
    print(f"Verified {args.case} on native Rust and WASM")


if __name__ == "__main__":
    main()
