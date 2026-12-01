# Independent contextual terminal binding

These are Intersect-authored verification inputs to pinned Xtext 2.38.0's
`XtextLinker.updateOverriddenRules`, using the existing checked oracle classpath.
The Java adapter constructs linked ASTs; it does not implement the rebinding
algorithm. `observations.json` records terminal-call, parser-call and hidden-token
identities and the selected literal for five scenarios. Production does not use
Java. Upstream JARs retain their upstream licenses; none are copied here.

Replay with `python oracle.py --jdk JDK --artifact-dir OUTPUT`. The default checks
all input/output hashes and compares fresh upstream observations. `--record` is
only for intentional generation of a new evidence snapshot.

Native/WASM controls compare the executable ordinary and terminal-nested cases
against the observed selected identity and literal. The upstream binding adapter
can operate on invalid linked ASTs: direct parser calls to terminal fragments are
not valid executable evidence. Native controls require rejection of those cases,
even when a child later promotes the invalid parent's fragment. The explicit
qualified-parent call records the upstream retained base identity; NativeV15
rejects that unsupported spelling instead of silently selecting the child.
Hidden-token rebinding is recorded upstream, not fully runtime-qualified here.

This is independent binding evidence, not complete grammar validation, generated
lexer equivalence, broad X02 closure or KerML domain qualification. Original
terminal-overrides execution controls and all earlier oracle snapshots remain.

## Explicit and implicit EString returns

An omitted terminal return is `EString`. NativeV82 gives an explicit standard
Ecore `EString` return the same representation. The generated Xtext 2.38.0
control overrides one terminal in each direction and checks both stored values.

## Terminal fragments and regular terminals

The [fragment override observations](fragment-observations.json) cover 12 inputs
from three generated Xtext 2.38.0 parsers. A regular terminal can replace an
inherited fragment. Unqualified inherited calls use the replacement, and
qualified calls can still use the original fragment. A terminal used only by
other terminals remains unavailable as a standalone token in the tested grammar.
The reverse override is rejected at the child rule name. The shared native and
WASM control compares the accepted models, diagnostic ranges, and token leaves.
Replay with `fixtures/xtext/datatype-fragments/verify.py --observations`.

The [recursive override observations](recursive-overrides-observations.json)
compare 33 inputs across four generated parsers. An inherited terminal
uses the child's replacement fragment for ordinary calls. A qualified
parent or grandparent call keeps the selected declaration's delimiters.
Unqualified calls inside that declaration use the active child fragment,
so the outer and inner delimiters can differ. The fourth grammar
overrides inherited whitespace and checks that it is hidden between
tokens and read as characters inside a terminal body. Native Rust and WASM compare
models, recovery, exact document diagnostics, and exact compact messages
on the 25 inputs with at most one diagnostic. The tests also reopen each
package from its retained grammar sources.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/terminal-overrides/string-returns-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

## Default converters across overrides

The generated Xtext controls compare five grammar compositions. A call to an
unshadowed ancestor keeps the effective rule's standard converter. A call to
an overridden, custom ancestor rule keeps its declared datatype conversion.
For an `EString` parser rule called as `super::ID`, that preserves the caret
in the stored value. The standalone common `Terminals` controls verify the
standard `ID` and `STRING` terminal converters on their retained declarations.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/terminal-overrides/converter-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

The additive `scope_oracle.py` replays nine spellings through pinned
`SuperCallScope` and the Xtext parser. `super`, `super::LETTER`, `Base::LETTER`
and `audit::Base::LETTER` select the parent declaration from the child context;
short/full child qualification selects the child. Missing grammar/rule names
have no target. The dotted spelling is not a qualified RuleID: inside a terminal
body it is a Group of calls and wildcard operators. Native AST shape controls
compare that distinction with the upstream parser. Earlier dotted execution
rejection alone did not prove qualified-call rejection; the new valid-syntax
controls supply that missing evidence without removing the old test.

The [generated parser control](qualified-parser-observations.json) compares
short and fully qualified ancestor calls, an ordinary override call, and
contextual `super`. It covers an implicit datatype wrapper and switches both
Boolean arguments through qualified calls and `super`. NativeV82 resolves
these calls during metamodel inference and during executable composition.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/terminal-overrides/qualified-parser-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

The [transitive qualified parser observations](transitive-qualified-observations.json)
check six three-level grammar graphs. `super::Pick` selects the nearest
declaration, including an inherited grandparent rule. A named qualifier
requires a declaration in the named grammar. The five generated parsers
exercise acceptance, constructed models and syntax diagnostics on 20 inputs.
Replay with the same verifier and `transitive-qualified-observations.json`.

The [same-name qualifier observations](qualified-name-collision-observations.json)
check eight bindings and two unresolved rule ranges in three-level grammar
chains. A short qualifier selects the closest grammar that declares the rule.
A fully qualified name selects the declaration in that grammar, and partial
namespace suffixes do not resolve. Two controls also cover Boolean
specialization of the selected rule. The Java replay checks the selected
declaration and its keyword in the emitted ANTLR grammar. Java compilation
fails on duplicate helper class names. Intersect executes all eight selections
with the authored names and reopens each package from its retained sources.

NativeV15 still rejects executable explicit calls. Implementation needs retained
parent rule programs selected by exact source identity, separate from ordinary
child-selected names. Ordinary nested calls inside a retained parent must still
use contextual child dispatch unless themselves explicit. Visible lexical rules
must remain distinct from terminal programs used only by other terminals, and
synthetic program aliases must not double-count source declaration budgets.

The additive `inheritance_oracle.py` checks parent cardinality with the pinned
parser and `XtextValidator.checkGrammarUsesMaxOneOther`. The adapter supplies
linked parent objects explicitly after syntax parsing (IParser alone does not
link cross-references). Multiple parents are retained syntax but semantically
invalid in Xtext 2.38: only zero or one is accepted by this check. The native
consumer verifies rejection with every referenced source supplied. This is one
specific validation rule, not a full grammar-validation oracle.


FinalOracle / final_oracle.py independently invoke pinned
XtextValidator.checkOverridingRule on twelve authored linked-rule cases. Parser,
terminal and enum rules each cover ordinary replacement, final replacement,
final replacement without @Override, and final replacement through an intermediate
ancestor. This checks the final prohibition only, not full grammar validity or
parser execution. final-provenance.json pins every adapter and observed result;
replay uses the same --jdk / --artifact-dir arguments as the other adapters.
Java remains verification-only.


MetamodelOracle / metamodel_oracle.py invoke pinned
Xtext2EcoreTransformer.findMetamodel and XtextValidator.checkMetamodelUris on
linked authored EPackages. Seven cases distinguish shared aliases with unique
classifier names, ambiguous classifier matches, separate aliases, missing aliases,
missing classifiers, omitted aliases and duplicate namespace imports. These are
lookup/validation observations, not full resource linking or generated execution.
The adapter and outputs are pinned in metamodel-provenance.json; run with --jdk
and --artifact-dir to replay without changing the recorded evidence.


CategoryOracle / category_oracle.py invoke the pinned private
Xtext2EcoreTransformer.checkSupertypeOfOverriddenDatatypeRule using reflection.
Thirteen linked-rule controls isolate datatype identity and override category
checks. A shared EEnum is used as the EDataType identity across the category
matrix; this does not claim that every authored rule body would pass full linking,
conversion or generation. Additional cases reject terminal fragments replacing
parser/enum rules, changed datatype identity and missing parent return type.
This Java adapter is verification-only; original observations remain unchanged.

HiddenPolicyOracle / hidden_policy_oracle.py invoke pinned FlattenedGrammarAccess
with RuleNames and RuleFilter on six authored linked grammars. Absent root policy
and inherited absence normalize to an empty list; inherited WS is retained, and
an explicit empty child clears it. This is independent grammar-flattening evidence,
not complete validation or generated parser execution. The adapter, observations
and binary JAR digests are pinned in hidden-policy-provenance.json. Replay uses
the same --jdk and --artifact-dir arguments. Original oracle files are unchanged.

The [duplicate hidden-token observations](duplicate-hidden-observations.json)
record six grammar refusals in Xtext 2.38.0. They cover grammar and parser-rule
lists, including a caret-escaped repeat and a parameterized rule. NativeV82
reports the full second reference in the authored grammar. Replay these cases
with `fixtures/xtext/datatype-fragments/verify.py --observations`.

The [hidden-reference observations](hidden-binding-observations.json) cover
28 inputs across four executable grammars and eight rejected grammars.
An inherited hidden list uses the effective terminal override, including in
an inherited parser rule. A rule-local list replaces the caller's list.
Qualified names, missing rules, and terminal fragments are rejected. Xtext
also reports a validation error for parser rules listed as hidden tokens.
In two of those cases the generator still emits compilable Java. The replay
verifies both stages. Two recovered inputs compare models and diagnostic
ranges because the Java semantic node omits the tokens after the rule return.

The [direct hidden-call observations](direct-hidden-call-observations.json)
compare 28 inputs across eight admitted grammars. A parser call to `WS` or
`ML_COMMENT` still follows the active hidden-token policy. A rule with
`hidden()` can consume those tokens, and a nested rule without a declaration
inherits its caller's policy. A terminal matcher can consume `WS` within a
larger token. The replay compares accepted and recovered models, exact syntax
messages and ranges, and token leaves. Use the same Java replay command with
this observation file.


## Mixed hidden-list diagnostics

The NativeV82 compiler reports hidden-list linking errors before validating
terminal categories. Unresolved names and duplicate references produce
separate diagnostics. Category checks use the resolved list's index into
the authored nodes, which can point at an earlier token when a preceding
reference did not resolve. The same reporting runs when the compiler
retains a grammar for diagnostics after a return-type or syntax failure.

The ordinary and inferred compilers compare 14 existing refusal diagnostics
and 28 runnable inputs. The [mixed list replay](mixed-hidden-diagnostics-observations.json)
adds 47 diagnostics across 15 rejected grammars and checks source ranges and
message text. All 15 grammars match the resource validator's emitted
order, including when hidden-list linking coincides with a return-type
failure or a syntax error. In the earlier capture, sorting by serialized
JSON put UTF-16 offset 105 before 96. The raw capture emits 96 first and
matches Intersect for that grammar.

Replay the pinned observations with the JDK and Maven cache.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --raw-validation-order \
  --observations fixtures/xtext/terminal-overrides/mixed-hidden-diagnostics-observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir "$XTEXT_REPLAY_DIR"
```

## Inherited rule-kind diagnostics

The [admission observations](inherited-kind-diagnostic-observations.json)
cover seven grammars where an inherited rule and its override differ in
kind or return identity. They include a datatype parser rule replacing a
terminal fragment, a typed parser fragment replacing a terminal, and an
enum override whose implicit return has no package. The shared regression
checks the exact source, UTF-16 range, and message through the ordinary and
inferred compilers. The declaration name anchors kind errors or implicit
returns. An explicit return anchors the tested incompatible return types.
Existing executable controls cover promotion from terminal fragment to
terminal and verify the effective token spelling.

The [mixed override observations](mixed-inherited-kind-observations.json)
compare 18 diagnostics across nine rejected grammars. The compiler uses
the same override checks during type inference and diagnostic recovery.
The fixtures verify that unresolved calls appear first, independent override
errors stay in declaration order, and unresolved return types take precedence
over override errors. An unresolved call in the override itself can prevent
the override check and yield a datatype body diagnostic.

Replay the pinned Xtext validator with the same JDK and Maven cache.
Use the mixed override fixture for the second replay.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py --raw-validation-order \
  --observations fixtures/xtext/terminal-overrides/inherited-kind-diagnostic-observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir "$XTEXT_REPLAY_DIR"
```

## Parser fragment overrides

The [parser fragment observations](parser-fragment-override-observations.json)
compare 12 diagnostics across ten rejected grammars. They distinguish wildcard
and typed fragment changes, explicit return redeclarations, and replacement
of a production rule with a fragment or the reverse. Two cases also contain
unresolved calls. The shared test checks the diagnostic sequence, source,
range, and message through ordinary and inferred compilation. Twelve
executable inputs cover same-kind wildcard and same-type fragment overrides,
including the stored name and the recovered model. Six inputs exercise an
entry named `Entry`. One of those grammars also declares a later rule named
`Model`. The raw parser and resource loader both use the default entry.

The [validator failure](parser-fragment-validator-failure.json) captures a
wildcard parser fragment replacing an inherited terminal. Xtext 2.38.0 throws
a null pointer exception during validation. Intersect reports the authored
incompatible override. The Java failure has its own oracle fixture and no
executable baseline. Replay either fixture with the command above and a
fresh working directory.
