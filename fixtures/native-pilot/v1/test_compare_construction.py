import copy
import unittest

from compare_construction import compare_pack, compare_validation, pack_match_failures


def pilot_resource(name):
    return {
        "file": name, "accepted": True, "errors": [],
        "references": [], "referenceTargets": [],
        "construction": [{
            "path": "$", "kind": "Package", "attributes": {"name": "effective"},
            "setAttributes": [],
        }],
    }


def intersect_resource(name):
    return {
        "file": name, "references": 0, "links": [], "diagnostics": [],
        "nodes": [{
            "path": "$", "kind": "Package", "attributes": {"name": "default"},
            "default_reads": ["name"],
        }],
    }


class EffectiveConstructionTests(unittest.TestCase):
    def setUp(self):
        example = "example.sysml"
        library = "library.kerml"
        reference = {"owner": "$", "feature": "target", "spelling": "P"}
        address = {"resource": library, "path": "$", "kind": "Package"}
        self.examples = [pilot_resource(example)]
        self.linked = [pilot_resource(library)]
        self.linked[0]["references"] = [reference]
        self.linked[0]["referenceTargets"] = [address]
        self.effective = copy.deepcopy(self.linked)
        self.effective[0]["referenceTargets"] = [None]
        self.effective[0]["errors"] = ["Post-validation error"]
        actual_library = intersect_resource(library)
        actual_library["references"] = 1
        actual_library["links"] = [{**reference, "target": address}]
        self.native = {
            "cases": [intersect_resource(example)],
            "library_references": [actual_library],
            "library_objects": 1,
            "library_fields": ["name"],
            "example_computed_reads": [[example, "$", "name", {"value": "effective"}]],
            "computed_reads": [[library, "$", "name", {"value": "effective"}]],
        }

    def compare(self, link_probe=None):
        report = compare_pack(self.examples, self.linked, self.native, self.native,
                              effective_library=self.effective, link_probe=link_probe)
        return report, pack_match_failures(report, self.examples, self.native)

    def test_effective_reads_keep_post_validation_errors_and_link_differences(self):
        report, failures = self.compare()
        self.assertEqual(failures, [])
        library = report["library"]
        self.assertEqual(library["reference_targets"]["counts"]["matching_targets"], 1)
        self.assertTrue(library["effective_stage"]["reference_targets"]["differences"])
        self.assertTrue(library["effective_stage"]["pilot_errors"])
        self.assertTrue(report["examples"]["construction"]["differences"])
        self.assertEqual(report["examples"]["computed_reads"]["differences"], [])

    def test_retained_targets_and_fresh_fragment_lookup_remain_distinct(self):
        targets = self.linked[0]["referenceTargets"]
        probe = {
            "file": self.linked[0]["file"], "references": self.linked[0]["references"],
            "validationIssues": [],
            "afterResolution": {"targets": targets, "resourceErrors": []},
            "afterValidation": {"targets": targets, "resourceErrors": []},
            "fragmentLookup": {"targets": [None], "resourceErrors": ["Post-validation error"]},
            "afterFragmentLookup": {"targets": targets, "resourceErrors": ["Post-validation error"]},
        }
        report, failures = self.compare(probe)
        self.assertEqual(failures, [])
        comparison = report["library"]["reference_probe"]
        self.assertEqual(comparison["validation_issues"], [])
        stages = comparison["stages"]
        self.assertEqual(stages["afterValidation"]["reference_targets"]["differences"], [])
        self.assertTrue(stages["fragmentLookup"]["reference_targets"]["differences"])
        self.assertEqual(stages["fragmentLookup"]["pilot_errors"], ["Post-validation error"])
        self.assertEqual(stages["afterFragmentLookup"]["reference_targets"]["differences"], [])

        probe["afterValidation"]["targets"] = [None]
        _, failures = self.compare(probe)
        self.assertIn("Focused Pilot retained targets differ from Intersect construction", failures)
        probe["fragmentLookup"]["targets"] = targets
        with self.assertRaisesRegex(ValueError, "differs from full Pilot observations"):
            self.compare(probe)

    def test_missing_construction_target_fails(self):
        self.linked[0]["referenceTargets"] = [None]
        _, failures = self.compare()
        self.assertIn("Library resources have unmatched authored reference targets", failures)

    def test_wrong_getter_value_and_authored_value_difference_fail(self):
        result = self.native["example_computed_reads"][0][3]
        result["value"] = "unexpected"
        _, failures = self.compare()
        self.assertIn("Examples have construction differences", failures)
        result["value"] = "effective"
        self.examples[0]["construction"][0]["setAttributes"] = ["name"]
        _, failures = self.compare()
        self.assertIn("Examples have construction differences", failures)

    def test_incomplete_getter_inventory_fails(self):
        self.native["computed_reads"].clear()
        with self.assertRaisesRegex(ValueError, "Missing 1 computed reads"):
            self.compare()


class ValidationComparisonTests(unittest.TestCase):
    def setUp(self):
        self.issue = {"severity": "WARNING", "code": "ExampleCode", "message": "Example issue"}
        self.examples = [{"file": "example.sysml", "accepted": True,
                          "validationIssues": [self.issue]}]
        self.library = [{"file": "library file.kerml", "accepted": True, "validationIssues": []}]
        self.native = {
            "examples": [{"file": "example.sysml", "validated": True,
                          "diagnostics": [{**self.issue, "severity": "warning", "phase": "Check"}]}],
            "library": [{"file": "library%20file.kerml", "validated": True, "diagnostics": []}],
        }

    def compare(self):
        return compare_validation(self.examples, self.library, self.native, self.native)

    def test_checks_diagnostic_codes_and_multiplicity(self):
        self.assertEqual(self.compare()["examples"]["matching_issues"], 1)
        self.native["examples"][0]["diagnostics"].append(self.issue)
        self.native["examples"][0]["diagnostics"].append({**self.issue, "code": "DifferentCode"})
        differences = self.compare()["examples"]["differences"]
        self.assertEqual(differences[0]["intersect_only"], [
            {**self.issue, "severity": "warning"},
            {**self.issue, "severity": "warning", "code": "DifferentCode"},
        ])

    def test_requires_evidence_that_validation_ran(self):
        self.native["library"][0]["validated"] = False
        self.assertEqual(self.compare()["library"]["incomplete_validation"], ["library file.kerml"])
        del self.library[0]["validationIssues"]
        with self.assertRaisesRegex(ValueError, "Missing Pilot validation observations"):
            self.compare()

    def test_validation_can_complete_without_returning_a_validated_model(self):
        example = self.native["examples"][0]
        example["validated"] = False
        self.assertEqual(self.compare()["examples"]["incomplete_validation"], ["example.sysml"])

        example["validation_completed"] = True
        report = self.compare()["examples"]
        self.assertEqual(report["incomplete_validation"], [])
        self.assertEqual(report["matching_issues"], 1)
        self.assertEqual(report["differences"], [])

    def test_syntax_controls_require_exact_rejection_in_the_parse_phase(self):
        message = "no viable alternative at input 'def'"
        self.examples[0].update(accepted=False, errors=[message], validationIssues=[])
        actual = self.native["examples"][0]
        diagnostic = {"severity": "error", "phase": "parse", "message": message}
        actual.update(validated=False, diagnostics=[diagnostic])
        self.assertEqual(self.compare()["examples"]["incomplete_validation"], ["example.sysml"])

        def syntax_control():
            return compare_validation(
                self.examples, self.library, self.native, self.native, syntax_controls=True,
            )["examples"]

        report = syntax_control()
        self.assertEqual(report["matching_syntax_rejections"], 1)
        self.assertEqual(report["incomplete_validation"], [])
        self.assertEqual(report["differences"], [])

        diagnostic["phase"] = "check"
        report = syntax_control()
        self.assertEqual(report["matching_syntax_rejections"], 0)
        self.assertEqual(report["differences"][0]["intersect_syntax"], [])
        self.assertEqual(report["differences"][1]["intersect_only"][0]["message"], message)

    def test_syntax_range_gate_converts_utf16_and_rejects_wrong_byte_range(self):
        message = "unexpected token"
        self.examples[0].update(
            accepted=False, errors=[message], validationIssues=[],
            syntax=[{"message": message, "utf16Start": 5, "utf16End": 6}],
        )
        diagnostic = {
            "severity": "error", "phase": "parse", "message": message, "start": 8, "end": 9,
        }
        self.native["examples"][0].update(validated=False, diagnostics=[diagnostic])

        def compare_ranges():
            return compare_validation(
                self.examples, self.library, self.native, self.native, syntax_controls=True,
                control_sources={"example.sysml": "é😀\r\n!"},
            )["examples"]

        report = compare_ranges()
        self.assertEqual(report["matching_syntax_ranges"], 1)
        self.assertEqual(report["differences"], [])

        diagnostic["start"] = 7
        report = compare_ranges()
        self.assertEqual(report["matching_syntax_rejections"], 1)
        self.assertEqual(report["matching_syntax_ranges"], 0)
        self.assertEqual(report["differences"][0]["pilot_syntax_ranges"][0]["start"], 8)

        self.examples[0]["syntax"][0]["utf16Start"] = 2
        with self.assertRaisesRegex(ValueError, "Invalid Pilot UTF-16 syntax range"):
            compare_ranges()

    def test_requires_the_same_projection_on_both_runtimes(self):
        wasm = copy.deepcopy(self.native)
        wasm["library"][0]["validated"] = False
        with self.assertRaisesRegex(ValueError, "Native and WASM validation projections differ"):
            compare_validation(self.examples, self.library, self.native, wasm)

    def test_link_ranges_distinguish_repeated_spellings_after_unicode(self):
        code = "org.eclipse.xtext.diagnostics.Diagnostic.Linking"
        message = "Couldn't resolve reference to Element 'x'."
        self.examples[0].update(errors=[message], syntax=[], validationIssues=[
            dict(severity="ERROR", code=code, message=message, utf16Start=start, utf16Length=1)
            for start in (3, 5)
        ])
        diagnostics = [
            dict(severity="error", phase="link", code=code, message=message, start=start, end=start + 1)
            for start in (6, 8)
        ]
        self.native["examples"][0]["diagnostics"] = diagnostics

        def compare_ranges():
            return compare_validation(
                self.examples, self.library, self.native, self.native, syntax_controls=True,
                control_sources={"example.sysml": "é😀x x"},
            )["examples"]

        report = compare_ranges()
        self.assertEqual(report["matching_link_ranges"], 2)
        self.assertEqual(report["differences"], [])

        diagnostics[1]["start"] = 6
        diagnostics[1]["end"] = 7
        report = compare_ranges()
        self.assertEqual(report["matching_issues"], 2)
        self.assertEqual(report["matching_link_ranges"], 0)
        self.assertEqual(report["differences"][0]["pilot_link_ranges"][1][2:], (8, 9))

    def test_semantic_ranges_associate_codes_with_utf16_locations(self):
        self.examples[0].update(syntax=[], validationIssues=[
            {**self.issue, "code": code, "utf16Start": start, "utf16Length": 1}
            for code, start in (("First", 3), ("Second", 5))
        ])
        diagnostics = [
            {**self.issue, "code": code, "phase": "check", "start": start, "end": start + 1}
            for code, start in (("First", 6), ("Second", 8))
        ]
        self.native["examples"][0]["diagnostics"] = diagnostics

        def compare_ranges():
            return compare_validation(
                self.examples, self.library, self.native, self.native, syntax_controls=True,
                control_sources={"example.sysml": "é😀x x"},
            )["examples"]

        report = compare_ranges()
        self.assertEqual(report["matching_semantic_ranges"], 2)
        self.assertEqual(report["differences"], [])

        diagnostics[0]["code"], diagnostics[1]["code"] = "Second", "First"
        report = compare_ranges()
        self.assertEqual(report["matching_issues"], 2)
        self.assertEqual(report["matching_semantic_ranges"], 0)
        self.assertEqual(report["differences"][0]["pilot_semantic_ranges"][0][3:], (6, 7))


if __name__ == "__main__":
    unittest.main()
