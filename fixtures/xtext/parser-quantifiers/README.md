# Nested parser quantifiers

The Xtext 2.38.0 observations cover all nine pairings of `?`, `*`, and `+`,
deeper parentheses, repeated assignments, and first-token predicates on
individual operands and on repeated groups. The shared Rust tests compare
admission, constructed models, token leaves on accepted inputs, and diagnostic
ranges and recovered models on rejected inputs. They also check that original quantifier spellings remain
available in the grammar origins. Four grammars check generator refusals,
including guarded repetition whose continuation begins with the same token,
within the same rule and across an explicitly typed fragment call.

Java generates and replays this comparison data. The native and WASM tests
consume the recorded JSON and execute the grammars through Intersect.

The [repeated-rule recovery observations](repeated-rule-recovery-observations.json)
cover 40 inputs across five grammars. A viable opening token can select the
first iteration of a required loop even when the called rule then fails to
match. Recovery retains that rule's syntax error and allows the loop to
continue to later items or its suffix. An input with no viable opening token
still reports the required-loop diagnostic. The controls cover top-level,
inline-choice, and nested repetitions and compare diagnostic text and ranges
and the recovered graphs for the required variants.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/parser-quantifiers/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository --work-dir /path/to/new-replay
```
