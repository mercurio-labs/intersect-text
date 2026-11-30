# Datatype rule composition

Java Xtext 2.38.0 generated and executed seven grammars with 28 model inputs.
The observations cover direct and mutual recursion, hidden trivia inside
nested datatype tokens, empty matches at the end of input or before a suffix,
absent and resolved cross-references, and numeric, Boolean, or enum-valued
parser rules contributing raw spellings to an outer string. Two additional
grammars record Java generation failures for left recursion and a datatype
body calling an enum declaration. Enum cases import [enum.ecore](enum.ecore).
The other cases use the original imported Ecore and all cases use the
checksum-pinned generator stack from the
[datatype fragment corpus](../datatype-fragments/README.md).

Native Rust and WASM compare grammar admission, input acceptance, complete
stored-value graphs with references expressed as graph positions, and
syntax diagnostic messages and UTF-16 spans attached to source nodes. For
rejected inputs, document analysis is checked against the graph recovered by
Java, and transactional evaluation is checked to discard the partial model.

The [named-entry observations](nullable-entry.observations.json) call the
generated `entryRuleText` directly. Empty and hidden-only inputs succeed with
no value. Nonempty inputs preserve raw token spelling. Document analysis
also compares recovered values and diagnostic spans for invalid input.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/datatype-rules/observations.json \
  --nullable-entry-observations fixtures/xtext/datatype-rules/nullable-entry.observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```

The [raw entry code-unit observations](raw-entry-units-observations.json)
query named datatype entries whose hidden-token policies expose either half
of a supplementary character. NativeV82 returns `EntryValue::DatatypeUtf16`
when the result contains an isolated UTF-16 unit. Complete characters and
ordinary text use `EntryValue::Datatype`. A nullable scalar entry can succeed
with `EntryValue::Empty`. A required entry diagnoses EOF even when it returns
no text. The 14 cases compare accepted values and document
recovery, including partial values and syntax ranges that end inside a
supplementary character. The three default model entries exercise the same
grammar's unassigned calls.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/datatype-rules/raw-entry-units-model-observations.json \
  --scalar-entry-unit-observations fixtures/xtext/datatype-rules/raw-entry-units-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```

The [scalar entry recovery observations](scalar-entry-recovery-observations.json)
compare 48 named calls for required string, integer, nested, and scoped
datatype rules. The generated entry method supplies raw UTF-16 return values.
Xtext's public parser supplies syntax diagnostics, including EOF errors
missing from the direct method's node projection. The native and WASM tests
compare returned text, diagnostic messages and spans. The
[resource controls](scalar-entry-recovery-model-observations.json) also
compare seven default-entry inputs where these rules consume syntax for
an object rule.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/datatype-rules/scalar-entry-recovery-model-observations.json \
  --scalar-entry-unit-observations fixtures/xtext/datatype-rules/scalar-entry-recovery-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```

The [guarded named-entry observations](named-guarded-scalar-observations.json)
check 65 inputs across four datatype entries with automatic backtracking and
case-insensitive keywords. Failed inline first-token choices name the opening
token. A named entry's strict hidden policy can make trailing whitespace
visible at the EOF match. The diagnostic keeps that spelling, with its range
on the leaf that receives the error after the caller's hidden policy returns.
The replay checks both accepted and recovered raw UTF-16 returns, exact
diagnostics, and the grammar's default [model entry](named-guarded-scalar-model-observations.json).

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/datatype-rules/named-guarded-scalar-model-observations.json \
  --scalar-entry-unit-observations fixtures/xtext/datatype-rules/named-guarded-scalar-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```

The [fixed-lookahead observations](named-scalar-cutoff-observations.json)
extend the same named-entry comparison to 88 cases across four grammars.
They use one- and four-token lookahead, each with automatic backtracking
enabled and disabled. The inline guarded choice reports the opening token
when four-token lookahead rejects a later token with backtracking disabled.
The replay also checks the retained raw return and the four default
[model-entry controls](named-scalar-cutoff-model-observations.json).
Pass these two files to the same verifier.

The [long guarded-entry observations](named-long-scalar-observations.json)
add 176 cases across eight grammars with eight-token alternatives. The Java
generator uses inline choices at six-token lookahead and tables at seven,
eight, and default lookahead. With default lookahead, the table names the
rejected token even when keyword matching folds case and backtracking is
disabled. Its diagnostic still attaches to the decision's opening token.
The [model-entry controls](named-long-scalar-model-observations.json) run
with the same generator options. Pass both files to the same verifier.

The [distinct-ending observations](named-distinct-scalar-observations.json)
compare 156 named-entry cases across six grammars. Both guarded calls share
seven compiled tokens and expect different final punctuation. The Java
parser uses an inline choice at four-token lookahead and tables at default,
seven-, and eight-token lookahead. The table reports the rejected token while
the inline choice reports the opening token. The comparison also checks
recovered text, diagnostic spans, and six [model-entry controls](named-distinct-scalar-model-observations.json).

The [unequal-length observations](named-prefix-scalar-observations.json)
compare 864 named-entry cases across 36 grammars. The replay covers a full
predicate and a first-token predicate, each with the shorter and the longer
call first. With seven shared tokens, the generated choice is inline at
six-token lookahead and table-driven at seven. When a required caller
keyword repeats the longer call's extra token, it adds a shared lookahead
step. At default lookahead, five shared tokens plus that caller token
produce an inline choice, and six plus the caller token produce a table.
The called continuations add 288 cases. A datatype rule supplies the
caller keyword, or calls the same keyword rule twice. Five shared tokens
plus two called occurrences also produce a table. The comparison checks
verdicts, exact UTF-16 returns, and diagnostic messages and spans, plus
60 [model-entry controls](named-prefix-scalar-model-observations.json).
The added controls exercise both guarded entries through the document root.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/datatype-rules/named-prefix-scalar-model-observations.json \
  --scalar-entry-unit-observations fixtures/xtext/datatype-rules/named-prefix-scalar-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```

## Standard conversion after parameter specialization

The [Java observations](parameterized-converter-observations.json) cover
`ID` and `STRING` datatype parser rules with both Boolean arguments. NativeV82
retains the authored converter on the renamed specialization. The comparison
also covers a specialized `super::ID` call to a shadowed declaration, which
keeps its raw `EString` spelling. The shared native and WASM check exercises an
imported metamodel, inference, and replay of an inferred package with the new
converter metadata absent.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/datatype-rules/parameterized-converter-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

## Numeric datatype spellings

The [numeric observations](../scalar-assignment/numeric-spellings-observations.json)
compare 99 inputs across two generated grammars. An authored terminal accepts
the same spelling for the standard `INT` rule and ordinary `EIntegerObject`,
`EByte`, `ELong`, and `EFloat` datatype rules. Integer conversion accepts mixed
BMP decimal scripts and checks the declared width. Float conversion accepts
ASCII padding and hexadecimal floating-point notation. The comparison checks
35 successful models, 64 recovered models, and conversion diagnostic spans
on native Rust and WASM. Both runtimes use the existing Model scalar codecs.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/scalar-assignment/numeric-spellings-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```

The [exact scalar observations](../scalar-assignment/exact-scalars-observations.json)
add 74 cases for `EBigInteger`, `EBigDecimal`, `EByteArray`, and `EDate`.
The Java harness projects arbitrary integers, decimal coefficients and scales,
bytes, and date instants without floating-point or locale-dependent display
conversion. Its date formatter uses a US locale and UTC default zone. Use the
same replay command with the exact scalar observation file.

The local Model decimal codec checks the resulting scale after applying the
exponent. Five inputs require that correction, including `1.0e2147483649`,
which stores coefficient `10` at scale `-2147483648`. The maintained Model
pin reports conversion errors at those spellings. The local Model date codec
consumes spaces and tabs before a signed four-digit offset. Four date inputs
require that correction. The controls distinguish padded numeric offsets from
padded `GMT` spellings, line breaks, and Unicode spaces. The paired native and
WASM replays match 73 cases. The default Intersect date policy uses a fixed
UTC offset. Xtext resolves `CET` to a named zone and produces an instant one
hour earlier in the remaining case.

The [host date policy observations](../scalar-assignment/date-policy-observations.json)
compare 20 model cases for `EDate` and an imported date alias, through both
parser rules and terminals. The paired Text patch uses the date policy
installed in the caller's `ConversionRegistry`. The supplied resolver covers
the fixture's `CET`, `CEST`, and `CST` spellings. Numeric offsets bypass it and
an unrecognized zone uses the selected policy's prefix fallback. Strict parsing
and document analysis agree on the instant and preserve the imported alias
identity. The replay also supplies a second `CST` policy to the same grammar.
The [regional date observations](../scalar-assignment/date-policy-regional-observations.json)
add 12 cases with the reference zone set to `America/New_York`. The caller
selects the default offset from the local date fields, which exercises winter,
summer, the spring gap, and the autumn overlap. Explicit numeric and named
offsets take precedence over the regional default. The resolver is fixture
data for the compared dates.
The maintained Text lock still requires an updated Model revision.

```sh
python -B fixtures/xtext/scalar-assignment/verify_date_policy.py --model ../intersect-model
```

## Recursive datatype decisions

The [recursive observations](recursive-observations.json) cover 642 inputs across
108 generated parsers. They exercise optional calls, recursive lists, a local
`hidden()` policy, factored datatype and object rules, and choices resolved by
distinct prefixes, separate helpers, or a leading first-token predicate. The
shared native and WASM control compares verdicts, complete and recovered
models, and source spans.

The full-predicate controls include recursive operands that explicitly declare
the inherited set of hidden terminals in two different orders. The compiler
compares terminal membership across the effective grammar before using the
uniform-token proof. The cases include comments inside nested calls and after
returning to the caller. The separate
[scoped predicate observations](scoped-recursive-predicate-observations.json)
cover 36 inputs across four grammars. A leading full predicate can call a
productive recursive rule whose body and nested calls share one effective
hidden-token set. Each probe reads the opening token under the caller policy,
uses the callee policy for its operand, then restores the caller policy when
rewinding. The cases include narrower and broader hidden sets, mutual recursion,
and competing guards with different hidden sets.

[Mixed-scope observations](mixed-recursive-predicate-observations.json)
cover 35 inputs across four grammars. The same predicate can enter and leave
different policies at its actual recursive calls. Its ordinary choices
resolve within their rule and can inspect shared prefixes. The cases include
a predicate that resumes under its caller's policy to match a suffix.

[Competing-scope observations](competing-recursive-predicate-scopes.json)
cover eight inputs where a choice looks through calls to explicitly scoped
rules before selecting a branch. Ordinary lookahead reads under the current
rule's policy. The selected call then enters its own policy at the rule
boundary.

[Prefixed scoped predicate observations](prefixed-scoped-predicate-observations.json)
cover 32 inputs in four grammars where a full predicate matches a keyword
before entering its first scoped callee. The compiler discovers scopes
throughout the operand's exact graph. The cases cover an inherited rule
between the prefix and the scoped callee, two calls to a scoped rule in
the same operand, and a binary choice.

[Later scoped predicate observations](later-scoped-predicate-observations.json)
cover 46 inputs in four grammars with a full predicate after a nullable
fallback. The fallback takes its shared opening keyword. The later
predicate can select its branch on a distinct opening keyword. Inside
the probe, disjoint opening tokens select nullable choices and quantified
branches within the current scope. The cases cover `?`, `*`, and `+`
on recursively scoped helpers.

[Scoped nullable overlap observations](scoped-nullable-overlap-observations.json)
cover 62 inputs in seven grammars. A nullable choice or a repeat can share
its prefix with another alternative or with the caller's continuation.
The canonical predictor can look through the authored returns using the
current token policy. The selected predicate still executes to its exact
operand stop. Failed scoped probes restore the outer lookahead mark before
syntax recovery. The cases include longer prefixes and end-of-input recovery.

[Scoped nested guard observations](scoped-nested-guard-observations.json)
cover 61 inputs across six grammars. A scoped recursive operand can use
full or first-token predicates at its nested choices. Ordinary lookahead
continues under the current rule's policy, and a nested full probe can
enter and restore the policy of a called rule. The cases include competing
guards and calls that inherit or declare a hidden-token policy.

[Scoped suffix guard observations](scoped-suffix-guard-observations.json)
cover 126 inputs in 14 grammars. A full or first-token predicate after a
required token can be matched as part of its selected branch. The compiler
proves that every incoming path consumes a token, including paths through
optional syntax and rule returns. The guarded syntax still has to match.
The cases include terminal references, rule calls, and grouped alternatives.

[Scoped nullable suffix guard observations](scoped-nullable-suffix-guard-observations.json)
cover 106 inputs in ten grammars. A suffix predicate can match optional
syntax after a required prefix. The first-token proof stops at the
predicate's authored operand boundary so a following keyword cannot
supply its opening token. The cases cover nullable choices, iteration,
and calls with inherited or explicit hidden-token policies.

[Scoped outer quantifier observations](scoped-outer-quantifier-observations.json)
cover 109 inputs in eleven grammars that quantify full and first-token
predicates with `?`, `*`, or `+`. Full-predicate lookahead uses the scoped
plan, rewinds, then enters or exits the quantified body. The first required
`+` iteration checks its full predicate or first-token guard before parsing
the body, including when parentheses surround the guard. The cases include
recursively scoped helpers, different caller prefixes, and required syntax
after the guard's exact operand.

The [63 refusal cases](recursive-refusal.json) reach overlapping recursive
paths from two alternatives. They cover direct calls, optional and repeated groups,
helpers with mutual or independent recursion, and calls inside nested choices.
Optional, repeated, and alternative groups can differ in shape while still
exposing the same token path. The proof follows token-free transitions in each
branch independently. It first checks the local choice, then follows its
continuation if one branch can reach the join before another. The same check
compares entering or exiting an optional or repeated group. When both paths
return to a caller, they must agree on the return sites they share.
The refusal cases cover `?`, `*`, and `+`.
The admitted controls cover distinct recursive token paths, a guarded
optional group, a factored repetition, and nullable datatype calls whose
optional or repeated bodies are distinguished by a caller's suffix. Explicit
choices cover nullable alternatives and alternatives that consume the same
opening token. The oracle exercises continuations in the same rule and in
an authored caller.
When recursion overlaps a nullable alternative's continuation, a leading
whole-branch predicate can commit on the first token or the complete operand,
according to the authored operator. For a later predicate, the earlier
nullable branch takes precedence on first tokens shared with its authored
continuations. A token outside that intersection can still select the
guarded branch. The whole-group controls consume an opening token before a
recursive call, including when the competing caller recognizes that token
inside a called rule. The controls also cover distinct and shared leaf
prefixes, multiple callers, malformed recursive input, and recovered models.
A predicate on an opening prefix examines its authored operand. The
two-token prefix control distinguishes a full predicate, which can fall
through when the second token differs, from a first-token predicate, which
commits on the shared opening token.
In choices with three or more alternatives, the guarded and nullable branches
can share opening tokens while the other branches use separate tokens. Where
those other branches share a token, declaration order owns that token.
A later branch with a distinct token can still win. If earlier branches own
all its opening tokens, the compiler reports it as fully shadowed.
Multiple predicates with distinct opening tokens can resolve overlaps with
the same nullable branch. The controls combine full and first-token
predicates before, after, and on either side of that branch.
Two full predicates can also share an opening token when their mandatory
keyword sequences differ before either operand completes.
Overlapping token operands are tried in declaration order before
the nullable branch. The controls combine short and long full predicates
and first-token predicates. On shared tokens supplied by the nullable
branch's continuation, that branch also takes precedence over later guards.
Full operands can call helper rules or contain optional and repeated tokens.
The proof checks each path to the operand's authored end, follows calls back
to their return sites, and rules out cycles that consume no token. A guard
without its own recursive conflict can still participate on opening tokens
shared with a conflicting guard.
The operand can also call a self-recursive or mutually recursive rule.
The compiler checks that reentry consumes a token and that the called rule
has a returning path independent of the recursion summary. It distinguishes
empty and consuming returns, including a nullable called rule inside an
operand with mandatory delimiters. The runtime follows the actual call frames.
Two caller decisions share an identifier leaf. Their pinned generation replay
checks ANTLR diagnostic 202 and the parser's verdicts, recovered values, and
source spans. A bounded exact lookahead pass can find the shared end path
before projected prediction explores recursive continuations. The ordered
proof still requires each branch to win and stops extending a sole branch
after finding its complete win.
The proof follows actual returns through finite helpers, including when a
helper recognizes tokens spelled out in the competing branch. It also follows
different wrappers into a common recursive rule when the wrappers themselves
are outside that cycle. A first-token or full predicate can expose the same
recursive call after a matched token, including inside an optional group or
helper. Model actions
consume no tokens, and a predicate reached after an action is inside the
branch. The pinned Xtext generator reports ANTLR error 211 for unresolved
recursive overlap and error 201 for the fully shadowed sibling alternative.
NativeV82 identifies the conflict before exhausting recursive lookahead.
Different recursive entries can also conflict when both reach reentry after
the same nonempty token sequence. The bounded witness search follows
intermediate rules in mutually recursive cycles, with their actual return
states. It also covers cycles of different lengths when their token paths
realign. The admitted controls cover a factored choice, recursive branches
with different tokens, and cycles of unequal length whose token paths diverge.
The search charges the existing compiler budget. The ordinary predictor
handles inconclusive searches.
The first fixture previously took about 63 seconds to exhaust the default budget.

The [full-predicate observations](recursive-predicate-observations.json) cover
64 inputs across 16 generated parsers, including optional and repeated
recursion, multiple calls, object construction, and lexer terminals. A full
predicate on the earlier branch can select it after recognizing its entire operand.
If it fails, the plain branch handles recovery for the shared prefix. When the
predicate is later and both branch graphs match up to their distinct final
tokens, the earlier branch owns the shared prefix. A token that distinguishes
the branches before the call lets each branch win on its own inputs. The native
and WASM control compares bounded and unbounded evaluation, document recovery,
constructed models, and token and diagnostic spans.

Replay each file by passing its path to `--observations` in the command above.
