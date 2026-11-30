# Datatype fragments

The five grammars and 18 model inputs in `observations.json` ran through Java
Xtext 2.38.0 generation, Java compilation, and XtextResource loading on Temurin
21.0.6+7. The grammars import the unchanged metamodel in
[full-generated-lexical](../full-generated-lexical/inputs/multichar/imported.ecore)
and inherit Eclipse's Common Terminals. The fixture records resource acceptance,
class identities and stored values, including the graphs recovered by Java on rejected
inputs.

The oracle used the [existing generator producer](../full-generated-lexical/produce.py)
with these five authored grammars and the producer's checksum-pinned Java
dependencies. The Rust and WASM tests compile the exact grammar strings and
compare acceptance, the complete stored-value graph, and syntax diagnostic
messages and UTF-16 spans attached to source nodes. For rejected inputs,
document analysis is checked against the graph recovered by Java, and
transactional evaluation is checked to discard the partial model.

Replay every case with the pinned Maven cache and a Java 21 JDK. The work
directory must be new and outside the fixtures directory. The replay retains the
generated parsers and complete resource observations there.

The raw parser projection uses the generated parser's default entry, the
same selection used for XtextResource loading. The parser fragment controls
exercise an entry named `Entry` with and without a later rule named `Model`.
Explicit scalar entry probes select their requested rule by name.
[Parser fragment controls](../terminal-overrides/README.md#parser-fragment-overrides)

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```

Pass `--observations fixtures/xtext/datatype-fragments/implicit-observations.json`
to replay the six grammars that omit explicit fragment return types. The
cases cover scalar and object inference, calls to typed scalar rules, and
refusals for an unresolved implicit object type and an assigned fragment call.

Use `--observations fixtures/xtext/datatype-fragments/wildcard-observations.json`
for wildcard fragments called from distinct imported classes, including a
nested call. The refusal cases cover a missing caller feature and the use of
a wildcard fragment as an assigned value.

Use `--observations fixtures/xtext/datatype-fragments/shared-delimiter-observations.json`
to replay a datatype rule whose predicated repetition and caller both start
with a colon. The 67 cases compare ordinary names, patterns, hidden tokens,
recovery graphs, and exact diagnostics. If two alternatives share a
repeating prefix, an error can name a later token or end of input while the
range remains at the choice entry. The finite-prefix controls name the
opening token when later lookahead fails. Other choices repeat a word
before distinct required suffixes and exercise the same diagnostic behavior
without a syntactic predicate. The cases include three rule calls, two
repeating calls after an inline branch, and repeats written inline. The
disjoint-repeat controls exercise recovery after the parser has selected a
branch. Native and WASM tests also replay the retained language package.
