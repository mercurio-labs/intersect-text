# Assignments to imported derived features

`observations.json` records Eclipse Xtext 2.38.0 grammar generation and runtime
results against independently generated EMF providers for the retained Ecore
models. The fixture uses the same generator, Ecore runtime and parser adapter as
the [datatype fragments fixture](../datatype-fragments/README.md).

```sh
python3 -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/derived-storage/observations.json \
  --work-dir /tmp/derived-storage-oracle \
  --jdk /path/to/jdk --maven-cache /path/to/maven
```

Xtext assigns changeable, non-volatile derived features in the generated
providers. The 15 inputs record defaults, transient attributes, presence
assignments, nonunique list appends, containment, cross-reference resolution and
left-associative assigned actions. The fixture also records the grammar
generation refusal for a derived feature with `changeable="false"`.

The five Rcore models declare writable backing projections in portable source.
The shared native and WASM checks run the original grammar against those models
and compare the logical values and feature set state on successful links. Text
invokes the selected computed setter after resolving a reference, preserving
authored order, nonunique duplicates, and the last scalar assignment. For
unresolved computed references, the checks compare source spans and the
successfully resolved portion of the graph. Java retains an unresolved proxy in
the feature. The Text setting API receives a resolved target identity, so its
backing slot has no proxy entry for a failed lookup. `StoredEvaluation` retains
the failed occurrence with its source span, set or append operation, and
authored list position for appends.
Document snapshots also record those operations before linking. They retain
superseded scalar occurrences as inactive and number active appends in authored
order.

For a separate control, pass `--observations` the path to
`unique-observations.json`. In that grammar the generated Xtext provider
retains duplicate targets after resolving two distinct occurrences in a unique
reference list. The portable computed setter rejects the second occurrence
because it applies uniqueness to resolved target identities.

Standalone compilation from the imported Ecore metadata still lacks a storage
contract for these writable derived features. The Rcore stored projection cannot
back derived containment. An explicit test provider writes to the real
containment slots in `DerivedChildren.rcore` and `DerivedAction.rcore`. The
native and WASM checks compare the parser's returned root, the complete ordered
tree, and feature set state for all four containment and assigned-action inputs.

Draft linkers can opt into
`parse_runtime_into_with_deferred_settings` and apply resolved occurrences
through checked settings. The shared tests exercise that handoff with the
repeated scalar and list cases. The proxy-scanning frozen loader still uses the
original construction-only entry point and rejects any computed occurrence
returned by its parser callback. A frozen integration needs to schedule computed
settings alongside stored-proxy resolution before implicit completion.

The Ecore `derived`, `transient`, and `volatile` flags describe separate
properties. In additional isolated controls the plain EMF generator produced
throwing accessors for volatile features, including one with `derived="false"`.
That behavior came from the generated provider. The portable checks execute
Rcore and Rust on both targets without a Java runtime.
