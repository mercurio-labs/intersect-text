# Nested terminal quantifiers

The Xtext 2.38.0 corpus covers every pairing of `?`, `*`, and `+`, deeper
parenthesis nesting, and repetition of a grouped set. The native and WASM
controls compare models and token leaves on accepted inputs, and diagnostic
ranges and recovered models on rejected inputs.

Three further grammars exercise nullable repetition over a sequence, an
alternative, and a rule call. The generator refuses all three. The replay
checks the generator diagnostics, and the Rust control checks admission.

The [sequence exit observations](sequence-exit-observations.json) cover 300
inputs across 20 grammars. The quantified body and the suffix can start with
the same fixed prefix, including across terminal fragment calls. In these
overlapping decisions, the generated lexer leaves the input to the suffix
if lookahead runs out before choosing a branch. A required repetition still
reports a missing first iteration.

The [nested boundary observations](nested-boundary-observations.json) cover
154 inputs across 11 executable grammars with embedded alternatives, EOF,
and nullable suffixes. A twelfth grammar verifies the generator refusal of
an unreachable repeated alternative containing an Until expression.

The [shared loop observations](shared-loop-observations.json) cover 240 inputs
across 12 grammars, including fragment calls, ranges, and negated sets. For
`'@' ('a' 'b'* 'c')? 'a' 'b'* 'x'` and `model @abb`, both implementations
report spans `[6, 8)` and `[8, 10)` after failing at the optional decision.

The [full lookahead observations](full-lookahead-observations.json) cover
268 inputs across 16 grammars. A shared loop can keep the choice unresolved.
A long fixed prefix can also require full lookahead. In both cases, an
unmatched decision reports its failure at the group entry. The controls
include loops on only one side and fixed prefixes on either side of the
generator's ten-state threshold.

The [branching lookahead observations](branching-lookahead-observations.json)
cover 119 inputs across seven grammars. They vary the number of prefixes a
decision can follow at the same depth and exercise explicit EOF in the body
and in the suffix.

Run the replay once for each observations file with a fresh work directory.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/terminal-quantifiers/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository --work-dir /path/to/new-replay
```
