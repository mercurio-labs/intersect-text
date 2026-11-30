# Eclipse Statemachine conformance

The unchanged [Statemachine grammar](Statemachine.xtext) exercises inferred
metamodel generation, a root action, optional sections, repeated containment,
hidden comments, escaped identifiers, and local cross-references. The pinned
Java Xtext 2.38.0 generator accepted the original grammar and compiled the
generated Java parser.

[Observations](Statemachine.observations.json) record nine model inputs after
Java resolves lazy links. Reference values use containment-order indices, and
unresolved proxies are represented as null. All nine inputs use ASCII, so
diagnostic UTF-16 offsets can be compared directly with Rust byte offsets.
The shared native/WASM control compares the verdicts and diagnostic spans for
all nine inputs and the constructed graphs for the seven syntax-valid inputs.

Replay generation and resource loading with Python 3.11 or later and the
[pinned Maven dependency cache](../../../xtext/full-generated-lexical/inputs/stack.json).

```sh
python -B fixtures/compatibility/upstream/xtext/verify_statemachine.py \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository
```

## Eclipse Arithmetics conformance

The [Arithmetics observations](Arithmetics.observations.json) retain the
unchanged grammar from Eclipse Xtext 2.38.0 and compare 45 model inputs.
The corpus covers precedence, left associativity, parentheses, function
parameter references, comments, and recovery from malformed numbers,
missing operands, unmatched parentheses, and extra semicolons.
Decimal values use a signed coefficient and scale on both targets so
large values and authored trailing zeros survive the comparison. Both
targets also replay the retained language package.
[Upstream grammar at `v2.38.0`](https://github.com/eclipse-xtext/xtext/blob/a90e0aec9c0a28776fa69e37f84fc36df49e1175/org.eclipse.xtext.xtext.ui.examples/projects/arithmetics/org.eclipse.xtext.example.arithmetics/src/org/eclipse/xtext/example/arithmetics/Arithmetics.xtext)

The grammar source has Git blob identity
`86ecee4f3adc96c488fffd6f72c8a0ff32e20de8` and retains its EPL-2.0
header. The comparison covers generated parser behavior and model
construction. The fixture uses the generated runtime's default services.

The [resource-set observations](Arithmetics.resource-links.json) compare
11 function and parameter references across eight inputs, including five
unresolved references and their UTF-16 diagnostic ranges. The tests cover
parameter visibility, duplicate declarations, and calls across module
boundaries. A module import alone leaves the tested unqualified function
call unresolved with the default services.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/compatibility/upstream/xtext/Arithmetics.observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven/repository --work-dir /path/to/new-replay
```

Pass `--observations fixtures/compatibility/upstream/xtext/Arithmetics.resource-links.json`
to replay the resource-set comparisons.

## Recursive terminals

The [recursive terminal observations](../../../xtext/recursive-terminals/observations.json)
record sixteen grammars generated and compiled by Xtext 2.38.0. NativeV82
matches the 100 parse verdicts, constructed and recovered graphs, and
diagnostic spans on Rust and WASM. The comparison checks leaf spans and
diagnostic attachment where the Xtext resource exposes a root. The cases
cover self recursion, mutual recursion through a fragment, finite token
prefixes, and a keyword whose entire spelling also matches a recursive
terminal. The exact keyword leaves the model name absent. A different
balanced spelling stores the full token in the name. Nullable calls can
pass control to the following token suffix. A call whose empty alternative
is `EOF` can do so only at the end of the input. The cases cover both forms,
including mutual recursion and competition with a sibling token.

NativeV82 keeps recursive returns in explicit matcher frames and enforces
consumption and work limits during matching. The corpus compares complete
and incomplete input at 384 direct nesting levels and 128 pairs of mutually
recursive nesting levels. The shared Rust and WASM control also exercises
4,096 levels directly in the terminal matcher. The predictor checks whether
its token decision can commit before a recursive call that it has yet to
expand. It can expand calls within its compilation limits even when both
paths can reenter a terminal fragment. Token selection and terminal-local
decisions use the same proof. The local cases compare alternatives, optional
calls, and repeated calls against finite suffixes. When local lookahead
cannot select an alternative, recovery reports the committed source position.
The corpus checks nine shared refusals, including left recursion, decisions
that depend on a shared recursive prefix, and a regular competitor with an
arbitrarily long common prefix. For the tested recursive delimiters and
suffix, Xtext also refuses generation with the `->` scan. A scan whose
repeated character set excludes the delimiter opener works on both
toolchains. Decisions outside these proofs remain unqualified.
Replay the oracle with the pinned generator harness.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/recursive-terminals/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven/repository --work-dir /path/to/new-replay
```

The [case-insensitive keyword observations](../../../xtext/recursive-terminals/case-keyword-observations.json)
compare 75 inputs across six executable grammars. Case folding applies to
parser keywords while recursive terminals keep their authored character
rules. The replay covers full, shorter and longer keywords, and a sibling
terminal ending in an inline character set. Once the lexer has committed,
an incomplete keyword or terminal can report a mismatched character set.
The comparison checks exact diagnostic messages and spans, constructed and
recovered models, and leaf attachment in the 53 cases where the Java resource
exposes leaves. Pass the case-insensitive observation file to the same verifier.

The [finite-composition observations](../../../xtext/recursive-terminals/finite-composition-observations.json)
cover 65 inputs across eight executable grammars. They combine recursive
fragments with finite token competitors, three-way choices, negated leaves,
nullable calls, required repetition, and optional suffixes. The shared
replay opens the retained grammar and checks all verdicts, the constructed
and recovered models, exact document diagnostics, and 38 resource leaf
projections. All 35 accepted inputs matched. Compact evaluation compares
all diagnostic messages and ranges, including six later parser errors
after a lexer failure. The parser cases cover a required terminal, a
choice of terminals, and trailing input with hidden trivia.
For `root #()y!` in `RecursiveQuantifiedFragmentFirst`, the lexer error
covers `#()y` and the parser error is on the following `!`.
With `root #()y #()!`, the valid token after the lexer error can construct
a root. Document analysis retains the recovered root and compact
evaluation rolls it back. A second control checks two lexer failures
before the same valid token.
Pass the finite-composition file to the same verifier.

The [finite-tail-prefix observations](../../../xtext/recursive-terminals/finite-tail-prefix-observations.json)
cover 78 inputs across six executable grammars. They exercise self and
mutual tail recursion, finite literal competitors, a range followed by a
repeated delimiter, and a keyword that matches a complete recursive-token
spelling. Document analysis compares all diagnostic messages, spans, and
recovered models. Compact evaluation checks every recorded message and
range, including the 35 inputs with a later parser diagnostic. A parser choice mixing a keyword and
an assignment to a terminal alternative now identifies the rejected token.
Pass this observation file to the same verifier.

The [balanced-return observations](../../../xtext/recursive-terminals/balanced-return-observations.json)
cover 194 inputs across 13 executable grammars. Recursive calls return to
mandatory, optional, and repeated closers. The cases mix mutual recursion,
finite token and keyword competitors, hidden recursive tokens, supplementary
Unicode, and delimited payloads. A separate parser continuation checks that
later objects can still be constructed after lexical recovery. Document
analysis compares 76 accepted models and 25 recovered models. Document
and compact evaluation compare 147 diagnostic messages and UTF-16 ranges.
The shared replay also reopens each retained grammar.

The [commitment observations](../../../xtext/recursive-terminals/commit-boundary-observations.json)
cover 20 inputs across two executable grammars with three-way choices. One
choice is between tokens and the other is inside a terminal. Both compare
finite competitors with recursion on complete spellings, end of file, and
mismatched characters. The shared replay checks verdicts, constructed and
recovered models, exact messages and UTF-16 ranges, and retained grammar
reopen. The companion [generation observations](../../../xtext/recursive-terminals/commit-boundary-generation-observations.json)
capture eight recursion-overflow refusals in the same two layouts with
longer finite prefixes. Pass each file to the same pinned verifier.

The [parser continuation observations](../../../xtext/recursive-terminals/parser-continuation-observations.json)
cover 128 inputs across eight executable grammars. They place balanced and
tail-recursive terminals and finite literal or range competitors inside a
repeated object-rule call. The cases include missing delimiters, a required
follower choice, a call-local hidden-token policy, and later objects recovered
after a lexical failure. The oracle projects leaves from the parse result's
document root, including 14 inputs without a semantic root. The shared replay
compares 1,758 leaves and 189 exact diagnostics alongside model projections
and retained grammar reopen.

The [supplementary-character observations](../../../xtext/recursive-terminals/supplementary-failure-observations.json)
cover eleven inputs across two grammars. The compact replay checks all
messages and ranges, including the consumed span and escaped display for
a mismatched low surrogate and the parser error after it. Two recovery
controls check rollback when a valid token precedes or follows a malformed
token.

The [generation observations](../../../xtext/recursive-terminals/tail-prefix-generation-observations.json)
record six Xtext generation refusals after successful grammar validation.
Intersect also refuses four grammars whose competitors share an unbounded
recursive prefix. It admits the two with a finite spelling of twelve
opening parentheses, one at token selection and one inside a terminal.
The original recursive sources have no executable Java baseline.

The [loop observations](../../../xtext/recursive-terminals/tail-prefix-loop-observations.json)
replace `NEST: '(' NEST | 'x'` with `NEST: '('* 'x'`. The shared replay
compares acceptance, models, and recovery for 18 inputs against the loop
controls and the two admitted recursive sources. After commitment, the
thirteenth opening parenthesis followed by `f` exposes a diagnostic
difference. Java reports a character mismatch in the loop. The executable
two-opening recursive controls report no viable alternative, and native
Rust and WASM match that recursive diagnostic for both longer sources.

The [supplementary-character observations](../../../xtext/recursive-terminals/supplementary-failure-observations.json)
add nine inputs across two executable grammars. They exercise recursive
terminal failures after an emoji and a terminal that distinguishes two
emoji at the low surrogate. Document analysis compares exact UTF-16
messages and ranges. Compact evaluation preserves the escaped message
when the observed error uses the last permitted token slot. A smaller
budget still rejects the input before the lexer reaches that error.

## Terminal cross-references

[TerminalReferences.xtext](../../../xtext/terminal-references/TerminalReferences.xtext)
uses quoted strings, a custom tagged terminal, an EString rule that calls
`INT`, and a literal keyword as reference spellings.
[The generated Java observations](../../../xtext/terminal-references/TerminalReferences.observations.json)
cover escaped quotes, leading zeroes, unresolved names, and mismatched tokens.
The shared native and WASM test compares ten verdicts, eight syntax-valid
graphs, and five diagnostic spans. It also checks document analysis and
canonical round-tripping on three linked models. The Java generator and
Intersect admission both reject a direct `[Item|INT]` spelling because the
rule returns EInt.
Use the same verifier with `--fixture terminal-references`.

[Grouped operand observations](../../../xtext/terminal-references/grouped-observations.json)
cover 14 inputs across four generated parsers. NativeV82 preserves ordinary,
forward and escaped reference links through parenthesized assignment operands.
In Boolean choices, a cross-reference consumes its spelling without writing
the flag, while the keyword branch writes true. The comparison also checks
recovery when a grouped reference spelling is missing and admission refusal
when two cross-references are direct branches of the same assigned choice.

The [reference recovery observations](../../../xtext/feature-set-state/reference-recovery-observations.json)
compare 102 inputs across eight grammars. A cross-reference creates its
implicit owner before matching the spelling. A missing or mismatched direct
keyword or terminal therefore leaves an object with the reference unset.
An empty datatype spelling also leaves a previous reference intact. When
a datatype spelling retains skipped tokens, linking uses that text and can
resolve a target with the recovered name. The cases compare scalar and list
references, feature set state, retained leaves, syntax messages and ranges,
and unresolved-reference ranges. Replay with the same generator command.

Replay these observations with the pinned generator harness.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/terminal-references/grouped-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven/repository --work-dir /path/to/new-replay
```

The [implicit spelling observations](../../../xtext/terminal-references/implicit-observations.json)
check eight grammar graphs. A spelling omitted from a cross-reference binds a
visible `ID` in the declaring grammar. The cases cover local and inherited
terminals, an EString parser rule, and an explicit spelling in a grammar without
`ID`. The negative cases include a missing declaration, a child declaration
invisible to the parent, an integer return, and a parameterized `ID` called
without arguments. NativeV82 checks the original reference span before rule
specialization. Replay with the same command and `implicit-observations.json`.

[Explicit spelling observations](../../../xtext/terminal-references/explicit-observations.json)
cover four models with resolved links and five rejected grammars. The positive
cases use an EString parser rule, a qualified inherited terminal and a
parameterized spelling with escaped identifiers and a forward reference.
The negative cases cover missing declarations and arguments, non-string
returns and a non-string spelling inside a false guard. Both toolchains
report the offending rule name's span in these ASCII grammars. Replay with
the same command and `explicit-observations.json`.

The [quoted reference recovery control](../../../xtext/terminal-references/string-recovery-observations.json)
compares reference spellings from the standard STRING terminal and from an
EString datatype rule named STRING. Both can resolve a partial string produced
by an invalid escape without a syntax diagnostic. The fixtures include forward
links and malformed Unicode escapes. A subsequent attribute assignment still
reports its own conversion error and retains its partial value. Replay with
the same command and `string-recovery-observations.json`.

## Conversion recovery

The [Boolean conversion control](../../../xtext/datatype-rules/boolean-observations.json)
compares datatype parser rules and terminals that return EBoolean. Both accept
case variants of true and false. When a matched spelling cannot be converted,
NativeV82 reports the error on the retained rule or token, leaves the property
at its default, and continues constructing subsequent objects. The shared
control compares the rejected inputs' diagnostic spans and recovered models.
Replay with the same generator command and
`fixtures/xtext/datatype-rules/boolean-observations.json`.

The [scalar recovery control](../../../xtext/datatype-rules/scalar-recovery-observations.json)
checks 25 inputs across six generated parsers. Integer overflow and invalid
enum spellings retain their diagnostic spans and leave the field at its
default. Invalid string escapes retain the decoded partial value along with
the diagnostic, including malformed Unicode escapes and mixtures of valid
and invalid escapes. Later objects remain in the recovered graph. The same
decoder handles grammar literals with strict admission. Isolated UTF-16
surrogates still require a compatible model string representation. Replay
with the same generator command and
`fixtures/xtext/datatype-rules/scalar-recovery-observations.json`.

The [end-of-input observations](../../../xtext/feature-set-state/required-eof-recovery-observations.json)
cover 150 inputs across eleven grammars with required keywords, terminals,
and enum values in entry rules and calls. An EOF mismatch attaches to the
final leaf, including hidden whitespace or a comment. When that leaf
already carries a syntax or conversion error, the retained document
reports the earlier error. Trailing trivia can hold the EOF error
separately. The controls also compare empty input, UTF-16 spans, and
deletion or insertion of the expected EOF marker. When a recovered datatype
call supplies no text, nullable attributes can receive null and mark the
feature set. A primitive conversion reports the null conversion error and
preserves the field. Replay with the same generator command.

The [custom STRING control](../../../xtext/datatype-rules/custom-string-observations.json)
checks matched tokens with alternate delimiters in terminals, datatype rules
and cross-references. Matching outer delimiters are removed, and interior
delimiter characters are retained. A mismatched closer or a one-character
token yields a partial value with a conversion diagnostic on assignment.
Reference lookup uses the partial spelling. Grammar literal parsing keeps
its strict quote and escape checks. Replay with the same generator command
and `fixtures/xtext/datatype-rules/custom-string-observations.json`.

The [quoted string recovery observations](../../../xtext/feature-set-state/quoted-string-recovery-observations.json)
cover 99 inputs across five grammars. Standard and custom `STRING` tokens
retain the same partial values, feature set state, and diagnostic messages
as Xtext. The cases include incomplete Unicode escapes, non-ASCII digits,
multiple malformed escapes, unclosed custom delimiters, and final backslashes.
Both direct terminal assignments and datatype calls preserve the location of
the conversion diagnostic. Replay with the same generator command.

The [unclosed token observations](../../../xtext/feature-set-state/unclosed-token-observations.json)
cover 65 inputs across seven grammars. An unterminated string or block
comment reached by the lexer is retained as a hidden leaf with its error.
The parser reports a lone unselected quote as a token mismatch. A final
parser error cannot replace a lexer error on the same leaf. A committed
terminal wildcard at EOF leaves the cursor in place so the terminal can
complete or report its next required character. Spaced wildcards remain
separate from the contiguous range operator. The corpus also compares the
exact lexer message when a wildcard splits a surrogate pair and the next
required character fails to match. The [successful split token case](../../../xtext/feature-set-state/split-wildcard-observations.json)
stores the isolated high surrogate with the local Model checkout and checks
both split leaves and the parser message for the low surrogate. That case
uses the paired isolated-string replay. Replay the observations with the
same generator command.

The [integer and converter binding control](../../../xtext/datatype-rules/integer-forms-observations.json)
compares signed decimal forms, leading zeros, Arabic-Indic digits, overflow
and invalid hexadecimal spellings through terminal and datatype parser rules.
NativeV82 also reports a conversion issue when a standard `ID`, `INT` or
`STRING` converter's output is incompatible with the rule's declared built-in
datatype. The grammar remains admitted, the field retains its default after
the error, and later objects survive. A datatype wrapper can still consume the
raw spelling of its child terminal. In a cross-reference, an `INT` spelling
such as `007` resolves against the converted name `7`. Replay with the same
generator command and `fixtures/xtext/datatype-rules/integer-forms-observations.json`.

The [reference conversion control](../../../xtext/datatype-rules/link-conversion-observations.json)
compares malformed integer spellings and overflow in otherwise valid
cross-references. Syntax analysis retains the spelling and the reference slot.
Linking reports the conversion failure at the reference span. If a later
assignment replaces the slot, only that active reference participates in
linking. The control also covers a valid spelling with no matching object.
Replay with the same generator command and
`fixtures/xtext/datatype-rules/link-conversion-observations.json`.

The [empty reference control](../../../xtext/datatype-rules/empty-reference-observations.json)
covers both a STRING terminal and a STRING datatype rule. The default linker
keeps a converted empty spelling unresolved even when an object has an empty
name. A name containing a space remains eligible. An overwritten reference
does not produce a diagnostic. Replay with the same generator command and
`fixtures/xtext/datatype-rules/empty-reference-observations.json`.

The [nominal converter control](../../../xtext/datatype-rules/nominal-standard-observations.json)
compares imported datatypes on rules named `ID`, `STRING`, and `INT`.
NativeV82 checks the standard converter's result against the datatype's
portable scalar binding and retains its declaration in the constructed model.
The control covers terminal and parser rules, including partial STRING
recovery, INT overflow, and a wider integer return that cannot receive the
standard INT converter's result. Replay with the same generator command and
`fixtures/xtext/datatype-rules/nominal-standard-observations.json`.

The [reference spelling control](../../../xtext/datatype-rules/reference-node-text-observations.json)
compares nullable spelling rules, hidden trivia around nested datatype
calls, and recovered references. The linker derives its spelling from the
retained tokens and their source gaps. In document analysis this includes
unexpected tokens deleted during recovery. A missing token contributes no
text. The controls compare syntax and linking diagnostics and the resulting
target identities. Replay with the same generator command and
`fixtures/xtext/datatype-rules/reference-node-text-observations.json`.

The [nullable reference write observations](../../../xtext/datatype-rules/nullable-reference-write-observations.json)
cover 34 inputs across three grammars. Empty calls preserve a scalar
reference's prior target and leave reference-list positions and set state
unchanged. A quoted token that the named STRING converter decodes to an
empty string creates an unresolved link at its own span. The controls compare
later replacements, forward references, and mixed resolved and unresolved
list members at their original indices.

## Parser operator boundaries

The [operator observations](../../../xtext/feature-set-state/parser-operator-boundary-observations.json)
cover 16 model inputs across six executable grammars and eleven syntax
refusals. Assignment, predicate, and qualification operators use contiguous
characters. The tests cover comments surrounding a valid operator,
comments splitting it, repeated or combined predicate prefixes, and an
unassigned datatype call followed by a full predicate. For refused grammars,
the native check compares the span of the first syntax error with Xtext.
Replay with the same generator command.

## Enum and action admission

The [enum control](../../../xtext/datatype-rules/enum-admission-observations.json)
compares distinct aliases for one enum literal and rejects reused or empty
spellings. The [action control](../../../xtext/resource-index/action-admission-observations.json)
compares class selection after keywords and across parser alternatives,
including a branch that delegates object creation to another rule. The
rejection cases cover action and rule-call replacement after construction,
actions in parser fragments, and guards inside assignment values. For the
guard cases, both engines report the opening angle bracket. Replay both
observations with the same generator command.

The [assigned action observations](../../../xtext/resource-index/empty-current-observations.json)
cover four grammar refusals and five model inputs. An assigned action whose
current object may still be unset is rejected at the authored action, including
after an optional object call and within a repetition. A simple action can
create the initial object for repeated captures. The replay compares nested
wrappers and their set state in containment order.

The [rootless capture observations](../../../xtext/resource-index/rootless-capture-observations.json)
cover 25 inputs across four grammars. A called object rule can parse successfully
without creating an object. After that call, a scalar capture creates its
wrapper and assigns null, preserving the unsettable field's explicit set state.
A list capture creates its wrapper with an empty, unset list. Subsequent
captures retain the wrapper already constructed. The controls also cover an
opposite reference and a called rule that constructs an object only when an
optional assignment matches.

The [rootless assignment observations](../../../xtext/resource-index/rootless-assignment-observations.json)
cover 45 inputs across four grammars. A called rule that returns no object
can still trigger construction of the assignment's receiver. A scalar or
list object assignment then preserves the existing value and set state.
A Boolean presence assignment also preserves the flag when its object rule
returns no object. The controls cover earlier true flags, omitted
assignments, reciprocal containment, and syntax recovery.

The [nullable enum parser observations](../../../xtext/datatype-rules/nullable-enum-observations.json)
cover 33 inputs across three grammars. An explicitly assigned empty parser
call reports a zero-width conversion error and preserves the enum field or
list and its set state. The cases include a delegated nullable rule and
repeated writes. The authored literal `null` is a valid enum spelling in one
grammar. A Boolean presence assignment can consume that rule's empty match
or an invalid enum spelling without converting it.

The [enum presence observations](../../../xtext/datatype-rules/enum-presence-recovery-observations.json)
and [enum value observations](../../../xtext/datatype-rules/enum-value-recovery-observations.json)
cover 66 inputs across six grammars. Inserting the missing keyword of a
single-literal enum returns that declared value without adding a source leaf.
It sets a `?=` flag, assigns the value with `=`, or adds it with `+=`
subject to list uniqueness. If the enum call returns no value after a
mismatch or a failed literal choice, the assignment preserves the feature
and its set state. The returned call can still create an implicit owner.
Replay both observation files with the same generator command.

## Boolean presence assignments

The [presence-assignment observations](../../../xtext/presence-assignment/observations.json)
cover writable single-valued `EBooleanObject` attributes on imported
classes. NativeV82 preserves absent values and declared defaults. A matched
keyword sets the attribute to true. The 12 model inputs exercise classes that
declare or inherit the imported attribute, including an imported child in
a generated model. The control also checks the corresponding Xtext refusals
for a list attribute and a generated subclass that would infer a conflicting
feature. Replay with the same generator command and
`fixtures/xtext/presence-assignment/observations.json`.

Ten more cases compare `?=` over datatype parser calls. A called datatype
parser can supply presence with an empty match. The Boolean assignment
consumes the match without converting the datatype's value. The controls
cover an omitted optional call, an empty required call, integer overflow
in the matched spelling, and recovery within the called rule.

The [token recovery observations](../../../xtext/resource-index/presence-token-recovery-observations.json)
cover 60 inputs across six grammars assigning a keyword, `ID`, or `INT` to
an unsettable Boolean. A missing-token insertion leaves the flag and its set
state unchanged. It can still create an implicit owner. A mismatch that
aborts the assignment leaves the owner absent if nothing has created it.
When recovery deletes an extra token and then matches the expected one,
the assignment sets the flag to true. Replay with the same generator command
and `fixtures/xtext/resource-index/presence-token-recovery-observations.json`.

## Primitive and nullable scalar assignments

The [scalar assignment observations](../../../xtext/scalar-assignment/observations.json)
cover both assignment directions for the eight standard Ecore primitive and
nullable datatype pairs. They exercise parser rules, inherited `INT`, and
explicitly typed terminals. NativeV82 preserves each rule and attribute's
declared type, including the destination's nullability and default value.
The 21 inputs cover omitted assignments, conversion errors, and an exact
64-bit integer above the range of lossless JavaScript numbers. The control
also checks the grammar refusal for assigning `EInt` to `ELong`. Replay
with the same generator command and
`fixtures/xtext/scalar-assignment/observations.json`.

Six additional controls check assigned choices whose branches declare
different scalar return types. Both engines refuse the tested choices
with mixed primitive and nullable returns or mixed numeric widths,
including grammars that generate the destination class. The nominal
assignment corpus also checks refusal for a choice between two string aliases.

The [grouped nullable observations](../../../xtext/feature-set-state/grouped-nullable-observations.json)
cover 16 inputs across two generated parsers. A grouped operand can select an
empty datatype call before the caller's next token. The primitive EInt call
reports a zero-width conversion error and preserves the prior value and set
state. The EIntegerObject call writes null and records the assignment. The
same controls cover both consuming alternatives, hidden comments, and a
partially matched alternative that fails conversion during recovery.

## Declared scalar aliases

The [nominal assignment observations](../../../xtext/nominal-assignment/observations.json)
cover imported scalar aliases with native codecs. NativeV82 can assign
between compatible aliases and between an alias and a compatible built-in
type. Values stored in aliased attributes carry the destination's exact
declaration. The 12 inputs cover parser rules, terminals, omitted values,
and integer overflow recovery. The control also checks Xtext's refusal of
an assignment between aliases with different integer domains. Replay with
the same generator command and
`fixtures/xtext/nominal-assignment/observations.json`.

The [nullable nominal observations](../../../xtext/nominal-assignment/nullable-nominal-observations.json)
cover 60 inputs across seven grammars. An empty call can clear an unsettable
nullable attribute or append one null member to a unique list. A primitive
alias reports a zero-width conversion error and keeps its previous value.
The named ID and STRING converters accept empty calls even with a
nonserializable alias. The named INT converter reports an error for an empty
call with a boxed integer alias. Replay the complete set on paired native Rust
and WASM with
`python -B fixtures/xtext/opaque-datatype-text/verify_paired.py --case nullable-nominals --model ../intersect-model`.
The locked Model revision covers 44 cases. The other 16 require nominal
collection null validation from the paired Model source.

The [literal observations](../../../xtext/nominal-literals/observations.json)
cover direct and grouped keyword assignments to a string alias and `?=`
assignments to a Boolean alias. NativeV82 binds these literal values to the
destination declaration and preserves absent values. The 10 inputs compare
construction and malformed-input recovery. The two rejected grammars
assign a keyword to an integer alias and mix a keyword with a nominal
datatype call in one assigned choice. Replay with the same command and
`fixtures/xtext/nominal-literals/observations.json`.

The [non-serializable datatype observations](../../../xtext/nonserializable-scalars/observations.json)
compare 37 inputs across fourteen grammars. An attribute with a non-serializable
datatype can store a compatible value supplied by a keyword, presence
assignment, parser rule, or terminal. NativeV82 uses the source type for
lexical conversion and retains the destination's declaration on the stored
value. When the source rule or terminal itself needs lexical conversion
through a non-serializable datatype, both engines report the conversion
failure and preserve the recovered model. A nested datatype rule can
contribute source text without converting it. In that case the enclosing
datatype rule owns conversion. The controls compare retained hidden text,
overflow, and recovery with an incomplete closing delimiter. Replay with
the same command and `fixtures/xtext/nonserializable-scalars/observations.json`.
The default `ID`, `STRING`, and `INT` terminal converters can also supply
values directly for compatible non-serializable return declarations. The
controls cover identifier unescaping, quoted escapes, leading zeroes, and
integer overflow at the assigned token.

Four grammar-admission controls cover missing imported classifiers, rule
calls, and action types. The pinned Xtext replay records 18 errors with
authored UTF-16 spans. The shared ordinary and inferred NativeV82 tests
compare the full message and span sets. Four more controls combine body,
linking, and inference errors. They check 19 diagnostics in the order recorded by the oracle fixture,
including grouped cross-references with multiple unresolved branches,
an empty keyword, and an unresolved return type that blocks feature inference.
[Independent linking observations](../../../xtext/grammar-admission/independent-linking-diagnostics-observations.json),
[Mixed body and linking observations](../../../xtext/grammar-admission/grouped-cross-reference-linking-observations.json)

Eight alias controls compare 28 diagnostics covering missing and escaped
qualifiers, imported fallback classification, and missing return and action
types. Nine further controls compare 27 diagnostics after alias recovery.
They cover type compatibility, cardinality, multiple failures, missing
features, and a separate unresolved assignment. The recovery pass uses the
same Rust feature checks and reads authored datatype labels for diagnostics.
[Mixed alias observations](../../../xtext/grammar-admission/mixed-metamodel-alias-linking-observations.json),
[Alias feature recovery](../../../xtext/grammar-admission/metamodel-alias-recovery-feature-observations.json)

Four controls compare 18 annotation, linking, and inference diagnostics,
including a final override and two invalid annotations on one terminal.
Four inheritance controls compare 19 diagnostics from parsed parents and
children, including a three-level chain. A clean child still receives the
parent report. Partial parent declarations are used only for diagnostics.
Four dependency controls compare 16 diagnostics when the parent is missing
or a parent rule is malformed. Four rule recovery controls compare 16 more,
including declarations after a failed rule with an explicit terminator and
unresolved implicit datatypes in rejected grammars. Two more controls
compare six diagnostics after an omitted terminator before an annotated
parent rule and on a standalone keyword assignment that needs EString
without Ecore in scope. An accepted control imports Ecore and compares
the model constructed with that assignment. Four alias-recovery controls
compare 11 diagnostics in both compilation paths. They cover a rule call
into a non-containment feature and a cross-reference into a containment
feature, plus cases where cardinality or target type takes precedence.

Nineteen controls compare 99 diagnostics in order after a missing
terminator. They include an unannotated bare header, a header with a hidden
clause, and an unfinished rule at end of file. End-of-file ranges follow
the last authored token, including whitespace or a comment. Child
controls verify that diagnostic linking can resolve the unfinished
parent declaration. Three standalone boundary controls compare four diagnostics. Six invalid argument lists compare 13
diagnostics for unresolved rules, terminals, missing formals, and
unresolved named parameters. Seven further controls compare nine diagnostics
for missing, misordered and repeated arguments and unresolved caller
parameters, including multiple diagnostics from a single argument list.
[Mixed annotation observations](../../../xtext/grammar-admission/mixed-annotation-linking-observations.json),
[Inherited admission observations](../../../xtext/grammar-admission/inherited-admission-linking-observations.json),
[Dependency admission observations](../../../xtext/grammar-admission/dependency-admission-linking-observations.json),
[Rule recovery observations](../../../xtext/grammar-admission/dependency-recovery-gap-observations.json),
[Rule boundary and datatype scope observations](../../../xtext/grammar-admission/rule-boundary-and-datatype-admission-observations.json),
[Recovered containment observations](../../../xtext/grammar-admission/recovered-containment-admission-observations.json),
[Rule boundary recovery observations](../../../xtext/grammar-admission/rule-boundary-recovery-observations.json),
[Unmarked rule boundary observations](../../../xtext/grammar-admission/unmarked-rule-boundary-observations.json),
[Standalone rule boundary observations](../../../xtext/grammar-admission/standalone-rule-boundary-observations.json),
[Rule argument observations](../../../xtext/grammar-admission/malformed-rule-argument-observations.json),
[Argument validation observations](../../../xtext/grammar-admission/rule-argument-validation-observations.json)

Five fixture sets cover missing terminators before unannotated return
clauses. Both NativeV82 compilation frontends compare 290 diagnostics in
order, with exact UTF-16 ranges, across 32 malformed grammars. The pinned
Xtext grammar tree retains the preceding `Broken` declaration and both
frontends resolve the child's call to it. With a bare qualified header,
the recovered body includes an unresolved qualified call. Rule names
that follow the colon can become partial declarations. A bare unqualified
header resumes the preceding body. A header with formals leaves
the parameterized call in the preceding body and starts recovery at the
return type. The repaired controls restore the semicolon and compare the
two models constructed through a child call to `Later`.

[Child calls and repaired controls](../../../xtext/grammar-admission/unmarked-boundary-continuation-observations.json)

The pinned verifier compares the recorded parent rule names, parameters,
body text and call bindings in all four controls. Run it from the Text
repository root with a JDK, the pinned Maven cache and a new output path.

```sh
python3 -B fixtures/xtext/datatype-fragments/verify.py \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir "$REPLAY_DIR" \
  --observations fixtures/xtext/grammar-admission/unmarked-boundary-continuation-observations.json
```


The variant verifier also compares the recovered classifier identities.
A keyword-only body can give the partial `Model` rule the Ecore
`EString` type. With an assignment in the body and a missing metamodel
scope, the classifier is absent. Intersect uses the grammar body and
metamodel scope to reproduce the resulting child-override diagnostics.
An unresolved unassigned call in the child can take precedence. The
follow-up cases cover a qualified call with arguments, an absent return
type, empty bodies, comments around qualification, and trailing rules.

[Return recovery variants](../../../xtext/grammar-admission/unmarked-return-recovery-observations.json),
[Return-clause and trailing-rule controls](../../../xtext/grammar-admission/unmarked-return-tail-observations.json)

Ten additional controls cover hidden clauses, qualified calls without
arguments, spaced colons, and end-of-file variants. Both compilation
frontends match all 87 diagnostics in these controls. The recovered
formal header at end of file reports its missing body on the final
authored token.
[Return-clause edge observations](../../../xtext/grammar-admission/unmarked-return-edge-observations.json)

Six standalone controls compare thirteen diagnostics for unavailable
argument parameters. A positional argument's value is checked after
the argument binds to a declared formal. The controls cover an
unresolved rule, a guarded unresolved call, a terminal rule, a parser
rule with no formals, and a surplus argument. A named argument control
checks both unresolved parameter references.
[Unresolved argument targets](../../../xtext/grammar-admission/unresolved-argument-target-observations.json)

## Datatype conversion provider gaps

The [EJavaObject assignment observations](../../../xtext/object-scalar-assignment/observations.json)
cover 15 inputs across six grammars. The pinned oracle records the actual
scalar type and EMF lexical form for strings, integers, long integers, and
presence Booleans. Text's locked Model revision requires an explicit
conversion registry for these declarations. The local Model source has a
typed scalar conversion entry point and an explicit capability query on the
registry. The query checks the provider selected for the destination's exact
declaration. The `ecore.java-object-scalar` provider matched the pinned Java
wire format for all seven present values in the fixture on native Rust and
WASM. A separate serializer check also matched an isolated UTF-16 surrogate
inside a string. An isolated replay paired local Model and Text sources and
registered the provider explicitly. Both the ordinary and inferred NativeV82
frontends originally rejected all six migrated grammars at imported-feature
assignment compatibility. A staged Text patch checks the exact provider
capability during admission and carries the rule, terminal, keyword, or
presence assignment's scalar type into runtime conversion. With this patch
and local Model, both frontends admitted all six and matched all 15 verdicts,
stored and recovered value projections, and diagnostic spans on native Rust
and zero-import WASM. Both frontends refused the grammars without the
explicitly registered provider. The staged patch requires a newer Model pin.

The [assignment branch observations](../../../xtext/object-scalar-assignment/mixed-branches-observations.json)
compare three grammar pairs at that boundary. Xtext 2.38.0 refuses a single
assignment whose grouped alternatives have different scalar declarations,
including primitive and boxed integers and values individually accepted by
an object datatype. Separate assignments in alternative branches and grouped
alternatives with one scalar declaration can generate successfully. Both
NativeV82 frontends in the paired replay matched all six admission outcomes
and all 15 inputs for the three admitted grammars on native Rust and WASM.
The shared regression also checks the three integer grammars with Text's
locked Model revision.

The [combined scalar and reference observations](../../../xtext/object-scalar-assignment/combined-observations.json)
use both staged patches on a single imported grammar. Both NativeV82
frontends matched the pinned oracle on five published models and three
invalid inputs, including ordered repeated targets, exact boxed values,
recovered graphs, and diagnostic spans. The native Rust and zero-import
WASM runs emitted identical projections after preparing each document
language from saved package JSON. The replay requires the explicit
conversion provider both for fresh compilation and for saved package
preparation.

The [opaque datatype observations](../../../xtext/opaque-datatype-text/observations.json)
and [nested contexts](../../../xtext/opaque-datatype-text/nested-context-observations.json)
cover 51 inputs across six grammars. An opaque parser rule or terminal supplies
source text to an enclosing string rule. Xtext converts the enclosing return.
The paired Model and Text sources preserve the opaque declaration and compare
composed strings, recovery and token leaves on native Rust and WASM. The
shared control checks the recorded refusal with Text's locked Model revision
and compares the models when a paired revision admits the declaration.

The [stored-value observations](../../../xtext/opaque-datatype-text/stored-observations.json)
show the remaining admission difference. Xtext admits the grammar when an
optional stored attribute has an opaque type. It diagnoses the failed
conversion when an input attempts to write that attribute. Intersect requires
the attribute's explicit conversion provider on the release-pinned path.
The maintained replay checks that refusal for both parser and terminal
assignments. The paired replay uses the same 22 observations to check
NativeV82 admission and verifies that NativeV81 still requires conversion
support during preparation.
The Model opt-in retains absent opaque scalars and empty opaque lists
without authored defaults. The paired Text candidate selects
that policy for the grammar's model import and its runtime structure. It
matches the 22 scalar cases and the [27 list cases](../../../xtext/opaque-datatype-text/stored-list-observations.json),
including bounded lists and recovery after failed writes. A conversion failure
leaves the unsettable list unset. The [12 empty-call cases](../../../xtext/opaque-datatype-text/empty-opaque-observations.json)
compare an omitted assignment with an explicitly invoked empty datatype rule.
The empty rule call reports a zero-width conversion diagnostic and leaves the
scalar or list unset. The [12 required-attribute cases](../../../xtext/opaque-datatype-text/required-opaque-observations.json)
exercise a required scalar and a bounded required list. Omitting the assignment
produces a syntactically valid draft with a lower-bound violation. Attempting
the assignment reports a conversion error and leaves the required slot empty.
The [16 grouped opaque cases](../../../xtext/opaque-datatype-text/grouped-nullable-observations.json)
check the selected parser call in scalar and list operand alternatives.
An empty match reports the conversion error at the end of the preceding
keyword, and a consuming or partially matched call reports it at the
matched source range. Both keep the assignment unset in the recovered graph.
The [18 inference cases](../../../xtext/opaque-datatype-text/inferred-opaque-observations.json)
cover an import-only entry, a generated root containing an imported object,
and generated scalar and list attributes typed by the imported datatype.
The paired candidate applies the same conversion policy during inference and
executable preparation. Omitted assignments preserve the model defaults,
and failed conversions preserve the generated graph and its set state.
The [16 generic import cases](../../../xtext/opaque-datatype-text/generic-opaque-observations.json)
exercise opaque scalar and list attributes on a specialized generic receiver.
They compare the imported entry and an inheriting grammar that generates an
outer document. The same eight imported-entry inputs also replay through
ordinary compilation with explicit runtime type selections. Java parser
diagnostics and resource models both use the grammar's first rule.
The [28 serializable opaque cases](../../../xtext/opaque-datatype-text/serializable-opaque-observations.json)
cover parser and terminal assignments and raw text inside an enclosing string
rule. An empty parser call yields null without invoking a converter. Scalar
absence remains null, while an explicit list assignment retains one null
member and marks the list set. Repeated empty calls honor list uniqueness.
Non-null spellings still require conversion, and failed writes preserve the
existing values and set state.
The maintained Text dependency still uses strict preparation.

The stored, inferred and generic cases also restore saved package JSON
before preparing the document language. The recovered models and
diagnostics are compared with the same Java observations.

Replay each Java observation file with `fixtures/xtext/datatype-fragments/verify.py`.
From the Text checkout, run the paired verifier with the five Model patches
on the exact commit selected by Text's lock.

```sh
python -B fixtures/xtext/opaque-datatype-text/verify_paired.py \
  --model ../intersect-model --stage-pinned-model
```

The verifier records the Model commit and tree, the ordered patch hashes,
the Text patch hash and the lock digest used by both builds. This scope
includes three opaque Model patches and two operation signature patches.
The runner applies the Text patch to a temporary copy. It checks 214 Java
document cases across 30 executable grammars, three terminal override
refusals, and eight generic cases through explicit type selection on
native Rust and zero-import WASM.

The isolated release preview also exercises the unchanged GEF DOT grammar.
Without the ID provider, `graph { }` prepares and constructs a model.
Writing `G` in `graph G { }` diagnoses the missing provider at the
identifier. The parser rule's opaque return chooses the exact datatype
conversion path even though the rule is named `ID`. With the provider,
the preview uses the existing 26-case Java replay. The FontName controls
also check that the `getFontFamilies` result type survives preparation
without a converter for its unused operation value. The typed
`EJavaObject` assignment fixtures still require the separate assignment
patch and an explicit provider.

The [named terminal observations](../../../xtext/opaque-datatype-text/named-terminal-observations.json)
separate inheritance from conversion. Xtext rejects an opaque return for
an inherited `ID`, `STRING`, or `INT` terminal at the replacement type.
Standalone grammars can declare these names and return the opaque type.
Xtext's default converters store the decoded identifier, decoded quoted
word, or integer. Renaming the terminals leaves nested source text intact
and makes the six stored writes fail. The shared native and WASM test
matches the 12 standalone cases with named defaults by registering an
explicit provider for each grammar's datatype. Text passes the matched
spelling to that provider. The opt-in `XtextOpaqueDefaults` adapter also
matches the 12 cases and chooses the defaults from the retained grammar.

The [rule-scoped observations](../../../xtext/opaque-datatype-text/rule-scoped-observations.json)
use one opaque declaration for two rules. In the parser grammar, both
rules consume `42`. The model stores a string from `ID` and an integer
from `INT`. The terminal grammar uses `^one` and `42` for the same two
slots. The document host installs `XtextOpaqueDefaults` and supplies a
registry that admits both payloads. The adapter converts by exact rule
and datatype declaration. Calls inside the surrounding string rule
retain the authored spelling. The replay covers 34 cases, including
integer overflow diagnostics and recovered models in both grammars.
Mixed Arabic-Indic and fullwidth digits construct the same integer as
ASCII digits. A comparison against JDK 21.0.6 checked all 65,536 UTF-16
code units and found the same 370 decimal digits as the pinned Model codec.
The oracle rejects supplementary-plane digits, superscript digits,
and Roman numerals in these custom grammars. Conversion diagnostics
preserve the original spelling, including quotes, backslashes, and tabs.
Without the adapter, the registry alone reads the shared decimal token
as an integer. A changed rule source span also prevents the adapter
from selecting the conversion.

The canonical replay uses `serialize_with_string_rules` with the adapter and
a fixture-owned inverse callback. Native Rust and zero-import WASM generate
44 recorded sources across the rule-scoped, nullable, parameterized and
applied datatype grammars. The pinned Java parser reads those outputs with
the same model values and no diagnostics. The cases exercise an escaped ID,
quoted STRING alternatives, decimal digit normalization, retained raw text
inside the enclosing string rule and omission of empty optional writes.
Without the selected policy, canonical verification rejects the model with
the string value `"42"` because the default parse stores the integer `42`.
Use `--check-canonical-outputs` with `verify.py` on each observation file.

The [preserving edit observations](../../../xtext/opaque-datatype-text/preserving-edit-observations.json)
replay the exact original and edited source with the pinned Java parser.
`SourceEditContext::new_with_string_rules` uses the selected rule conversion
policy for the baseline, canonical candidates, preserved text, and
checkpoint restoration. The test changes the identifier's string value
with one token patch and keeps the adjacent integer and the authored
spacing. A spelling that would reconstruct the old value is rejected.

The [nullable rule controls](../../../xtext/opaque-datatype-text/nullable-rule-scoped-observations.json)
compare six additional cases. Omitting an assignment or invoking an empty
`ID` leaves the value null. An explicitly assigned empty `INT` produces a
zero-width conversion diagnostic. Calls inside a containing string rule
continue to contribute source spelling. A separate host control supplies
a value for an empty call and verifies its normal registry binding.

The [parameterized defaults](../../../xtext/opaque-datatype-text/parameterized-default-observations.json)
exercise both Boolean options for `ID`, `STRING`, and `INT` with an
opaque return. The adapter uses the authored converter attached to
each compiled specialization and checks the retained rule and datatype
identities. The replay builds the adapter from the prepared document
package after removing the serialized specialization metadata. The nine
cases include nested raw spelling and overflow recovery.

The [applied datatype observations](../../../xtext/opaque-datatype-text/applied-default-observations.json)
cover 18 Java cases across parser-rule, terminal-rule, and nullable forms. Each grammar
returns one declared opaque classifier and assigns into two distinct
applications with string and integer type arguments. The Java fixture's
`Comparable<T>` instance type can represent both stored values. The shared
Intersect check registers the exact applications separately. When only one
provider is present, preparation reports the missing application. With both
providers, Intersect matches all 18 cases after preparing a saved package.
Parser-rule assignments carry the exact destination application into the
committed call. Terminal assignments select it directly. The adapter
retains both the application and provider identity on stored values.
Nested datatype calls contribute raw spelling, and explicitly assigned
empty calls preserve the nullable rule's diagnostic behavior.

The [applied cross-reference observations](../../../xtext/opaque-datatype-text/applied-reference-observations.json)
cover a grammar rejected during validation and nine model inputs for a grammar
with an `EString` wrapper. The direct grammar uses opaque-return `ID` and `INT`
rules as cross-reference spellings. The wrapper grammar passes the original
source text to the linker, including a caret or leading zeroes. The shared
replay checks the admission error span, link diagnostic ranges, recovered
targets, and exact applications on attributes written in the same input.

The compact-store replay uses the same host-selected adapter through
`evaluate_stored_with_string_rules`. It compares 76 resource verdicts and
all 47 successful models from the rule-scoped, nullable, parameterized,
applied datatype, and cross-reference observations. Document analysis
continues to compare recovered values and the ranges of syntax issues.

The [nested application observations](../../../xtext/opaque-datatype-text/nested-applied-observations.json)
cover 66 executable inputs across seven grammars. Scalar and list features
use `Opaque<Opaque<EString>>` and `Opaque<Opaque<EIntegerObject>>`. The
cases include a shared `ID` rule writing to both applications. The Text
regression checks the exact installed provider for each stored value,
constructed and recovered models, and diagnostic ranges.

The [forwarded fragment observations](../../../xtext/opaque-datatype-text/nested-applied-forwarded-observations.json)
add 64 executable inputs across four grammars. Two parameterized fragment
calls forward assignments to scalar or list features. Cases cover the same
specialized datatype rule writing to both closed applications, separate
specializations, and nullable list members. The replay checks the exact
closed application and the installed provider before comparing payloads.
The corpus includes 42 accepted inputs and 22 recovered models. The
`EString` wrapper preserves the authored spelling, including spaces
between contained tokens. The maintained Model pin runs the 48 scalar and
nonnullable-list cases. The staged Model also runs the 16 nullable-list
cases. For `root id number 42`, Xtext and the staged Model retain
`label = [null]`, while the maintained pin stores `label = []`.
[Applied list member support](../../../xtext/opaque-datatype-text/retain-applied-null-members-model.patch)

The [inherited application observations](../../../xtext/opaque-datatype-text/inherited-applied-observations.json)
record 16 executable Xtext inputs across two grammars using the same
[Ecore metamodel](../../../xtext/opaque-datatype-text/inherited-applied.ecore).
Concrete classes inherit the same opaque feature from `Box<T>` with distinct
type arguments. The raw containment reference supplies the grammar-visible
`Box` view. The Text regression verifies that the schema also retains both
applied parent projections and that each subclass's inherited attribute
uses the correct exact provider. The cases compare syntax issue ordering
and ranges and models after successful parsing and recovery. Before the
fix, Text rejected the grammar during schema registration with
`Multiple concrete runtime types for …#//Box`.

A control replaces the raw containment with separate `Box<EString>` and
`Box<EIntegerObject>` features. Text selects a raw class view for the grammar
while preserving both applied reference targets. It matches all three
Xtext models, including the inherited values and their exact providers.
The Model conformance checks verify that each reference still rejects the
other subclass.
[Closed-parent observations](../../../xtext/opaque-datatype-text/closed-parent-observations.json)

A second control uses `Box returns k::Box: StringBox | IntBox;`. Text resolves the return
through the source declaration shared by the raw and applied views. It
matches eight Xtext cases with the same concrete subclass values and
recovery diagnostics.
[Explicit return observations](../../../xtext/opaque-datatype-text/explicit-box-observations.json)

The crossed-parent control swaps the closed containment assignments. Xtext 2.38.0 admits the grammar
and constructs all three recorded models. EMF's structural validator reports
zero issues for all three. The maintained Text build rejects the grammar
during package compilation with `Containment type mismatch`. An isolated
probe selected the raw declaration for grammar admission. Document and
compact parsing constructed the same graphs as Xtext, including both
crossed containment edges. Exact Model validation reported `Reference type
mismatch` before publication in both modes. The closed-parent control
continues to verify both exact Model reference domains.
[Crossed-parent observations](../../../xtext/opaque-datatype-text/crossed-parent-observations.json)

The staged construction preview carries the committed owner, member, slot and
target to Model validation. Model checks that the raw class view and the
declared applied type share the exact classifier declaration. It then checks
the target and continues the existing structural checks over the original
schema. The fixture checks that direct validation of the same detached graph
still rejects the crossed writes.

The scalar preview covers successive writes to one field and omitted fields.
A second metamodel adds a reciprocal container reference to each field. The
preview matches all ten JDK-generated Xtext projections across crossed and
correctly typed assignments, including replacement and reciprocal links.
The preceding staged Model compiler rejects this metamodel with
`Inconsistent opposite …integersOwner`. In the preview, import checks
reciprocal ownership by the exact classifier and member declarations. It
retains the exact reference target of each applied projection.
[Scalar observations](../../../xtext/opaque-datatype-text/crossed-scalar-observations.json),
[Crossed opposite observations](../../../xtext/opaque-datatype-text/crossed-scalar-opposite-observations.json),
[Correctly typed opposite observations](../../../xtext/opaque-datatype-text/closed-scalar-opposite-observations.json)

Apply the two preview patches in adjacent `model` and `text` staging
directories. The Model base is
`c3a346e62e0c875feba135035387010cc7f09383`. The Text base is the staged
generic-class replay recorded in the release plan. Copy the crossed-parent,
crossed-scalar, crossed-scalar-opposite, and closed-scalar-opposite observation
files and both scalar Ecore fixtures to the staged Text fixture directory. The
Text patch selects the adjacent Model sources in its preview lockfile.
[Model preview patch](../../../xtext/opaque-datatype-text/crossed-containment-model-preview.patch),
[Text preview patch](../../../xtext/opaque-datatype-text/crossed-containment-text-preview.patch),
[Staged Text base](../../../../docs/release-plan.md#12-hour-handoff)

The linked reference controls construct named boxes through a raw containment
and resolve their closed references. Eight Xtext cases cover forward and
backward names and links to a sibling application even when the grammar
names a narrower target. The linked-reference preview exercises default
document and compact lookup and the explicitly selected Xtext resource
scope. It checks that standalone Model validation and an installed strict
resolver retain the exact reference domains. Model verifies the declaration
of a raw view before accepting the parser's record of each resolved slot.
Nine further cases cover scalar overwrites in both directions and repeated
crossed targets in contiguous and interleaved unique reference lists. The
same staged production sources match those Xtext graphs on native Rust and
zero-import WASM.
[Reference shape observations](../../../xtext/opaque-datatype-text/generic-link-shape-observations.json),
[Correctly typed control](../../../xtext/opaque-datatype-text/closed-links-observations.json),
[Crossed link observations](../../../xtext/opaque-datatype-text/crossed-link-observations.json),
[Ecore fixture](../../../xtext/opaque-datatype-text/crossed-links.ecore)

Apply the linked-reference patches after the crossed-containment preview.
Copy the linked observation files, the reference shape observations, and
both linked Ecore fixtures into the staged Text fixture directory.
[Linked Model patch](../../../xtext/opaque-datatype-text/linked-reference-model-preview.patch),
[Linked Text patch](../../../xtext/opaque-datatype-text/linked-reference-text-preview.patch)

Replay the observation files with the pinned JDK and Maven cache from the
repository root. Use a fresh work directory for each replay.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" \
  --work-dir /path/to/new-replay \
  --observations fixtures/xtext/opaque-datatype-text/inherited-applied-observations.json
```

The [applied named-entry observations](../../../xtext/opaque-datatype-text/applied-entry-observations.json)
cover 13 direct calls to the generated `ID`, `INT`, and `Outer` parser entries
in the nullable applied datatype grammar. The entries return raw token text
or an empty result, including values such as `2147483648` that fail conversion
when written to an attribute. Intersect checks successful values through its
named-entry API and checks recovered text and syntax ranges through document
analysis with the rule-scoped conversion adapter installed. Use the applied
datatype observations as `--observations` and the named-entry observations as
`--named-entry-observations` in the Java verifier.

The [applied default-entry probe](../../../xtext/opaque-datatype-text/applied-root-observations.json)
uses the same nullable `ID` as the only parser rule. Java Xtext loads and
validates the grammar, then its generator refuses it because it has no
production rules. The Java replay verifies this failure before compilation
or input execution. With both exact applications registered, Intersect reports
that the selected grammar is a declaration library and requires a generated
model context.

The [nominal override observations](../../../xtext/terminal-overrides/nominal-terminal-override-observations.json)
check two string-backed datatype declarations. Java and Intersect accept
an override with the original declaration and reject an override returning
the other declaration at its type reference.

The [authored opaque default observations](../../../xtext/opaque-datatype-text/authored-default-provider-refusal-observations.json)
cover four grammars with an explicit default literal for an opaque
`java.lang.Object` attribute. Grammar validation succeeds for both parser
and terminal assignments, with either serializability setting. EMF generates
the provider classes, and javac rejects the uninitialized default field.
All four runs stop before language parser generation or model execution.

The [deferred attribute candidate](../../../xtext/opaque-datatype-text/defer-opaque-attribute-conversion-model.patch)
adds an explicit preparation mode for opaque attributes.
With this mode, grammar preparation can retain unset scalars and empty
collections. Authored defaults and present writes still require an exact
codec, and validation still checks multiplicity and list positions.
Java replays also verify all 28 serializable opaque cases in the corpus.
The self-host grammar replay below matches all 8,211 rows on both targets
using the broader Model candidate and the Text patch.

The [combined replay](../../../xtext/object-scalar-assignment/verify_paired.py)
also runs these opaque datatype cases alongside typed scalar assignments and
linked-reference occurrence checks. Run it with `--model ../intersect-model`
and `--with-opaque`. It checks that typed writes still require their registered
conversion provider and compares the native projection with the zero-import
WASM projection. Adding `--with-date-policy` includes the 32 date policy cases
and exact scalar checks. The release pin predates Model's deferred opaque
preparation and typed scalar conversion APIs. This replay uses the local
paired sources.

To stage the scalar extensions from the maintained Model pin, apply the
[reference occurrence candidate](../../../xtext/imported-assignment-v66/retain-linked-reference-occurrences-model.patch)
and preceding Model candidates, then the
[invocation date policy](../../../xtext/scalar-assignment/invocation-date-policy-model.patch)
and [exact decimal scale](../../../xtext/scalar-assignment/exact-decimal-scale-model.patch).
The date policy is selected by the caller for one invocation and covers both
built-in and scalar-backed nominal dates. An explicit numeric offset
determines the instant directly. The decimal codec checks the final scale
after accounting for fractional digits, which preserves boundary values
without rounding. The combined native and zero-import WASM replay passes
all 32 configured date cases and the 74-case exact-scalar suite. Its default
date control uses the deterministic fallback for `CET`. The configured
replay uses the supplied zone resolver for the same spelling.

## Imported collection assignments

The [scalar collection control](../../../xtext/scalar-collections/observations.json)
compares twelve inputs with unique string and integer attributes and a nonunique
string attribute. NativeV82 keeps the first occurrence of each converted value
in a unique attribute, including equivalent spellings such as `a` and `^a`
or `7` and `007`. Document snapshots retain every token. Evaluation stores
index these attributes for repeated membership lookups. Replay with the same
generator command and `fixtures/xtext/scalar-collections/observations.json`.
The cases include a repeated choice of keyword or identifier and repeated
writes to the same single-valued attribute.

The [keyword recovery observations](../../../xtext/feature-set-state/keyword-recovery-observations.json)
compare 74 inputs across four grammars using direct keywords or keyword
choices with `=` and `+=`. An inserted keyword leaves the feature and its set
state unchanged, even when the assignment creates the implicit owner. A
mismatch or failed choice before the first assignment leaves the object
absent. Deleting an extra token and matching a real keyword supplies its
declared spelling. Replay with the same generator command and
`fixtures/xtext/feature-set-state/keyword-recovery-observations.json`.

The [conversion recovery controls](../../../xtext/scalar-collections/conversion-recovery-observations.json)
compare twelve more inputs. A failed conversion preserves the previous
integer value and subsequent assignments can still replace it. String
recovery can supply a value that replaces the previous string. The grouped
integer list omits unconverted elements and retains later valid elements.

The [bounded collection control](../../../xtext/scalar-collections/bounded-list-observations.json)
covers imported lower and upper bounds on attributes, containment, and
non-containment references. Both parsers retain out-of-bounds values for
inspection. When Model validation reports a count violation, NativeV82
reports the affected features on their owning objects, including multiple
violations in one input. Replay with the same generator command and
`fixtures/xtext/scalar-collections/bounded-list-observations.json`.

The [reference validation observations](../../../xtext/imported-assignment-v66/validation-addendum-v2/record.json)
cover imported non-containment references with default, explicit true and
explicit false uniqueness. The shared control compares the ordered target
lists for all 12 resolved graphs through direct evaluation and document
analysis. It also checks diagnostic ranges for six invalid inputs, including
the recovered graph after a missing spelling and the unresolved occurrence
after a failed link. With Text's locked Model revision, four fully resolved
graphs are recovered observations because strict validation reports repeated
targets. With the staged Text patch and local Model, NativeV82
publishes all 12 resolved graphs and preserves the order and target of each
authored occurrence. Validation checks the exact owner, feature, position
and resolved target before accepting a repeated non-containment reference.
Strict Model validation still rejects the four graphs with repeated targets
on unique features. Native Rust and zero-import WASM also matched the six
invalid inputs' refusal and diagnostic spans. The staged Text patch requires
a newer Model pin.

The [ordinary Text replay](../../../xtext/object-scalar-assignment/verify_paired.py)
accepts `--references-only --stage-pinned-model`. It archives Text's locked
Model revision, applies the single [linked reference occurrence patch](../../../xtext/imported-assignment-v66/retain-linked-reference-occurrences-model.patch),
and stages the Text linking patch. It compares 18 reference observations and
12 cross-resource cases on native Rust and zero-import WASM.

The [Model stager](stage_model_candidate.py) also exposes `--reference-occurrences`
for reuse with the [frozen loader replay](../../../xtext/imported-assignment-v66/verify_frozen_occurrences.py).
The loader stages its own linking patch and compares the same 18 observations
on both targets, including navigation spans and ordered targets. The staged
checkout is supplied via `--model`.

The [required reference control](../../../xtext/required-reference/observations.json)
compares an omitted required reference, resolved links in both source orders
and a missing spelling token. Xtext constructs the model when the optional
grammar clause is absent, and EMF reports the missing required feature during
structural validation. NativeV82 also preserves that graph and reports the
missing feature during model validation. Replay with the same generator
command and `fixtures/xtext/required-reference/observations.json`.

## Opposite references

The [opposite reference control](../../../xtext/opposite-references/observations.json)
compares one-to-one and one-to-many non-containment pairs, conflicting
assignments, and containment with an inverse container reference. NativeV82
preserves authored non-containment links and reports missing reciprocals
during structural validation. Constructing containment still supplies its
inverse. The recovered graph retains the authored links when validation
fails. Replay with the same generator command and
`fixtures/xtext/opposite-references/observations.json`.

The [mixed validation control](../../../xtext/opposite-references/mixed-structure-observations.json)
compares collection bounds, reciprocal references, and unresolved names on
the same syntactically valid model. When a count or reciprocal check fails,
NativeV82 reports both kinds of structural issue. An unresolved name can
coexist with either issue on the recovered graph. Replay with the same
generator command and
`fixtures/xtext/opposite-references/mixed-structure-observations.json`.

The [scalar containment control](../../../xtext/opposite-references/scalar-containment-observations.json)
covers replacement of a single-valued child. Ordinary NativeV82 evaluation,
document analysis, and open-draft construction retain the final child's
subtree and inverse. A replaced subtree contributes neither model objects
nor pending references to linking. Its source tokens remain in the
document. The draft control also retries the same source after rolling
back the caller's transaction for an incomplete replacement. Replay with
the same generator command and
`fixtures/xtext/opposite-references/scalar-containment-observations.json`.

## Grammar parent admission

The [multiple-parent observations](../../../xtext/grammar-admission/multiple-parents-observations.json)
cover disjoint siblings, competing declarations, a local override, and
references from sibling rules. Xtext parses the headers and rejects each
grammar during validation at the second parent name. NativeV82 reports the
same source span through ordinary and inferred admission. The authored
syntax still retains both names.

Replay the observations with `fixtures/xtext/datatype-fragments/verify.py`.

## Guarded sequences

The frozen [guard-sequence observations](../../../xtext/guard-sequences/observations.json)
cover 135 executable inputs across 12 imported and four inferred grammars.
NativeV82 compares admission of those grammars, all parse verdicts,
constructed and recovered graphs, and the start positions of document syntax
issues. The guarded calls cover omission inside mandatory and repeated
sequences, nested alternatives, fragments, and both Boolean parameter values.

Fresh runs of the pinned generator also checked the full range for EOF
mismatches on the last significant token, trailing whitespace, and empty
input. The runtime retains the range of the node to which it attaches an EOF
issue. An error on an actual token keeps the token range. The historic
fixture directory retains its original preimplementation results and inputs.

## Import-only grammar

[ImportedModel.xtext](../../../xtext/imported-model/ImportedModel.xtext)
constructs models from a supplied Ecore package without generating a new
metamodel. The NativeV82 inference request selects the original imported
package after migration and retains it through source replay.
[The Java observations](../../../xtext/imported-model/ImportedModel.observations.json)
cover empty containment, normal and forward links, escaped identifiers,
an unresolved name, and a missing reference token. The shared test compares
five verdicts, four syntax-valid graphs, and two diagnostic spans.
Use the same verifier with `--fixture imported-model`.

[ImportedSiblingModels.xtext](../../../xtext/imported-model/ImportedSiblingModels.xtext)
adds two separately authored Ecore packages. The catalog package defines the
entry type. The product package extends a catalog class and is imported by
the grammar over its own source edge. The paired local Model and Text builds
match three Java verdicts, two valid model graphs, and one diagnostic span on
native Rust and WASM. [Observations](../../../xtext/imported-model/ImportedSiblingModels.observations.json)

Use `--fixture imported-sibling-models` for the Java replay. The
[Rust control](../../../xtext/imported-model/imported_sibling_models.rs)
uses the paired Model and Text source checkouts. Text's current locked Model
revision still restricts runtime sources to the entry package's dependencies.

## Xtext's own grammar

The unchanged [Xtext.ecore](../../../definition-conformance/upstream/xtext/org/eclipse/xtext/Xtext.ecore)
refers to the standard Ecore library through Eclipse's workspace URI.
Migration can now bind those references to the explicitly selected standard
Ecore source and preserve its datatype identities. A separately declared
workspace resource takes precedence. [StandardEcoreLinks.java](StandardEcoreLinks.java)
checks the three original reference targets using the same explicit workspace
URI mapping and the pinned Xtext 2.38.0 comparison classpath.

With the local Model and Text sources paired and the standard
`EJavaObject` scalar converter selected, admission of the unchanged
[Xtext grammar](../../../definition-conformance/upstream/xtext/org/eclipse/xtext/Xtext.xtext)
advances past non-containment references with proxy resolution disabled.
[ProxyResolution.java](ProxyResolution.java) verifies that an ordinary read
leaves a non-resolving reference pending and an explicit resolution finds its
target. The frozen linker preserves that policy during resolver reads and
still resolves the reference during its explicit linking pass.

Model accepts `instanceClassName` and `instanceTypeName` on EClasses as
retained source metadata. Object identity and inherited features come from
the metamodel declarations. In the unchanged input, the affected class is
`EStringToStringMapEntry`. [EClassInstanceNames.java](EClassInstanceNames.java)
checks declared class identity, feature inheritance and EMF's Java map adapter
on the pinned comparison stack. Intersect's check covers the declarative object
graph.

[EObjectOperationTypes.java](EObjectOperationTypes.java) verifies that the
canonical Ecore `EObject` can type a parameter and a result without adding
reflection operations to the declaring class. Intersect preserves that exact
source identity even when the schema materializes only the declaring class.
Model also retains one copy of the explicitly selected conversion contract
when multiple runtime keys refer to the same `EJavaObject` declaration.

`NativeV82` checks an assigned action against the types that can reach
`current` when the destination class is imported. The
[Java admission control](AssignedActionAdmission.java) covers six cases across
a single action, alternatives and a repeated action. The
[Rust control](../../../../crates/intersect-text/tests/assigned_action_current.rs)
also checks construction of the original object and its optional wrapper.
NativeV82 binds cross-references to materialized standard Ecore classes using
the exact pinned source and declaration path. The unchanged grammar now passes
admission on native Rust and WASM with the local Model and Text sources paired
and the `EJavaObject` scalar converter selected. [XtextSelfAdmission.java](XtextSelfAdmission.java)
checks Java Xtext 2.38.0 admission and all four sites that reference
`EPackage`, `EClassifier` or `EEnumLiteral`.
[xtext_self_admission.rs](xtext_self_admission.rs) runs the paired-source admission
and draft construction controls. The ordinary NativeV82 frontend accepts the
exact pinned Ecore resource under the structural source limit. The shared
[sample grammar](SelfHostTiny.xtext) exercises a character range, a single
keyword and an incomplete range. Native Rust and WASM match the projections
from the Java Xtext control for the two valid inputs and reject the incomplete
range. Draft construction preserves each authored reference spelling, span and
target class for the linker. The fixture scope binds both metamodel references
and the action's classifier reference, then runs the frozen model's structural
validation. It obtains the generated package and classifier names from native
inference over the sample and the imported package identity from pinned Ecore.
The linked targets match Java Xtext's package URIs and classifier name.
The paired-source control also compiles and runs a separate inferred grammar
with an explicit pinned Ecore import. Its schema contains the generated
`Root` class, whose `EString` feature receives the terminal value.

At Text's maintained Model revision, migrating the Xtext metamodel with the
installed standard Ecore dependency reports `Missing explicit output URI`
for the standard library. The
[retained Ecore migration candidate](retain-standard-ecore-migration.patch)
applies after the [canonical admission candidate](../openhab-models/canonical-ecore-model.patch)
on Model revision `11c33990a50cb4074d4f97619687a6b33358e560`. It preserves
the installed library and the dependency edge when the migration selects
an output URI only for the consuming metamodel. Its regression checks a
relative datatype reference and the explicit output requirement for edited
Ecore source. With both candidates, unchanged `Xtext.ecore` proceeds to
resolution of its authored
`platform:/resource/org.eclipse.emf.ecore/model/Ecore.ecore` address.

The [workspace URI candidate](resolve-standard-ecore-workspace-uri.patch)
applies after those two patches. It preserves precedence for an explicitly
mounted resource and resolves the installed library only through an exact
declared dependency. With all three patches, native Rust and WASM migrate
the unchanged metamodel and reach admission of `Xtext.xtext`, which requires
a conversion registry. The pinned Model recognizes `ecore.class` but has
no `ecore.java-object-scalar` provider.

The [native scalar provider candidate](../../../xtext/object-scalar-assignment/native-java-object-scalars-model.patch)
adds source-bound conversion for the pinned `EJavaObject` declaration. It
matches the seven recorded object-assignment payloads and ten additional
EMF wire cases on native Rust and zero-import WASM. The additional cases
cover all eight boxed primitives, null code units, supplementary characters,
and isolated UTF-16 units. With this provider registered, the pinned Model
next requires a converter for the exact standard `EEnumerator` declaration
while processing the Xtext metamodel import.

The [nonserializable declaration candidate](../../../xtext/opaque-datatype-text/retain-nonserializable-declarations-model.patch)
preserves the identity of an unused nonserializable datatype without
requiring a codec. The strict compiler still checks provider requirements
for attributes and operation signatures. This includes `EEnumLiteral.instance`,
a transient attribute of type `EEnumerator` in the installed Ecore model.
That candidate still requires a codec for the field.

The [transient materialization candidate](../../../xtext/opaque-datatype-text/materialize-unset-transient-opaque-model.patch)
applies after the declaration candidate. Package materialization retains an
optional, single-valued transient attribute of a nonserializable datatype
with an unset value. A present write still requires conversion. The
regression also checks that persistent, required, multivalued, and explicitly
defaulted attributes continue to require a codec. With this candidate,
admission of unchanged `Xtext.xtext` advances to the imported metamodel's
`eStructuralFeatures.resolveProxies` attribute.

The [reference proxy policy candidate](retain-reference-proxy-policy-model.patch)
retains explicit `resolveProxies="false"` on non-containment references. On
native Rust and zero-import WASM, ordinary reads preserve pending proxies
and explicit linking resolves them. The [pinned Java oracle](ProxyResolution.java)
confirms the same behavior. The candidate advances admission on both targets
to `eClassifiers.instanceClassName`.

The [EClass metadata candidate](admit-eclass-instance-metadata-model.patch)
accepts the instance names already retained by migration. The [Java
oracle](EClassInstanceNames.java) and the native Rust and zero-import WASM
controls preserve distinct declarations that share a host name. A subclass
with an unavailable host type still constructs a model object with its
declared class identity and inherited feature. On both Rust targets, the
unchanged `Xtext.xtext` admission now reaches operation signature validation,
which rejects the canonical Ecore `EObject` parameter or result type as an
unknown class.

The [EObject signature candidate](retain-eobject-operation-identity-model.patch)
uses the exact installed Ecore declaration for operation parameters and results
in explicitly materialized schemas. The [Java oracle](EObjectOperationTypes.java)
and both Rust targets observe one declared operation on the owning class.
Native Rust and zero-import WASM also reject an absent or mismatched reference
context. With this candidate, admission of unchanged `Xtext.xtext` reaches an
invalid operation datatype conversion contract on both targets.

The [conversion contract candidate](deduplicate-operation-conversion-contracts-model.patch)
retains one copy of a source-bound contract when multiple runtime datatype
keys select it. The operation regression uses two keys for the same
declaration and checks both the parameter and result identities. With the
ten candidates applied in the order above, the unchanged `Xtext.xtext`
passes grammar admission on native Rust and zero-import WASM. The staged
grammar replay matches all 8,211 Java Xtext 2.38.0 rows on both targets,
including linked models for Common Terminals, Statemachine, and the openHAB
grammars in this fixture.

The same draft frontend parses the full unchanged `Xtext.xtext` using a
bounded test grant of 10 million parser steps and up to 4,096 objects. With
the Xtext language's identifier converters explicitly bound to the grammar
source, native Rust and optimized WASM match the pinned Java parser's 585
objects and 412 non-default stored scalar values in containment order. The
full debug WASM replay passed with a 4 MiB linker stack. Java's
optional `linked` oracle argument also projects the validated resource.
Intersect parses the selected, unchanged `common.Terminals` source in the
same store and uses the pinned Ecore and Xtext packages for reference targets.
The fixture scope resolves authored references. Its explicit completion
provider uses native inference for omitted rule types and supplies Xtext's
implicit terminal calls and metamodel links. Both native Rust and optimized
WASM compare the validated containment tree and resolved target identities
with Java. This comparison includes 609 linked objects, 200 authored
references and 105 implicit references.

The same replay now compares the linked Common Terminals resource itself.
Java loads the preserved source explicitly, and the oracle checks that
`Xtext.xtext` resolves to that instance. Both Rust targets match the full
Common Terminals containment projection of 82 objects, 55 stored scalar
values, six authored references and 12 implicit references. Each target
also checks that every object in the resource is reachable from its root.

The replay also parses unchanged Eclipse Statemachine and openHAB Sitemap
through the self-hosted Xtext grammar. Both resources link to the same pinned
Common Terminals instance. The scope supplies generated package and classifier
identities from NativeV82 inference, with a 512-declaration grant. The
Statemachine projection matches 69 objects, 55 stored scalar values, 16
authored references and 19 implicit references. The Sitemap projection matches
1,744 objects, 1,392 stored scalar values, 389 authored references and 71
implicit references. These comparisons include Statemachine cross-reference
spellings inferred from `ID` and Sitemap links to generated and imported types.

The replay also compares the unchanged openHAB Thing, Items, and Persistence
grammar resources. Thing and Items use their own terminal declarations.
Persistence resolves to the selected Common Terminals instance. Across the
three grammars, both Rust targets match 813 linked objects, 594 stored scalar
values, 191 authored references, and 110 implicit references. This includes
all 14 Items enum-literal links, scoped through the return type of the owning
enum rule to its inferred enum declaration. The replay materializes those
literal targets in the explicit Xtext fixture scope.

The [imported enum control](../../../xtext/enum-composition/EnumScope.xtext)
uses the existing Ecore package with two enums that both declare `Red` and
`Blue`. Native Rust and WASM match Xtext across 25 linked objects, 14 stored
scalar values, and all 14 authored reference targets. The five enum-literal
references include two distinct keywords that link to the same `Shade.Red`
and two names that instead resolve within `OtherShade`. The fixture binds the
imported namespace explicitly and migrates the Ecore source for native
inference. The Xtext fixture scope links to the literal identities from the
original Ecore declaration and completes both omitted `Blue` keywords with
the imported literal's serialized spelling `blue`.

The [executable enum observations](../../../xtext/enum-composition/implicit-spelling-observations.json)
run the same authored grammar through the generated Xtext parser and
NativeV82. Both aliases for `Red` produce the same model value, `blue`
produces `Blue`. The authored name `Blue`, the `Other` rule's keyword
`oxblood`, and the unrecognized spelling `cool` produce matching syntax
diagnostics and recovered models.

The [local reference scope control](../../../xtext/terminal-references/LocalReferenceScope.xtext)
compares a local terminal named `ID` with `super::ID` and the fully qualified
Common Terminals rule. In the linked grammar, the omitted spelling targets the
local declaration. Both qualified calls keep their explicit-call flag and
target the inherited declaration. The local terminal's inferred `EString`
type retains the inherited Ecore import. The self-hosting replay matches 39
linked objects, 28 stored scalar values, and 19 reference targets for this
grammar. The scope and completion code is specific to the Xtext fixture.

The [six executable cases](../../../xtext/terminal-references/local-reference-scope-observations.json)
also compare syntax verdicts, recovered models, and link diagnostics. Only the
local spelling accepts `#second` and resolves it to the authored target. The
inherited spellings accept `second`, which has no matching target in the
model. All three forms reject the other spelling at the reference site.

The [shorthand super cases](../../../xtext/terminal-overrides/shorthand-super-observations.json)
compare three grammars and 12 executable inputs. A visible rule named `super`
takes precedence in both a parser and a terminal override. With no such
rule, the shorthand in the terminal override calls the inherited `ID`
declaration. The self-hosting projection of [that grammar](../../../xtext/terminal-overrides/ShorthandSuperScope.xtext)
also matches the inherited target and its explicit-call flag. This flag is
set by the Xtext fixture's completion code.

The [parameter scope control](../../../xtext/inference-parameters/ParameterScope.xtext)
compares caller and callee parameter identities when both rules declare
`Flag`. In `Flag=Flag`, the name on the left links to the called rule and the
forwarded value on the right links to the enclosing rule. The linked grammar
also retains the positional argument's parameter and the bindings in both
guard expressions. The [six executable inputs](../../../xtext/inference-parameters/parameter-scope-observations.json)
compare branch choices, stored values, diagnostic ranges and recovered models.

Run the paired replay with Python 3.11+, the JDK used for the pinned oracle,
and the cached comparison JARs. The runner verifies the JAR digests and
compares every row. The WASM module runs without host imports. The default
run also checks strict compilation with its getter declarations and executes
the live Model getter controls.

The [staging command](stage_model_candidate.py) archives Text's pinned Model
commit, applies ordered patches, and records the base tree and patch digests
in `candidate.json`. To preview the candidate on another Model commit, pass
its full Git ID with `--model-revision`. The preview keeps Text's checked-in
dependency pin and lock intact. Use `--xtext-live-getters` to stage the
candidate with the [portable Ecore getters](live-ecore-getters-model.patch). The output
directory must be new. Pass its `model` subdirectory to the replay. The
28-patch candidate matches all 8,211 rows and passes the live getter controls
on native Rust and zero-import WASM. Java runs the pinned comparison only.

```sh
python -B fixtures/compatibility/upstream/xtext/stage_model_candidate.py \
  --model ../intersect-model --out "$GETTER_CANDIDATE" --xtext-live-getters
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='-C link-arg=-zstack-size=4194304' \
python -B fixtures/compatibility/upstream/xtext/verify_self_admission.py \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" \
  --model "$GETTER_CANDIDATE/model"
```

The verifier's `--grammar-only` switch runs the same row comparison with
an empty fixture behavior package.
The ten patches selected by `--xtext-grammar` match all 8,211 grammar
replay rows on native Rust and zero-import WASM.
The 19-patch stack used for the [Pilot host
replay](../../../native-pilot/v1/README.md#construction-with-the-language-host)
also matches all 8,211 grammar replay rows on native Rust and zero-import
WASM with Java tools guarded during Intersect execution.

```sh
python -B fixtures/compatibility/upstream/xtext/stage_model_candidate.py \
  --model ../intersect-model --out "$GRAMMAR_CANDIDATE" --xtext-grammar
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='-C link-arg=-zstack-size=4194304' \
python -B fixtures/compatibility/upstream/xtext/verify_self_admission.py \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" \
  --model "$GRAMMAR_CANDIDATE/model" --grammar-only
python -B fixtures/compatibility/upstream/xtext/stage_model_candidate.py \
  --model ../intersect-model --out "$CANDIDATE"
python -B fixtures/xtext/object-scalar-assignment/verify_paired.py \
  --model "$CANDIDATE/model" --with-opaque --with-date-policy
```

To replay an existing staged Text workspace, pass that workspace directly.
The verifier checks the Model and build-support pins in the staged lock and
the replay lock. Cargo uses the locally available immutable Git revision.

```sh
python -B fixtures/xtext/object-scalar-assignment/verify_paired.py \
  --staged-text "$STAGED_TEXT" --with-opaque --with-date-policy \
  --self-host-jdk "$XTEXT_JDK" --self-host-maven-cache "$XTEXT_MAVEN_CACHE"
```

The paired fixture declares exact, receiver-only external getters in Rcore
for `EStructuralFeature.defaultValue`, `EClassifier.defaultValue`, `EAttribute.eAttributeType`,
`EReference.eReferenceType`, `EReference.container`, and `ETypedElement.many`
and `required`. It binds the native implementations to those declarations and
checks their outputs against the effective members on a live store. The
classifier getters follow direct and concrete generic type links. The fixture
also checks enum subtyping, edits to opposite containment, and the Ecore
multiplicity sentinels. Classifier defaults preserve native values and exact
datatype identities. An enum's native classifier default follows the current
first literal, including after a reorder. Nine additional `EClass` getters
cover local and inherited members, containments, operations, raw supertypes and
ID attribute selection. The diamond fixture compares ancestor order, member
identity and declaration order with pinned EMF before and after reordering
parents. Intersect reads the ID flag from the live store. The Java control also
edits the parents to invalidate EMF's cached ID selection before reading the
changed flags. `EClass.eAllGenericSuperTypes` now reads the linked type-use
objects and returns the original ancestor nodes in declaration order. The
generic diamond fixture checks parameter substitution during duplicate
selection, distinct applications, and the interaction of raw and applied
edges. A raw superclass link requires its linked `EGenericType` view before
this getter can return a model reference.
The portable class catalog can now resolve a live classifier's primitive,
registered named, array, or erased instance type into the exact selected
`EJavaClass` descriptor. Unknown names return absence while provider failures
remain errors. The pinned Java comparison covers primitives, arrays, missing
classes, and type erasure. The checked `EClassifier.instanceClass` binding
preserves the source wildcard and projects it to a portable descriptor when
the exact pinned datatype and its explicit conversion contract are present.
[GenericRawTypes.java](GenericRawTypes.java) checks that live generic type
applications return their linked classifier. It also checks the first
compatible parameter bound in declared order, wildcards, and the standard
fallback classifiers. Intersect's checked `EGenericType.eRawType` getter uses
the linked Ecore model and explicit fallback identities. It rejects
unresolved links and cyclic bounds. With this getter declared, strict
NativeV82 inference compiles the unchanged `Xtext.xtext` with its selected
Rcore behavior. NativeV82 draft preparation checks that same selected
behavior against the admitted model imports and exposes the getter as a
checked, uninstalled requirement. The fixture binds the native getter
explicitly against that behavior and schema.
[StructuralFeatureDefaults.java](StructuralFeatureDefaults.java) records pinned
Ecore behavior for intrinsic defaults, invalid literals, explicit literals on
many-valued features and enum defaults. Model can now run a checked source
getter returning the exact nominal `EJavaObject` datatype, with the selected
converter and optional absence preserved. Model's `feature_default_value`
computes the reflective default in the selected datatype's portable
representation. Its native and WASM controls cover the built-in and enum
comparisons, including explicit defaults on many-valued features. Model's Ecore
resolver now computes these defaults directly from retained feature declarations
using checked `eType` and `eGenericType` links. A local datatype named `EInt`
keeps its own declaration and representation. The paired fixture also reads
live defaults on the same schema and verifies that edits to `upperBound`,
`defaultValueLiteral`, and linked datatype change the result. Unresolved links
and contradictory type selectors produce errors. A host
conversion failure remains an error. The selected `EJavaObject` scalar codec
encodes live string and primitive defaults in the pinned EMF wire format on
both Rust targets. The fixture checks the boxed values against the exact
`EStructuralFeature.defaultValue` result type and compares integer and string
encodings with the Java oracle. Native enum values keep their declaration and
literal. The Java oracle obtains the dynamic enum default reflectively and
reports a serialization error when it tries to encode that object. Wrapped enum
getter results still need a transient representation.

## Domainmodel admission

Java Xtext 2.38.0 validated the unchanged [Domainmodel grammar](Domainmodel.xtext)
with seven local rules, 87 inherited rules, zero resource errors and zero
validation errors. [DomainAdmission.java](DomainAdmission.java) loads the
published Xbase and Xtype grammars directly from the pinned Xbase JAR and
registers their Ecore packages alongside JavaVMTypes. Run it with JDK 21
and the Xtext 2.38.0 dependency stack on the classpath.

```sh
java -cp "$XTEXT_CLASSPATH" \
  fixtures/compatibility/upstream/xtext/DomainAdmission.java \
  fixtures/compatibility/upstream/xtext/Domainmodel.xtext
```

The original `JavaVMTypes.ecore` uses `#//JvmTypeReference/accept/Result` and
`#//JvmTypeReference/accept.1/Result` to identify type parameters owned by two
overloads. The pinned Java EMF runtime resolves the unnumbered fragment and
`accept.0` to the first overload and `accept.1` to the second. The Intersect
Model source checkout now resolves these fragments and migrates all three
original Ecore packages. The JavaVMTypes Ecore file used in the test has SHA-256
`9fa028cbf5022988bc0da1572bfdd65881cd42e3e94403465dbf5352edb180d1`.
The [staged overload-fragment patch](resolve-overloaded-operation-fragments-model.patch)
uses the occurrence index to select the owning operation. Its regression
covers the unnumbered form, explicit indices, an out-of-range index, and
the escaped dot in a literal name.

The Xtext syntax importer and compiler recognize `=>` following a rule
call as a separate predicate. A generated Java control checks the verdicts
and constructed models for predicates after a single call and a repeated
call. The [generic import control](../../../xtext/imported-generic-model/README.md)
verifies both explicitly selected generic types and selection during inference
through inherited grammar rules.

The stored `JvmField.constantValue` attribute uses `EJavaObject`. The pinned
EMF factory reports a null default and serializes strings and boxed primitives
as hexadecimal Java object streams. The explicit Model catalog provider
`ecore.java-object-scalar` v1 round-trips the canonical scalar streams in native
Rust and WASM. Coverage includes modified UTF-8 strings, all eight boxed
primitive types, signed floating-point zero, and canonical NaNs. Other
streams, including arbitrary serialized Java objects and noncanonical
encodings, are outside this provider's value domain.

The pinned Java stack reports that the transient
`XComputedTypeReference.typeProvider` attribute is optional, defaults to
null, and is unset on a fresh instance. Intersect retains the exact
nonserializable datatype and permits the same unset state without a
conversion. A present value still requires a compiled conversion contract.

With the current Model and Text sources paired locally and the
`EJavaObject` scalar provider selected, all three original Ecore packages
materialize. Containment references with explicit `resolveProxies="false"`
use Intersect's owned-object semantics. Imported applications of the same
EDataType share a grammar name and retain distinct runtime identities.
Implicit model returns can select an unambiguous classifier from multiple
unaliased imports, as the pinned Java stack does in Xtype.

With the local Model and Text sources paired, `InferenceRequest::validate_grammar`
admits the unchanged Domainmodel grammar on native Rust and WASM. It uses the
same NativeV82 grammar compiler as executable inference, including parameter
expansion and parser prediction. The full Domainmodel check uses the local
Model checkout because Text's locked Model revision lacks the Ecore import
and scalar conversion changes above.

Executable compilation without semantic contracts reports
`XAbstractFeatureCall.implicitFirstArgument` on both targets. Declaring exact
contracts for `implicitFirstArgument` and `implicitReceiver` advances the
diagnostic to `XAbstractFeatureCall.validFeature`. The probe supplies contract
metadata only. Combining those contracts with the source-backed Xbase validity
and JVM enumeration getters exposes a missing Xbase `packageFragment` provider
on native Rust and WASM. Installing the language providers and comparing
executable Domainmodel models remain open.

## Xbase constructor argument choice

The [recorded Java cases](XConstructorCall.observations.json) use the
generated parser shipped in Xbase 2.38.0. They compare syntax verdicts,
outer argument classes, and syntax error offsets. The Java decision probes
the short closure's parameter prefix through the `|` token. A `|` inside a
nested call still allows the outer argument to be an expression. A local
probe confirmed that Intersect's existing bounded completion checker can
verify this predicate's scope in the unchanged grammar.

```sh
python -B fixtures/compatibility/upstream/xtext/verify_constructor_choice.py \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository
```

Use `--xbase-jar` if the pinned Xbase artifact is stored outside the Maven
cache.

[ChoiceFamily.xtext](../../../xtext/prediction/ChoiceFamily.xtext) isolates
the same choice with recursive parameter types and parenthesized expressions.
Java Xtext 2.38.0 generated and compiled the unchanged reduced grammar.
Its [observations](../../../xtext/prediction/ChoiceFamily.observations.json)
record seven accepted graphs and one syntax error. NativeV82 now admits
these choices when the static proof hits a prediction limit and the first
callee has a verified leading full predicate ending in a mandatory keyword.
The bounded predictor resolves the alternatives during parsing. The shared
native and WASM controls match all eight Java verdicts, all seven accepted
graphs, and the rejected input's error offset. Removing the predicate
reproduces the static prediction failure.

The generated Xbase parser selects a constructor's optional trailing
closure on its opening `[` predicate. NativeV82 uses the same leading
keyword when the optional expression directly calls a rule guarded by a
single keyword. [TrailingClosure.xtext](../../../xtext/prediction/TrailingClosure.xtext)
checks this decision with nested closures and with two consecutive
closures. The first attaches to the constructor and the second becomes a
sibling in the enclosing model. Java and Intersect agree on the seven
syntax verdicts and the six accepted graphs. The EOF recovery control
also compares diagnostic ranges for unfinished closures.

## Xbase member suffixes

The generated Xbase parser tries the assignment predicate through `=`
before the member-call predicate on `.`, `?.`, or `::`. NativeV82
qualifies the same repeated two-branch structure and probes the authored
prefixes in source order with the bounded syntax interpreter.
[MemberSuffix.xtext](../../../xtext/prediction/MemberSuffix.xtext)
exercises chains, assignments, null-safe and static calls, and incomplete
suffixes. Java, native Rust, and WASM agree on all eleven verdicts and all
eight accepted containment graphs. The control compares rejection verdicts.

## Xbase primary expressions

The fifteen alternatives of `XPrimaryExpression` overlap on one initial
token. Both loop rules start with `for`. NativeV82 now isolates that pair
using the prediction graph's initial token sets. It then verifies the
enhanced-for rule's leading predicate, which consumes the parameter and
terminating colon. The bounded predictor resolves the choice during
parsing.

[PrimaryChoice.xtext](../../../xtext/prediction/PrimaryChoice.xtext)
exercises both loop forms, including nested parenthesized parameter types
and initializers. The shared native and WASM control compares ten syntax
verdicts, eight accepted graphs, and both rejected inputs' diagnostic
offsets against pinned Java Xtext. Removing the enhanced-for predicate
causes admission to fail.

## Xbase relational suffixes

NativeV82 handles a repeated choice whose leading full predicates match
a keyword and a call to a rule made up of nonempty keyword sequences.
The predictor checks both operands in source order. The called rule uses
the same bounded prediction engine for a shared prefix such as `<` and
`< =`.

[RelationalSuffix.xtext](../../../xtext/prediction/RelationalSuffix.xtext)
exercises comparison operators, `instanceof`, and chains that combine
them. The shared native Rust and WASM control compares all thirteen
verdicts and ten accepted graphs against
[Java Xtext 2.38.0 observations](../../../xtext/prediction/RelationalSuffix.observations.json).
The models preserve the difference between `<=` and `< =`. Each standalone
parser entry contributes an EOF continuation to NativeV82 prediction when
there is no live return stack. For an unfinished `a <` or `a > b <`, this
commits the short operator before the missing operand is reported.
The [EOF recovery observations](../../../xtext/prediction/eof-recovery-observations.json)
check 32 inputs across the trailing-closure, relational-suffix and catch-suffix
grammars. The shared native and WASM regression compares published and recovered
graphs, diagnostic messages, and UTF-16 spans, including final hidden comments
with supplementary Unicode characters. Across the 27 EOF failures in this
corpus, the direct evaluator reports the same source range in UTF-8 bytes.

## Xbase catch and finally clauses

The generated Xbase parser commits to another catch clause on the leading
`catch` predicate and to an optional cleanup on the leading `finally`
predicate. With a nested try expression, those clauses attach to the
innermost eligible expression. Parentheses can close the inner expression
before an outer clause begins.

NativeV82 recognizes the authored single-keyword predicates in the
prediction graph. The direct-call rule must inherit the current hidden-token
policy for this shortcut. The same requirement applies to the called rule
in the relational-suffix shortcut.
[CatchSuffix.xtext](../../../xtext/prediction/CatchSuffix.xtext) compares
all twelve verdicts and eight accepted graphs against
[Java Xtext 2.38.0 observations](../../../xtext/prediction/CatchSuffix.observations.json)
in native Rust and WASM. A second control renames the keywords and gets
the same decisions and graphs. Removing the catch predicate leaves the
repetition ambiguous. The EOF recovery control also compares diagnostic
ranges when a nested try consumes the only authored clause.

The isolated diagnostic build now compiles the unchanged Domainmodel
grammar and its inherited parser rules on native Rust and WASM. Strict
executable admission still requires Xbase semantic providers. In the
pinned Xbase runtime, reading `implicitFirstArgument` first ensures the
feature is linked. That behavior belongs to an Xbase language provider.

## Nested operator predicates

A full predicate can call a rule that contains its own guarded choice.
NativeV82 binds the inner decision when its leading full predicate matches
an entire keyword sequence and each fallback is a distinct single keyword
at the same join. The first keyword of the sequence may also be a fallback.
The shared predictor still evaluates the authored predicate on the input.

[OperatorCompletion.xtext](../../../xtext/prediction/OperatorCompletion.xtext)
checks this shape with single- and multi-token operators, contiguous and
spaced spellings, adjacent expressions, and incomplete operators. Native Rust and
WASM compare thirteen verdicts and ten constructed graphs against
[Java Xtext 2.38.0 observations](../../../xtext/prediction/OperatorCompletion.observations.json).

The [scoped hidden-token choice observations](../../../xtext/prediction/scoped-hidden-choice-observations.json)
cover 27 inputs across three executable grammars. A comment visible inside
the strict fragment can defeat its full predicate. The failed branch still
helps locate the shared continuation, where the permissive branch can commit
before recovery handles the missing caller suffix. A first-token predicate
can select the strict fragment and report the comment during recovery. The
replay compares verdicts, constructed and recovered models, and exact
diagnostic messages and ranges. It also checks a full predicate that reaches
the strict fragment through a wrapper.

The [long guarded choice observations](../../../xtext/prediction/long-scoped-hidden-choice-observations.json)
add 44 inputs across four grammars. The six-token first-predicate choice
uses inline lookahead. The seven- and eight-token first-predicate choices
and the eight-token full-predicate choice use a decision table. For the
table-driven controls, a failure names the rejected lookahead token and
keeps the diagnostic range at the opening token. The replay also checks the
model committed before a caller suffix fails.

The [configured lookahead observations](../../../xtext/parser-lookahead/scoped-guard-cutoff-observations.json)
cover 174 cases across 14 executable grammars. They exercise explicit
lookahead values zero through four and seven. At a shared branch end,
admission keeps the fallback reachable when an earlier predicate can
fail. The diagnostic checks distinguish an inline choice from one that
uses a decision table under the configured limit. They also compare
recovery after short cutoffs and reopen each grammar from a saved package.

The [automatic backtracking observations](../../../xtext/parser-backtracking/scoped-object-choice-observations.json)
use object rule calls in the guarded branches and compare 174 cases. When
both branches finish their shared syntax, automatic backtracking checks
the first arm through its local return. A comment visible in that called
rule can select the permissive fallback. The caller's required suffix is
checked after the selected rule returns. The replay covers the inline and
table-driven diagnostics and retains the original lookahead options in
saved packages.

The corresponding [fragment grammars](../../../xtext/parser-backtracking/scoped-fragment-compilation-observations.json)
pass Xtext grammar validation and parser generation. In all 14 variants,
the emitted automatic predicate refers to an undefined `$current` and
`javac` stops before model execution.

The isolated Domainmodel evaluation constructs operation bodies with
integer, decimal, boolean, string, and nested null expressions. The body
node types and literal values for those five cases match the published Xbase
parser.

### Predicates with impossible first keywords

NativeV82 can exclude a full predicate before checking its entire scope
when every path must read a keyword and the input cannot match any of those
keywords. A nullable path or a terminal at the frontier keeps the ordinary
predicate check. Lookahead and rewind use the parser's existing work budget.
When the excluded predicate guards the only body of an optional expression
or repetition, the parser can take the exit without exploring the caller's
continuation.

The operator regression also checks 128 consecutive keyword expressions
under the existing 100,000-step workbench limit. With this shortcut enabled,
the native run used 93,224 steps. With it disabled, the same input required
119,336 steps.

Under that unchanged workbench limit, the isolated Domainmodel probe now
builds the conditional and try/finally bodies. Their contained node types
and boolean literal match the published Xbase parser. The catch and
comparison cases construct their bodies and report unresolved `Exception`
and `<` references. Strict Domainmodel execution still requires the Xbase
semantic providers.

### Derived feature requirements

`infer_metamodels_with_profile` uses the same structural inference as
executable compilation. It gives language hosts the imported member
identities and schema metadata they need to bind providers. Strict
compilation still checks the selected behavior against those identities.

The materialized schema for unchanged Domainmodel contains 13 distinct
derived members. The [recorded inventory](Domainmodel.derived-features.json)
matches native Rust, WASM, and the published Eclipse packages on declaring
namespace and class, feature name, reference kind, changeability,
transience, and bounds. [DerivedRequirements.java](DerivedRequirements.java)
reads the Java inventory from the pinned classpath used for the constructor
oracle. The fixture records the Xbase JAR and all three Ecore digests.

Eleven members belong to Xbase, one to Xtype, and one to JavaVMTypes.
For example, `JvmEnumerationType.literals` selects enumeration literals
from the declaring type's members. `XFunctionTypeRef.type` resolves a
function or procedure type using its parameter count. These behaviors
require language providers. The inventory records their declarations.

[JvmEnumerationLiterals.rcore](JvmEnumerationLiterals.rcore) implements the
enum getter with an ordered, type-checked filter over live members. A
fresh inferred language can activate its selected Rcore getter through
`RcoreGetters::from_inferred`. Activation rematerializes the structure and
rechecks the exact getter source before dispatch.

[EnumerationLiterals.java](EnumerationLiterals.java) records five reads
from the pinned JavaVMTypes package. The shared Rust and WASM test runs the
same member changes over a reduced copy of that class hierarchy. All five
reads match, including the order after moving a literal and the result
after removal.
[Java observations](JvmEnumerationLiterals.observations.json)

With the local Model and Text sources paired, the unchanged JavaVMTypes
schema passes strict compilation with the selected Rcore getter and the
explicit `EJavaObject` scalar provider. Native Rust and WASM match all
five Java reads through the checked Model getter API. The Rcore metadata
query now keeps the selected conversion registry, and operation signatures
can retain unused datatype declarations without demanding a converter.
The reduced regression also runs against Text's existing Model pin.
Domainmodel still needs the derived behavior in Xbase and Xtype and the
language-specific linking services.

### Xbase feature validity

[XbaseValidFeature.rcore](XbaseValidFeature.rcore) implements the
`validFeature` getter for feature calls and constructor calls. It reads the
current issue code. An absent or empty code gives `true`. A nonempty code,
including a single space, gives `false`.

[ValidFeature.java](ValidFeature.java) records ten detached-object reads from
the pinned Xbase runtime, including clearing an issue after setting one.
It also records two unresolved resource calls whose issue code is absent.
Both return `true`, so this getter cannot serve as a link-resolution check.
[Java observations](XbaseValidFeature.observations.json)

Native Rust and WASM run the ten detached-object cases in the shared
regression. With the local Model and Text sources paired, an isolated
getter probe also matches them against unchanged Xbase, Xtype, and
JavaVMTypes structures. The Java getter can trigger lazy linking. The
Rcore getter reads issue state supplied by the language host, and the
Xbase linking lifecycle remains open.

### Xbase implicit feature-call expressions

[ImplicitCall.java](ImplicitCall.java) checks ten authored expressions against
the pinned Xbase runtime. A closure's unqualified `length` call receives an
implicit `it` receiver. The extension `isNullOrEmpty` instead receives `it`
as an implicit first argument. Writing `it.length` or `it.isNullOrEmpty`
uses the authored receiver and leaves both implicit features unset. An
unresolved call also leaves both unset.

Each synthesized expression is a fresh, contained `XFeatureCall` linked
to the closure parameter. The fixture verifies that reading either implicit
feature first triggers linking, relinking detaches the old implicit objects
and restores the unresolved proxy, and the next read recreates the same
projection. These requirements belong to the Xbase language host.
[Pinned observations](XbaseImplicitCall.observations.json)

The [native link-state replay](xbase_implicit_calls.rs) installs explicit
candidate roles and constructs the synthesized calls on the original
Domainmodel schema. Native Rust and WASM match the ten implicit receiver and
first-argument projections, including the closure parameter target, ownership,
and a fresh object identity after clearing and restoring the link state.
It uses Model's opt-in derived containment view. The view checks the provider's
schema revision, target class and resource, unique ownership, and cycles with
the caller's work budget. The derived edge lives in the view and leaves stored
slots untouched. Candidate selection, lazy link initiation, and the actual
Domainmodel parsing and publication path remain open.

Model's frozen implicit completion currently walks stored containment slots.
Xbase declares both of these references as derived containment. A
language-neutral regression verifies that frozen completion reports this case
at the feature instead of silently omitting the objects.

```sh
python -B fixtures/compatibility/upstream/xtext/verify_implicit_call.py \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository
```

### Xbase feature-call flags

[FeatureCallFlags.java](FeatureCallFlags.java) observes 28 calls across 11
inputs in the published Xbase runtime. Before resolution, the feature links
are proxies and the applicable flags are false. After resolution,
`java.lang.String` links each segment to the same JVM type. The package
segments have `packageFragment` set, and the final segment has `typeLiteral`
set. In `java.util.Map.Entry`, `Map` and `Entry` are both type literals with
distinct targets. The fixture also covers a static call, an instance call, a
static assignment, a local assignment, and unresolved qualified names.

Relinking resets the flags and feature proxies in these cases. Resolving the
links again reproduces the linked projection. An Xbase host needs the roles
selected during linking and a way to invalidate them when links are refreshed.
The target identity alone is insufficient. These are reference observations
for the [Xbase feature-call provider](xbase_feature_call_flags.rs). The
provider checks the imported metamodel declarations and computes the flags
from the host's selected candidates and the receiver stored in the model.
A shared native and WASM control uses a reduced Xbase metamodel to compare
all 28 calls before linking, after candidate selection, after invalidation,
and after restoring the candidates. The control supplies link candidates
explicitly. Wiring Xbase candidate selection and invalidation into strict
Domainmodel execution remains open.
[Pinned observations](XbaseFeatureCallFlags.observations.json)

Replay with the same JDK, Maven cache, and Xbase JAR arguments used for the
constructor oracle.

```sh
python -B fixtures/compatibility/upstream/xtext/verify_feature_call_flags.py \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository
```

The [unchanged-schema replay](verify_xbase_domainmodel_schema.py) runs the
same assertions on the schema inferred from Domainmodel and the published
Xbase, Xtype, and JavaVMTypes inputs. It verifies the pinned JAR and Ecore
digests, migrates the original Ecore packages, and selects the explicit
`EJavaObject` scalar provider. [The native getter declarations](XbaseFeatureCallFlags.rcore)
bind six exact Xbase members to receiver-only external functions. The
replay compares all 28 calls both directly and through Model's checked
external getter API on native Rust and WASM. Candidate roles come from
the fixture's explicit link state. It also verifies ten implicit call
projections through the separate ownership view. The unchanged grammar passes grammar
admission. Strict compilation without
language providers still reports `implicitFirstArgument`. This replay uses a
local Model checkout in an isolated Cargo project because Text's locked
dependency lacks the relevant Ecore migration support.

```sh
python -B fixtures/compatibility/upstream/xtext/verify_xbase_domainmodel_schema.py \
  --maven-cache /path/to/.m2/repository --model /path/to/intersect-model
```

### Strict Domainmodel construction

The staged Model replay now supports
[checked external getters](bind-checked-external-getters-model.patch),
[derived containment views](prepare-checked-derived-containment-model.patch),
and [explicit conversion policies for checked getters](retain-checked-getter-conversion-context-model.patch).
With the overload-fragment fix, the native replay admits the unchanged
grammar and matches 28 feature-call projections directly, the same 28
through checked getters, and ten implicit-call containment projections.
Two further patches let the staged build
[retain operation signature types during feature queries](retain-operation-types-in-feature-queries-model.patch)
and [verify behavior against the pinned standard Ecore library](admit-pinned-ecore-in-model-behavior-model.patch).
With all 27 patches applied from the maintained Model revision, native Rust
and zero-import WASM pass strict admission with the 13 provider declarations.
The 28-patch `--xtext-live-getters` candidate also passes the expanded
construction and link replay on both targets.
The Java oracle regenerates its parser from the unchanged grammar and
reproduces the recorded observations.

The paired replay supplies source-checked declarations for all 13 derived
features on the unchanged Domainmodel grammar and passes strict compilation.
It then exercises the ordinary document analysis path with those declarations.
The closure case uses a host with an empty expected-type environment, so its
implicit parameter list is empty. Cases requiring a library operation or an
operator target retain their syntax and construction graphs after link failure.

The [construction oracle](DomainmodelConstruction.java) invokes the parser
generated by Xtext 2.38.0 from the unchanged grammar. The
[43 baseline and string-operator cases](Domainmodel.observations.json) and
[58 control-flow and import cases](Domainmodel.control-flow.json) compare UTF-16 syntax
ranges and containment trees with their stored, non-transient attributes.
The control-flow cases cover loops, switch guards and fall-through,
try/catch/finally, synchronization, collections, return and throw expressions,
closures, and recovery after incomplete syntax. Together with the import
cases they compare 59 authored reference occurrences by owner class, feature,
spelling, and range. All 101 cases run on native Rust and WASM.
The replay binds the language host's conversions to the inherited Xtype
source. `ValidID` removes the caret from `^entity` and `^op`.
`QualifiedNameInStaticImport` removes the trailing dot from the reference
spelling while preserving its authored range. For nonstatic imports, the
replay checks the stored `wildcard` flag and separately applies the custom
Xtype getter when comparing the graph. Ordinary Intersect model reads still
return the stored flag.
Twenty-eight inputs reach model publication in the construction replay with
an empty library environment, including the rootless empty input.

The [library-link replay](DomainmodelLibraryLinks.observations.json) compares
308 cases with 361 authored references. The language-owned
[catalog](xbase_library.rs) covers the empty and varargs `newArrayList`
overloads, unary minus and Boolean negation, five arithmetic operations,
four relational operations, Boolean conjunction and disjunction, and
`==`, `!=`, `===`, and `!==`.
It covers every ordered `int`, `long`, `float`, and `double` pair for arithmetic,
relational, and equality overloads. Boolean pairs use the Boolean overload
for value equality and the object overload for identity equality. The
object overload also covers the tested strings, nulls, collections, and
mixed types. Nested expressions use Text's authored-reference
lookup to read each operator independently of link order. The host uses
the operand types for overload selection and the operation result type for
enclosing expressions. Controls include Boolean results of numeric
comparisons and collections with mixed primitive, string, and null arguments.

Sixteen additional cases cover string concatenation with either operand
position, overload selection for null, nested numeric and string results,
and an unresolved string subtraction. The two-argument call now passes with
the workbench's 100,000-step budget. In a native trace, its parser work
through the final decision dropped from 102,496 to 48,115 charged steps.

For a leading full predicate that calls a rule made of single-keyword
alternatives, direct and document evaluation check the exact caller
continuation. When the caller can consume the operator, the shared predictor
checks the whole decision. A competing follow path elsewhere in the grammar
can also require the next token to begin the repetition body. The
[16 reduced controls](../../../xtext/prediction/called-keyword-repeat-observations.json)
compare caller order, operators owned by the caller, and recovery after a
missing right operand. The unchanged Domainmodel replay checks that direct
evaluation reaches linking for the two-argument call within the workbench
budget. The native direct trace dropped from 102,488 to 48,107 charged steps
through the final parser decision.

Native Rust and WASM match 358 resolved reference targets and three unresolved
calls, including authored UTF-16 ranges and call classes. In the mixed-link
case, the recovered graph retains the resolved outer `newArrayList` call and
the authored proxy for its unresolved inner call. Thirty-three published cases
also match the Java containment graph, including equality with string and
collection operands, a supplementary character before the operator span,
and a trailing closure passed to `newArrayList`.
The Java probe installs method-body associations for the example operations
before invoking Xbase's actual linker. Full library discovery, general
overload resolution, and Xbase type inference remain open.

The [type-link replay](Domainmodel.type-links.json) compares 32 cases with 54
occurrences across type uses and explicit imports. The host resolves 41
occurrences against its eight-type catalog and matches 13 unresolved
occurrences, including the short name `List` without an import. The cases
cover qualified names, default `java.lang` names, explicit and wildcard
imports, static imports, duplicate imports, and ambiguous short names.
The host reads import spelling directly from authored references, so
resolution is independent of link order. Cases also cover nested type
arguments, wildcard bounds, catch declarations, and an astral character
before a type reference.
Three closure cases compare the source range of the linked formal parameter.
The host follows stored containment to find the nearest matching declared
parameter, checking both shadowing and access to an outer parameter. Twenty
published type-link cases also match Java's constructed graphs.

```sh
python -B fixtures/compatibility/upstream/xtext/verify_domainmodel_construction.py \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository \
  --xbase-jar /path/to/org.eclipse.xtext.xbase-2.38.0.jar
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='-C link-arg=-zstack-size=4194304' \
python -B fixtures/compatibility/upstream/xtext/verify_xbase_domainmodel_schema.py \
  --maven-cache /path/to/.m2/repository --model "$GETTER_CANDIDATE/model" \
  --xbase-jar /path/to/org.eclipse.xtext.xbase-2.38.0.jar
```

### Xtype function and procedure declarations

[FunctionTypeTargets.java](FunctionTypeTargets.java) reads the lookup
targets from the pinned Xtype implementation. It covers absent, primitive
void, boxed void, other primitive, unbound, and unresolved return types
at arities 0, 1, 5, 6, 7, and 9. An absent return reference or a resolved
`JvmVoid` selects a procedure. The other states select a function. Both
families cap lookup arity at six.
[Java observations](XtypeFunctionTypes.observations.json)

The [Xtype provider](xtype_function_types.rs) implements that selection
through the model's derived-read interface. It asks the language host to
resolve the return reference and find the named standard-library
declaration. Returned identities must denote JVM types in the supplied
model. Native Rust and WASM match all 36 Java lookup names with an explicit
library catalog. The local probe also binds the provider to the unchanged
Xtype and JavaVMTypes declarations in Domainmodel's inferred schema.

The provider implements fresh lookup. Hosts still need JVM library
loading, unresolved proxy handling, and the explicit override and cache
lifecycle before claiming full behavior for `XFunctionTypeRef.type`.

### Transitive metamodel references

[TransitiveImport.xtext](../../../xtext/transitive-import/TransitiveImport.xtext)
imports the frames namespace. The imported `Frame.endpoint` feature refers
to `Endpoint` in a second namespace. NativeV82 follows the checked
structural dependency and retains the exact `Endpoint` declaration for
recompilation. The grammar still has its original import table, and an
unrelated class in the second package stays outside the runtime selection.

The shared native Rust and WASM regression checks all four acceptance
decisions and both accepted containment graphs against the parser
generated from the unchanged grammar and metamodel by Java Xtext 2.38.0.
[Java observations](../../../xtext/transitive-import/TransitiveImport.observations.json)
