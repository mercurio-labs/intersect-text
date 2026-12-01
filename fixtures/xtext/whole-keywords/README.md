# Whole parser keywords

These grammars exercise literal keywords that contain punctuation, spaces,
quotes, or supplementary Unicode characters. It also checks how keywords
compete with inherited terminals. A single `'value:'` selects a different
parser branch from `'value' ':'`, and inherited comment lexing can consume
the spelling of a parser keyword. Boolean presence assignments cover keywords,
terminals, datatype calls, object calls and cross-reference spellings. The
controls distinguish absent operands from matches whose text would fail value
conversion. They also check that object operands discard nested objects and
pending references, and that cross-reference spellings preserve an earlier
Boolean value.

The [required choice observations](required-choice-observations.json) cover
a semicolon and a keyword-led body. When the first visible token matches
neither arm, compact evaluation names the rejected token. The six cases
compare accepted models and the rejection messages for an identifier,
hidden trivia followed by an identifier, a quoted token, and EOF. Document
analysis also compares recovered models and the oracle's UTF-16 ranges.

The opening-choice replay uses a datatype arm and a model-object arm
assigned to different features. The pinned generator emits a table for
their shared prefix. Compact evaluation names the first rejected token
when that table-driven choice cannot start, including EOF and the token
after a hidden comment. The six cases compare four rejection messages and
two accepted models. Document analysis compares the recovered models and
diagnostic ranges. [Opening-choice observations](opening-table-choice-observations.json)

Six grammars compare a required call against an optional copy of the same
call followed by a modifier. Short shared prefixes use inline decisions
and name the opening token on rejection. Longer or branching prefixes can
use a table and name the token that failed lookahead. Both attach the
diagnostic to the opening token. The 44 cases include grouped optionals,
reversed arm order, hidden comments and EOF. They compare document messages
and ranges, accepted and recovered models, and compact messages and ranges
for inputs with one diagnostic.
[Optional-call choice observations](optional-call-choice-observations.json)

The [assigned choice observations](assigned-choice-observations.json) cover
57 inputs across nine grammars with two calls assigned to the same feature.
The pinned generator emits inline code for a linear six-token prefix or a
five-token prefix with one two-way branch. It emits a table for a linear
seven-token prefix, a six-token prefix with one two-way branch, and a
five-token prefix with two two-way branches. Each branch consumes one
keyword and rejoins the next step. Adjacent and separated branches both
contribute one state per token. Compact evaluation and document analysis
use the same proof for these choices. The replay checks verdicts, models,
exact messages and document spans, and runs compact evaluation with and
without a work limit.

The [overlapping choice observations](overlapping-assigned-choice-observations.json)
cover 74 inputs across seven grammars. Tokens shared by both arms add states.
A token available to only one arm selects that arm immediately. With six
token steps, a one-token overlap emits inline code and a two-token overlap
emits a table. The replay checks 28 accepted models, 30 outer choice
rejections, 13 missing keyword diagnostics and three extraneous token
diagnostics. After a qualified assigned choice commits, compact evaluation
checks the next visible token under the original hidden-token policy and
uses the local continuation to prove an insertion. It refines the message
after rejecting the resource. Document analysis also checks diagnostic
spans and recovered models.

The [three-arm choice observations](three-way-assigned-choice-observations.json)
cover 886 inputs across seventy-six executable grammars. The short overlapping
choice names the opening token when prediction fails. The longer shared
prefix produces a table-driven decision that names the rejected lookahead
while retaining the recovery range at the opening. The disjoint choice
commits at the first token and then reports failures from the selected
rule, including a keyword choice inside a datatype call. Three partially
overlapping grammars test tokens that keep only two arms viable, including
different pairs reached by different tokens. Two grammars use required
keywords after the choice to distinguish the returned shorter arm. One
shares three of those keywords with the longer arm before separating. A
third grammar places `finish` in an outer rule. At EOF the choice selects
the shorter arm and the outer rule reports the missing keyword. Another
grammar keeps both arms viable through three keywords in the outer caller.
A two-caller grammar checks how either caller's tokens can distinguish the
shorter arm during prediction. After the call returns, the active caller
determines whether a keyword is missing, extraneous, or mismatched. The
optional and repeated continuation cases exercise returned branches with
both local and outer keyword sequences, including recovery on partial
sequences and multiple occurrences of a repeated sequence. Three grammars
add unequal-length or forked prefixes inside the called arms. Three more
check shared loops inside the arms, including optional and required loops
with short prefixes. Another three share the loop across a return, with
one arm consuming it through the containing rule or an outer caller.
Three acyclic grammars rejoin after prefixes of different lengths. They
cover both sides of the cutoff between inline and table-driven diagnostics.
Six more grammars check full and first-token predicates inside called
arms, both before and after the surrounding choice consumes part of its
shared prefix. The entry cases cover inline and table-driven diagnostics.
Six scoped guards check how the selected rule's hidden-token policy affects
block and line comments. The operands include fixed keywords and visible
`ID`, `STRING`, and authored `LABEL` terminals. Two additional grammars
hide `LABEL` in a separate rule, including a rule reached through a sibling
arm of the entry. Two further grammars route different hidden-token
policies to the same choice and test an explicit override in an intermediate
rule. Three more grammars check scoped operands with alternatives of equal
and unequal lengths. Another three cover full and first-token predicates
nested within an inherited scope. Three further grammars exercise nested
scopes that hide block comments, line comments, or different comments in
different alternatives. Three nullable variants also check a nested
predicate that can succeed without consuming a token. Nine configured
variants cover three-, four-, and five-token fixed lookahead, automatic
backtracking, and automatic backtracking with each fixed limit from one
through five. The fixed decisions can commit before the distinguishing
keyword. The backtracking variants can select the later arm. When
backtracking fails at a bounded choice, the one- and two-token inline
decisions name its opening token. The three- through five-token
table-driven decisions name the token after the cutoff. Document analysis
checks every diagnostic and recovered model. Eight further configured
grammars repeat the comparison with alternative operand bodies and with
separate hidden-token policies for each operand. They use four-token fixed
lookahead, automatic backtracking, and both settings with two- and
four-token limits. Five more grammars compare case-insensitive prediction
when alternative calls spell shared keywords with different casing. They
include mixed-case input and verify the original spelling of a rejected
keyword in the diagnostic. Compact evaluation checks exact messages for
the 854 inputs with at most one syntax diagnostic. The suite reopens all
seventy-six retained grammar sources.

The [caller and end-of-input observations](assigned-choice-caller-observations.json)
add 12 inputs across two grammars. A required keyword at the end of the
selected rule can be inserted before the caller's `finish`, including
when hidden comments intervene. At EOF the same failure is a mismatch.
The replay also checks ordinary mismatches and single-token deletion.
Compact evaluation records the active caller occurrences at failure and
uses them to refine the diagnostic after rejection. Document analysis
checks the recovered models and UTF-16 spans, including the preceding leaf
that Xtext identifies when the unexpected token is EOF.

The [required terminal observations](assigned-choice-terminal-observations.json)
add 14 inputs across two grammars. They cover inherited `ID` and `STRING`
and the authored `CODE` terminal after a committed assigned choice. The
replay checks insertion before the caller's keyword, deletion across hidden
comments, and mismatches at a visible token and at EOF. Compact evaluation
uses the classified terminal and authored call site to refine the message
after rejection. Document analysis checks recovered values and spans.

The [reference spelling observations](assigned-choice-reference-observations.json)
add 14 inputs across two grammars. Implicit `ID`, explicit `STRING`, and
a keyword supply the spelling after a committed assigned choice. The replay
compares exact compact and document messages, document spans, and the
resolved or unset reference. Deletion can expose a valid spelling and
preserve the link. An inserted spelling leaves the reference unset.

The [datatype reference observations](assigned-choice-datatype-reference-observations.json)
add 18 inputs across three executable grammars. A qualified reference uses
a datatype parser rule, with variants that call a nested suffix or make
hidden tokens visible inside the spelling. The replay reopens the retained
grammar and compares token leaves, resolved and recovered models, exact
syntax diagnostics, and 14 unresolved-reference ranges. Compact evaluation
matches the parser message on all ten syntax rejections. The reference
spelling retains intervening whitespace, comments, and recovered source text
where the Java oracle does.

The [isolated-unit observations](assigned-choice-unit-observations.json)
add ten inputs for a grammar that spells two emoji as pairs of separate
keywords. The replay checks acceptance, deletion, mismatches including EOF,
and the recovered model. An unexpected low surrogate can occupy one UTF-16
unit inside a Unicode scalar. Document analysis preserves the exact
diagnostic units and span. Compact evaluation renders unpaired units as
`\uXXXX` in its UTF-8 message.

The native and WASM control compares input acceptance, accepted models and
token leaves against Xtext 2.38.0, as well as rejected diagnostic ranges and
recovered models.

The [layout keyword cases](layout-keyword-observations.json) compare 25
inputs across four generated grammars. A parser keyword containing a space
or tab reports `SpacesInKeyword` at its authored literal. Terminal and enum
literals are exempt. The shared replay checks the warning ranges, accepted
models, recovered values, and UTF-16 diagnostic and leaf ranges. It includes
a failed keyword match that consumes an extra space before recovering a name
from the next token.

The [escaped keyword cases](escaped-observations.json) compare 30 inputs plus
the grammar refusal for an empty keyword. They cover escaped and raw astral
characters, embedded NUL, tabs and carriage returns, and a literal backslash
followed by `u0041`. Document syntax diagnostics match the exact UTF-16 ranges
and messages, even when a mismatch consumes just the high surrogate of an
astral character. The byte-based compatibility diagnostics attach to the
whole source character and escape isolated UTF-16 units in their messages.
One grammar names the high and low surrogate terminals separately. Strict
evaluation and document analysis both accept the matching astral input.

The [keyword recovery cases](keyword-recovery-observations.json) add 27 inputs
across three generated grammars. They cover a truncated opening keyword,
shared prefixes before and after the lexer commits to an alternative,
case-insensitive matching, and recovery into adjacent valid input. The
replay checks admission, verdicts, recovered models, exact UTF-16 document
messages and ranges, and compact diagnostic messages. Compact ranges also
match on the 25 inputs without supplementary characters. In the two
supplementary inputs, the document reports each surrogate separately. The
byte-based API escapes the surrogate messages. A byte span can cover the
whole character only.

The [isolated literal cases](isolated-literal-observations.json) include two
grammars with unassigned parser keywords. NativeV82 matches both grammars
against Xtext across seven inputs, including an alternative between individual
low surrogates. The input and expected keyword are represented as UTF-16 units
in the document diagnostic when a spelling cannot be expressed as Unicode
scalars. Direct assignment of an isolated unit requires an `EString` runtime
that validates the exact unit. The maintained Model pin requires Unicode
scalars.

The [presence cases](unit-presence-observations.json) compare the Boolean value
and set state, including recovery after matching only the high surrogate. The
[composition cases](unit-composition-observations.json) exercise a first-token
predicate and a datatype rule that combines both units into a scalar string.
On the maintained Model pin, the shared test skips the recovered graph whose
string consists of an isolated high surrogate. A Model runtime that supports
exact string units runs that case and the direct assignment controls.

The [Boolean cross-reference cases](unit-reference-presence-observations.json)
consume either half of a surrogate pair through a datatype spelling rule and
include a quoted control whose escape would fail string conversion. All three
cases parse cleanly, leave the Boolean unset and produce no link diagnostics.

The [parameter cases](unit-parameter-observations.json) distinguish active
specializations, disabled branches, and a specialization selected only by an
unused parameterized caller. That last specialization still contributes
keywords to the lexer. The shared test checks nine inputs on the maintained
Model pin and includes the tenth when the Model can retain an isolated unit in
the recovered string.

The [cross-reference cases](unit-reference-observations.json) compare five
grammars and twelve inputs. A cross-reference keyword spelling can consist of
the high surrogate alone. A candidate whose name contains the full astral
character leaves that reference unresolved. Document analysis preserves the
exact spelling and diagnostic range, including when the byte range covers the
entire character. A many-valued reference can contain both spellings in either
order. Its two occurrences share the same UTF-8 display text, but each keeps
its own index and resolves by its own spelling. The shared test runs eight
inputs on the maintained Model pin and adds four resolution cases when Model
supports exact string units. Both builds admit all five grammars. The
runtime checks Model's string representation when an assignment actually
writes an isolated unit. The frozen loader needs a way to pass both the
exact spelling and occurrence identity to its linker.

The [enum keyword cases](unit-enum-observations.json) compare five grammars
and eighteen inputs. Two grammars bind isolated keyword units to imported enum
literal identities. The generated-enum control keeps the first keyword as
the model literal spelling and uses later alternatives as parser aliases.
The comparison checks completed and recovered enum values as well as syntax
diagnostics on the maintained Model pin. The fourth grammar passes Xtext
grammar validation, then EMF generation fails because the first spelling of
a generated literal contains an isolated unit. Text reports that failure
at the authored keyword when it tries to infer the generated definition.

Canonical serialization rejoins isolated keyword units when two adjacent
tokens form a valid Unicode character. Each marked case checks the resulting
UTF-8 text and runs the serializer's complete model round trip. Coverage
includes unassigned keywords, Boolean keyword assignments, enum aliases, and
an assigned keyword and reference on a Model runtime with exact string units.
An enum control requires the serializer to retry with the isolated alias when
the preferred scalar spelling would leave an unpaired unit.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/whole-keywords/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

Use the same command with `escaped-observations.json`,
`isolated-literal-observations.json`, `unit-presence-observations.json`,
`unit-composition-observations.json`, `unit-parameter-observations.json`,
`unit-reference-observations.json`, `unit-reference-presence-observations.json`,
or `unit-enum-observations.json`
and a fresh replay directory.

## Case-insensitive keyword oracle

The [case-insensitive observations](case-insensitive-observations.json) cover
63 parses and two generator refusals with Xtext 2.38.0's `ignoreCase = true`
setting. String assignments and composed datatype rules preserve the matched
spelling. The tested terminal rules keep their declared character sets.
Duplicate keyword alternatives with overlapping case variants can be
unreachable, including alternatives that select distinct enum literals.

The Unicode controls distinguish simple UTF-16 code-unit case mappings from
full string folding. For example, the keyword `σ` accepts `Σ` and `σ` in
the generated lexer. The keyword `ǅ` accepts its uppercase and lowercase
forms. The Deseret control preserves the authored supplementary spelling.
When several authored spellings share a token, Xtext uses the last spelling
in UTF-16 order to generate that token's accepted code units. The alias
controls cover Greek sigma, Kelvin sign, titlecase and supplementary pairs.

`InferenceRequest::compile_with_case_insensitive_keywords` selects this policy
for NativeV82 packages. The policy is retained in the inference recipe and
reapplied when the executable grammar is rebuilt from source. The native and
WASM suites replay the same model observations, including the configured
GEF DOT spline grammar.

The [ordinary compilation observations](ordinary-case-insensitive-observations.json)
cover 18 parses and three generator refusals over imported metamodels.
`ordinary::compile_with_case_insensitive_keywords` applies the same option to
authored, inherited and specialized parser rules. The ordinary package retains
the selection for source replay. The choice tests cover both shared prefixes
with distinct continuations and unreachable alternatives through sequences
and rule calls.

Archive replay runs these same observations and verifies full compiled metadata
against recompilation of the retained sources. Configured ordinary archives use
`distribution::build_bundle_with_case_insensitive_keywords` and
`definitions/configured-bundle.json`, whose option participates in revision
identity. Inferred archives carry the option in the existing inference recipe.

Both oracle records replay through `fixtures/xtext/datatype-fragments/verify.py`.
