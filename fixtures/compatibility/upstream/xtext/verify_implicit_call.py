"""Replay implicit Xbase containment and its relinking lifecycle."""

import argparse
import json
import os
from pathlib import Path
import subprocess

from verify_constructor_choice import HERE, xbase_classpath


def observe(java, classpath, inputs):
    arguments = [part for case in inputs for part in (case["text"], case["feature"])]
    result = subprocess.run([
        str(java), "--class-path", classpath, str(HERE / "ImplicitCall.java"), *arguments,
    ], check=True, stdout=subprocess.PIPE, encoding="utf-8")
    observed = []
    for case, line in zip(inputs, result.stdout.splitlines(), strict=True):
        kind, target, first, receiver = line.split("\t")
        observed.append({
            "text": case["text"], "feature": case["feature"], "kind": kind, "target": target,
            "implicitFirstArgument": None if first == "-" else first,
            "implicitReceiver": None if receiver == "-" else receiver,
        })
    return observed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", required=True, type=Path)
    parser.add_argument("--maven-cache", required=True, type=Path)
    parser.add_argument("--xbase-jar", type=Path)
    args = parser.parse_args()
    fixture = json.loads((HERE / "XbaseImplicitCall.observations.json").read_bytes())
    version = fixture["xtext"]
    assert version == "2.38.0"
    classpath = xbase_classpath(args.maven_cache, args.xbase_jar, version, fixture["xbase_jar_sha256"])
    java = args.jdk.resolve() / "bin" / ("java.exe" if os.name == "nt" else "java")
    expected = fixture["cases"]
    for actual, case in zip(observe(java, classpath, expected), expected, strict=True):
        assert actual == case, (actual, case)
    print(f"Verified {len(expected)} implicit call cases against Java Xtext {version}")


if __name__ == "__main__":
    main()
