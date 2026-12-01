# Catalog: a non-KerML language through the frozen text path

A small Domainmodel-style language (packages with dotted names, `import a.b.*`
and `import a.b.C`, entities with `extends`, typed features) written for this
repository. It is not an upstream example. It checks that the frozen text path
works for an ordinary Xtext grammar and Ecore metamodel with no
language-specific Rust:

- `catalog.ecore` and `catalog.xtext` are the whole language definition; the
  grammar's parent is Xtext's unmodified common terminals.
- `catalog-scoping.rcore` is Xtext's default scoping
  (`ImportedNamespaceAwareLocalScopeProvider` over `DefaultGlobalScopeProvider`)
  for this metamodel, written in Rcore: relative to each enclosing package,
  then through the resource's imports, then fully qualified.
- `types.catalog` and `shop.catalog` exercise each scoping case.

`crates/intersect-text/tests/frozen_text_catalog.rs` prepares the language
with the ordinary compiler, parses both files into `FrozenStore` with
`OpenDraftCapability` and `GrammarPolicy`, links with the compiled Rcore
scopes, validates, and checks every reference against its expected target.

The scoping is written against this metamodel (its `name` attribute and
containment). Rcore has no reflective access to an arbitrary class's name
feature, so each language states its own version of these rules.

## Java Xtext conformance

Xtext 2.38.0 admits the unchanged grammar with the imported Catalog metamodel.
The [12 model cases](Catalog.observations.json) compare syntax verdicts,
diagnostics, and constructed or recovered models after reopening a saved Text
package. They cover the empty root action, escaped identifiers, comments in
dotted names, wildcard imports, and recovery from incomplete declarations.

The [feature type cases](Catalog.feature-links.json) and
[supertype cases](Catalog.supertype-links.json) compare 12 resource sets using
the generated Xtext defaults and Intersect's `XtextResourceScope`. The two
original Catalog models resolve all nine references to the same objects.
Additional cases check explicit imports, wildcard imports, enclosing scopes,
qualified names, local shadowing, and unresolved references. An embedded
comment in a qualified reference produces an unresolved-reference diagnostic
on both runtimes. Each diagnostic is compared in UTF-16 coordinates.

Replay the Java observations from the Text root:

```sh
for suite in observations feature-links supertype-links; do
  python -B fixtures/xtext/datatype-fragments/verify.py \
    --observations "fixtures/frozen-text-catalog/Catalog.$suite.json" \
    --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" \
    --work-dir "$(mktemp -d)/replay"
done
```

The shared `catalog_matches_xtext_models_and_reference_targets` test runs
the same observations on native Rust and zero-import WASM with Text's
maintained Model pin.
