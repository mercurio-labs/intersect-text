# Unassigned calls and object forwarding

Xtext 2.38.0 admits unassigned terminal and datatype parser calls in object
rules. The controls check that ignored numbers and strings consume syntax
without triggering value conversion. They also cover calls after simple
actions, syntax surrounding a forwarded object, forwarding a nullable object
rule, and syntax that completes without producing an object.

Native Rust and WASM compare accepted models, token leaves where the Java
resource root covers the entry, and diagnostic ranges and models after recovery.
The Java harness counts a clean parse without a model root separately from
a successful parse that produces an object.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/unassigned-calls/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```
