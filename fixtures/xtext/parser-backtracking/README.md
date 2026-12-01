# Xtext parser backtracking

The paired observations use the same authored grammars with Eclipse Xtext
2.38.0 and JDK 21.0.6+7. The configured runs set `backtrack = true` in the
runtime parser generator. The remaining parser generator options retain their defaults
except for the paired case-insensitive control.

- Two shadowed alternatives and the case-insensitive shadow fail generation
  with ANTLR error 201 in the default mode. With backtracking enabled, the
  parser commits the first successful alternative and assigns its model slots.
- Two decisions with shared recursive prefixes fail generation with ANTLR
  error 211 in the default mode. Both produce executable parsers with the
  option enabled. Their models expose the selected recursive branch.
- In `BacktrackRecursiveBranches`, the input `value!` commits to `Plain` and
  reports the trailing `!` at the entry boundary. On `((value!))`, the
  punctuation is inside the speculative call, so the parser selects `Marked`.
- The assigned `Choice` rule in `BacktrackCallerFollow` consumes `a end` in
  both modes. The entry then reports the missing second `end` and preserves
  the constructed child. ANTLR reports error 202 during generation in both
  modes and still emits runnable Java.
- The default and configured runs agree on all other shared runtime cases,
  including explicit FIRST-token predicates and action-selected model types.

The native and WASM suites compare default compilation and configured
NativeV82 inference with the oracle. Configured cases select
`GeneratorOptions { parser_backtracking: true, ..Default::default() }` through
`InferenceRequest::compile_with_generator_options` and round trip through
source-authoritative inference archives. The 57 configured observations include
an overlapping choice with three branches and a longer shared recursive prefix.
The option admits shadowed alternatives with a checked ordered choice and
recursive choices with a checked local speculation boundary.

`ordinary-observations.json` adds 17 cases over an imported Ecore metamodel.
They exercise inherited rules, parameter specialization, recursive choices
and the combination of backtracking with case-insensitive keywords.
`ordinary::compile_with_generator_options` selects the option for NativeV82.
`distribution::build_bundle_with_generator_options` records it with the
original bundle in the ordinary source archive.

The two `quantifiers-*-observations.json` files cover three recursive
enter-or-exit decisions using `?`, `*`, and `+`. Default Xtext refuses all
three with error 211. The 21 configured cases verify that each decision
speculates over one body iteration. For example, on `before x!` the optional
body consumes `before` and leaves `x!` for its caller, while the star
speculates again and consumes `x` before the mandatory suffix reports an
error. The plus has a mandatory first iteration before its speculative edge.

The `nullable-*-observations.json` files cover 74 configured cases and
four default-mode refusals. A nullable arm can use its own starter tokens and
the tokens that follow the choice in authored callers. EOF can also select it
where its rule has a standalone entry wrapper and the local continuation can
finish empty. A parser fragment uses the authored continuations of its calls.
On a shared token, a trailing nullable arm with a different lookahead leaves
both recursive candidates subject to speculation. If both fail, the choice
reports a syntax error and preserves the model created before the choice.

The nested controls run an outer speculative decision through an inner nullable
decision in rules named `AChoice` and `ZChoice`. The compiler binds local
decision boundaries before checking the probe bodies, so both rule-name orders
can use the same syntax-only probes.

Other generator options and untested combinations remain open.

The oracle replays each observations file through `../datatype-fragments/verify.py`.
Pass the file with `--observations` and choose a fresh `--work-dir` outside the
fixtures directory.
