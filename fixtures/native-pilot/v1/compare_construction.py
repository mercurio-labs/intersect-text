"""Compare Pilot construction observations with the native and WASM projections."""

import argparse
from collections import Counter, defaultdict
import json
import math
from pathlib import Path
import struct
from urllib.parse import unquote


STAGES = ("parserConstruction", "construction")
DECLARED_NAMES = {"memberName": "declaredName", "memberShortName": "declaredShortName"}
COMPLETED_FIELDS = {"isComposite", "isEnd"}
PACK_FIELDS = COMPLETED_FIELDS | {"declaredName", "declaredShortName"}


def keyed(rows, field):
    result = {}
    for row in rows:
        key = row[field]
        if key in result:
            raise ValueError(f"Duplicate {field} {key}")
        result[key] = row
    return result


def same(left, right):
    if isinstance(left, dict) and isinstance(right, dict):
        return left.keys() == right.keys() and all(
            same(value, right[key]) for key, value in left.items()
        )
    if isinstance(left, list) and isinstance(right, list):
        return len(left) == len(right) and all(
            same(a, b) for a, b in zip(left, right)
        )
    if type(left) in (int, float) and type(right) in (int, float):
        if left == right == 0:
            return math.copysign(1, left) == math.copysign(1, right)
        return left == right
    return type(left) is type(right) and left == right


def same_scalar(pilot, intersect):
    if isinstance(pilot, float) and isinstance(intersect, dict):
        if intersect.keys() == {"kind", "bits"} and intersect["kind"] == "float64":
            return struct.pack(">d", pilot).hex() == intersect["bits"]
    return same(pilot, intersect)


def compare(pilot, native, wasm):
    if not same(native, wasm):
        raise ValueError("Native and WASM projections differ")
    references = keyed(pilot, "file")
    cases = keyed(native["cases"], "file")
    if references.keys() != cases.keys():
        raise ValueError("Pilot and Intersect case names differ")

    verdicts = []
    accepted = []
    for file in sorted(references):
        reference = references[file]
        actual = cases[file]
        if reference["accepted"] != actual["accepted"]:
            verdicts.append({
                "file": file, "pilot": reference["accepted"], "intersect": actual["accepted"],
            })
        elif reference["accepted"]:
            accepted.append(file)
    return {
        "cases": len(cases),
        "both_accepted": len(accepted),
        "both_rejected": len(cases) - len(accepted) - len(verdicts),
        "verdict_differences": verdicts,
        "inventory": native["inventory"],
        "stages": {
            stage: compare_stage(references, cases, accepted, stage) for stage in STAGES
        },
    }


def compare_completed(pilot, native, wasm, fields=COMPLETED_FIELDS):
    if not same(native, wasm):
        raise ValueError("Native and WASM completion projections differ")
    references = keyed(pilot, "file")
    cases = keyed(native, "file")
    if references.keys() != cases.keys():
        raise ValueError("Pilot and Intersect case names differ")

    compared = []
    unavailable = []
    for file in sorted(references):
        reference = references[file]
        actual = cases[file]
        if reference["accepted"] and actual["nodes"] is not None:
            compared.append(file)
        else:
            unavailable.append({
                "file": file,
                "pilot_accepted": reference["accepted"],
                "completed_projection": actual["nodes"] is not None,
                "intersect_diagnostics": actual["diagnostics"],
            })
    return {
        "compared": compared,
        "unavailable": unavailable,
        "fields": sorted(fields) if fields is not None else None,
        "construction": compare_stage(
            references, cases, compared, "construction", fields
        ),
    }


def compare_reference_targets(pilot, native, files):
    references = keyed(pilot, "file")
    cases = keyed(native, "file")
    counts = Counter()
    differences = []
    for file in files:
        left = defaultdict(Counter)
        right = defaultdict(Counter)
        expected = references[file]
        actual = cases[file]
        for reference, address in zip(expected["references"], expected["referenceTargets"], strict=True):
            key = (reference["owner"], reference["feature"], reference["spelling"])
            target = None if address is None else (address["resource"], address["path"], address["kind"])
            left[key][target] += 1
            counts["pilot_occurrences"] += 1
            if target is None:
                counts["pilot_without_address"] += 1
        if len(actual["links"]) != actual["references"]:
            raise ValueError(f"Incomplete Intersect reference observations for {file}")
        for reference in actual["links"]:
            key = (reference["owner"], reference["feature"], reference["spelling"])
            address = reference["target"]
            target = None if address is None else (
                unquote(address["resource"]), address["path"], address["kind"]
            )
            right[key][target] += 1
            counts["intersect_occurrences"] += 1
            if target is None:
                counts["intersect_without_address"] += 1
        for key in sorted(left.keys() | right.keys()):
            matches = left[key] & right[key]
            counts["matching_targets"] += sum(matches.values()) - matches[None]
            missing = left[key] - right[key]
            additional = right[key] - left[key]
            if missing or additional or matches[None]:
                counts["differing_occurrence_groups"] += 1
                owner, feature, spelling = key
                differences.append({
                    "file": file, "owner": owner, "feature": feature, "spelling": spelling,
                    "pilot_only": sorted(missing.elements(), key=repr),
                    "intersect_only": sorted(additional.elements(), key=repr),
                    "both_without_address": matches[None],
                })
    return {"counts": dict(counts), "differences": differences}


def compare_library_references(pilot, native, wasm, fields=frozenset()):
    if not same(native, wasm):
        raise ValueError("Native and WASM library reference projections differ")
    native = [{**row, "file": unquote(row["file"])} for row in native]
    expected = keyed(pilot, "file")
    actual = keyed(native, "file")
    if expected.keys() != actual.keys():
        raise ValueError("Pilot and Intersect library resource names differ")
    report = {
        "library_resources": len(expected),
        "pilot_errors": {file: row["errors"] for file, row in expected.items() if row["errors"]},
        "pilot_rejected": [file for file, row in expected.items() if not row["accepted"]],
        "reference_targets": compare_reference_targets(pilot, native, sorted(expected)),
    }
    if fields or any("nodes" in row for row in native):
        if not all(isinstance(row.get("nodes"), list) for row in native):
            raise ValueError("Incomplete Intersect library construction observations")
        accepted = sorted(file for file, row in expected.items() if row["accepted"])
        report["construction"] = compare_stage(
            expected, actual, accepted, "construction", fields=fields,
        )
        if fields:
            report["construction"]["fields"] = sorted(fields)
    return report


def compare_reference_probe(probe, library, effective_library, native):
    file = probe["file"]
    references = probe["references"]
    fields = ("owner", "feature", "spelling")
    keys = {tuple(reference[key] for key in fields) for reference in references}
    if not keys or len(keys) != len(references):
        raise ValueError("Reference probe requires distinct authored occurrences")

    def selected(reference):
        return tuple(reference[key] for key in fields) in keys

    def replay_targets(rows):
        row = keyed(rows, "file")[file]
        observed = {}
        for reference, target in zip(row["references"], row["referenceTargets"], strict=True):
            if selected(reference):
                key = tuple(reference[field] for field in fields)
                if key in observed:
                    raise ValueError(f"Ambiguous Pilot reference probe occurrence in {file}: {key}")
                observed[key] = target
        return [observed[tuple(reference[field] for field in fields)] for reference in references]

    if (not same(replay_targets(library), probe["afterResolution"]["targets"])
            or not same(replay_targets(effective_library), probe["fragmentLookup"]["targets"])):
        raise ValueError(f"Focused reference probe differs from full Pilot observations in {file}")

    row = keyed(native, "file")[file]
    links = [reference for reference in row["links"] if selected(reference)]
    actual = [{"file": file, "references": len(links), "links": links}]
    stages = {}
    for name in ("afterResolution", "afterValidation", "fragmentLookup", "afterFragmentLookup"):
        stage = probe[name]
        expected = [{"file": file, "references": references, "referenceTargets": stage["targets"]}]
        stages[name] = {
            "pilot_errors": stage["resourceErrors"],
            "reference_targets": compare_reference_targets(expected, actual, [file]),
        }
    return {"file": file, "references": references, "validation_issues": probe["validationIssues"],
            "stages": stages}


def compare_pack(examples, library, native, wasm, *, effective_library=None, link_probe=None):
    if not same(native, wasm):
        raise ValueError("Native and WASM pack projections differ")
    fields = None if "example_computed_reads" in native else PACK_FIELDS
    report = compare_completed(examples, native["cases"], wasm["cases"], fields=fields)
    report["reference_targets"] = compare_reference_targets(
        examples, native["cases"], report["compared"]
    )
    if "example_computed_reads" in native:
        report["computed_reads"] = compare_computed_reads(
            report["construction"]["differences"], native["example_computed_reads"],
        )
    fields = native.get("library_fields", [])
    if not isinstance(fields, list) or any(not isinstance(name, str) or not name for name in fields):
        raise ValueError("Expected library_fields to contain scalar feature names")
    if len(set(fields)) != len(fields):
        raise ValueError("Duplicate library_fields entry")
    library_report = compare_library_references(
        library, native["library_references"], wasm["library_references"],
        fields=set(fields) if effective_library is None else frozenset(),
    )
    if effective_library is not None:
        effective_report = compare_library_references(
            effective_library, native["library_references"], wasm["library_references"],
            fields=set(fields),
        )
        if "construction" not in library_report or "construction" not in effective_report:
            raise ValueError("Effective scalar comparison requires library construction observations")
        library_report["pre_validation_construction"] = library_report["construction"]
        library_report["construction"] = effective_report.pop("construction")
        library_report["effective_stage"] = effective_report
        if link_probe is not None:
            native_library = [{**row, "file": unquote(row["file"])} for row in native["library_references"]]
            library_report["reference_probe"] = compare_reference_probe(
                link_probe, library, effective_library, native_library,
            )
    if "computed_reads" in native:
        library_report["computed_reads"] = compare_computed_reads(
            library_report["construction"]["differences"], native["computed_reads"],
        )
    return {
        "examples": report,
        "library": library_report,
        "library_objects": native["library_objects"],
    }


def pack_match_failures(report, examples, native):
    example_report = report["examples"]
    library = report["library"]
    failures = []
    if (not examples or example_report["unavailable"]
            or any(row["errors"] for row in examples)
            or any(row["diagnostics"] for row in native["cases"])):
        failures.append("Example construction is incomplete or has diagnostics")
    if (not library["library_resources"] or library["pilot_errors"] or library["pilot_rejected"]
            or any(row.get("diagnostics") for row in native["library_references"])):
        failures.append("Library construction is incomplete or has diagnostics")
    if native.get("getter_preparation_error") is not None:
        failures.append("Library getter preparation failed")
    if "effective_stage" in library:
        if (library["pre_validation_construction"]["differences"]
                or library["effective_stage"]["pilot_rejected"]):
            failures.append("Library construction paths are incomplete across comparison stages")
    if "reference_probe" in library:
        stages = library["reference_probe"]["stages"]
        if any(stages[stage]["reference_targets"]["differences"] for stage in (
            "afterResolution", "afterValidation", "afterFragmentLookup",
        )):
            failures.append("Focused Pilot retained targets differ from Intersect construction")
    for subject, section in (("Examples", example_report), ("Library resources", library)):
        construction = section.get("construction")
        if construction is None or not construction["counts"].get("paired_objects"):
            failures.append(f"{subject} have no paired construction observations")
        elif construction["differences"]:
            computed = section.get("computed_reads")
            if (computed is None or computed["differences"]
                    or any(not row.get("intersect_default_read") or row.get("pilot_is_set") is not False
                           for row in construction["differences"])):
                failures.append(f"{subject} have construction differences")
        targets = section["reference_targets"]
        counts = targets["counts"]
        if (targets["differences"]
                or counts.get("pilot_occurrences", 0) != counts.get("matching_targets", 0)
                or counts.get("intersect_occurrences", 0) != counts.get("matching_targets", 0)):
            failures.append(f"{subject} have unmatched authored reference targets")
    return failures


def compare_computed_reads(differences, rows):
    expected = {
        (row["file"], row["path"], row["feature"]): row["pilot"]
        for row in differences if row.get("intersect_default_read")
    }
    seen = set()
    counts = defaultdict(Counter)
    remaining = []
    for file, path, feature, result in rows:
        key = file, path, feature
        if key in seen or key not in expected:
            raise ValueError(f"Duplicate or unexpected computed read {key}")
        seen.add(key)
        if result.keys() == {"value"}:
            if same_scalar(expected[key], result["value"]):
                counts[feature]["matching_values"] += 1
                continue
            counts[feature]["different_values"] += 1
        elif result.keys() == {"error"}:
            counts[feature]["getter_errors"] += 1
        else:
            raise ValueError(f"Invalid computed read result for {key}")
        remaining.append({
            "file": file, "path": path, "feature": feature, "pilot": expected[key], **result,
        })
    if seen != expected.keys():
        raise ValueError(f"Missing {len(expected) - len(seen)} computed reads")
    return {"counts_by_feature": counts, "differences": remaining}


def source_byte_offsets(source):
    # Java counts UTF-16 units. Intersect counts UTF-8 bytes. Only character
    # boundaries are comparable, including the boundary at end of input.
    offsets = {0: 0}
    utf16 = 0
    utf8 = 0
    for char in source:
        utf16 += 1 + (ord(char) > 0xFFFF)
        utf8 += len(char.encode("utf-8"))
        offsets[utf16] = utf8
    return offsets


def syntax_issue_ranges(file, expected, source):
    offsets = source_byte_offsets(source)
    issues = []
    for issue in expected:
        start, end = issue["utf16Start"], issue["utf16End"]
        if start not in offsets or end not in offsets or start > end:
            raise ValueError(f"Invalid Pilot UTF-16 syntax range in {file}: {start}..{end}")
        issues.append(dict(message=issue["message"], start=offsets[start], end=offsets[end]))
    return issues


def compare_link_ranges(file, expected, diagnostics, source):
    link_code = "org.eclipse.xtext.diagnostics.Diagnostic.Linking"
    links = [issue for issue in expected if issue.get("code") == link_code]
    # Older Pilot projections recorded issue codes and messages only.
    if not links or not all(
        issue.get("utf16Start") is not None and issue.get("utf16Length") is not None
        for issue in links
    ):
        return 0, None
    offsets = source_byte_offsets(source)
    pilot = []
    for issue in links:
        start = issue["utf16Start"]
        end = start + issue["utf16Length"]
        if start not in offsets or end not in offsets or start > end:
            raise ValueError(f"Invalid Pilot UTF-16 link range in {file}: {start}..{end}")
        pilot.append((issue["severity"].lower(), issue["message"], offsets[start], offsets[end]))
    intersect = [
        (issue["severity"].lower(), issue["message"], issue.get("start"), issue.get("end"))
        for issue in diagnostics if issue.get("phase") == "link" and issue.get("code") == link_code
    ]
    if Counter(pilot) != Counter(intersect):
        return 0, {"file": file, "pilot_link_ranges": pilot, "intersect_link_ranges": intersect}
    return len(pilot), None


def compare_semantic_ranges(file, expected, diagnostics, source):
    link_code = "org.eclipse.xtext.diagnostics.Diagnostic.Linking"
    semantic = [issue for issue in expected if issue.get("code") != link_code]
    if not semantic or not all(
        issue.get("utf16Start") is not None and issue.get("utf16Length") is not None
        for issue in semantic
    ):
        return 0, None
    offsets = source_byte_offsets(source)
    pilot = []
    for issue in semantic:
        start = issue["utf16Start"]
        end = start + issue["utf16Length"]
        if start not in offsets or end not in offsets or start > end:
            raise ValueError(f"Invalid Pilot UTF-16 semantic range in {file}: {start}..{end}")
        pilot.append((issue["severity"].lower(), issue.get("code"), issue["message"],
                      offsets[start], offsets[end]))
    actual = [
        (issue["severity"].lower(), issue.get("code"), issue["message"],
         issue.get("start"), issue.get("end"))
        for issue in diagnostics
        if issue.get("phase") == "check" and issue.get("code") != "internal.partial_validation"
    ]
    if Counter(pilot) != Counter(actual):
        return 0, {"file": file, "pilot_semantic_ranges": pilot, "intersect_semantic_ranges": actual}
    return len(pilot), None


def compare_validation(examples, library, native, wasm, *, syntax_controls=False,
                       control_sources=None):
    if not same(native, wasm):
        raise ValueError("Native and WASM validation projections differ")

    def issues(rows):
        return Counter((row["severity"].lower(), row.get("code"), row["message"]) for row in rows)

    def project(counter):
        return [dict(severity=severity, code=code, message=message)
                for severity, code, message in counter.elements()]

    if control_sources is not None and not syntax_controls:
        raise ValueError("Control sources require syntax control comparison")

    report = {}
    for scope, expected_rows in (("examples", examples), ("library", library)):
        expected = keyed(expected_rows, "file")
        rows = native[scope]
        if scope == "library":
            rows = [{**row, "file": unquote(row["file"])} for row in rows]
        actual = keyed(rows, "file")
        if not expected or expected.keys() != actual.keys():
            raise ValueError(f"Pilot and Intersect {scope} validation resources differ")
        matching = 0
        matching_rejections = 0
        matching_ranges = 0
        matching_link_ranges = 0
        matching_semantic_ranges = 0
        incomplete = []
        differences = []
        for file in sorted(expected):
            if "validationIssues" not in expected[file]:
                raise ValueError(f"Missing Pilot validation observations for {file}")
            diagnostics = actual[file]["diagnostics"]
            compare_syntax = syntax_controls and scope == "examples"
            rejected = expected[file]["accepted"] is False
            if compare_syntax:
                pilot_messages = expected[file]["errors"] if rejected else []
                if rejected and not pilot_messages:
                    raise ValueError(f"Missing Pilot syntax diagnostics for {file}")
                intersect_syntax = []
                validation_diagnostics = []
                for row in diagnostics:
                    if row.get("phase") == "parse" and row["severity"].lower() == "error":
                        intersect_syntax.append(dict(message=row["message"], start=row.get("start"),
                                                     end=row.get("end")))
                    else:
                        validation_diagnostics.append(row)
                intersect_messages = [issue["message"] for issue in intersect_syntax]
                if intersect_messages != pilot_messages:
                    differences.append({
                        "file": file,
                        "pilot_syntax": pilot_messages,
                        "intersect_syntax": intersect_messages,
                    })
                elif rejected:
                    matching_rejections += 1
                if control_sources is not None:
                    if "syntax" not in expected[file] or file not in control_sources:
                        raise ValueError(f"Missing Pilot syntax ranges or control source for {file}")
                    pilot_syntax = syntax_issue_ranges(
                        file, expected[file]["syntax"], control_sources[file],
                    )
                    if [issue["message"] for issue in pilot_syntax] != pilot_messages:
                        raise ValueError(f"Inconsistent Pilot syntax observations for {file}")
                    if pilot_syntax != intersect_syntax:
                        differences.append({
                            "file": file,
                            "pilot_syntax_ranges": pilot_syntax,
                            "intersect_syntax_ranges": intersect_syntax,
                        })
                    elif rejected:
                        matching_ranges += 1
                    matched, difference = compare_link_ranges(
                        file, expected[file]["validationIssues"], validation_diagnostics,
                        control_sources[file],
                    )
                    matching_link_ranges += matched
                    if difference is not None:
                        differences.append(difference)
                    matched, difference = compare_semantic_ranges(
                        file, expected[file]["validationIssues"], validation_diagnostics,
                        control_sources[file],
                    )
                    matching_semantic_ranges += matched
                    if difference is not None:
                        differences.append(difference)
                diagnostics = validation_diagnostics
            completed = actual[file].get("validation_completed", actual[file]["validated"])
            if not (compare_syntax and rejected) and (
                expected[file]["accepted"] is not True or completed is not True
            ):
                incomplete.append(file)
            pilot = issues(expected[file]["validationIssues"])
            intersect = issues(diagnostics)
            matching += sum((pilot & intersect).values())
            if pilot != intersect:
                differences.append({
                    "file": file,
                    "pilot_only": project(pilot - intersect),
                    "intersect_only": project(intersect - pilot),
                })
        report[scope] = {
            "resources": len(expected),
            "matching_issues": matching,
            "incomplete_validation": incomplete,
            "differences": differences,
        }
        if syntax_controls and scope == "examples":
            report[scope]["matching_syntax_rejections"] = matching_rejections
            if control_sources is not None:
                report[scope]["matching_syntax_ranges"] = matching_ranges
                report[scope]["matching_link_ranges"] = matching_link_ranges
                report[scope]["matching_semantic_ranges"] = matching_semantic_ranges
    return report


def compare_stage(references, cases, files, stage, fields=None):
    stats = Counter()
    names = Counter()
    differences = []
    for file in files:
        pilot = keyed(references[file][stage], "path")
        native = keyed(cases[file]["nodes"], "path")
        for path in sorted(pilot.keys() | native.keys()):
            left = pilot.get(path)
            right = native.get(path)
            address = {"file": file, "path": path}
            if left is None or right is None or left["kind"] != right["kind"]:
                stats["object_differences"] += 1
                differences.append({
                    **address,
                    "pilot_kind": left["kind"] if left else None,
                    "intersect_kind": right["kind"] if right else None,
                })
                continue

            stats["paired_objects"] += 1
            attributes = left["attributes"]
            actual = right["attributes"]
            assigned = set(left["setAttributes"])
            # The frozen reader reports metamodel defaults for absent and
            # default slots. EMF's eIsSet has a separate, feature-specific meaning.
            default_reads = None
            if "default_reads" in right:
                default_reads = set(right["default_reads"])
                if not default_reads <= actual.keys():
                    raise ValueError(f"Default read outside attribute projection at {file}:{path}")
            candidates = attributes.keys() | actual.keys()
            if fields is not None:
                candidates &= fields
            for feature in sorted(candidates):
                if feature not in attributes or feature not in actual:
                    stats["attribute_inventory_differences"] += 1
                    differences.append({
                        **address, "kind": left["kind"], "feature": feature,
                        "pilot_has_attribute": feature in attributes,
                        "intersect_has_attribute": feature in actual,
                    })
                    continue
                if same_scalar(attributes[feature], actual[feature]):
                    stats["matching_values"] += 1
                    continue

                is_set = feature in assigned
                stats["different_pilot_set_values" if is_set else "different_pilot_unset_values"] += 1
                difference = {
                    **address, "kind": left["kind"], "feature": feature,
                    "pilot": attributes[feature], "intersect": actual[feature],
                    "pilot_is_set": is_set,
                }
                if default_reads is not None:
                    is_default_read = feature in default_reads
                    difference["intersect_default_read"] = is_default_read
                    origin = "metamodel_default" if is_default_read else "stored_value"
                    stats[f"differences_with_intersect_{origin}"] += 1

                # Check the recorded child names as evidence about the Pilot
                # getter. Keep the original scalar discrepancy in the report.
                child = path + "/ownedRelatedElement/0"
                declared = DECLARED_NAMES.get(feature)
                if not is_set and declared and child in pilot and child in native:
                    pilot_child = pilot[child]["attributes"]
                    native_child = native[child]["attributes"]
                    if declared in pilot_child and declared in native_child:
                        matches_pilot = same(attributes[feature], pilot_child[declared])
                        matches_native = same(attributes[feature], native_child[declared])
                        names["compared"] += 1
                        names["matches_pilot_child_declaration"] += matches_pilot
                        names["matches_intersect_child_declaration"] += matches_native
                        difference["child_declaration"] = {
                            "feature": declared, "pilot": pilot_child[declared],
                            "intersect": native_child[declared],
                        }
                differences.append(difference)
    return {
        "counts": dict(stats),
        "unset_membership_name_comparison": dict(names),
        "differences": differences,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pilot", type=Path, help="PilotReferenceOracle --construction JSONL")
    parser.add_argument("native", type=Path, help="Native construction projection JSON")
    parser.add_argument("wasm", type=Path, help="WASM construction projection JSON")
    parser.add_argument(
        "--completed", action="store_true",
        help="Compare connector fields using completed host projections",
    )
    parser.add_argument(
        "--all-fields", action="store_true",
        help="Compare all projected scalar fields with --completed",
    )
    parser.add_argument(
        "--reference-targets", action="store_true",
        help="Compare authored link targets in library or --completed projections",
    )
    parser.add_argument(
        "--pack-library", type=Path,
        help="Compare combined pack projections using this Pilot library JSONL alongside the example JSONL",
    )
    parser.add_argument(
        "--require-pack-match", action="store_true",
        help="Fail after reporting missing observations, diagnostics, or differences in the pack comparison",
    )
    parser.add_argument(
        "--pack-library-effective", type=Path,
        help="Use validated Pilot library scalar reads with construction-stage target addresses",
    )
    parser.add_argument(
        "--pack-library-link-probe", type=Path,
        help="Compare a focused PilotValidationReferences report alongside full library observations",
    )
    parser.add_argument(
        "--validation", action="store_true",
        help="Compare validation projections using Pilot --validate JSONL for examples and library",
    )
    parser.add_argument(
        "--validation-controls", action="store_true",
        help="With --validation, compare example syntax rejections before validation diagnostics",
    )
    parser.add_argument(
        "--control-sources", type=Path,
        help="Control directory for validating Pilot UTF-16 ranges against Intersect byte ranges",
    )
    args = parser.parse_args()
    if args.control_sources and not args.validation_controls:
        parser.error("--control-sources requires --validation-controls")
    if args.pack_library and (args.completed or args.all_fields or args.reference_targets):
        parser.error("--pack-library selects the combined example and library comparison")
    if args.all_fields and not args.completed:
        parser.error("--all-fields requires --completed")
    if args.require_pack_match and not args.pack_library:
        parser.error("--require-pack-match requires --pack-library")
    if args.pack_library_effective and not args.pack_library:
        parser.error("--pack-library-effective requires --pack-library")
    if args.pack_library_link_probe and not args.pack_library_effective:
        parser.error("--pack-library-link-probe requires --pack-library-effective")
    if args.validation and (not args.pack_library or args.pack_library_effective):
        parser.error("--validation requires one --pack-library input recorded with --validate")
    if args.validation_controls and not args.validation:
        parser.error("--validation-controls requires --validation")
    projections = (
        [json.loads(line) for line in args.pilot.read_bytes().splitlines()],
        json.loads(args.native.read_bytes()),
        json.loads(args.wasm.read_bytes()),
    )
    if args.pack_library:
        library = [json.loads(line) for line in args.pack_library.read_bytes().splitlines()]
        effective = None
        if args.pack_library_effective:
            effective = [json.loads(line) for line in args.pack_library_effective.read_bytes().splitlines()]
        probe = json.loads(args.pack_library_link_probe.read_bytes()) if args.pack_library_link_probe else None
        if args.validation:
            control_sources = None
            if args.control_sources:
                control_sources = {
                    source.name: source.read_bytes().decode("utf-8")
                    for source in args.control_sources.iterdir()
                    if source.is_file() and source.suffix in (".kerml", ".sysml")
                }
            report = compare_validation(
                projections[0], library, *projections[1:], syntax_controls=args.validation_controls,
                control_sources=control_sources,
            )
        else:
            report = compare_pack(
                projections[0], library, *projections[1:], effective_library=effective, link_probe=probe,
            )
    elif args.completed:
        fields = None if args.all_fields else COMPLETED_FIELDS
        report = compare_completed(*projections, fields=fields)
        if args.reference_targets:
            report["reference_targets"] = compare_reference_targets(
                projections[0], projections[1], report["compared"]
            )
    elif args.reference_targets:
        report = compare_library_references(*projections)
    else:
        report = compare(*projections)
    print(json.dumps(report, indent=2, sort_keys=True, ensure_ascii=True, allow_nan=False))
    if args.require_pack_match:
        if args.validation:
            failures = [f"{scope} have incomplete or mismatched validation observations"
                        for scope, row in report.items()
                        if row["incomplete_validation"] or row["differences"]]
        else:
            failures = pack_match_failures(report, projections[0], projections[1])
        if failures:
            parser.exit(1, "\n".join(failures) + "\n")


if __name__ == "__main__":
    main()
