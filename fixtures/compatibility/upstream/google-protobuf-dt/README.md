# Google protobuf-dt grammar conformance

[Protobuf.xtext](Protobuf.xtext) is byte-identical to the Google protobuf-dt
grammar at commit [b41acf14](https://github.com/google/protobuf-dt/blob/b41acf14172723a182cc92a7d078859abeb89b7c/com.google.eclipse.protobuf/src/com/google/eclipse/protobuf/Protobuf.xtext).
Its Git blob is `2b99ea7cddb981dad0fcbbda2f0f842fc4212804`.
The upstream [Eclipse Public License 1.0](LICENSE.html) is retained.

The [observations](observations.json) record grammar validation, generation,
and 227 parses under Xtext 2.38.0's default generated runtime. A total of 118
inputs produce a root with no syntax errors. The corpus includes reserved
words used as names, concatenated string chunks, map fields, signed numeric
literals, RPC stream markers, and error recovery. The model projection
captures constructed containment and scalar values. It also covers a clean
rootless parse. The application-specific converter and linker are outside
these observations.

The `FieldOption` choice calls a rule whose first element is a guarded
`default` keyword. That keyword can also begin the general option rule.
Xtext selects the guarded option for both `default = "a"` and the malformed
`default "a"`. A leading dot or caret selects the general option.
Intersect now qualifies the `FieldOption` choice by checking the shared
recursive `Value` tail. The [leading predicate controls](../../../xtext/parser-lookahead/README.md#predicates-on-called-rules)
exercise that decision on native Rust and zero-import WASM.

Intersect now passes grammar admission for the `GroupElement` choice.
The proof checks the alternatives through their common return, where they
share the remaining caller syntax. The ten group and message controls show how the full
predicate and its fallback divide shared inputs. Xtext parses
`option foo = 2;` as an option and
`option foo = 2 [deprecated = true];` as a field. The corpus also
records custom options, missing values, and recovery followed by a field.

Intersect now passes the optional modifier decision in `MessageField`.
The ten modifier cases capture how Xtext uses the same keyword as a modifier
or as a type name. For example,
`optional foo = 1;` leaves the modifier unspecified, while
`optional optional foo = 1;` sets the modifier to `optional`.

Intersect admits the unchanged grammar on native Rust and zero-import WASM
with Text's maintained Model revision and its installed Ecore datatype
library. At `TypeLink`, a guarded scalar type,
a qualified name, and a map type can share keywords. Xtext selects the scalar
arm for `string` even in `string.message`, while `.string` selects a qualified
type. The keyword
`map` can begin a type name, a qualified name, or a nested map declaration.

For the guarded optional RPC modifiers, Intersect checks both paths through
the closing delimiter when the keyword can also open the required type. A
lone `stream` supplies the type with the modifier unset. The replay also
checks repeated `stream`, a leading dot in the type, and an escaped keyword.

When the optional `MessageField` modifier cannot match and its guarded exit
rejects `TypeLink`, recovery starts at the opening `map`. With a valid
modifier, recovery can instead start inside the map. The replay covers both
paths with missing key and value types and a missing closing delimiter. The
guard also retains the caller tokens that distinguish a short type name from
a longer type. In `map ; string after = 2;`, both runtimes discard the
incomplete field and keep the following valid field.

The extension cases also exercise `IndexedElement`, whose full predicate
can reach the field-option choice. Completion reuses the compiler's
first-token partition for that nested choice, including the precedence of
the guarded `default` arm. The added inputs cover top-level and nested
extensions, groups inside `oneof`, complex option values with nested lists,
stream declarations, and recovery that preserves following declarations.

Native Rust and WASM produce identical results for all 227 inputs. All 227
match Java's parse verdict, normalized model, and UTF-16 diagnostic ranges.
The comparison reopens saved packages and preserves unresolved references
as unresolved.

The 56 guarded declaration inputs compare exact syntax messages and ranges,
successful constructions, and recovered models. Five previously exhausted
the default workbench grant. Per-resource reuse of successful completion
proofs lets all 56 run under that grant. The controls cover field and option
names that share keywords, nested groups in extensions and `oneof`, and
recovery into following fields and declarations.

The 63 numeric controls cover signed 64-bit bounds, rejected hexadecimal
conversion with the generated default converter, incomplete exponents,
floating-point overflow and underflow, and recovery into a following
declaration. Both projections compare the raw IEEE bits of floating-point
values, including infinities and signed zero. The recorded syntax ranges
include failures following supplementary characters.

The default resource-scope replay covers all nine cross-reference rules in the
grammar. It compares 97 resource sets and 122 references.
The type controls compare 37 resolved targets and 17 unresolved spans across
[field and map types](complex-type.resource-links.json),
[RPC and stream message types](message-type.resource-links.json), and
[extension targets](extension-type.resource-links.json).
The [option source controls](option-source.resource-links.json) compare 18
references to fields and groups. The [literal controls](literal-link.resource-links.json)
compare 13 references from option values to enum literals. The aggregate value
controls compare 19 references through [normal fields](normal-field.resource-links.json)
and [extension fields](extension-field.resource-links.json). The custom option
path controls compare 18 references through [message fields](message-option-field.resource-links.json)
and [extension fields](extension-option-field.resource-links.json). The controls cover
nested names, local shadowing, competing visible resources, distinct reference
target types, escaped keywords, and UTF-16 spans after a supplementary
character. The shared Rust and WASM test reopens the
saved executable package and applies Intersect's generic `XtextResourceScope`.
The Java oracle uses the generated default scoping services.

Replay the Java observations from the Text root:

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/compatibility/upstream/google-protobuf-dt/observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir /path/to/new-replay
```

Use each `*.resource-links.json` in `--observations` with a fresh work directory
to replay the corresponding type references in Java.

Run the native and WASM comparison from the same directory using the
maintained Model pin and installed Ecore datatypes.

```sh
python -B fixtures/compatibility/upstream/openhab-models/verify_paired.py \
  --protobuf-only
```

To compare a host bundle that explicitly includes the Ecore source, pass
`--explicit-ecore-source`. The maintained Model pin reports an admission
mismatch in this mode. A Model checkout with the
[canonical Ecore admission patch](../openhab-models/canonical-ecore-model.patch)
admits the explicit bundle and matches all 227 model cases on both targets.
Stage that exact change from Text's locked Model revision with
`stage_model_candidate.py --canonical-ecore`, then pass the staged checkout
with `--model`. Package reload retains the source and checks its digest.
