# Feature set state after parsing

The pinned Xtext 2.38.0 generator executed [13 cases](observations.json)
against an independent [imported metamodel](set-state.ecore). The projection
records each object's effective feature values and the features reported as set
by EMF. Native Rust and WASM compare those states through Model's schema-aware
query in both transactional evaluation and document analysis.

Omitting an unsettable feature leaves its state unset even when it has a
nonempty default. Assigning that same value marks the feature set. The ordinary
feature with the same default still reports unset when assigned its default.
The cases cover inherited string attributes, Boolean and enum defaults, empty
and populated lists, repeated assignments to a unique attribute list,
containment, and resolved references.

Repeated references to the same target in a unique list are covered by the
[imported-assignment validation controls](../imported-assignment-v66/validation-addendum-v2/record.json).
Xtext and Intersect can represent the same resolved occurrences in the
observed graph. Intersect reports a uniqueness error before publication.

The [nullable assignment observations](nullable-observations.json) record 43
inputs across direct, repeated, delegated, and fragment assignments.
The shared native and WASM check covers 30 inputs, including explicit null
writes to `EString` and `EIntegerObject` scalars and their retained set state.
The [primitive observations](nullable-primitive-observations.json) cover
11 inputs. An empty `EInt` produces a zero-width conversion diagnostic
and preserves any earlier assignment. Using the same rule as Boolean
presence succeeds even when it matches empty input.

The remaining 13 inputs require Model to admit null members in lists of
nullable built-in attributes. For `root R state tags {}`, Xtext writes null
to `state` and appends one null to `tags`. Text consults Model's validator
before appending and checks the retained list for duplicates. With the
release-pinned Model revision, Text still leaves `tags` empty in this case.
An isolated source pairing with the Model validator change matched all 43
inputs on native Rust and WASM, including a repeated null in a unique list.
Run the native and WASM pairing with
`python -B fixtures/xtext/opaque-datatype-text/verify_paired.py --case nullable-assignments --model ../intersect-model`.
Run the replay for any observations file by passing its path.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/feature-set-state/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```
