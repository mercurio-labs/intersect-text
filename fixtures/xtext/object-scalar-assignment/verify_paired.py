"""Replay typed grammar assignments and linked references on paired builds."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys
import tempfile
import tomllib


FIXTURE = Path(__file__).resolve().parent
TEXT = FIXTURE.parents[2]
SELF_HOST = TEXT / "fixtures/compatibility/upstream/xtext"
OBSERVATIONS = (
    "observations.json",
    "mixed-branches-observations.json",
    "combined-observations.json",
)


def graph(rows, converted):
    positions = {row["id"]: index for index, row in enumerate(rows)} if converted else {}
    projection = []

    def project(value):
        if isinstance(value, list):
            return [project(item) for item in value]
        if isinstance(value, str) and converted:
            if value in positions:
                return {"object": positions[value]}
            if value.startswith("?"):
                return {"unresolved": True}
        if isinstance(value, dict):
            if "object" in value:
                return {"object": value["object"]}
            if "external" in value:
                return {"unresolved": True}
        return value

    for row in rows:
        values = {}
        for key, value in row["values"].items():
            if key == "data" and isinstance(value, dict):
                value = value["value" if converted else "lexical"]
            values[key] = project(value)
        projection.append((row["class"].split("#//")[-1], values))
    return projection


def utf16_offset(text, byte):
    encoded = text.encode("utf-8")
    assert 0 <= byte <= len(encoded), (text, byte)
    return len(encoded[:byte].decode("utf-8").encode("utf-16-le")) // 2


def compare_root_references(oracle, document, objects, field):
    assert document["raw_accepted"] == oracle["accepted"], document
    if not oracle["accepted"]:
        assert not oracle["reference_occurrences"], oracle
        return 0, 0
    owner = objects[0]
    occurrences = [occurrence for occurrence in document["occurrences"]
                   if occurrence["active"] and occurrence["field"] == field]
    missing = 0
    for native, target, expected in zip(occurrences, owner["values"][field],
                                        oracle["reference_occurrences"], strict=True):
        assert native["owner"] == owner["id"], native
        assert native["source"]["uri"] == "memory:model", native
        assert native["index"] == expected["index"], native
        assert native["target"] == expected["target"], native
        assert native["spelling"] == expected["spelling"], native
        assert (utf16_offset(oracle["text"], native["start"]),
                utf16_offset(oracle["text"], native["end"])) == (
                    expected["utf16_start"], expected["utf16_end"]), native
        assert target.startswith("?") == expected["unresolved"], (native, target)
        if expected["unresolved"]:
            assert target == "?" + expected["spelling"], (native, target)
            missing += 1
    return len(occurrences), missing


def compare(report):
    actual = {row["grammar"]: row for row in report}
    assert len(actual) == len(report) == 15
    reference_controls = compare_reference_controls(actual.pop("reference occurrence control")["cases"])
    guarded = actual.pop("guarded cache control")["guarded"]
    oracle, = json.loads((FIXTURE / "guarded-observations.json").read_bytes())
    guarded_cases = 0
    for expected, found in zip(oracle["cases"], guarded["cases"], strict=True):
        assert expected["text"] == found["text"] and found["consumed"] > 0, found
        assert found["pending"] == 0, found
        diagnostics = found["evaluation"]["diagnostics"]
        assert (not diagnostics) == expected["accepted"], found
        nodes = found["model"]["elements"]
        if expected["accepted"]:
            assert graph(nodes, True) == graph(expected["model"], False), found
        else:
            assert not nodes, found
        assert [(d["start"], d["end"]) for d in diagnostics] == [
            (d["utf16_start"], d["utf16_end"]) for d in expected["syntax_diagnostics"]
        ], found
        guarded_cases += 1
    assert guarded_cases == 4
    cases = refusals = payloads = diagnostic_ranges = repeated_publications = 0
    observed_references = unresolved_proxies = unresolved_cases = 0
    for filename in OBSERVATIONS:
        for expected in json.loads((FIXTURE / filename).read_bytes()):
            found = actual.pop(expected["grammar"])
            for pair in found["provider_pairs"]:
                assert pair["converted"]["value"] == pair["oracle"]
            if "generator_failure" in expected:
                assert found["errors"] == ["Assignment alternatives have incompatible scalar/model types"]
                refusals += 1
                continue
            if expected.get("java_object_projection"):
                assert any("Explicit conversion registry required" in error
                           for error in found["unsupported_without_provider"]), found
            for oracle, replay in zip(expected["cases"], found["cases"], strict=True):
                assert replay["text"] == oracle["text"]
                document = replay["document"]
                assert "error" not in document, replay
                syntax = [(issue["start"], issue["end"]) for issue in document["syntax"]]
                reference = [(issue["utf16_start"], issue["utf16_end"]) for issue in oracle["syntax_diagnostics"]]
                assert syntax == reference, replay
                objects = document["recovered"]
                if objects is None:
                    objects = replay["model"]["elements"]
                assert graph(objects, True) == graph(oracle["model"], False), replay
                if "validated_accepted" in oracle:
                    assert replay["accepted"] == document["valid"] == oracle["validated_accepted"], replay
                    references, proxies = compare_root_references(
                        oracle, document, objects, expected["root_reference_feature"],
                    )
                    observed_references += references
                    unresolved_proxies += proxies
                    unresolved_cases += bool(proxies)
                if replay["strict_unique_reference"] and oracle["accepted"] and not oracle.get("link_diagnostics"):
                    assert filename == "combined-observations.json", replay
                    assert replay["accepted"] and document["valid"], replay
                    repeated_publications += 1
                links = oracle.get("link_diagnostics", [])
                resolved = [(utf16_offset(oracle["text"], issue["start"]),
                             utf16_offset(oracle["text"], issue["end"])) for issue in replay["errors"]
                            if issue["message"].startswith("Unresolved reference ")]
                assert resolved == [(issue["utf16_start"], issue["utf16_end"]) for issue in links], replay
                assert document["valid"] == (oracle["accepted"] and not links), replay
                cases += 1
                diagnostic_ranges += len(reference)
                payloads += isinstance(oracle["model"][0]["values"]["data"], dict)
    assert not actual
    assert (cases, refusals, payloads, diagnostic_ranges) == (44, 3, 25, 10)
    assert repeated_publications == 5
    assert (observed_references, unresolved_cases, unresolved_proxies) == (34, 6, 11)
    return {"grammars": 13, "cases": cases, "refusals": refusals, "payloads": payloads,
            "guarded_pack_cases": guarded_cases,
            "repeated_reference_publications": repeated_publications,
            "reference_occurrence_controls": reference_controls,
            "diagnostic_ranges": diagnostic_ranges, "observed_references": observed_references,
            "unresolved_cases": unresolved_cases, "unresolved_proxies": unresolved_proxies}


def compare_reference_controls(rows):
    fixture = FIXTURE.parent / "imported-assignment-v66/validation-addendum-v2/record.json"
    expected = [(group["id"], case) for group in json.loads(fixture.read_bytes()) for case in group["runtime"]]
    strict_duplicate_count = 0
    for (identity, oracle), found in zip(expected, rows, strict=True):
        assert (identity, oracle["text"]) == (found["id"], found["text"]), found
        observation = oracle["observation"]
        assert observation["feature"]["unique"] == found["unique"], found
        issues = observation["xtext_validation"]["issues"]
        assert found["valid"] == (not issues), found
        reference = observation["resource"]["model_after_resolving_observation"]
        assert graph(found["model"], True) == graph(reference, False), found
        assert [(d["start"], d["end"]) for d in found["diagnostics"]] == [
            (d["offset"], d["offset"] + d["length"]) for d in issues
        ], found
        if issues:
            continue
        targets = [item["object"] for item in reference[0]["values"]["refs"]]
        repeats = len(set(targets)) < len(targets)
        strict_error = "Duplicate value: Model.refs" if (repeats and found["unique"]) else None
        assert found["generic_model_error"] == strict_error, found
        strict_duplicate_count += strict_error is not None
        assert len(found["occurrences"]) == len(targets), found
        for index, (target, occurrence) in enumerate(zip(targets, found["occurrences"], strict=True)):
            assert occurrence["index"] == index and occurrence["active"], occurrence
            assert occurrence["spelling"] == reference[target]["values"]["name"], occurrence
    assert len(rows) == 18 and strict_duplicate_count == 4
    return len(rows)


def stage_text_candidate(text, *, references_only=False, with_opaque=False,
                         with_date_policy=False, full_model_tests=False):
    crate = Path("crates/intersect-text")
    shutil.copytree(TEXT / crate, text / crate)
    (text / "fixtures").symlink_to(TEXT / "fixtures", target_is_directory=True)
    workspace = (TEXT / "Cargo.toml").read_text()
    (text / "Cargo.toml").write_text("".join(
        '"members" = ["crates/intersect-text"]\n' if line.startswith('"members" = ') else line
        for line in workspace.splitlines(keepends=True)
    ))
    patches = [FIXTURE / "native-v82-linked-occurrences.patch"]
    if not references_only:
        patches.insert(0, FIXTURE / "native-v82-typed-assignments.patch")
    if with_opaque:
        patches.append(FIXTURE.parent / "opaque-datatype-text/native-v82-deferred-opaque.patch")
    date_fixtures = FIXTURE.parent / "scalar-assignment"
    if with_date_policy:
        patches.append(date_fixtures / "native-v82-date-policy.patch")
    if full_model_tests:
        patches.append(FIXTURE / "native-v82-full-model-tests.patch")
    patches.append(FIXTURE / "native-v82-link-options.patch")
    patch_receipt = []
    for patch in patches:
        payload = patch.read_bytes()
        relative = patch.relative_to(TEXT).as_posix()
        try:
            subprocess.run(["git", "apply", "-"], input=payload, cwd=text, check=True)
        except subprocess.CalledProcessError as error:
            raise ValueError(f"Cannot apply Text candidate patch {relative}") from error
        patch_receipt.append({"path": relative,
                              "sha256": sha256(payload).hexdigest()})
    return patch_receipt, text_crate_digest(text / crate)


def text_crate_digest(text_crate):
    crate_digest = sha256()
    for source in sorted(text_crate.rglob("*")):
        if source.is_file():
            name = source.relative_to(text_crate).as_posix()
            digest = sha256(source.read_bytes()).hexdigest()
            crate_digest.update(f"{digest}  {name}\n".encode("utf-8"))

    return crate_digest.hexdigest()


def staged_model_dependency(text):
    manifest = tomllib.loads((text / "Cargo.toml").read_text(encoding="utf-8"))
    dependency = manifest["workspace"]["dependencies"]["intersect-model"]
    if not isinstance(dependency, dict):
        raise ValueError("Staged Text needs an immutable Model Git revision")
    git = dependency.get("git")
    revision = dependency.get("rev")
    if (not isinstance(git, str) or not isinstance(revision, str)
            or not re.fullmatch(r"[0-9a-f]{40}", revision)):
        raise ValueError("Staged Text needs an immutable Model Git revision")
    model_source = f"git+{git}?rev={revision}#{revision}"
    check_model_lock(text / "Cargo.lock", model_source)
    return git, revision, model_source


def check_model_lock(lock, model_source):
    packages = tomllib.loads(lock.read_text(encoding="utf-8"))["package"]
    for name in ("intersect-model", "intersect-build-support"):
        sources = [package.get("source") for package in packages if package["name"] == name]
        if sources != [model_source]:
            raise ValueError(f"{lock} does not resolve {name} to {model_source}")


def run(model, target, with_opaque=False, with_date_policy=False, *,
        stage_pinned_model=False, references_only=False, self_host=None, staged_text=None):
    staged_dependency = staged_model_dependency(staged_text) if staged_text else None
    oracle = runpy.run_path(str(SELF_HOST / "verify_self_admission.py")) if self_host else None
    expected_self_host = oracle["java_rows"](*self_host) if oracle is not None else None
    with tempfile.TemporaryDirectory(prefix="intersect-typed-assignments-") as temp:
        scratch = Path(temp)
        receipt = None
        if stage_pinned_model:
            candidate = scratch / "model-candidate"
            stager = SELF_HOST / "stage_model_candidate.py"
            scope = []
            if references_only:
                scope.append("--reference-occurrences")
            elif self_host:
                scope.append("--xtext-live-getters")
            subprocess.run(
                [sys.executable, "-B", str(stager), "--model", str(model),
                 "--out", str(candidate), *scope],
                stdout=subprocess.DEVNULL,
                check=True,
            )
            receipt = json.loads((candidate / "candidate.json").read_bytes())
            model = candidate / "model"
        crate = Path("crates/intersect-text")
        quote = lambda value: json.dumps(str(value))
        model_source = None
        if staged_text is None:
            text = scratch / "text"
            patch_receipt, crate_digest = stage_text_candidate(
                text, references_only=references_only, with_opaque=with_opaque,
                with_date_policy=with_date_policy, full_model_tests=bool(self_host and with_opaque),
            )
            model_crate = quote(model / "crates/intersect-model")
            model_dependency = f"{{ path = {model_crate} }}"
            model_overrides = f"""
[patch."https://github.com/mercurio-labs/intersect-model.git"]
intersect-model = {{ path = {model_crate} }}
intersect-build-support = {{ path = {quote(model / "crates/intersect-build-support")} }}
"""
            original_lock = TEXT / "Cargo.lock"
        else:
            text = staged_text
            git, revision, model_source = staged_dependency
            model_dependency = f"{{ git = {quote(git)}, rev = {quote(revision)} }}"
            model_overrides = ""
            original_lock = text / "Cargo.lock"
            patch_receipt = []
            crate_digest = text_crate_digest(text / crate)
        date_fixtures = FIXTURE.parent / "scalar-assignment"

        manifest = scratch / "Cargo.toml"
        manifest.write_text(f"""
[package]
name = "typed-assignment-replay"
version = "0.0.0"
edition = "2024"
[lib]
crate-type = ["rlib", "cdylib"]
[features]
live-getter-controls = []
[dependencies]
intersect-text = {{ path = {quote(text / crate)} }}
intersect-model = {model_dependency}
serde_json = "1"
{model_overrides}
""")
        lock = scratch / "Cargo.lock"
        shutil.copyfile(original_lock, lock)
        src = scratch / "src"
        src.mkdir()
        checks = ["shared::check_cross_resource_reference_lists(true);"]
        modules = f"""
#[path = {quote(text / crate / "tests/general_text.rs")}]
#[allow(dead_code, unused_imports)]
mod shared;
"""
        if with_opaque:
            checks.extend([
                "shared::native_v82_opaque_datatype_text_match_generated_xtext();",
                "shared::check_full_eclipse_gef_dot();",
            ])
        if with_date_policy:
            modules += f"""
#[path = {quote(date_fixtures / "date_policy_replay.rs")}]
mod date_policy;
"""
            checks.extend([
                "assert_eq!(date_policy::verify(), 32);",
                'assert!(intersect_model::definitions::scalars::Builtin::EBigDecimal.parse("1E+2147483648").is_ok());',
                'assert_eq!(intersect_model::definitions::scalars::Builtin::EDate.parse("1970-01-01T00:00:00.123 +0100").unwrap()["milliseconds"], "-3599877");',
                "shared::check_exact_scalar_forms();",
            ])
        report_data = "probe::replay()"
        if self_host:
            modules += f"""
#[path = {quote(SELF_HOST / "xtext_self_admission.rs")}]
mod self_host;
"""
            checks.extend([
                "shared::native_v82_nullable_nominals_match_generated_xtext();",
                "shared::native_v82_isolated_string_assignment_matches_generated_xtext();",
                "shared::unchanged_eclipse_gef_dot_font_name_preserves_empty_family();",
                "shared::unchanged_eclipse_gef_dot_font_name_default_preserves_empty_family();",
            ])
            report_data = "(probe::replay(), self_host::replay().unwrap())"
        shared_checks = "\n    ".join(checks)
        probe = (FIXTURE.parent / "imported-assignment-v66/reference_occurrences.rs"
                 if references_only else FIXTURE / "paired_probe.rs")
        (src / "lib.rs").write_text(f"""
#[path = {quote(probe)}]
mod probe;
{modules}
pub fn report() -> Vec<u8> {{
    {shared_checks}
    serde_json::to_vec(&{report_data}).unwrap()
}}
#[cfg(target_arch = "wasm32")]
mod wasm {{
    static OUTPUT: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    #[unsafe(no_mangle)]
    extern "C" fn replay() -> *const u8 {{
        OUTPUT.get_or_init(super::report).as_ptr()
    }}
    #[unsafe(no_mangle)]
    extern "C" fn length() -> usize {{ OUTPUT.get().map_or(0, Vec::len) }}
}}
""")
        (src / "main.rs").write_text(
            "fn main() {\n"
            "    let output = std::env::args_os().nth(1).unwrap();\n"
            "    std::fs::write(output, typed_assignment_replay::report()).unwrap();\n"
            "}\n"
        )
        runner = scratch / "run.mjs"
        runner.write_text("""
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { exports } = new WebAssembly.Instance(module);
const address = exports.replay() >>> 0;
process.stdout.write(new Uint8Array(exports.memory.buffer, address, exports.length()));
""")
        target = target or scratch / "target"
        build = ["--release", "--offline", "--manifest-path", str(manifest), "--target-dir", str(target)]
        if self_host:
            build.extend(["--features", "live-getter-controls"])
        projection = scratch / "native.json"
        # The general Text suite writes recovery traces to stdout.
        subprocess.check_output(["cargo", "run", *build, "--", str(projection)], cwd=TEXT)
        if model_source is not None:
            check_model_lock(lock, model_source)
        native = projection.read_bytes()
        subprocess.run(["cargo", "build", *build, "--locked", "--lib", "--target", "wasm32-unknown-unknown",
                        "--config", 'target.wasm32-unknown-unknown.rustflags=["-C","link-arg=-zstack-size=33554432"]'],
                       cwd=TEXT, check=True)
        wasm = target / "wasm32-unknown-unknown/release/typed_assignment_replay.wasm"
        browser = subprocess.check_output(["node", str(runner), str(wasm)], cwd=TEXT)
        rows = json.loads(native)
        if oracle is not None:
            rows, self_host_native = rows
            _, self_host_wasm = json.loads(browser)
            oracle["compare_rows"](expected_self_host, self_host_native, "native")
            oracle["compare_rows"](expected_self_host, self_host_wasm, "wasm")
        assert native == browser, "Native and WASM projections differ"
        result = ({"reference_occurrence_controls": compare_reference_controls(rows)}
                  if references_only else compare(rows))
        if receipt is not None:
            result["model_candidate"] = receipt
        result["text_patches"] = patch_receipt
        result["text_crate_sha256"] = crate_digest
        result["replay_lock_sha256"] = sha256(lock.read_bytes()).hexdigest()
        result["projection_sha256"] = sha256(native).hexdigest()
        if model_source is not None:
            result["model_revision"] = revision
        if expected_self_host is not None:
            result["self_host_rows"] = len(expected_self_host)
            result["self_host_rows_sha256"] = sha256("\n".join(expected_self_host).encode("utf-8")).hexdigest()
            result["self_host_live_getters"] = "passed on the combined native and WASM builds"
            result["nullable_nominals"] = "passed on the combined native and WASM builds"
            result["isolated_utf16_assignments"] = "passed on the combined native and WASM builds"
            result["dot_font_name_empty_family"] = "passed on the combined native and WASM builds"
        result["cross_resource_reference_lists"] = 12
        if with_opaque:
            result["opaque_datatype_suite"] = "passed on the combined native and WASM builds"
        if with_date_policy:
            result["date_policy_cases"] = 32
            result["exact_scalar_suite"] = "passed on the combined native and WASM builds"
        return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    inputs = parser.add_mutually_exclusive_group(required=True)
    inputs.add_argument("--model", type=Path,
                        help="Model source directory or repository used to stage the pinned revision")
    inputs.add_argument("--staged-text", type=Path,
                        help="Use a prepared Text workspace with an immutable Model Git pin")
    parser.add_argument("--stage-pinned-model", action="store_true",
                        help="Archive Text's pinned Model revision and apply the recorded parity patches")
    parser.add_argument("--target-dir", type=Path)
    parser.add_argument("--with-opaque", action="store_true",
                        help="Run opaque datatype controls and include the patch when staging Text")
    parser.add_argument("--with-date-policy", action="store_true",
                        help="Run scalar and date controls and include the patch when staging Text")
    parser.add_argument("--references-only", action="store_true",
                        help="Replay ordered reference occurrences using only the linking candidate")
    parser.add_argument("--self-host-jdk", type=Path,
                        help="Run the pinned Xtext self-host comparison in the paired build")
    parser.add_argument("--self-host-maven-cache", type=Path,
                        help="Cached, digest-pinned JARs for the Xtext self-host oracle")
    args = parser.parse_args()
    if args.staged_text and args.stage_pinned_model:
        parser.error("--stage-pinned-model requires --model")
    if args.references_only and (args.with_opaque or args.with_date_policy):
        parser.error("--references-only cannot be combined with --with-opaque or --with-date-policy")
    if bool(args.self_host_jdk) != bool(args.self_host_maven_cache):
        parser.error("Self-host comparison needs both the oracle JDK and Maven cache")
    if args.references_only and args.self_host_jdk:
        parser.error("--references-only cannot be combined with the self-host comparison")
    self_host = (args.self_host_jdk.resolve(), args.self_host_maven_cache.resolve()
                 ) if args.self_host_jdk else None
    print(json.dumps(run(args.model and args.model.resolve(), args.target_dir and args.target_dir.resolve(),
                         args.with_opaque, args.with_date_policy,
                         stage_pinned_model=args.stage_pinned_model,
                         references_only=args.references_only, self_host=self_host,
                         staged_text=args.staged_text and args.staged_text.resolve()), indent=2))


if __name__ == "__main__":
    main()
