# Named entries for retained rules

`audit.Child` calls the retained `super::Pick` from its root and overrides
`Pick`. Java Xtext 2.38.0 generates both named entries. NativeV82 exposes
`Pick` from the child and `audit::Base::Pick` from the parent. These names
select the exact authored declarations in the named-entry and document APIs.
The generated Java method names appear only in the comparison fixture.

`RetainedOnlyBase.xtext` removes the ordinary call into the effective `Pick`.
The regenerated child exposes `Root` and `audit::Base::Pick` in the equivalent
Intersect catalog.

The [qualified specialization cases](qualified-specializations.json) exercise
calls through both `super::Pick` and `audit::Base::Pick` from a guarded branch
outside the default call graph. The oracle compares the emitted catalogs and
the retained datatype return. The controls include an impossible guard and a
parameterized ancestor called with the all-false argument context.

The [cross-reference specialization cases](implicit-reference-specializations.json)
exercise a datatype parser rule named `ID` that is used only as a reference
spelling in a guarded branch outside the default call graph. The implicit and
explicit spellings expose the same entry and return the same datatype text.
The impossible guard keeps that entry unavailable.

The replay regenerates both unchanged grammars and compares entry values and
diagnostic spans with the pinned Java parser. The native and WASM controls
also check the declaration source and strict rejection without a partial model.

```sh
python -B fixtures/xtext/named-retained-entries/verify.py \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```
