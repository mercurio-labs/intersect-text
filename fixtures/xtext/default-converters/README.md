# Pinned default STRING converter evidence

The authored 16-case matrix invokes Xtext 2.38.0 STRINGValueConverter.toValue
with a null node. Ten cases produce exact UTF-16 units; six report converter
errors. Cases cover both quote styles, empty strings, standard escapes, Unicode
escapes and pairs, an isolated surrogate, unknown/octal/malformed escapes and
unclosed strings. This is converter evidence, not generated lexer/model proof.

`provenance.json` pins all executable JARs, cases, adapters and observations.
`source-review.json` pins the EPL-2.0 source JAR and reviewed member hashes.
DefaultTerminalConverters binds STRING and
org.eclipse.xtext.common.Terminals.STRING. This binding observation is source
review, separate from the executed converter observations. No upstream Java
implementation is copied; adapters are Intersect-authored and verification-only.

The initial command-line transport changed a supplementary Unicode character
to question marks on this Windows/JDK combination. That result was discarded.
The harness now writes exact UTF-16 units in ASCII to an isolated artifact file
and asserts every returned literal equals its source case before recording or
replay. Both final recording and a separate non-recording replay passed.

Replay using `string_oracle.py --jdk <jdk> --artifact-dir <isolated-output>`.
Java is not needed for production, normal builds or the native/WASM controls.

## Current native comparison: deliberately failing semantics

`pinned_string_converter_observations_expose_native_v51_gap` in
xtext_terminal_parents.rs consumes these observations. Ordinary/materialized
compilation and exact package replay retain source/model values and identity.
The seven terminal-parent groups pass natively and in real WASM, but this group
asserts current disagreements rather than awarding converter compatibility:

- Direct STRING retains quotes/escapes instead of the ten observed values.
- Four closed invalid-escape cases are lexically recognized without the
  converter errors observed upstream.
- Two unclosed cases already fail lexical recognition.
- The isolated-surrogate value is accepted by the upstream converter. Current
  runtime EString uses scalar Rust/JSON strings, so full value parity needs a
  shared representation decision; replacing the surrogate is not acceptable.

A `Text returns ecore::EString: STRING;` wrapper is deliberately tested beside
direct STRING. Datatype-parser accumulation preserves raw source spelling and
must not eagerly apply the child terminal converter. Existing independent
datatype-contract observations and assertions remain unchanged.

Next implementation should reuse the existing UTF-16 syntax string decoding
authority and add default converter selection in the language package's shared
text execution path. Preserve old-profile disagreement controls and distinguish
lossless decoding, model value support, converter errors and datatype raw text.
The shared-runtime lane has been asked about UTF-16 EString representation;
no core/schema behavior was changed by this evidence increment. X06 remains open.

## NativeV52: standard quoted STRING execution

V52 adds default conversion for STRING and explicitly selected
org.eclipse.xtext.common.Terminals.STRING calls. The language-package text
machine selects this policy; decoding delegates to the syntax importer's existing
UTF-16 implementation through `grammar::syntax::decode_string_literal`.
The latter requires exactly one complete quoted literal and preserves isolated
UTF-16 units. There is no second escape decoder or production Java dependency.

The shared native/WASM control compares all 16 oracle rows: ten decoded UTF-16
values match exactly and six invalid literals reject. At model execution, nine
representable values match; the isolated surrogate receives an explicit
unsupported model-representation diagnostic, with no replacement or publication
of partial model state. The shared-runtime lane confirmed that its current
batches do not change EString representation. Full lossless model parity needs
one design across scalars, core, semantic execution and wire adapters.

Both normal and explicit ancestor STRING calls execute through ordinary and
materialized packages. Exact source/package replay, model identity/spans,
rejection rollback, execution limits and recovery are checked. Datatype Text
still accumulates raw spelling; the same quoted terminal renamed QUOTED also
remains raw because its name has no default STRING converter binding. The
V50/V51 disagreement assertions remain unchanged. Existing composed Library and
KerML example assertions also run under V52.

Scope remains standard quoted STRING literals, not all custom rules named
STRING, arbitrary converter services, ID conversion, upstream partial-value
recovery, serializer behavior or full X06. No model value representation or
live browser deployment changes are included.

## Generated model evidence

The [generated assignment observations](assigned-surrogate-observations.json)
record Xtext 2.38.0 accepting and storing both an isolated high surrogate
and a string containing separated high and low surrogates. They also cover
an omitted assignment and a valid surrogate pair. The replay preserves the
isolated units in observation arrays. With the local Model and Text sources
paired, NativeV82 stores isolated units in the Model's checked
`utf16_string` wire representation. Ordinary strings and valid surrogate
pairs still use JSON strings. Text's locked Model revision uses the earlier
scalar-only representation.

The [imported alias cases](../nonserializable-scalars/assigned-surrogate-alias-observations.json)
compare serializable and non-serializable destinations and preserve the
converted value during malformed-escape recovery. The shared native and
WASM replay compares ten inputs across the two grammars.

The [split source observations](../nonserializable-scalars/split-estring-observations.json)
add thirteen cases across four grammars. They cover a terminal that consumes
part of a supplementary character, direct and nested datatype rules, and a
terminal whose matched units include ordinary text. The same paired replay
compares each stored value, including the imported alias declarations.

The [split wildcard case](../feature-set-state/split-wildcard-observations.json)
adds a token with a consumed high surrogate and a trailing low surrogate.
The paired replay verifies the exact assigned units and both retained leaves,
including the parser message on the low surrogate. The maintained Text suite
also checks the [failed wildcard suffix](../feature-set-state/unclosed-token-observations.json),
which leaves the attribute unset and retains the lexer and parser diagnostics.

The [quoted reference observations](isolated-quoted-reference-observations.json)
compare six cases using ordinary name lookup. References compare the exact
converted units, including forward references and different escape spellings
for the same unit. A different isolated unit leaves the reference unresolved
at the same source span as Xtext. Parse-stage metadata retains the authored
spelling and the exact converted value. `UniqueNames` and
`XtextResourceScope` accept exact values. Custom scope providers can consume
them through the resolver interface.

The [raw reference observations](isolated-raw-reference-observations.json)
cover nine inputs across three generated grammars. Default EString terminals
and datatype parser rules can use one half of a supplementary character as
the reference name. The cases cover nested datatype calls, forward links,
and terminal spellings that include ordinary characters alongside an isolated
unit. The paired replay checks seven resolved targets and two unresolved
references. Document feature nodes retain the exact UTF-16 ranges for the
unresolved references. The byte-based diagnostics cover the enclosing UTF-8
character at a split boundary.

The [transient reference observations](transient-reference-unit-observations.json)
compare eight inputs across five grammars using the maintained Model pin.
Names stored in the model are Unicode scalar strings. An isolated code unit
in a raw or quoted reference goes to the linker as an exact UTF-16 key.
An unresolved key produces the Xtext link diagnostic range. The shared replay
also checks that draft construction hands the same exact key to its caller.
When a host's UTF-8 converter claims the datatype rule, an isolated-unit
spelling records a conversion failure on the reference occurrence.

The [named STRING observations](split-named-string-observations.json) add
18 inputs across a terminal and a datatype parser rule named `STRING`.
The converter reads the delimiter and body as UTF-16 units. The cases
include matching surrogate-unit delimiters and missing closing delimiters
at either side of a split character. Default reference lookup uses the partial
converted name after a delimiter error. Attribute assignment keeps the same
partial value and records a conversion issue. The replay compares the exact
document issue ranges and the enclosing byte ranges in public diagnostics.

Canonical generation emits isolated units as `\uXXXX` escapes in a quoted
`STRING` spelling. Nine round trips cover built-in EString attributes, a
serializable imported alias, quoted reference targets, and a mixture of a
supplementary scalar, an isolated unit, and ordinary escapes. The generated
text is valid UTF-8 and reparses to the same stored units and target
identities. Add `--check-canonical-outputs` when running the Java verifier on
the assignment, alias, or quoted-reference observations to verify the
recorded canonical text with the pinned parser.

Replay an observation file with `fixtures/xtext/datatype-fragments/verify.py`.
Stage the EString wire change on the exact Model commit selected by the Text
lock, then replay the 111 retained cases on native Rust and zero-import WASM.

```sh
python -B fixtures/compatibility/upstream/xtext/stage_model_candidate.py \
  --model ../intersect-model --isolated-strings --out /tmp/intersect-utf16-model
python -B fixtures/xtext/opaque-datatype-text/verify_paired.py \
  --case isolated-strings --model /tmp/intersect-utf16-model/model
```

The receipt records the base tree, patch hash, and the single included Model
file, `definitions/scalars.rs`. Text consumes the same EString wire contract
on both targets. The Java-object provider in the broader patch is separate
from this replay.
