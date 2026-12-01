# Explicit Xtext parser lookahead

These observations exercise the runtime parser generator in Eclipse Xtext
2.38.0 with JDK 21.0.6+7. The `parser_lookahead` input to the oracle sets
Xtext's `k` option. Each grammar retains the same source text across modes.

| Generator settings | Grammars | Parse and model cases | Generation refusals |
| --- | ---: | ---: | ---: |
| Default | 7 | 34 | 0 |
| `k = 0` | 2 | 9 | 0 |
| `k = 1` | 7 | 11 | 5 |
| `k = 2` | 6 | 20 | 2 |
| `k = 3` | 2 | 8 | 0 |
| `k = 1`, `backtrack = true` | 7 | 34 | 0 |
| `k = 2`, `backtrack = true` | 6 | 28 | 0 |
| `k = 2`, `backtrack = true`, `ignoreCase = true` (imported Ecore) | 1 | 4 | 0 |
| `k = 1`, recursive rules and backtracking | 10 | 76 | 0 |
| `k = 2`, recursive rules and backtracking | 10 | 76 | 0 |
| `k = 1`, nullable caller controls and backtracking | 8 | 40 | 0 |
| `k = 1`, nullable caller controls | 5 | 20 | 1 |

- A choice with a shared keyword and a distinguishing second token needs
  `k = 2`, an explicit syntactic predicate, or backtracking in this corpus.
  The three-token variant needs `k = 3` or backtracking.
- At `k = 1`, the partial-overlap grammar still generates. Each arm wins on
  its exclusive first token. The first arm owns the shared token `a`, so
  `a second value` produces a syntax error and a partial model. Enabling
  backtracking selects the second arm and constructs its value.
- In the late-commit grammar, the default parser and `k = 3` accept `start x!`
  through the longer arm. At `k = 1` or `k = 2` with backtracking, the shorter
  arm completes its local predicate, sets `short` to `x`, and leaves trailing
  `!` for the entry's EOF check.
- An explicit full syntactic predicate remains able to inspect its second
  token under `k = 1`. The two grammars tested at `k = 0` match their
  default-mode observations.
- At `k = 1`, nullable callees can contribute starters from all authored
  return sites and their standalone entry wrappers. Disjoint alternatives can
  commit on an EOF starter. Where automatic backtracking splits overlapping
  token sets, EOF is preserved in an intersection and omitted from residual
  sets. On empty text, `BacktrackNullableCallee` reports a syntax error before
  constructing a choice object. `BacktrackNestedNullableA` selects the right
  arm after its left operand fails locally and recovers the right choice object.
- The recursive optional, star and plus cases also distinguish one-token
  speculation from two-token prediction. With `k = 2`, the optional and star
  leave `x!` for the required marked rule. The plus refuses the same input
  because its loop needs a first iteration.

The shared native and WASM tests compare Intersect against all rows. Select
explicit lookahead with `GeneratorOptions::parser_lookahead` in either the
ordinary or inference NativeV82 frontend. Use `None` for the default.
The configured compiler checks whether each unguarded alternative can win
within the token limit. At an overlapping prefix it uses declaration order,
or speculates over the remaining local operands when backtracking is enabled.
Explicit syntactic predicates retain their own recognition scope. The tests
check grammar admission, syntax diagnostics, recovered models, and recompilation
from source archives. The imported-Ecore case also checks that changing the
cached grammar's lookahead setting cannot override the archived source recipe.

The [recursive parameter observations](recursive-parameter-observations.json)
compare 42 inputs across four generated grammars. Recursive calls flip a
Boolean parameter and use the resulting specialization for assignments,
alternative selection, and scoped hidden tokens. The controls include
full predicates, malformed nested input, and three generation refusals
for a shadowed fixed-lookahead arm or a nullable optional branch.

## Shared-prefix choice recovery

The [choice diagnostics](choice-diagnostic-observations.json) cover 16 inputs
in grammars with two, seven, eight, and twelve alternatives sharing `pick`.
For `root pick bogus end`, the first two generated parsers name `pick` in the
message. The wider decisions name `bogus`. All four anchor the range to `pick`.

The [decision state controls](choice-state-diagnostic-observations.json) add
24 inputs across four grammars. Five and six alternatives share three leading
keywords. Six and seven alternatives divide across two different starters.
Both pairs cross the pinned generator's boundary of ten acyclic decision
states. Each arm has an accepting state, and each distinct prefix shared by
multiple arms adds a decision state, including the empty prefix. NativeV82
uses the compiled prediction graph to count those states for linear token
paths with default generator settings.
Table-sized choices name the rejected lookahead token, including EOF and
tokens after hidden comments. The diagnostic range stays at the opening token.

The [called choice controls](called-choice-diagnostic-observations.json) add
36 inputs across six grammars. They exercise called object rules, a nested
datatype rule used as a shared prefix, and an authored terminal. The
classifier follows linear call and return edges. In the inline controls, the
message names the opening token after a longer failed lookahead. Native and
WASM check acceptance, exact messages and ranges, and recovered models for
all 76 inputs.

The [configured choice controls](configured-choice-diagnostic-observations.json)
add 59 inputs across eleven executable grammars and one grammar refusal.
They exercise fixed and default lookahead, explicit zero, case-insensitive
keywords, and backtracking, including choices that call parser rules. Fixed
lookahead that reaches the distinguishing token preserves the observed
opening-token and rejected-token message patterns. In the case-insensitive
controls, the message retains the spelling from the input. A one-token
cutoff makes later arms unreachable when backtracking is disabled. With
backtracking enabled, the committed final arm supplies the recovery message
when none of the earlier arms match.

The [rule-local hidden-token controls](scoped-called-choice-diagnostic-observations.json)
compare 36 inputs across four grammars with inline and table-driven choices.
Ordinary lookahead uses the caller's visibility, including when a callee
declares its own hidden tokens. The committed callee applies its policy.
For example, the caller skips a block comment during prediction and the
selected callee can diagnose it as extraneous. The controls check this
behavior alongside both choice message forms, their ranges, and the
recovered models.

The [configured hidden-token controls](configured-hidden-choice-diagnostic-observations.json)
add 70 inputs across six grammars. With four-token lookahead the caller can
select a branch whose local policy exposes a comment. With three-token
lookahead and backtracking, speculation applies that local policy and can
reject the branch. When no earlier branch matches, the final branch handles
recovery. The case-insensitive controls also compare model values, source
spelling, and diagnostic ranges on uppercase inputs.

## Syntactic predicates

The [recursive guarded choice observations](recursive-guarded-choice-observations.json)
compare 89 inputs across seven grammars. A shared recursive prefix can
exhaust the stack-relative proof. The compiler verifies a bounded
decision and the runtime honors its cutoff. The controls cover
default and fixed lookahead, full and first-token predicates, and
shared recursion in inline and called alternatives. Both targets compare
exact diagnostics. In the grouped-predicate case, the diagnostic names
the token that rules out the other branches and leaves only the branch
whose predicate failed.

The [shared-suffix full predicate observations](shared-suffix-recursive-full-predicate-observations.json)
compare 485 inputs across thirty-three recursive grammars. A successful leading
predicate with default lookahead selects its branch before the shared suffix
parses. A missing suffix then leaves the parsed argument in the recovered
model. When the predicate comes later, the default cutoff selects the first
branch on shared openings. Explicit limits retain the corresponding
prediction frontier. At `k = 4`, the shallower bracket input selects the
unguarded branch, while the nested bracket input reaches the cutoff and selects
the guarded branch. Four grammars place a third arm before or between the
overlapping pair. Its distinct opening token keeps it out of the recursive
proof, and its valid and malformed inputs exercise ordinary branch selection
and recovery. Three more grammars contain two independently overlapping
pairs. Each pair shares a called suffix, and no start token belongs to both
pairs. Two further grammars have one fallback and two predicates that share
an opening token and return through the same suffix. Three additional grammars
write equal continuations separately after the suffix call. Three further
grammars include an optional or repeated continuation. The proof compares
tokens, rule calls, and branch order up to the common join. Three grammars
group the recursive call with a required token or token choice inside the
predicate. Two more grammars inline the entire suffix. The proof compares the
syntax at the whole predicate's endpoint with the fallback entry in both
forms. Two further grammars place a grouped predicate before the unguarded
branch. With default lookahead, a rejected predicate lets the fallback own
recovery within the shared suffix. The compiler checks the overlap at each
opening token and requires a winning prefix for every arm. With automatic
backtracking, a shared opening can require a probe of the full guarded arm
through its suffix. The fallback can then recover if that probe fails.
Four automatic-backtracking controls compare both guard orders under default
and fixed lookahead. A trailing predicate retains its authored operand
boundary, including when its arm has a distinct opening token.
The controls cover both guard orders and fixed lookahead. Both targets
compare verdicts, constructed and recovered graphs, and exact diagnostics.
With fixed lookahead, a recursive choice names the token that eliminates
the remaining alternatives or leaves only an alternative whose predicate
failed. Recovery stays anchored at the choice entry.

The [scoped trailing backtracking observations](scoped-trailing-backtracking-observations.json)
compare 28 inputs across two recursive grammars with automatic backtracking.
The trailing predicate calls `First hidden(WS)`, where comments are visible,
then reads `via` in the caller, where comments are hidden. The controls also
exercise comment visibility after the predicate and within the shared suffix.
Both targets compare admission, verdicts, constructed and recovered graphs,
exact diagnostics, and recompilation from retained sources. The `k = 4`
cases check the token that distinguishes the remaining branch and the token
after a matched prefix when all subsequent probes fail. These include hidden
comments before the reported token and end of input. Recovery starts at the
choice entry in both cases.

The [multiway recursive backtracking observations](multiway-recursive-backtracking-observations.json)
compare 62 inputs across four grammars. One choice has two independent groups
of overlapping starters. The other has three arms sharing a starter, with
one unguarded arm and two guarded arms. The compiler checks the shared suffix
for each overlapping starter. The default runtime probes the applicable arms
in source order. With default or fixed lookahead, the final arm retains its
authored predicate. A preceding arm with a distinct starter can own
recovery at a malformed token.
Both targets compare verdicts, full model graphs, and exact diagnostics.

The [all-guarded recursive observations](all-guarded-recursive-backtracking-observations.json)
compare 80 inputs across five grammars with default lookahead, `k = 1`, and
`k = 4`. Each overlapping arm has a full predicate. The compiler compares
the continuations at the predicates' authored exits. On shared openings,
automatic backtracking can probe earlier arms through the common suffix
while the final arm retains its authored predicate. Both targets compare
admission, verdicts, constructed and recovered models, and exact diagnostics.

The [distinct-suffix recursive observations](recursive-distinct-guarded-suffix-observations.json)
compare 57 inputs across three grammars whose guarded arms end with different
keywords. The proof allows the distinguishing token at the actual choice
exit. The runtime uses the same whole-arm and authored-predicate probes with
default, one-token, and four-token lookahead. Both targets compare verdicts,
constructed and recovered models, and exact diagnostic messages and ranges.

The [distinct word suffix observations](recursive-distinct-word-suffix-observations.json)
compare 111 inputs across six grammars whose guarded arms end in different
required token sequences. The proof follows each sequence to the same
choice exit. The controls include unequal lengths and inputs missing a
required token, with default, one-token, and four-token lookahead. Both
targets compare verdicts, constructed and recovered models, and exact
diagnostic messages and ranges.

The [distinct branching suffix observations](recursive-distinct-branching-suffix-observations.json)
compare 90 inputs across six grammars with a choice or repetition after the
distinguishing keyword. The proof follows token and epsilon transitions to
the choice exit and leaves nested decisions to their bound runtime checks.
Both targets compare verdicts, constructed and recovered models, and exact
diagnostic messages and ranges.

The [distinct called suffix observations](recursive-distinct-called-suffix-observations.json)
compare 78 inputs across six grammars with assigned calls after the
distinguishing keyword. The proof follows compiled rule returns to the
choice exit. Runtime speculation preserves inherited and overridden hidden
tokens, including in recursive callees. Both targets compare verdicts,
constructed and recovered models, and exact diagnostic messages and ranges.

The [distinct predicated suffix observations](recursive-distinct-predicated-suffix-observations.json)
compare 102 inputs across nine grammars. A suffix can contain an inline
full predicate or a recursive rule call with its own full or first-token
predicate. The structural proof follows the syntax of the predicate bodies,
and completion verifies the reachable guards before speculation. Both
targets compare verdicts, constructed and recovered models, and exact
diagnostic messages and ranges.

The [called opening observations](recursive-distinct-called-opening-observations.json)
compare 42 inputs across three grammars whose distinguishing keywords begin
different called rules. The
[mixed opening observations](recursive-distinct-mixed-opening-observations.json)
add 84 inputs across six grammars with an inline keyword on either side of the
choice. Both corpora cover default lookahead, `k = 1` and `k = 4`, compare
verdicts and exact diagnostics, and check the constructed and recovered models.
The proof checks disjoint, required keyword openings and follows exact call
returns to the choice boundary. Speculation applies the hidden-token policy
of each called rule.

The [named terminal opening observations](recursive-distinct-terminal-opening-observations.json)
compare 126 inputs across nine grammars with default lookahead, `k = 1` and
`k = 4`. The distinguishing terminals begin two called rules or are inline
on either side of the choice. The proof checks that every authored
hidden-token policy leaves both starters visible for these cases. The replay
compares exact diagnostics and constructed and recovered models, including
inputs with comments under a called rule's local policy.

The [hidden terminal opening observations](recursive-distinct-hidden-opening-observations.json)
compare 54 inputs across three grammars where the later branch's `EndingB`
rule hides the earlier branch's `SEAL` terminal. The proof checks the
required opening and exact return of `EndingB` and verifies that the
hidden policy stays local to that call. Its own distinguishing terminal
remains visible to both branches. The
[branching hidden terminal observations](recursive-distinct-branching-hidden-opening-observations.json)
add 66 inputs across three grammars whose scoped callee contains a choice.
Both corpora compare parse verdicts, constructed and recovered models, and
exact diagnostics at default lookahead, `k = 1` and `k = 4`.

The [earlier hidden terminal observations](recursive-distinct-earlier-hidden-opening-observations.json)
compare 54 inputs across three grammars where the earlier branch hides the
later branch's starter. The proof follows the later arm's consumed prefix
until a visible token rules out the earlier arm. A path that reaches the
choice exit or matches the earlier starter first cannot establish this proof.
The [hidden opening controls](recursive-distinct-hidden-opening-controls.json)
add 96 inputs across five grammars, including mutual hiding and fixed
lookahead that extends into the distinguishing terminal. The comparisons
check exact diagnostics and constructed and recovered models.

The [nested hidden opening observations](recursive-distinct-nested-hidden-opening-observations.json)
compare 54 inputs across three grammars where the earlier branch's hidden-token
policy is inherited by a nested rule. The proof follows exact call returns and
checks that the scoped call cannot re-enter the choice. The
[nested override observations](recursive-distinct-nested-override-opening-observations.json)
add 66 inputs across three grammars where the child replaces the parent policy
before its first match. The proof accounts for every policy that can skip
tokens before that match. Both corpora compare verdicts, constructed and
recovered models, and exact diagnostics at default lookahead, `k = 1` and `k = 4`.

The [child hidden starter observations](recursive-distinct-child-hidden-starter-observations.json)
compare 54 inputs across three grammars where a nested rule declares the
policy that hides the later starter. The proof checks which rules the
compiled call and return paths can reach before each branch's first match.
It also accounts for caller policies that can remain active and checks that
the scoped rule cannot re-enter the choice. The
[child hidden starter controls](recursive-distinct-child-hidden-starter-controls.json)
add 108 inputs across six grammars with an inheriting parent or a policy
declared by the later branch's child. The comparisons check exact diagnostics
and constructed and recovered models at default lookahead, `k = 1` and `k = 4`.

The [overridden grammar starter observations](recursive-distinct-overridden-grammar-starter-observations.json)
compare 54 inputs across three grammars where `Model` replaces a grammar-wide
policy that hides the later starter. The proof uses the policy of the rule
that owns the choice. A call with its own policy suspends the inherited
policy until the compiled return. The comparisons check verdicts, exact
diagnostics, and constructed and recovered models.

The [overridden caller starter observations](recursive-distinct-overridden-caller-starter-observations.json)
add 108 inputs across three grammars. The first declared rule invokes `Model`
through callers with two different hidden-token policies. `Model` replaces
both caller policies with its own. The oracle and Intersect enter through
the first declared rule and compare both caller paths at default lookahead,
`k = 1` and `k = 4`.

The [inherited caller starter observations](recursive-distinct-inherited-caller-starter-observations.json)
compare 108 inputs across three grammars where `Model` inherits each caller's
policy. In these grammars a caller reachable from the grammar entry leaves
both distinguishing starters visible. Prediction and recovery use the active
policy on each invocation. The
[inherited caller controls](recursive-distinct-inherited-caller-starter-controls.json)
add 324 inputs across nine grammars, covering either starter hidden by a
caller, visibility supplied by an explicitly scoped caller, and replacement
of a grammar-wide policy. Both corpora compare exact diagnostics and
constructed and recovered models at default lookahead, `k = 1` and `k = 4`.

The [split starter visibility observations](recursive-distinct-split-starter-visibility-observations.json)
compare 108 inputs across three grammars where each caller hides a different
starter. For each arm, admission checks that a reachable caller leaves at
least one of its starters visible. The
[split visibility controls](recursive-distinct-split-starter-visibility-controls.json)
add 294 inputs across six grammars with a caller that hides both starters or
with several possible starters for the same arm. Both corpora compare exact
diagnostics and constructed and recovered models at default lookahead,
`k = 1` and `k = 4`.

The [owner partial visibility observations](recursive-distinct-owner-partial-starter-visibility-observations.json)
compare 132 inputs across three grammars where the rule owning the choice
hides one of an arm's two starters. The proof checks each arm for a remaining
visible starter under the owner's policy. It uses the grammar entry's own
policy or the grammar-wide default when checking reachability from the entry.
The [owner partial visibility controls](recursive-distinct-owner-partial-starter-visibility-controls.json)
add 270 inputs across six grammars, covering a direct entry rule and an owner
that hides one starter from each arm. Both targets compare parse verdicts,
exact diagnostics, and constructed and recovered models at default lookahead,
`k = 1` and `k = 4`.

The [callee partial visibility observations](recursive-distinct-callee-partial-starter-visibility-observations.json)
compare 132 inputs across three grammars where the rule consuming the starter
hides one of its own alternatives. The proof checks each candidate token
along compiled call and return paths up to its first match. It excludes paths
that install a hidden-token policy which skips that candidate. The
[nested masked starter observations](recursive-distinct-nested-masked-starter-observations.json)
add 132 inputs across three grammars where only one path enters the rule with
the conflicting policy. Both corpora compare exact diagnostics and constructed
and recovered models at default lookahead, `k = 1` and `k = 4`.

The [nested scope exposure observations](recursive-distinct-starter-exposed-by-nested-scope-observations.json)
compare 132 inputs across three grammars where the enclosing rule hides the
earlier arm's starters. A visible token stops skipping before a nested call
changes the policy and exposes the following starter. The proof tracks the
input head through compiled calls and returns using terminals emitted by the
lexer. The [two-scope exposure observations](recursive-distinct-starter-exposed-by-two-scopes-observations.json)
add 156 inputs across three grammars with successive policy changes. Both
corpora compare exact diagnostics and constructed and recovered models at
default lookahead, `k = 1` and `k = 4`.

The [later starter exposure observations](recursive-distinct-later-starter-exposed-by-scope-observations.json)
compare 204 inputs across three grammars where a nested call changes policy
and exposes the later arm's starter. To preserve declaration priority, the
proof requires a leading token that the earlier arm must see and cannot
match. The [later two-scope observations](recursive-distinct-later-starter-exposed-by-two-scopes-observations.json)
add 276 inputs across three grammars with two successive policy changes.
Both targets compare exact diagnostics and constructed and recovered models
at default lookahead, `k = 1` and `k = 4`.

The [later prefix overlap observations](recursive-distinct-later-prefix-matches-earlier-starter-observations.json)
compare 204 inputs across three grammars where the later prefix begins
with a starter that the earlier arm can match. The proof follows both suffixes
under their own hidden-token policies and requires the earlier arm to fail
before the later arm reaches the choice boundary. Native Rust and WASM compare
grammar admission, parse verdicts, exact diagnostics, and constructed and
recovered models at default lookahead, `k = 1` and `k = 4`.

The [two-scope overlap observations](recursive-distinct-later-overlap-two-scopes-observations.json)
compare 112 inputs across default lookahead, `k = 1`, `k = 4` and `k = 5`.
The earlier suffix can consume `@seal`, while the later suffix skips it inside
a nested call and consumes `@finish`. Both parsers select the later suffix for
`plain send [ ] via ; @seal @finish done pause end` under default lookahead,
`k = 1` and `k = 4`. At `k = 5` they select the earlier suffix and recover
from the unexpected `pause`. Native Rust and WASM compare exact diagnostics and
constructed and recovered models.

The [later scope `k = 5` observations](recursive-distinct-later-scope-lookahead-five-observations.json)
compare grammar admission, parse verdicts, diagnostic messages and ranges,
and constructed and recovered models for 92 inputs on native Rust and WASM.
When fixed syntax lookahead reaches its limit and fails, it retains the
offending token for the message while recovery begins at the choice. For
`scope send [ ] via ; @finish done pause end`, both parsers highlight `[`
and name `done` in the message.

The [independent final arm observations](independent-final-backtracking-observations.json)
compare 108 inputs across six grammars with default lookahead, `k = 1` and
`k = 4`. The final arm has a distinct starter, with an authored predicate
in three of the controls. Earlier recursive arms share a suffix. The final
arm's predicate still decides whether it can be
selected. Once that predicate succeeds, a missing token in the remainder
recovers inside the arm. Both targets compare complete constructed and
recovered graphs and exact diagnostic messages and ranges.

The [guarded shared suffix observations](guarded-shared-suffix-observations.json)
compare 38 inputs across two grammars whose shared suffix contains a full
predicate. The proof compares the nested predicates up to their individual
operand boundaries and then compares their continuations. A required token
followed by one optional token binds in completion when the optional token
returns directly to the operand exit. Both targets compare admission,
verdicts, constructed and recovered graphs, and exact diagnostics.

The [guarded optional sequence observations](guarded-optional-sequence-observations.json)
compare 78 inputs across three grammars with default lookahead, `k = 1` and
`k = 4`. Completion binds the optional token sequence when the predicate
and enclosing probe share an exact exit in the same call frame. A partial
match then fails the speculative branch. When a distinct opening selects an
arm directly, recovery can occur inside it. Both targets compare constructed
and recovered graphs and exact diagnostics.

The [guarded choice and repetition suffix observations](guarded-choice-repeat-suffix-observations.json)
compare 60 inputs across four grammars with either an optional choice or a
repeating sequence inside the predicate. Completion can reuse the source
decisions for a consuming operand made of token and epsilon transitions
when it shares the predicate's exit and call frame. Both targets compare
verdicts, constructed and recovered graphs, and exact diagnostics.

The [guarded called suffix observations](guarded-called-suffix-observations.json)
compare 106 inputs across six grammars with an assigned repeating rule call
inside the suffix predicate. Completion checks the compiled call returns at
the shared exit. Speculation applies the called rule's hidden-token policy
and restores the caller's policy on return, including after recursive calls.
Both targets compare verdicts, constructed and recovered graphs, and exact
diagnostics.

The [guarded predicated call observations](guarded-predicated-call-observations.json)
compare 68 inputs across six grammars where the recursive callee has its
own full predicate. Automatic speculation verifies and replays the same
bound decisions with the authored follow and any rule-local hidden-token
policies. The controls cover inherited, overridden, and alternating policies
across recursive calls. Both targets compare verdicts, constructed and
recovered graphs, and exact diagnostics.

The [configured scoped guard observations](configured-scoped-guard-observations.json)
compare 94 inputs across eight grammars. With automatic backtracking, a
distinct opening token selects its arm before the full predicate can reject
it. The selected arm can then recover at the malformed token and retain
its partial model. The controls cover default lookahead, `k = 0`, `k = 1`,
`k = 2`, and case-insensitive keywords, with both shared and distinct starters.

The [scoped guard shared-prefix observations](scoped-guard-shared-prefix-observations.json)
compare 60 inputs across four grammars. Automatic backtracking can select a
branch after two or three tokens and recover inside it. When the distinguishing
token is beyond the configured lookahead limit, the parser uses its existing
backtracking decision. The cases compare recovered objects and exact ranges
where scoped comments and a caller's suffix affect the selected branch.

The [caller continuation observations](scoped-guard-caller-follow-observations.json)
compare 120 inputs across six grammars. Once a shorter branch returns,
lookahead can use the caller's next token to distinguish it from an arm
that can keep parsing. The controls cover direct and transitive returns,
two caller suffixes, and recovery inside the longer arm. Default lookahead
and `k = 3` can use the next token after the shared two-token prefix. The
`k = 2` controls exercise the backtracking path at that boundary. Both targets
compare the exact diagnostics and recovered models.

The [caller boundary observations](scoped-guard-caller-boundaries-observations.json)
compare 116 inputs across eight grammars. Six grammars make comments visible
in one competing arm or in the caller. They exercise prediction across a
comment and recovery after the selected arm applies its own visibility.
Two grammars add a second caller that returns to the entry's end of input.
Their controls distinguish that return from a caller with a required suffix.
Both targets compare exact diagnostics and recovered models. The
fixed-lookahead caller controls report visible block and line comments
that rule out the choice while keeping recovery at the choice entry.

The [action-prefix predicate observations](action-prefix-predicates-observations.json)
compare 28 inputs across four grammars. An outer predicate calls a rule
whose nested alternative creates an object before a full predicate. When
the inner predicate covers a required token sequence under the current
lexical policy, completion can check that same sequence directly. Controls
cover one-token and two-token full predicates, a first-token predicate,
and an unguarded alternative. Native and WASM compare the selected models,
recovery and exact diagnostics after restoring the retained sources.

The [branching operand observations](branching-predicate-operand-observations.json)
add 36 inputs across four grammars. An inner full predicate can include
alternatives, an optional token, or a repetition when its ending tokens
occur only at the end of the operand. Completion verifies this boundary
and uses the original branch decisions. The controls exercise omission,
repetition, comment gaps, fallback branches, and malformed continuations.

The [nested call observations](nested-predicate-call-observations.json)
add 22 inputs across two grammars. An inner full predicate can begin with
a rule call when its required token path has exact return boundaries and
every called rule inherits the active hidden-token policy. The controls
include calling the same rule twice, preserving hidden comments, and
recovering when the caller's suffix is missing.

The [scoped call observations](scoped-nested-predicate-call-observations.json)
compare 32 Xtext outcomes across three grammars whose calls change the
hidden-token policy. Lookahead commits to the branch before entering its
scoped calls. That commitment can use distinct opening tokens or distinguish
a shared opener within the nested rule. `Word hidden(WS)` makes a comment
between the word's tokens visible. The nested control enters
`Head hidden(WS, ML_COMMENT)` and exercises comment handling when entering
and returning from both calls.

The [caller-sensitive scoped choice observations](caller-scoped-choice-observations.json)
compare 48 Xtext outcomes across four grammars. A caller that requires a
trailing `b` selects the short branch for `a b` and the long branch for
`a b b`. The fixtures exercise both declaration orders, comment visibility
inside the scoped call, and recovery on malformed continuations.

The [scoped predicate group observations](scoped-predicate-group-observations.json)
compare 56 inputs across four grammars. A grouped full predicate can match
a keyword before entering a rule with its own hidden-token policy and then
resume the enclosing policy for its suffix. The controls also cover a call
before a keyword, two consecutive scoped calls, and an inherited policy.

The [branching scoped predicate observations](branching-scoped-predicate-observations.json)
compare 18 inputs across two grammars. An optional call or a keyword choice
can precede the scoped rule inside the predicate. The final `u` is distinct
from every token that can occur earlier, including tokens in the called rules.
Comment cases exercise the policy before, inside, and after the scoped call.

The [scoped predicate end observations](scoped-predicate-end-observations.json)
compare 20 inputs across two grammars. One predicate repeats its closing
keyword inside the called rule. The other finishes when the called rule
returns. A completion proof follows exact call returns and checks that no
complete token sequence is a prefix of another possible match. The proof
requires the matched tokens to stay visible under every authored policy.

The [scoped predicate callee observations](scoped-predicate-callee-observations.json)
compare 33 inputs across three grammars whose scoped rule contains a choice,
an optional keyword, or a recursive call. The recursive cases exercise up to
24 calls, including trivia visible inside a nested call and hidden again on
return. The endpoint proof can check each rule separately when its branches
have disjoint opening tokens and no complete path can also consume more input.

The [shared-prefix recursion observations](scoped-recursive-prefix-observations.json)
compare 18 inputs across two grammars. Recursive alternatives can share
opening keywords, and alternatives can call the same scoped rule before
their suffixes differ. The proof follows shared token paths and keeps each
call's return site. The fixtures cover 18 levels of recursion, scoped
comments, and recovery when a caller or alternative suffix is missing.

The [caller-sensitive exit observations](scoped-caller-exit-observations.json)
compare 41 inputs across four grammars. An optional token or repetition in
a scoped call can consume a token also required by an authored caller. A
nested full predicate replays the decisions with their authored continuations
under the active lexical policy. The fixtures cover one or more shared tokens,
an optional choice with two lengths, and comments visible inside the call.

The [explicit terminal observations](scoped-visible-terminal-observations.json)
compare 24 inputs across two grammars. The scoped rule consumes `ML_COMMENT`
as an optional terminal or as part of an alternative. The caller hides that
terminal. The predicate replays the authored decisions with each rule's
active policy, including when a following keyword is needed by the caller.

The [actions inside scoped predicates](scoped-predicate-action-observations.json)
compare 33 inputs across three grammars. The predicate proof treats action
edges as consuming no input. The actual parse still creates the selected
object or wraps the preceding object through an assigned action. The cases
include a caller-sensitive optional token and comments across rule scopes.

The [nested guarded option observations](scoped-nested-option-observations.json)
compare 46 inputs across four grammars. A first-token or full predicate
guards an optional element inside scoped lookahead. Completion binds the
nested guards to the authored decisions before traversing the selected path.
Two grammars share the optional element's opening token with the following
call, and their inputs exercise both shorter and longer matches.

The twelve `predicate-*-observations.json` files compare 406 parse and model
outcomes and five generation refusals. A shared lookahead prefix can use
authored predicates when every competing arm except the last has one.
An unresolved prefix commits to the first arm, and the grammar needs a
winning prefix for each later arm. With automatic backtracking, conflicting
arms probe their whole bodies. This also applies to arms with an authored
predicate on a shorter prefix.

The repeat controls put a predicate on the same prefix as a required suffix.
At `k = 1`, an authored guard can commit to another iteration before the
rest of its body is known. Automatic backtracking leaves that input for the
suffix when the full iteration fails. For example, the same `start one`
input can either fail in the guarded body or populate the suffix feature.
Disjoint-starter controls also exercise direct commitment with automatic
backtracking enabled.

At `k = 2`, the same shared prefix can still select the iteration and report
a missing identifier. At `k = 3`, lookahead can distinguish the end of the
required suffix from the identifier required by the body. These controls
compare both predicate forms on optional, star and plus bodies, with and
without automatic backtracking. The plus requires a first iteration even
when lookahead selects the exit.

The `guarded-port-extension` observations reduce the DOT port decision to
three alternatives. A compass token can be an identifier, and the identifier
form can extend over a colon. When that colon is distinct from the caller's
continuation, Xtext selects the longer form before applying the compass-only
predicate. The comparison covers both short forms, qualified names, a compass
token used as a name, and case-sensitive terminal spelling.

The `guarded-port-reentry` observations compare 13 cases in a recursive
caller where the colon can also start another port. If the colon returns to
the exact same choice and its plain arm accepts the extension's final token,
Xtext can end the current plain port and start another. A compass token
followed by the colon still selects the extension. The corpus compares
nested groups, case-sensitive terminal values, and malformed continuations.

### Predicates on called rules

The [leading called-keyword observations](leading-called-keyword-observations.json)
compare 36 inputs across four generated grammars. A required call in the
first alternative can expose its callee's leading one-keyword predicate.
The native compiler reuses the authored token identity and verifies the
enclosing choice with the forwarded guard. The callee keeps its original
body and model actions. This applies to full and first-token predicates,
including an intervening alias with inherited hidden tokens. The test
covers fallback on a longer qualified name, disjoint suffixes, hidden
comments, and recovered partial models.

For three malformed inputs, compact evaluation and document analysis now
name the opening token, matching Xtext's message, range, and recovered
model. The diagnostic checks the compiled choice up to the guarded arm's
return to identify the inline layout.
The unchanged [protobuf-dt grammar](../../compatibility/upstream/google-protobuf-dt/README.md)
exercises the same guard placement with a recursive shared suffix.

The [recursive-tail observations](leading-called-recursive-tail-observations.json)
compare 40 inputs across four grammars. When two alternatives can reach
the same recursive rule at the end of their branches, the guarded keyword
selects its arm before the parser reaches that call. The native compiler
checks the common prefix, the exact tail declaration, and the other starting
tokens. An atomic value rule keeps longer lookahead available to select a
qualified-name fallback. Three recursive shapes cover nested, delimited-list,
and repeated value rules. Compact evaluation and document analysis match
the opening-token diagnostics on four malformed inputs in the atomic
control, including the source ranges and recovered models.

The [whole-call choice observations](whole-call-local-choice-observations.json)
exercise a full predicate on one arm of a choice. The compiler checks the
alternatives up to the source choice's common return, where caller syntax
can no longer distinguish the completed arms. A successful guarded option
wins when both arms finish together. Brackets after a number distinguish
the field arm. If the full predicate rejects its arm, the parser still uses
that arm's syntax to locate the token that settles the decision. When no
arm can be selected, recovery starts at the decision's opening token.
Native Rust and WASM match all 30 cases across the two grammars, including
missing option values and terminators, custom option delimiters, and
comments before the offending token.

The [optional modifier observations](optional-modifier-local-join-observations.json)
cover a one-token optional before a required rule guarded by a full
predicate. The parser can read through the following separator to distinguish
the paths. When taking and skipping the optional both reach that separator
together, the optional consumes its token. The comparison exercises enum
and keyword assignments, qualified names, recursive map types, and partial
models. All 32 cases match Java on native Rust and WASM. In `optional = 1;`,
the `=` rules out both paths. The diagnostic names `=` and recovery starts
at `optional`. The cases also check a hidden comment, a following valid
field, a closing keyword, and end of input.

The [guarded type observations](guarded-name-extension-observations.json)
compare 47 cases across four grammars. They exercise a guarded one-token
type, an unguarded qualified name, and a delimited type with a shared opening
keyword. When that keyword can be a short name, the qualified choice preserves
its caller lookahead during the required type probe after an optional
modifier. The `node ;` control rejects the incomplete field and retains the
following valid field.

## Boolean parameter specialization

The [specialization fixtures](../parser-backtracking/) named
`specialized-lookahead-*-observations.json` compare 189 parse and model
outcomes and five refusals across ten grammars. At `k = 1`, an ambiguous
choice only affects admission when the selected specialization retains both
arms. The controls exercise named arguments, forwarding and negation, and
qualified inherited rules over an imported metamodel.

The repetition controls also leave a single guarded arm after specialization.
The guard still applies at the repetition entry, even when its source group
is retained. Tests cover the one-token decision, local automatic backtracking,
and three-token lookahead.

## Rule-local hidden tokens

The three `hidden-*-observations.json` files compare 135 inputs across
six grammars with the default settings and with automatic backtracking at
`k = 1` and `k = 2`. A speculative arm applies a called rule's hidden-token
policy and restores its caller's policy on return. Nested calls can switch
policies again. For example, `start a b done x` requires the called rule to
consume the space between `a` and `b`. Its caller then skips whitespace
and hidden comments before the distinguishing `done` or `stop` suffix.
The controls also exercise lookahead before speculation, where `k = 2`
can distinguish a visible whitespace token under the caller's policy.

## Unordered groups

The [transitive scoped predicate observations](../unordered/transitive-scoped-predicate-observations.json)
compare four grammars where a predicate reaches an unordered group through
parser calls. Both tools refuse the two full-predicate grammars. The two
first-token grammars compare 24 parse decisions, constructed and recovered
models, and diagnostic ranges, including comments and optional members in
a scoped call. For a missing required member, Xtext's diagnostic includes
its generated Java predicate, while Intersect reports the missing member.

The five unordered member-selection fixtures compare 177 inputs across eight
grammars. When the token limit cannot distinguish members, the parser
can select the first eligible member in declaration order. Once a member
has been selected, its eligibility changes for the next decision.

The [wide shared member prefix observations](../unordered/wide-shared-member-prefix-observations.json)
compare 32 inputs across four grammars. Fourteen members share an initial
keyword and either an identifier or a variable-length repetition before their
distinguishing keyword. Two members are required. The cases cover reversed
member order, a duplicate member, a missing required member, and recovery
under default lookahead and one-token lookahead with automatic backtracking.

With automatic backtracking, a shared prefix can require checking the whole
member before committing. For `set x! end`, the default parser populates
the longer member's field. At `k = 1` or `k = 2` with backtracking, the
short member succeeds and the parser reports the remaining punctuation.
The controls cover required and optional members, partially overlapping
starters, a syntactic predicate, and a twelve-member group.

The four `unordered-exit-*-observations.json` files compare 112 inputs across
five grammars when a member's opening also starts the required suffix.
Fixed lookahead can commit to a member before seeing the token that
distinguishes it from the suffix. Automatic backtracking can leave the
input for the suffix when the local member fails its probe. A short member
whose full body matches still commits at the cutoff. The cases cover required
and optional members, a prefix shared with another member, and prefixes of
one and two tokens. They compare grammar admission, parse acceptance,
constructed fields, and syntax diagnostic ranges.

The four `unordered-callers-*-observations.json` files replay 88 inputs across
three grammars with a shared unordered rule. Callers use disjoint suffixes
or suffixes with a common opening. One grammar invokes the same wrapper
twice in a single parse. With default lookahead the parser can distinguish
a complete member from the suffix after both share their opening. With short
lookahead a complete local member can commit before enough of the caller's
suffix is visible, including when automatic backtracking is enabled.

The four `unordered-required-callers-*-observations.json` files replay
176 inputs across five grammars with one or two required members. Two
required members can start with distinct tokens or share a token with each
other and the caller suffix. The cases vary member order, mix in an optional
member, and omit one or both required members to compare recovery and the
partially constructed model. They cover default lookahead, `k = 1`,
`k = 2`, and `k = 1` with automatic backtracking.

The `unordered-nullable-one` and `unordered-nullable-two` observations
compare 94 inputs across four grammars with a required fragment member that
can match empty input. The cases exercise shared starts, a shared caller, and
a three-member group. The controls compare parse verdicts, recovered models,
and diagnostic ranges. The `unordered-nullable-one-backtrack` observations
replay Java generation and compilation for the same four grammars. With
automatic backtracking the generated predicate refers to an undefined
`$current` variable, and `javac` fails before a reference parser can run.

The `unordered-wide-exit` observations compare 132 cases across two
twelve-member groups and two small controls. After a member has matched, its
opening token can still begin the suffix. Xtext's one-token lookahead and
its small inline decisions can leave the optional group at that token and
let the suffix report a mismatch. In the wide table for default or two-token
lookahead, the suffix loses on the distinguishing token and the failed
decision reports the start of the duplicate member. The controls include
all members selected, a malformed suffix, hidden comments, and required
members. Intersect qualifies this recovery during prediction binding using
a lower bound on the decision's size. Six further default-lookahead
controls vary the same decision from five through ten members. The pinned
generator switches from an inline decision to a table at seven members
for that grammar shape. Three additional default-lookahead cases vary the
shared prefix length. A chain of shared tokens can require a table even
with two members. The compiler counts these states on its continuation
graph when it qualifies duplicate-member recovery.

The [first-token exit observations](../unordered/first-token-exit-observations.json)
compare 1,321 inputs for groups with three through ten members. The
controls cover default lookahead, fixed limits of one through three
tokens, and automatic backtracking. Eight distinct first-token outcomes
plus the entry and exit qualify a continuation check before leaving the
group. Duplicate options and other unexpected tokens then recover inside
the widget, preserving the following widget, even after all members have
been used. End of input leaves missing enclosing syntax to the caller.
Two tokens that lead to the same member count as one outcome.
Distinct member outcomes and unresolved shared prefixes can also qualify
the exit check. Prefixes on separate branches contribute separate states,
including states that resolve member eligibility at a fixed token limit.
When bounded backtracking rejects every member, the diagnostic names the
next token after the cutoff and recovery
stays at the group's opening. An available caller continuation can still
take over after the group has matched its required entry.
The six-member controls exercise the subset-state representation. An
eligible exit in that representation still checks the authored caller
before the predictor drops the remaining members.
Under fixed lookahead, separate caller transitions contribute allocation
slots even when they lead to the same exit decision. The compiler uses
distinct, proven caller targets and an available end-of-input path to
qualify the check. Controls vary the caller's continuations and cover
decisions on both sides of the threshold. With two independent shared
prefixes and a fixed limit of one or two tokens, recovery preserves the
caller's closing assignment after an unexpected group token.
When members contain their own alternatives, the compiler counts unresolved
states on the member graph. Distinct keywords that enter the same unresolved
choice contribute separate states. The controls also include sibling keywords
that identify a single member immediately and decisions on both sides of the
exit-check threshold.
An unbounded decision also checks the exit when a repeated prefix keeps
multiple members eligible in a cycle, even for a small group. The controls
compare the same repeated prefix with default and fixed lookahead.
Under fixed lookahead, several token routes can commit to the same member
and still contribute separate allocation slots. The controls include a
repetition owned by only one member, where a token entering the repetition
can settle the choice before the body finishes.
An opening keyword can also start the caller's suffix. The compiler follows
the caller and the viable members through their shared prefixes. Checked
recovery determines whether the caller can continue before leaving the group.
The diagnostic names the rejected lookahead token and recovery starts at the
shared opening. Controls cover separation at the second, third, and fourth
tokens, multiple caller continuations, hidden comments, and shared cycles.
Fixed lookahead counts the states allocated along each route through the
prefix. If member selection falls through at the token limit, the checked
exit can continue with a caller that remains viable at that point.
The decision includes exits from each authored call site. After it selects
an exit, the active caller checks its own suffix. The controls exercise
distinct callers with both shared and disjoint opening tokens. Groups with
linear members and groups with alternatives share the caller-exit graph
across subset and compact lowering.
The caller can compete with a single linear member after its siblings are
ruled out. The compiler keeps the member's remaining token sequence for
that comparison and counts the states allocated for this competition under
fixed lookahead.
When the caller shares a complete member's token sequence, a following
token can select the caller if it can neither start another member nor
immediately follow the group. If it also starts another member, prediction
follows that member's syntax until the caller separates. Member eligibility
is checked when parsing the next iteration. The comparison stops at the
configured token limit when the caller is still viable.
When a later opening can also return from the group, the comparison follows
both the member path and the return path. Controls cover complete sequences
for two different members and repeated openings for the same member.

The three `unordered-exit-deep-k*` observations compare 27 cases at
`k = 2`, `k = 4`, and `k = 9`. Small unordered groups retain used member
continuations for optional exits, including the state reached after all
members match. The parser checks suffix viability within the configured token limit. The controls
also consume a valid suffix after all members match.

The `unordered-cyclic-exit` observations compare 40 cases with a shared
repetition written inline or through an assigned rule call. The inline
repetition switches from an inline prediction decision at `k = 3` to a
table at `k = 4`. The tests check duplicate members before and after the
bounded decision can see the distinguishing keyword, and include valid
members and suffixes with zero or multiple repetitions. Qualification
accounts for repeated visits at different token depths and for transitions
that can distinguish both outcomes after another iteration.

The unordered-group fixtures below include 152 exact comparisons of
required-loop diagnostics. When prediction exits a required group before
entering its first member, the diagnostic reports the empty iteration at
the group cursor. A group that has already consumed a member still checks
outstanding required membership. Competing-suffix cases still include
lookahead rejections that need to name the rejecting token. All recovery
cases compare diagnostic ranges and recovered model values.

Another 255 cases compare the decision to reject exit from an unordered
group with required members outstanding. The Rust test harness maps the
generated Java `canLeave` predicate failure to Intersect's missing-member
diagnostic. The pinned Java replay checks the recorded Java message, and
other diagnostics in the same input are compared verbatim.

The [repeated member observations](unordered-member-repeat-observations.json)
compare 144 inputs across eight grammars. The unordered group decides
which member to select. A selected member repeats on its opening token
with default or fixed lookahead. With automatic backtracking, the member
can probe its local iteration and leave a shared opening for another
eligible member or the caller. The controls cover required and optional
repetitions, two- and three-member groups, recovery, and repeated list
assignments. For 5 malformed inputs, the targets compare diagnostic
ranges and recovered models while retaining the Java messages for replay.

The [overlapping member observations](unordered-overlapping-repeat-observations.json)
add 90 inputs across six grammars. A repeated member and a sibling can
share a complete token sequence. Group membership and declaration order
determine which assignment receives each value. The controls cover both
declaration orders, two repeated members, and a competing caller suffix.
For 4 malformed inputs, the targets compare diagnostic ranges and
recovered models while retaining the Java messages for replay.

The [member completion observations](unordered-member-completion-observations.json)
compare 114 inputs across eight grammars. When a complete short member
shares its prefix with a longer member, a token in the group's continuation
can confirm the short member. The controls include both declaration orders,
single and repeated members, optional members, and fixed lookahead.
For 11 malformed inputs, the targets compare diagnostic ranges and
recovered models while retaining the Java messages for replay.

The [EOF completion observations](unordered-member-completion-eof-observations.json)
add 40 inputs in four grammars. Members with the same complete body can
still commit in declaration order when input ends at their shared body.
The controls compare both member orders, recovery, and a single distinct
short member completing before the required suffix. For 6 malformed
inputs, the targets compare diagnostic ranges and recovered models.

The [caller overlap observations](unordered-member-completion-overlap-observations.json)
compare 98 inputs in seven grammars. The same token can extend a longer
member or begin the caller's suffix after a shorter member. The compiler
compares both continuations before selecting either member. The controls
reverse the declaration order, vary the shared prefix and both
continuations, and exercise fixed lookahead of three and four tokens.
For 15 malformed inputs, the targets compare diagnostic
ranges and recovered models while retaining the Java messages for replay.

The [competing completion observations](unordered-member-completion-siblings-observations.json)
compare 110 inputs across five grammars. After a short member's body,
the compiler tracks the caller's suffix and up to three longer members
in the same decision. The controls include longer members that diverge
immediately or share another token, reversed declaration order, and fixed
lookahead. For 28 malformed inputs, the targets compare diagnostic ranges
and recovered models while retaining the Java messages for replay.

The [sibling opening observations](unordered-member-completion-starter-observations.json)
compare 72 inputs across four grammars. A token can finish a longer
member or start and finish the next sibling after a short member. When
those paths reach the group boundary together, the prediction retains both
outcomes for the normal declaration-order and availability checks. The
controls include a caller suffix beginning with the same token, both
declaration orders, and previously selected siblings. For 8 malformed
inputs, the comparisons use diagnostic ranges and recovered models.

The [multi-token sibling observations](unordered-member-completion-multitoken-observations.json)
compare 80 inputs across six grammars. Prediction follows the caller and
each sibling that can start after the short member. The controls cover
different and equal continuation lengths, sibling introductions that
share an opening, and both declaration orders. For 5 malformed inputs,
the comparisons use diagnostic ranges and recovered models.

The [optional and branching sibling observations](unordered-member-completion-optional-observations.json)
compare 114 inputs across seven grammars. A sibling can share a
continuation with a longer member even when the sibling has an optional,
repeated, or branching tail. The controls cover both declaration orders
and lookahead limited to two or three tokens. For 4 malformed inputs,
the comparisons use diagnostic ranges and recovered models.

The [fixed-lookahead recovery observations](unordered-member-completion-recovery-observations.json)
compare 179 inputs across nine grammars. When a selected sibling and the
caller share an opening, recovery can inspect the token that distinguishes
them. The compiler's recovery analysis includes the competing short
and long member paths on a separate opening, even when the group's
first iteration is required. When this lookahead rejects a required entry,
the diagnostic highlights the entry's first token and names the token that
ruled out the alternatives, including end of input. This includes rejection
at the first token when neither an available member nor the caller can start
there, including after the group has selected another member.
Lookahead follows a shared opening until it can recognize the caller's exit.
A required group that reaches this exit before selecting a member reports an
empty required repetition. Once the group has selected a member, a viable
exit can report that a required member is still missing. This membership
check compares the failure and its source range without depending on
generated Java names. If the caller's continuation itself fails, the
lookahead reports the rejected token, including after the last member.
When both paths reject, the diagnostic uses the furthest rejected lookahead
token and keeps the range anchored at the start of the decision.
The default-lookahead controls test a valid caller continuation after a
selected member, including comments and trailing tokens. The controls vary
group width, suffix length, sibling length, and lookahead limits.

The [default-lookahead exit observations](unordered-default-completion-exit-observations.json)
compare 88 inputs across 11 grammars. They cover the decision boundary as
group width grows from three to four members, with controls at five and six
members and with longer member and caller continuations. In the smaller
decisions, an incomplete caller suffix reaches the required membership check.
The larger decisions report the token that ruled out the caller and remaining
members. Both targets compare diagnostics, spans, and recovered models.

The [eligible-member recovery observations](unordered-eligible-member-recovery-observations.json)
compare 82 inputs across six grammars. When an eligible member and the
caller suffix share an opening and both paths fail, the diagnostic
highlights the opening and names the token that ruled them out. The
controls cover hidden comments, different fixed lookahead limits, and
longer shared continuations. For 12 malformed cases, the comparisons
use diagnostic ranges and recovered models.

The [independent member recovery observations](unordered-independent-member-recovery-observations.json)
compare 108 inputs across ten grammars. Compact unordered groups with
distinct member openings can use the same recovery when the caller
shares a member's opening. The controls vary group width, include
optional and required members, and compare default and fixed lookahead.
Both targets compare exact diagnostics and recovered models. When both
paths fail, the message names the rejecting token while recovery begins
at the shared opening.

The [fragment caller recovery observations](unordered-fragment-caller-recovery-observations.json)
compare 116 inputs across seven grammars. A reusable fragment containing
an unordered group can be called with a single suffix, several distinct
suffixes, or through another fragment. The controls cover shared tokens,
wrong-caller suffixes, hidden comments, and default and fixed lookahead.
Both targets compare exact diagnostics and recovered models, including
when lookahead rejects at end of input.

## Lexer controls

The four `lexer-*-observations.json` files replay the same six grammars with
default settings, `k = 1`, `k = 2`, and `k = 1` with parser backtracking.
The pinned ANTLR generator excludes `k` and `backtrack` when it extracts
the implicit lexer grammar.
Each mode generates five lexers and records 25 inputs that exercise sibling
terminals, alternatives within one terminal, short and long matches, a
quantifier sharing a prefix with its suffix, and competition with a parser
keyword. The modes agree on acceptance, model values, syntax diagnostics, and
the leaves of accepted inputs. The sixth grammar has duplicate terminal
alternatives. Each mode refuses it with error 201.

Replay each observations file through `../datatype-fragments/verify.py` with
`--observations` and a fresh `--work-dir` outside the fixtures directory.


## Recursive choices with hidden-token scopes

The [oracle observations](scoped-recursive-arm-gap-observations.json) cover
four executable grammars and 80 inputs, including 28 accepted inputs, 30
recoveries that construct a model, and 22 rootless rejections. The long
branch calls a recursive bracketed fragment under `hidden(WS)`. The replay
varies the position and presence of the full predicate, and uses default
lookahead as well as `k = 3` and `k = 4` with backtracking.

Text `db70ce4d980038286245af773b6edb25b0fffe02` with Model
`319b9b96886b20870036d2befb8c34983d613c80` matched the same cases on native
Rust and zero-import WASM. Document mode matched 69 of 80 exact comparisons.
Running compact and document assertions together matched 58 of 80. Native
document verdicts, diagnostic ranges, and recovered models matched all 80
when checked independently of message text.

For `root pick tag [ next ] end` in the `k = 3` grammar, Xtext reports
`no viable alternative at input 'pick'`. The earlier document mode
highlighted the same opening but named `[`, and compact mode used a
generic message. In the unguarded grammar, compact mode also used a later
range for `root pick tag end`.

When the per-arm return analysis cannot finish for an authored choice
with a recursive callee, the diagnostic classifier checks the calls' shared
token prefixes. Inline choices report at the decision opening. Whole-call
predicates still govern branch selection. The shared regression matches all
80 inputs through the ordinary and inferred compilers on native Rust and
zero-import WASM.

The [recursive repetition observations](scoped-recursive-repeated-branch-observations.json)
extend that replay with 128 inputs across four grammars. The long arm
accepts recursive bracketed lists with repeated `+` separators. The
controls vary full predicates, fixed lookahead, and whether nested calls
hide multiline comments. They compare both compilation frontends, retained
package reopen, compact and document diagnostics, and recovered models.
The corpus covers 54 accepted inputs, 41 recoveries with a model, and 33
rootless rejections.

The [recursive continuation observations](scoped-recursive-continuation-observations.json)
cover 153 inputs across 11 configurations with automatic backtracking,
including default lookahead and fixed limits from two through six. The same
recursive call can return into competing required or repeated suffixes.
The replay covers 59 accepted inputs, 42 recoveries with a model, and 52
rootless rejections. The bounded choice retains the rejected token even if
lookahead ends before speculation begins. For the tested decision graph,
limits of two and three display the opening token. Larger tested limits
can name a later rejected token or EOF. Recovery stays at the choice
opening, and the diagnostic classification leaves branch selection to
the predictor.

The [case-insensitive continuation observations](case-insensitive-recursive-continuation-observations.json)
add 117 inputs across nine configurations, including 46 accepted inputs,
15 recoveries with a model, and 56 rootless rejections. The cases compare
case variants in the input and equivalent keyword spellings in separate
grammar branches. Before this change, decisions, diagnostic ranges, and
models already matched in all 117 cases. The classifier now uses the
lexer’s keyword identities to resolve the 35 diagnostic text differences
and reports the token’s authored spelling. Both compilation frontends
run these cases on the maintained Model pin in the shared native test.

The [recursive option observations](scoped-recursive-option-observations.json)
cover 45 inputs with case-insensitive keywords and automatic backtracking.
Two alternatives share a scoped recursive call, then accept optional
punctuation before their distinguishing keyword. The recursive fragment has a
separate optional punctuation marker and hides comments that are visible in
its immediate caller. Default lookahead and fixed limits of three and five compare
parse verdicts, diagnostic messages and ranges, and constructed and
recovered models. The corpus includes 15 accepted inputs, 12 recoveries
with a model, and 18 rootless rejections. The shared check also reopens the
retained grammar through the ordinary and inferred compilation paths.

The [generation refusal controls](scoped-recursive-option-generation-observations.json)
disable automatic backtracking at the same three lookahead settings.
Xtext validates each grammar without errors. Generation fails in all
three cases. Default lookahead reports a recursive non-LL decision.
The fixed limits report an unreachable alternative. Intersect's ordinary
and inferred executable compilers report the corresponding prediction
errors at the authored choice. The shared test checks the source and range.
Xtext's declaration validator succeeds earlier in its pipeline. These
controls have no generated Java parser to compare at execution time.

The [left-factored observations](factored-recursive-option-observations.json)
move the shared recursive call and optional punctuation ahead of the color
choice. The blue keyword sets a boolean feature. All three lookahead
configurations validate, generate and run without backtracking. The shared
test compares 30 accepted inputs and 33 recoveries with a model, including
the boolean value, diagnostic messages and ranges, and retained-source replay.

The [scoped comment recovery observations](scoped-comment-recovery-observations.json)
add 108 inputs across four left-factored grammars. The scoped rule either
keeps both comment terminals visible or hides line comments only. Each scope
is exercised with optional punctuation followed by a choice between two
keywords. One version sets a boolean feature on blue. The replay places
comments before the recursive call, inside it, at its return, and around
the punctuation, color, and name. It also compares 16 unterminated strings
and block comments at the suffix. The shared regression checks 22 accepted
inputs and 86 recoveries with a model, with diagnostic messages and ranges
checked in compact and document modes.

Replay the retained oracle values with the pinned JDK and Maven cache.
Set `--observations` to the executable or generation refusal fixture
linked above to reproduce those runs. Use a fresh working directory for
each replay.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/parser-lookahead/scoped-recursive-arm-gap-observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir "$XTEXT_REPLAY_DIR"
```
