"""Regenerate the inherited grammar pair and invoke its generated entries."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys


HERE = Path(__file__).resolve().parent
STACK = HERE.parent / "full-generated-lexical"


def generate(work, jdk, cache, base="Base.xtext", authored=None):
    producer = work / "fixtures/xtext/named-retained-entries"
    inputs = producer / "inputs"
    case = inputs / "retained"
    case.mkdir(parents=True)
    for name in ("BuildProvider.java", "FullRuntime.java", "produce.py"):
        shutil.copyfile(STACK / name, producer / name)
    for name in ("Generate.mwe2.template", "MetamodelOracle.java", "RuntimeOracle.java",
                 "TerminalNegationOracle.java", "stack.json"):
        shutil.copyfile(STACK / "inputs" / name, inputs / name)
    shutil.copyfile(STACK / "inputs/multichar/imported.ecore", case / "imported.ecore")
    sources = []
    for name in ("Base", "Child"):
        filename = name + ".xtext"
        if authored is None:
            shutil.copyfile(HERE / (base if name == "Base" else filename), case / filename)
        else:
            (case / filename).write_bytes(authored[name.lower()].encode("utf-8"))
        sources.append({"grammar": "audit." + name, "file": filename})
    cases = [{"id": "retained", "entry": "audit.Child", "sources": sources,
              "inputs": ["root parent", "root child"]}]
    (inputs / "cases.json").write_text(json.dumps(cases))
    pins = {path.relative_to(inputs).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in inputs.rglob("*") if path.is_file()}
    (inputs / "pins.json").write_text(json.dumps(pins))
    output = work / "generated"
    subprocess.run([sys.executable, "-B", str(producer / "produce.py"), "--output", str(output),
                    "--jdk", str(jdk), "--maven-cache", str(cache)], check=True)
    [report] = json.loads((output / "observations.json").read_bytes())
    assert report["generation"] == {"exit_code": 0, "source_unchanged": True}
    assert report["compilation"] == {"exit_code": 0}
    return output


def verify_catalog(output, expected):
    parser = output / "retained/src-gen/audit/parser/antlr/internal/InternalChildParser.java"
    methods = sorted(re.findall(r"public final [^\n]+ (entry\w+)\(", parser.read_text()))
    assert methods == expected, (methods, expected)


def verify_entries(output, cases):
    commands = json.loads((output / "commands.json").read_bytes())
    runtime = next(row["command"] for row in commands
                   if row["command"][3:4] == ["intersect.oracle.FullRuntime"])
    java = Path(runtime[0])
    javac = java.with_name("javac" + java.suffix)
    adapter = output / "named-entry-adapter"
    adapter.mkdir()
    original = (HERE.parent / "parameter-entry-contexts/ScalarEntryOracle.java").read_text()
    # Use the same initialized parser adapter. Select the explicit generated
    # method so the inherited entry can be observed alongside the usual entries.
    lookup = 'getMethod("entryRule"+args[2])'
    assert original.count(lookup) == 1
    oracle = adapter / "ScalarEntryOracle.java"
    oracle.write_text(original.replace(lookup, "getMethod(args[2])"))
    subprocess.run([str(javac), "-cp", runtime[2], "-d", str(adapter), str(oracle)], check=True)
    classpath = os.pathsep.join((str(adapter), runtime[2]))
    for expected in cases:
        process = subprocess.run(
            [str(java), "-cp", classpath, "intersect.oracle.ScalarEntryOracle",
             *runtime[4:6], expected["method"], expected["text"]],
            check=True, capture_output=True, encoding="utf-8",
        )
        observed = json.loads(process.stdout)
        assert observed["exception"] is None, observed
        assert observed["value"] == expected["value"], (observed, expected)
        assert [[issue["start"], issue["end"]] for issue in observed["errors"]] == expected["syntax_spans"]
    print(f"Verified {len(cases)} retained and effective parser entry cases")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", required=True, type=Path)
    parser.add_argument("--maven-cache", required=True, type=Path)
    parser.add_argument("--work-dir", required=True, type=Path)
    args = parser.parse_args()
    work = args.work_dir.resolve()
    if work.is_relative_to(HERE.parents[1]):
        parser.error("--work-dir must be a new directory outside fixtures")
    work.mkdir(parents=True)
    jdk, cache = args.jdk.resolve(), args.maven_cache.resolve()
    verify_entries(generate(work, jdk, cache), json.loads((HERE / "observations.json").read_bytes()))
    verify_catalog(generate(work / "retained-only", jdk, cache, base="RetainedOnlyBase.xtext"),
                   ["entryRuleRoot", "entrySuperPick"])
    for fixture in ("qualified-specializations.json", "implicit-reference-specializations.json"):
        for case in json.loads((HERE / fixture).read_bytes()):
            output = generate(work / case["id"], jdk, cache, authored=case)
            verify_catalog(output, case["methods"])
            if case["runs"]:
                verify_entries(output, case["runs"])
