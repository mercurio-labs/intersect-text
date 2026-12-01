# Building a text language

Start with the complete [small-language example](../README.md#a-small-language).
It combines an Rcore metamodel and an Xtext grammar, parses a source, and reports
the resulting model. Production compilation and execution do not require Java.

## Select the compilation path

### Application and extension boundaries

Use `compiler` and `evaluate` for application compilation/analysis, `document`
and `source_edit` for editor state, `serialization` for checked generation, and
`distribution` for source-authoritative archives. These are the starting APIs.

Host and language extensions have separate obligations: `extensions::RcoreGetters`
activates source-checked getters; `extensions::evaluate_runtime_guarded` and
`evaluate_runtime_guarded_into` consume runtime admission and the caller's budget.
`RuntimeGuardedEvaluation` also lives under `extensions`. The former
`rcore_getters` and `bounded_runtime` implementation modules are private.
Existing `linking`, `rcore_scopes`, `rule_conversion`, `text_services`, `setting`,
`preparation`, `grammar`, `inference` and `draft` contracts retain their paths;
the extension rustdoc describes their source, ownership and accounting duties.

Scope-replay convenience wrappers used only by internal tests, the combined
lexer-policy helper and conversion-aware default-spelling plumbing are private.
Conversion-aware serialization remains available through the checked serializer
and `TextServices`. KerML's rule-conversion validator remains public because it
is a real language extension contract. This reduction changes visibility and
paths, not grammar profile IDs, serialized formats or execution limits.

| API family | Purpose |
| --- | --- |
| `compiler::compile_rcore_project` | Combined Rcore structure/behavior plus text syntax |
| `compiler::compile_rcore_language` | Explicitly separate Rcore structure, grammar and behavior sources |
| Profile/bundle compilation | Exact inherited/imported source graph, selected profile, providers and budgets |
| `inference` / `ordinary` | Supported grammar-driven definitions and source-authoritative preparation |
| `document::DocumentLanguage` | Prepared document analysis and model-aware editing |
| `draft` / `preparation` | Advanced source-bound runtime contracts used by language packages |

These paths share Model services but do not promise identical feature admission.
Convenience compilation defaults to `WorkbenchV1`. Advanced grammars select a
Native profile explicitly. Retain that profile through save/reopen, archive
transport and replay; do not silently upgrade an old language to a newer profile.

### Qualified profile boundaries

The standalone [profile consumer](../tests/text-only/src/profiles.rs) uses public
APIs without the workspace test harness. These bounded controls run both
natively and in two fresh zero-import Node WASM instances:

| Profile | Positive control | Rejection / limit |
| --- | --- | --- |
| `WorkbenchV1` (default) | Independent Rcore/Xtext language parses an item and retains its name | Missing required name produces diagnostics |
| `NativeV80` (explicit) | The same ordinary language parses under the selected profile | Malformed input fails; the NativeV81 typed scalar return is refused |
| `NativeV81` | `ELong` maximum value survives as tagged, lossless `int64` JSON | Invalid and overflowing integers fail; NativeV82 unordered groups are refused |
| `NativeV82` | Bounded unordered members parse in either order with the same values | Duplicate members fail; no claim of arbitrary Xtext compatibility |
| `NativeV1`–`NativeV79` | Existing serialized profile IDs round-trip unchanged | This lane adds wire-identity coverage only, not semantic qualification for every older profile |

All 83 retained IDs (`WorkbenchV1` plus 82 Native profiles) round-trip. Unknown,
wrong-case and out-of-range IDs fail instead of silently selecting a default.
The independent native/WASM consumer and integration controls exercise these
paths. Their test sources remain in this baseline; qualification must be rerun
on the final pair. Browser archive/save/reopen workflows are a separate gate.

The explicit guarded compilation and draft preparation APIs accept `NativeV80`
and `NativeV82`. Guarded prediction checks deferred decisions against the actual
input within the caller's limits. The prepared definition and its trusted host
cache retain the selected profile. The existing `ordinary::load_from_pack`
recipe expects `NativeV80`.

Use `ordinary::prepare_with_generator_options` to inspect an ordinary NativeV82
grammar with explicit keyword case, parser lookahead, and backtracking settings.
These settings apply to inherited rules and parameter specializations. Draft
execution uses the prepared prediction, and a trusted ordinary host cache
retains it together with its generator settings.

For a borrowed ordinary definition whose grammar returns imported `EObject`,
call `ordinary::resolve_materialized_types` and retain the result in the
recipe's `materialized_types` before preparation. This uses the same source
resolution as executable compilation and preserves an explicit type selection.

`InferenceRequest::validate_grammar` checks NativeV82 declarative admission,
including inferred types, parameter expansion, grammar assignments, and
parser prediction. It reports grammar diagnostics using authored sources.
Use `compile_with_selected_profile` to check model behavior and produce an
executable language.

In NativeV82 inference, a grammar can use an imported metamodel as its entry
without a `generate` declaration. The first parser rule's resolved class
selects the exact imported source and namespace. Recompilation retains that
selection through the original source dependencies. With a Model build that
supports additional runtime source roots, grammar imports can select sibling
packages outside the entry metamodel's structural dependency graph.

`NativeV82` applies the default Xtext `ID` converter to matching identifier
assignments and references. A spelling such as `^state` contributes the value
`state`, and source locations still cover the complete token.

Explicit cross-reference spellings can use a keyword such as `[Item|'default']`
or a non-fragment EString rule such as `[Item|STRING]`. The shared parser uses
the keyword or converted rule value for linking and retains the source span for
diagnostics and document correspondence. To match digits in a reference, use
an EString datatype rule that calls `INT`. Its default value preserves leading
zeroes in the reference name.

An unassigned datatype fragment can consume syntax in an object rule or
contribute raw token text to an enclosing datatype rule. The enclosing
rule applies its converter to the combined text. The fragment may match
empty input. Direct assignments still require a non-fragment value rule.
NativeV82 can infer the return type of a fragment from its body and calls.
An implicit object fragment in an imported metamodel resolves its rule name
through an unaliased import.
In ordinary NativeV82 compilation, a wildcard fragment declared as
`fragment Naming *` can write to the current object of each compatible caller.
See the [generated Xtext comparison](../fixtures/xtext/datatype-fragments/README.md).

`NativeV82` also admits recursive datatype rules through the shared
left-recursion and prediction checks. Runtime nesting and work limits still
apply. An empty match leaves its assigned attribute or reference unset.
Nested numeric, Boolean, and enum-valued parser rules contribute their raw
token text to the enclosing datatype rule, which applies its own converter.
Calling an enum declaration from a datatype body is a grammar error.
See the [Java replay cases](../fixtures/xtext/datatype-rules/README.md).

## Signatures and serialized packages

`Package`, `BundleCompilation` and `XtextInferenceInputs` are data contracts.
Their public fields support authoring, inspection and cross-crate adapters;
`Package` being deserializable does not grant admission or executable authority.
`PreparedLanguageDefinition` has private checked state and cannot be obtained
with `Deserialize`. Preserve borrowed-view lifetimes and explicitly supply host
providers and limits when rebuilding. Diagnostic text and `String` errors are
human-readable explanations, not stable machine identifiers.

| Data | Compatibility and validation policy |
| --- | --- |
| `Package` JSON | Version 2 is accepted by replay. The DTO tolerates unknown top-level fields, which are discarded; duplicate known fields fail. Decoding an unsupported numeric version can succeed, but replay rejects it. Cached schema/program data is rebuilt from retained sources. |
| Ordinary/inference recipes | Unknown fields fail. Optional fields retain their declared defaults/omission rules. Source identity, selected profile and host limits are checked by the matching compiler. |
| Grammar profile | Preserve the exact retained ID. Unknown identifiers fail; a higher profile number is not a blanket compatibility promise. |
| Language archive | Manifest format 2 covers ordinary source archives. Format 3 also retains named execution profiles and their Rcore files. Both use package format 2. Import verifies file inventories, digests, and compiler requirements, then recompiles the retained language definitions. |
| Model data and binary caches | Follow Model's separate snapshot/interchange contracts. A source archive is not permission to trust arbitrary cached execution metadata. |

Hosts should use the supported import/replay/preparation boundary for loaded
data, rather than treating a decoded DTO as a checked language. `usize` byte and
work limits must fit the receiving target and remain below independently chosen
host ceilings. The new controls exercise valid round trips, future/duplicate
versions, unknown recipe/profile fields and cached-schema tampering on native
Rust and WASM. Existing format-2 archives retain their wire representation and
revision.

`import_files` opens format 2 and returns the existing `Distribution` and
`LanguageManifest` types. Hosts that handle execution archives can use
`import_archive` to open either format. `Distribution::with_execution` builds
an `ExecutionDistribution` with its own format-3 manifest.

Each execution profile declares a versioned engine and a relative path to its
Rcore source. Format 3 rejects duplicate profile names and any file path that
also names a parent directory in the archive. Profile declarations and exact
source bytes contribute to the archive revision. The schema revision continues
to identify the structural definition. A Run-capable host prepares the engine
contract and Rcore bindings.

The Web host opens format 3 with `package/import_with_execution`. Pass the
returned `files` map to `package/export_with_execution` to verify and preserve
the complete archive, including the original manifest and Rcore files. The
ordinary Web import and export routes use format 2.

The [release plan](release-plan.md) records the signature and Serde declaration
guards. They do not inspect custom serialization code bodies, prove ABI/semver
compatibility or qualify every profile and browser workflow.

## Source authority and inference

Keep original text, source URIs/digests, declared dependencies, selected grammar
and namespace choices together. Resolve external files in the host and supply
the exact bundle to the compiler. Replayed source must agree with the recorded
identity; deserialized derived metadata alone does not establish executable
support.

In NativeV82, an unqualified classifier name uses the declaring grammar's
unaliased metamodel declarations. An implicit object or enum return reuses an
existing classifier in that scope. Otherwise it can introduce a classifier in
the grammar's unaliased generated package. Qualify a classifier name with an
alias declared in that grammar. Calls to inherited rules retain the classifier
identities from their declaring grammar.

Inference produces model definitions for admitted grammar forms. Generated
previews are outputs, not replacements for the authoritative input grammar.
Retain the original inference request when saving projects or rebuilding after
worker restart. Native generation, provider activation, browser source editing
and full language qualification are separate capabilities.

## Analysis and diagnostics

`Source` pairs a logical URI with its text. Evaluation constructs models, links
references and reports diagnostics under the selected policies. Use prepared
document APIs when locations, syntax recovery and subsequent edits matter.

`DocumentLanguage::analyze_sources_with_string_rules` accepts an explicit
language-owned `StringRuleConversion` for committed string datatype rules.
Use the grammar's retained declaration identity to select rules. Returning
`None` keeps the standard conversion for that rule.

For an opaque NativeV82 datatype, implement `nominal_rule_spelling` on the
same capability. It receives the committed rule's symbol, its retained
grammar, and the exact datatype declaration. Return a spelling the
registered datatype provider can parse, or `None` to keep the input
spelling. The registry binds and validates the stored value. A containing
string rule still reads the original spelling of its children.
An explicitly assigned parser rule that matches no input passes an empty
spelling. A provider error at that call produces a zero-width diagnostic.

To use Xtext's defaults for effective `ID`, `STRING`, and `INT` rules
with serializable opaque returns, pass
`rule_conversion::XtextOpaqueDefaults::new(package, registry)` to the same
analysis entry point. Use that registry in `DocumentServices` too.
The adapter selects rules from the package's retained declarations and
their compiler-generated specializations. For saved packages, create the
adapter from `DocumentLanguage::package()` after preparation has rebuilt
the grammar from retained sources.
For parser-rule and terminal-rule assignments into a generic datatype, register the destination's
exact application. `nominal_spelling_for_type` gives custom converters the
same runtime datatype, including the application.

For compact evaluation of the default entry, pass the adapter and registry
to `evaluate_stored_with_string_rules`. It returns the frozen store and
evaluation diagnostics. Use document analysis when you need syntax recovery
or source snapshots.

`DocumentLanguage::analyze_sources_with_background` accepts a validated
frozen model of resources such as a standard library. The background schema
must match the language, and input URIs must be distinct from its resources.
The linking policy can see the background objects. Document snapshots cover
the supplied texts.

A language-owned `ReferenceCandidates` resolver can implement
`candidates_with_authored_references` to inspect other active parse-stage
references during linking. The borrowed lookup exposes their original ranges
and converted names before target selection, independent of resolution order.
Lookups share the resolver's query budget.

Check diagnostics before treating a result as a valid model. Unresolved or
ambiguous references, unsupported syntax and exhausted work limits need distinct
handling. Editor offsets must respect UTF-8/UTF-16 boundaries. A syntactically
accepted grammar is not evidence of domain semantics or arbitrary Java/Xtend
customization support.

Select limits for the host. Native evaluation defaults remove several size/work
ceilings; these are not memory quotas. Hosts still own admission, cancellation,
provider lifetimes and atomic publication.

## Runnable consumers

```sh
cargo run -p intersect-library --example library_text --locked
```

The Library consumer demonstrates multiple resources, references and text/model
round-trips. Toolkit uses the shared WASM host; see the
[browser startup instructions](../README.md#try-the-browser-toolkit).
KerML/SysML domain semantics belong to the separate language repository.

## Detailed reference and evidence

For the prerelease, prefer the compiler/document/serialization facades for normal
integration. Draft/preparation and versioned prediction internals remain advanced
contracts; exporting a Rust type is not a promise that all its modes are stable.
The API review currently has these concrete controls:

| Path | Positive / refusal evidence | Release boundary |
| --- | --- | --- |
| Ordinary and inferred packages | [Text-only consumer](../tests/text-only/src/lib.rs): independent ordinary/inferred language controls | Default-feature native and Node WASM artifact rehearsal |
| NativeV80 guarded draft language | [Release feature corpus](../crates/intersect-text/tests/release_features.rs): enum rules, actions, linking and missing/ambiguous references | Exact corpus and production draft path; not all Xtext forms or profiles |
| General model-to-text editing | [General text controls](../crates/intersect-text/tests/general_text.rs): subtree/resource edits, retained comments/IDs, explicit scope contexts, stale proposals and bounded search | Requires representable syntax and the original provider context |
| Source-bound preparation | [Preparation controls](../crates/intersect-text/tests/preparation.rs): source/correspondence tampering rejects without mutating valid inputs | Advanced contracts; source identity remains authoritative |
| Browser Toolkit / archives | Profile-aware help and native/Web compilation | Browser save/reopen/restart and delivered production assets still need their own qualification |

The [release plan](release-plan.md) records the remaining qualification gates.
Native regression evidence does not qualify browser interactions or every Native
profile. Preserve the exact profile and source bundle; never infer support from
the highest profile number alone.
