"""Generate the unchanged Domainmodel parser and replay its construction oracle."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from verify_constructor_choice import HERE, xbase_classpath


INPUTS = HERE.parents[2] / "xtext/full-generated-lexical/inputs"
GRAMMAR = "org.eclipse.xtext.example.domainmodel.Domainmodel"

LANGUAGE = f"""
    language = StandardLanguage {{
      name = "{GRAMMAR}"
      fileExtensions = "dmodel"
      referencedResource = "platform:/resource/org.eclipse.xtext.xbase/model/Xbase.genmodel"
      serializer = {{ generateStub = false }}
      validator = {{ generateDeprecationValidation = false }}
    }}
"""

def replay(work, jdk, classpath, cases, links, control_flow=(), type_links=()):
    source_root = work / "src"
    grammar = source_root / (GRAMMAR.replace(".", "/") + ".xtext")
    grammar.parent.mkdir(parents=True)
    original = (HERE / "Domainmodel.xtext").read_bytes()
    grammar.write_bytes(original)

    workflow = work / "Generate.mwe2"
    workflow.write_text((INPUTS / "Generate.mwe2.template").read_text().replace(
        "fragment-runtime-oracle", "domainmodel-oracle"
    ).replace("@LANGUAGES@", LANGUAGE))
    suffix = ".exe" if os.name == "nt" else ""
    java = jdk / "bin" / f"java{suffix}"
    javac = jdk / "bin" / f"javac{suffix}"
    subprocess.run([
        java, "-cp", os.pathsep.join((str(source_root), classpath)),
        "org.eclipse.emf.mwe2.launch.runtime.Mwe2Launcher", workflow.as_uri(),
        "-p", f"rootPath={work}",
    ], cwd=work, check=True)
    assert grammar.read_bytes() == original

    inferrer = grammar.parent / "jvmmodel/DomainmodelJvmModelInferrer.java"
    inferrer.parent.mkdir(exist_ok=True)
    inferrer.write_bytes((HERE / "DomainmodelJvmModelInferrer.java").read_bytes())
    generated = work / "src-gen"
    sources = sorted([*source_root.rglob("*.java"), *generated.rglob("*.java")])
    classes = work / "classes"
    classes.mkdir()
    subprocess.run([
        javac, "-encoding", "UTF-8", "-cp", classpath, "-d", classes, *sources,
        HERE / "DomainmodelConstruction.java", HERE / "DomainmodelLibraryLinks.java",
        INPUTS / "TerminalNegationOracle.java",
    ], cwd=work, check=True)
    for oracle, options, rows in [
        ("DomainmodelConstruction", [], cases),
        ("DomainmodelConstruction", ["--authored-references"], control_flow),
        ("DomainmodelLibraryLinks", [], links),
        ("DomainmodelLibraryLinks", ["--type-references"], type_links),
    ]:
        output = subprocess.check_output([
            java, "-cp", os.pathsep.join((str(classes), str(generated), classpath)),
            f"intersect.oracle.{oracle}", *options, *(row["text"] for row in rows),
        ], cwd=work, encoding="utf-8")
        for expected, line in zip(rows, output.splitlines(), strict=True):
            observed = json.loads(line)
            assert observed == expected, (expected, observed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", type=Path, required=True)
    parser.add_argument("--maven-cache", type=Path, required=True)
    parser.add_argument("--xbase-jar", type=Path)
    args = parser.parse_args()
    inventory = json.loads((HERE / "Domainmodel.derived-features.json").read_bytes())
    cases = json.loads((HERE / "Domainmodel.observations.json").read_bytes())
    control_flow = json.loads((HERE / "Domainmodel.control-flow.json").read_bytes())
    links = json.loads((HERE / "DomainmodelLibraryLinks.observations.json").read_bytes())
    type_links = json.loads((HERE / "Domainmodel.type-links.json").read_bytes())
    classpath = xbase_classpath(
        args.maven_cache, args.xbase_jar, inventory["xtext"], inventory["xbase_jar_sha256"],
    )
    with TemporaryDirectory(prefix="intersect-domainmodel-java-") as directory:
        replay(Path(directory), args.jdk.resolve(), classpath, cases, links, control_flow, type_links)
    print(f"Verified {len(cases) + len(control_flow)} Domainmodel syntax/construction "
          f"and {len(links) + len(type_links)} library-link cases")
