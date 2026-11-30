"""Replay feature-call flags before and after Xbase resolves the feature links."""

import argparse
import json
import os
from pathlib import Path
import subprocess

from verify_constructor_choice import HERE, xbase_classpath


def observe(java, classpath, texts):
    completed = subprocess.run([
        str(java), "--class-path", classpath, str(HERE / "FeatureCallFlags.java"), *texts,
    ], check=True, stdout=subprocess.PIPE, encoding="utf-8")

    flags = {"-": None, "true": True, "false": False}
    cases = []
    for line in completed.stdout.splitlines():
        phase, *fields = line.split("\t")
        if phase == "case":
            (index,) = fields
            assert int(index) == len(cases)
            cases.append({
                "text": texts[int(index)],
                "initial": [],
                "linked": [],
                "reset": [],
                "relinked": [],
            })
            continue
        kind, name, package_fragment, type_literal, static_receiver, target = fields
        cases[-1][phase].append({
            "kind": kind,
            "name": name,
            "packageFragment": flags[package_fragment],
            "typeLiteral": flags[type_literal],
            "staticWithDeclaringType": flags[static_receiver],
            "target": None if target == "-" else target,
        })
    assert len(cases) == len(texts)
    for case in cases:
        assert case.pop("reset") == case["initial"], case["text"]
        assert case.pop("relinked") == case["linked"], case["text"]
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", required=True, type=Path)
    parser.add_argument("--maven-cache", required=True, type=Path)
    parser.add_argument("--xbase-jar", type=Path)
    args = parser.parse_args()

    fixture = json.loads((HERE / "XbaseFeatureCallFlags.observations.json").read_bytes())
    version = fixture["xtext"]
    assert version == "2.38.0"
    classpath = xbase_classpath(
        args.maven_cache, args.xbase_jar, version, fixture["xbase_jar_sha256"]
    )
    java = args.jdk.resolve() / "bin" / ("java.exe" if os.name == "nt" else "java")
    expected = fixture["cases"]
    actual = observe(java, classpath, [case["text"] for case in expected])
    for observation, case in zip(actual, expected, strict=True):
        assert observation == case, (observation, case)
    print(f"Verified {len(expected)} feature-call flag cases against Java Xtext {version}")


if __name__ == "__main__":
    main()
