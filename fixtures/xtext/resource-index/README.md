# Resource index conformance

The generated Xtext 2.38.0 resource descriptions cover explicit `@Exported`
types and default indexing. The observations include subclasses, descendants
of unexported or unnamed containers, dotted names, and duplicate names.

`DocumentLanguage::resource_index` describes one loaded NativeV82 model
resource. It returns qualified name segments and native object and class keys
for stored names. Hosts choose the reference scope independently.

Install `XtextResourceScope::new(&document_language)` through `LinkingContext`
to use qualified names across the loaded resource set. The resolver looks at
local containment namespaces and then exported names from the supplied
resources in input order. The link controls compare exact target identities,
including duplicate names, same-resource precedence, and unresolved names.
An `importedNamespace` string on a contained object declares a named or wildcard
import in its container. The controls cover nested imports, local precedence,
deduplication, and when conflicting imports fall through to the enclosing scope.
Hosts can call `with_visible_resources` on that scope and supply the ordered
resource URIs from the workspace containers visible to each resource. The
order determines which compatible export wins. Missing entries grant no
cross-resource visibility. The Java controls use Xtext's state-based container
manager and cover ordered duplicates, restricted imports, same-resource access,
and visibility that does not pass through another resource. The fixtures use
loaded resources and leave workspace discovery to the host.

The [reference list observations](reference-list-links-observations.json)
compare 12 resource sets across unique and non-unique Ecore features. They
check the declared uniqueness, repeated target identities in list order,
same-resource precedence, visibility order, unexported targets, and unresolved
ranges after a supplementary character. The maintained Model pin runs the six
non-unique cases. The paired Model/Text replay runs both feature declarations
using `fixtures/xtext/object-scalar-assignment/verify_paired.py`.

The [scope edge controls](scope-edge-observations.json) cover leading and
interior empty name segments, trailing separators, and names made entirely
of separators. A dot-only reference can match an exact indexed name with
zero segments. Relative lookup requires at least one segment. The controls
also compare links where the grammar names a subtype of the model feature's
target type. The built-in scope selects by the model feature's type, including
when the first matching object has the wider type.

The [type precedence observations](reference-type-precedence-observations.json)
check a reference feature declared with a narrower target across 16 resource
sets. A same-name object of the wider type is skipped before applying name
precedence. The cases cover local declarations, host-ordered visible resources,
named and wildcard imports, nested relative imports, and conflicting imports.
They include unresolved names and compare the exact target identity or UTF-16
link diagnostic range on native Rust and WASM.

The nominal string controls cover an imported datatype with a portable
string binding. The resource index and linker use its text payload while
retaining the datatype's identity in the model. Cases cover a package with a
default name, an unnamed container, relative and cross-resource references,
and both named and wildcard namespace imports.

The [nominal reference control](nominal-reference-observations.json) compares
four rejected grammars and two admitted wrappers. Xtext requires the reference
spelling rule to declare EString. A wrapper can consume an imported
string-backed rule and provide that spelling. Both Intersect name lookups
can resolve the wrapper's text to an object with a string-backed name.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/resource-index/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

Use `--observations fixtures/xtext/resource-index/link-observations.json`
to replay the loaded resource sets and resolve their Xtext links.
Use `--observations fixtures/xtext/resource-index/scope-edge-observations.json`
to replay the qualified-name and target-type edge cases.
Replay the nominal string controls with `nominal-name-index-observations.json`
and `nominal-name-links-observations.json` in the same directory.
Replay the reference spelling controls with `nominal-reference-observations.json`.

## Exact UTF-16 qualified names

The [qualified-name observations](exact-qualified-names-observations.json)
compare six resource sets against Xtext 2.38.0. They cover isolated UTF-16
units in name segments, single and wildcard imports, relative lookup,
export filtering, and ordered resource visibility. Qualified lookup uses
the exact segments. The public resource index includes `exact_name` when
its display name needs to escape an isolated unit.

Replay the Java observations with `fixtures/xtext/datatype-fragments/verify.py`.
The paired Rust and WASM replay uses
`fixtures/xtext/opaque-datatype-text/verify_paired.py --case isolated-strings`.

The [exact keyword link cases](exact-keyword-links-observations.json)
compare seven resource sets. Qualified keywords and wildcard imports can
resolve an isolated-unit name across files. The full Unicode character is a
different lookup key. The cases also check local visibility of unexported
objects and host-controlled resource visibility. The maintained Model pin
runs the two cases with only scalar names. A Model with exact UTF-16 string
storage runs all seven through the shared whole-keyword control. The Java
replay uses the same verifier and the new observations file.

## Classifier selection during inference

The [local metamodel observations](local-metamodel-type-observations.json)
compare grammar admission and 37 input cases across 31 grammars with Xtext
2.38.0. They exercise implicit and explicit return types, actions,
cross-references, and aliased generated packages. A parent-only alias cannot
be used in a child rule's type reference. If a child declares the same alias,
the child's packages determine the classifier in its rule, while an inherited
rule still constructs the classifier from its declaring grammar. An implicit return
can reuse the exact imported classifier, including its original attributes.
If the resulting generated package has no classifiers, both compilers reject
it at the package URI. The replay also checks that a grammar cannot add
features to the reused imported class.

Native Rust and WASM exercise the same controls, including retained package
reload for the executable grammars. Replay the Java observations with
`fixtures/xtext/datatype-fragments/verify.py` and the observation file.

## Authored object delegation

The [authored delegation observations](authored-delegation-observations.json)
compare nine grammar refusals and 12 model inputs across five executable
grammars. NativeV82 checks unassigned object calls before guard specialization.
The diagnostic covers the complete call, including arguments or a grammar
qualifier, when the call would replace an existing current object or repeat
its construction. The controls cover ordinary rule calls, `super`, scalar
calls, fragments, and unordered groups. Native Rust and WASM compare the
authored ranges and the accepted and recovered models against Xtext 2.38.0.
Use the same Java replay command with this observation file.

The [action admission observations](action-admission-observations.json)
also compare exact UTF-16 ranges for refusals in non-parameterized rules.
NativeV82 points to the action or unassigned call that would replace the
current object. The controls cover an optional preceding assignment and
an action in a fragment, as well as accepted alternatives that create
their own current objects.

The [guarded capture observations](guarded-capture-observations.json) compare
nine grammar refusals and 13 model inputs. An assigned-current action requires
an object on every authored path to the action, even when a guard disables it.
The controls distinguish alternatives that all create an object from those
that leave an empty path. They also compare required and optional unordered
members, repetitions, and fragment calls. When a grammar is refused, the
diagnostic spans the entire action. The accepted control includes a live
capture that wraps its original object through containment.

## Generated enum return order

The [generated enum return observations](generated-enum-return-order-observations.json)
compare 18 grammars and 17 inputs with Xtext 2.38.0. The cases permute an enum
declaration, a parser rule with that explicit return type, and an implicit
datatype wrapper. They also cover transitive wrappers, explicit EString
wrappers, terminal return rules, qualified classifier names, and recovered
models. An implicit wrapper can accumulate text from an earlier parser rule
that returns an established enum. A forward call through implicit wrappers
can fail datatype validation. An explicit EString return and a terminal call
provide separate classification boundaries.

The inferred executable retains exact enum declarations used by grammar rules,
including when all stored attributes use other types. The comparison reopens
each accepted grammar from its retained package. Replay the pinned Java cases
with `fixtures/xtext/datatype-fragments/verify.py` and the observation file.

## Enums used only by ordinary grammar rules

The [ordinary enum observations](ordinary-rule-enum-observations.json)
compare four grammars and ten inputs with Xtext 2.38.0. The imported
`Tone` enum is used by parser, terminal and enum rules. The model's only
attribute stores a string. On the paired local Model checkout, ordinary
NativeV82 compilation passes the same cases both with the complete schema
and with an explicit materialization of `Doc` and `Tone`. The explicit
selection omits the unrelated `Unused` enum. Both paths replay from saved
package metadata, in native Rust and zero-import WASM.

Replay the Java cases with `fixtures/xtext/datatype-fragments/verify.py`
and the observation file. From the Text checkout, run the paired comparison
with `python -B fixtures/xtext/resource-index/verify_ordinary_rule_enums.py --model ../intersect-model`.
The maintained Text dependency predates explicit enum materialization.

## Datatype libraries and enum-only imports

The [enum-only import observations](enum-only-import-observations.json)
compare 15 inputs across five executable grammars whose imported package
contains only an enum. They cover stored enum values, explicit and inferred
string wrappers, terminal spelling and recovery. The
[scalar entry observations](scalar-resource-entry-observations.json) cover
five standalone grammars refused at validation or parser generation.

The [generated datatype library observations](generated-enum-library-observations.json)
compare 12 inputs across three children that inherit an enum-generating
library. The child can return text, store a value from the inherited rule,
or name the generated enum through an explicit import. A child can use an
independently imported object package as its model root. The enum keeps the
identity of its declaring package through retained package reload.

The Java verifier configures generation fragments for each library and runs
the standard generator for each child. It leaves every grammar source
unchanged. Replay any observation file with
`fixtures/xtext/datatype-fragments/verify.py`.

The [transitive datatype library observations](transitive-datatype-library-observations.json)
compare six grammar verdicts and 17 inputs through two levels of inheritance.
They cover string accumulation, distinct enum rules returning classifiers
with the same short name, enum keyword overrides, datatype overrides calling
`super`, and guarded calls from an intermediate library. Native Rust and WASM
compare constructed and recovered values, diagnostic ranges, and the authored
name range of an enum override that changes the inherited return type. Each
executable grammar is reopened from its retained package.

The intermediate library in the enum keyword override case defines a scalar
parser rule alongside the enum. In the enum-only variant, Xtext 2.38.0
validates the grammar and generates Java, but the generated grammar access
class uses `ParserRule` without importing it. The scalar rule lets the Java
oracle compile. Intersect accepts the enum-only library without that rule.

## Enum keyword defaults

The [enum keyword observations](enum-keyword-spellings-observations.json)
compare 11 grammar verdicts and 31 inputs. An enum alternative with an
omitted keyword recognizes the literal spelling of its Ecore enumerator.
An explicit keyword can select the same enumerator with a different input
spelling. For a generated enum, the first declaration of an enumerator sets
its literal spelling, including when another enum rule uses the same type.
The cases also cover inherited enum overrides, duplicate keywords within
one rule, and clashes between implicit enum keywords and visible terminal
rules. The shared controls compare accepted and recovered models, diagnostic
ranges and retained package replay.

The [inherited keyword observations](inherited-enum-keyword-observations.json)
add eight grammar verdicts and 15 model inputs. A newly declared enum keyword
can hide a literal terminal inherited by its grammar. A terminal introduced
by a child leaves an inherited enum keyword available. The cases cover
grouped terminals, terminal alternatives, and overrides of terminals and
enum rules.

The [enum override observations](enum-override-kind-observations.json) compare
the six directions of replacement among enum rules, ordinary datatype rules
and terminal rules that return the same enum. Xtext admits four directions.
A parser or enum rule replacing a terminal is rejected at its authored rule
name. The executable cases compare 12 inputs, including recovery and retained
package replay.

The [nominal datatype override observations](../nominal-assignment/override-observations.json)
compare nine grammar verdicts and nine model inputs. Parser and terminal
replacements preserve the exact declared datatype, even when distinct
datatypes have the same Java instance class. Intersect locates a changed
datatype at the authored return type.

The [qualified override observations](qualified-enum-kind-observations.json)
compare seven grammars and 28 inputs. They exercise `super::` and named
ancestor calls after a rule replacement, including an inherited parser body
whose unqualified call still sees the effective replacement. When a
keyword used by the retained parser overlaps the new terminal, the lexer
still emits the keyword token for that spelling.

Two [Java compilation controls](qualified-enum-java-compilation-observations.json)
validate and generate successfully. Their generated Java refers to missing
grammar-access members for the retained enum or the replacement terminal.
Intersect executes the authored rules in both cases. The controls record
the Java compilation phase separately from grammar admission.

The [enum call admission observations](enum-wrapper-admission-observations.json)
cover 11 refusals and three inputs for a valid datatype wrapper. Intersect
checks datatype calls in the authored body before evaluating guards.
The check follows local declarations and explicit ancestor calls, including
bare `super`. An ordinary datatype rule that returns an enum remains valid
as the target of a datatype call.

The [object rule enum observations](object-enum-call-observations.json)
add 12 grammar verdicts and 29 model inputs. An object rule must assign
the result of an enum rule. This applies inside a false guard and to
unqualified, `super::`, and named ancestor calls. The admission diagnostic
points to the full authored call, including a predicate directly attached
to it. Assignments, grouped alternatives, presence tests, and unassigned
ordinary datatype calls returning enums are exercised by the valid cases.

The [terminal call observations](terminal-call-kind-observations.json)
add nine grammar verdicts and five model inputs. Parser bodies cannot call
terminal fragments, including in disabled datatype branches and presence
assignments. Terminal bodies can call terminal rules and terminal fragments.
Calls to parser and enum rules are rejected at the authored call even when
the enclosing terminal is unused.

The [parser fragment assignment observations](parser-fragment-assignment-observations.json)
add 13 grammar verdicts and 19 model inputs. Parser fragments cannot supply
assignment values, including in disabled presence assignments and grouped
alternatives. The checks compare local and inherited calls, including named
ancestor calls and `super::`. Unassigned fragment calls remain valid and a
fragment can supply the spelling of a cross-reference in a disabled branch.

The [active fragment reference observations](fragment-reference-link-observations.json)
compare 38 resource cases across seven grammars. An authored EString parser
fragment can supply the spelling of a live reference. The cases exercise
implicit and explicit return declarations, `super::` and named ancestors,
nullable matches, escaped identifiers, and comments within compound spellings.

The [fragment reference recovery observations](fragment-reference-recovery-observations.json)
compare 12 inputs across four grammars. They cover missing spelling and token
deletion, including unresolved spelling and a resolved reference followed by a
trailing syntax error. Native Rust and WASM compare model projections and
diagnostic ranges after reopening the package from retained sources.

The [parameterized fragment spelling observations](fragment-spelling-parameter-observations.json)
add ten grammar verdicts and 20 model inputs. They cover explicit argument
selection, implicit fragment ID spelling, and conversion for a specialized ID.
An implicit call to a parameterized ID reports the missing argument at the
opening bracket. Parser fragments used for spelling must return EString.
Xtext refuses a wildcard fragment during generation.

The [lexical insertion observations](lexical-insertion-order-observations.json)
compare 12 inputs across two grammars. Pending lexical errors are recorded
before an insertion diagnostic attached to the next visible token. The
controls compare ordered diagnostics, leaf attachment and recovered models,
including multiple invalid characters and hidden comments. The two malformed
fragment ID inputs also compare diagnostic order directly.

The [lexical deletion and resynchronization observations](lexical-deletion-order-observations.json)
add 18 model inputs across two grammars. They check lexical errors on either
side of a deleted token, intervening errors during resynchronization, and
recovery near EOF. The controls compare diagnostic order and attachment to
leaves, along with the recovered model.

The [negated terminal domain observations](negated-terminal-domain-observations.json)
compare 15 grammar outcomes and 38 model inputs. The lexer generator and Java
compiler runs distinguish quantified or empty exclusions that fail to produce
an executable parser from executable unions and supplementary Unicode cases.
Native terminal analysis locates the rejection at the authored terminal.
The maintained Model pin covers 36 inputs. The two recovered EString values
containing isolated UTF-16 units require the local Model checkout and are
included in the `isolated-strings` paired replay.

The [nullable Until observations](nullable-until-suffix-observations.json)
cover 14 grammar outcomes and 63 model inputs. A required suffix can preserve
the scan loop when an inline delimiter is nullable. The scanner commits to
a consuming delimiter even if the required suffix subsequently fails. An
empty delimiter branch needs lookahead through that suffix. The controls
cover optional and repeated operands, a called suffix, shared delimiter
and suffix prefixes, and refusal when a nullable called fragment or
optional suffix makes the scan loop unreachable.

The [grouped Until and suffix observations](until-group-suffix-observations.json)
compare 17 grammar outcomes and 150 model inputs. They cover suffixes inside
and outside terminal fragments, optional and repeating groups, consecutive
required suffix terms, and nested scans. A fragment needs its own
continuation when a nullable delimiter would otherwise make the scan
unreachable. The recovery cases vary literal and suffix length and check
both the character examined by lookahead and the text consumed from the
committed cursor. Native Rust and WASM compare syntax diagnostics and
constructed or recovered models using the retained grammar sources.

The [required Until operand observations](until-required-operand-observations.json)
compare 20 grammar outcomes and 121 model inputs. They include shared
prefixes in required alternatives, required sequences, optional and
repeated delimiter prefixes, and incomplete iterations in nested repeats. The
controls distinguish incomplete scan lookahead from a mismatch after
the scanner has committed to its delimiter.

The [Until and quantified EOF observations](until-and-quantified-eof-observations.json)
compare 20 grammar outcomes and 76 model inputs. They cover EOF in a
delimiter or suffix, EOF reached through a fragment, and incomplete
delimiters at the end of input. The admission cases distinguish
optional groups with a consuming body from quantifiers whose body can
reach EOF without consuming any source units.

The [Until range recovery and fragment observations](until-recovered-range-and-fragment-observations.json)
compare 18 grammar outcomes and 107 model inputs. They record cases
where the generator drops a malformed range and still emits an
executable lexer. They also check when a terminal fragment ends the
scan before the caller's remaining delimiter or suffix has matched.

The [recursive terminal lookahead observations](recursive-terminal-lookahead-observations.json)
compare 20 grammar outcomes and 123 model inputs. They include right
recursion, consecutive recursive calls, nullable continuations, and
scans in or around recursive terminals. A long alternative records
the unit examined during failed lookahead while recovering from the
committed cursor.

The [lexical lookahead recovery observations](lexical-lookahead-recovery-observations.json)
cover eight grammars and 69 model inputs. They check shared literal
prefixes in short and long choices, choices with required continuations,
and optional or repeating groups whose failed prediction reads ahead
of the committed cursor.

The [erased datatype specialization observations](erased-datatype-specialization-observations.json)
compare 18 grammar outcomes and 19 model inputs. Both inferred and
imported metamodels are covered. An emitted datatype specialization
requires a surviving parser body. A body with a remaining optional
element can still recognize empty text, and an erased specialization
that the generator never emits leaves admission unaffected.

The [unordered group recovery observations](unordered-group-recovery-observations.json)
cover 16 grammars and 119 inputs. They compare verdicts, diagnostic
ranges, and constructed or recovered models for datatype and object
rules. The cases cover contiguous repeated members, members with
shared prefixes, continuation tokens shared with a member, and
recovery at an authored rule or fragment boundary.

The [nested unordered continuation observations](nested-unordered-continuation-observations.json)
cover 13 grammars and 77 inputs. A repeated member uses the call into
its own group to resolve a shared opening token. The cases cover
continuations in an enclosing member and across object, fragment, and
datatype calls. The strict evaluator and document parser compare
verdicts, and the document parser also compares recovered models and
diagnostic ranges.

The [unordered reference continuation observations](unordered-reference-continuation-observations.json)
cover 51 grammars and 773 inputs. They exercise datatype and fragment
calls used to spell references, including a continuation in the enclosing
rule and different continuations at separate reference sites. The controls
compare strict and document verdicts, construction, resolved targets, and
syntax and link diagnostic ranges.

When a member shares its opening with an authored suffix, compact group
prediction can compare the member's token paths against all callers. It
commits at the first distinguishing token and leaves the rest of that member
to ordinary parsing and recovery. The controls include optional and
alternative syntax, shared sibling openings, and alternatives that
distinguish themselves at different positions.

When an entire member matches the beginning of a suffix, prediction
continues from the completed member into the group's remaining syntax
or its authored exit. The controls include a suffix that shares a
sibling's opening token, a suffix that shares the repeated member's
opening token, and references that resolve to a declared name after
those lookahead decisions.

The nullable control also records the generator's ambiguity diagnostic.
The generator emits an executable parser, and the replay compares its
observed behavior.

When a member with a distinct opening token and the competing suffix
both reach end of input, the generated parser can select the member
before checking eligibility. The controls compare recovery for an
already selected member and for a missing suffix after a new selection.

For groups with shared openings, prediction can combine the prefix that
distinguishes siblings with the prefix that distinguishes the group's
suffix. The controls cover a repeated member sharing two tokens with
the suffix, a member wholly contained in a longer sibling's prefix,
and groups with two repeated members.

An internal alternative can need more lookahead against the suffix even
when its siblings are already distinguishable. The controls check
different alternatives competing at different call sites, branches that
share several tokens with a suffix, and optional elements within a
repeated member. An object-rule control compares assigned values and
containment for accepted and recovered inputs.

The predicate controls compare first-token and full syntactic
predicates in a repeated member whose opening competes with the suffix.
Prediction follows the operand when the grammar graph establishes its
token paths. The selected member still executes its own predicate.
Cases include an operand that extends beyond the distinguishing token,
alternative terminal types, and a called rule with a hidden-token policy.

When a predicate guards the start of a member, the grammar graph can
establish several opening tokens. Group selection compares each
opening against the authored suffixes. After selection, contiguous
repetitions use those same opening tokens and leave recovery to the
member body.

Wide groups use the same suffix analysis with compact branching
and fixed-prefix selection. When no member matches after lookahead,
the parser checks whether the suffix still accounts for the prefix it
read. A viable suffix takes over at the original group cursor.
When neither path matches, the group reports the error at its opening.
