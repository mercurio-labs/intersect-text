# Eclipse GEF DOT attribute grammar conformance

The unchanged grammar files come from Eclipse GEF commit
[`9f7c8055`](https://github.com/eclipse-gef/gef/tree/9f7c80551722362e2cad1b10f4e85c08cdc13e97/org.eclipse.gef.dot/src/org/eclipse/gef/dot/internal/language).
The [source digests](provenance.json) identify their exact bytes.
The source files are distributed under the [Eclipse Public License 2.0](LICENSE).

The [64 cases](observations.json) exercise point and rectangle coordinates,
spline control points, arrow shapes, colors and color lists, port positions,
and nested record labels. The comparison checks grammar admission, parse
outcomes including rootless parses, constructed and recovered model trees,
and UTF-16 diagnostic ranges. The shared native and WASM test also prepares
the language from the retained sources and compares its execution.

The default corpus uses the standard Xtext 2.38.0 generator settings. The
[88 configured keyword cases](case-insensitive-keywords.observations.json)
replay all eight files with `ignoreCase = true`. They cover uppercase spline
markers, mixed-case arrow shapes and compass points, color and record text,
hexadecimal coordinates, and recovery. The shared native and WASM checks
enforce source equality for every entry and inherited grammar, then compare
parse verdicts, constructed and recovered models, and diagnostic ranges.
GEF's workflow selects this option for several languages and also binds
custom services such as a color lexer and double converters.

The [shape, style, and escape cases](shape-style-escape.observations.json)
add 40 inputs for three more unchanged grammars. They cover the two shape
enum types, repeated and missing style arguments in the imported Ecore
model, and escaped alignment markers mixed with plain text and Unicode.
The [configured replay](shape-style-ignore-case.observations.json) adds
27 observations for Shape and Style with GEF's `ignoreCase = true` setting.
The native and WASM comparison checks grammar admission, parse verdicts,
constructed and recovered models, exact diagnostic messages and UTF-16
ranges, and execution after restoring the retained sources.

Run the Java comparison from the Text repository with the pinned JDK and
Maven cache:

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/compatibility/upstream/eclipse-gef-dot/observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir /path/to/new-replay
```


## Top-level DOT oracle

The [full DOT observations](full/observations.json) retain the pinned top-level
grammar, its imported `DotTerminals.ecore`, and the three original Java
sources that implement the `ID` value converter. The replay checks their
digests, builds the imported Ecore provider, and binds GEF's converter to the
generated Xtext 2.38.0 runtime with case-insensitive keywords. It projects
each ID by kind, raw spelling, and decoded value.

The 26 cases include multiple graphs, chained edges, nested subgraphs,
ports, attribute separators, quoted and numeric identifiers, malformed
statements, and clean inputs with no root object. GEF's application
workflow binds a custom DOT lexer. The HTML observations use the generated
lexer.

The shared native and WASM test supplies an explicit `ID` provider and
compares resource verdicts, all constructed and recovered graphs, and the
message and UTF-16 range of each diagnostic. It checks provider identity
on converted values and distinguishes a clean parse with no root from a
published resource. For `a:p:WEST`, both engines name `WEST` in the
diagnostic while anchoring the issue at `a`. For `a -- ;`, both name and
anchor the issue at `--`.

The deferred-opaque paired replay also prepares and reopens the package
without the `ID` provider. Compact evaluation and document analysis both
match the two-object Java projection for `graph { }`. Writing `G` in
`graph G { }` diagnoses the absent provider at UTF-16 range `6..7`. The
recovered document retains the graph with its name unset. The same replay
checks all 26 oracle inputs with the converter installed. The release pin
still requires the provider during Model preparation.
[Paired replay](../../../xtext/opaque-datatype-text/verify_paired.py)

Run the same oracle command with
`--observations fixtures/compatibility/upstream/eclipse-gef-dot/full/observations.json`
and a fresh work directory.

## HTML labels and lexer modes

The [HTML-label observations](html-label/observations.json) replay 24 inputs
using the unchanged `DotHtmlLabel.xtext` and Xtext's generated lexer. The
native and WASM test compares parse verdicts, constructed and recovered
models, diagnostic messages, and UTF-16 ranges using the retained grammar.

GEF binds an [external ANTLR lexer](html-label/CustomInternalDotHtmlLabelLexer.g)
that switches modes at tag delimiters. The same generated parser accepts 4
inputs with the generated lexer and 14 with the original GEF lexer. For
example, `word` is an identifier in the generated lexer but is text in GEF's
outside-tag mode. In `<B/>`, the generated lexer consumes `B/>` as one text
token, while GEF emits an identifier and a self-closing delimiter. The
[custom-lexer observations](html-label/custom-lexer-observations.json) retain
its token types, models, and diagnostics. These lexer modes come from the
external grammar's state transitions.

Run the standard Java comparison with
`--observations fixtures/compatibility/upstream/eclipse-gef-dot/html-label/observations.json`.
Then run the custom-lexer comparison against the same generated parser:

```sh
python -B fixtures/compatibility/upstream/eclipse-gef-dot/html-label/verify_custom_lexer.py \
  --generated /path/to/replay/generated
```

## Font names and conversion services

The unchanged `DotFontName.xtext` imports the original `DotFontName.ecore`.
Xtext 2.38.0 generates the parser in both runs. Its [default runtime](font-name/observations.json)
accepts 13 of 23 inputs. With the [original GEF parser and converters](font-name/gef-observations.json),
it accepts all 23. The GEF parser lowercases lexer lookahead without changing
stored spellings. Its converters map option spellings to Ecore enum values
and replace the default interpretation of a local rule named `INT`.

The default-runtime replay on native Rust and zero-import WASM compares all
23 verdicts and UTF-16 diagnostic ranges and matches 22 constructed or
recovered graphs with the maintained Model pin. Its explicit PostScript
alias provider rejects the lowercase tokens that the default Ecore factory
rejects. The paired Model replay also matches the remaining graph by
retaining the null family in `monospace,,serif`.

The native and WASM test supplies a PostScript alias converter. With Text's
pinned Model revision, admission also requires a provider for the exact
`List<EString>` return of `FontName.getFontFamilies`, even though parsing
calls no such operation.
With both providers installed, 13 cases match the custom GEF model, including
guarded Pango alternatives, an italic style, and two PostScript aliases.
The additional cases expose different terminal folding and option
conversion, and a missing null list member for `monospace,,serif`.

The paired Model replay admits the same grammar with only the alias
converter and checks that the schema retains the generic operation result.
It preserves the null family in `monospace,,serif` and compares 14
constructed models on native Rust and WASM. The executable Text lock
still selects the earlier Model revision. To replay the pair from the Text
repository:

```sh
python -B fixtures/xtext/opaque-datatype-text/verify_paired.py \
  --model ../intersect-model --case font-name-default
python -B fixtures/xtext/opaque-datatype-text/verify_paired.py \
  --model ../intersect-model --case font-name-empty-family
```

For a reproducible Model candidate, apply the [ten Xtext self-host patches](../xtext/README.md)
in the documented order, then apply the
[operation signature patch](font-name/retain-operation-signature-types-model.patch)
and the [nullable list member patch](font-name/preserve-nullable-list-members-model.patch).
The first patch retains operation parameter and result identities in package
materialization. An attribute requiring a value codec and the strict Model
compiler still enforce the conversion requirement. The second patch validates
null at its actual list position when the declared scalar domain admits it.
With both patches, the staged checkout matches all 23 default-runtime cases
and the 14 selected GEF-configured models on native Rust and zero-import WASM.
Both FontName commands take the staged checkout via `--model`.

The full Model candidate also applies the
[checked list write patch](font-name/validate-explicit-list-writes-model.patch)
after deferred opaque datatype preparation. It retains authored null members
during construction and validation. Checked replacement, collection edits and
computed writes keep their established input rules, including the existing
exception for deferred serializable opaque fields. This uses the declared
scalar domain and checked operation, without any grammar-specific rule names.

Native Rust and zero-import WASM now match all 29 GEF-configured cases,
including all 23 original inputs. The document host opts into lowercase
UTF-16 lookahead for this grammar, selects imported enum literals by name,
and supplies the terminal converter for the local `INT` rule. The comparison
checks `Helvetica` and mixed-case aliases, preserves the authors' casing in
family names, and includes a supplementary character, dotted capital I,
and Kelvin sign. The default-runtime comparison still matches its separate
23-case corpus. Fresh pinned Java runs reproduced both lexer configurations.

Run the standard Java replay separately for each observations file with a
fresh work directory. The replay retains the original grammar and Ecore,
generates the model provider in GEF's package, and uses the oracle's
generator workflow. It binds the original font-name services only for
`gef-observations.json`.
