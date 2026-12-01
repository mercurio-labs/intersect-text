# Terminal delimiter expressions

These nine grammars use Xtext 2.38.0 terminal `Until` expressions with ranges,
negated sets, optional and repeated tails, nested `Until` operands, fragments,
and a wildcard followed by a required suffix. Two grammars also check negated
fragment calls whose bodies contain grouped or mixed-length literals.
`NegatedSetCall` uses executable output produced after the generator reported
an ANTLR error. The replay checks that error alongside its model observations.

The native and WASM control compares accepted models and token leaves, and
diagnostic ranges and recovered models on rejected input. Expected character
sets are recorded independently of the diagnostic text.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/terminal-delimiters/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

## Quantified scans

The [quantifier observations](until-quantifier-observations.json) cover 75
inputs across 13 generated grammars. A quantifier on an `Until` expression
alone, even inside singleton parentheses, leaves one required scan.
Quantifiers on groups containing additional elements and on negated sets
still apply. The other cases combine a scan with an overlapping required
suffix or a delimiter alternative that starts with a negated set. Native
Rust and WASM compare parse verdicts, complete and recovered models, leaf
ranges, and syntax issue ranges.

The [EOF delimiter observations](until-eof-observations.json) compare
130 inputs across 13 generated grammars and eight generation refusals.
NativeV82's lexical prediction can continue past an inline `EOF` to
consider a required suffix. After committing, the matcher checks the
actual end of input. A consuming alternative can stop a scan before a
nullable delimiter's suffix, and competing terminals keep declaration
priority. The controls compare successful and recovered models, leaf
ranges, and syntax issue ranges. They also cover refused zero-width scans
and refused nullable delimiter fragments.

The [fragment EOF observations](until-eof-fragment-observations.json)
compare 134 inputs across 14 generated grammars and one generation refusal.
The cases exercise nested calls, fragment alternatives, malformed suffixes,
and fragments ending in EOF. The called delimiter commits using its own
lookahead. The caller matches any following suffix after the fragment
returns. A fragment ending in EOF still checks the source boundary after
commitment. Both engines refuse the tested nullable fragment even when
its caller supplies a consuming suffix. Replay any observation file with
the command above.

## Chained scans

The [chained scan observations](chained-scan-observations.json) compare 236
inputs across twelve generated grammars and six generation refusals. When
the choices to continue and exit a scan reach the same following scan,
nongreedy prediction exits. The following scan then owns recognition and
recovery of the remaining token. The controls exercise adjacent scans,
optional and repeated intervening groups, fragment calls, and recursion
around a scan. The refusal controls cover a shadowed scan and recursive
calls inside the delimiter decision. Native Rust and WASM compare grammar
admission, complete and recovered models, and exact syntax diagnostics.

The [scan suffix observations](scan-suffix-observations.json) compare 264
inputs across twelve generated grammars. They cover required and optional
suffixes, repeated literals and sets, a fragment with a repeated literal,
a wildcard loop, and an EOF alternative. The scan exits when both choices
reach the same continuation state. Truncated recursive calls still require
a commitment proof. A wildcard loop with a required suffix stops at the
first matching suffix. The EOF control for a required character set also
compares the exact compact and document messages.

The [EOF and fragment suffix observations](scan-suffix-eof-observations.json)
compare 54 inputs across six grammars. A required one-unit fragment can
finish its own decision before later elements of the suffix. For example,
`@#x?##!` reports the mismatch at `?` when the suffix starts with the
required fragment. The inline set and the set with an embedded fragment
call can both scan ahead to the later delimiter. Compact evaluation and
document analysis compare diagnostics, source ranges, and model results.

The [fragment boundary observations](scan-suffix-fragment-observations.json)
extend this to 51 inputs across eight grammars. The scan can commit when a
following fragment returns after a literal, a choice, or a repetition.
The controls include a literal prefix before the call, consecutive fragment
calls, and an equivalent inline literal. A nullable call can return without
consuming input and still commit after the consumed delimiter. Compact
evaluation and document analysis compare the resulting model and recovery.

The [prefix and EOF observations](scan-suffix-prefix-observations.json)
add 40 inputs across eight grammars. A fragment can commit after a character
set, a grouped choice, a repetition, or an optional prefix has matched.
The tests exercise alias calls and compare direct and fragment-bound
spellings followed by EOF.

The [nested fragment observations](scan-suffix-nested-fragment-observations.json)
add 40 inputs across eight grammars. The scan follows the chosen branch
through a required group, an optional group, or the first occurrence of
a repeated group. A branch that calls a fragment can commit at its return,
including before the rest of that branch. A sibling with an inline
spelling can continue scanning to a later delimiter. The replay compares
acceptance, exact diagnostics and ranges, and recovered models.

The [quantified call observations](scan-suffix-quantified-call-observations.json)
add 44 inputs across eight grammars. A fragment return can commit the scan
after a wildcard, a negated set, or a nested scan. Optional and repeated
fragment calls can commit after the first completed call. The surrounding
suffix still controls skipped calls and later iterations. Quantified
recursive calls use the recursive scan decision. Compact
evaluation and document analysis compare exact messages, source ranges,
acceptance, and recovered models.

The [consecutive call observations](scan-suffix-consecutive-call-observations.json)
compare 52 inputs across six executable grammars. A scan can commit at a
later fragment return when an earlier optional or repeated fragment is
skipped. The cases include grouped calls, fragments with an overlapping
opening character, and a control with an inline optional literal. Native
and WASM compare acceptance, exact diagnostics and ranges, and recovered models.

The [branch fallthrough observations](scan-suffix-branch-fallthrough-observations.json)
compare 129 inputs across 15 executable grammars. A required choice or group
can reach a later fragment through an inline branch. A repeated group can
also reach a committing fragment in a later iteration. The replay includes
choices that act as character sets, shared opening characters, and EOF in
the suffix. Compact evaluation checks exact diagnostics and source ranges.
Document analysis also checks recovered models.

The [EOF branch observations](scan-suffix-eof-branch-observations.json)
compare 90 inputs across eight executable grammars. Lookahead can reach a
later fragment through a branch that bypasses an EOF assertion. Committed
recognition still enforces that assertion. The replay also compares nested
scans with inline delimiters and called delimiters, including diagnostics
when the input ends after the nested scan.

The [nested delimiter observations](scan-suffix-nested-delimiter-observations.json)
compare 116 inputs across ten executable grammars. A nested scan can expose
a fragment return inside a grouped delimiter, including a call reached
after an inline prefix or through a called delimiter's body. Branches that
form a character set can reach the outer suffix without committing to an
individual member. The additional three-level scan passes Xtext validation
and fails ANTLR generation with error 201. Intersect admits that grammar.

The [quantified nested delimiter observations](scan-suffix-nested-quantifier-observations.json)
compare 155 inputs across 13 executable grammars. The controls distinguish
optional and repeated fragment calls from inline quantifiers and cover
both grouped and called delimiters. Inputs include incomplete fragments at
EOF and before a later complete delimiter. The shared suite compares model
construction, diagnostics, source ranges, and recovery.

The [nullable nested suffix observations](scan-suffix-nested-nullable-observations.json)
compare 216 inputs across 23 executable grammars. A fragment return inside
a nested delimiter can commit the scan when more of that delimiter is
required and the outer suffix can match empty input. The controls include
called and aliased delimiters, optional suffixes before EOF, and authored
U+FFFF in delimiters and suffixes.

The [inherited scan observations](scan-suffix-inherited-observations.json)
compare 144 inputs across 13 child grammars. The controls cover inherited
scans that call effective fragments, explicit calls to parent rules, and
overrides of a delimiter or its suffix. Hidden-token controls exercise a
grammar-level hidden list, a rule-local list, and a rule-local reset. The
replay checks token boundaries and hidden flags on 41 accepted inputs.

The [nullable call observations](scan-suffix-nullable-call-observations.json)
compare six inputs through an executable required-call grammar. The
seven companion grammars pass Xtext validation and fail parser generation.
Six yield unreachable-alternative errors and one yields recursion overflow.
Intersect admits four optional-call grammars in this set, rejects two
nullable repetitions, and reports a bounded analysis error for the recursive
call. The generator failures have no Java model observations.

The [recursive scan suffix observations](recursive-scan-suffix-observations.json)
compare 25 inputs and four generation refusals. A scan can commit when its
exit already accepts, even when a following optional or repeated fragment
uses recursion. The terminal matcher then consumes the suffix. The cases
cover balanced recursion and a suffix that starts with the delimiter's own
character. The refusal controls cover required continuations and recursion
inside the delimiter. Native Rust and WASM compare accepted and recovered
models and exact syntax diagnostics.

The [composed recursive scan observations](composed-recursive-scan-observations.json)
compare 55 inputs and three generation refusals. They cover chained scans,
fragment delimiters, repeated scan bodies, and direct or fragment-bound EOF
after a recursive suffix. The scan can use the shared continuation to commit
before the suffix is matched. The selected terminal checks EOF at the actual
input position. The replay compares constructed and recovered models, UTF-16
diagnostics and document leaves after reopening the source package.

The [competing scan observations](competing-recursive-scan-observations.json)
compare 48 inputs across eight executable grammars and record four generation
refusals. Separate model attributes identify the selected terminal or keyword
when spellings overlap. The controls cover fixed and repeated competitors,
declaration order, and EOF after the recursive suffix. Xtext validates the
long-keyword grammar, but its lexer generator reports a recursion overflow.
An equivalent loop-form suffix generates successfully. Native Rust and WASM
check four finite decisions in the recursive source against the loop-form
models, diagnostics, and leaves.

## Wildcard quantifiers

The [wildcard quantifier observations](wildcard-quantifier-observations.json)
compare 217 inputs in eleven generated grammars and eight generation
refusals. A bare or parenthesized wildcard loop exits at the first
matching required continuation. The `+` loop still requires a completed
iteration. An absent or nullable continuation shadows the wildcard loop
and prevents generation, including the tested explicit EOF suffixes.
The controls also compare wildcard optionals and repetitions of groups
with additional members.

Two [isolated-unit observations](wildcard-quantifier-isolated-units-observations.json)
split a supplementary character at an optional wildcard boundary. The
paired `isolated-strings` replay checks the high surrogate in the stored
value and the parser diagnostic on the low surrogate. This replay uses
the local Model implementation of isolated EString units.

The [wildcard fragment observations](wildcard-fragment-observations.json)
compare 200 inputs in ten generated grammars and one generation refusal.
An inner wildcard can exit at its local suffix followed by the next
iteration's prefix. The outer repetition then owns recognition and
recovery for that iteration. The controls cover optional local suffixes,
recursive fragments, and wildcard fragments with their own required
suffix. A fragment with a shadowed wildcard loop is refused even when
its caller has a required suffix.

The [iteration prefix observations](wildcard-repeat-prefix-observations.json)
add 114 inputs in six grammars. The next iteration can start with a
multi-unit literal, a range, a character set, or a fragment call. The
same exit decision preserves the full incomplete token when a later
iteration or the required suffix fails.

## UTF-16 terminal operands

The [UTF-16 observations](utf16-observations.json) compare three grammars and
nine inputs. NativeV82 preserves isolated code units in terminal literals,
range endpoints, and negated operands. Each matched terminal consumes both
halves of a supplementary Unicode character. The resulting attribute contains
the complete character. Replay with the same command and the UTF-16
observation file.

The [boundary character cases](noncharacter-observations.json) compare terminals
using a wildcard, negation, literal, or range with U+FFFD, U+FFFE, U+FFFF, a
byte-order mark, and NUL. The [EOF selection cases](eof-max-unit-observations.json)
add short-token alternatives, competing terminals, and full-width sets.
Across 80 inputs, NativeV82 matches model verdicts, recovered graphs, and
diagnostics. The cases with retained leaves also compare leaf ranges and
hidden status. At EOF, a table-based token decision can follow the maximum-unit
transition of a constrained frontier. Terminal recognition still sees EOF.
A selected terminal attaches its failure to the real source prefix.
Full-width frontiers distinguish EOF from an authored U+FFFF unit.
Replay both files with the same verifier.

The [standalone token decisions](eof-inline-token-observations.json) add 38
inputs across seven grammars. Small acyclic decisions test source units
directly, so `@` matches the short token at EOF. A cycle or the transition
from nine to ten decision states produces table lookahead in the pinned
generator. The same prefix then selects the incomplete longer terminal.
When a direct check fails to select any token, the lexer issue points to
the first unit of the token attempt, even if a later unit led to the failure.

The [character assignment observations](split-char-observations.json) compare
seven inputs across two grammars. Separate terminals can consume the high and
low units of one source character and store them in `EChar` and
`ECharacterObject` attributes. A character terminal that consumes the whole
supplementary character supplies its first unit. The shared control checks
the values and omitted defaults through strict evaluation and document
analysis. Replay with the same command and the character observation file.

The [imported alias observations](nominal-char-observations.json) add five
grammars and fifteen inputs. The same exact units can pass between compatible
built-in and imported character types. The resulting alias values retain
their destination declarations. A non-serializable alias can hold a value
supplied by a built-in terminal. When the alias supplies the terminal return
itself, both engines report conversion failure separately for each unit and
preserve the recovered model.

The [datatype parser observations](split-char-rule-observations.json) compare
four grammars and twelve inputs. Datatype parser calls carry the exact
matched units through nested rules until the enclosing return is converted.
Character returns store the first unit where applicable, including imported
character types. An enclosing string rule can recombine adjacent high and low
units into a complete character. Replay with the same command and the
datatype parser observation file.

## Terminal operator boundaries

The [operator observations](../feature-set-state/terminal-operator-boundary-observations.json)
cover 17 inputs across six executable grammars and eight grammar refusals.
Whitespace, line breaks, and comments separate wildcard dots. A contiguous
`..` is valid between quoted range endpoints and reports an error elsewhere.
The Until operator `->` requires adjacent characters. The admission check
compares the source spans of the misplaced range operator, split Until
operator, and missing upper endpoint with Xtext 2.38.0. Replay with the same
Java command and the shared native/WASM delimiter check.

The [adjacent wildcard observations](adjacent-wildcard-observations.json)
compare a required suffix after two wildcard positions. The 21 inputs cover
spaces and line breaks consumed by the wildcards, a supplementary character
that occupies both positions, and lexer recovery when the suffix is absent
or mismatched. Three generated grammars exercise whitespace and comments
between the dots. One grammar is refused at the exact span of a contiguous
range operator after a wildcard. Use the same Java replay command.

## Descending character ranges

The [descending range observations](descending-range-observations.json)
cover 27 inputs across six executable grammars and five generated Java
compilation failures. A descending range contributes an empty character
domain. A terminal that requires that range remains a declaration and has
no selectable token. An alternative with a valid branch can still match,
and a descending member contributes no characters to an otherwise valid
negated set. A descending range used alone in a negation, quantifier, or
Until delimiter fails the executable admission check in the pinned cases.

Use the same Java replay command with the descending range observations.

## Multi-unit range endpoints

The [multi-unit endpoint observations](multi-unit-range-observations.json)
cover 171 inputs across 31 executable grammars and ten admission refusals.
When the lower endpoint is multi-unit, the recovered expression uses the
upper literal. When only the upper endpoint is multi-unit, recovery removes
the range and can leave a zero-width branch. The controls distinguish ordinary
sequences, alternatives, quantifiers, negated sets, fragment calls, and Until
scans. An Until scan with a recovered empty branch can stop at a consuming
delimiter branch or at the required suffix. The controls include a consuming
branch followed by a required literal, and a quantifier on an empty fragment
call. The replay checks generator
diagnostics and distinguishes generation failures from compilation failures.

## Unreachable terminal branches

The [terminal branch observations](branch-admission-observations.json) cover
88 inputs across 11 executable grammars and 26 admission refusals. A terminal
can collapse overlapping character-set members into a single matcher. For
choices that retain separate branches, NativeV82 checks whether an earlier
branch or a group of earlier branches covers every selection of a later one.
The controls include fragment calls, nullable branches, EOF, wildcard and
negated branches, a following suffix, and an unused fragment declaration.
A recovered set can change matching after selection. Its authored
alternatives still participate in admission.
The lexer keeps top-level shadowed token declarations as described in the
[token visibility controls](../terminal-token-visibility/README.md).

## Shared continuations in terminal choices

The [shared continuation observations](shared-continuation-observations.json)
cover 328 inputs across 26 executable grammars and 12 generation refusals.
When two local branches reach the same continuation state at the same input
position, the earlier branch keeps that selection. A later branch can still
win on an input that reaches a different state. The controls include rule
endings, required and optional suffixes, fragment bodies, and projected EOF.
Both the admission check and the runtime predictor use these continuation
states.

The [repeated choice observations](repeated-choice-entry-observations.json)
cover 270 inputs across 21 executable grammars and one generation refusal.
The lexer predicts an alternative or an exit in one decision for a
quantified choice. A required repeat reports an early exit when its first
iteration cannot select a branch. An optional choice can exit if lookahead
ends while alternatives are still competing. The controls compare admission,
parse verdicts, constructed and recovered models, token leaves, and syntax
ranges.
