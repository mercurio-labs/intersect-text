# SmallJava conformance

The [observations](SmallJava.observations.json) embed Lorenzo Bettini's
unchanged SmallJava grammar. The source has Git blob identity
`a3b29b2cbb85f9b5d7164ff7ae9a57b20bbe0cc6`. The upstream repository
distributes it under the [Eclipse Public License 1.0](LICENSE).
[Pinned upstream source](https://github.com/LorenzoBettini/packtpub-xtext-book-2nd-examples/blob/a5988e2f0fe459bc1745b57cfafdf35edd8add63/org.example.smalljava.parent/org.example.smalljava/src/org/example/smalljava/SmallJava.xtext)

The Java Xtext 2.38.0 generator admits the grammar. The shared comparison
checks 14 input verdicts, constructed and recovered model graphs, syntax
diagnostics and token leaves. Cases cover inferred wildcard fragments, the
first enum literal as a default, escaped identifiers, right-associative
assignment, the dangling-else predicate and a rootless empty program.

The native and WASM harness explicitly install Intersect's
`XtextResourceScope` to compare Java's default resource lookup. The corpus
checks a superclass referenced by its qualified name and references to
two same-named parameters in different methods. The scope resolves each
reference relative to its enclosing declarations.

The [cross-file observations](SmallJava.resource-links.json) compare 12
resource sets. They check superclass target identity for explicit and
wildcard imports, qualified references, overlapping imports, local
declarations and host-supplied container visibility and order. They also
compare unresolved-reference spans in UTF-16, including a qualified
reference with an embedded comment after a supplementary character.

Both sets replayed on native Rust and zero-import WASM with the 27-patch
Model candidate and JVM invocation guarded. A fresh Xtext 2.38.0 run
reproduced all 26 Java observations.

Run the verifier with either observation file.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/compatibility/upstream/bettini-smalljava/SmallJava.observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven/repository --work-dir /path/to/new-replay
```
