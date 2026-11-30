"""Stage the Xtext parity Model candidate from an immutable Model commit."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib


TEXT = Path(__file__).resolve().parents[4]
MODEL_URL = "https://github.com/mercurio-labs/intersect-model.git"
BASE = "11c33990a50cb4074d4f97619687a6b33358e560"
CANONICAL_ECORE_PATCH = "compatibility/upstream/openhab-models/canonical-ecore-model.patch"
OBJECT_SCALAR_PATCH = "xtext/object-scalar-assignment/native-java-object-scalars-model.patch"
ESTRING_MODEL_FILE = "crates/intersect-model/src/definitions/scalars.rs"
NULLABLE_LIST_PATCH = (
    "compatibility/upstream/eclipse-gef-dot/font-name/preserve-nullable-list-members-model.patch"
)
CHECKED_LIST_WRITE_PATCH = (
    "compatibility/upstream/eclipse-gef-dot/font-name/validate-explicit-list-writes-model.patch"
)
APPLIED_NULL_MEMBER_PATCH = "xtext/opaque-datatype-text/retain-applied-null-members-model.patch"
REFERENCE_OCCURRENCES_PATCH = (
    "xtext/imported-assignment-v66/retain-linked-reference-occurrences-model.patch"
)
LIVE_ECORE_GETTERS_PATCH = "compatibility/upstream/xtext/live-ecore-getters-model.patch"
PILOT_CONSTRUCTION_PATCHES = (
    "native-pilot/v1/frozen-getters-and-pre-link-defaults-model.patch",
    "native-pilot/v1/frozen-checked-integer-division-model.patch",
    "native-pilot/v1/write-redefined-frozen-slots-model.patch",
)
PILOT_GETTER_PATCHES = (
    "native-pilot/v1/validated-frozen-read-view-model.patch",
    "native-pilot/v1/preserve-getter-source-limits-model.patch",
)
PILOT_VALIDATION_PATCHES = (
    "native-pilot/v1/inspect-failed-link-model.patch",
    "native-pilot/v1/declared-link-proxy-validation-model.patch",
    "native-pilot/v1/rcore-vm-resource-model.patch",
    "native-pilot/v1/visit-partial-validation-bindings-model.patch",
    "native-pilot/v1/partial-validation-ownership-defaults-model.patch",
    "native-pilot/v1/validate-scalar-construction-defaults-model.patch",
    "native-pilot/v1/observe-unresolved-reference-model.patch",
    "native-pilot/v1/proxy-scalar-schema-defaults-model.patch",
)
RETAIN_NONSERIALIZABLE_PATCH = (
    "xtext/opaque-datatype-text/retain-nonserializable-declarations-model.patch"
)
OPAQUE_DECLARATION_PATCHES = (
    RETAIN_NONSERIALIZABLE_PATCH,
    "xtext/opaque-datatype-text/materialize-unset-transient-opaque-model.patch",
)
DEDUPLICATE_OPERATION_CONTRACTS_PATCH = (
    "compatibility/upstream/xtext/deduplicate-operation-conversion-contracts-model.patch"
)
RETAIN_OPERATION_SIGNATURE_TYPES_PATCH = (
    "compatibility/upstream/eclipse-gef-dot/font-name/retain-operation-signature-types-model.patch"
)
OPERATION_SIGNATURE_PATCHES = (
    DEDUPLICATE_OPERATION_CONTRACTS_PATCH,
    RETAIN_OPERATION_SIGNATURE_TYPES_PATCH,
)
DEFERRED_OPAQUE_ATTRIBUTE_PATCH = (
    "xtext/opaque-datatype-text/defer-opaque-attribute-conversion-model.patch"
)
OPAQUE_DATATYPE_PATCHES = (
    *OPAQUE_DECLARATION_PATCHES,
    *OPERATION_SIGNATURE_PATCHES,
    DEFERRED_OPAQUE_ATTRIBUTE_PATCH,
)
XTEXT_GRAMMAR_PATCHES = (
    CANONICAL_ECORE_PATCH,
    "compatibility/upstream/xtext/retain-standard-ecore-migration.patch",
    "compatibility/upstream/xtext/resolve-standard-ecore-workspace-uri.patch",
    OBJECT_SCALAR_PATCH,
    *OPAQUE_DECLARATION_PATCHES,
    "compatibility/upstream/xtext/retain-reference-proxy-policy-model.patch",
    "compatibility/upstream/xtext/admit-eclass-instance-metadata-model.patch",
    "compatibility/upstream/xtext/retain-eobject-operation-identity-model.patch",
    DEDUPLICATE_OPERATION_CONTRACTS_PATCH,
)
PATCHES = (
    *XTEXT_GRAMMAR_PATCHES,
    RETAIN_OPERATION_SIGNATURE_TYPES_PATCH,
    NULLABLE_LIST_PATCH,
    DEFERRED_OPAQUE_ATTRIBUTE_PATCH,
    REFERENCE_OCCURRENCES_PATCH,
    CHECKED_LIST_WRITE_PATCH,
    APPLIED_NULL_MEMBER_PATCH,
    "xtext/scalar-assignment/invocation-date-policy-model.patch",
    "xtext/scalar-assignment/exact-decimal-scale-model.patch",
    *PILOT_CONSTRUCTION_PATCHES,
    *PILOT_GETTER_PATCHES,
    "compatibility/upstream/xtext/bind-checked-external-getters-model.patch",
    "compatibility/upstream/xtext/prepare-checked-derived-containment-model.patch",
    "compatibility/upstream/xtext/retain-checked-getter-conversion-context-model.patch",
    "compatibility/upstream/xtext/resolve-overloaded-operation-fragments-model.patch",
    "compatibility/upstream/xtext/retain-operation-types-in-feature-queries-model.patch",
    "compatibility/upstream/xtext/admit-pinned-ecore-in-model-behavior-model.patch",
)
XTEXT_LIVE_GETTER_PATCHES = (
    *PATCHES,
    LIVE_ECORE_GETTERS_PATCH,
    "native-pilot/v1/materialization-candidate-test-registry-model.patch",
)


def verify_base():
    manifest = tomllib.loads((TEXT / "Cargo.toml").read_text(encoding="utf-8"))
    lock = tomllib.loads((TEXT / "Cargo.lock").read_text(encoding="utf-8"))
    names = ("intersect-model", "intersect-build-support")
    workspace_dependencies = manifest.get("workspace", {}).get("dependencies", {})
    crates_io = manifest.get("patch", {}).get("crates-io", {})
    for dependency in (workspace_dependencies.get("intersect-model"), *(crates_io.get(name) for name in names)):
        if (
            not isinstance(dependency, dict)
            or dependency.get("git") != MODEL_URL
            or dependency.get("rev") != BASE
        ):
            raise ValueError(f"Text's Model dependency differs from candidate base {BASE}")
    source = f"git+{MODEL_URL}?rev={BASE}#{BASE}"
    for name in names:
        locked = [
            package.get("source")
            for package in lock.get("package", [])
            if package.get("name") == name
        ]
        if locked != [source]:
            raise ValueError(f"Text's lock does not select {name} at candidate base {BASE}")


def stage(model, output, *, patch_paths=PATCHES, include=None, revision=None):
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    verify_base()
    base = BASE if revision is None else revision
    if re.fullmatch(r"[0-9a-f]{40}", base) is None:
        raise ValueError("Model revision must be a full lowercase Git commit ID")
    git_env = os.environ.copy()
    for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
        git_env.pop(name, None)
    if subprocess.check_output(
        ["git", "cat-file", "-t", base], cwd=model, env=git_env, text=True,
    ).strip() != "commit":
        raise ValueError(f"Model revision is not a commit: {base}")
    tree = subprocess.check_output(
        ["git", "rev-parse", "--verify", f"{base}^{{tree}}"],
        cwd=model,
        env=git_env,
        text=True,
    ).strip()
    with tempfile.TemporaryDirectory(prefix=".intersect-parity-", dir=output.parent) as directory:
        scratch = Path(directory)
        archive = scratch / "model.tar"
        subprocess.run(
            ["git", "archive", "--format=tar", "--output", str(archive), base],
            cwd=model,
            env=git_env,
            check=True,
        )
        candidate = scratch / "model"
        candidate.mkdir()
        subprocess.run(["tar", "-xf", str(archive), "-C", str(candidate)], check=True)

        # The output parent may itself be inside a Git checkout.
        git_env["GIT_CEILING_DIRECTORIES"] = str(scratch.resolve())
        patches = []
        filtered_file = candidate / include if include is not None else None
        apply_args = ["git", "apply", "--whitespace=nowarn"]
        if include is not None:
            apply_args.append(f"--include={include}")
        for patch in patch_paths:
            path = TEXT / "fixtures" / patch
            payload = path.read_bytes()
            before = filtered_file.read_bytes() if filtered_file is not None else None
            try:
                subprocess.run(
                    [*apply_args, "-"],
                    cwd=candidate,
                    env=git_env,
                    input=payload,
                    check=True,
                )
            except subprocess.CalledProcessError as error:
                raise ValueError(f"Cannot apply candidate patch {patch}") from error
            applied = {
                "path": path.relative_to(TEXT).as_posix(),
                "sha256": sha256(payload).hexdigest(),
            }
            if filtered_file is not None:
                if filtered_file.read_bytes() == before:
                    raise ValueError(f"Candidate patch {patch} did not change {include}")
                applied["include"] = include
            patches.append(applied)

        receipt = scratch / "candidate.json"
        receipt.write_text(
            json.dumps({"model_revision": base, "model_tree": tree, "patches": patches}, indent=2)
            + "\n",
            encoding="utf-8",
        )
        output.mkdir()
        receipt.rename(output / receipt.name)
        candidate.rename(output / candidate.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--model", required=True, type=Path, help="Model repository containing the selected commit"
    )
    parser.add_argument(
        "--model-revision", help="Full Model commit ID for a preview. Defaults to Text's Git pin"
    )
    parser.add_argument(
        "--out", required=True, type=Path, help="New staging directory under an existing parent"
    )
    scope = parser.add_mutually_exclusive_group()
    scope.add_argument(
        "--pilot-construction", action="store_const", dest="patch_paths",
        const=PILOT_CONSTRUCTION_PATCHES,
        help="Stage only the three Model patches for the Pilot construction replay",
    )
    scope.add_argument(
        "--pilot-effective-scalars", action="store_const", dest="patch_paths",
        const=PILOT_CONSTRUCTION_PATCHES + PILOT_GETTER_PATCHES,
        help="Stage the five Model patches for Pilot construction and computed scalar reads",
    )
    scope.add_argument(
        "--opaque-datatypes", action="store_const", dest="patch_paths",
        const=OPAQUE_DATATYPE_PATCHES,
        help="Stage the five Model patches for the opaque datatype replay",
    )
    scope.add_argument(
        "--isolated-strings", action="store_true",
        help="Stage the EString wire change needed for the isolated UTF-16 replay",
    )
    scope.add_argument(
        "--reference-occurrences", action="store_const", dest="patch_paths",
        const=(REFERENCE_OCCURRENCES_PATCH,),
        help="Stage only the Model patch for repeated reference occurrences",
    )
    scope.add_argument(
        "--canonical-ecore", action="store_const", dest="patch_paths",
        const=(CANONICAL_ECORE_PATCH,),
        help="Stage the Model change for an explicit canonical Ecore source",
    )
    scope.add_argument(
        "--openhab-models", action="store_const", dest="patch_paths",
        const=(CANONICAL_ECORE_PATCH, OBJECT_SCALAR_PATCH,
               RETAIN_NONSERIALIZABLE_PATCH, NULLABLE_LIST_PATCH),
        help="Stage the four Model patches for Things, Items, and Persistence",
    )
    scope.add_argument(
        "--xtext-grammar", action="store_const", dest="patch_paths",
        const=XTEXT_GRAMMAR_PATCHES,
        help="Stage the Model patches for the Xtext grammar-only replay",
    )
    scope.add_argument(
        "--xtext-live-getters", action="store_const", dest="patch_paths",
        const=XTEXT_LIVE_GETTER_PATCHES,
        help="Stage the full Model candidate with portable Ecore getters for the Xtext replay",
    )
    scope.add_argument(
        "--xtext-pilot-validation", action="store_const", dest="patch_paths",
        const=(*XTEXT_LIVE_GETTER_PATCHES, *PILOT_VALIDATION_PATCHES),
        help="Stage the Xtext Model candidate with the failed-link validation APIs used by the Pilot host",
    )
    parser.set_defaults(patch_paths=PATCHES)
    args = parser.parse_args()
    output = args.out.absolute()
    try:
        if args.isolated_strings:
            stage(
                args.model.resolve(), output, patch_paths=(OBJECT_SCALAR_PATCH,),
                include=ESTRING_MODEL_FILE, revision=args.model_revision,
            )
        else:
            stage(args.model.resolve(), output, patch_paths=args.patch_paths,
                  revision=args.model_revision)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")
    print(output / "model")


if __name__ == "__main__":
    main()
