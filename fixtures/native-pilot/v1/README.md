# Pinned native Pilot corpus

These are the unmodified upstream definitions, all 94 standard-library files,
and six actual Pilot example files at commit
`692170b71867353b8f90341e61556f49a5beb0e5`.
`manifest.json` retains original source URIs, exact byte hashes and separate,
percent-encoded logical resource URIs. Storage locations do not change SourceIds.
The existing basic-systems authored corpus and frozen fixture contracts remain unchanged.

The corpus pins the inputs for separate admission, construction, linking, and
validation comparisons. All six examples and 94 library resources completed
validation with zero issues in the staged replay below. Coverage of invalid
models and the full set of language validation rules remains open. Preserve
the original bytes for every replay.

## Grammar admission comparison

The Java probe loads the three original grammar files and the original Ecore
package into one Xtext resource set. It checks that both entry grammars link to
the loaded KerMLExpressions source. Xtext 2.38.0 reports zero resource and
validation errors for all three grammars.

Run from the repository root with JDK 21 and `XTEXT_CLASSPATH` set from the
[pinned Xtext dependency list](../../xtext/full-generated-lexical/inputs/stack.json).

```sh
java --class-path "$XTEXT_CLASSPATH" \
  fixtures/native-pilot/v1/PilotGrammarAdmission.java fixtures/native-pilot/v1/sources
```

The Rust probe checks the pinned source hashes, migrates the Ecore package to
Rcore locally, and checks that the grammar source identities survive migration.
With the ordinary NativeV82 frontend, both entries reach the assignment to
`OperatorExpression.operand` in `KerMLExpressions.xtext` and reject it as a
derived feature. This probe supplies an empty behavior package. The KerML/SysML
language host owns the explicit computed-setting contract for writing that
feature. This comparison covers grammar admission and stops before model parsing.

The [staged Model candidate](../../compatibility/upstream/xtext/README.md)
produces the same diagnostic for both unchanged entry grammars on native
Rust and zero-import WASM when using the empty behavior package. The pinned
Java oracle admits all three grammar files without resource or validation
errors.

```sh
cargo run --locked -p intersect-text-acceptance --example inspect_pinned_kerml -- \
  fixtures/native-pilot/v1/sources --native-v82
cargo run --locked -p intersect-text-acceptance --example inspect_pinned_kerml -- \
  fixtures/native-pilot/v1/sources --native-v82 --sysml
```

## Construction with the language host

The full Xtext and Pilot validation stack is reproducible with
[`stage_model_candidate.py`](../../compatibility/upstream/xtext/stage_model_candidate.py)
using `--model-revision de57edca73ab9302f20516e5171aa4c6c5d13267`
and `--xtext-pilot-validation`. This scope includes the eight Model patches
that the range-aware host uses for failed-link views, unresolved references,
and partial validation. The core APIs accept explicit host selections. The
KerML/SysML host supplies the selected Rcore defaults and validation rules.
[Immutable candidate and replay results](../../../docs/release-plan.md#immutable-pilot-validation-candidate)

The staged Model candidate now includes the [frozen scalar getter and pre-link
defaults patch](frozen-getters-and-pre-link-defaults-model.patch). These generic
APIs let the KerML/SysML host read checked scalar getters over the frozen model
and fill selected unset scalar attributes before resolving links. The language
host selects the providers and features. A regression in the staged Model
suite checks that linking observes the default and preserves an authored value.
The isolated host selects NativeV82 in its preparation, pack loader and
capability checks and points its Model and build-support dependencies at the
[staged tree](../../compatibility/upstream/xtext/README.md). Run
`sysml_pack build ROOT OUT.pack --library` in that host to rebuild from the
pinned corpus.

With all 17 patches applied from the maintained Model pin, an isolated
NativeV82 host prepared the four unchanged definition sources from scratch.
Native Rust and zero-import WASM returned byte-identical inventories of
273 KerML and 540 SysML parser rules and 7 KerML and 57 SysML setting
contracts. Java tools were guarded during both runs. The pinned Xtext 2.38.0
validator independently admitted all three grammar files. This staged
comparison covers admission and runtime preparation.

The same staged candidate built and checked both grammar programs and their
Rcore bindings. The 94-file library load resolved 18,315 of 18,939 authored
references before reporting a retained-model storage limit on the quoted
`ScalarFunctions::'not'` lookup. The [checked integer arithmetic
patch](frozen-checked-integer-division-model.patch) adds direct signed division
and remainder for the quote scan. A staged regression runs both the direct
executor and VM on negative operands and checks that the direct executor
completes the lookup.

With that arithmetic patch, the staged host built both programs and the
library from all 104 verified source files. Native Rust and zero-import WASM
returned byte-identical projections. The recorded Pilot observations matched
all 109,826 library and 2,348 example object paths and classes, and all
19,266 authored reference targets. On the four projected attributes
(`declaredName`, `declaredShortName`, `isComposite`, and `isEnd`), the library
matched all 301,750 reads, and the six examples matched 6,609 of 6,610.
The difference was a requirement's `declaredShortName` in
`RequirementTest.sysml`. The [frozen slot assignment
patch](write-redefined-frozen-slots-model.patch) routes individual attribute
writes through the same metamodel redefinition as reads. The attached
transaction test covers set, append, clear, and rollback on redefined slots.

Rebuilding from the full 19-patch stack reconciled the requirement short name.
Native Rust and zero-import WASM emitted byte-identical reports with Java
tools guarded. The Pilot construction and target comparison matched all
112,174 object paths and classes, 308,360 reads of the four selected
attributes, and 19,266 authored reference targets. The library had no rejected
resources. The wider scalar and computed-getter comparisons below used the
local Model checkout.

The [validated frozen-read patch](validated-frozen-read-view-model.patch)
gives checked source getters the same indexed view used by Model validation.
Its regression exercises a populated and an absent value, an incompatible
receiver, a separately prepared metamodel, and an exhausted evaluation budget.
The first staged replay with that view reached getter preparation on both
targets. A nested Model feature query used the default 256,000-byte source
limit while the host supplied 2,000,000 bytes. The [getter source-limit
patch](preserve-getter-source-limits-model.patch) carries the supplied limit
through nested source preparation and model type resolution. Its regression
compiles the same source under an explicit sufficient limit and checks
rejection under the default.

The 21-patch replay rebuilt the pack from all 104 verified inputs and ran
the 35-field scalar projection on native Rust and zero-import WASM with Java
tools guarded. The reports were byte-identical. Against the recorded validated
Pilot library observation, stored reads matched 1,126,343 values and source
getters matched the other 25,750. The getter comparison covers 24,129
`memberName`, 442 `memberShortName`, and 1,179 `isVariable` values. The Pilot
construction observation before validation had 72 additional differences on
`isConstant` and matched all 18,939 library link targets. The validated
observation's fresh fragment lookup left two addresses unresolved in
`Occurrences.kerml`.

Fresh validated Pilot observations for the six examples reproduced the
recorded rows byte for byte. The wide staged example projection matched
24,901 scalar reads and retained 738 differences on metamodel defaults,
all marked unset by Pilot. It covers the same three getter-backed fields:
628 `memberName`, three `memberShortName`, and 107 `isVariable` reads.
The same pack replayed the example getters on native Rust and zero-import
WASM with Java tools guarded. The reports were byte-identical. The checked
getters matched all 738 values, bringing the example comparison to 25,639
scalar reads across 2,348 paired objects. All 327 authored link targets
also matched the fresh Pilot observations.
The later 27-patch candidate used for [strict Domainmodel
construction](../../compatibility/upstream/xtext/README.md#strict-domainmodel-construction)
rebuilt the Pilot pack and reproduced the four-attribute comparison on both
targets. All 112,174 object paths and classes, 308,360 selected scalar reads,
and 19,266 authored link targets matched.

After the default-lookahead recovery changes, a fresh build verified all 104
source sizes and hashes and rebuilt the pack with the same 27-patch Model
candidate. Native Rust and zero-import WASM reproduced that four-attribute
comparison against the recorded Pilot observations with byte-identical
reports. A fresh Xtext 2.38.0 grammar replay reported zero resource and
validation errors for all three original grammars.

With the unpatched Model revision selected by Text's lock, both standalone
entries still reach the derived operand assignment with an empty behavior
package. The full language host fails to compile against that exact Model
tree because it uses `FrozenScalarGetter` and
`ModelBuilder::complete_pre_link_defaults`. The staged candidate provides
both APIs. Full pack construction on the maintained pin remains open.

The current NativeV82 host also reproduced the same comparison with just
three Model patches applied to that pin. These add frozen scalar getters and
pre-link defaults, direct signed division, and writes to redefined frozen
slots. The host rebuilt both grammar programs and the library from the
104 pinned inputs. The isolated replay binary contains only the Pilot entry.
Its native Rust and zero-import WASM reports agree byte for byte and reproduce
the 27-patch comparison.

Stage this Model tree from the Text repository root:

```sh
python3 -B fixtures/compatibility/upstream/xtext/stage_model_candidate.py \
  --model ../intersect-model --pilot-construction --out /path/to/new-candidate
```

The three-patch replay across 35 library scalar fields matched 1,126,343
reads against the validated Pilot observation. The remaining
25,750 reads returned metamodel defaults, and Pilot marked those features
unset. The three-patch tree lacks the indexed read view used by the checked
getter replay.

To stage the checked read view and the getter source-limit fix alongside the
construction patches, run:

```sh
python3 -B fixtures/compatibility/upstream/xtext/stage_model_candidate.py \
  --model ../intersect-model --pilot-effective-scalars --out /path/to/new-candidate
```

The five-patch pack reproduced the three-patch stored values and authored
library links. The native Rust and zero-import WASM getter reports agreed
byte for byte. With validation applied on the Pilot side, all 1,152,093
library scalar reads matched, including the 25,750 checked getter results.
The link comparison against the Pilot construction observation matched
all 18,939 library targets. A separate source-limit probe checked the
four- and five-patch builds. Both refused the same source at the default
limit. The five-patch build honored the explicit larger source bound.

The same five-patch pack replayed all six unchanged examples on both
targets. The byte-identical reports matched 25,639 scalar reads against
the validated Pilot observations, including 738 checked getter results.
All 327 authored reference targets matched.

The [combined Xtext candidate](../../compatibility/upstream/xtext/README.md)
also rebuilt the NativeV82 Pilot pack. The replay matched the staged Text
crate digest and all 28 Model and four Text patch digests from the combined
replay. It verified the 104 source hashes before preparation. Native Rust and
zero-import WASM projected identical results for all six examples and 94
library resources. Fresh Pilot observations matched 112,174 object paths and
classes, 308,360 reads of the four projected attributes, and 19,266 authored
reference targets. The pinned Xtext grammar validator reported zero resource
and validation errors for all three original grammars.

After the guarded-choice changes, the current Text source rebuilt the
Pilot pack with the same 28 Model patches and the rebased date-policy
patch. Native Rust and zero-import WASM again emitted identical
construction projections for all 100 resources. They matched the
recorded Pilot construction for 112,174 objects, 308,360 selected
scalar reads, and 19,266 authored targets.

Reopening the rebuilt pack on both targets extended the scalar comparison to
all 35 projected library fields. The byte-identical reports matched 1,152,093
effective library reads and 25,639 example reads against fresh validated Pilot
observations. That total includes 26,488 checked language-host getter results.
Construction-stage comparison still matched all 19,266 authored targets.
The post-validation fresh fragment lookup reports two unresolved addresses
in `Occurrences.kerml`. A focused probe confirms both targets remain on the
validated objects. The comparison retains both observations.

The November 28 [Model preview](../../../docs/release-plan.md#known-gaps)
rebuilt the pack with the 28 patches on Model `develop` and the staged Text
crate. It matched the same 112,174 object paths and classes, 308,360 selected
scalar reads, and 19,266 authored targets. The original grammar admission
replay also passed under Xtext 2.38.0. The separate validation replay below
uses the same pack and records when the host reaches its validation rules.

A later [staged rebuild](../../../docs/release-plan.md#known-gaps) includes
the parser diagnostic and inherited parameter changes. It verifies all
104 input hashes, repeats Java admission of the three original grammars,
and compares the rebuilt pack against the retained Pilot construction
observations for all 100 resources. The full construction counts match
and the native and zero-import WASM projections are byte-identical.
The rebuilt pack also matches 1,152,093 effective library reads and
25,639 example reads, including 26,488 getter results, against fresh
Pilot observations. Both targets complete validation with zero issues on
all 100 unchanged resources and match five syntax rejections and four
validation issues on nine authored controls. The fresh fragment probe
reproduces the lookup diagnostics in the retained observation.

In an earlier comparison using the local Model checkout, the pinned Pilot
runtime and both Rust targets agreed on all 27 parse verdicts. The inputs
were reference controls `217` through `237`, unchanged
`Expressions.kerml` and `PartTest.sysml`, and four authored probes covering
an open package, a missing operand and an unnamed part definition. Three
inputs were rejected. For the 24 accepted inputs, the projection matched
containment paths, classes and declared names for 1,290 objects. That
projection covers `ownedRelationship` and `ownedRelatedElement`. Stored
values other than declared names, link targets and semantic validation need
their own comparisons.

## Stored scalar comparison

The expanded probe added the other four unchanged Pilot examples. Native
Rust and optimized WASM returned identical projections across all 31 inputs,
and the pinned Pilot agreed on every parse verdict. The 28 accepted inputs
matched all 2,168 projected object paths and classes.

The projection compared 22,327 scalar reads for attributes whose declarations
are non-derived, non-transient, and non-volatile. It excludes generated
`elementId` values. The same Intersect construction matched 21,280 values from
the Pilot parser directly and 21,182 after Pilot resource post-processing.
The direct-parser comparison had 9 differences where Pilot reported the
attribute as set and 1,038 where it reported the attribute as unset. After
resource post-processing, those counts were 100 and 1,045. This is Pilot's
assignment state at each stage. The Rust projection records value reads.
Six of the nine direct-parser differences on set attributes are quoted declared
names, two are comment bodies, and one is a requirement ID. The post-processed
differences on set attributes are concentrated in `isComposite` (53) and
`isEnd` (42). The completion comparison below covers the examples that
linked in the isolated host.
The largest differences were membership names and omitted `direction` and
`portionKind` values. The ordinary imported Ecore behavior for an omitted
enum assignment is covered by the independent
[generated Xtext control](../../xtext/local-rule-names/README.md). Pilot's
language integration can supply different defaults during completion.

Pilot reports all 337 direct-parser and 377 post-processed membership name
differences as unset attributes. Those reads come from getters for the
metamodel's derived redefinitions. All 337 direct-parser values match the
declaration on Pilot's owned element. After post-processing, 337 of 377 still
match that declaration. The other 40 require an effective-name comparison.
For the direct-parser stage, 330 of 337 match Intersect's owned-element
declaration. The seven differences include retained quotes and a requirement
short name. In targeted KerML and SysML comparisons, native Rust and WASM
matched the stored alias names and resolved targets.

Replay the stage comparison from the isolated host projections and the
language package's `PilotReferenceOracle --construction` JSONL. The comparison
script requires Python 3.10 or later.

```sh
python -B fixtures/native-pilot/v1/compare_construction.py \
  pilot.jsonl native.json wasm.json > comparison.json
```

The report retains every differing value with its case, containment path,
scalar name and Pilot assignment state. It verifies native/WASM agreement
before comparing either projection to Pilot.

On case `238.sysml`, a build pairing local Model and Text with the NativeV82
language host also matched the completed Pilot requirement definitions and
usages. Assigning the declared short name writes the `reqId` slot selected by
the metamodel's redefinition. Both names read the same value through the
completed model view. Requirements without a short name have neither value.
Native Rust and WASM matched all four objects with Java tools guarded.

## Connector and composite fields after completion

An isolated NativeV82 build paired the local Model and Text crates with the
KerML/SysML host and compiled fresh Rcore bindings. The unchanged
`ConnectionTest.sysml` and `RequirementTest.sysml` inputs and two focused
construction controls (`241.sysml` and `243.kerml`) completed. Native Rust and
WASM returned identical projections. Among the 381 paired objects, 120 had
both `isEnd` and `isComposite`. Their 240 values matched the Pilot resource
values. Completion resolved 43 earlier field differences across the two
unchanged inputs.

Four unchanged examples stopped at linking in the isolated run, which did
not load the standard library. The completed Intersect projections also
contain 110 paths absent from Pilot's resource construction projection.
They account for 51 multiplicities and their owning memberships and four
result features and their return parameter memberships. The report records
these path differences alongside the field comparisons.

Running the Pilot oracle with `--resolve` made all 110 paths appear. With
reference resolution on both sides, all 491 paths and classes match on the
four completed inputs. The comparison covers 350 reads of `isEnd` and
`isComposite` on those objects, and all agree.

Run the same comparison on a Pilot construction export and arrays of
completed host results keyed by `file`. Each host result includes `nodes`
(null when completion produced no model) and `diagnostics`.

```sh
python -B fixtures/native-pilot/v1/compare_construction.py --completed \
  pilot.jsonl native-completed.json wasm-completed.json > completion-comparison.json
```

## Standard library

With the 94 pinned library files preloaded, the Java Pilot parsed and
resolved all six unchanged examples without resource errors. A native
NativeV82 library build using the host's default scope limits resolved
18,315 of 18,939 references. It first reported a retained model storage
limit in the scope for `BooleanFunctions.kerml`.

In an isolated calibration, a 128 MiB retained model storage allowance
raised the count to 18,840 on both native Rust and WASM. The two targets
returned identical diagnostics. Of the 99 unresolved references, 92 reported
a pending scope read, six reported a continuation or operand transfer byte
limit, and one reported an exhausted binding work budget.

With a 32 MiB value-byte grant and 8 million binding work units, both
targets resolved 18,938 references. The remaining binding in
`VectorFunctions.kerml` names `RealFunctions::'+'` and reached the separate
provider work limit. Raising provider work to 8 million units left the
same reference unresolved at the 128 MiB retained storage limit. Neither
calibration produced a completed library.

After correcting how Model reserves storage for uniqueness tracking, the
128 MiB replay still resolved 18,938 references. Raising only retained
storage to 512 MiB in the isolated host moved the same lookup to the
8 million unit binding work limit. The native and WASM reports were
identical at each allowance.

The direct Rcore executor previously deferred integer division to the VM.
The library's quoted qualification code uses division to split the quote
scan. With checked signed division and remainder in the direct executor,
an isolated NativeV82 build paired with local Model completed the entire
94-file library under the host's default limits. It then linked all 327
references across the six unchanged examples without diagnostics. Native and
WASM agreed on all 2,348 projected object paths and classes, as did the
library-loaded Pilot oracle.

The completed projections match 24,874 scalar reads, including all 1,914
reads of `isEnd` and `isComposite`. Pilot marks the 765 differing values as
unset. Of those, 631 are membership names, 107 are `isVariable`, and 24 are
`isConstant`. Pass `--all-fields` with `--completed` to include all projected
scalar fields in the report.

Adding `--validate` to the Pilot observation aligns the comparison with the
host's completed phase. On the stored-value projection, the difference count
falls from 765 to 739. The 26 reconciled reads are 24 `isConstant` values, one
`isAbstract` value, and one `direction` value. Compare effective usage
variability and owning membership names through their derived redefinitions.
The usage variability projection reads `Usage.mayTimeVary` through a checked
Rcore getter over the completed frozen model. It records that getter's value
under `isVariable` so it can be compared with the Pilot's inherited property.
All 107 previously differing variability values matched on native Rust and
WASM. The validated projection now matches 25,007 scalar reads across the
six examples. The remaining 632 differences are 628 membership names, three
membership short names, and one requirement's declared short name. The same
replay matched all authored reference target addresses in the library and the
six examples.

The next comparison evaluated owning membership names and short names
through checked Rcore getters. It also read the requirement's declared
short name through its feature redefinition. Native Rust and WASM emitted
identical projections and matched 25,482 scalar reads. All 157 remaining
differences are `memberName` reads: 155 expression parameters and two
succession-flow ends. All 19,266 authored reference targets still matched.

An invocation's unnamed parameters take their naming features from the
invoked type by position. Operator invocations resolve that type from the
loaded Kernel Function Library. Succession flows use their flow-specific
library general for end redefinitions. Native Rust and zero-import WASM
emitted identical projections with Java tools guarded. They matched all
25,639 projected scalar reads, all 2,348 object paths and classes, and
all 19,266 authored reference targets.

The guarded-continuation milestone replay reproduced those projections after
regenerating the host bindings. It used NativeV82 and the local Intersect Model
checkout in an isolated harness. Fresh Java observations reproduced the
earlier library and example baselines byte for byte. The replay verified the
manifest hashes for the definitions, library sources and example inputs.

The NativeV82 language-pack replay rebuilt both grammar programs and the
library snapshot with the current Text sources. An isolated KerML/SysML host
paired with local Model selected NativeV82 through
`ordinary::load_from_pack_with_profile`. Native Rust and zero-import WASM
loaded the same pack with Java tools blocked. Their reports were byte-for-byte
equal. Fresh Pilot observations matched all 2,348 example object paths and
classes, all 6,610 reads of `declaredName`, `declaredShortName`, `isComposite`
and `isEnd`, and all 19,266 authored reference targets across the six examples
and 94 library resources.

The replay after the unordered-group lookahead changes regenerated both
NativeV82 programs and the library snapshot from the pinned inputs. The
native and zero-import WASM reports agreed byte for byte, and a fresh
Pilot target-address replay reproduced the same counts.

The replay after the Boolean cross-reference change also projected library
construction. A fresh NativeV82 pack made from the unchanged sources with
the local Model and KerML/SysML host matched the pinned Pilot observations
for all 109,826 library object paths and classes across 94 resources. Native
and zero-import WASM reports agreed byte for byte. The six examples still
matched all 2,348 paths and classes and 6,610 selected scalar reads. All
19,266 authored reference targets matched. The library construction
projection compares paths and classes.

The replay after the lexer end-of-input changes rebuilt the pack from the
same pinned inputs. Native Rust and zero-import WASM again produced
byte-identical reports with Java tools guarded. The replay matched all
109,826 library object paths and classes, 2,348 example object paths and
classes, 6,610 selected example scalar reads, and 19,266 authored link targets.
It also compared all 35 scalar fields in the Pilot library observation,
projecting enum spellings through the pack's metamodel and comparing
binary64 values by exact bits. Across all 94 library resources, 1,126,271
reads matched, including every read Pilot marked set. Pilot marked all
25,822 differing reads unset. They cover `memberName` (24,129),
`memberShortName` (442), `isVariable` (1,179), and `isConstant` (72).
This compares stored Intersect reads against Pilot's resource construction
projection, which includes values returned by Pilot getters. Using Pilot's
validated library observation for the scalar comparison reconciles all 72
`isConstant` reads and leaves the other three fields unchanged.

A replay of the same pack on native Rust and zero-import WASM recorded which
reads returned `ValueRef::Default`. The reports agreed byte for byte. All
25,750 differences in `memberName`, `memberShortName`, and `isVariable` used
Intersect's metamodel default. The 72 `isConstant` differences came from
stored values and matched the validated Pilot scalar observations. The
read origin and Pilot's `eIsSet` describe different properties of the read.

The getter replay of the same pack compared all 25,750 flagged default
reads against Pilot's construction observations. `MembershipNames` matched
all 24,129 `memberName` and 442 `memberShortName` values. `UsageVariability`
matched all 1,179 `isVariable` values. These reads use the existing source
definitions on the completed library model. Native Rust and zero-import WASM
produced byte-identical reports with Java tools guarded. This comparison
evaluated getters at the paths flagged by the stored-value audit.

After the multiway recursive backtracking change, the NativeV82 pack rebuilt
both programs and the library from the 104 pinned inputs. The native Rust and
zero-import WASM replays produced identical reports. The stored-value
comparison reproduced the earlier object counts, scalar counts, and authored
reference targets exactly.

The replay after preserving the final arm's predicate on a distinct starter
again verified all 104 source sizes and hashes. Native Rust and zero-import
WASM reproduced the same stored-value comparison on the rebuilt pack.

The nested-predicate suffix proof change rebuilt both grammar programs and
the library from the same 104 inputs. Native Rust and zero-import WASM
produced identical reports with Java tools guarded. The stored-value and
authored-reference comparison reproduced the preceding report exactly.

The guarded optional-sequence change again verified all 104 pinned inputs
and rebuilt the pack. Native Rust and zero-import WASM produced identical
reports with Java tools guarded. The stored-value and authored-reference
comparison reproduced the preceding report exactly.

The consuming token-graph proof for choices and repetitions also rebuilt
the pack from all 104 pinned inputs. Native Rust and zero-import WASM
produced identical reports with Java tools guarded. The stored-value and
authored-reference comparison reproduced the preceding report exactly.

The guarded call proof again rebuilt the Pilot programs and library from
the same 104 pinned inputs. Native Rust and zero-import WASM produced
identical reports with Java tools guarded. The stored-value and authored
reference comparisons reproduced the preceding report exactly.

The shared verification and lexical replay plan for predicated calls
reproduced the preceding Pilot comparison on a rebuilt pack. Native Rust
and zero-import WASM reports were identical with Java tools guarded.

The comparison of continuations in fully guarded choices again rebuilt
the Pilot pack from all 104 pinned inputs. Native Rust and zero-import WASM
reproduced the preceding comparison with Java tools guarded.

The distinct-final-token proof rebuilt the Pilot programs and library from
the same 104 inputs using one compiler identity for the pack and both
runtimes. The native and zero-import WASM reports agreed byte for byte, and
the comparison reproduced the preceding stored-value and reference results.

The required token-sequence proof rebuilt the Pilot pack from the same
104 pinned inputs. Native Rust and zero-import WASM produced identical
reports with Java guarded, reproducing the preceding comparison.

The branching and repeating suffix proof rebuilt the Pilot pack from the
same 104 pinned inputs. Native and zero-import WASM replays reproduced the
preceding comparison with Java tools guarded.

The proof for calls after a distinguishing token rebuilt the Pilot pack
from all 104 pinned inputs. Native Rust and zero-import WASM reproduced
the same comparison with Java tools guarded.

The proof for predicates inside recursive suffixes verified all 104 pinned
source sizes and hashes before rebuilding the Pilot pack. Native Rust and
zero-import WASM produced identical reports with Java tools guarded and
reproduced the preceding model comparison.

The replay after the scoped-terminal predicate changes verified all 104
source hashes and rebuilt the NativeV82 pack from those bytes with the local
Model and KerML/SysML host. Native Rust and zero-import WASM reports agreed
byte for byte with Java tools guarded. The comparison against the recorded
Pilot construction and link observations reproduced the same object, scalar,
and reference results, including the 25,822 differing unset reads. A fresh
Xtext 2.38.0 admission check also reported zero resource and validation errors
for all three grammar files.

A later replay verified all 104 original source hashes and used the current
NativeV82 compiler. KerML preparation succeeded. SysML preparation stopped
at `SendNode` in the deferred prediction proof for
`rule/SendNode/s3/s0/choice` with `Grammar prediction budget exceeded`.
The recursive-prefix check completed. The final stack-relative proof
reported the error while both alternatives could enter the same nested
action syntax with different outer returns. Using the runtime call-depth
limit in that proof advanced the trace to a deeper input and reproduced
the same failure. The build stopped before writing a new language pack.
The [reduced guarded choice observations](../../xtext/parser-lookahead/recursive-guarded-choice-observations.json)
provide generated Xtext controls for the shared recursive prefix.

The recursive guarded choice change let the unchanged SysML grammar
finish its deferred prediction proofs, including `SendNode`. The next
admission failure occurred while binding full syntactic-predicate call
boundaries. The probe still reported `Grammar prediction budget exceeded`.

Checking call-boundary eligibility before traversing the operand cleared
that budget error. The next probe reached the required call in
`AssignmentNodeDeclaration`, where completion rejected the bounded
`SendNode` choice. Completion now reuses the choice's qualified token
limit at its actual source fan-out. The minimal admission probe reported
no prediction failure and reached semantic provider validation for
`AcceptActionUsage.actionDefinition`. The Pilot host supplies the language
providers for full pack preparation.

After verifying all 104 source hashes, the Pilot host rebuilt both
programs and the library from the unchanged sources. Native Rust and
zero-import WASM produced byte-identical projections with Java tools
guarded. Against the recorded Pilot observations, all 109,826 library
object paths and classes and 18,939 reference targets matched across 94
resources. The six examples matched all 2,348 paths and classes, 327
reference targets, and 6,610 selected scalar reads. The 35-field library
projection again matched 1,126,271 reads, including every value marked set
by Pilot. The same 25,822 differences remain on values Pilot marked unset.

Running a fresh fragment lookup after Pilot library validation can change
the projected address table. With `--validate`, that lookup matched
18,937 of 18,939 library targets. It reported unresolved `source` and
`target` redefinitions in `Occurrences.kerml`, even with the full library
loaded and `--resolve` run first. All 3,234 direct-parser object projections
and 725 authored reference occurrences in that resource agreed across those
Pilot runs. The [focused reference probe](#pilot-validation-and-fragment-lookup)
checks the addresses retained on the objects separately.

## Reference target identities

On the six completed examples, Pilot and both Intersect targets agreed on all
327 authored reference targets by resource, containment path and class. Of
these, 268 point into the example itself and 59 into the library. Native Rust
and WASM emitted identical projections with Java tools guarded.

For the library itself, Pilot accepted all 94 resources without resource
errors. All three runs observed 18,939 authored links and agreed on every
target address. The earlier replay differed on the `self` redefinitions
under `faces` and `edges` in `Systems Library/Items.sysml` (lines 86 and 91).
Applying the composition default before linking gives the scope the implicit
subitem general for a composite item owned by another item. That general's
redefinition selects `Item::self` for both references. Explicit `ref`
assignments still take precedence over the composition default.

Use `PilotReferenceOracle INPUTS --construction --library LIBRARY --target-addresses`
to add target addresses to the Java observations. Add `--validate` for the
completed scalar comparison so Pilot runs its checks before projecting values.
After compiler changes, regenerate the saved host bindings with the current
compiler. Both native Rust and WASM check that identity when loading the
bindings. Include a `links` array for each completed host case. Each row records
`owner` (containment path), `feature`, `spelling` and `target` (a resource, path
and kind). Capture authored link selections before implicit objects are created
and assign paths from the completed graph.

```sh
python -B fixtures/native-pilot/v1/compare_construction.py --completed --all-fields \
  --reference-targets pilot.jsonl native-completed.json wasm-completed.json
```

For the library itself, pass the library directory as both the input and the
`--library` argument to the Java oracle. Export one host JSON row per
library resource, with its logical URI in `file`, its authored reference count
in `references`, and a `links` array in the same format as the examples.

```sh
python -B fixtures/native-pilot/v1/compare_construction.py --reference-targets \
  pilot-library.jsonl native-library.json wasm-library.json
```

For a pack replay, keep the example `cases`, `library_references`, and
`library_objects` together in each runtime's JSON report. Compare both
Pilot observation files in one command. It checks that the native and
WASM reports agree and compares the example object paths, classes,
declared names, connector fields, and authored link targets across the
examples and library.

To compare library construction as well, include `nodes` for every resource in
each runtime's `library_references` array. Each node supplies `path`, `kind`,
and an `attributes` object. The comparison checks the classes and ordered
containment paths for accepted Pilot resources and reports missing or
additional paths by file. To compare scalar reads too, list the projected
feature names in `library_fields` at the top level of both runtime reports.
Each node's `attributes` object carries the values of those features when
present on its class. The comparator checks feature presence and value against
Pilot's resource construction stage. Project enums using the spelling retained
by the metamodel. Intersect's `float64` wire values are compared with Pilot
JSON numbers by exact binary64 bits. Keep `--construction` on the Pilot observation.

To audit the origin of scalar differences, add `default_reads` to each node
as an array of projected attribute names for which `Obj::get` returned
`ValueRef::Default`. An empty array records that all reads returned stored
values. The comparison adds counts by read origin and retains the original
differences even when Pilot reports the feature unset.

For a second comparison using language-host getters, include a top-level
`computed_reads` array in each runtime report. Supply one entry for each
library scalar difference with an Intersect default read. Each entry is
`[file, path, feature, result]`, using the Pilot resource name and containment
path from the difference. Provide the getter result as `{"value": value}`
or `{"error": message}`. The report checks the complete read inventory and
records getter outcomes alongside the stored-value comparison.

For examples, supply the corresponding rows as `example_computed_reads`.
This compares all projected example attributes. The same report retains raw
value differences and the matching getter values. In strict mode a getter
accounts for a difference only when Intersect read a default and Pilot marked
the feature unset. Missing, incorrect, and failed reads still fail the check.
Use `--pack-library-effective` with a second Pilot library observation made
with `--validate`. This compares the constructor's paths and authored targets
against `--pack-library`, and scalar reads against the validated projection.
The report retains reference results and resource errors from the validated
stage as well. Strict mode checks the target addresses at construction.

```sh
python -B fixtures/native-pilot/v1/compare_construction.py \
  --pack-library pilot-library.jsonl pilot-examples.jsonl native-pack.json wasm-pack.json
```

Add `--require-pack-match` to make the command fail on missing observations,
diagnostics, or unresolved differences in the projected construction and
authored target addresses. It still writes the comparison report for inspection
when complete observations differ.

## Pilot validation and fragment lookup

The two `InsideOf` redefinitions in `Occurrences.kerml` point to the same
features in `Links.kerml` after initial resolution, after validation, and
after attempting to resolve their authored fragments again. Pilot's
validator returns no issues for the resource. The fresh lookup returns two
null addresses and adds two resource diagnostics while the resolved
features remain on the model. Both retained addresses match the native and
WASM construction projections. [Recorded observations](validation-reference-observations.json)

Separate runs locate the change at Pilot's model transformation. Fresh
fragment lookup immediately after initial resolution finds both targets.
Running `ElementUtil.transformAll(resource, false)` before the lookup
returns both null addresses and adds both link diagnostics. The transformation
is part of the Pilot resource validator's setup. Both stored addresses are
still present after the lookup. The constructed-model comparison already
matches those stored addresses. Four smaller KerML controls cover direct and
transitive inheritance, qualified references, and cross subsetting. In these
controls all eight fresh lookups succeed after validation. Native Rust and
zero-import WASM match all eight stored target addresses and produce
byte-identical projections with Java guarded.
[Lifecycle and control observations](reference-lifecycle-observations.json)

The 36 unchanged Kernel Library resources reproduce the full library's
observations for both references. A query against Pilot's current linking
scope finds the two original targets before transformation. After
transformation, the scope returns no match for `source` or `target` even
though both held targets have the same declared and effective names. The
simple inheritance control retains both scope matches after transformation.
The discrepancy therefore appears in name lookup before fragment
resolution. [Recorded scope lookup](reference-lifecycle-observations.json)

The scope probe also records the containing association's owned and implicit
generals. In `InsideOf`, `SpaceLink` remains an owned general throughout the
probe. Pilot exposes `Links::BinaryLink` as a direct implicit general during
initial linking and drops it from that list after transformation. The linking
service and fragment lookup then both return no target for the old end names.

Five association controls compare plain transitive inheritance, same-name
and unnamed redefinitions, and renamed ends with unqualified and qualified
references. Pilot loads the 36-resource Kernel Library and Intersect loads
the 94-resource pack. Both use the same `Links.kerml`. All 18 stored targets
match. Four fresh lookups fail in Pilot after transformation and still return
`Links::BinaryLink` ends in Intersect. Native Rust and zero-import WASM produce
identical projections. The post-validation scope difference also reproduces
in both pinned `InsideOf` references.
[Association inheritance observations](reference-lifecycle-observations.json)

The completed-model scope candidate checks whether the same binary default
is reachable through an inherited general before applying the direct
implicit lookup. The original pack still supplies the construction and
validation bindings. The candidate compiles a separate Rcore binding for
fresh redefinition lookup over the resulting frozen model.
[Candidate binding](completed_reference_scope.rs)

Three additional controls distinguish implicit-only inheritance, an
explicit binary general, and an explicit three-ended ancestor that leaves
the binary default necessary. Pilot retains both names in all three. A
candidate that removed direct binary lookup unconditionally lost both
implicit-only targets. The ancestry check preserves those targets. Pilot
reports three multiplicity warnings on the three-ended control and still
completes validation and lookup.

The candidate matches Pilot's stored targets and completed-model lookup
for 26 references across eight controls and the unchanged `InsideOf`
cases. Native Rust and zero-import WASM produced byte-identical results
with Java guarded. The record includes the exact binding and projection
hashes. [Candidate observations](reference-lifecycle-observations.json)

The KerML host now exposes this policy through `CompletedReferenceScope`.
Its separate binding calls the shared name-resolution source with the
completed-model policy. A fresh pack built from 104 unchanged inputs matched
all 26 lookup rows in the candidate, 100 construction rows, and the
validation projections for 76 examples and 94 library resources on native
Rust and zero-import WASM. The staged quick suite passed 54 tests, with
31 milestone tests ignored. The maintained workspace still needs a Model
dependency that provides `FrozenScalarGetter` and `complete_pre_link_defaults`
for its existing loader and getters. [Integrated replay observations](reference-lifecycle-observations.json)

Run the probe with the pinned Pilot 2026-08 runtime JAR and JDK 21.0.6.
The JAR has SHA-256
`b1ad9d64b1f0c75730facf25a5e2856bc9df2bb4bd39476df2fdf5ae68cd9350`.

```sh
java -Xmx5g --class-path "$PILOT_JAR" \
  fixtures/native-pilot/v1/PilotValidationReferences.java \
  fixtures/native-pilot/v1/sources/sysml.library > validation-reference-probe.json
```

Pass `resolved` or `transformed` after the library directory to replay the
two earlier phases. Each phase starts in a fresh JVM. Use `validated` and
the control file path to replay the same reference checks on a smaller
KerML file.

Use `resolved-scope` and `transformed-scope` with
`fixtures/native-pilot/v1/sources/sysml.library/Kernel Libraries` as the
library directory to compare direct scope lookup with fragment resolution.

Pass the resulting file as `--pack-library-link-probe` alongside the full
`--pack-library` and `--pack-library-effective` observations. The report
checks the two focused occurrences against the full Java observations and
the native and WASM pack, and keeps the fragment-lookup diagnostics.

### Validation diagnostics

The [host projection](validation_projection.rs) loads each unchanged example
in isolation over the prepared library and reloads all 94 original library
files in the host's normal order. It records completion through the language
validation rules and keeps the diagnostics by resource. The pinned Pilot
oracle ran `CheckMode.ALL` over the same files. It returned zero validation
issues, and native Rust and zero-import WASM produced byte-identical
projections with zero diagnostics and no incomplete validations. Both Rust
runtimes ran with Java unavailable.

Run `PilotReferenceOracle` with `--validate --library "$LIBRARY" --target-addresses`
once with the example directory as input and again with `"$LIBRARY"` as input.
Use the [Pilot oracle source and build instructions](../../../../intersect-lang-kerml/tools/pilot-oracle/README.md).
Pass the resulting JSONL files and the native and WASM validation projections
to the comparator.

```sh
python -B fixtures/native-pilot/v1/compare_construction.py --validation \
  --require-pack-match --pack-library pilot-library-validated.jsonl \
  pilot-examples-validated.jsonl native-validation.json wasm-validation.json
```

Two [authored controls](validation-control-observations.json) matched four
validation issues by severity, code, and message, including duplicate-name
warnings and the class specialization error. Seven SysML controls agree on
acceptance and syntax messages. Four rejections name `def` at the opening of
the required body choice. `CommentEnum.sysml` names the visible comment after
the enclosing member choice reads past `variation`. Compact evaluation uses
the rejected token retained by native lookahead. The two accepted controls
have a plain enumeration and a variation part. The Pilot oracle skips
validation on syntax rejection. Use `--validation-controls` to check exact
parse errors for rejected controls and require completed validation for
accepted inputs. Pass the full library validation JSONL alongside the Java
controls and corresponding native and WASM projections:

```sh
python -B fixtures/native-pilot/v1/compare_construction.py --validation \
  --validation-controls --require-pack-match --pack-library pilot-library-validated.jsonl \
  pilot-controls.jsonl native-controls.json wasm-controls.json
```

Post-validation fragment lookup diagnostics remain in the focused reference
probe above.

### Additional invalid-input controls

Twelve authored inputs run against the same rebuilt pack yielded byte-identical
native and zero-import WASM reports. Both agreed with the fresh Pilot oracle
on which six inputs were rejected during parsing. In that initial replay, the
missing package close and class terminator matched the Pilot messages.
A dangling type, incomplete
multiplicity, malformed constraint body, and incomplete connection reproduced
more general Intersect messages. Both toolchains accepted and validated the
reversed multiplicity bounds without issues.

The pinned Pilot parser exposes a source range independently of the token
named in the message. All six inputs are ASCII, so the UTF-16 positions
from Pilot can be compared directly with Intersect's byte offsets.

| Input | Pilot range, end exclusive | Intersect range, end exclusive | Intersect prediction |
| --- | --- | --- | --- |
| Dangling type | `37..38` at `:` | `37..38` at `:` | The required repetition in `FeatureSpecializationPart` opens at `:` and reads through `;`. |
| Incomplete connection | `86..87` at `;` | `86..87` at `;` | `OwnedReferenceSubsetting` rejects at its opening token. |
| Incomplete multiplicity | `40..41` at `[` | `44..45` at `]` | `MultiplicityPart` opens at `[` and reads through `]`, the token Pilot names. |
| Malformed constraint body | `54..60` at `assert` | `61..62` at `;` | `BehaviorUsageElement` opens at `assert` and reads through `;`. Pilot names `assert`. |

The missing package close and class terminator also match Pilot's ranges.
The decision traces came from an instrumented native candidate rebuilt with
its own pack. Its validation projection was byte-identical to the original
native and WASM reports.

The compact parser now uses the grammar's decision graph to recognize
table-driven call choices that reject at their opening token. This closes
the incomplete connection diagnostic at `86..87`. A separate grammar
tests the same behavior with datatype and object arms writing different
features. [Opening-choice replay](../../xtext/whole-keywords/opening-table-choice-observations.json)

The guarded required-iteration classifier closes the dangling type
diagnostic. It names `;` while highlighting `:` at `37..38`. The
independent controls cover both inline and table-driven loop decisions.
[Required repetition replay](../../xtext/prediction/required-repeat-decision-observations.json)

For the incomplete multiplicity, both Rust targets now report
`no viable alternative at input ']'` and highlight `[` at `40..41`.
The decision graph proves that the two arms share a call, with a required
occurrence in one arm and an optional occurrence in the other. The
independent corpus covers the same decision in either arm order.
[Optional-call replay](../../xtext/whole-keywords/optional-call-choice-observations.json)

Tracing Pilot's syntax-error provider located the malformed constraint
rejection at the full predicate in the enclosing `CalculationBodyPart`
repetition. The special state rewinds to `assert` for speculation and
reports its rejection there. Earlier Intersect builds reached the nested
`BehaviorUsageElement` choice and highlighted the semicolon. Their table
proof required a named-entry EOF boundary, which the
`CalculationBodyPart` fragment lacks. Substituting a local boundary in a
diagnostic replay also exhausted the static proof allowance.

The fragment proof counts unguarded routes and checks all authored
callers when ruling out a repeat exit. It confirms that the item
cannot complete even with its nested predicates allowed. The native and
WASM replays now report `no viable alternative at input 'assert'` at
`54..60`. All six syntax rejections in the 12-control set match Pilot
in message and range.
[Fragment predicate observations](../../xtext/prediction/fragment-repeat-predicate-observations.json)

The five unresolved references cover a class generalization, feature type,
part type, alias target, and namespace import. Pilot reports one linking
issue for each. It also reports an occurrence-usage type validation issue
for the unresolved part type. Intersect reports two link errors and its host
stops before semantic validation on each of the five inputs. The host's
located link error covers the authored spelling in the generalization,
feature type, and part type controls. On both runtimes the alias error
covers the declaration at `27..51` while the Pilot reference spelling is
at `43..50`. The namespace import error covers the declaration at
`25..49` while the spelling is at `39..46`. The additional Intersect link
diagnostic has no source range. A fresh pinned Pilot run recorded
`Issue.getOffset()` and `Issue.getLength()` from the `CheckMode.ALL`
validator. Its linking issue covers the spelling in each of the five
controls, and its additional part-type validation issue covers `26..46`.
[Inputs and observed diagnostics](invalid-control-observations.json)

The [staged loader patch](source-located-link-diagnostics-kerml.patch) uses
Model’s exact proxy position and Text’s authored reference span. It also
checks the spelling before using the span. Native Rust and zero-import
WASM now match the located link-error ranges of all five controls,
including the alias at `43..50` and namespace import at `39..46`.
The other ten original control rows and all 94 library rows are identical
to the preceding replay. Issue counts, codes, messages and the missing
part-type validation remain open.

An additional authored control, `DuplicateUnresolved.kerml`, verifies
that two identical spellings in one feature produce distinct diagnostic ranges.
Both runtimes and the pinned Pilot report the locations at `61..68` and
`70..77`. The source is one line followed by LF.

```kerml
package DuplicateUnresolved { class Present; dependency from Missing, Missing to Present; }
```

Apply the patch in a staged KerML checkout using the paired Model candidate
with `Resolver::resolve_occurrence` and Text candidate with
`StoredEvaluation::unresolved_references`. Rebuild the language pack to
pick up the host compiler identity before running the replay. The rebuilt
pack SHA-256 is
`9baff3da3174aa29758c2141741d47a1384b0cb203666744434dc17cf6e19cc7`.
The identical native and WASM projections, including the duplicate-spelling
control, have SHA-256
`4bd43a9c7ca484471ea7d01253dc94f8fd927c3264d133a99ecfb062cfbe501c`.
The maintained released dependency pair does not expose both APIs.

The [diagnostic merge patch](merge-duplicate-link-diagnostics-kerml.patch)
builds on the source-location patch. It retains one diagnostic with the
resolver detail, feature name and authored range. The merge consumes
one matching Model unresolved record for each reported failure. Separate
violations such as reference cycles are preserved. The language-neutral
`intersect-load` regression checks both cycle and resolver failure details.

The 13-control staged replay matches the seven Pilot link-issue counts
and ranges, including both unresolved occurrences with the same spelling.
Native Rust and zero-import WASM projections are identical. The six syntax
rejections, the accepted control and all 94 library rows reproduce the
previous replay. The rebuilt pack SHA-256 is
`32a97c2905b8c0f5e0b2cf22925918499d3a57c400c2efc41dcf0f9ebe69f236`.
The projection SHA-256 is
`d6eaf5694adb200eb9b04a1d844256a39b6cc3c23b0513ca462c2bfad7d5c6cd`.

The [message patch](link-diagnostic-messages-kerml.patch) builds on the
source-location and diagnostic merge patches. The Pilot host formats its
missing-reference issue from the declared metamodel target and the original
source slice. The authored slice preserves quotes, Unicode, and whitespace
in qualified names. Resolution continues to use the converted spelling.

A fresh Pilot run and byte-identical native and zero-import WASM runs
matched nine linking issues by severity, code, message, and range across
eight of 15 controls. This includes the two repeated spellings and two
new controls for a quoted Unicode name and a qualified name containing
spaces. All six syntax rejections match in message and range, and all 94
library rows complete validation with zero diagnostics. Neither Rust
runtime attempted to call Java. The rebuilt pack SHA-256 is
`d76e23e2ab4dc96ec47cb33576367ffebd7dbc622d2c02cc3836c3c3b3e14a9d`
and the projection SHA-256 is
`77fa1ef8a4bc7a4275237f7ef41affe4effd08cbc7268649d6e8435a9091178a`.
[Link diagnostic observations](link-diagnostic-observations.json)

Model's link phase returns diagnostics without a model on failure. Pilot
completes validation and adds one issue for the unresolved part type.
Matching that behavior requires preserving unresolved references as
distinct from absent values.
The part-type rule checks that all declared types are classes. Dropping the
unresolved type from the list would make that check pass on an empty list.

The [failed-link Model patch](inspect-failed-link-model.patch) adds a
read-only callback after the resolution pass. The view exposes resolved
targets and the original positions of failed references before completion.
The builder still returns its link diagnostics. On the same staged Model
base, 21 native frozen-engine tests passed and the added regression passed
in a zero-import WASM probe. The regression covers two failed spellings
around one resolved target, an unassigned feature, and a successful load.
An independent Rcore probe found that a rule reading a failed target
reports a pending dependency in Fast, VM, and Shadow modes. The same rule
completes on an object with an empty reference list. The Pilot host still
needs a validation policy that handles failed references explicitly.

The [expanded failed-link controls](failed-link-validation-observations.json)
cover 23 inputs, including direct and inherited typing, a mix of a resolved
and failed type, a repeated failed type, a missing subsetting target, and
an untyped part. Fresh Pilot validation and identical native and zero-import
WASM projections match all 23 link diagnostics by severity, code, message,
and range. All 94 unchanged library resources validate without issues.
Pilot also reports 28 semantic issues across 21 controls. The inherited
case reports an issue on both the directly typed part and the part that
subsets it. The missing subsetting target produces only a link issue.
The untyped part completes validation without issues.

The [oracle proxy probe](pilot-reference-proxy-classes-java.patch) applies
after the oracle range patch. After validation, the unresolved
`FeatureTyping.type` values still have the declared class `Type` and
the missing `Subsetting.subsettedFeature` has the declared class `Feature`.
Both have proxy status and no container. The mixed control's resolved
target is a contained `PartDefinition`. These observations distinguish
the required type information from the graph of resolved model objects.
The host projection now records semantic validation completion separately
from whether the load returns a validated model. The expanded projection
SHA-256 is `8e9dd5c5c2d1913d0f4585895f03d1727c0b0c3c0a40e84b4f375312430158bb`.

The [declared proxy type patch](declared-link-proxy-validation-model.patch)
builds on the failed-link Model patch. It gives an opted-in validation
pass a temporary handle with the missing target's declared class. The
handle is visible through its reference slot and has no stored payload or
place in containment. Resolver errors and reads of the missing target's
own members still fail. Validation reuses the existing Rcore rules and
keeps a separate memo for the temporary view.

The staged Model integration suite passed all 225 tests. The new regression
checked type discrimination, optional and repeated reference slots,
resolved targets, and failed payload reads in Fast, VM, and Shadow modes.
It also passed in a standalone zero-import WASM probe.

The [staged host probe](probe-unresolved-validation-kerml.patch) used the
declared-type view on the same 23 controls. The pre-lint Model candidate
used an equivalent iterator to enumerate failed slots. Its rebuilt pack
reproduced the baseline link diagnostics and all 94 library rows.
Both runtimes reached another limit on all 22 failed-link inputs.
A validation binding fell back to the Rcore VM, where the `resource()`
operation is unsupported. This probe's validation call stops on the first
binding failure. The semantic issue gap remains open. The byte-identical
native and zero-import WASM projection SHA-256 is
`1710266339096cda3fd6e15433faef34063fb0ca498ad8ab820087c29366de24`.
The rebuilt pack SHA-256 is
`729487c7f8a99933a0e6b63f923649c8a497b2132918fcbc7f85b65ceadb104a`.

The [Rcore VM resource patch](rcore-vm-resource-model.patch) adds a narrow
URI read to the checked source-scope authority. The VM verifies the
borrowed object context and reads from the same indexed view as the direct
executor. The authority charges work for the lookup and the string copy.
The native Model integration suite passed all 225 tests. The focused
check also returned the exact Unicode URI in Fast, VM, and Shadow modes
in zero-import WASM.

The refreshed host replay passed the previous `resource()` failure.
It reproduced all 23 link diagnostics and 94 library rows on both
runtimes. Each of the 22 failed-link inputs then stopped at a VM read
that requires a stored reference identity. The new failure is
`Stored reference requires an element identity`. It occurs while
materializing a stored value as a model reference, before that value
can be admitted by the source-scope authority. The untyped control
completed validation. The rebuilt pack SHA-256 is
`ab450fb45b9f748868b860e1ec52cea6e1a7d387d35b986248b2cd5029931777`.
The byte-identical native and zero-import WASM projection SHA-256 is
`d802b037dd3b965b920fabb5789413d224871a6e7c94903ba2c9f8ec744ae522`.

The [independent binding patch](visit-partial-validation-bindings-model.patch)
visits the applicable Rcore bindings in object and declaration order and
reports each outcome. A failed binding leaves the other bindings eligible,
including later bindings on the same object. A VM error retains its source
span when available. The staged Model integration suite passed all 225
tests, and the regression for retaining later results passed in zero-import
WASM in all three execution modes.

The [independent-binding host probe](probe-independent-validation-bindings-kerml.patch)
matched 25 of Pilot's 28 semantic issues by severity, code, message, and
range. It preserved all 23 linking diagnostics and all 94 clean library
results. The unmatched issues are `validateConnectorRelatedFeatures` on
the connection and interface and `validateMetadataFeatureMetadataNotAbstract`
on the metadata usage. The probe recorded 83 incomplete binding reads
across the 22 failed-link inputs and did not mark those validations complete.

The VM spans locate the missing stored identities at `typedFeature` and
`subsettingFeature` in the KerML validators. Both are required reference
features supplied by the language's construction defaults, which have yet
to run when link failure is reported. Other failed bindings read pending
references, including the general type in the variation-specialization
rule. Native and zero-import WASM were byte-identical. The rebuilt pack
SHA-256 is `598ec0c1e2b051f910237455a05c5927d0f76294e65d5996b11327aae1f05461`.
The projection SHA-256 is
`d92102f87179315b0e3fd6078b0994e906bbaf0c9121081a64a13f8822e657d6`.

The [ownership defaults patch](partial-validation-ownership-defaults-model.patch)
lets partial validation read a containment inverse and selected authored
reference defaults through its temporary view. The [Pilot host probe](probe-partial-validation-ownership-defaults-kerml.patch)
selects the existing `typedFeature` and `subsettingFeature` bindings.
The Model regression checks that the view supplies the owner-derived
value, preserves an explicit target, and leaves the stored values intact.
All 226 native Model integration tests passed, and the focused regression
passed in zero-import WASM.

On the original 23 controls, the probe clears every missing-identity
failure and reduces incomplete binding reads from 83 to 49. It still
matches all 23 link issues and 25 of 28 semantic issues. A remaining VM
failure occurs when element distinguishability reads namespace roots and
exceeds its retained-model storage limit. The other incomplete bindings
depend on pending references. The previously missing two connector issues
and one metadata issue remain open.

Ten [extra connector and metadata controls](connector-metadata-validation-observations.json)
match all four link diagnostics and 11 of 17 semantic issues. Pilot reports
zero related features and connector ends even when a connector's explicit
type resolves to a connection definition that has no ends. For unresolved
and untyped metadata, the effective type list contains the abstract
library `MetadataItem` definition. The unresolved declared proxy's own
`isAbstract` value is false. The [extended oracle probe](pilot-reference-abstract-types-java.patch)
records these declared and effective reads.

The expanded 33-control native and zero-import WASM projections are
byte-identical and preserve all 94 clean library rows. The rebuilt pack
SHA-256 is `62d4a39fb9d556ba7fb8a0ee755d6e063f295b9ee610062b242abf0bd8bee6ce`.
The projection SHA-256 is
`7c25740084cf7b1b223a9e9757641b35b2ef4cb290c3adcc7ddd9599264cdb05`.

The [connector rule patch](validate-effective-connector-ends-kerml.patch)
validates effective ends whether the connector owns them or inherits them.
The [13 new controls](connector-end-validation-observations.json) include
direct and transitive inheritance, repeated endpoint names, unresolved
endpoints, abstract connectors, and inherited end declarations without
reference subsettings. The Pilot counts one related feature per referenced
end, including failed endpoint references and repeated targets.

The [scalar default patch](validate-scalar-construction-defaults-model.patch)
lets the temporary validation view read selected single-valued attribute
defaults through the same provider as normal completion. The
[host patch](probe-connector-end-default-kerml.patch) selects the authored
`isEnd` default. The regression verifies the ownership-derived value,
an explicit false override, and an unchanged stored graph. All 226
native Model integration tests and the focused zero-import WASM probe passed.

The combined staged replay matches all 31 link issues and 46 of 49
semantic issues across 46 controls by severity, code, message, and
range. It matches every oracle connector issue, including all 13 new
control files. The three remaining oracle-only issues report that
metadata needs a concrete type. The probe still records incomplete
bindings when rules read pending references or exceed VM storage limits.
The native and zero-import WASM projections are byte-identical and
preserve all 94 clean library rows. The rebuilt pack SHA-256 is
`e30e4d61fd1ef8ea23ad0c6564a663dd90a373a91df9088dbab0aad250d59220`.
The projection SHA-256 is
`79b341311d5372da7d2e6fc2b54c24a665d66ed965efafd39e64f0236403bada`.

The [unresolved-reference patch](observe-unresolved-reference-model.patch)
adds the Rcore predicate `isUnresolved`. The direct executor and the VM
read the handle's status from the same checked validation view.
The [metadata rule](validate-effective-metadata-types-kerml.patch) uses
this predicate when collecting types that can supply a metaclass or an
abstract flag. The declared typing remains available to the SysML
usage rule. The Model regression includes a resolved object with a
proxy-like identity and passed on native Rust and zero-import WASM.

The [14 metadata controls](metadata-type-validation-observations.json)
cover qualified and shadowed type names, metadata annotations, KerML's
concrete and unresolved metaclasses, and seven syntax rejections for
unsupported multiple typing or usage subsetting. The
[KerML metadata oracle probe](pilot-kerml-metadata-types-java.patch)
shows that KerML can retain the unresolved `Type` proxy alongside the
abstract library `Metaobject`. The metadata validator only needs known
values for its abstractness and metaclass checks.

The rebuilt 60-control replay matches all seven syntax rejections, 34
link diagnostics, and 55 semantic issues by message and range, including
severity and code where Pilot reports them. Native Rust and zero-import
WASM produced byte-identical results and preserved all 94 clean library
rows. Neither Rust runtime attempted to invoke Java. The partial
validation probe still records 78 internal binding failures across 32
inputs, including 42 pending-reference reads and 36 VM storage-limit
failures. The pack SHA-256 is
`a9035be23cefc598bef095fbc956942a6b20a2c3c632d7a27093f5cd2db9fb35`.
The projection SHA-256 is
`62b9cf15d5f5f367b8088a7b2146e7a69d774933b1dc6cc37b2a4f20948ea146`.

All 226 native Model integration tests passed. A separate unit-check
checkout needed the [test harness signature adjustment](materialization-candidate-test-registry-model.patch)
for a pre-existing materialization test in the staged stack. That
checkout passed 742 unit tests with 21 ignored.

#### Specialization validation

The [ten specialization controls](specialization-validation-observations.json)
cover variation restrictions, missing generals, subset uniqueness, and
redefinition featuring. When an unresolved subset target has the Pilot
metamodel's declared `Feature` type, its `isUnique` schema default still
participates in validation. An unresolved redefinition can also produce
both a link diagnostic and the package-level featuring diagnostic.

The [Model patch](proxy-scalar-schema-defaults-model.patch) follows the
unresolved-reference predicate patch. It lets the host select stored scalar
attributes whose schema defaults are visible to partial validation on an
unresolved target. Unselected reads remain pending and the published graph
keeps its unresolved link. The [KerML host patch](validate-specialization-references-kerml.patch)
follows the effective metadata patch. It selects the Pilot attributes,
reads the stored general for each relationship subtype, and stops recursive
usage traversal at unresolved generals. Model's native integration suite
passed all 226 tests, and the selected-default regression passed on
zero-import WASM.

The experimental 70-control replay preserves the previous 60 controls and
all 94 clean library rows. It matches seven syntax diagnostics and all 39
link diagnostics, including ranges. It matches 58 of Pilot's 60 semantic
issues and emits one additional issue. The three semantic differences are
reproducible from the specialization observations above.

| Control | Open difference |
| --- | --- |
| `NonuniqueMissingSubset.sysml` | Intersect omits `validateSubsettingUniquenessConformance` when the subset target is unresolved. The selected schema default works in isolation, while the host replay still records a pending read. |
| `UnresolvedRedefinition.sysml` | Intersect omits `validateRedefinitionFeaturingTypes`. The host reports a missing model identity when it reads the stored `redefiningFeature`. |
| `UsageMissingGeneral.sysml` | Intersect emits `validateUsageVariationIsAbstract` in addition to the matching link diagnostic. Pilot reports the link diagnostic alone. |

The experimental replay records 53 internal failures across 37 inputs.
There are 38 VM retained-model storage failures, six pending reads, and
nine stored-reference reads without a model identity. Both experimental
projections are byte-identical. The guarded runtimes made no Java calls and the WASM
runner confirmed zero imports. The experimental pack SHA-256 is
`ad431bb13f3095fab8cdd232a26b894b58e49a7613435bd91d1dbaa030927e36`.
The projection SHA-256 is
`11c55cecace90cfb0fbbda053488333a67d41101d3ed14ddedac1873b158579e`.

The [follow-up host patch](complete-partial-specialization-defaults-kerml.patch)
applies after the specialization patch. It resolves the `Feature` class
by its pinned schema declaration and makes the existing construction
defaults for `subclassifier`, `redefiningFeature`, and `isAbstract`
available to partial validation. This closes all three diagnostic
differences above. The 70-control replay matches all seven syntax
diagnostics, 39 link diagnostics, and 60 semantic issues by message and
range, including severity and code where Pilot reports them. All 94
library resources complete with zero issues. The projections are
byte-identical on native Rust and zero-import WASM, with Java guarded in
both runs. All 41 remaining internal failures across 37 inputs report
the VM retained-model storage limit at the namespace root query in
`kerml-name-resolution.rcore`.

The updated pack SHA-256 is
`5c65d7101c3a9344d5afe752184f8b6d2cd82875cc2a652cf5eadbecf64b0b2e`.
The projection SHA-256 is
`2d27b4eb6f9b06e426719f63f5e824f9661149735b8631c09dbe057aab4065e9`.

#### Inherited names with unresolved generals

The [six inherited-name controls](inheritance-validation-observations.json)
exercise a missing general alone, a resolved general on either side of a
missing general, private inherited members, and a collision contributed by
two resolved generals. Pilot still reports inherited-name conflicts from
the resolved generals. Its private-member control reports only the link
diagnostic.

The instrumented 76-control baseline found 50 failures. Each direct
execution failed while requesting the source resource of an unresolved
target. The VM fallback then exhausted its retained-model budget at the
namespace root query. The baseline omitted three inherited-name warnings
in the mixed resolved and unresolved controls. The
[staged inheritance patch](traverse-resolved-inheritance-kerml.patch)
limits inherited-member traversal to resolved generals. Authored
specialization links and their diagnostics still use the declared targets.

The staged replay completes all 69 syntax-accepted inputs and all 94
library resources with zero internal failures. It recovers the three
omitted warnings and matches all seven syntax diagnostics, 44 link
diagnostics, and 64 semantic issues by message, severity, and code where
reported. All syntax and link ranges match. Of the 64 semantic ranges,
61 match. `InheritedNameResolved.sysml`, `InheritedNameMixedFirst.sysml`,
and `InheritedNameMixedLast.sysml` still report the range of the entire
declaration. Pilot reports the assigned `declaredName` token range. The
warning on the type with two resolved generals matches the type's full range.

Native Rust and zero-import WASM produced byte-identical projections with
Java guarded in both runs. The pack SHA-256 is
`7139dffa7a2e4110fc7a7928a2818c488a0e2ff803ace6b8a96994d7379490b0`.
The projection SHA-256 is
`616bc854c9df29c41f606a37c386187f0048338613831860037f3b3189bb215f`.

#### Authored assignment ranges

Text's opt-in compact parser API returns authored byte ranges for selected
scalar token and retained datatype-rule assignments. It reuses the matched
token or datatype span and discards observations when the parser rolls back
the corresponding write. The [host patch](locate-validation-name-assignments-kerml.patch)
applies after the inheritance patch. It asks for the name assignments and
uses the resulting spans for the namespace distinguishability warnings.
Warnings attached to a type as a whole retain that type's span.
An independent machine grammar verifies direct terminal ranges and a
multi-token datatype range containing a comment and supplementary Unicode.
The same assertions passed on native Rust and zero-import WASM.

The strict 76-control comparison matches seven syntax rejections, 44 link
diagnostics, and 64 semantic issues, including all ranges. All 69
syntax-accepted inputs complete validation, and the 94 library resources
complete with zero diagnostics. Native Rust and zero-import WASM produce
byte-identical projections. Both runs used the Java guard. The pack SHA-256 is
`dca979f6fca2e0a4fcc09a2a863559b86ffc4f1fe3af60ab41a9cd57de885d16`.
The projection SHA-256 is
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.

To reproduce the comparison, write each observation's `text` to its
`file` in the control directory and replay the Java oracle and both host
targets as above. Apply the [oracle range patch](pilot-reference-ranges-java.patch)
to the staged copy of `tools/pilot-oracle/PilotReferenceOracle.java` before
compiling the comparison harness. It records Pilot's syntax positions and
validation offsets in UTF-16 units. Run the comparator with
`--validation-controls` and the
full library validation JSONL. Omit `--require-pack-match` when inspecting
the known differences. When the Pilot JSONL includes a `syntax` array
for each control, pass the original control directory to also check source
ranges. Include the two new sources from the link diagnostic observations
in the control directory. The comparator checks link and semantic ranges
when the Pilot observations include issue offsets and lengths. It preserves the
input bytes and translates Pilot's UTF-16 coordinates at Unicode character
boundaries.

```sh
python -B fixtures/native-pilot/v1/compare_construction.py --validation \
  --validation-controls --control-sources "$CONTROLS" \
  --pack-library pilot-library-validated.jsonl \
  pilot-controls-with-syntax.jsonl native-controls.json wasm-controls.json
```

Run the parser-only range probe with the same Pilot JAR and compiled
`PilotOracle`. It produces JSONL and needs only the controls directory.
[Range probe](PilotSyntaxRanges.java)

```sh
"$PILOT_JDK/bin/javac" -cp "$PILOT_CLASSES:$PILOT_JAR" -d "$PILOT_CLASSES" \
  fixtures/native-pilot/v1/PilotSyntaxRanges.java
"$PILOT_JDK/bin/java" -cp "$PILOT_CLASSES:$PILOT_JAR" PilotSyntaxRanges "$CONTROLS"
```

Upstream license: EPL-2.0, reproduced byte-for-byte in `UPSTREAM-LICENSE`.
