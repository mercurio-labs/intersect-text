# EOF and nullable terminals

Ten clean Xtext 2.38.0 grammars exercise EOF-only terminals, EOF in alternatives
and fragments, terminals ending at EOF after consuming text, nullable helper
rules, and a nullable terminal competing with a consuming one. Physical EOF
ends tokenization without publishing a named terminal token.

On input `b`, the generated lexer for `OrdinaryNullable` repeatedly matched
without consuming input and the Java probe timed out after 15 seconds. The
shared native/WASM test checks that ordinary evaluation rejects the stalled
match and document analysis advances with a lexical issue. This probe is
excluded from the Java replay, which compares the 39 completed cases.

The [ordinary EOF decision observations](decision-observations.json) compare
141 inputs across 14 grammars with no generator errors. Token prediction and
terminal-local prediction can look through EOF to compare competing paths.
The selected matcher checks the actual input boundary. The cases cover EOF
before required, optional, and repeated suffixes, fragment calls, and
competing terminals where declaration order determines which body commits.
The shared tests compare parse verdicts, constructed and recovered models,
leaf and issue ranges, and the lexical error messages in two suffix grammars.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/eof-terminals/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

Use `decision-observations.json` with the same verifier to replay the newer cases.
