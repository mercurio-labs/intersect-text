# Xtext grammar over a generic Ecore model

The grammar imports the original [Ecore model](imported.ecore). Its start
rule constructs a `Root` with a `Box<Named>` containment. The grammar's
`Box` type reference names the Ecore declaration. The runtime model retains
the selected concrete application.

The pinned [Java Xtext 2.38.0 producer](../full-generated-lexical/produce.py)
generated and compiled [the unchanged grammar](GenericClosure.xtext).
Both Java and Intersect accept `root box example` and `root box ^root`,
constructing the same three objects and two containment edges. Both reject
`root box`. Java retains a partial graph for that input.

The native/WASM regression covers ordinary compilation with explicitly
materialized types. A local Model/Text source pairing also verified that
discovering the target types from `Root` gives the same executable result.

[GenericInference](GenericInference.xtext) inherits those parser rules and
generates a `Document` containing the imported `Root`. Inference selects the
concrete `Box<Named>` from the imported reference. Java, native Rust and WASM
agree on both complete inputs and reject the incomplete `document root box`
input. The comparison covers the four objects and three containment edges
for accepted input.

A local control added an Ecore datatype `Iterable<Element>` with instance
class `java.lang.Iterable` and a `Root.describe()` operation returning
`Iterable<Named>`. No structural feature used that datatype. The unchanged
grammar pair gave the same three parse decisions and the same two accepted
graphs in generated Java, native Rust, and WASM. The paired Model and Text
sources retained the exact operation signature without a codec. Using
that datatype for runtime values still requires a codec. Java retained a
partial graph for the rejected input.

A second local control extended that Ecore model with an optional transient
`Root.handle` attribute backed by a nonserializable `java.lang.Runnable`
datatype. The unchanged grammar pair gave the same three parse decisions and
both accepted graphs in Java, native Rust, and WASM, with `handle` null on each
constructed root. The Intersect probes also checked that model validation
rejects an unqualified present value for that field.

A third local control set `resolveProxies="false"` on both containment
references, included operation return types `Iterable<Named>` and
`Iterable<Root>`, and used implicit model return types with two unaliased
metamodel imports. Generated Java, native Rust, and WASM gave the same three
parse decisions and both accepted four-object graphs. Intersect retained
both datatype applications in the operation signatures.
