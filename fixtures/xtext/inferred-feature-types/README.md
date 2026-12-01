# Generated reference types and feature lifting

The [Xtext 2.38.0 observations](observations.json) cover 29 executable grammars,
four refusals, and 77 model inputs. Separate assignments to one
generated reference can infer a common supertype. Unrelated classes infer
`EObject`. The emitted Ecore comparison checks reference type, containment,
multiplicity, and uniqueness. The model cases cover ordered list writes, scalar
containment replacement, recovery, and links through the widened feature.

The multiple-inheritance cases use both grouped alternatives and separate
assignments. When two targets have incomparable common supertypes, inference
selects the closest common ancestor that is comparable with every candidate.
If none qualifies, it uses `EObject`. More than two alternatives are
combined in authored order, which can retain a different feature type for
two grammars with the same alternatives in a different order.

The feature-lifting cases compare the declaring class and order of each
feature. A lift starts at the deepest classes, keeps the order from the
first subtype, and appends new fields after the parent's own declarations.
Only a parent that is the subtypes' inferred common type receives the fields.
In a diamond, shared fields can stay on the concrete classes. The overlapping
inheritance control produces two inherited declarations with the same name
and fails Java compilation. Intersect reports the collision during admission.

Superclass and subclass assignments with compatible feature configurations
share a single generated reference whose target covers both assignments.
Sibling fields can lift when the other subtypes accept the first subtype's
target. A wider sibling declaration can then widen the lifted feature.
The cases compare containment and ordinary links, including a declaration
chain and reversed child declaration order.

The [generated scalar cases](../nominal-assignment/generated-feature-observations.json)
compare separate assignments whose declared datatypes share an exact portable
codec. The first assignment supplies the feature's datatype identity. The
inherited and lifted cases check which declaration survives, along with
converted values and diagnostic ranges. The controls also cover refusal of a
primitive and boxed pair and of distinct declarations inside one grouped
assignment.

The [sealed parent cases](sealed-feature-observations.json) compare child
grammars that write narrower reference types through existing parent
declarations. They check the parent's exact feature, the child's own feature
inventory, containment, linked targets, and diagnostic ranges. The `EObject`
cases exercise the parent directly and through child grammars that reuse the
feature, assign the original type, or leave it unset. A separate child that
assigns a narrower type is refused at the authored assignment span, as in Xtext.

The [EObject rule cases](eobject-rule-observations.json) exercise both authored
and generated metamodels with `EObject` containment and reference features.
They compare explicit `EObject` rule returns, inferred alternatives, narrower
assignments to imported classes, and resource linking against the declared
model feature's reference type.
The authored cases also run through ordinary NativeV82 compilation with an
empty runtime type selection and replay the resulting package from its sources.

The [EObject entry cases](eobject-entry-observations.json) select an authored
model when the entry declares `EObject` and produces concrete values by
dispatch, a typed action, or an inherited rule. The comparisons include
recovery when the entry fails to match. A standalone literal rule also
replays without an authored metamodel and consumes valid input without
creating an object. A standalone action constructs the pinned Ecore
`EObject`, including during syntax recovery.
The three authored entries and the
[parameterized dispatch control](eobject-parameter-entry-observations.json)
also use ordinary preparation. The host retains the types returned by
`ordinary::resolve_materialized_types` in its recipe. The shared controls
compare the resulting selection with executable compilation and exercise
all 14 inputs through fresh and cache-restored drafts.

The [entry instantiation cases](entry-instantiation-observations.json)
compare warnings at the authored entry name for literal and datatype
consumption, optional assignments and calls, mixed alternatives, and inherited
entries.

The [non-entry instantiation cases](rule-instantiation-observations.json)
compare warning codes, messages and name spans in eight generated grammars.
They cover mixed object alternatives, optional assignments and action groups,
required assignments, imported return names, and datatype rules. They also
compare syntax diagnostics and constructed models for 17 inputs after
reopening the retained package.

The [instantiation type cases](instantiation-type-observations.json)
compare eight warnings and 15 model inputs. They cover generated and imported
type aliases, escaped type names, inherited rules, unused rules, and a
guarded rule called with a Boolean argument. The last case checks that
parameter lowering retains the authored rule name span in the warning.

The [shadowed instantiation cases](shadowed-instantiation-observations.json)
cover replaced entry and non-entry rules, an explicit call to an ancestor
rule, and a datatype override. They compare three warnings at the original
parent rule names and eight model inputs.

Assignments with conflicting cardinality, containment, or scalar types remain
invalid. Each refusal records the source span of the conflicting assignment.
Native Rust and WASM execute the same authored grammars and compare the
materialized schema and model projections.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/inferred-feature-types/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven \
  --work-dir /path/to/new-replay
```
