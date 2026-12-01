# Parser rules named ID, STRING and INT

The controls cover parser rules named after rules in `common.Terminals` and
grouped assignments that mix keywords, terminals and datatype parser calls.
NativeV82 dispatches according to the compiled declaration.
An object rule named `ID` constructs its declared class, and an EString parser
named `ID` can supply an implicit cross-reference spelling.

The standard named scalar converters run after the parser matches the spelling.
The controls cover quote removal, signed integers, overflow, and an `INT`
declaration whose string return cannot accept the integer result. The grouped
assignments exercise the same conversions across alternatives of one feature.
The Rust diagnostic describes the conversion mismatch using the declared types.

The native and WASM comparison checks admission, input acceptance, and accepted
graphs against generated Java Xtext 2.38.0. Rejected grouped inputs compare
diagnostic ranges and recovered objects. A failed prediction preserves an object
created by an earlier assignment. The rejected `id:other` case also
compares document lexer spans after prediction has committed to `own`.
Replay uses the same pinned generator and observation format as the datatype-rule
fixtures.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/local-rule-names/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

Use `--observations fixtures/xtext/local-rule-names/enum-observations.json`
for the enum controls. They compare declared enum values and recovery for
standalone declarations named `ID`, `INT`, and `STRING`. Both compilers reject
the grammar that tries to replace an inherited `ID` terminal with an enum.
The optional enum assignment control compares the imported metamodel's first
literal when the assignment is omitted, the same literal when spelled
explicitly, and the second literal when selected. The models come from
generated Xtext 2.38.0 over the imported Ecore package.

Use `--observations fixtures/xtext/local-rule-names/annotation-observations.json`
for rule annotations. The controls compare model construction and recovery for
annotated rules and verify that Intersect retains their authored spellings.
They also cover invalid annotation targets and export declarations without an
object return type. Intersect records `@Exported` on the compiled rule. The
[resource index fixtures](../resource-index/README.md) compare the resulting
index entries. The annotation controls also verify `grammar_warnings()` on
prepared entry and document languages. They compare the Xtext warning code,
message, source, and range for deprecated calls and overrides. The control
covers bare `super`, explicit `super::`, short and full grammar qualification,
and UTF-16 offsets after an astral character. Unqualified and self-qualified
calls to the current non-deprecated override produce no warning.

The [deprecation chain observations](deprecation-chain-observations.json)
check 32 warnings and 25 model inputs across seven grammars. Short and full
qualifiers select authored ancestor declarations. Unqualified and
`super::` calls follow their respective inherited bindings. A reference
without an explicit spelling uses the effective `ID` declaration. When
that rule is deprecated, the warning points to the opening bracket.
An explicit spelling points to its rule name. The reference controls
check both directions of an inherited change in deprecation and the
constructed reference targets.

The [annotation admission observations](annotation-admission-observations.json)
compare five generated models and four grammar refusals. Unknown annotation
names and repeated `@Deprecated` leave parsing intact. When a terminal carries
`@Deprecated` or `@Exported`, or a rule marked `@Override` lacks an inherited
declaration, the error spans the declared rule name. The controls exercise
both ordinary compilation and inferred metamodel preparation.

The [override observations](override-annotation-observations.json) compare
eleven inputs and seven grammar refusals across direct and transitive
inheritance. Implicit parser and terminal overrides execute and emit
`ExplicitOverrideMissing`. An explicit `@Override` suppresses that warning.
An override of a `@Final` rule is refused at the child rule name and names
the ancestor that declared the final rule. Parameterized rules are checked
before specialization, including enabled, disabled, and unused declarations.
The [final override phase observations](final-override-phase-observations.json)
compare 16 diagnostics across nine grammars. They cover return-type or
rule-kind errors alongside final-rule checks, and a linking error in the
parent. In the three-level controls, the final check uses the effective
inherited rule. If the middle grammar redeclares a final ancestor's rule,
the illegal override is reported in that middle grammar. A leaf override
also gets a diagnostic when the middle declaration itself carries `@Final`.
Replay this fixture with `--raw-validation-order`.

NativeV82 replays the same observations with ordinary compilation and
inferred metamodel preparation.

## Escaped and qualified names

The [escaped rule observations](../feature-set-state/escaped-rule-binding-observations.json)
cover 39 model inputs and fourteen grammar refusals. Escaped reserved names
bind in local, qualified, inherited, and parameterized calls. Bare `true` and
`false` are valid declaration and assignment names. Inside a reference to a
rule they require a caret escape, including in terminal calls and hidden
lists. A metamodel alias declared with a caret is referenced by its unescaped
name. A classifier name after `::` can still carry an escape.

The [inferred rule observations](../feature-set-state/escaped-inferred-rule-observations.json)
compare two models from parameterized calls to an escaped rule with an
inferred return type. A second grammar infers a classifier named `true`.
Intersect admits the grammar, and the pinned Java generator produces a type
reference that Java compilation rejects. Replay both files with the same
generator command.

## Rule names that differ by case

The [rule naming warnings](../inferred-feature-types/rule-naming-observations.json)
compare lowercase terminals and terminal fragments, ordinary rules named
`super`, inherited declarations, and caret-escaped names. The terminal
named `super` receives both warnings in Xtext's validator emission order.
Replay with `--raw-validation-order` and the same generator command.

The [rule-name cases](../enum-rules/rule-name-case-observations.json) compare
five grammars against Xtext 2.38.0. Four conflicts cover local parser rules,
an enum and a terminal in the same grammar, and names inherited from
Common Terminals or a user grammar. The diagnostic identifies the conflicting
authored name. An exact-spelling override can still call its parent rule
explicitly and matches three parser inputs.

Replay the cases with `fixtures/xtext/datatype-fragments/verify.py` and
`--observations fixtures/xtext/enum-rules/rule-name-case-observations.json`.

The [exact-name cases](../grammar-admission/duplicate-rule-names-observations.json)
cover repeated parser names, repeated terminal names, a parser and terminal
sharing a name, and a caret-escaped duplicate. NativeV82 reports the same
diagnostic as Xtext on the later name. A terminal overriding an inherited
datatype parser with the same name and return type still parses the control
input on both targets. Use the same verifier with this observation file.

## Non-ASCII characters in identifiers

The [identifier cases](../enum-rules/syntax-identifier-observations.json)
check the source range for three refusals involving accented characters in
rule or parameter names. The validated grammar lexer ends an ASCII identifier
at the first non-ASCII character. The accepted grammars cover caret-escaped
rule names and Unicode text in comments and quoted keywords.

Replay the cases with `fixtures/xtext/datatype-fragments/verify.py` and
`--observations fixtures/xtext/enum-rules/syntax-identifier-observations.json`.
