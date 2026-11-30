"""Rebind the generated Xtext parser to GEF's original HTML label lexer."""

import argparse
from base64 import b64encode
import json
import os
from pathlib import Path
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
GRAMMAR = "org.eclipse.gef.dot.internal.language.DotHtmlLabel"
PACKAGE = "org/eclipse/gef/dot/internal/language"
LEXER = "CustomInternalDotHtmlLabelLexer"
RUNTIME = "intersect.oracle.FullRuntime"
PROVIDER = "oracle.provider.terminalSpellings.TerminalSpellingsPackage"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path, required=True,
                        help="generated directory from the HTML-label Xtext replay")
    args = parser.parse_args()
    generated = args.generated.resolve()
    recorded = json.loads((generated / "commands.json").read_text())
    commands = [row["command"] for row in recorded
                if row["command"][3:4] == [RUNTIME]]
    expected = json.loads((HERE / "custom-lexer-observations.json").read_text())
    if [command[4:] for command in commands] != [
        [PROVIDER, GRAMMAR, b64encode(row["text"].encode("utf-8")).decode("ascii")]
        for row in expected
    ]:
        raise AssertionError("Expected the generated oracle for the pinned HTML-label cases")

    java, _, classpath = commands[0][:3]
    javac = str(Path(java).with_name("javac"))
    with tempfile.TemporaryDirectory(prefix="intersect-gef-html-lexer-") as tmp:
        output = Path(tmp)
        subprocess.run([java, "-cp", classpath, "org.antlr.Tool", "-o", tmp,
                        f"{LEXER}.g"], cwd=HERE, check=True, timeout=60)
        parser_tokens = (generated / GRAMMAR / "src-gen" / PACKAGE
                         / "parser/antlr/internal/InternalDotHtmlLabelParser.tokens")
        lexer_tokens = output / f"{LEXER}.tokens"
        if sorted(parser_tokens.read_text().splitlines()) != sorted(lexer_tokens.read_text().splitlines()):
            raise AssertionError("Custom lexer and generated parser token IDs differ")
        subprocess.run([javac, "-cp", classpath, "-d", tmp,
                        str(HERE / "DotHtmlLabelRuntimeModule.java"),
                        str(output / f"{LEXER}.java")], check=True, timeout=60)
        for command, baseline in zip(commands, expected, strict=True):
            run = subprocess.run([java, "-cp", tmp + os.pathsep + classpath, *command[3:]],
                                 capture_output=True, text=True, check=True, timeout=60)
            result = json.loads(run.stdout.strip().splitlines()[-1])
            if not result["lexer"]["through_eof"]:
                raise AssertionError(f"Incomplete custom lexer result for {baseline['text']!r}")
            actual = dict(
                text=result["text"],
                accepted=result["resource"]["accepted"],
                model=result["resource"]["model"],
                syntax_diagnostics=result["parser"]["errors"],
                token_types=[token["name"] for token in result["lexer"]["tokens"]
                             if token["name"] != "EOF"],
            )
            if actual != baseline:
                raise AssertionError((baseline, actual))
    print(f"Verified {len(expected)} Java HTML-label cases with the original GEF lexer")


if __name__ == "__main__":
    main()
