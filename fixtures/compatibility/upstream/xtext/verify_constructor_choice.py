"""Replay XConstructorCall cases using the shipped Xbase parser."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess


HERE = Path(__file__).resolve().parent
STACK = HERE.parents[2] / "xtext/full-generated-lexical/inputs/stack.json"


def require_digest(path, expected):
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"Dependency digest mismatch for {path}")


def xbase_classpath(cache, jar, version, xbase_digest):
    cache = cache.resolve()
    jar = jar or (
        cache / f"org/eclipse/xtext/org.eclipse.xtext.xbase/{version}"
        / f"org.eclipse.xtext.xbase-{version}.jar"
    )
    require_digest(jar, xbase_digest)
    classpath = [jar.resolve()]
    for entry in json.loads(STACK.read_bytes())["jars"]:
        dependency = cache / entry["path"]
        require_digest(dependency, entry["sha256"])
        classpath.append(dependency)
    return os.pathsep.join(map(str, classpath))


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--jdk", required=True, type=Path)
    args.add_argument("--maven-cache", required=True, type=Path)
    args.add_argument("--xbase-jar", type=Path)
    args = args.parse_args()

    fixture = json.loads((HERE / "XConstructorCall.observations.json").read_bytes())
    version = fixture["xtext"]
    assert version == "2.38.0" and fixture["entry"] == "XConstructorCall"
    classpath = xbase_classpath(
        args.maven_cache, args.xbase_jar, version, fixture["xbase_jar_sha256"]
    )

    expected = fixture["cases"]
    java = args.jdk.resolve() / "bin" / ("java.exe" if os.name == "nt" else "java")
    completed = subprocess.run([
        str(java), "--class-path", classpath,
        str(HERE / "ConstructorChoice.java"),
        *(case["text"] for case in expected),
    ], check=True, stdout=subprocess.PIPE, encoding="utf-8")
    for case, line in zip(expected, completed.stdout.splitlines(), strict=True):
        accepted, arguments, offsets = line.split("\t")
        assert accepted in ("true", "false"), line
        actual = {
            "text": case["text"],
            "accepted": accepted == "true",
            "arguments": arguments.split(",") if arguments else [],
            "syntax_offsets": [int(offset) for offset in offsets.split(",")] if offsets else [],
        }
        assert actual == case, (actual, case)
    print(f"Verified {len(expected)} constructor calls against Java Xtext {version}")


if __name__ == "__main__":
    main()
