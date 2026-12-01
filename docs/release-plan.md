# Evaluation alpha release plan

Updated 2026-11-16. This fresh-history baseline contains the integrated alpha work
and approved cleanup. Earlier development history and component-design work remain
in private pre-dev storage and independently restored local backups. Release
publication and final artifact qualification are separate decisions.

## Release objective and scope

The coordinated `0.1.0-alpha.1` release is for evaluation and feedback.
Distribution includes public Model and Text repositories and three crates.io
packages: `intersect-build-support`, `intersect-model`, and `intersect-text`.
See [the registry procedure](registry-release.md) for standalone package preparation,
publication order, exact dependency pairing, and retained notices.

Model's application entry points are DynamicSchema/DynamicModel, Rcore packages,
checked editing, resources, persistence and supported execution. Text adds admitted
grammar compilation, parsing/linking, document analysis and model-to-text editing.
Publish only the feature/profile/platform combinations tested on the final pair.
Native and WASM are intended targets; minimum Rust is 1.88, and SQLite is native-only.
The browser demonstration does not establish a stable Web/Toolkit SDK.

Rust APIs may change between alphas, with migration notes. Application APIs receive
the strongest continuity effort; provider, preparation and raw-data contracts remain
provisional. Public visibility is not a recommendation for ordinary application use.
Keep reviewed API/signature inventories and independent consumer checks.

Saved formats remain explicitly versioned. Require within-release round trips and
clear refusal of unsupported versions. Cross-alpha data migration is not promised.
Retain authoritative definition sources and data so derived caches can be rebuilt.
This cleanup changes no format/profile identifiers, limits or decoding rules.

## Package count and public API decision

### Package and API boundary

The registry release includes `intersect-model`, `intersect-text` and the host-only
`intersect-build-support`. Other workspace crates remain development/host/example
components and are not registry products in this alpha. The release owner has
authorized public visibility of the active Model/Text repositories and crate
publication. Archived pre-dev repositories remain private.

Use the application facades documented in the guides. Advanced activation and host
contracts have an `extensions` entry point; specialized provider/storage modules
retain their owning paths. This is a reduced surface, not a claim of universal
minimality. API inventories count exported paths, including aliases.

## Candidate and evidence

The [baseline provenance](baseline-provenance.json) records the private source
revisions and reviewed export boundary. Model is established first; every maintained
Text dependency and lockfile must select that one exact fresh Model revision.
Release evidence records the resulting Model/Text commits without self-referential
commit IDs in their own source trees. A locally seeded Cargo cache is not proof that
the canonical GitHub repositories can serve these revisions; verify fresh fetching
after private cutover and before delivery.

Historical results belong to their original revisions and remain in pre-dev.
They are not fresh-baseline qualification. Existing source/browser ZIPs cannot be
relabelled as this tree. The [artifact inventory](alpha-artifacts.json) records what
must be rebuilt; it intentionally contains no final artifact hashes.

## Known limitations

* **Rhai historical accounting mismatch: non-blocking for this alpha.** Nine
  `binding_work` fields differ in the historical transaction replay (commit: 8,106
  versus 8,905); other report fields matched, and fresh native/WASM reports agreed
  in the earlier qualification. Exact historical accounting compatibility remains
  unqualified. Preserve the original goldens, failed comparison and execution limits.
  This exception does not waive other optional-feature or resource-limit failures.
* Grammar admission, parsing, execution, serialization and preserving edits have
  different boundaries. Do not claim arbitrary Xtext/Java customization compatibility
  or complete KerML/SysML semantics from generic library tests.
* Host adapters own physical I/O, cancellation, input bounds and atomic publication.
  Native SQLite and browser behavior need their own target-specific qualification.
* Large oracle corpora remain because current tests use them. Private historical
  documents, completed experiments and saved benchmark reports are omitted; those
  omissions do not authorize reducing test cases or changing expected outcomes.
* String errors and diagnostic prose are not stable machine-readable contracts.
  Advanced public APIs and large modules remain future maintenance work.

## Remaining release gates

1. Local preparation: the reviewed cleanup is integrated, required notices and
   fixture bytes are retained, and full-history plus working-tree backups have passed
   independent restore checks. Preserve component-design work separately from release.
2. Establish the fresh Model root, then pin Text and downstream consumers to
   that exact pair. Verify independent roots and canonical source identities. The
   private GitHub cutover must retain the old repositories as pre-dev archives;
   release evidence must confirm canonical fetchability after that operation.
3. Run formatting, strict lint, API/signature/serialization controls, scoped native
   and WASM tests, generated bindings, selected profile/optional-feature checks,
   notices verification and downstream consumers against the final source identities.
4. Rebuild source/package and focused browser artifacts. Verify extracted artifacts
   without original checkouts and requalify Rust 1.88; retain commands and results.
5. Measure the quick tier without competing builds. Broad workspace, oracle and
   language-library checks remain milestone work, with explicit scope and exclusions.
6. Finalize release notes, exact artifact hashes, notices and the advertised support
   matrix. Obtain release-owner authorization for remote cutover and publication.

No gate is satisfied merely by the presence of a workflow or historical report.
Hosted CI, untested platforms and full-gallery workflows remain unqualified until run.

## Xtext parity closeout

The November 29, 2026 handoff records the
[locally qualified candidate](#final-local-handoff-candidate) and the remaining gaps for
the 12-hour closeout. The goal is executable parity for all declarative
grammars supported by pinned Eclipse Xtext 2.38.0, covering
grammar admission, parsing decisions, and constructed models on native Rust
and WASM. The replay corpus includes unchanged Pilot KerML and SysML and
independent non-Pilot grammars. The all-grammar goal remains open.

The verified support statement is that the staged Intersect Text candidate
matches Xtext 2.38.0 on the recorded grammar admission, parsing, and model
construction comparisons on native Rust and zero-import WASM. The
[differential corpus](../fixtures/compatibility/upstream/xtext/README.md)
identifies the grammars and inputs behind that statement.

The [latest Pilot replay](#pilot-replay-on-the-local-paired-branches)
qualifies the current local Text and Model pair for three unchanged grammar
admission checks, construction on 100 resources, and validation on 76
controls and 94 library resources. Canonical dependency publication and
clean-checkout qualification remain release gates.

The [recursive option replay](../fixtures/xtext/parser-lookahead/README.md#recursive-choices-with-hidden-token-scopes)
adds 45 comparisons on a synthetic grammar with case-insensitive keywords,
scoped comments, optional punctuation and recursive calls. Its ordinary and
inferred compilation checks passed on native Rust with the maintained and
staged Model pins, and on zero-import WASM with the staged pin. The three
companion grammars without backtracking passed Xtext validation and failed
parser generation. Intersect reports corresponding prediction errors during
executable compilation. The left-factored companion grammars generate
without backtracking and add 63 executable comparisons to the same replay.
The [scoped comment recovery replay](../fixtures/xtext/parser-lookahead/scoped-comment-recovery-observations.json)
adds 108 executable comparisons around scope changes, optional punctuation
and incomplete lexer tokens.
The [leading predicate replay](../fixtures/xtext/parser-lookahead/README.md#predicates-on-called-rules)
matches opening-token diagnostic messages on seven previously divergent
inputs. The predictor derives the displayed token from the compiled
choice through the guarded arm's return. The two corpora compare 76 model
inputs across eight grammars.
The [terminal suffix replay](../fixtures/xtext/terminal-delimiters/scan-suffix-eof-observations.json)
matches 54 inputs across six grammars. It distinguishes a required
one-unit fragment after the delimiter from inline sets and sets with an
embedded fragment. The replay covers commitment, recovery, and exact
diagnostics for incomplete suffixes.
The [fragment boundary replay](../fixtures/xtext/terminal-delimiters/scan-suffix-fragment-observations.json)
adds 51 inputs across eight grammars. It covers multi-character and
nullable fragments, literal prefixes, consecutive calls, and incomplete
suffixes with a later valid delimiter.
The [grouped prefix and EOF replay](../fixtures/xtext/terminal-delimiters/scan-suffix-prefix-observations.json)
adds 40 inputs across eight grammars. It verifies the fragment boundary
after character sets, grouped choices, and optional or repeated prefixes,
as well as EOF checks for direct literals and fragment calls.
The [nested fragment replay](../fixtures/xtext/terminal-delimiters/scan-suffix-nested-fragment-observations.json)
adds 40 inputs across eight grammars. It covers fragment calls inside
required, optional, and repeated groups, plus alternatives where only one
branch has a fragment boundary.
The [quantified fragment replay](../fixtures/xtext/terminal-delimiters/scan-suffix-quantified-call-observations.json)
adds 44 inputs across eight grammars. It covers optional and repeated calls
after a delimiter, plus wildcard, negated, and nested-scan prefixes before a
fragment.
The [consecutive call replay](../fixtures/xtext/terminal-delimiters/scan-suffix-consecutive-call-observations.json)
adds 52 inputs across six executable grammars. The scan now recognizes the
return boundary of a later fragment when an earlier optional or repeated
fragment can be skipped. Five controls distinguish this commitment from
scanning ahead to a later delimiter.
The [branch fallthrough replay](../fixtures/xtext/terminal-delimiters/scan-suffix-branch-fallthrough-observations.json)
adds 129 inputs across 15 executable grammars. Intersect previously accepted
22 inputs that Xtext rejected across 12 of those grammars. The scan keeps
distinct fragment return paths through required choices, character sets with
calls, repeated groups, and suffixes containing EOF.
The [EOF branch replay](../fixtures/xtext/terminal-delimiters/scan-suffix-eof-branch-observations.json)
adds 90 inputs across eight executable grammars. It corrects six incorrect
acceptances and six diagnostic or range differences involving an EOF-bearing
branch or a nested scan with a delimiter fragment. Lookahead follows the
compiled grammar, and committed recognition still checks EOF.
The [nested delimiter replay](../fixtures/xtext/terminal-delimiters/scan-suffix-nested-delimiter-observations.json)
adds 116 inputs across ten executable grammars. It closes three acceptance
differences and 25 diagnostic differences across seven grammars. The
additional three-level scan passes Xtext validation and fails generation.
Intersect admits it, and the replay records the generator refusal.
The [quantified nested delimiter replay](../fixtures/xtext/terminal-delimiters/scan-suffix-nested-quantifier-observations.json)
matches 155 inputs across 13 grammars. It covers optional and repeated
fragments inside nested delimiters, inline quantifiers, and calls that
wrap them. The replay checks exact diagnostics after incomplete delimiters,
including cases with a later complete delimiter, and compares models.
The [nullable nested suffix replay](../fixtures/xtext/terminal-delimiters/scan-suffix-nested-nullable-observations.json)
adds 216 inputs across 23 grammars. It corrects nine diagnostics by carrying
a fragment return through grouped, called, and aliased delimiters when a
required continuation is inside the delimiter and the outer suffix is
nullable. The controls cover optional repetition, EOF, and literal U+FFFF.
The [inherited scan replay](../fixtures/xtext/terminal-delimiters/scan-suffix-inherited-observations.json)
matches 144 inputs across 13 child grammars. It covers effective fragment
overrides, calls qualified with `super::`, and inherited or rule-local hidden
terminals. The replay compares exact diagnostics and recovered models, plus
token ranges and hidden flags on 41 accepted inputs.
The [nullable call replay](../fixtures/xtext/terminal-delimiters/scan-suffix-nullable-call-observations.json)
matches six inputs for one executable required-call grammar. Seven companion
grammars pass Xtext validation and fail parser generation. Intersect's
admission results distinguish four admitted optional-call forms, two rejected
nullable repetitions, and one bounded recursive failure.

The [inherited rule-kind replay](../fixtures/xtext/terminal-overrides/README.md#inherited-rule-kind-diagnostics)
covers seven Xtext rejection diagnostics for incompatible overrides. The
NativeV82 compiler derives the message and authored range from the resolved
return identity and rule kind. The replay covers ordinary and inferred inputs.
The [mixed override replay](../fixtures/xtext/terminal-overrides/mixed-inherited-kind-observations.json)
matches the emission order, sources, ranges and messages of 18 diagnostics
across nine grammars with independent override, call or return-type errors.
The [parser fragment replay](../fixtures/xtext/terminal-overrides/README.md#parser-fragment-overrides)
adds 12 diagnostics and six executable inputs covering wildcard and typed
overrides. It records one validator exception in Xtext 2.38.0 for a
wildcard fragment replacing an inherited terminal.
The replay also covers six inputs for an entry named `Entry`, including a
grammar with a later `Model` rule. The oracle takes its raw parse from the
generated parser's default entry. [Oracle entry selection](../fixtures/xtext/datatype-fragments/README.md)

The [final override replay](../fixtures/xtext/local-rule-names/final-override-phase-observations.json)
compares 16 diagnostics across nine grammars with rule-kind, datatype and
linking errors. The final-rule check follows the effective inherited
declaration through the retained grammar chain.

The [deprecation chain replay](../fixtures/xtext/local-rule-names/deprecation-chain-observations.json)
checks 32 warnings and 25 model inputs. Implicit cross-reference spelling
now reports deprecation at the opening bracket when the effective
`ID` declaration is deprecated.

The [non-entry instantiation replay](../fixtures/xtext/inferred-feature-types/rule-instantiation-observations.json)
matches six warning records and 17 model inputs across eight executable
grammars. The warning uses the authored rule name span and the resolved
object rule's declaration. Entry warnings remain separate.
The [instantiation type replay](../fixtures/xtext/inferred-feature-types/instantiation-type-observations.json)
adds eight warnings and 15 model inputs across eight grammars. It checks
aliased return types, inherited rules, and the authored name span of a
guarded rule after Boolean parameter lowering.
The [shadowed rule replay](../fixtures/xtext/inferred-feature-types/shadowed-instantiation-observations.json)
adds three parent-source warnings and eight model inputs across four
grammars. The warning check uses the parent rule body and the return
category verified during override checking.

The [rule naming replay](../fixtures/xtext/inferred-feature-types/rule-naming-observations.json)
matches eight warnings and 11 model inputs across eight grammars. It
checks lowercase terminal declarations, terminal fragments, and the
case-sensitive warning for a rule named `super`. The replay covers
escaped names and the two warnings at the same span on a terminal named
`super`. The inherited case runs through ordinary and inferred compilation.

### Remaining known gaps

| Area | Status and evidence |
| --- | --- |
| Maintained dependency behavior | **In integration review.** The [paired integration](#integration-review) pins the published Model candidate for deferred opaque conversion, typed assignments, reference occurrences, isolated UTF-16 strings, crossed generic containment and links, and generic opposites. The [local paired branches](#current-local-paired-branches) record the original revisions. [Detailed gap register](#parity-and-release-gap-register) |
| Grammar admission across validation phases | **Remaining coverage gap.** The first-rule replay covers unresolved return classifiers, clean and rejected parents, and malformed return clauses at EOF. The missing-terminator replay matches 290 diagnostics in fixture order across 32 rejected grammars and models from two repaired grammars. The admission replay matches Xtext emission order across 34 checked grammars, including eight inherited-return and 15 mixed hidden-list grammars. The 80-grammar metamodel replay matches all diagnostic messages and ranges, with 73 exact sequences and seven same-span ties. The linking walk replay covers 573 diagnostics across 89 grammars and closes the identified mixed-link, positional-argument, and missing-dependency ordering differences in that sample. Import and generated-package collisions have dedicated replays. Four mixed-fault controls compare annotation and rule-body validation in authored order. Additional combinations of malformed syntax, unresolved classifiers, and grammar inheritance remain open. [First-rule replay](#first-rule-fragment-diagnostic-range), [Return-clause recovery replay](#return-clause-recovery-at-hidden-clauses-and-end-of-file), [Inherited return recovery](#inherited-return-recovery), [Admission emission order](#admission-diagnostic-emission-order), [Metamodel collision replays](#duplicate-metamodel-imports) |
| Parser decisions, diagnostics, and constructed models | **Staged diagnostic fix and remaining coverage.** The recursive parser-fragment replay covers 22 previously divergent inputs across compact and document modes. The repeated recursive arm extends coverage with 128 inputs across four grammar configurations. The recursive continuation replay adds 153 comparisons across 11 configurations and fixes the displayed rejection token in bounded backtracking choices. A further 117 comparisons across nine configurations verify the same behavior with case-insensitive keywords. Additional hidden-token, lookahead, recursive parser, and recursive terminal combinations remain unqualified. Forwarded fragment assignments add 64 model comparisons across four generic datatype grammars on the staged pair. The earlier Model pin `11c3399` dropped null members in the nullable applied-list grammar. Other provider and grammar combinations remain unverified. Keep independent non-Pilot grammars in these checks. [Recursive choice reproducers](../fixtures/xtext/parser-lookahead/README.md#recursive-choices-with-hidden-token-scopes), [Detailed gap register](#parity-and-release-gap-register), [Differential corpus](../fixtures/compatibility/upstream/xtext/README.md) |
| Nullable repetition | **Observed termination difference.** Some Java runs time out or exhaust the heap. Intersect reports a non-consuming repetition and stops. Preserve the recorded limits and outcomes. [Nullable repetition controls](../fixtures/xtext/prediction/scoped-empty-repeat-admission-observations.json) |
| Unordered group declaration budget | **Host grant required.** The unchanged openHAB Sitemap grammar exceeds the default limit of 128 during lowering. It admits at 224 declarations, including 177 generated rules for 18 unordered groups and their members. The shared replay uses that grant. [Sitemap conformance](../fixtures/compatibility/upstream/openhab-sitemap/README.md) |
| Oracle generation and compilation | **Executable baseline unavailable.** The recorded recursive-terminal and grouped-negation controls include generation failures. Seven nullable-fragment grammars and one three-level scan pass validation and fail generation. Fourteen scoped-fragment grammars fail generated Java compilation. Retain the failure stage and compare executable companion grammars where available. [Detailed gap register](#parity-and-release-gap-register), [Recursive commitment replay](#recursive-terminal-commitment-replay), [Nullable-fragment observations](../fixtures/xtext/terminal-delimiters/scan-suffix-nullable-call-observations.json), [Nested delimiter observations](../fixtures/xtext/terminal-delimiters/scan-suffix-nested-delimiter-observations.json) |
| Pilot lifecycle and raw reads | **Staged fix and remaining differences.** The explicit completed-model redefinition lookup matches all 26 tested stored targets and fresh lookups. Additional completed-model scopes remain unqualified. The rebuilt Pilot library matches effective reads across the 35 projected fields. Raw reads still differ where Pilot marks values unset. Two fresh `InsideOf` fragment lookups change after Pilot validation setup, with stored targets matched at construction. [Effective scalar reads](#effective-scalar-reads-on-the-rebuilt-pilot-pack), [Pilot lifecycle and integrated replay](../fixtures/native-pilot/v1/README.md#pilot-validation-and-fragment-lookup) |
| Release qualification | **Open release gates.** The exact Model revision restores locally, and the ten-manifest and four-lockfile rehearsal passed dependency resolution. The latest extracted archive passed offline native, WASM, and Rust 1.88 consumer checks. Normalized Cargo packages also passed local registry rehearsal. Canonical publication and fetchability, qualification of the final canonical checkout and published packages, and Windows CI remain open. [Local release rehearsal](#canonical-dependency-and-local-release-rehearsal), [Latest paired and extracted qualification](#recursive-choice-qualification), [Release gates](#remaining-release-gates) |

The default generated Xtext adapter sorts diagnostics by serialized JSON.
Earlier admission entries describe the order in those fixtures. The raw
validation replay captures the resource validator's emission order before
that sort. Message, source, range, and rejection comparisons still apply
to both sets of evidence. [Raw order evidence](#hidden-list-admission)

### Twelve-hour closeout criteria

1. Freeze the qualified Text and Model pair for the handoff and attach its
   identities and replay results. Track canonical fetchability, clean-checkout
   qualification, and Windows CI as open until each has a recorded result.
2. Use the remaining time for reproducible mismatches. Replay fixes through
   their public entry points on native Rust and zero-import WASM with Java
   unavailable. Include independent non-Pilot controls in the final run.
3. At the deadline, record the exact candidate, passed checks, and remaining
   gaps in this register. Keep the all-grammar objective open while those
   gaps remain. Scope the support statement to the recorded comparisons.

### Integration review

The paired integration ports the Text continuation at `c2df6de` onto the
current parity integration and uses the published Model commit
`ade72166fe14c5874d4730fe1ec726c5be4bd3a0`.
The handoff below records the earlier candidates and their results.
[Model integration](https://github.com/mercurio-labs/intersect-model/pull/27),
[Text parity integration](https://github.com/mercurio-labs/intersect-text/pull/7)

### November 30 parity handoff

The Text branch for review is `codex/xtext-parity`. Its tested code and
fixtures are at `74d91811ea6dccf8a6a953a3bc9e388ac0a5ce2b`. It uses the
GitHub-resolvable Model pin `11c33990a50cb4074d4f97619687a6b33358e560`.
The native Text suite passed 1,146 tests with two ignored, and all 212
shared tests passed in zero-import WASM. The latest two mixed-recursion
replays cover 50 executable cases. They compare accepted and recovered
models, parser diagnostics, and UTF-16 ranges against Java Xtext 2.38.0.
[Recursive terminal recovery](#recursive-terminal-recovery-in-parser-continuations)

For local continuation, `codex/xtext-parity-paired` at
`c2df6de970de4b970fd940b9a489925406995dad` uses the staged Model revision
`319b9b96886b20870036d2befb8c34983d613c80`. The focused mixed-recursion
replays pass on that pair in native Rust and zero-import WASM. The staged
Model revision was still unavailable at the canonical GitHub URL on
November 30. The local pair can be restored using the recorded
[dependency checkout instructions](#current-local-paired-branches).

This checkpoint leaves all-grammar parity open. The
[gap register](#remaining-known-gaps) tracks staged Model behavior,
grammar-admission and parser coverage, generator limits, the Pilot
lifecycle and raw-read differences, and release qualification. Unchanged
Sitemap still requires a host declaration grant of 224. Java remains
confined to the comparison harness.

### Java assumptions check

Use Java Xtext as the differential oracle. Check that the Rust path derives
its decisions from the grammar, model declarations, and explicit providers.
The DOT grammar's opaque parser rule named `ID` is a regression control for
assuming Java's conventional rule names imply conversion behavior. Replay
it with the recorded dependency pair and run native and zero-import WASM
with Java unavailable. Record grammar-specific assumptions uncovered by the
review alongside the affected fixture. In the branching predicate replay,
the pinned generator's table cutoff affects only which token the diagnostic
names. The Rust predictor still selects arms from the compiled grammar.
Xbase library discovery, overload resolution, and type inference remain
open host integration work. [Java runtime boundary](#java-runtime-boundary)

The standalone and argument-linking replay used the Rust rule declarations
and the original source spans to report errors. The guarded native and
zero-import WASM checks also exercised the DOT opaque rule named `ID` and
the declared parser rules that share names with Common Terminals. The
profiles use the resolved declarations and selected providers in both cases.

### Protobuf guarded declaration budget

Before the fix, native `DocumentLanguage::analyze_sources` using NativeV82
and `EvaluationLimits::workbench()` exhausted its 100,000-step grant on five
of 56 additional inputs for the unchanged Protobuf grammar. The other 51
matched syntax messages and UTF-16 ranges from Java Xtext 2.38.0.
[Unchanged grammar](../fixtures/compatibility/upstream/google-protobuf-dt/Protobuf.xtext)

```protobuf
extend Base { optional group Group = 1 { option named = 2 [deprecated = true]; } bytes kept = 99; } message After {}
extend Base { optional group Group = 1 { option option = 2 [deprecated = true]; } bytes kept = 99; } message After {}
extend Base { group group = 1 { option option = ; bytes three = 3; } bytes kept = 99; } message After {}
message M { oneof Options { group group = 1 { option option = ; bytes three = 3; } bytes kept = 99; } }
extend Base { group group = 1 { option option = 2 [deprecated = ]; bytes three = 3; } bytes kept = 99; } message After {}
```

Xtext emits no syntax diagnostics for the first two inputs. For the third
and fourth it emits `no viable alternative at input ';'` and
`no viable alternative at input '='`. The respective half-open UTF-16
ranges are `[32, 38)` and `[39, 45)` for the third, and `[46, 52)` and
`[53, 59)` for the fourth. For the fifth it emits
`no viable alternative at input ']'` at `[64, 65)`.

`IndexedElement` and `GroupElement` accounted for the largest repeat
charges because the parser verified the same grammar subgraphs on several
visits. NativeV82 retains up to 32 successful, context-independent completion
proofs per resource and charges for reuse and subsequent parse work.
The differential replay now matches all 56 syntax results and constructed
or recovered graphs under the default 100,000-step grant on native Rust
and zero-import WASM. The full 227-case replay passes with installed Ecore
and with explicit Ecore on the isolated Model patch. The guarded Intersect
replays made no JVM calls. [Protobuf observations](../fixtures/compatibility/upstream/google-protobuf-dt/observations.json)

### Web archive regression checks

The V60 archive replay again returns the original one-byte location for
`Grammar requires a rule` in the empty inherited grammar. Recovering
admission continues to use authored token ranges. The Web replay checks
the 240 frozen ordinary requests and four inferred requests on zero-import
WASM. [Frozen V60 fixtures](../fixtures/xtext/contextual-first-rule/native/)

The case-insensitive inferred archive control declares the Ecore import
needed for its assigned keyword's string type. Xtext 2.38.0 refuses
generation without that import and constructs `name = "GRAPH"` for input
`GRAPH` with it. The Web control checks the same value after both import
routes rebuild the archive and analyze the document.
[Archive control](../crates/intersect-web/tests/durable_document.rs)

### Closeout schedule

| Window | Work and exit condition |
| --- | --- |
| Hours 0–2 | Freeze the last verified staged baseline and record the Text sources, Model revision, lockfile, and oracle version. Confirm which checks belong to that pair. |
| Hours 2–7 | Prioritize reproducible differences in executable grammar admission, parsing, and construction. Accept a change into the handoff candidate when the pinned oracle and focused native Rust and WASM replays agree. Preserve reproducers for failures and blocked comparisons. |
| Hours 7–10 | Qualify the final local pair on native Rust and zero-import WASM with Java unavailable to both runtimes. Record any release gate awaiting canonical dependencies or CI. Scope the support statement to the verified Pilot and independent non-Pilot comparisons. |
| Hours 10–12 | Hand off the last verified pair, its evidence, and the residual gaps. Record checks that failed or could not run. The closeout ends this investigation window. The all-grammar parity goal stays open while any required evidence or confirmed difference remains outstanding. |

### Verified in the closeout candidate

The November 29 staged Text and Model pair at Model revision
`319b9b96886b20870036d2befb8c34983d613c80` matched 8,211 fresh Xtext self-host
rows plus independent typed-assignment, reference, and date controls on
native Rust and zero-import WASM. The same pair matched construction on all
100 unchanged Pilot resources and diagnostics across 76 controls and 94
library resources. The staged build passed 1,142 native tests with two
ignored and all 208 shared zero-import WASM controls. The guarded Intersect
runs invoked no Java. [Candidate identities and replays](#12-hour-handoff)

#### Pilot requalification after grammar recovery

The staged host rebuilt the pack from all 104 exact Pilot sources after the
unordered-member, predicate, operator, and current-object diagnostic changes.
Fresh Xtext 2.38.0 admission reported zero resource and validation errors for
the three unchanged grammars. The rebuilt pack matched the retained Pilot
construction observations for six examples and 94 library resources, with
112,174 paired objects, 308,360 selected scalar reads, and 19,266 authored
reference targets. The strict diagnostic comparison matched 76 controls and
94 library resources, including seven syntax rejections, 44 link diagnostics,
and 64 semantic issues with their ranges. The completed-model scope replay
reproduced all 26 recorded reference observations.

All three projections were byte-identical on native Rust and zero-import
WASM. The Intersect runs made no Java calls. The staged Text source identity
is `6fb59554abf4807ec3a3e7dc61f46e9f50a39afdfee89ac9de0b62853ff81083`,
Model revision is `319b9b96886b20870036d2befb8c34983d613c80`, and the host
lock SHA-256 is `d272d15382546072694c7525fb6c0d3a46157ee7b9399f82740faa8f0b5c46ac`.
The pack SHA-256 is `74b5c24638cd3eefa0cdd6b156d0a22bcaf8706261986187f0f229d944482831`.
The [Pilot corpus and harness](../fixtures/native-pilot/v1/README.md) record
the source pins, comparison commands, and host boundaries.

#### Canonical dependency and local release rehearsal

The canonical Model repository resolves the maintained pin and `develop`.
Its `develop` tip is `de57edca73ab9302f20516e5171aa4c6c5d13267`, the base of
the three staged Model commits. A lookup of the qualified candidate revision
returned no commit for that SHA. [Canonical Model base](https://github.com/mercurio-labs/intersect-model/commit/de57edca73ab9302f20516e5171aa4c6c5d13267)

The three-commit Git bundle restores candidate revision
`319b9b96886b20870036d2befb8c34983d613c80` and tree
`b56475d0fac16e080181e86f54d0470bbf6fdea2` into a separate repository
containing only the prerequisite history. Bundle verification and Git
object checks passed. The bundle SHA-256 is
`19728f1bcd91c8ba817bbc989a65370a9a9e8ce49706fb68b180010b69fd2716`.

An isolated Text workspace pointed all ten affected manifests at that
restored repository. The workspace and three standalone lockfiles resolve
both Model and build-support to the exact bundle revision. Twelve locked
Cargo dependency graphs passed across macOS ARM64, `wasm32-unknown-unknown`,
and Windows MSVC target filters. The Windows build and API contract CI
checks remain open.

The Text sources used for the Pilot rebuild also passed the paired replay
against 8,211 fresh Xtext self-host observations, 44 typed-assignment inputs,
18 reference-occurrence controls, 12 cross-resource reference-list controls,
and 32 date policy cases. Native Rust and zero-import WASM returned identical
projections with Java unavailable to either runtime. Text crate SHA-256 is
`ab0b8ea920c8b9765954855ff52d1203aa862567f6a3677e4f800995b6dc314f` and the
paired projection SHA-256 is
`55d5b2eba4a0cbbb618efa35725cef6da12a3cdff9f5ee6627a258b52088e142`.

#### Isolated local package qualification

The first extracted Text build failed on Rust 1.88 because a diagnostic-only
alias recovery arm used a let chain in a match guard. The arm now uses a
stable guard and preserves the same alias fallback and error. The maintained
grammar-admission replay passes after the change.

The release stager prepared a vendored archive from local Text snapshot
`e02a0f6340dce65a7f38d491d4a7fdbb5c8a293c` and restored Model revision
`319b9b96886b20870036d2befb8c34983d613c80`. The archive SHA-256 is
`0495556de6ed999391788cf6c30c5f5fb07acb9205c9985b87e35b92c0c4c9bb`.
The staging receipt records 1,889 source inputs and 4,087 vendored files.
Both recorded source roots were unavailable during offline verification of
the extracted archive. Rust 1.88.0 checks passed for the Model-only and
Text-only consumers on macOS ARM64 and `wasm32-unknown-unknown`.
Both extracted consumers passed strict Clippy, native tests, and WASM
execution on Rust 1.99.1. The extraction audit verified 1,919 files and
1,908 literal input references with zero escapes. The verifier confirmed
that both source roots and Java were unavailable.
The catalog test now embeds its five fixtures as literal packaging inputs.
The separate old-parse-path guard scans sibling workspace crates and passes
in the maintained checkout. It requires the workspace layout. The extracted
Text suite passed 1,141 tests with two ignored when scoped to exclude that
workspace scan. The full extracted run recorded only the workspace scan
failure.

The refreshed local candidate freezes Text at
`9b09eaee6d9c63cd298450280862383acb954e8c` with the same Model revision
`319b9b96886b20870036d2befb8c34983d613c80`. It includes the first-rule
diagnostic fixes and the 128-input recursive-terminal continuation replay.
The vendored archive SHA-256 is
`6d9fe91d7ff05ec6908e07bcd515ac9d45eab0c9ea530859c06bfd4db212368d`.
The refreshed stage records 1,894 source inputs and 4,087 vendored files.
All twelve locked dependency graphs resolve Model and build-support at that
revision. The extracted Model-only and Text-only consumers pass Rust 1.88.0
checks on macOS ARM64 and `wasm32-unknown-unknown`.
The extracted consumers pass strict Clippy, native tests, and WASM execution
with both recorded source roots and Java unavailable. The input audit checks
1,924 staged files and 1,913 literal references with zero escapes. The
standalone Text suite passes 1,141 tests with two ignored and the workspace
scan filtered out. The refreshed source pair passes all 208 shared tests in
zero-import WASM.
The refreshed source pair also rebuilt the Pilot pack from 104 verified
inputs. Fresh Xtext 2.38.0 admission reported zero errors for all three
unchanged grammar sources. Native Rust and zero-import WASM emitted
byte-identical projections with Java unavailable. The construction replay
matched 112,174 object paths and classes, 308,360 selected scalar reads,
and 19,266 authored reference targets across 100 unchanged resources.
The validation replay matched 76 controls and 94 library resources, including
seven syntax rejections, 44 link issues, and 64 semantic issues with exact
ranges. The pack SHA-256 is
`b07aa2ef384a8eb154f9e73ecd9fe0ab4ce540985287e61093b8e50482ba5622`.
The construction projection SHA-256 is
`7472cafb304bc49cd3a8c774c91e1bc33473f67b547aa063099777383deda6b8`
and the validation projection SHA-256 is
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.

The refreshed pair also passed the non-Pilot replay on native Rust and
zero-import WASM with Java unavailable at runtime. The harness generated
8,211 fresh Xtext self-host observations and checked 44 typed-assignment
inputs, 18 reference-occurrence controls, 12 cross-resource reference-list
controls, and 32 date policy cases. Both targets reproduced the earlier
combined projection byte for byte with SHA-256
`55d5b2eba4a0cbbb618efa35725cef6da12a3cdff9f5ee6627a258b52088e142`.
The refreshed Text crate SHA-256 is
`3f681d037fd3ace8514884f6d5e66e4d2f1ee7603c9af81deb5c2e901b141709`.
The replay lock SHA-256 is
`f9035bafccf71e0ca12058a27dec12985de356b08d0f6549e8d828de18dec2d5`.
[Paired verifier](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

#### Final local handoff candidate

The closeout archive freezes Text at `517b8e033252d860975d0c5895345f011cc046c2`
with Model at `319b9b96886b20870036d2befb8c34983d613c80`. Its SHA-256 is
`0973fd2cec2fa25bc7076dcb65b66b12d790e73d14f55e39038ecea6dd32e550`.
This pair includes the EOF and first-rule recovery replay of 99 ordered
diagnostics across 22 rejected grammars, plus 470 runtime inputs across
recursive terminals and nullable call returns under default and configured
lookahead.
[First-rule recovery](#first-rule-fragment-diagnostic-range),
[Recursive terminal recovery](#recursive-terminal-recovery-in-parser-continuations),
[Default nullable calls](../fixtures/xtext/parser-lookahead/nullable-call-return-observations.json),
[Configured nullable calls](../fixtures/xtext/parser-lookahead/configured-nullable-call-return-observations.json)

The extraction audit verified 1,928 files, 1,917 literal references, and
4,087 vendored files with zero escapes. All eight offline verification
checks passed with both source roots and Java unavailable. The standalone
Text suite passed 1,141 native tests with two ignored and the workspace
scan filtered out. The pair passed all 208 shared tests in zero-import WASM.
All four Rust 1.88 consumer checks and all 12 locked dependency graphs passed.

Fresh Xtext admission reported zero errors for all three unchanged Pilot
grammars. The rebuilt pack used 104 verified inputs. Native Rust and WASM
produced byte-identical projections and reproduced the preceding strict
Java comparison results. The construction replay covers 100 resources,
112,174 object paths and classes, 308,360 selected scalar reads, and 19,266
authored reference targets. The validation replay covers 76 controls and 94
library resources, including seven syntax rejections, 44 link issues, and
64 semantic issues with exact ranges. The pack SHA-256 is
`0484e8920ad1025a6bf44989d5f5ac1360f05343ca8ac00a1a36a815a57d00da`.
The construction and validation projection SHA-256 values are
`c8c5e83832018c0d2f6bc14c9c9c97f1e4d22681f51033d9d674f89124b97765`
and `d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.

The independent non-Pilot replay generated 8,211 fresh Xtext self-host
observations and repeated the typed-assignment, reference-occurrence,
cross-resource, and date controls. Both targets reproduced the preceding
projection SHA-256 `55d5b2eba4a0cbbb618efa35725cef6da12a3cdff9f5ee6627a258b52088e142`.
The Text crate SHA-256 is
`4675a3dcc56051030c6839dffefda57019eb32c27ca1b3599ebac32ae65a2820`.
The pinned JVM ran the oracle only. The additional known gaps and release
gates are recorded [above](#remaining-known-gaps).

#### Post-handoff paired qualification

Local Text revision `9bb7dd87ce74b64e886384af6227ae6de3d554c7` carries the
return-clause and metamodel admission fixes with the staged Model revision
`319b9b96886b20870036d2befb8c34983d613c80`. The source bundle restored the
exact Text revision and has SHA-256
`a27dbde9889845f4691bed58791739258bf89563b47da2fb07b312d0be78e017`.
The shared replay adds 398 ordered diagnostics and UTF-16 ranges across
104 rejected grammars and compares four accepted and recovered models
from two executable grammars.
[Admission replays](#first-rule-fragment-diagnostic-range),
[Generated packages](#empty-generated-packages)

The isolated pair passed 1,142 native tests with two ignored, 208
zero-import WASM tests, strict Clippy, and Rust 1.88 library checks on
macOS ARM64 and `wasm32-unknown-unknown`. Twelve locked dependency graphs
resolved the intended Model revision. The JVM ran only the oracle.
The independent non-Pilot replay matched 8,211 fresh self-host observations,
44 typed assignments, 18 reference occurrences, 12 cross-resource reference
lists, and 32 date controls. Its native and WASM projection reproduced SHA-256
`55d5b2eba4a0cbbb618efa35725cef6da12a3cdff9f5ee6627a258b52088e142`.

The new Pilot pack used 104 verified inputs. Fresh Xtext admission passed
for all three unchanged grammars. Native Rust and zero-import WASM
produced byte-identical outputs for each replay and reproduced the strict
comparisons against the retained Java observations. Construction covered
100 resources, 112,174 object paths and classes, 308,360 selected scalar
reads, and 19,266 authored reference targets. Validation covered 76
controls and 94 library resources. The Pilot pack SHA-256 is
`f7ddacfca695e0c7a18fbb777c4a8624a445f646ddad63229c56ac6b66462b90`.
The [extracted archive checks](#post-handoff-extracted-archive-qualification)
cover this same pair. Canonical fetchability, final canonical
checkout qualification, and Windows CI remain open.

#### Post-handoff extracted archive qualification

The vendored local archive for Text
`9bb7dd87ce74b64e886384af6227ae6de3d554c7` and Model
`319b9b96886b20870036d2befb8c34983d613c80` has SHA-256
`b7e5c35dd50deb1eea17012c70e960803c96b425a9e220b71f259870ed4baeb4`.
It retains the full evidence corpus. Extraction audited 7,814 packaged
files, 1,923 literal input references, and 4,087 vendored files with zero
path escapes. The six new conformance fixtures match the Text source
bundle byte for byte.

The Model-only and Text-only consumers passed all eight offline checks
with both recorded source roots and Java unavailable. Rust 1.88.0 library
checks passed for both consumers on macOS ARM64 and
`wasm32-unknown-unknown`. The standalone Text suite passed 1,141 tests,
including the new admission and model controls, with two ignored. The
workspace-layout scan was excluded from the standalone run and passed
in the matching source checkout. Canonical and registry release
qualification remain open.

#### Returning parser choices on the staged pair

Text revision `db70ce4d980038286245af773b6edb25b0fffe02` pairs the latest
returning-choice fixes with Model `319b9b96886b20870036d2befb8c34983d613c80`.
The source bundle restored the exact Text revision and has SHA-256
`6511000724ed7618a87fee6d32bc4e6097121edceb1e7a26f8a1e2cae9768856`.
Both compilation paths replayed 517 inputs across 28 executable grammars,
including 211 accepted models, 117 recovered models, 189 rootless
rejections, and 306 exact diagnostics.
[Three-arm replay](../fixtures/xtext/parser-lookahead/three-arm-nullable-call-return-observations.json),
[Multiple returning calls](../fixtures/xtext/parser-lookahead/multiple-returning-call-observations.json),
[Scoped final arms](../fixtures/xtext/parser-lookahead/scoped-final-arm-observations.json)

The pair passed 1,142 native tests with two ignored, 208 zero-import WASM
tests, strict Clippy, and Rust 1.88 library checks on macOS ARM64 and WASM.
All twelve locked dependency graphs resolved the intended Model revision.
The independent non-Pilot replay matched 8,211 fresh Xtext self-host
observations and reproduced the earlier combined native and WASM projection.

Fresh Xtext admission passed for all three unchanged Pilot grammars. The
rebuilt pack covered 104 verified inputs. Native Rust and zero-import WASM
produced byte-identical construction and validation projections, and both
matched the retained strict Java comparisons. The pack SHA-256 is
`8d54fcd838a68034b984e71e5c1c9c726a21dba54072ee2d1d3fed9a286fb8a5`.
Intersect made no JVM calls. The earlier full-evidence vendored archive
covers the preceding Text revision. The registry-layout archive below
covers this pair.

#### Returning parser choices in extracted packages

The registry-layout archive has SHA-256
`6cec2fde7cb59f8a24171560e3f7d985325edb73c47641efbf17434e2ac2af0a`.
Extraction preserved all three runtime parser fixtures byte for byte.
The verifier audited 1,937 packaged files, 1,926 literal inputs, and
4,087 vendored files with zero escaping inputs. With the staging source
roots unavailable and Java off PATH, all eight Model-only and Text-only
checks passed, including strict Clippy, native execution, and zero-import
WASM execution. Four Rust 1.88 consumer checks passed across macOS ARM64
and WASM. The extracted Text suite passed 1,141 native tests with two
ignored. The workspace-only source scan passed in the paired checkout.

Cargo packaged and verified build support, Model, and Text in dependency
order using a local directory source for the unpublished companion crates.
Fresh exact-version consumers resolved dependencies from the normalized
crate payloads without path patches and passed native and zero-import WASM
execution. The Text crate has SHA-256
`0dd142348fa8f8d7f56a4c746010183b069aa171bd822d783ccb912b6c8ba785`.
Canonical publication and fetchability, qualification from the final
canonical checkout and published packages, and Windows CI remain open.

#### Recursive choice qualification

Text `e1376cf929e20e9a2f3a6b6c4f21f85297cd4053` pairs the recursive-choice
diagnostic fix with Model `319b9b96886b20870036d2befb8c34983d613c80`. The
source bundle restored the exact Text revision and has SHA-256
`68171206b65be74904a03a8f4ef9288ecc33ab582edecde78ba6e06e5204f8a9`.
The shared regression matched all 80 inputs through both compilers on
native Rust and zero-import WASM. The paired tests passed 1,143 native
tests with two ignored, all 209 shared WASM tests, and strict Clippy. Rust
1.88 library checks passed on macOS ARM64 and WASM.
[Recursive choice replay](../fixtures/xtext/parser-lookahead/README.md#recursive-choices-with-hidden-token-scopes)

Fresh Xtext admission passed for the three unchanged Pilot grammars. The
pack rebuilt from 104 verified inputs. Native and zero-import WASM
construction outputs were byte-identical and matched the fresh Java
projection for 2,348 example objects and 109,826 library objects. All
19,266 compared reference targets matched. Native and WASM validation
outputs were byte-identical and matched the fresh Java diagnostics and
ranges for 76 controls and 94 library resources. The comparator matches
validation issue multisets. Two Java controls returned the same issues in
a different order on the fresh run. The pack SHA-256 is
`ae82b16d3456c978e7ac103fbfe40f410bfecb18d12dbd41c360aea467844411`.

The independent replay matched 8,211 fresh Xtext self-host observations.
Its combined native and WASM projection retained the earlier digest.
Java served the oracles and no JVM calls were observed from Intersect.

The extracted registry-layout archive has SHA-256
`e522046cd11fe832a0f954c517ceac39c9a9237e815d7aa468125cdd4e971e47`.
It preserved the new fixture byte for byte and passed its focused native
replay. The verifier audited 1,938 packaged files, 1,927 literal inputs, and
4,087 vendored files with zero escaping inputs. All eight offline Model-only
and Text-only consumer checks passed with the staging source roots unavailable
and Java off PATH. The normalized Cargo package rehearsal above covers the
preceding Text revision. Canonical publication, clean-checkout verification,
and Windows CI remain open.

#### Inherited return recovery

The pinned Xtext oracle reports 27 errors across eight rejected grammars. The controls place incomplete return headers, missing rule
bodies, and unresolved hidden rules in either the parent or the child.
When the parent's explicit return type cannot resolve, the child also
reports an error on the override's return type. Intersect now preserves
the incomplete declarations for diagnostic linking. These declarations
still fail admission.

The repaired grammar generates and runs in Xtext. It exercises a
constructed model, a recovered model, and a rootless rejection. The shared
regression compares all nine grammars through the ordinary and inferred
compilers, including the diagnostic source and authored UTF-16 range.
The fixture retains the original comparison order and the independently
captured Xtext emission order. The staged phase-order fix matches the raw
sequence on all eight rejected grammars.
[Inherited return observations](../fixtures/xtext/grammar-admission/inherited-return-recovery-observations.json)

The inherited return fix is captured in Text
`0ab7d12968a36838482bf7fe9ef3cc0383519a26` with Model
`319b9b96886b20870036d2befb8c34983d613c80`. The clean paired checkout
passed the admission replay. The source bundle SHA-256 is
`547953d26a7256457bfd7b5619dd4d48cd3c2370d69c6af0e6a243f32a3d5458`.

#### Hidden-list admission

Text `01df832a065d33b40dae332b4c8fccc5abf43874` pairs the hidden-list fix
with Model `319b9b96886b20870036d2befb8c34983d613c80`. The source bundle
restored the same revision and resolved the intended locked dependencies
for macOS ARM64 and WASM. The bundle SHA-256 is
`ba1c7ece22317d0aedd1aa3f155f1aca0571cbb669990dd459fdb7fdd5bfed6c`.

The hidden-list replay matches 14 existing grammar refusals and 28 runnable
inputs. The 15-grammar matrix matches all 47 diagnostic messages and ranges.
Direct Xtext capture matched Intersect's emission order on 13 grammars
at that revision. The staged phase-order fix also matches the two
grammars that combine hidden-list linking with an unresolved return type
or a syntax error.
[Mixed hidden-list observations](../fixtures/xtext/terminal-overrides/README.md#mixed-hidden-list-diagnostics)

#### Admission diagnostic emission order

The compiler retains parse errors separately from later rule checks and
emits them before linking. Hidden-list references are linked on their
owning grammar or rule before visiting contained type references. Both
NativeV82 compilers match the raw Java order on all 15 mixed hidden-list
grammars, the eight inherited-return refusals, and 11 additional predicate
and recovered-current controls.

The metamodel replay compares 80 rejected grammars across both Intersect
compilers. Empty generated packages and duplicate namespace declarations
are reported during validation in declaration order. Missing type fallbacks
are reported during linking. In inference, generated-package creation
failures follow declaration order and action type failures precede
assignment inference failures. The replay compares the exact sequence in
73 cases and permits tied diagnostics to exchange places within the same
contiguous source span in seven cases. Fresh Xtext captures showed that the
tie order can vary between runs. All 80 cases match diagnostic messages
and source ranges.

Rule calls, classifier references, and parameter links now emit diagnostics
in the same authored linking walk. Each call links its target before its
arguments, and each argument links its parameter before its value expression.
Authored annotation and rule-body validation runs after linking and inference.
The 89-grammar replay requires exact raw order and compares 573 diagnostics.
It includes the missing-dependency control, all three previously divergent
metamodel controls, and `ProofReturnContinuation21`. Three new controls cover
mixed named and positional arguments and boolean expressions with unresolved
references.

The rule validation replay matches all 22 diagnostics across four new
mixed-fault controls. Annotation and rule-body validation interleave in
authored order, after grammar and metamodel checks. The controls include
an annotation before or after current-object errors, an override on the
same rule as a current-object error, and an empty keyword later in the
same body.
[Mixed-fault validation controls](../fixtures/xtext/grammar-admission/duplicate-metamodel-import-observations.json)

Fragment placement runs with the other first-rule checks after linking and
inference and before metamodel and rule validation. Both compilers now match
the raw order on all 19 fragment controls.
[Argument linking](../fixtures/xtext/grammar-admission/malformed-rule-argument-observations.json),
[Annotation linking](../fixtures/xtext/grammar-admission/mixed-annotation-linking-observations.json)

[Fragment body linking](../fixtures/xtext/grammar-admission/first-rule-body-linking-observations.json),
[Unresolved fragment returns](../fixtures/xtext/grammar-admission/unresolved-return-first-rule-observations.json),
[Recovered fragment returns](../fixtures/xtext/grammar-admission/return-clause-inference-recovery-observations.json)

The affected fixtures retain the raw Xtext order even when the assertion
compares only messages and ranges.
[Generated package collisions](../fixtures/xtext/grammar-admission/duplicate-generated-metamodel-observations.json),
[Imported package collisions](../fixtures/xtext/grammar-admission/duplicate-metamodel-import-observations.json),
[Empty packages](../fixtures/xtext/grammar-admission/empty-generated-metamodel-observations.json),
[Containment recovery](../fixtures/xtext/grammar-admission/recovered-containment-admission-observations.json),
[Alias recovery](../fixtures/xtext/grammar-admission/metamodel-alias-recovery-feature-observations.json),
[Alias collisions](../fixtures/xtext/grammar-admission/mixed-metamodel-alias-linking-observations.json),
[Missing dependency](../fixtures/xtext/grammar-admission/dependency-admission-linking-observations.json)

The inherited Ecore replay checks 26 grammar graphs. Implicit terminal and
parser datatype rules inherit their parent's Ecore import even when the
parent's model uses none of the standard classifiers. Explicit aliases
still resolve in the declaring grammar. The replay compares 16 constructed
models and 19 diagnostics, including datatype creation after an unresolved
terminal alias. The transitive controls cover datatype and terminal libraries,
terminal fragments, and a missing terminal type in a grammar with only a
named generated package. The new rejection controls also match Xtext's raw
diagnostic emission order. The expanded replay passes the focused native and
zero-import WASM checks on paired follow-up commit
`78551d4f8265de4cff5388dfedf899720dac2675` with Model
`319b9b96886b20870036d2befb8c34983d613c80`.
[Inherited Ecore observations](../fixtures/xtext/grammar-admission/inherited-ecore-scope-observations.json)

Five grammars with package-less parent libraries pass Xtext generation
and compilation. Their default standalone setup stops when a parent
validator has no registered EPackages. The oracle now initializes the
standard Xtext infrastructure and the generated entry injector directly.
The same generated default parser and resource loader then compare 15
inputs, including five valid models, empty input, and trailing input.
The Intersect comparisons include recovered models, exact messages and
UTF-16 ranges. [Package-less library observations](../fixtures/xtext/grammar-admission/package-less-library-observations.json)

The staged Text sources with Model `319b9b96886b20870036d2befb8c34983d613c80`
passed 1,143 native tests with two ignored, 209 zero-import WASM tests, and
strict Text Clippy. The native and WASM checks made no JVM calls.

Historical fixtures preserve comparisons for the remaining diagnostic
phases.
[Hidden-list replay](../fixtures/xtext/terminal-overrides/README.md#mixed-hidden-list-diagnostics),
[Inherited return replay](../fixtures/xtext/grammar-admission/inherited-return-recovery-observations.json)

An earlier admission replay covered 303 error messages and authored UTF-16
ranges across 82 rejected grammars. A separate Ecore import control compares the
constructed model after successful compilation. The mixed body, annotation, and inheritance
controls also compare the order recorded by the oracle fixture. The
maintained Model pin passed 1,142 native tests with two ignored, all 208
shared zero-import WASM tests, and strict Text Clippy.
[Independent linking observations](../fixtures/xtext/grammar-admission/independent-linking-diagnostics-observations.json),
[Mixed body and linking observations](../fixtures/xtext/grammar-admission/grouped-cross-reference-linking-observations.json),
[Alias observations](../fixtures/xtext/grammar-admission/mixed-metamodel-alias-linking-observations.json),
[Alias feature recovery](../fixtures/xtext/grammar-admission/metamodel-alias-recovery-feature-observations.json),
[Mixed annotation observations](../fixtures/xtext/grammar-admission/mixed-annotation-linking-observations.json),
[Inherited admission observations](../fixtures/xtext/grammar-admission/inherited-admission-linking-observations.json),
[Dependency admission observations](../fixtures/xtext/grammar-admission/dependency-admission-linking-observations.json),
[Rule recovery observations](../fixtures/xtext/grammar-admission/dependency-recovery-gap-observations.json),
[Rule boundary and datatype scope observations](../fixtures/xtext/grammar-admission/rule-boundary-and-datatype-admission-observations.json),
[Recovered containment observations](../fixtures/xtext/grammar-admission/recovered-containment-admission-observations.json),
[Rule boundary recovery observations](../fixtures/xtext/grammar-admission/rule-boundary-recovery-observations.json),
[Standalone rule boundary observations](../fixtures/xtext/grammar-admission/standalone-rule-boundary-observations.json),
[Rule argument observations](../fixtures/xtext/grammar-admission/malformed-rule-argument-observations.json),
[Rule argument validation observations](../fixtures/xtext/grammar-admission/rule-argument-validation-observations.json)

The staged admission build uses Model revision
`319b9b96886b20870036d2befb8c34983d613c80` and Text crate SHA-256
`75a34f36eeffcac16c7690b8c37f4c987c5539480c396a495b6093b7a5349e92`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. The guarded Intersect runs invoked no Java.
Fresh differential replay matched 8,211 Xtext self-host rows, 44 typed
assignments, 18 reference occurrence controls, 12 cross-resource reference
list controls, and 32 date policy cases on native Rust and zero-import WASM.
The replay lock SHA-256 is
`3b9816f8d07855122a490170590023eb36f350c0399a0e7f39b29cf14ceba856`.
[Paired replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The same staged build verified all 104 original Pilot source hashes and
rebuilt the library pack without Java. Fresh Xtext admission reported zero
resource and validation errors for all three original grammars. The native
and zero-import WASM projections were byte-identical. Construction matched
the previously compared Pilot projection on 100 resources, including
112,174 object paths and classes, 308,360 selected scalar reads, and 19,266
authored references. The rebuilt library cache key changed with the Text
snapshot. Validation reproduced the earlier Pilot comparison across 76
controls and 94 library resources, including all seven syntax ranges,
44 link ranges, and 64 semantic ranges. The pack SHA-256 is
`8410bed9a9e200e735f9a599c204d5732a3b4456af845e694f70538b2cbff45f`.
The construction projection SHA-256 is
`bf6178c1030551fd609b8ed6872333b1ee0c9b4ab8333e830b3a970cba8a3e8e`.
[Pilot replay](../fixtures/native-pilot/v1/README.md#construction-with-the-language-host)

The subsequent staged feature-recovery build uses the same Model revision
and Text crate SHA-256
`8f6492f1d4c2fe4ce4badd729e2e499c23fa54a4116a4a742b10bfdb86574b0c`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. Neither Intersect target invoked Java.
Its fresh paired replay matched 8,211 Xtext self-host rows, 44 typed
assignments, 18 reference occurrence controls, 12 cross-resource reference
lists, and 32 date policy cases on both targets. The Pilot pack and projection
digests above identify the earlier staged admission build.
[Paired replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The staged annotation build uses the same Model revision and Text crate
SHA-256 `a93640b24a2ae19683f21603d06c319ba1802b38fb53b419b848b4a97a2d99d9`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. Neither Intersect target invoked Java.
It repeated the fresh 8,211-row Xtext self-host comparison and the typed
assignment, reference, and date controls on native Rust and zero-import
WASM. [Mixed annotation observations](../fixtures/xtext/grammar-admission/mixed-annotation-linking-observations.json)

The staged inheritance build uses the same Model revision and Text crate
SHA-256 `0e13a6b583530fdc732be8b6d58e07b5730257d641fbdf1318c302269223c0fd`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. Neither Intersect target invoked Java.
It repeated the fresh 8,211-row Xtext self-host comparison and the typed
assignment, reference, and date controls on both targets. The Pilot pack
and projection digests above still identify the earlier staged admission
build. [Inherited admission observations](../fixtures/xtext/grammar-admission/inherited-admission-linking-observations.json)

The staged dependency-recovery build uses the same Model revision and Text
crate SHA-256 `1753eefd0fdde1f1b3c7971aaa4f36f1a11e4586ed250233ba29b3fcfb7cdc34`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. Neither Intersect target invoked Java.
It repeated the fresh 8,211-row Xtext self-host comparison and the typed
assignment, reference, and date controls on both targets.
[Dependency admission observations](../fixtures/xtext/grammar-admission/dependency-admission-linking-observations.json)

The same staged build verified all 104 Pilot source hashes and rebuilt the
Pilot pack. A fresh Xtext admission run reported zero errors for all three
original grammars. Native Rust and zero-import WASM produced byte-identical
construction and validation reports. Construction matched the retained
comparison across 100 resources, apart from the library cache key for the
rebuilt pack. Validation matched all 76 controls and 94 library resources.
The pack SHA-256 is `14ac533cd89cd65c7e52dae9d42920acb23bacb1eaa309a94033eb0c13697601`.
The construction projection SHA-256 is
`6f7ac3e996b9846fd49f3f6adc33eeb2c1ecb3d9b0cd441295851be89a9d11a8`.
[Pilot replay](../fixtures/native-pilot/v1/README.md#construction-with-the-language-host)

The subsequent rule-recovery build uses the same Model revision and Text
crate SHA-256 `46f8ae457b4cb83958f044f41c5eed497d33acbaf87b2a7a840b86465b5e8824`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. Neither Intersect target invoked Java.
Its fresh paired replay matched 8,211 Xtext self-host rows and the typed
assignment, reference, and date controls on both targets. The Pilot pack
and projection hashes above identify the earlier dependency-recovery build.
[Rule recovery observations](../fixtures/xtext/grammar-admission/dependency-recovery-gap-observations.json)

The staged rule boundary and datatype scope build uses the same Model
revision and Text crate SHA-256
`0d643552dadfb4745877e8315c923d4904d3fcb66fe5b53de32ef88dafe10281`.
It passed 1,142 native tests with two ignored, all 208 shared zero-import
WASM tests, and the fresh 8,211-row Xtext self-host, typed assignment,
reference, date, and resource lifecycle controls on both targets. The
maintained-pin build also passed its native and zero-import WASM suites
and strict Text Clippy. Neither Intersect target invoked Java. The Pilot
qualification above belongs to the earlier staged dependency-recovery
build.
[Rule boundary and datatype scope observations](../fixtures/xtext/grammar-admission/rule-boundary-and-datatype-admission-observations.json)

The staged containment-diagnostic build uses the same Model revision and
Text crate SHA-256
`6fcbba4e7a30ee0f567ef7addf35613467b6af038dbf064197a528f8b75debb7`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. Fresh paired replay matched 8,211 Xtext self-host rows and the
typed assignment, reference, opaque datatype, and date controls on both
targets. The compared projection SHA-256 is
`55d5b2eba4a0cbbb618efa35725cef6da12a3cdff9f5ee6627a258b52088e142`.
The Pilot pack and construction evidence above identify the earlier staged
dependency-recovery build.
[Recovered containment observations](../fixtures/xtext/grammar-admission/recovered-containment-admission-observations.json)

The staged rule-boundary build uses the same Model revision and Text crate
SHA-256 `0fc04399854038574dd1a2bc83aebe7e89765879de7ba9fd87f6b37f80b5a750`.
The Cargo-built native binaries passed 1,142 tests with two ignored, and
all 208 shared zero-import WASM tests passed. Both targets matched 99 new
diagnostics across 19 recovered grammars. The fresh paired replay matched
8,211 Xtext self-host rows and the typed assignment, reference, opaque
datatype, and date controls on both targets. [Rule boundary recovery observations](../fixtures/xtext/grammar-admission/rule-boundary-recovery-observations.json)

The same build verified all 104 original Pilot source hashes and rebuilt the
library pack. The pinned Java oracle independently reported zero resource
or validation errors for the three unchanged grammars. Both Intersect targets
emitted byte-identical construction and validation reports with Java guarded.
Construction matches the earlier Pilot comparison for all 100 resources,
apart from the rebuilt library cache key. Validation exactly reproduced the
retained reports for 76 controls and 94 library resources. The pack SHA-256 is
`daa74d956d2df68ed28e06aa223775d5d41a185e960478cdcf3d7d39447fa953`.
The construction and validation projection SHA-256 values are
`b29e0de73f00d7a1d805838263b667f5af7638a5fd5d42042256fd1c43068196`
and `d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.
[Pilot replay](../fixtures/native-pilot/v1/README.md#construction-with-the-language-host)

The staged standalone recovery and argument-linking build uses the same
Model revision and Text crate SHA-256
`6f3040f99849b37f4ee5ade557d93d76f338c01d7c7a165f83655c546671bff7`.
Its workspace lock SHA-256 is
`c8afb6a4305333bd934b04e974fbd9730228d6472f17b65727152507afa094c4`.
It passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM tests. The new controls matched 17 diagnostics across nine grammars
with both compilation frontends. The fresh paired replay matched 8,211
Xtext self-host rows and the typed assignment, reference, opaque datatype,
and date controls on both targets.
[Standalone recovery observations](../fixtures/xtext/grammar-admission/standalone-rule-boundary-observations.json),
[Rule argument observations](../fixtures/xtext/grammar-admission/malformed-rule-argument-observations.json)

The same build admitted the unchanged Pilot grammars with the language
host and rebuilt the pack from 104 verified inputs. The pinned Java oracle
reported zero resource and validation errors for all three grammars. Native
Rust and zero-import WASM produced byte-identical construction projections
for 100 resources and validation reports for 76 controls and 94 library
resources. Construction matched the retained comparison apart from the
rebuilt cache key. Validation exactly reproduced the retained report.
Neither runtime invoked Java. The pack SHA-256 is
`504636960af5961980637942339dcb885506fd9160825f160a6e3ca345433f01`.
The construction and validation report SHA-256 values are
`5a2041011e436270ce766a24b200979acd8fa22603b3c6486605ce6e7c21ec64`
and `d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.
[Pilot replay](../fixtures/native-pilot/v1/README.md#construction-with-the-language-host)

#### Argument-validation handoff candidate

The staged candidate pairs Model revision
`319b9b96886b20870036d2befb8c34983d613c80` with Text crate SHA-256
`45a74f4ae6f09337bc744728075179491795c7660b568d7bf527489e124625e7`.
The staged workspace lock SHA-256 is
`c8afb6a4305333bd934b04e974fbd9730228d6472f17b65727152507afa094c4`.
The maintained and staged builds each passed 1,142 native tests with two
ignored and all 208 shared zero-import WASM tests. The seven argument
validation controls compare nine messages, their order, and their UTF-16
ranges on both compilation frontends. The paired replay matched 8,211
fresh Xtext self-host rows and the typed assignment, reference, opaque
datatype, and date controls on both targets. The Rust argument checks use
the selected rule declarations, the caller's parameters, and source spans.
[Argument validation observations](../fixtures/xtext/grammar-admission/rule-argument-validation-observations.json),
[Paired replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The same build verified all 104 original Pilot source hashes and rebuilt
the pack with the language host. The pinned Xtext oracle reported zero
resource or validation errors for the three unchanged grammars. Native Rust
and zero-import WASM generated byte-identical construction projections for
100 resources and validation reports for 76 controls and 94 library
resources. Construction matched the retained comparison apart from the
rebuilt library cache key. The validation reports reproduced the retained
reports byte for byte. The guarded Intersect runs invoked no Java. The pack,
construction report, and validation report SHA-256 values are respectively
`6c07e97701ee1a0780431dc11db1602b981a81f2d2cc83b94920f95c154e005d`,
`d5cb33c9bafba6ac6fe73ea608cb32f88bbd32cd0dd1481547c656ba6ddd6c16`, and
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.
[Pilot replay](../fixtures/native-pilot/v1/README.md#construction-with-the-language-host)

#### Follow-up inherited declaration recovery

The follow-up build retains the preceding declaration for diagnostic linking
when an unannotated return clause follows an unterminated parser rule. The
staged Text crate SHA-256 is
`c19225e035ab012d935d3da24b2e972bdab7fd6c34f6ba204364e14467aa1e30`,
paired with Model revision `319b9b96886b20870036d2befb8c34983d613c80`.
The maintained and staged builds each passed 1,142 native tests with two
ignored and all 208 shared zero-import WASM tests. Both frontends retained
the child's `Broken` binding, and the repaired controls matched the
generated Xtext models. Separate native probes compared the first parent
message and authored UTF-16 range to the oracle. The staged paired replay
matched 8,211 fresh Xtext self-host rows. Full diagnostics from the orphaned
parent declarations remain open. The handoff's Pilot measurements identify
the earlier argument-validation build.
[Child calls and repaired controls](../fixtures/xtext/grammar-admission/unmarked-boundary-continuation-observations.json)

#### Qualified call recovered from a return clause

In a missing-terminator case with a bare header, Intersect retains the
qualified identifier as a call in the preceding rule. Both compilation
frontends compare all seven diagnostics, their order, and their source
ranges in the keyword-only control. The pinned oracle records the
recovered rule trees for six alternatives that still differ. The staged
Text crate SHA-256 is
`c8975aff8862cf29ce80a972a0108cda07150affef714f6b929f6aa8e6c508b2`,
paired with Model revision `319b9b96886b20870036d2befb8c34983d613c80`.
The staged build passed 1,142 native tests with two ignored, all 208 shared
zero-import WASM tests, and the fresh 8,211-row Xtext self-host comparison.
The Pilot qualification identifies the earlier handoff build.
[Return recovery variants](../fixtures/xtext/grammar-admission/unmarked-return-recovery-observations.json)

#### Unqualified return recovery and positional argument candidate

The staged Text crate SHA-256 is
`b2301dafd4a933e57592ec2d73e8a0375b6056940060868f8c16b2391454c2aa`,
paired with Model revision `319b9b96886b20870036d2befb8c34983d613c80`.
The maintained and staged builds each passed 1,142 native tests with two
ignored and all 208 shared zero-import WASM tests. The staged paired replay
matched 8,211 fresh Xtext self-host rows. The unqualified return control
compares six diagnostics, and the six argument controls compare thirteen,
including order and UTF-16 ranges through both compilation frontends.
The oracle also records classifier identities for the partial parent rules
to distinguish the remaining override errors.
[Return recovery variants](../fixtures/xtext/grammar-admission/unmarked-return-recovery-observations.json),
[Unavailable argument parameters](../fixtures/xtext/grammar-admission/unresolved-argument-target-observations.json)

The same staged candidate rebuilt the Pilot library pack from 104 verified
source hashes. The pinned Xtext admission replay reported zero resource
and validation errors for all three unchanged grammars. Native Rust and
zero-import WASM produced byte-identical construction projections for six
controls and 94 library rows, and byte-identical validation projections
for 76 examples and 94 library rows. The construction replay reproduced
the retained Java-matched projection with only the library cache key
updated. The validation replay reproduced the preceding qualified output
byte for byte. The pack SHA-256 is
`f83e4d25c3b21e45396a72cb3ccbfcc69ee038c2b7380040c0e9629a454ae1b1`,
the construction projection SHA-256 is
`f1da1d4b0f947e94042bcce1fa7fdc09b1c176b98d26ea87d4552496a7130368`,
and the validation projection SHA-256 is
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.

#### Rule-boundary recovery before return clauses

The ordinary and inferred NativeV82 frontends compare 203 diagnostics,
including order and UTF-16 ranges, across 22 rejected grammars. The
pinned Xtext verifier also compares the two repaired grammars and their
constructed models. A call with arguments remains in the preceding rule.
After a malformed qualified return clause, identifiers can survive as
partial declarations. The Rust inference path derives their diagnostic
return types from their parsed bodies and metamodel scope. This preserves
the distinction between a parent's missing classifier and its inferred
datatype when checking a child override. A failed child rule call can
take precedence over the override diagnostic. The follow-up controls cover
qualified calls with arguments, absent return types, empty bodies,
comments around qualification, and declarations after recovery. Diagnostic
linking can use recovered declarations. The original syntax errors reject
executable admission.

[Unmarked rule boundary observations](../fixtures/xtext/grammar-admission/unmarked-rule-boundary-observations.json),
[Child calls and repaired controls](../fixtures/xtext/grammar-admission/unmarked-boundary-continuation-observations.json),
[Return recovery variants and classifier observations](../fixtures/xtext/grammar-admission/unmarked-return-recovery-observations.json),
[Return-clause and trailing-rule controls](../fixtures/xtext/grammar-admission/unmarked-return-tail-observations.json)

The staged Text crate SHA-256 is
`8fb5e1029384ae1b6978e167dcfde9cb33a110908724c81482179f0638002286`,
paired with Model revision `319b9b96886b20870036d2befb8c34983d613c80`.
The maintained Model pin passed 1,142 native tests with two ignored.
All 208 shared tests passed on the staged pair in zero-import WASM.
The paired self-hosting replay matched 8,211 fresh Xtext rows and passed
the typed assignment, reference occurrence, opaque conversion, and date
policy controls.

The staged Pilot host rebuilt the pack from 104 verified source hashes.
Native Rust and zero-import WASM produced byte-identical construction
projections for six controls and 94 library resources, and byte-identical
validation projections for 76 examples and 94 library resources. The
construction result reproduced the retained Java-matched projection with
only the library cache key updated. Validation reproduced the preceding
qualified result byte for byte. Neither runtime invoked Java. The pack
SHA-256 is `f83d2bb31ec27fef7f2ccd348587d3f2db9e86704af271bd2b9b6818184e9ae4`.
The construction and validation projection hashes are
`e7c136e514afb9cc2195cb168301c0980c55377b0ce431a7fc86543e01918e42` and
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.

#### Return-clause recovery at hidden clauses and end of file

Both NativeV82 compilation frontends now match all 87 ordered diagnostics
across the ten additional return-clause controls. Qualified calls without
arguments remain in the preceding rule for diagnostic linking. Recovery
recognizes a hidden-token clause when it follows a partial declaration and
distinguishes a qualified name separator from two spaced colons. At end
of file, diagnostics use a range within the authored source. A partial
rule with an absent body remains available for subsequent diagnostic
linking, and the syntax errors still reject executable admission.

[Return-clause edge observations](../fixtures/xtext/grammar-admission/unmarked-return-edge-observations.json)

The staged Text crate SHA-256 is
`3ff45b0bfc5b2c55899b8edb91aee731b8972a9dd102b91afaea26af3a5094c3`,
paired with Model revision `319b9b96886b20870036d2befb8c34983d613c80`.
The paired self-hosting replay matched 8,211 fresh Xtext rows and passed
the typed assignment, reference occurrence, opaque conversion, date
policy, and exact scalar controls on native Rust and zero-import WASM.
The maintained pin passed 1,142 native tests with two ignored. The staged
pair passed all 208 shared tests in zero-import WASM. The local default
API inventory matched 2,284 named exports and 2,356 signature and Serde
contracts. Windows qualification remains open.

The staged host rebuilt the Pilot pack from 104 verified source hashes.
Native Rust and zero-import WASM produced byte-identical construction
results for six controls and 94 library resources and byte-identical
validation results for 76 examples and 94 library resources. Construction
reproduced the retained Java-matched projection with only the library
cache key updated. Validation reproduced the preceding qualified output.
The pack SHA-256 is `6c6dd963b4e8c57413d3d9b719146b6fccc50139c5a591048321835fcbd4d30d`.
The construction and validation projection hashes are
`312b85ec8647a7d12717ecf98c182b8891f24aabc88f5d0e2c294be820a82ed1` and
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.
The guarded Rust and WASM runtime checks invoked no Java.

#### First-rule fragment diagnostic range

NativeV82 ordinary and inferred preparation report the authored `fragment`
keyword range. The pinned Xtext 2.38.0 replay checks eleven non-Pilot
grammars, including four first-fragment diagnostics with comments, tabs,
an annotation, or a wildcard declaration. Three grammars report a validation
error and still generate and compile Java. The wildcard also fails
generation. Scalar-first rules with an object rule elsewhere fail validation
and generation. The two object-first controls execute eight inputs and
compare models and syntax diagnostics. Ordinary and inferred replays match
on native Rust and zero-import WASM, with Java unavailable at runtime.
[First-rule observations](../fixtures/xtext/grammar-admission/first-rule-fragment-span-observations.json)

Across six three-level inheritance graphs, ordinary and inferred preparation
retain ancestor declarations for diagnostic recovery. The replay checks
twelve ordered errors with the originating source and exact range. The cases
include terminal, datatype and fragment entry declarations, an unresolved
call alongside the first-rule error, and a clean child of a rejected parent.
Xtext generation stops on all six graphs.
[Inherited first-rule observations](../fixtures/xtext/grammar-admission/inherited-first-rule-observations.json)

Six further graphs cover first-rule recovery with unresolved return
classifiers and clean or rejected parents. With a terminal first, the
first-rule error follows the missing-classifier and sealed-metamodel errors.
The shared replay compares all 19 diagnostics across the six graphs,
including source identities, ranges and messages. In the three
fragment-first graphs, it checks the raw order, with fragment placement
after linking and inference.
[Unresolved-return observations](../fixtures/xtext/grammar-admission/unresolved-return-first-rule-observations.json)

When return classifiers resolve, a first-rule error can still accompany an
unresolved body call. Three independent grammars cover terminal, fragment,
and datatype first rules. The shared ordinary and inferred replay compares
all six diagnostics with their exact source ranges. The raw
`ProofFirstRuleBodyLinkFragment` replay requires the unresolved body call
before the fragment-placement error.
[First-rule body linking observations](../fixtures/xtext/grammar-admission/first-rule-body-linking-observations.json)

When a missing terminator leaves a `returns` clause at EOF, recovery keeps
the identifier as a call in the preceding rule. The ordinary and inferred
replays match 99 ordered Xtext errors across 22 grammars. The controls
include qualified and unqualified calls, EOF with and without trailing
trivia, an unresolved rule, and a resolved call that would replace an object
already constructed by an assignment. When the type name never starts or
ends at the qualification separator, the replay also checks the EOF diagnostic,
the partial call's linking error, and recovery at a hidden-token clause.
[First-rule return recovery observations](../fixtures/xtext/grammar-admission/first-rule-return-recovery-observations.json)

The post-handoff worktree discards the failed header when the apparent
return type is followed by a terminator, a quantifier, arguments, or more
body elements. Recovery parses the continuation in the preceding rule.
Positional parameter link failures are reported during linking. Current-object
checks run after inference and first-rule validation. The replay compares 88 ordered diagnostics and
their UTF-16 ranges across 22 rejected grammars through both frontends on
native Rust and zero-import WASM. Xtext 2.38.0 reproduced the diagnostics
and rejected generation for all 22 grammars.
[Continuation observations](../fixtures/xtext/grammar-admission/return-clause-body-recovery-observations.json)

The recovered rule now uses the same type-change traversal as a compiled
rule. The inference replay covers 111 ordered diagnostics across 24
rejected grammars. It includes both required and optional delegates,
repeated groups, predicates, actions, and object-returning rules with and
without an explicit package in scope. The three previously open controls
now match, including the unknown-package diagnostic on the implicit
fragment classifier.
[Recovered inference observations](../fixtures/xtext/grammar-admission/return-clause-inference-recovery-observations.json)

#### Duplicate metamodel imports

Duplicate imported namespaces now retain the loaded classifier definitions
for diagnostic recovery. When identical imports make an alias ambiguous,
recovery marks that alias unresolved and continues validating the rule body.
The duplicate declarations still reject admission. The replay compares 101
ordered diagnostics and UTF-16 ranges across 21 rejected grammars, including
two duplicate namespaces in one grammar and cases with or without syntax
errors.
[Duplicate import observations](../fixtures/xtext/grammar-admission/duplicate-metamodel-import-observations.json)

#### Generated metamodel collisions

The generated-package replay compares 80 ordered diagnostics and UTF-16
ranges across 28 rejected grammars. A repeated generated alias invalidates
that binding. A generated package that collides with an imported URI
retains its authored declaration for linking diagnostics. For generated
declarations sharing a URI, classifier ownership is checked by alias so
an empty package still reports its own URI range. The controls cover
local and inherited imports, both declaration orders, and combinations
with malformed rule syntax, unresolved cross-references, and invalid
terminal return types.
[Generated package collision observations](../fixtures/xtext/grammar-admission/duplicate-generated-metamodel-observations.json)

#### Empty generated packages

Grammar admission checks every generated package for classifiers before
emitting the model. Rejection recovery reconstructs classifier ownership
from the authored rules and preserves empty-package diagnostics alongside
syntax, linking, and first-rule errors. The replay covers 40 ordered
diagnostics and UTF-16 ranges across 13 rejected grammars, including
multiple empty packages and packages populated by actions or rule return
types.
[Empty package observations](../fixtures/xtext/grammar-admission/empty-generated-metamodel-observations.json)

Two executable grammars use distinct generated packages in the same
model. The inferred replay compares two accepted and two recovered models
for cross-package containment and an action that constructs a subclass
in a second package.
[Populated package observations](../fixtures/xtext/grammar-admission/populated-generated-metamodel-observations.json)

#### Balanced recursive terminal returns

Thirteen executable Xtext grammars exercise recursive returns to closing
tokens, finite competitors, hidden tokens, delimited payloads, and
supplementary Unicode. The differential fixture captures 194 inputs,
including 76 accepted models, 25 recovered models, and 147 diagnostics.
The shared test compares exact messages and UTF-16 ranges in document and
compact evaluation and reopens each retained grammar. The earlier
generation refusals remain recorded separately.
[Balanced-return observations](../fixtures/xtext/recursive-terminals/balanced-return-observations.json)

The pinned Java verifier replayed all 194 inputs. The maintained dependency
pair passed the recursive-terminal suite on native Rust and zero-import WASM.
The staged pair passed all 208 shared WASM tests. Java remained unavailable
to the Rust and WASM runtimes during these checks.

#### Recursive terminal commitment replay

The commitment replay varies the longer finite competitor in two layouts.
The first puts `'#' NEST` in its own terminal, where `NEST` is
`'(' NEST ')' | 'x'`. The second puts the choice after `'#'` inside one
terminal, where `NEST` is `'(' NEST | 'x'`. Both compete with spellings
containing four opening parentheses before `f` and three before `g`.
These two grammars generated and ran in pinned Xtext. The shared replay on
the maintained dependency pair matched all 20 cases on native Rust and
zero-import WASM with Java unavailable to both runtimes. It checks seven
accepted models, one recovered model, and 19 diagnostics, including failures
at the finite prefix, at end of file, and after a recursive return.
[Executable observations](../fixtures/xtext/recursive-terminals/commit-boundary-observations.json)

Increasing the longer prefix to five through eight opening parentheses
and keeping the shorter prefix one character shorter produced eight lexer
generation failures. Fresh pinned replay verifies the refusal stage and the
ANTLR 206 recursion overflow in `NEST`, before Java compilation or execution.
[Generation observations](../fixtures/xtext/recursive-terminals/commit-boundary-generation-observations.json)

#### Recursive terminal recovery in parser continuations

Four grammars extend the continuation replay with recursive tokens that
return from an entry rule into a caller-owned semicolon and a required end
keyword. The entry inherits hidden tokens or overrides them with whitespace
only, whitespace and block comments, or an empty hidden set. The 120 inputs
cover successful construction, local lexer failures, inserted and deleted
delimiters, and visibility changes across returns. The added adjacent-token
cases exercise five successful `hidden()` inputs that enter the scoped rule.
Ordinary and inferred compilation replay 41 accepted models, 79 recovered
models, 99 exact diagnostics, and 1,124 document leaves, including visibility
and diagnostic attachment.
[Scoped-return observations](../fixtures/xtext/recursive-terminals/scoped-return-observations.json)

Eight executable grammars combine recursive terminals with finite literal or
range competitors inside repeated object-rule calls. The 128 inputs exercise
required parser followers, lexer failure followed by parser recovery, visible
comments in a scoped rule, and EOF. The shared replay checks 20 accepted models,
94 recovered models, 14 inputs without a semantic root, and 189 diagnostic
messages and UTF-16 ranges. The pinned oracle reads from the parse result's
document root and supplies 1,758 leaves for comparison, including leaves
retained when model construction fails.
[Parser continuation observations](../fixtures/xtext/recursive-terminals/parser-continuation-observations.json)

Two further grammars combine recursive terminals and parser fragments with
case-insensitive keywords, rule-local hidden tokens, and backtracking at
lookahead limits of four and seven tokens. The replay covers 14 accepted
models and eight rejected inputs. The rejected inputs compare recovery
models and ten diagnostic messages and UTF-16 ranges, including a malformed
recursive token followed by a parser error. A configuration with inherited
hidden tokens and backtracking disabled stops at Java parser generation
with ANTLR error 211 for the shared recursive alternatives.
[Scoped parser recursion observations](../fixtures/xtext/recursive-terminals/scoped-parser-recursion-observations.json)
[Generator refusal](../fixtures/xtext/recursive-terminals/scoped-parser-recursion-generation-observations.json)

Two grammars consume recursive tokens from unordered members. Their 28
inputs cover member reordering, a competing finite token, a hidden comment
that becomes visible in a called rule, and recovery after malformed tokens.
The replay checks 11 accepted models, 17 rejected inputs, and 23 diagnostic
messages or portable reasons and source ranges. Two missing-member errors
compare the portable membership reason without generated accessor names.
[Unordered recursive token observations](../fixtures/xtext/unordered/recursive-token-observations.json)

Fresh pinned Xtext verification and the focused native and zero-import WASM
replays passed on the maintained dependency pair. Java was unavailable to
both Intersect runtimes.

#### Earlier admission and prediction replays

An earlier maintained-pin run passed 1,141 native tests with two ignored
and all 207 shared tests in zero-import WASM. The pinned Java verifier
replayed all 18 required-repetition continuation cases across three
grammars. A separate staged Pilot rebuild reproduced 13 control and 94
library rows. Its native and WASM projections were byte-identical with
SHA-256 `d6eaf5694adb200eb9b04a1d844256a39b6cc3c23b0513ca462c2bfad7d5c6cd`.
[Required repetition continuation observations](../fixtures/xtext/prediction/required-repeat-continuation-observations.json)

The shared-token regression now matches all 216 cases across six grammars on
native Rust and WASM. In the reproducer, `tag` can follow the shorter
`capture` branch or extend `capture tag Tag`, which calls a recursive rule.
The earlier native baseline differed on 179 cases. The predictor now stops
the shorter branch's continuation at the enclosing member's return. A
fixed lookahead cutoff tries the remaining branches in declaration order.
The shared suite covers both declaration orders, default and fixed
lookahead, constructed and recovered values, and diagnostic messages and
ranges. [Shared-token regression fixture](../fixtures/xtext/unordered/shared-follower-open-gap-observations.json)

The scoped hidden-token replay checks 27 cases across three executable
grammars. A failed full predicate still supplies syntax to identify the
branches' shared continuation. The surviving branch commits there even
when a required caller token is missing. The first-token control checks
the stricter fragment's recovery and the span of an inline choice failure.
[Scoped choice observations](../fixtures/xtext/prediction/scoped-hidden-choice-observations.json)

The longer guarded choices add 44 cases across four executable grammars.
The replay covers inline and table-driven diagnostics. A failed table-driven
full-predicate choice names the rejected lookahead and retains the diagnostic
range at the opening token. [Long choice observations](../fixtures/xtext/prediction/long-scoped-hidden-choice-observations.json)

The nested hidden-token replay compares 116 inputs across six executable
grammars. A three-way choice calls a nested datatype rule with an explicit
hidden-token policy inside branches that use three different policies.
Compact and document diagnostics use the same prediction proof. An inline
failure names the opening token. A table-driven failure names the rejected
lookahead and keeps its range at the choice opening. The replay compares
both classifications, recovered models, and bounded and unbounded execution.
The long default grammar with fixed four-token lookahead instead reaches
ANTLR error 201 during Java generation because alternatives 2 and 3 cannot
be selected at that cutoff.
The focused replay passed through ordinary and inferred compilation on
both native Model pins. The full native Text suite passed 1,142 tests with
two ignored. The immutable successor passed all 208 zero-import WASM
controls and all-target Text Clippy. Both runtimes invoked zero Java
processes.
[Nested hidden-token observations](../fixtures/xtext/prediction/nested-hidden-return-observations.json)

The mixed-predicate replay adds 128 inputs across seven executable
grammars. A first-token arm can participate in the same diagnostic proof
as a scoped full-predicate arm when its guard covers the operand's opening
tokens. Both declaration orders reproduce inline and table-driven failures.
The controls exercise comments around a nested call, return to each
branch's hidden-token policy, and recovery at the caller's suffix.
The ordinary and inferred replays match the pinned Java verdicts, models,
messages, and ranges. The native Text suite passed 1,142 tests with two
ignored. All 208 zero-import WASM controls and all-target Text Clippy
passed. Both runtimes invoked zero Java processes.
[Mixed-predicate hidden-token observations](../fixtures/xtext/prediction/mixed-predicate-hidden-return-observations.json)

Seven branching-operand grammars add 140 cases. The nested rule can read
either `x` or `y` before returning to an enclosing guard. The diagnostic
proof follows both consuming paths. With a four-token cutoff, their
separate accepting transitions move the short decision past the table
threshold. Default lookahead and three-token backtracking retain inline
failures in the recorded cases. Inferred packages read the original
generator options from their source recipe when locating and formatting
diagnostics. The pinned verifier reproduced all 140 recorded mixed-predicate
cases.
The full native Text workspace passed 2,107 tests with four ignored
on both the maintained Model pin `11c33990a50cb4074d4f97619687a6b33358e560`
and the locally staged Model revision
`c3a346e62e0c875feba135035387010cc7f09383`. The staged revision also
passed all 208 shared zero-import WASM tests and all-target Text Clippy.
The native and WASM runs made zero Java calls.
[Branching predicate observations](../fixtures/xtext/prediction/branching-predicate-hidden-return-observations.json)

Thirteen additional branching grammars compare 260 inputs across choices with
one, two, or three full predicates. For these choices, a bounded walk follows
each operand through its calls to prove that all branches consume the same
number of tokens. The diagnostic classifier can then follow the branching
token paths under default and fixed lookahead. The replay checks both
declaration orders, recovered models, four-token lookahead with and without
backtracking, and three-token lookahead with backtracking. A visible comment
in the third arm can trigger token repair when the arm is unguarded. A full
predicate on that arm makes the enclosing choice reject the input.
The pinned Xtext verifier reproduced all 260 observations. The maintained
native Text crate passed 1,142 tests with two ignored. The staged Model
revision passed all 208 shared zero-import WASM tests and all-target Text
Clippy. The native and WASM runs made zero Java calls.
[Full-predicate branching observations](../fixtures/xtext/prediction/branching-full-predicates-observations.json)

Ten unequal-length branching grammars add 230 observations. One route
through the called operand consumes `x` and the other consumes `y w`.
The bounded proof follows each token prefix through its own call and
return states. At four-token lookahead, the shorter route can reject the
fourth token, while the longer route can still reach the cutoff with
several candidates. When all surviving full predicates reject at that
shared cutoff, a table-driven diagnostic names the next visible token.
The diagnostic range stays at the start of the choice. Pinned Xtext
reproduced all 230 observations.
The maintained native Text crate passed 1,142 tests with two ignored.
The staged Model revision passed all 208 shared zero-import WASM tests
and all-target Text Clippy. The native and WASM runs made zero Java calls.
[Unequal-length predicate observations](../fixtures/xtext/prediction/branching-unequal-full-predicates-observations.json)

Fourteen shared-return grammars add 378 observations. A full-predicate arm
can return after a token prefix or consume an optional suffix. In these
fixtures, the tokens that continue the operand are disjoint from the
tokens reachable after it returns. An optional suffix after a unique
arm selection leaves the observed default decision inline. An optional
suffix that distinguishes returning from continuing can add a distinct
accepting state and make the decision table-driven. The replay covers
both layouts, including declaration order, fixed lookahead, backtracking,
and repaired caller suffixes.
The pinned verifier reproduced all 378 disjoint-token observations.
The maintained native Text crate passed 1,142 tests with two ignored.
The staged Model revision passed all 208 shared zero-import WASM tests
and all-target Text Clippy. Both runtimes made zero Java calls.
[Shared-return predicate observations](../fixtures/xtext/prediction/branching-shared-return-observations.json)

Four grammars with a shared optional and required `'end'` add 108
observations. The diagnostic graph keeps the exact return and continuation
positions when both read the same token. It accepts both
`start a x z end` and `start a x z end end` in the root rule. The default
decision names the opening token on `start a x z wrong end`. The four-token
decision names `wrong` while preserving the opening range. The pinned
verifier reproduced all 108 observations.
[Overlapping return observations](../fixtures/xtext/prediction/branching-overlapping-return-observations.json)

Moving the choice into a called rule adds another 108 observations.
A single `end` can select the tail option in the called rule, leaving
the caller to report its missing `end`. The scoped predicate proof
recognizes a one-token option when both taking and skipping it reach
the exact predicate boundary. This keeps the hidden-token policies
active during speculation while the consuming parser makes its usual
decision with the caller's syntax. In the default layout, the visible
comment in `start a x /*after*/ z end end` causes the full predicate
to fail. The replay checks the choice rejection and the extra-token
diagnostic that follows. It also checks the four-token case in which
the relaxed arm accepts a comment before `z`. The pinned verifier
reproduced all 108 called-rule observations.
Both replays passed in ordinary and inferred compilation. The maintained
native Text crate passed 1,142 tests with two ignored. The staged Model
revision passed all 208 shared zero-import WASM tests and all-target Text
Clippy. Both runtimes made zero Java calls.
[Called overlapping return observations](../fixtures/xtext/prediction/branching-called-overlapping-return-observations.json)

Thirteen nested-predicate grammars add 351 observations. The nested rule
recognizes `x` or `y w`; the latter path has a full predicate. Six
grammars also use a first-token predicate on `x` and call a rule with its
own hidden-token policy for `w`. Under automatic backtracking, Xtext
checks a final-arm predicate before commitment even when a unique opening
token identifies that arm. The paired leading-arm cases enter the arm and
repair a visible comment in its required syntax. A one-token decision
reports rejection at its opening, including at EOF. The default
diagnostic classifier counts identical outgoing token
paths once when different call stacks finish at the same continuation.
Fixed-lookahead diagnostics retain their cutoff-specific paths. The
replay includes both comment policies, identical-return paths, and the
recovered model and two diagnostics when a nested predicate rejects a
visible comment. The pinned Xtext verifier reproduced all 351 observations.
The maintained native Text crate passed 1,142 tests with two ignored.
The staged Model revision passed all 208 shared zero-import WASM tests
and all-target Text Clippy. Both runtimes made zero Java calls.
[Nested predicate observations](../fixtures/xtext/prediction/branching-nested-predicates-observations.json)

#### Pilot requalification after nested predicate changes

The local candidate uses Model commit
`c3a346e62e0c875feba135035387010cc7f09383`, tree
`811614f59c50bd16b9805e3f05d8d0e7584e32ab`. The staged Text crate
digest is `89ed03e5306600aaec65153bc33c49747523e30359f67c398a0e3374ced45414`,
computed from sorted crate-relative file paths, zero separators, and raw
file SHA-256 digests. The workspace lock SHA-256 is
`7a0eca61f811cd64d9311c8703cc9a5755c9b69c549d1bc0cc111d8052e52fa5`.
The full staged native Text workspace passed 2,107 tests with four ignored.
Locked Rust 1.88 workspace library checks passed on native and WASM.

All 104 pinned input hashes matched. A fresh Xtext 2.38.0 admission run
reported zero resource and validation errors in all three grammar files.
The Rust host rebuilt both grammar programs, both binding parts and the
94-file library from scratch. The pack SHA-256 is
`03a13f921002d1f65f03e5ebba4732087dc93bda92708b8fe095dfa54bb3c7b3`.

Against the retained Pilot observations, native Rust and zero-import WASM
matched 112,174 object paths and classes, 308,360 projected scalar reads,
and 19,266 authored reference targets across all 100 resources. The
byte-identical construction projection SHA-256 is
`60efcf4f6334979c08e6aeff07f6598535f567c033091f319623500736e784a6`.
Only the library key changed from the earlier 39-patch Model replay.
Both runtimes matched seven syntax rejections, 44 link diagnostics, and
64 semantic issues with their ranges across 76 controls. All 69
syntax-accepted controls completed validation. All 94 library resources
had zero issues. The byte-identical validation projection SHA-256 is
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.
Both runtime comparisons made zero Java calls. Canonical remote
availability, a clean remote fetch, and Windows CI remain open.
[Pilot comparison procedure](../fixtures/native-pilot/v1/README.md#reference-target-identities)

#### Non-Pilot requalification after nested predicate changes

The same staged Text workspace and Model Git revision
`c3a346e62e0c875feba135035387010cc7f09383` matched all 8,211 fresh Eclipse
Xtext 2.38.0 self-host rows on native Rust and zero-import WASM. The paired
replay also matched 44 typed-assignment cases across 13 grammars, 18
reference-occurrence controls, 12 cross-resource reference-list controls,
and 32 date-policy cases. Nullable nominal values, isolated UTF-16
assignments, opaque datatype handling, live getters, and both unchanged
DOT FontName controls passed. The native and WASM projections were
byte-identical and the runtimes made zero Java calls.

The replay verifier accepts the prepared workspace through `--staged-text`
and checks that the staged and replay locks select the same immutable
Model and build-support revision. The fresh self-host row digest is
`c1b5db307af23fe40fb2cf05771138754e502f0f8ae525ce44d43ed19fac5300`.
The verifier's staged Text crate digest is
`79c8d976a98355ced49914a72610072dfe6bc819fdffd6d16906a0d90893f00a`,
the replay lock SHA-256 is
`27175d6268012341fb812f05f30b36abbc02f342bab035ee7f7fcda2d4733c69`,
and the common projection SHA-256 is
`55d5b2eba4a0cbbb618efa35725cef6da12a3cdff9f5ee6627a258b52088e142`.
[Replay command](../fixtures/compatibility/upstream/xtext/README.md#xtexts-own-grammar)

The explicit-lookahead replay compares 174 cases across 14 executable
grammars. It covers both sides of the cutoff, including two four-token
grammars that Intersect previously refused at admission. It also checks
exact diagnostics and verifies that saved packages retain their lookahead
options. [Configured choice observations](../fixtures/xtext/parser-lookahead/scoped-guard-cutoff-observations.json)

Automatic backtracking now checks the whole called arm at the shared
choice boundary. The replay covers 174 inputs across 14 executable
object-rule grammars, with exact diagnostics and recovery comparisons.
The corresponding fragment variants pass grammar validation but fail at
Java compilation because the generated predicate refers to an undefined
`$current`. The updated Text worktree passed 1,138 native tests with two
ignored and all 207 zero-import WASM tests without invoking Java.
[Executable comparisons](../fixtures/xtext/parser-backtracking/scoped-object-choice-observations.json),
[Fragment compilation observations](../fixtures/xtext/parser-backtracking/scoped-fragment-compilation-observations.json)

Canonical generation can now verify the generated document with the same
host-selected datatype rule converter as the original parse. The replay
checks 44 generated sources across seven grammars, including parser rules,
terminals, Boolean rule parameters and applied datatypes. The pinned Java
parser reconstructed the same models from all 44 outputs. [Canonical replay](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps)

Source-preserving edits now carry the host-selected rule converter through
baseline parsing, generation, reparsing, and checkpoint restoration. The
opaque-rule replay checks a one-token edit, unchanged whitespace and
integer value, and refusal of a spelling that reconstructs the wrong
model. The Java oracle verifies both source variants.
[Preserving edit observations](../fixtures/xtext/opaque-datatype-text/preserving-edit-observations.json)

Case-insensitive keywords competing with recursive terminals now match
75 inputs across six executable Xtext grammars. Committed lexical failures
report a character-set mismatch when the expected position has multiple
allowed characters. The replay checks exact diagnostics, constructed and
recovered models, and the 53 leaf projections available from Java.
[Recursive keyword observations](../fixtures/xtext/recursive-terminals/case-keyword-observations.json)

The named datatype entry replay matches 65 inputs across four entry rules
with automatic backtracking and case-insensitive keywords. It checks the
recovered raw UTF-16 return and exact messages and spans. Inline first-token
choices name the opening token on failure. EOF insertion diagnostics retain
the token spelling from the match and use the attached document leaf's range.
[Named-entry observations](../fixtures/xtext/datatype-rules/named-guarded-scalar-observations.json)

The fixed-lookahead extension compares 88 named-entry inputs across four
grammars. It checks one- and four-token cutoffs with automatic backtracking
enabled and disabled. Identical compiled keyword paths also qualify for
inline diagnostic selection when case-insensitive keywords are enabled.
[Fixed-lookahead observations](../fixtures/xtext/datatype-rules/named-scalar-cutoff-observations.json)

The longer named-entry replay compares 176 inputs across eight grammars.
It covers inline and table-driven choices at default, six-, seven-, and
eight-token lookahead. The guarded calls share an exact compiled token path.
With case-insensitive keywords, a failed default-lookahead table now names
the rejected token and keeps the diagnostic range at the choice opening.
[Long named-entry observations](../fixtures/xtext/datatype-rules/named-long-scalar-observations.json)

The distinct-ending replay covers 156 named-entry cases across six grammars
whose guarded calls differ at the final token. The compiled common prefix
determines whether the diagnostic names the opening or rejected token.
The replay also checks exact spans and recovered datatype text.
[Distinct-ending observations](../fixtures/xtext/datatype-rules/named-distinct-scalar-observations.json)

The unequal-length replay covers 864 named-entry cases and 60 model-entry
controls with both declaration orders and both kinds of predicate. An
initial set of 192 named-entry cases with a distinct caller
keyword exposed 42 message differences. When the caller expects the longer
branch's extra keyword, that token extends the shared lookahead. The
default-lookahead baseline for that form differed on 17 messages across
48 cases. Moving the required caller keyword into a parser rule exposed
69 message differences across another 288 inputs. The classifier now
follows required calls through their exact returns. The replay checks the
switch from inline to table-driven diagnostics, exact UTF-16 returns,
verdicts, and spans on native Rust and zero-import WASM. Choices where
the continuation proof is inconclusive use the existing diagnostic fallback.
Their exact messages remain unverified.
[Unequal-length observations](../fixtures/xtext/datatype-rules/README.md)

Under default lookahead, the diagnostic proof follows both continuations
when calls assigned to the same feature can return or consume more input
after a shared prefix. Failed predictions keep the range at the opening
token. Short decisions name that token, and
table-driven decisions name the rejected lookahead. Eleven grammars cover
both declaration orders, guarded alternatives, local hidden tokens, and a
required keyword supplied by another rule. The 154 inputs compare 52 accepted
models, 39 recovered models, 63 rootless rejections, and 102 exact diagnostics.
Required unordered membership checks retain diagnostic precedence.
[Nullable call-return observations](../fixtures/xtext/parser-lookahead/nullable-call-return-observations.json)

The configured replay checks 196 inputs across 14 grammars, including fixed
lookahead, backtracking, and case-insensitive keywords. A two-token limit can
commit to the first arm before the next token distinguishes the short call.
The diagnostic proof uses the selected lookahead limit and preserves the
authored spelling of the rejected token. The replay compares 66 accepted
models, 66 recovered models, 64 rootless rejections, and 131 exact diagnostics.
[Configured nullable call-return observations](../fixtures/xtext/parser-lookahead/configured-nullable-call-return-observations.json)

The continuation proof now covers three assigned calls when one can
return early or consume more input. Nine executable grammars cover
shared prefixes of different lengths, reversed declaration order, fixed
lookahead, backtracking, and a full predicate. In the longer controls,
table-based decisions name the rejected token and retain the opening
token's range. The 153 inputs compare
59 accepted models, 39 recovered models, 55 rootless rejections, and 94
exact diagnostics. With a two-token lookahead limit, one companion
grammar passes grammar validation but fails parser generation with ANTLR
error 201 because the third alternative cannot be matched.
[Three-arm runtime observations](../fixtures/xtext/parser-lookahead/three-arm-nullable-call-return-observations.json),
[Generation refusal](../fixtures/xtext/parser-lookahead/three-arm-nullable-call-generation-observations.json)

Ten four-arm grammars exercise two calls that can each return early or
consume more input. The replay covers repeated tails, an optional caller
suffix, reversed declaration order, and full predicates under fixed
lookahead and backtracking. The continuation proof follows private loops
in arms with a reachable return. When fixed lookahead identifies the
final arm, selection still requires its full predicate to pass. Across
202 inputs, the replay compares 85 accepted models, 74 recovered models,
43 rootless rejections, and 117 exact diagnostics.
[Multiple returning call observations](../fixtures/xtext/parser-lookahead/multiple-returning-call-observations.json)

Automatic backtracking also checks the final arm's full predicate before
committing after a shared prefix. Nine grammars exercise hidden-token
changes in the called rule and nested fragment, explicit comment
consumption, compound predicates, and case-insensitive keywords. The
162 inputs compare 67 accepted models, four recovered models, 91 rootless
rejections, and 95 exact diagnostics, including the range at the choice's
opening token when the final predicate fails.
[Scoped final-arm observations](../fixtures/xtext/parser-lookahead/scoped-final-arm-observations.json)

The assigned-choice replay covers 57 inputs across nine grammars on compact
and document entry points. A shared prefix can contain one-token keyword
branches that rejoin before the two called rules diverge. The proof counts
the separate token states before the join, so a six-token branched prefix
can use a table while a six-token linear prefix is inline. Diagnostic
classification beyond the proved shape remains open.
[Assigned-choice observations](../fixtures/xtext/whole-keywords/README.md#whole-parser-keywords)

The follow-up covers 74 inputs with partially overlapping keyword sets. Only
the intersection at each step adds shared lookahead states. A token unique
to one arm selects it. Thirteen missing keyword cases and three extraneous
token controls check exact compact and document messages. Document analysis
also checks spans and recovered models. Compact evaluation refines the
message after rejecting the resource, using the original hidden-token
policy and the local parser continuation of a qualified assigned choice.
[Overlapping-choice observations](../fixtures/xtext/whole-keywords/overlapping-assigned-choice-observations.json)

Two additional grammars cover 12 inputs where the required keyword ends
the selected rule. Compact evaluation follows the actual caller's return
site to classify insertion and handles mismatches at EOF. The shared replay
also checks deletion, ordinary mismatches, document spans and recovered
models. [Caller and end-of-input observations](../fixtures/xtext/whole-keywords/assigned-choice-caller-observations.json)

The required terminal replay adds 14 inputs across two grammars with
inherited `ID` and `STRING` and an authored `CODE` terminal. It checks
the same insertion, deletion, and mismatch decisions for terminal
assignments after the selected choice commits.
[Required terminal observations](../fixtures/xtext/whole-keywords/assigned-choice-terminal-observations.json)

The reference spelling replay adds 14 inputs across two grammars with
implicit `ID`, explicit `STRING`, and keyword cross-references after a
committed assigned choice. It checks exact messages and spans, and confirms
that deletion can preserve the resolved target while a missing spelling
leaves the reference unset.
[Reference spelling observations](../fixtures/xtext/whole-keywords/assigned-choice-reference-observations.json)

The datatype reference replay adds 18 inputs across three executable
grammars, including a nested spelling rule and scoped hidden tokens. It
checks constructed and recovered models, token leaves, exact syntax
messages, and 14 unresolved-reference ranges after reopening retained
grammar data.
[Datatype reference observations](../fixtures/xtext/whole-keywords/assigned-choice-datatype-reference-observations.json)

Three-arm assigned choices now report the opening token for the tested
inline decisions and the rejected lookahead for the tested table-driven
decisions. The 886 pinned Xtext cases cover shared, partially overlapping,
and disjoint prefixes, committed datatype and terminal calls, and reopened
grammar sources. The partially overlapping cases include tokens that retain
different pairs of viable arms. Fourteen cases check a shorter arm that
reads required caller keywords after returning, including a longer arm
that shares three of those keywords. Seven more cases move the
distinguishing keyword into an outer rule. At EOF the shorter arm is
retained in the recovered model and the caller reports the missing
keyword. A further seven cases keep both arms viable across three outer
caller keywords. An eleven-case two-caller grammar checks how either call
site can help select the shorter arm. Once the arm returns, the active
caller determines the missing, extraneous, or mismatched keyword
diagnostic. Compact evaluation uses the same required-token recovery check
for keywords and terminals in the default NativeV82 configuration. Thirty
cases cover optional local and outer continuations and a repeated outer
continuation. Twenty-six more cases cover unequal-length and forked
prefixes inside called arms. The classifier follows the same grammar graph
within an arm and after its return. Twenty-four additional cases cover
shared optional and required loops inside the arms. The classifier uses
the compiled shared-cycle proof for table diagnostics even on choices with
short prefixes. Twenty-one more cases cover a loop shared by the longer
arm and the continuation of the shorter arm after it returns. The
classifier follows the surviving call and return positions and identifies
cycles in both local and outer continuations. Thirty cases check unequal-
length acyclic paths that rejoin. The shortest choice and the choice with
one additional shared keyword report the opening token. The choice with
two additional shared keywords reports the rejected lookahead. Thirty
more cases cover full predicates in one or both arms and a first-token
predicate inside an arm. After a shared token has been consumed, the
diagnostic classifier follows a local predicate whose operand has a proof.
Thirty entry-predicate cases cover the same proof within a called rule
before the choice consumes its first token, including inline and table
diagnostics. Forty-one scoped-predicate cases distinguish block and line
comments under the selected rule's hidden-token policy. The outer choice
walks the fixed keyword operand. The local choice reports an error when
its own scope exposes a comment. Thirty-nine more cases use `ID`, `STRING`,
or an authored `LABEL` terminal in the scoped operand. The classifier
checks terminal visibility in the fixed predicate operand. Twenty-seven
cases cover unrelated policies, including a sibling arm of the same
parser entry. Twenty more cover two caller policies reaching the same
choice and an intermediate rule that restores terminal visibility. The
same choice layout serves both callers. Runtime lookahead reports the
rejected token it sees under the active policy. Fifty-one more cases check
alternatives inside a scoped operand, including paths of unequal length.
The proof follows token edges under the compiled scope and restores the
enclosing hidden-token policy on return. Fifty-one additional cases check
nested full and first-token predicates that inherit that scope. A nested
full operand starts with the policy active at its predicate site. Sixty-three
more cases check nested predicates with independent hidden policies. The
proof uses the nested policy for lookahead and follows the consuming path
under the enclosing policy until a call applies its override. Thirty-three
more cases cover nullable nested predicates, including multiple consuming
paths and a second scoped alternative. The proof accepts an empty operand
path when its compiled scope is nullable.
[Three-arm choice observations](../fixtures/xtext/whole-keywords/three-way-assigned-choice-observations.json)

Shared replay cases that reopen retained grammar sources or import a
configured archive also compare the full compact evaluation with the
fresh package, including the model, diagnostics, references, and derived
values. The scoped cases evaluate with the reopened package and its
resource resolver. With these assertions enabled, the maintained pin passed
1,138 native tests with two ignored and all 207 zero-import WASM tests.
Neither runtime invoked Java.
[Shared replay](../crates/intersect-text/tests/general_text.rs)

The isolated-unit keyword replay adds ten inputs for a grammar that
composes emoji from separate UTF-16 units. Document analysis matches the
exact diagnostic units and ranges. Compact evaluation matches their
escaped display and preserves its UTF-8 diagnostic API.
[Isolated-unit observations](../fixtures/xtext/whole-keywords/assigned-choice-unit-observations.json)

The pinned Java oracle verified 74 overlap cases, 12 caller and
end-of-input cases, 14 required terminal cases, 14 reference spelling cases,
and ten isolated-unit cases. The updated Text candidate used the maintained lock and passed
1,138 native Text tests with two ignored and 207 zero-import WASM tests.
Neither runtime invoked Java.

The recursive-terminal replay covers 65 inputs across eight executable
grammars. It checks finite competition, three-way decisions, negated
leaves, nullable calls, quantifiers, and reopening retained grammar data.
The verdicts, constructed and recovered models, exact document diagnostics,
and 38 leaf projections match. Compact evaluation checks all recorded
messages and ranges. The lexer keeps the rejected lookahead and consumed
source span, then continues within the caller's token and step limits.
The parser sees the valid tokens and rolls back the resource even if it
constructs a root. Four added controls cover recovery after one or two
lexer failures and a lexer failure after a complete root. The
supplementary-character replay also checks a mismatched low surrogate and
the token limit before, at, and after the failed token.
[Finite recursive terminal replay](../fixtures/compatibility/upstream/xtext/README.md#recursive-terminals)

The finite-tail replay adds 78 inputs across six executable grammars.
It covers recursive terminals competing with finite prefixes and ranges,
mutual tail recursion, and a parser keyword that overlaps a complete
recursive token. The mixed keyword and terminal choice reports the
rejected token in compact evaluation. The replay checks all document
messages, spans, and recovered models. All 78 compact results are checked
for verdict and every recorded message and range, including the 35 parser
diagnostics after a lexer failure.
[Finite-tail observations](../fixtures/xtext/recursive-terminals/finite-tail-prefix-observations.json)

Five parameterized grammar graphs add 52 cases for datatype overrides with
equal arity. Inherited named arguments use the authored declaration's
parameter positions and execute the active override. Qualified calls
use the selected ancestor's formals and body. The lexical inventory
uses the same argument binding when retaining keywords from a specialized
override. Four further grammar graphs and 16 cases check arity changes,
including transitions to and from zero. Each declared arity has its own
specializations. Four additional invalid grammars compare argument-count
messages and ranges in the inherited source, including a call under a
false guard. Three three-level graphs add 36 inputs. They compare qualified
ancestor calls when the leaf restores an earlier arity or removes all
formals, and inherited wrappers that keep the middle grammar's authored
qualification.
[Inherited argument observations](../fixtures/xtext/imported-parameters/inherited-argument-observations.json)

Four inherited-grammar graphs add 33 recursive-terminal inputs. Explicit
parent and grandparent calls preserve the selected fragment's outer
delimiters. Nested unqualified calls use the active child override.
The replay also checks inherited whitespace rebinding, exact document
diagnostics and recovery, and 25 compact cases with at most one diagnostic.
[Recursive override observations](../fixtures/xtext/terminal-overrides/recursive-overrides-observations.json)

The supplementary-character replay adds nine inputs across two grammars.
Compact UTF-16 tokenization stops at the first observed lexer failure,
so a budget check on the suffix cannot replace its diagnostic. The
regression also checks a budget that stops scanning before the failure.
[Supplementary-character cases](../fixtures/xtext/recursive-terminals/supplementary-failure-observations.json)
The earlier staged Model/Text pair matched all
8,211 Xtext self-host rows on both targets and passed the live Ecore getter,
opaque datatype, exact scalar, and date policy controls. Its staged Text crate SHA-256 is
`5c1d7d77285ee19bc02f5862130002b666daf8982b61a761929ce7e933c669e3`.
The staged Model revision is `11c33990a50cb4074d4f97619687a6b33358e560`
with the recorded 28 patches. Neither runtime invoked Java.

The separate deferred-opaque release preview passed 1,138 native Text tests
with two ignored, all 207 zero-import WASM tests and all 16 selected Model
definition tests. Its Text crate SHA-256 is
`ba68505f150e43381f98bb3756c15a018c504565ba583f69cda867a6020205fa`.
The preview replaced only Model and build-support in its isolated lock.
The updated patch also passed the combined native and zero-import WASM
replay for typed assignments, linked occurrences, opaque datatypes,
exact scalars and dates. [Reproducers](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps)

The deferred-opaque replay now also reopens a saved DOT package prepared
without a conversion provider. Compact evaluation and document analysis
construct the two-object model Xtext returns for `graph { }`. A write in
`graph G { }` reports the missing provider at `G`, and document recovery
retains the graph with its name unset. The Text interpreter selects the
opaque return declaration before applying any standard converter by rule
name. The standalone and combined native and zero-import WASM replays
passed. The combined Text crate SHA-256 is
`78ec04a583de3344cd98f480ea3285a1c0f2fbd794c01c4c46a504d583792fef`.
The maintained Model pin still needs a registry to construct instances
of this grammar. [DOT replay](../fixtures/compatibility/upstream/eclipse-gef-dot/README.md#top-level-dot-oracle)

The refreshed Pilot replay uses the same 28-patch Model tree and a new
Text snapshot with the guarded-choice changes. The date-policy patch
now applies to the refactored nominal datatype parser. The staged Text
crate SHA-256 is
`2798b8daf512eb47bb427673e8a1a43388a38df990d75ba7662812065dcbd3a1`.
This pair also matched 8,211 pinned Xtext self-host rows and passed the
live Ecore getter, opaque datatype, exact scalar, and 32 date-policy
controls on both targets.

All 104 pinned source hashes matched. A fresh Java Xtext admission run
reported zero resource or validation errors for the three unchanged
grammar files. The fresh native and zero-import WASM pack projections
were byte-identical. They matched the recorded Pilot construction
observations for 112,174 object paths and classes, 308,360 selected
scalar reads and 19,266 authored reference targets. The same rebuilt pack
matched 1,152,093 effective library reads and 25,639 effective example reads
against the recorded validated Pilot projections, including 26,488 checked
getter results. Native Rust and WASM produced byte-identical reports.
Pilot retains both `InsideOf` targets through validation. Repeating the
authored-fragment lookup after validation returns two null addresses and
adds resource diagnostics. The retained addresses match the native and
WASM construction projections. [Focused reference replay](../fixtures/native-pilot/v1/README.md#pilot-validation-and-fragment-lookup)
[Pilot replay scope](../fixtures/native-pilot/v1/README.md#construction-with-the-language-host)

The default and components API inventories were reconciled to the current
Text declarations. Both feature sets added 80 named exports and 89
signature or Serde entries, with 39 existing contract hashes updated and
no entries removed. The changes include grammar metadata, resource
indexing, linking, and the rule conversion adapter. Rust 1.99.1 produced
byte-identical inventories on native macOS and `wasm32-unknown-unknown`.
The Xtext source recipe and the ordinary host cache keep their existing
replay and compiler-identity checks. The isolated public consumer passed
three native tests and its controls in two fresh zero-import WASM
instances. The components suite passed 366 integration tests with two
ignored. These runs used the maintained Model pin.
[Default contracts](../tests/api-surface/contracts-default.json)
[Components contracts](../tests/api-surface/contracts-components.json)

### Known gaps

The immediate release blocker is a Model revision available to clean
checkouts from the canonical Git remote, with matching Text manifests and
lockfiles. The native and WASM evidence refers to the recorded dependency
snapshot for each replay. The broader grammar coverage gap stays open after
the handoff.

On November 28, the checked Model `main` tip `7a8e459fdbda934cb354c460e9cfdd93588af843`
and `develop` tip `de57edca73ab9302f20516e5171aa4c6c5d13267` lacked the staged
deferred preparation, typed conversion, reference occurrence, and UTF-16 APIs.
All 28 Model patches apply to the checked `develop` tip in their recorded
order. The preview tree is `0c83e34d084fbee362e08e6d4eabb97d6624e302`.
Stage that tree with `--model-revision de57edca73ab9302f20516e5171aa4c6c5d13267`
and `--xtext-live-getters`.
[Model staging command](../fixtures/compatibility/upstream/xtext/stage_model_candidate.py)

On November 29, an isolated local Git commit
`6ea556d8d15f3d0fd590dbdf4ba53b4b7d97c65d` captured that exact tree with
the checked Model `develop` commit as its parent. In scratch, Cargo resolved
the Text workspace and three standalone lockfiles with
`cargo metadata --offline --locked`. The manifests used the canonical Model
URL and the preview revision. An isolated Git cache supplied the commit
locally. Each lockfile changed only the Model Git revision. The scratch
workspace lock SHA-256 is
`d686e41f87d01a27a32268b39f5fe95dfc7daa06f429b83e34ac8c77f437f626`.
The candidate commit is local. Integrating it requires a published Model
revision, committed Text manifest and lockfile updates, and a clean remote
fetch.

The isolated locked build passed 1,141 native Text tests with two ignored
on Rust 1.100.0, and all 207 shared tests in zero-import WASM on Rust
1.99.1. Neither run attempted to invoke the guarded Java executables.
The five-patch Text crate before the Git pin substitution had SHA-256
`72fb1d57ed9ebccafe26aa42f117e4959fe884f7843e2bbe1e8961f63f3ab752`.
The strict Pilot and fresh Java self-host comparisons below refer to their
separately recorded staged Text snapshots.

### Immutable dependency qualification

The November 29 check built the six-patch Text candidate from a physical
scratch copy with the canonical Model URL and exact revision `6ea556d8`.
The workspace and the Text-only, preparation-only, and contextual-entry
lockfiles resolve Model and build support to that Git revision with
`cargo metadata --locked --offline`. A second Cargo home with an empty Git
cache fetched the locked commit from the local bare mirror through a
process-scoped URL mapping. GitHub resolves the same recorded `main` and
`develop` tips and reports no commit for the candidate SHA. The release
still needs a canonical fetch and Windows CI qualification.

The default and components inventories on the maintained pin have seven
additions for the authored assignment-range API used by the Pilot host.
The reviewed baselines include those additions, and all previous contracts
match. The immutable pair adds one staged Serde declaration for
`AssignmentConversion` and changes three contract records covering
`Grammar` and `PackageImports`. The typed-assignment patch defaults the
new map when it is absent and skips serialization when it is empty. Both
configurations match between local native Rust and WASM. The staged
contract records belong with promotion of that patch and the Model pin.
[Typed-assignment patch](../fixtures/xtext/object-scalar-assignment/native-v82-typed-assignments.patch), [API contract checks](../.github/workflows/ci.yml)

Rust 1.88 identified six uses of experimental match guards in parser and
terminal analysis. The rewrites keep the same checks and short-circuit
order using stable syntax. The immutable pair passes the locked, scoped
Rust 1.88 workspace library checks on macOS and `wasm32-unknown-unknown`.
The pinned Text crate after the rewrite has SHA-256
`3d80b43a91c7c615949bfacc206c9d85bfdfaffaaab0afb3d84d8f06d1fb3783`.

The locked Text suite passed 1,142 native tests with two ignored and all
208 zero-import WASM controls with Rust 1.99.1. The scoped WASM workspace
library check and both candidate API inventories passed. The full native
workspace run before the escaped-alias fix passed 2,093 tests with seven
failures and four ignored.
Three failures also reproduce on the maintained pair. They cover an
escaped metamodel alias, an inferred settings context without an explicit
behavior selection, and a legacy archive error offset. The immutable pair
adds four failures in
computed collection validation, converted value edits, the SQLite
descriptor list, and web collection operations. The computed collection
test identifies a null element as the changed acceptance. The staged
nullable-list patch changes the shared attribute validator, so its effect
on checked construction, computed writes, and explicit edits needs
independent qualification before merging the Model pin.
[Nullable list patch](../fixtures/compatibility/upstream/eclipse-gef-dot/font-name/preserve-nullable-list-members-model.patch)

The escaped-alias follow-up passed both legacy acceptance tests on the
maintained Model pin. Xtext 2.38.0 accepts `as ^k` with a plain `k::` type
qualifier and rejects `^k::` with either alias declaration spelling.
The NativeV82 compiler applies those rules during grammar admission.
Earlier profiles continue to accept the escaped qualifier when replaying
existing sources. A fresh Java run verified all nine admission fixtures
and four executable model cases. The follow-up's immutable Text crate
has SHA-256 `e85ec749eb7c377bbe2e14a66f23535777dc58e97a756c39468363ff06b4fe24`.
The workspace lock is unchanged and scoped Rust 1.88 library checks passed
on macOS and `wasm32-unknown-unknown`.
[Classifier and alias observations](../fixtures/xtext/grammar-admission/classifier-range-observations.json)

The immutable follow-up passed 1,142 scoped native Text tests with two
ignored, and all 208 shared controls in zero-import WASM. The workspace
run passed 2,094 native tests, with six failures and four ignored. The
native runs made no calls to the guarded Java executables. The settings
selection and archive offset still fail on both pins. The four collection
write failures occur on the immutable pair.
[Remaining test reproducers](#parity-and-release-gap-register)

The staged successor rebuilds from `de57edca73ab9302f20516e5171aa4c6c5d13267`
with `--xtext-live-getters`. Its 30 patches produce Model tree
`b4fb6069d3a9ae6c4267e555aca86908aef0a2b1`. A fresh staging run matched all
2,090 tracked Model files in the tested copy. The successor retains authored
null list positions through structural validation and checks incoming
members on checked writes. It keeps the earlier deferred opaque datatype
exception. The native Text workspace passed 2,098 tests with two failures
and four ignored. All 208 zero-import WASM controls passed, including the
unchanged default and GEF-configured DOT FontName controls. Both runtimes
matched the recorded constructed graph for `monospace,,serif`. Scoped Rust
1.88 native and WASM library checks passed. On the documented `test-fast`
profile, the Model library passed 742 tests with 21 ignored, including
the new construction and checked-write control. An earlier unoptimized
Model library run aborted on a test thread stack overflow. The results
use an isolated path-paired preview of the staged files. Release qualification still
requires promoting that tree to an immutable Model pin and rerunning with
that pin. [Checked list write patch](../fixtures/compatibility/upstream/eclipse-gef-dot/font-name/validate-explicit-list-writes-model.patch)

The successor tree is now available in an isolated Git mirror as
`56bdc0dac1d4f8dbb24c972fff80d926291d4fa6`. The scratch Text workspace and
three standalone lockfiles resolve the canonical URL at that revision
using the local mirror. The pinned Text crate SHA-256 is
`e583cbd730941245dbdf847306e7ae836afdd990d2b6d84cbecf0223fa3d4e32` and
the workspace lock SHA-256 is
`820383972bcffd3355563e497e081c22f161e828014f297e64f472a0dff8e5db`.
The new scratch Text copy matches a fresh application of all six Text
patches. It includes the assignment-conversion admission call omitted by
the earlier scratch copy.

The maintained pin and the immutable successor each passed 2,100 native
Text workspace tests with four ignored and zero failures. The successor
also passed all 208 shared zero-import WASM controls, the four inferred
provider context groups in two fresh WASM instances, and ten native/WASM
diagnostic ownership comparisons plus the legacy archive error-string
control. The inferred compile path retains caller-installed settings and
requires an explicit behavior selection for contracts that name an authored
Rcore behavior source. The legacy archive keeps its historical identifier
offset, while NativeV82 syntax reports the authored invalid token. Scoped
native and WASM library checks on Rust 1.88 and library Clippy with warnings
denied passed. Runtime checks made no Java calls. Canonical fetch and
Windows CI remain open.

A separate fresh combined replay on the successor Model tree used the
six-patch Text crate with SHA-256
`2dab3d1198530a596b1af9500be26de6094ae51203d3b989da87e9756084f83f`.
It matched 8,211 fresh Xtext 2.38.0 self-host rows, 44 typed-assignment
cases, and 18 reference occurrence controls on native Rust and WASM.
The self-host row SHA-256 is
`c1b5db307af23fe40fb2cf05771138754e502f0f8ae525ce44d43ed19fac5300`.
[Combined replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

### Immutable Pilot validation candidate

The first immutable successor lacked two APIs used by the range-aware
Pilot host, `link_with_failure_view` and `visit_declared_proxy_checks`.
The `--xtext-pilot-validation` staging option appends the eight Model
patches for failed-link inspection and partial validation to the Xtext
candidate. The 38-patch rebuild matches all 2,091 tracked files in the
local immutable Model revision
`1ce3d65d060508e72c463dd8edf17b65362499bf`, tree
`9abb392b2dea0ae236a0352b001b539170022bdb`.
The workspace, standalone lockfiles, Pilot host, and both replay drivers
resolve that same Model pin. The pinned Text crate SHA-256 is
`7a7e894778f69cd350cd3f50ecefa52599b210de8de58cd21312164f63867892`.
The workspace lock SHA-256 is
`b25cd132289281c22b52f4f7f735d9d8521276722b4202a13026c0da3da21b62`.
[Model staging command](../fixtures/compatibility/upstream/xtext/stage_model_candidate.py)

All 104 Pilot input hashes matched the corpus manifest. Xtext 2.38.0
admitted the three unchanged grammar files without resource or validation
errors. The host rebuilt both grammar programs, both Rcore binding parts,
and the 94-file library from scratch. The resulting pack SHA-256 is
`72001db9d6396ea8d18112a0a80f120ece37b22b7911d885eae85915a02462bd`.
Against fresh Pilot construction observations, native Rust and zero-import
WASM matched 112,174 object paths and classes, 308,360 projected scalar
reads, and 19,266 authored reference targets across 100 resources. The
construction projections were byte-identical with SHA-256
`1284580662c56d3ec8856e30cbd37db7ee06f135af1b4d489766e6459cbd44b8`.
[Pilot comparison procedure](../fixtures/native-pilot/v1/README.md#reference-target-identities)

Both targets also matched the fresh Java validation replay across 76
controls and 94 library resources. All 69 syntax-accepted controls
completed validation. All seven syntax rejections, 44 link diagnostics,
and 64 semantic issues matched, including their ranges. The library had
zero issues. The byte-identical validation projection SHA-256 is
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.
A fresh lifecycle probe reconfirmed the two null `InsideOf` lookups after
Pilot validation. The stored addresses survived and matched the Rust
and WASM construction projections. Both runtimes ran with Java guarded.
[Validation comparison procedure](../fixtures/native-pilot/v1/README.md#authored-assignment-ranges)

The same Model revision passed 226 Model integration tests and 2,100
native Text workspace tests, with four Text tests ignored. All 208 shared
zero-import WASM controls passed. Locked workspace library checks passed
under Rust 1.88 on native and WASM. The separate non-Pilot replay used the
same Model tree and the six-patch Text crate with SHA-256
`1bc491b2f90b0bece535234adc55da45615d1ce309d69d138921ae4dfdd67e22`.
It matched all 8,211 fresh Xtext self-host rows, 44 typed-assignment
cases, and 18 reference occurrence controls on both targets.
[Non-Pilot replay procedure](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

#### Empty applied datatype list members

Xtext 2.38.0 admitted the applied opaque datatype grammar, generated and
compiled it, and ran all 14 inputs. Its parameterized fragment appends
values to two list features with different applications of the same opaque
datatype. For `root id number 3`, the empty identifier contributes a null
position and the integer contributes `3`. The earlier Model validation
skipped the null position for an applied datatype. Model now checks the
declared datatype and exact application provider when validating an
authored null member. Checked edits still reject explicit null members.

The malformed tail control also exposed a compact lexer mismatch. The
predicted `id` keyword consumes its prefix before rejecting `l`, so Xtext
reports `mismatched character 'l' expecting 'd'` over UTF-16 `[21, 23)`.
Compact lexing now uses the document keyword matcher for that committed
failure and retains its consumed range.
[Fragment observations](../fixtures/xtext/opaque-datatype-text/applied-fragment-observations.json)

The 39-patch local successor is Model
`c3a346e62e0c875feba135035387010cc7f09383`, tree
`811614f59c50bd16b9805e3f05d8d0e7584e32ab`. The maintained and successor
pins each pass 2,100 native Text workspace tests with four ignored. The
successor passes all 208 zero-import WASM controls, including the 14 new
cases for admission, verdicts, stored and recovered values, and diagnostic
ranges. The separate fresh Xtext replay matched all 8,211 self-host rows,
44 typed-assignment inputs, and 18 reference occurrence controls on both
targets. The pinned Text crate used in runtime tests has SHA-256
`143f501b19a1810958c00a11e2f7d62762724c1240518c5cf2b1dece19575e49`.
Scoped Rust 1.88 native and WASM library checks passed, and the subsequent
lint-only annotation passed library Clippy with warnings denied.

The Pilot pack rebuilt both programs, both binding parts, and the library
on the 39-patch pair. Its SHA-256 is
`480cc1e13b9d89015b2151a62890c1b25a4854fd760400afec2d8a75a1660f6b`.
The strict comparison against the unchanged Java records passed for all
100 construction resources, 76 validation controls, and 94 library
validation resources. The new construction projection differs from the
preceding projection only in the rebuilt library key. The validation
projection is byte-identical to the preceding result. Native and WASM
projections agree byte for byte in both comparisons.

The independent keyword recovery replay adds 27 inputs across three
generated grammars. It compares truncated keywords, undecided and
committed shared prefixes, case-insensitive matching, and following valid
tokens. Both native pins and the immutable zero-import WASM build match
Xtext's verdicts, stored and recovered models, document messages and
UTF-16 ranges, and compact messages. Compact byte ranges match on 25
inputs. For the two supplementary inputs,
the document carries the exact surrogate ranges and compact evaluation
uses escaped messages.
[Keyword recovery observations](../fixtures/xtext/whole-keywords/keyword-recovery-observations.json)

The keyword and terminal recovery replay adds 39 inputs across four
generated grammars. It compares the shorter terminal, longer terminal,
and shared-prefix decisions before and after commitment. The
case-insensitive configuration preserves the terminal's authored case.
The corpus checks verdicts, stored and recovered models, exact document
messages and UTF-16 ranges, and compact messages. Compact range comparison
covers the 32 inputs without supplementary characters. Both native pins
and zero-import WASM reproduce the pinned Java observations.
[Keyword and terminal replay](../fixtures/xtext/terminal-token-visibility/README.md#keyword-prefixes-shared-with-terminals)

The inherited keyword collision replay compares nine errors across five
rejected grammars. Intersect had dropped an overridden ancestor terminal
from this source check even when a qualified call selected it. Admission
now examines authored calls from parser and terminal rules, including
calls under disabled guards. The unused-ancestor control compiles and
accepts both inputs. Four more executable grammars compare 66 inputs
with case-sensitive and case-insensitive keyword and terminal prefixes.
Both compiler paths match the recorded admission diagnostics, verdicts,
models, and ranges. The native Text suite passed 1,142 tests with two
ignored. The immutable successor passed all 208 zero-import WASM controls
and all-target Text Clippy. Both runtimes invoked zero Java processes.
[Inherited terminal keyword controls](../fixtures/xtext/terminal-token-visibility/README.md#keywords-bound-to-terminal-tokens)

#### Escaped grammar composition

The pinned Xtext replay verified 34 inputs across six generated grammars.
They cover escaped grammar and rule names, metamodel aliases, explicit
ancestor calls, and the contextual and declared meanings of `^super`.
In `audit.EscapedTerminalOverride`, `qualified #wrong` and `ancestor`
expect the ancestor terminal. Intersect now matches Xtext's `SUPER_TOKEN`
at UTF-16 `[10, 16)` and `[0, 8)` respectively.
[Escaped composition observations](../fixtures/xtext/grammar-admission/escaped-composition-observations.json)

Five additional generated grammars contribute 26 cases. They cover
mixed-case terminal names, two overriding ancestors, an unused middle
override, a middle override retained inside a lexer rule, and a qualified
call to the effective inherited declaration. The diagnostic formatter uses
the ordered retained terminal identities to render `RULE_MARK`,
`SUPER_Mark`, and `SUPER_1_Mark`. The parser continues to select and recover
using the resolved terminal identities.
[Shadowed terminal observations](../fixtures/xtext/terminal-overrides/shadowed-terminal-diagnostic-observations.json)

The ordinary and inferred paths compare all 60 cases against the raw
oracle messages, ranges, and models, including replay from retained
sources. The maintained native Text suite passed 1,142 tests with two
ignored. The focused native replay and all-target Text Clippy also
passed on Model successor `c3a346e62e0c875feba135035387010cc7f09383`.
All 208 shared controls passed in the successor's zero-import WASM build.
The guarded native and WASM runs made no Java calls.

#### Current-object action admission

Four additional grammar controls compare an unassigned action after an
assignment, an action in one alternative, an unassigned object-rule call
after an assignment, and two sequential unassigned object-rule calls.
Xtext rejects all four during grammar validation. Intersect's active
current-object checks now match the recorded validation messages and
authored UTF-16 ranges. For the sequential calls, Xtext also reports
`Cannot change type twice within a rule` at UTF-16 `[191, 202)` on the
second call. The comparison checks the current-object diagnostic shared
by both tools.
[Current-object admission observations](../fixtures/xtext/grammar-admission/current-replacement-observations.json)

The same pinned Java run series verified seven executable model cases
in the existing action controls. The maintained native Text suite passed
1,142 tests with two ignored. The focused native successor test and
all-target Text Clippy passed against the local immutable Model revision.
All 208 zero-import WASM controls passed on that revision. The native
and WASM runs made no Java calls.
[Existing action controls](../fixtures/xtext/resource-index/action-admission-observations.json)

The [predicate and action observations](../fixtures/xtext/grammar-admission/predicate-action-observations.json)
compare 13 ordered diagnostics across eight grammars. A direct `->` or `=>`
before `{` reports a syntax error on the two-character predicate. Admission
recovery retains the action and the later rule body. Ordinary and inferred
compilation therefore also report unresolved classifiers and a missing
capture feature at their authored spans. The controls cover multiple
alternatives and rule declarations, hidden trivia, disabled guards, and a
supplementary character earlier in the source. The existing grouped predicate
controls still compare executable models and recovery on ten inputs.
Fresh pinned Xtext replay and all 208 zero-import WASM tests passed.
The native suite passed 1,141 tests and ignored two. Its sole failure used
the previous Intersect message for two existing controls. Updating the
assertion to use the recorded Xtext message passed on a focused native
rerun. The guarded Intersect runs made no Java calls.

The [repeated predicate observations](../fixtures/xtext/grammar-admission/repeated-predicate-observations.json)
compare 25 ordered diagnostics across 12 rejected grammars. When two
predicate prefixes occur together, the diagnostic highlights the first
prefix and names the next token. Authored recovery continues through the
remaining prefixes and retains the operand for type and rule resolution.
The controls include four prefixes in succession, multiple alternatives,
a disabled guard, actions, an unresolved classifier, and an unresolved
directly predicated rule call. The latter retains both the rule name and
the complete predicated call span for its separate linking and inference
diagnostics. Ordinary and inferred compilation share the replay.
Fresh pinned Xtext verification passed. The maintained pair passed 1,142
native tests with two ignored and all 208 zero-import WASM tests. All-target
Text Clippy passed, and the guarded Intersect runs made no Java calls.

The [incomplete assignment observations](../fixtures/xtext/grammar-admission/incomplete-assignment-observations.json)
compare 22 ordered diagnostics across ten rejected grammars. An extra `=`
or an unexpected `>` after an assignment operator reports the offending
token. Recovery retains the incomplete assignment and continues parsing the
rule. Scalar and list assignments can then report the missing value type,
while presence assignments retain their boolean type. The cases cover
multiple errors in a rule, nested groups, a second unresolved call, and an
incomplete assignment immediately before the rule terminator.
The fresh pinned oracle replay matched the incomplete assignment observations. On the
maintained dependency pair, 1,142 native tests passed with two ignored,
and all 208 zero-import WASM tests passed. All-target Text Clippy passed.
The Intersect test runs made no Java calls.

The [split operator boundary observations](../fixtures/xtext/grammar-admission/split-operator-boundary-observations.json)
compare 51 ordered diagnostics across 15 rejected grammars. Recovery keeps
the parsed prefix after a split operator, skips complete nested groups in
the malformed tail, and leaves the recovered delimiter for the enclosing
expression. At rule scope it can resume at a later declaration. Ordinary
and inferred compilation compare the syntax and linking messages in order,
including their authored UTF-16 ranges. Fresh pinned Java replay verified both
the matched and remaining fixtures. The maintained dependency pair passed
1,142 native tests with two ignored and all 208 zero-import WASM tests.
All-target Text Clippy passed. The guarded Intersect runs made no Java calls.

The [opening operator observations](../fixtures/xtext/grammar-admission/opening-operator-observations.json)
compare 71 ordered diagnostics across 17 rejected grammars. A separated
predicate operator at the start of a rule or group recovers to the next
declaration or the enclosing expression. The replay covers an empty tail,
retained groups and actions, a bare call before a separated first-token
predicate, and a predicate without an operand. Ordinary and inferred
compilation compare the ordered diagnostics and their authored UTF-16 ranges.
Fresh pinned Xtext replay matched the fixture. The maintained dependency
pair passed 1,142 native tests with two ignored and all 208 zero-import WASM
tests. All-target Text Clippy passed. The guarded Intersect runs made no Java
calls.

The [recovered current-object observations](../fixtures/xtext/grammar-admission/recovered-current-observations.json)
compare 78 ordered diagnostics across 25 rejected grammars, including the
previously open combination of an incomplete assignment and an unresolved
action classifier. The authored recovery path reports current-object errors
alongside syntax, linking, and inference errors. The controls distinguish
object and scalar calls, unresolved delegates, assigned captures, alternatives,
and unordered groups. Ordinary and inferred compilation share the replay.
Fresh pinned Xtext replay matched the fixture. The maintained dependency pair
passed 1,142 native tests with two ignored and all 208 zero-import WASM tests.
All-target Text Clippy passed. The guarded Intersect runs made no Java calls.

The type-change matrix preserves the complete Xtext validation errors,
including issue codes and UTF-16 ranges, for seven rejected grammars.
A preceding required object call or simple action can cause both the
inference and current-object errors. A preceding assignment or optional
object call causes only the current-object error. A repeated call followed
by another delegate reports both errors at each call. Two companion
grammars execute and cover seven inputs. Alternative delegates construct
the selected object, and a delegate after an unordered group constructs
the replacement object. The malformed controls compare recovery and
diagnostic ranges, including the shared unordered membership category.
[Type-change observations](../fixtures/xtext/grammar-admission/type-change-observations.json)

Ordinary and inferred package compilation retain independent inference and
current-object errors at the same source range. Inferred compilation
projects each diagnostic back to its authored source. The shared replay
compares the complete message and range sets on the seven rejected
grammars. It also compares the seven executable inputs through both
compiler paths. Grammar-only entry points continue to expose the primary
diagnostic through their existing `Result` type.

The maintained native Text suite passed 1,142 tests with two ignored.
The immutable successor passed the focused native replay, all 208
zero-import WASM controls, and all-target Text Clippy. Both runtimes
invoked zero Java processes during these checks.

Four further grammars exercise independent current-object failures in one
file, inheritance with a locally valid override, inheritance with a locally
invalid override, and a valid delegation control. Xtext reports 11 errors
across the three rejected grammars. The parent retains its own errors even
when the child replaces one of its invalid rules. Ordinary and inferred
package compilation compare the full message, source, and UTF-16 range
set, including deduplication of the same inherited diagnostic during
effective grammar analysis. The valid grammar contributes three executable
inputs. A missing required value yields the same diagnostic and absent
root on both engines.
[Independent rule and parent diagnostics](../fixtures/xtext/grammar-admission/multiple-rule-diagnostics-observations.json)

The refreshed native Text suite passed 1,142 tests with two ignored. The
immutable successor passed the focused native replay, all 208 zero-import
WASM controls, and all-target Text Clippy. The Rust and WASM checks invoked
zero Java processes.

#### Earlier Model and Text snapshots

The refreshed November 28 `develop` preview passed 1,138 native Text tests
with two ignored and all 207 zero-import WASM tests using Rust 1.99.1. The
combined build matched 8,211 pinned Xtext self-host rows, 44 typed-assignment
cases, and 18 reference occurrence controls. It also passed the live getter,
opaque datatype, nullable list, isolated UTF-16, exact scalar, and 32 date
controls on both targets. The paired native and WASM output was byte-identical.
The full-suite lock differs from the maintained lock only in the source of
Model and build-support. Its SHA-256 is
`c132fd3decdf558e56cbc177a568552c90957eb6db50a55118a54de6a8667aec`.
The five Text patches produced crate SHA-256
`cd7244f3a0c0090fdbc84bc73c516eb193f86b7c58ff38c10bc6a52000f633ba`
in both the full suite and the combined replay.

The same Text and Model sources rebuilt the Pilot pack from the unchanged
corpus after verifying all 104 source hashes. A fresh Java Xtext run admitted
all three grammars with zero resource or validation errors. The rebuilt pack
matched the recorded Java construction observations for 112,174 object
paths and classes, 308,360 scalar reads, and 19,266 authored reference
targets. The native and zero-import WASM projections were byte-identical.
Their SHA-256 is `d86e8f25bfb396c4b398ca72a584727ae1c7a2a9314157ab3eb011c7c6175dc9`.
[Pilot strict comparison](../fixtures/native-pilot/v1/README.md#reference-target-identities)

Fresh validation on the same rebuilt pack matched zero issues for all 100
unchanged resources. The nine authored controls matched five exact parse
rejections and four validation issues, with byte-identical native and
zero-import WASM reports. The effective-value replay on both runtimes also
matched 1,152,093 library reads and 25,639 example reads against fresh
validated Pilot observations, including 26,488 checked getter results.
Fresh Pilot validation retained the two
`InsideOf` targets that Intersect constructs. A subsequent fragment
lookup returned two null addresses and recorded two resource errors, while
the retained targets stayed intact.
[Pilot validation and controls](../fixtures/native-pilot/v1/README.md#validation-diagnostics)

The typed-assignment patch accounts for the new `Grammar` field in the exact
layout test. The fifth Text patch selects the full Model test expectations
for explicit typed converters, ordered repeated reference publication, and
DOT's empty font-family list member.
[Full Model test patch](../fixtures/xtext/object-scalar-assignment/native-v82-full-model-tests.patch)

A subsequent paired replay on the same Model preview used Text crate
SHA-256 `d8ed5811bc6d51fa30da710b124b515b6e84772bfe2bf41b72f5af6b5c9c2b25`
and replay lock SHA-256
`a988f91f423dff1f6f71f94e4b9d2189dbdda15f25611a8ce24dfa29ee04c4df`.
Native and zero-import WASM again produced byte-identical results. This run
matched 8,211 fresh Xtext self-host rows, 44 typed-assignment cases, four
guarded pack cases, 18 reference occurrence controls, and 12 cross-resource
reference lists. The Pilot results above refer to the earlier paired sources.
[Paired replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The refreshed Text snapshot includes the current parser, lexer, and parameter
specialization changes. The 28 Model patches were restaged from
`de57edca73ab9302f20516e5171aa4c6c5d13267` and reproduced the prior staging
receipt. The paired and full-suite builds used the same five-patch Text crate,
SHA-256 `1b5cfcc11656497142f779fa0d90f83415c77da3680af44c8b6b2ce91ac6458c`.
Their lock digests match the recorded paired and full-suite locks above.
With Rust 1.99.1, the staged suite passed 1,140 native tests with two ignored
and all 207 shared tests in zero-import WASM. The paired projection was
byte-identical on both targets and matched all 8,211 fresh Xtext rows,
44 typed-assignment cases, four guarded pack controls, 18 reference
occurrence controls, 12 cross-resource reference lists, and 32 date controls.
Both guarded Intersect runs completed without Java calls.

The November 29 parser-recovery refresh restaged the same Model tree
`0c83e34d084fbee362e08e6d4eabb97d6624e302`. The five Text patches produced
crate SHA-256 `a51625b0d03844f421bc0803fe9b9c9ba074dcb3e7340045fa4952f8fe806604`
in the staged suite, paired replay, and Pilot host. The full-suite and
paired lock digests reproduced the values above. The staged suite passed
1,141 native tests with two ignored and all 207 zero-import WASM tests.
The paired native and WASM reports were byte-identical and matched 8,211
fresh Java Xtext rows, 44 typed-assignment cases, 18 reference-occurrence
controls, 12 cross-resource reference lists, and 32 date controls. The
opaque datatype, isolated UTF-16, and live getter checks passed.

The rebuilt Pilot pack verified all 104 source hashes and reparsed the
library. The strict construction comparison against the recorded Pilot
observations matched 112,174 object paths and classes, 308,360 selected
scalar reads, and 19,266 authored targets across the six examples and 94
library resources. The rebuilt pack SHA-256 is
`2c07cdf68d9258d0b57345695c2d369a12b23d4e7d12e970cfc693080350e971`.
The byte-identical native and WASM projections have SHA-256
`9b9dc0491474b7b2b1f35ab01c5d64ca77c61d2adc8a5e178e2134056b635d61`.
The projection differs from the previous snapshot only in its library key.
[Pilot strict comparison](../fixtures/native-pilot/v1/README.md#reference-target-identities)

The November 29 closeout candidate restages the maintained Text sources
with the six recorded patches. The sixth groups the pending link options
and clears the staged Clippy failure. The staged Text crate SHA-256 is
`42275b57a4628653948ced4ea1130d23987b912ad350c01774490a0d1289a56e`.
The full-suite lock SHA-256 is
`c132fd3decdf558e56cbc177a568552c90957eb6db50a55118a54de6a8667aec`.
The same Text and Model sources passed 1,142 native tests, with two ignored,
all 208 zero-import WASM controls, and library Clippy. Both the whole-keyword
and unordered-group recovery controls pass on both runtimes.
[Text staging script](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The fresh Xtext 2.38.0 comparison used the same staged Text digest and
Model sources. Native Rust and zero-import WASM produced byte-identical
projections and matched all 8,211 self-host rows, 44 typed-assignment inputs
across 13 grammars, 18 reference occurrence controls, 12 cross-resource
reference-list controls, and 32 date policy cases. The guarded Rust and
WASM replays made no Java calls. The paired replay lock SHA-256 is
`a988f91f423dff1f6f71f94e4b9d2189dbdda15f25611a8ce24dfa29ee04c4df`.
[Paired replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The rebuilt Pilot pack used the same staged dependency pair and preserved
all 104 pinned source hashes. Its strict construction replay matches
112,174 object paths and classes, 308,360 selected scalar reads, and 19,266
reference targets across 100 resources. The strict diagnostic replay matches
all 76 controls and 94 library resources. The native and zero-import WASM
projections are byte-identical for both comparisons. The pack SHA-256 is
`663141104899a222de12cdaadf007a742a723245565a41ae2ec6ab126f618e37`, and the
construction projection SHA-256 is
`9cc60411e70682b0b47541d583dca5bdb1c740ab3def7b4adc5683237d9a443c`.
[Pilot diagnostic replay](../fixtures/native-pilot/v1/README.md#authored-assignment-ranges)

With the two staged Pilot loader patches, a separate rebuild reproduced
all 13 diagnostic control rows and 94 library validation rows by file.
Both runtimes matched all six Pilot syntax messages and ranges. They also
reproduced the seven located unresolved references, including both
occurrences of the duplicate spelling. Pilot link codes and messages and
the additional part-type validation issue remain open. The control pack
SHA-256 is `f27ffc73228f701782290b473d081ea0e371a76b1b0f95309e7eef2089cdcc4d`.
The byte-identical native and WASM control reports have SHA-256
`7742fcc459d4cdd8554e335add5848a27cb0c032b3131eddf414850ef90dc20c`.
Neither Intersect runtime invoked Java.
[Pilot diagnostics replay](../fixtures/native-pilot/v1/README.md#additional-invalid-input-controls)
[Staging and replay commands](../fixtures/compatibility/upstream/xtext/README.md#xtexts-own-grammar)

The same refreshed candidate rebuilt the Pilot pack after verifying all
104 unchanged source hashes. A fresh Java admission run reported zero
resource or validation errors on the three original grammars. The new
native and zero-import WASM construction projections were byte-identical.
They matched the retained Pilot oracle on 112,174 object paths and classes,
308,360 selected scalar reads, and 19,266 authored reference targets
across all 100 resources. The new pack SHA-256 is
`aea25c2120d9230e3d716a25624e23598b094727f0cedb6f9ba5ff2de9ff1c7b`.
The projection SHA-256 is
`79b442fd0455433150d8646facb6abe74c6b5df4d6bd7834808d773536bc0432`.
[Pilot construction comparison](../fixtures/native-pilot/v1/README.md#reference-target-identities)

Effective values and validation were also rerun on that pack. The
native and zero-import WASM reports were byte-identical. They matched
1,152,093 library reads and 25,639 example reads, including 26,488 getter
results, against fresh Pilot observations. Validation completed on all
100 unchanged resources with zero issues in both toolchains. Nine authored
controls matched five syntax rejections and four validation issues.
The validation projection SHA-256 is
`bcfe8e61914aa81dad8907f9936a43b22a5902700e3c2f4cb794788618c1b80b`.
The control projection SHA-256 is
`6c09d5382a4321c224ed85a401ae246ec877fb7fd80dc822f7368cde040ecaab`.
The fresh fragment probe reproduced the two null lookups after validation
while both validated objects retained their reference targets.
[Pilot validation and controls](../fixtures/native-pilot/v1/README.md#validation-diagnostics)

Twelve further authored controls on the same pack used fresh Pilot diagnostics
and byte-identical native and zero-import WASM projections. All three agreed
on the six syntax rejections. Two rejection messages matched exactly. The
reversed multiplicity bounds were accepted and passed validation in both
toolchains. Five unresolved references exposed a difference in diagnostic
reporting and validation completion.
[Invalid-input observations](../fixtures/native-pilot/v1/invalid-control-observations.json)

The next staged replay uses the compact parser's decision graph to name
the opening token of a rejected table-driven call choice. The incomplete
connection now matches Pilot's message and range. The other eleven
controls and all 94 library validation results are identical to the
previous replay. Native Rust and zero-import WASM agree byte for byte.
The rebuilt pack SHA-256 is
`f9cf0387d303f32d1d2cc19948a4318ba2f90382faee0bf1c47a1ecebbf1aca8`.
The projection SHA-256 is
`b628caf64b29b04b672f2df893befc94f3e6f392e95114f067cec9e49b387afa`.
On the maintained dependency pin, 1,140 native tests and 207 zero-import
WASM tests passed, with two native tests ignored. The shared suite includes
six independent cases freshly regenerated by Xtext 2.38.0.
[Independent opening-choice observations](../fixtures/xtext/whole-keywords/opening-table-choice-observations.json)

The guarded required-repetition replay also matches Pilot's dangling
type message and range. Both Rust targets produced byte-identical
results. The other 11 controls and all 94 library validation rows
reproduce the previous replay. The rebuilt pack SHA-256 is
`81010de32828192f00f6849b4571f9a7c862962bacc086759a6a18c842d808c8`.
The projection SHA-256 is
`97921c2b426da62ce76285b16b735287e95bc15767aa9b68b3bc904ab6065841`.
The maintained pin passed 1,140 native tests, with two ignored, and all
207 zero-import WASM tests. Both runtimes completed without Java calls.
[Required repetition decision observations](../fixtures/xtext/prediction/required-repeat-decision-observations.json)

After the guarded-iteration recovery change, the rebuilt Pilot pack
produced the same byte-identical native and zero-import WASM output for
the 12 authored controls and 94 library validation rows. All 104 input
hashes still match. The pack SHA-256 is
`fb08e0daab683fcefe37ccbeb5d3bc11c50cf96b3926b5225a87ad2d50077340`.
The maintained pin passed 1,140 native tests, with two ignored, and all
207 shared WASM tests. The independent continuation controls checked
accepted and recovered models on both targets.
[Required repetition continuation observations](../fixtures/xtext/prediction/required-repeat-continuation-observations.json)

The optional-call choice replay resolves the incomplete multiplicity
diagnostic. It names the rejected closing bracket and highlights the
opening bracket, as Pilot does. The other 11 controls and all 94 library
validation results reproduce the previous replay. Native Rust and
zero-import WASM produced identical output. The rebuilt pack SHA-256 is
`890f0bce063aa95ec1371003038f05106ac0cdd2be79a7c57bcf8366b5fe1f95`.
The projection SHA-256 is
`7c95a087b37b16cdaf43df44d7f147c08b9b60a29f27ed2b828816dd6041f0f3`.
On the maintained pin, 1,140 native tests and 207 shared WASM tests
passed, with two native tests ignored. The shared suite now includes
44 independently generated Xtext cases covering the choice.
[Optional-call choice observations](../fixtures/xtext/whole-keywords/optional-call-choice-observations.json)

The full-predicate repetition change matches all 104 independent cases
for parse verdicts, projected models and document diagnostics. The
maintained pin passed 1,140 native tests, with two ignored, and 207
zero-import WASM tests. The rebuilt Pilot pack
`0a976c014e00237074cd42db614fba0d2c001bcfb9ae6f22d84e45d824640812`
reproduced the previous 12 control and 94 library validation results
on native Rust and WASM. That replay still differed on the malformed
constraint diagnostic.
[Full-predicate repetition observations](../fixtures/xtext/prediction/full-repeat-failure-observations.json)

The subsequent fragment-boundary change resolves the malformed constraint
diagnostic on the rebuilt Pilot pack. Both Rust targets match all six
syntax rejections in message and range. The other eleven controls and
all 94 library rows reproduce the previous replay. Both runtimes emit
identical projections and WASM reports zero imports. The pack SHA-256 is
`8dc70125bada482510f3b9f25e1330c4c729e87ad6761f11663b52a9a056c00a`.
The projection SHA-256 is
`823716cdd03f169ab87a74002b0ca56e3b16357cd13e03af7f1c7fac4904996a`.
The maintained-pin test suite passes 1,140 native tests, with two ignored,
and all 207 shared WASM tests.
[Fragment predicate observations](../fixtures/xtext/prediction/fragment-repeat-predicate-observations.json)

#### Parity and release gap register

| Gap | Evidence and closeout disposition |
| --- | --- |
| Release-pinned datatype admission | Xtext admits grammars that declare an optional stored opaque attribute and diagnoses conversion when an input writes it. The release-pinned Intersect path requires an explicit conversion provider during admission. The isolated five-patch Model candidate and one Text patch implement deferred conversion. Release integration requires an immutable Model revision exposing that API and the corresponding Text preparation change. The explicit-default controls validate as Xtext grammars and stop at generated EMF provider compilation. [Datatype conversion evidence](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps) |
| Provider-backed assignments and reference occurrences | Assignments such as `EString` and `EInt` into an imported `EJavaObject` slot require the exact typed provider and newer Model and Text APIs. The opaque-attribute candidate alone still refuses these grammars. The staged replay checks stored scalar types and values after a package JSON reopen, ordered repeated linked targets, and guarded pack loads in both host-cache and revalidation modes. Release integration still needs the reference occurrence API and verification against the final pinned dependency. [Combined replay](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps) |
| Isolated UTF-16 string values | The staged EString wire preserves isolated units in stored strings. Quoted source generation now round-trips nine cases, including linked names. The maintained Model pin still uses the scalar-only representation. [Paired replay](../fixtures/xtext/default-converters/README.md#generated-model-evidence) |
| Pilot effective values and validation | The staged KerML/SysML host matched 112,174 object paths and classes and 19,266 authored targets at construction. The Model `develop` preview and Pilot completed validation with zero issues on all 100 unchanged resources. Two authored inputs matched four nonempty validation issues. The all-field comparison tracked 25,822 differences in raw reads of values Pilot marked unset. Fresh Xtext fragment lookup finds both `InsideOf` targets before transformation and returns null afterward. Both stored targets survive and match the construction projection. Four smaller KerML controls match all eight authored targets and retain successful post-validation lookups in Pilot. [Pilot validation and fragment lookup](../fixtures/native-pilot/v1/README.md#pilot-validation-and-fragment-lookup) |
| Pilot diagnostics on invalid input | In the staged 76-control replay, all 69 syntax-accepted inputs complete validation. It matches seven syntax rejections, 44 link diagnostics, and 64 semantic issues, including all ranges. The new range API covers selected scalar token and retained datatype-rule assignments. Additional assignment forms and validation controls remain unverified. [Invalid-input observations and ranges](../fixtures/native-pilot/v1/README.md#additional-invalid-input-controls), [Assignment range replay](../fixtures/native-pilot/v1/README.md#authored-assignment-ranges) |
| Java oracle nontermination | Some nullable repetitions exhaust the Java heap or time out. Intersect reports non-consuming repetition and stops. Preserve these as explicit behavioral differences with their limits and termination outcomes. [Nullable repetition controls](../fixtures/xtext/prediction/scoped-empty-repeat-admission-observations.json) |
| Java generation of recursive terminal choices | Six declarative grammars validate in Xtext and fail during lexer generation. Intersect also refuses four. It admits two with finite prefixes of twelve opening parentheses. Java loop controls compare verdicts and models on 18 inputs. Two executable shorter recursive controls account for the diagnostic difference after commitment. The original twelve-opening recursive sources have no executable Java baseline. [Generation and execution controls](../fixtures/compatibility/upstream/xtext/README.md#recursive-terminals) |
| Java compilation of scoped fragment predicates | Fourteen automatic-backtracking grammars with scoped fragment calls pass Xtext grammar validation and parser generation. The generated Java refers to an undefined `$current`, so these cases have no executable Java baseline. Fourteen companion object-rule grammars compile and supply 174 executable comparisons. [Fragment compilation observations](../fixtures/xtext/parser-backtracking/scoped-fragment-compilation-observations.json), [Object-rule observations](../fixtures/xtext/parser-backtracking/scoped-object-choice-observations.json) |
| Grouped terminal negation beyond single-character sets | Intersect rejects general multi-element negations and calls whose operands cannot be projected to a single-character set. The captured Java runs report generation or compilation failures for the corresponding refusal cases. Preserve those reproducers and use an executable Java control to qualify any wider support. [Inline observations](../fixtures/xtext/grouped-terminal-negation/inline-sequence-recovery-observations.json), [Called-rule observations](../fixtures/xtext/grouped-terminal-negation/callee-sequence-admission-observations.json) |
| Coverage beyond the pinned corpora | Admission, generation, Java compilation, execution and constructed-model equivalence are distinct checks. The current corpora cover many executable grammars and refusal cases. Combinations outside those corpora remain unverified, including recursive terminal decisions outside the recorded proofs. [Recursive terminal qualification](../fixtures/compatibility/upstream/xtext/README.md#recursive-terminals) |
| Multiple grammar admission diagnostics | Ordinary and inferred NativeV82 compilation compare 303 diagnostics across 82 rejected grammars. The 19 inherited boundary controls compare 99 diagnostics, including child links to unfinished parent declarations. Three standalone controls compare four diagnostics. Thirteen argument controls compare 22 diagnostics, including unresolved names, missing arguments, duplicates and mixed ordering. The follow-up return-clause replays cover 290 diagnostics across 32 rejected grammars, including inherited rule and classifier resolution. [Rule boundary recovery observations](../fixtures/xtext/grammar-admission/rule-boundary-recovery-observations.json), [Standalone rule boundary observations](../fixtures/xtext/grammar-admission/standalone-rule-boundary-observations.json), [Rule argument linking observations](../fixtures/xtext/grammar-admission/malformed-rule-argument-observations.json), [Rule argument validation observations](../fixtures/xtext/grammar-admission/rule-argument-validation-observations.json), [Unmarked rule boundary observations](../fixtures/xtext/grammar-admission/unmarked-rule-boundary-observations.json), [Current-object admission](#current-object-action-admission) |
| Diagnostic parity outside the proved continuations | Exact choice diagnostics remain unverified where the continuation classifier falls back. The compact replay covers local and caller-only insertion, deletion, and mismatches including EOF for required keywords, selected terminal assignments, and terminal, keyword, and selected datatype reference spellings after a qualified assigned choice. A separate replay covers deletion and mismatch for isolated-unit keywords. The three-arm replay covers disjoint and joined token steps, including shared tokens that retain different subsets of the arms. The early-return replay covers required, optional, and repeated keyword continuations, including overlapping paths in one or two outer callers. Joined and unequal-length branches within the called arms are covered. Shared cycles within called arms and across tested local and outer returns are covered. Acyclic joins of unequal-length paths are covered on both sides of the diagnostic cutoff. The predicate replay covers local predicates in called rules before and after the shared prefix starts. Scoped predicates with fixed keyword and visible terminal operands are covered. The fixed operand's proof follows hidden-token overrides and restores them on return. Lookahead applies the active caller's policy when reporting the rejected token. Scoped operands with alternatives of equal or unequal lengths are covered. Nested predicates with inherited and independent scopes are covered for consuming and nullable operands in the default configuration. Nullable scoped choices now cover fixed limits of three, four, and five tokens, automatic backtracking, and backtracking with fixed limits from one through five. Two further nullable layouts compare multiple operand bodies and independently scoped alternatives under fixed lookahead, automatic backtracking, and both settings together. Five case-insensitive variants cover the same decision under default settings, fixed lookahead and automatic backtracking. Additional limits and hidden-token layouts remain unverified. Other choice shapes, reference spelling forms, and isolated-unit combinations need focused comparisons. [Choice and keyword replay](../fixtures/xtext/whole-keywords/README.md#whole-parser-keywords), [Unequal-length replay](../fixtures/xtext/datatype-rules/README.md) |
| Compact parser recovery | The finite-composition, finite-tail, and supplementary-character replays match all recorded messages and ranges, including 42 parser errors after a failed token. A separate replay verifies required-token insertion, single-token deletion, and called-rule resynchronization with and without a lexer error. Recovery beyond the recorded continuations remains subject to the diagnostic coverage gap above. [Multiple-error replay](#multiple-parser-errors-in-compact-evaluation) |
| Generic opaque datatype calls | Parser-rule and terminal-rule assignments use the destination application. Sixty-three list controls compare repeated assignments, ordered duplicates, Unicode spellings, and combinations of lexer, parser, and converter errors. Direct opaque returns are rejected as cross-reference spellings. An `EString` wrapper passes through the original spelling in the tested cases. Named parser entries match the oracle's raw returns and recovery in 13 cases. The datatype-only control validates in Xtext and stops at parser generation. Intersect requires a model context to prepare that declaration library for execution. Seven further grammars exercise 66 cases with nested applications in scalar and list features, including assignments from the same rule into two different applications. Additional provider and grammar combinations remain unverified. [Nested observations](../fixtures/xtext/opaque-datatype-text/nested-applied-observations.json), [Applied datatype observations](../fixtures/xtext/opaque-datatype-text/applied-default-observations.json), [List observations](../fixtures/xtext/opaque-datatype-text/applied-list-observations.json), [Cross-reference observations](../fixtures/xtext/opaque-datatype-text/applied-reference-observations.json), [Named-entry observations](../fixtures/xtext/opaque-datatype-text/applied-entry-observations.json), [Default-entry probe](../fixtures/xtext/opaque-datatype-text/applied-root-observations.json) |
| Imported generic class inheritance | Four grammars and 27 inputs verify raw containment, separate closed containments, and a parser rule returning the raw classifier. Text retains distinct applied parents and exact inherited providers. Imported generic class combinations outside these cases remain unverified. [Closed-only control](../fixtures/xtext/opaque-datatype-text/closed-parent-observations.json), [Explicit return control](../fixtures/xtext/opaque-datatype-text/explicit-box-observations.json), [Inherited application observations](../fixtures/xtext/opaque-datatype-text/inherited-applied-observations.json) |
| Closed generic assignment compatibility | The maintained Text build rejects a crossed generic assignment at package compilation. Xtext constructs and structurally validates these models. The staged preview publishes the same crossed containment links using exact evidence from parser writes. Ordinary Model validation still enforces the applied reference domains. [Crossed containment observations](../fixtures/xtext/opaque-datatype-text/crossed-parent-observations.json), [Staged qualification](#12-hour-handoff) |
| Closed generic cross-reference compatibility | The preceding Text candidate rejects crossed generic links on admission. The linked-reference preview uses the declared classifier's raw view for built-in NativeV82 resolution when exact conformance fails. Eight Xtext controls cover earlier and later declarations and cases where the authored target is narrower than the resolved object. Model checks the published edge at its exact position. Nine further cases verify scalar replacement and repeated targets in unique lists on both runtimes. [Reference shape observations](../fixtures/xtext/opaque-datatype-text/generic-link-shape-observations.json), [Correctly typed control](../fixtures/xtext/opaque-datatype-text/closed-links-observations.json), [Crossed link observations](../fixtures/xtext/opaque-datatype-text/crossed-link-observations.json) |
| Generic opposite metamodel admission | The preceding staged Model rejects this Ecore model with `Inconsistent opposite …integersOwner` because different runtime projections of one generic member have different owner keys. The preview qualifies the reciprocal by exact classifier and member declarations. It matches all ten Xtext models across crossed and correctly typed scalar assignments, including reciprocal links and replacement. [Crossed opposite observations](../fixtures/xtext/opaque-datatype-text/crossed-scalar-opposite-observations.json), [Correctly typed control](../fixtures/xtext/opaque-datatype-text/closed-scalar-opposite-observations.json) |
| Xbase host integration | Java library discovery, general overload resolution, and type inference still need explicit host support. The declarative grammar runtime derives its behavior from the grammar, metamodel and providers. [Java runtime boundary](#java-runtime-boundary) |
| Inferred settings behavior selection | Inferred compilation requires an explicit selection when a computed setting contract names an authored Rcore behavior source. Caller-installed host settings can still compile without an Rcore behavior source. The two paths have separate controls. [Source-backed setting control](../tests/text-acceptance/shared/xtext_inferred_contexts.rs), [Host setting control](../crates/intersect-text/tests/general_text.rs) |
| Legacy archive diagnostic offset | Legacy inference replay restores `[16, 17)` for the malformed archive grammar and preserves the four-field error string. NativeV82 syntax retains the authored invalid token range `[15, 16)`. [Archive diagnostic control](../crates/intersect-web/tests/diagnostic_identities.rs) |
| Collection write validation | Earlier immutable builds failed four checked write tests. The Pilot-qualified immutable candidate passes all four while preserving null members in both DOT FontName replays. Canonical release qualification remains open. [Computed values](../tests/text-acceptance/tests/core/computed_state.rs), [Converted edits](../tests/text-acceptance/tests/language/conversion.rs), [SQLite lists](../tests/text-acceptance/tests/sqlite/conversion.rs), [Web writes](../crates/intersect-web/tests/inferred_computed_collections.rs) |
| Windows API contract qualification | The refreshed default and components inventories pass locally and match the WASM inventories byte for byte. The Windows CI contract check remains to be run on the release candidate. [CI contract checks](../.github/workflows/ci.yml) |

Nine configured nullable scoped choices match Xtext on 102 inputs, including
the retained grammar reopen. Fixed limits of three, four, and five tokens
commit to the `enum` arm for `root same one "label" near end part B` and
report a mismatch at `part`. Automatic backtracking accepts that input
with or without the tested fixed limits. When a visible line comment
interrupts the scoped `LABEL` operand, backtracking by itself selects a
rule that reports the comment as extraneous and recovers the member.
With fixed lookahead, both probes fail and the enclosing choice rejects.
The one- and two-token inline choices name the opening `same` token.
The three-, four-, and five-token table-driven choices respectively name
`!label`, `near`, and `end`. Document analysis matches exact messages,
ranges and recovered models. Compact evaluation matches the 95 cases
with at most one syntax diagnostic.

A further 96 inputs across eight configured grammars cover two nullable
layouts. One uses alternative operand bodies for `LABEL` and `STRING`. The
other assigns different hidden-token policies to `Payload` and `Quoted`.
Under backtracking alone, a comment between `one` and the quoted value
is reported at that comment. With four-token lookahead and backtracking,
the enclosing choice reports `end` and retains an empty member list.
The replay compares all document diagnostics and recovered models. It
checks exact compact messages on 90 inputs with at most one diagnostic.

The case-insensitive replay adds 70 inputs across five grammars. The arms
spell shared keywords with different casing. Document diagnostics now
use the compiled token graph to distinguish inline decisions from table
decisions and report the source spelling of the rejected token.
The comparison includes default prediction, four-token fixed lookahead,
automatic backtracking, and backtracking with two- and four-token limits.
[Configured observations](../fixtures/xtext/whole-keywords/three-way-assigned-choice-observations.json)

#### Multiple parser errors in compact evaluation

Compact and document evaluation match the three Xtext 2.38.0 diagnostics
for `root #(x)? #(x)! end final .`. The first marks the lexer mismatch on
`#(x)?`, the next reports the missing `;` at `end`, and the last reports
the missing `:` at `final`. The same replay checks hidden comments between
matches, an EOF mismatch after an insertion, and a later token mismatch.
With `root #(x)? #(x)! stray ; end final .`, compact evaluation reports
the extraneous `stray` at `17..22`, consumes the expected `;`, and reports
the missing `:` at `final` at `29..34`. The replay also checks deletion
before an assigned terminal across a hidden comment, insertion of that
terminal, and two consecutive deletions. Compact evaluation rolls back
the resource in all eight cases.
[Multiple-error observations](../fixtures/xtext/recursive-terminals/lexer-then-parser-recovery-observations.json)

Eight further cases exercise called-rule resynchronization. For
`root #(x)? #(x)! end noise close ; final word`, both modes match Xtext's
lexer error, the mismatch on `noise` at `21..26`, and the mismatch on
`word` at `41..45`. Compact and document evaluation derive the return
tokens from the same grammar graph. In nested calls, the replay's left
caller resumes at `;` and the right caller resumes at `/`. The compact
resource stays rejected throughout recovery.

The replay repeats all 16 cases without the offending lexer text. For
`root #(x)! end noise close ; final word`, compact evaluation reports the
mismatch on `noise` at `15..20` and the mismatch on `word` at `35..39`.
Compact evaluation rolls back resources with committed parser repairs
even when the lexer succeeds. A separate whole-keyword control checks
that deleting a token and matching its replacement keep adjacent repair
diagnostics suppressed until the next ordinary match.

The suspended-caller replay preserves errors already reported by a called
rule when the caller later fails its required suffix. For
`root variation : mode : unit part near end`, the choice diagnostic names
EOF and attaches to `variation`. The caller's missing `finish` diagnostic
attaches to `end`. Five such cases previously lost the first diagnostic.
Exact compact messages and ranges are now checked on 51 previously
unchecked inputs across three-way choices, optional calls, recursive
terminal loop controls, and inherited recursive terminals.
[Assigned-choice observations](../fixtures/xtext/whole-keywords/three-way-assigned-choice-observations.json)

An audit of 1,902 previously unchecked compact rejections enabled exact
message and range checks for 1,683. The 753 terminal-continuation,
sequence-exit, and scoped-lookahead cases already matched. Compact parsing
now also uses the compiled unordered entry and exit checks, with the
active caller's return context. That corrected 496 of 715 mismatches in
the two unordered replays. A fresh Java run reproduced 15 corrected cases
across four grammars. A repeated optional `caption`, for example, now
reports the unordered decision's rejected token before the caller tries
to match `end`.

The next replay verified the remaining 219 cases. Compact mode now uses
the compiled required-member checks and preserves the rejected lookahead
in backtracking decisions, matching 179 additional messages and ranges
exactly. The other 40 match the required-membership failure and its range.
Both test paths normalize the generated Java predicate and accessor names
to Intersect's portable membership diagnostic. Together the replays check
all 1,149 recorded unordered rejections.
[Unordered exit observations](../fixtures/xtext/unordered/first-token-exit-observations.json),
[Shared-follower observations](../fixtures/xtext/unordered/shared-follower-open-gap-observations.json)

A separate audit found 205 substantive diagnostic differences among 494
equivalent-member rejections after normalizing generated membership names.
Equivalent members with shared repeating prefixes now use the compiled
table-exit check in both parsers. An inline decision can still leave after
the first member and report that a required member is missing. On entry,
the table rejects a token outside both the member openings and caller exit.
The replay now matches 357 rejection cases exactly and 137 membership cases
by portable reason and range. A fresh Java run reproduced 18 controls.
Four other nullable-member corpora now check exact compact messages and
ranges for all 1,065 recorded rejections.
[Equivalent-member observations](../fixtures/xtext/unordered/equivalent-required-member-observations.json)

### Java runtime boundary

The Java runtime stays confined to the oracle. Language-specific linking,
conversion and computed settings use explicit host providers. The unchanged
GEF DOT grammar exposed a rule-name assumption in the deferred conversion
preview. Its parser rule `ID` returns an opaque datatype. The staged fix
selects the declared datatype's conversion path and diagnoses a missing
provider at the authored identifier when the input writes it. [DOT and datatype provider evidence](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps)

The configured nullable choice replay derives its diagnostic classification
from the Rust grammar graph, the authored lookahead limit and the active
hidden-token policy. The pinned Java observations supply the expected
messages. This check covers the recorded declarative choices and their
recovery paths.

In the generic datatype controls, `XtextOpaqueDefaults` selects Java Xtext
conversion conventions only when the caller installs that adapter.
Conversion uses the retained rule declaration and the destination Model
application. Generic class registration resolves the raw view by exact
Model declaration identity. The specialized parent views remain available
when Model resolves inherited attributes.
[Opt-in adapter](../crates/intersect-text/src/rule_conversion.rs),
[Imported schema registration](../crates/intersect-text/src/inference.rs)

Xbase library discovery, general overload resolution and type inference
are open host integration work. Eclipse IDE services and arbitrary
Java/Xtend extensions are outside the declarative grammar objective.
[Xbase integration evidence](../fixtures/compatibility/upstream/xtext/README.md#strict-domainmodel-construction)

### Current Text worktree dependency rehearsal

The isolated rehearsal captured the working Text sources at HEAD
`69e2303c7f3ce57c189ea2d8856f54ade1cab0be` and resolved Model and its build
support at `319b9b96886b20870036d2befb8c34983d613c80`, tree
`b56475d0fac16e080181e86f54d0470bbf6fdea2`. Cargo resolved the workspace and
three standalone lockfiles offline after updating all ten local manifests.
The captured source list SHA-256 is
`bfc8ae8981c31a1fc7ae03600793f50e296668200d2546eeaaae301e9f23432f`.

The dependency-only rehearsal exposed three native failures. The stored
opaque datatype replay still required an explicit conversion registry at
preparation, and both DOT FontName tests expected the older provider
requirement. The isolated candidate applies the previously qualified Text
changes for deferred conversion, typed assignments, and generic containment
and reference views, with their paired assertions. Its Text patch SHA-256
is `0a05eeb29a83212b32730882a957be350312020715bce647374b3dc6fee96a92` and its workspace
lock SHA-256 is `1961306524b34a200af4f340b2fc5efd648d7b8583e9c30afebd139c56cbf823`.

The paired snapshot passed 1,143 native Text tests with two ignored, all
209 shared zero-import WASM tests, and strict Text Clippy. Load and Web
passed native all-target and WASM library checks using the pinned build
context. The runtime checks made no JVM calls.

GitHub returned no commit for `319b9b96886b20870036d2befb8c34983d613c80`.
It returned the maintained Model pin and the staged revision's base
`de57edca73ab9302f20516e5171aa4c6c5d13267`. Canonical dependency resolution
therefore remains open. The prepared pin patch has SHA-256
`1f7b0bdc355b3b552630ba5b00402ee4fe307b57e717b1a41950ddacdc4f32f1`.
[Model base revision](https://github.com/mercurio-labs/intersect-model/commit/de57edca73ab9302f20516e5171aa4c6c5d13267)

#### Current local paired branches

Text branch `codex/xtext-parity-paired` retains commit
`67b3ffaf5b6e56b7091bd6450cfdb2cb2a55ad9f` on top of the Web archive fix
`3b2d1b0b38b5a554e91f9f7e2fc83f636441b21a`. Model branch
`codex/xtext-parity-model` retains commit
`319b9b96886b20870036d2befb8c34983d613c80`. Both are local branches. The
paired Text branch pins Model and build support at the same revision
through the canonical URL in ten manifests and four lockfiles. The
workspace lock SHA-256 is
`874999ac5c93316f70a911775a9a5c65f5778a73d7750d333c4276bea6526e51`.

Twelve offline locked dependency graphs resolved the pair across the
workspace and three standalone crates for macOS ARM64, WASM, and Windows
MSVC targets. A fresh Cargo Git cache fetched from the local Model checkout
using a command-scoped redirect. The resulting metadata kept the canonical
source identifiers. From a separate checkout of the paired Text branch,
set `model_repo` to the absolute path of the Model repository containing
the local branch and fetch the locked dependencies.

```sh
CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1 \
  GIT_CONFIG_KEY_0="url.file://${model_repo}.insteadOf" \
  GIT_CONFIG_VALUE_0=https://github.com/mercurio-labs/intersect-model.git \
  cargo fetch --locked
```

The locally restored source pair passes 1,146 native Text tests with two
ignored and 212 shared zero-import WASM tests. The tested sources differ
from the paired Text commit only in the dependency URL in the manifests
and lockfiles. With the canonical URL and locally restored objects,
the native Load and Web suites pass. The zero-import Web WASM replay
passes the 244 frozen requests and the durable archive controls. The
Intersect runtime checks made no JVM calls.

GitHub's commit lookup returned no result for the staged Model SHA.
Canonical fetchability, Windows execution, and publication qualification
remain open.

#### Pilot replay on the local paired branches

The Pilot host and all three replay manifests resolve Text
`67b3ffaf5b6e56b7091bd6450cfdb2cb2a55ad9f` and Model
`319b9b96886b20870036d2befb8c34983d613c80`. All 104 inputs match their
manifest hashes. A fresh Xtext 2.38.0 admission run reported zero resource
or validation errors across the three unchanged grammars. The language
host rebuilt and self-checked its pack using the declared computed
settings. The pack SHA-256 is
`d70a61182fe192d180dc38edc4c10fc8e0e0a034e1d2acb8fcd44c2ce584600b`.

The native and zero-import WASM construction projections are byte-identical.
Against the retained checksum-verified Pilot observations, the 94 library
resources match 109,826 object paths and classes, 18,939 authored targets,
and 1,152,093 effective scalar reads across 35 fields. The six example
projections match another 2,348 objects, 327 authored targets, and 25,639
effective scalar reads.

The validation projections are also byte-identical on native Rust and
zero-import WASM. They match seven syntax rejections and their ranges,
44 link diagnostics, and 64 semantic diagnostics across 76 controls.
The 94 library resources all complete with zero validation issues.
The projection SHA-256 is
`d534f0c7d3d1a39909fd41dda67bc70a979189b0b569a0622a5dd32202ce2e97`.
The Intersect runs made no JVM calls. The previously recorded differences
in raw reads for unset fields and two post-validation lookups remain covered by the
[Pilot lifecycle comparison](#effective-scalar-reads-on-the-rebuilt-pilot-pack).
[Pilot fixtures and verification procedure](../fixtures/native-pilot/v1/README.md)

#### Unchanged Pilot replay on the current Text pair

All 104 inputs match their pinned SHA-256 hashes. A fresh Eclipse Xtext
2.38.0 admission run reported zero resource or validation errors across
the three unchanged Pilot grammars. The refrozen library pack was built
from the paired Text snapshot above with Rust 1.100.0. Its SHA-256 is
`b19a0ab0274d83f39640aa6961d3481e5344e16ec69269c0140c07611a48cfb4`.

The native and zero-import WASM runners built with Rust 1.99.1 produced
byte-identical projections and made no JVM calls. The strict comparison
against the retained Pilot Java outputs matched 112,174 object paths and
classes, 308,360 selected scalar values, and 19,266 resolved reference
targets across six examples and 94 library resources. The validation
comparison matched seven syntax rejections and ranges, 44 link diagnostics,
and 64 semantic diagnostics across 76 controls. All 94 library resources
had zero validation issues. The rebuilt pack has a new library cache key.
The construction and validation observations match the earlier replay.
[Pilot input manifest and comparison procedure](../fixtures/native-pilot/v1/README.md)

#### Effective scalar reads on the rebuilt Pilot pack

The latest staged Text snapshot was checked against all 390 Rust source files
in the worktree's crates. The same 21 paired companion changes account for the
differences. The rebuild used Model `319b9b96886b20870036d2befb8c34983d613c80`,
Rust 1.99.1, and the 104 SHA-256-verified Pilot inputs. The pack SHA-256 is
`91425a3c68f18208ff06c8966668a38faf55ea1201546f4be6b523deeb2dbd1e`.

The native and zero-import WASM library reports are byte-identical. Across
94 resources, the strict comparison matched 109,826 object paths and classes,
18,939 authored reference targets, and 1,152,093 effective scalar values
over 35 fields. It used 1,126,343 stored reads and 25,750 reads through the
declared `MembershipNames` and `UsageVariability` getters. The retained Pilot
observations were checked against their recorded checksums.

The six baked examples also produced byte-identical native and zero-import
WASM reports. They matched 2,348 object paths and classes, 327 authored
reference targets, and 25,639 effective scalar values, including 738 getter
reads. Both Intersect replays ran with Java unavailable.

Direct stored comparison with the pre-validation Pilot snapshot reproduces
25,822 differences, all on fields Pilot marked unset. Between the two
Pilot snapshots, validation changes 72 `isConstant` values and their set
flags. The other differences concern `memberName`, `memberShortName`, and
`isVariable`. The effective comparison checks those values through their
declared getters.
[Stored and effective value comparison](../fixtures/native-pilot/v1/README.md#standard-library)

The separate post-validation reference comparison matched 18,937 of the
18,939 authored targets. Pilot reported unresolved `source` and `target`
redefinition references for `InsideOf` in `Occurrences.kerml`. Intersect's
constructed targets match the pre-validation Pilot snapshot for both.

### 12-hour handoff

The [argument-validation handoff candidate](#argument-validation-handoff-candidate)
established the handoff baseline. The [final local handoff candidate](#final-local-handoff-candidate)
records the frozen revisions, package digest, and results of the fresh Pilot
and non-Pilot replays. The [post-handoff paired qualification](#post-handoff-paired-qualification)
records the later source bundle and replays. The [current worktree Pilot replay](#unchanged-pilot-replay-on-the-current-text-pair)
qualifies the newer local dependency pair on the unchanged Pilot corpus.
The [rebuilt Pilot pack replay](#effective-scalar-reads-on-the-rebuilt-pilot-pack)
extends that evidence to the 35 projected scalar fields.
The recorded corpus defines the verified coverage for each candidate.

The objective is parity with the executable declarative grammar behavior of
Eclipse Xtext 2.38.0 across languages, including grammar admission, parse
decisions, and constructed models on Rust and WASM. The 216-case
shared-token regression passes in the shared suite. The staged Pilot
construction comparison covers all 100 unchanged resources. The separate
Xtext self-host and non-SysML controls exercise grammar features across
languages.

- **Release integration.** Publish the qualified Model changes and update the
  Text dependency manifests and lockfiles. Run the release checks from a fresh
  checkout on native Rust and zero-import WASM, and run the
  [Windows Text API contract step](../.github/workflows/ci.yml#L86). The staged fixes cover the known maintained-pin failures on
  deferred opaque conversion, typed scalar assignments, repeated reference
  occurrences, and isolated UTF-16 strings. The rebuilt staged pair passes
  the whole-keyword and unordered-group recovery controls and library Clippy.
  The same dependency pair underlies the latest Pilot pack and Text suites.
  The maintained pin is still present in ten manifests and four lockfiles.
  The manifests are the [workspace](../Cargo.toml), the
  [Text](../crates/intersect-text/Cargo.toml),
  [Load](../crates/intersect-load/Cargo.toml),
  [Web](../crates/intersect-web/Cargo.toml) and
  [Text example support](../crates/intersect-text-example-support/Cargo.toml)
  crates, and the
  [contextual-entry](../tests/contextual-entry-probe/Cargo.toml),
  [preparation-only](../tests/preparation-only/Cargo.toml),
  [resource lifecycle](../tests/resource-lifecycle/Cargo.toml),
  [Text acceptance](../tests/text-acceptance/Cargo.toml) and
  [Text-only](../tests/text-only/Cargo.toml) test projects.
  The affected locks are the [workspace lock](../Cargo.lock) and the
  [contextual-entry](../tests/contextual-entry-probe/Cargo.lock),
  [preparation-only](../tests/preparation-only/Cargo.lock) and
  [Text-only](../tests/text-only/Cargo.lock) locks. The staged workspace
  resolves the qualified Model revision through a local Git URL. Canonical
  fetchability and regeneration of these release pins remain open.
- **Pilot linking and validation.** The staged host matches all six syntax
  diagnostics and all nine unresolved-reference diagnostics in the 15-control
  replay, including codes, messages and ranges for the link issues. The
  expanded 76-input replay matches seven syntax rejections, all 44 link
  diagnostics, and all 64 semantic issues, including ranges for the
  inherited-name warnings. All syntax-accepted controls complete validation
  without internal failures. The two `InsideOf` fragment lookups diverge
  after Pilot's validation setup transforms the model. The retained
  references match at construction. The fresh Xtext lookup behavior is
  recorded as an oracle lifecycle difference.
  [Assignment range replay](../fixtures/native-pilot/v1/README.md#authored-assignment-ranges)
- **Imported generic classes.** Four grammars verify raw containment,
  separate closed containments, and an explicit parser rule returning
  `Box`. Shared checks compare admission, built and recovered models,
  exact converters, and diagnostic ranges on 27 inputs. The closed-only
  control also verifies that both containments still enforce the exact
  application from their Ecore declarations.
  [Closed-only control](../fixtures/xtext/opaque-datatype-text/closed-parent-observations.json),
  [Explicit return control](../fixtures/xtext/opaque-datatype-text/explicit-box-observations.json),
  [Inherited application observations](../fixtures/xtext/opaque-datatype-text/inherited-applied-observations.json)
- **All-grammar coverage.** Diagnostic fallback and recovery beyond the
  proved continuations, additional hidden-token and lookahead combinations,
  recursive terminal decisions beyond the recorded proofs, and additional
  generic datatype contexts remain unverified. The gap table records
  fixtures where Java generation, compilation, or execution fails before an
  executable comparison can be made. Corpus counts measure the tested
  cases only.
- **Java runtime boundary.** The standalone Rust and zero-import WASM
  checks keep Java in the comparison harness. Language-specific conversion,
  linking, and computed values use explicit host providers. Xbase library
  discovery, general overload resolution, and type inference remain open
  host work.

The November 29 staged candidate matched 8,211 fresh Xtext self-host rows
and the non-SysML typed-assignment, reference, and date controls on both
targets. The same staged sources matched construction on 100 unchanged Pilot
resources and diagnostics on 76 controls and 94 library resources.
[Paired replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The shared regression includes 66 nested datatype inputs and 27 generic
inheritance inputs. The maintained and staged Rust builds each passed 1,142
tests with two ignored. The staged build passed all 208 zero-import WASM
controls. The guarded runs invoked no Java.

The staged generic-class replay uses Model revision
`c3a346e62e0c875feba135035387010cc7f09383` and Text crate SHA-256
`bc3d048b4742846f333d9b98c51ba327aae91c29cd5f34cab6ebc7dcda490e6f`. The paired run
matched all 8,211 fresh Xtext self-host rows, 44 typed-assignment cases, 18
reference-occurrence controls, 12 cross-resource reference list controls,
and 32 date policy cases on both runtimes. The paired replay lock SHA-256 is
`27175d6268012341fb812f05f30b36abbc02f342bab035ee7f7fcda2d4733c69`.
[Paired replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)

The Pilot replay rebuilt the pack from the same staged sources and verified
all 104 source hashes. The byte-identical Rust and WASM projections match
112,174 object paths and classes, 308,360 selected scalar reads, and 19,266
authored reference targets across 100 unchanged resources. The validation
projections match all 76 controls and 94 library resources, including all
seven syntax rejection ranges, 44 link ranges, and 64 semantic ranges.
The pack SHA-256 is
`badfa6bf0a5791614358899e7890df25b9d89f0aa056b771ae95c2ff4c69c7c8`. The
construction projection SHA-256 is
`91bf997470463893dd7033acabadb070156418bc9f736cea4cb8dbab3ca53e74`.
[Pilot diagnostic replay](../fixtures/native-pilot/v1/README.md#authored-assignment-ranges)

The crossed-containment preview pairs two patches on top of that staged
Text snapshot and Model revision. Text records the exact committed owner,
feature, slot, and target. The parser's undo log also covers this record.
Model verifies the declared classifier, then runs target conformance,
ownership, multiplicity, and reciprocal checks in the shared validator.
The focused replay publishes 18 Xtext inputs in document and compact modes.
It covers list and scalar assignment, scalar replacement, and reciprocals on
crossed and correctly typed assignments. Standalone Model validation accepts
the correctly typed graphs and rejects the crossed edges. The preview passed 1,142 native Text tests with two ignored,
including the checkpoint layout regression. All 208 shared zero-import WASM
controls and Text Clippy passed. Its local preview lock SHA-256 is `4c0c94796abe161879b43de129e538e52f1f58500a08ab870fe5c9414d39dc1b`.
The local immutable Model revision is
`34bd050c167c867ae8ff9a470a3dd722da2b0773` with tree
`3d1447ea4351a6c2dc186ce204a13973f340b1da`. Its workspace lock points to
the local Git repository and has SHA-256
`ae64a89e34482a0ea994ca0b660f669873d19d57e64b19bedf599add183682a8`.
The focused regression passes against that pin on native Rust and zero-import
WASM. Seven focused Model compiler controls pass on the equivalent staged
sources. The local immutable pair also matches 8,211 fresh Xtext self-host
rows, 44 typed-assignment cases, 18 reference-occurrence controls, 12
cross-resource reference list controls, and 32 date policy cases. Its
Text crate SHA-256 is
`c74eb7eee64ac16f68b8ad0962ad2b6a5d45a5c630cf5259663b1cbada9e1cc0`. Its paired
lock SHA-256 is
`4a16b37db4a21123a788c3e27b4bc2c20d6c1522091262543306aaa9a224aea3`.
The maintained release pin and canonical fetch qualification remain open.
[Preview patches and replay](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps)

The same local immutable pair also rebuilt the Pilot pack with all 104 source
hashes unchanged. A fresh Xtext 2.38.0 admission run reported zero resource
and validation errors for all three original grammars. Native Rust and
zero-import WASM produced byte-identical construction and validation reports.
They matched the retained Pilot observations across 100 unchanged
resources, including 112,174 object paths and classes, 308,360 selected
scalar reads, and 19,266 authored references. The diagnostic replay matched
all 76 controls and 94 library resources, including seven syntax rejection
ranges, 44 link ranges, and 64 semantic ranges. Neither Intersect runtime
invoked Java. The pack SHA-256 is
`999f4f7e9b1b15a0f249273e2068d3fe0e4100bacace427f2454531e69a7f727`, and the
construction projection SHA-256 is
`4adc3e1d48facea5c8b48f8cc86ec55a801217b33388cc9fde7931ee9848fb1c`.
[Pilot replay](../fixtures/native-pilot/v1/README.md#authored-assignment-ranges)

The linked-reference preview adds eight Xtext cases on the same generic
metamodel. Document and compact parsing match the expected graphs, and the
explicit Xtext resource scope produces the same results. An explicitly
installed strict resolver reports crossed names as unresolved. Ordinary
Model validation rejects the crossed edges while accepting the correctly
typed controls. All 1,142 native tests passed with two ignored, all 208
zero-import WASM controls passed, and Text Clippy passed.
The local Model revision is `319b9b96886b20870036d2befb8c34983d613c80` with
tree `b56475d0fac16e080181e86f54d0470bbf6fdea2`. The focused link
replay passed on both platforms against this pin. Its workspace lock
SHA-256 is `c8afb6a4305333bd934b04e974fbd9730228d6472f17b65727152507afa094c4`.
The same pair matched 8,211 fresh Xtext self-host rows, 44 typed-assignment
cases, 18 reference-occurrence controls, 12 cross-resource reference list
controls, and 32 date policy cases on both runtimes. The staged Text crate
SHA-256 is `77613efcbe50f0e531f9284cadd9012464f6a68ded677c36c27a98d97e3e3858`.
The paired replay lock SHA-256 is
`3b9816f8d07855122a490170590023eb36f350c0399a0e7f39b29cf14ceba856`.
The linked-reference pin rebuilt the Pilot pack and verified the 104 source
hashes. Fresh Xtext admission reported zero resource and validation errors
for all three original grammars. The native and zero-import WASM reports
were byte-identical. The strict comparison reproduced the construction
totals across all 100 resources and the diagnostics across 76 controls and
94 library resources. The pack SHA-256 is
`4be3658e845b970f6de40b130641742d344a8ff880631091359bcc0b27efb84b`. The
construction projection SHA-256 is
`9a3bdd6b0fd77277b53340eeb38529319187f3a60809ac00bbc1d25e3b8a6b54`.

The extended reference replay adds nine Xtext cases for scalar overwrite
and repeated links in unique lists. These passed in the focused native
and zero-import WASM replay against equivalent staged production sources.
[Linked reference replay](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps)

Close the time-boxed investigation with the qualified candidate and this
register. Keep the all-grammar parity objective open while a confirmed
difference, release qualification, or required coverage remains outstanding.

The independent full-predicate replay now includes 144 inputs across
twelve grammars. It covers the table cutoff, guarded opening tokens,
accepted values, and recovery. The later fragment-boundary pack includes
the final per-keyword cutoff refinement.

The 216-case shared-token replay is part of the verified handoff evidence.
The current work and exit conditions are in the
[closeout schedule](#closeout-schedule).

For Java replay, use the pinned JDK and Maven cache and a fresh work directory.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/unordered/shared-follower-open-gap-observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir "$XTEXT_REPLAY_DIR"
```

The fixture runs through `check_generated_models` in the
[shared unordered suite](../crates/intersect-text/tests/general_text.rs).
The earlier count of 179 comes from checking each of the 216 cases
independently so a failure could not hide later ones.

## Roadmap

The grammar compatibility goal covers every declarative grammar admitted by
Eclipse Xtext 2.38.0. Compare admission, parsing decisions and constructed
models on native Rust and WASM against pinned Java runs. Use unchanged Pilot
KerML and SysML alongside independent grammars such as
[Eclipse Statemachine](../fixtures/compatibility/upstream/xtext/README.md),
[Eclipse Arithmetics](../fixtures/compatibility/upstream/xtext/README.md#eclipse-arithmetics-conformance)
and [SmallJava](../fixtures/compatibility/upstream/bettini-smalljava/README.md).
The unchanged [openHAB Sitemap grammar](../fixtures/compatibility/upstream/openhab-sitemap/README.md)
adds wide unordered widget options alongside inherited terminals, boxed
booleans, and exact decimals. NativeV82 prefers compact prediction where
the members have disjoint leading keywords. The shared comparison uses an
explicit 512-declaration grant and preserves the default source ceiling.
The 103-input Sitemap replay now checks diagnostic messages and ranges in
compact and document modes. A terminal using the standard integer converter
reports overflow at its matched token, including after deletion of an extra
token. Compact mode also retains later widget diagnostics after a failed
decimal parser-rule conversion. The comparison uses the portable failure
reasons for eight generated unordered predicates and one malformed decimal.
Fresh Xtext 2.38.0 generation verified all 103 observations. The maintained
Model pin passed the focused comparison. Staged Text crate
`2f852ffeca9c4ab90eafc29264cf8f4f6ecfd7317ec037982de7e1d961a28f66`
passed 1,142 native tests with two ignored and 208 zero-import WASM controls.
The same pair matched all 8,211 fresh Xtext self-host rows and 32 date policy
cases. Pilot pack
`4d7f0b7635c34cd04984cdf8891142cd12abc71f754e0e9e1aa959b04ecad6b0`
matched strict construction across 100 unchanged resources and diagnostics
for 76 controls and 94 library resources on both runtimes. Neither
Intersect runtime invoked Java.
[Sitemap conformance](../fixtures/compatibility/upstream/openhab-sitemap/README.md)

The [expanded Sitemap replay](../fixtures/compatibility/upstream/openhab-sitemap/README.md)
covers 161 inputs and 145 diagnostics using the unchanged grammar. The
58 added inputs cover missing required widget options, sibling and nested
widget recovery, and compound widget lists. Native and WASM use a
224-declaration grant. Compilation at the default grant of 128 still
reports a generated declaration budget error.

The Sitemap numeric replay brings the unchanged grammar's corpus to 219
inputs and 190 diagnostics at the same grant. It adds 58 controls for
overlapping number and identifier tokens, command spelling, exact decimal
scale, and recovery into a following widget.
[Sitemap conformance](../fixtures/compatibility/upstream/openhab-sitemap/README.md)

The icon and grouped-option replay extends the unchanged Sitemap corpus to
272 inputs and 237 diagnostics. It covers distinct icon spellings in the
same unordered member, qualified names and list recovery in nested frames.
An admission sweep from 1 through 224 found 224 to be the first successful
grant. The 223 grant fails after composition counts the shadowed terminal.
[Sitemap conformance](../fixtures/compatibility/upstream/openhab-sitemap/README.md)

The [unordered declaration reserve replay](../fixtures/xtext/unordered/declaration-reserve-observations.json)
compares 148 inputs across 12 grammars that compile at the default
grant. Lowering reserves room for later groups and retained inherited
declarations, including shadowed rules, before choosing expanded subset
states. Two grammars cover groups in one rule and across several rules.
Three child grammars cover direct inheritance, transitive inheritance, and
an override calling `super::`. Two further controls cover an ancestor that
expanded subsets before the child could allocate its groups. If composition
exceeds the declaration grant, NativeV82 can retry once in a fresh context.
It favors compact groups with distinct member starts or prefixes and keeps
subset decisions for overlapping members when the grant permits. Five
mixed controls add 45 inputs and verify which token is reported when several
nullable members share a backtracking decision. Where lookahead finds neither
a member nor a competing continuation, the caller reports the expected
token unless the group has a checked exit.

The [exact grant replay](../fixtures/xtext/unordered/exact-declaration-grant-observations.json)
compares nine inputs across four generated Xtext grammars. NativeV82 charges
compact groups with required members for the rules they emit. A grammar with
42 such groups admits at 127 declarations, within the default grant of 128.
A standalone all-optional group also admits at four declarations. Compact
lowering emits its nonempty entry only when the group is nested in an
unordered member that could call it. Unchanged Sitemap completes lowering at
217 declarations and still requires 224 after composition.

Java runs only in the comparison harness. Intersect's native and WASM paths
apply the same grammar rules. Hosts select source-bound providers explicitly
for language-specific conversion, derived values, and linking. Xbase behavior
belongs to its language integration.

The [Xtext self-host replay](../fixtures/compatibility/upstream/xtext/README.md)
matches 8,211 rows on native Rust and zero-import WASM. The staged Model
candidate also passes strict compilation of the unchanged Xtext grammar
and runs its checked Ecore getters with explicit conversion contracts.

With explicit canonical Ecore in the source bundle, one Model patch supports
the 227 [Protobuf cases](../fixtures/compatibility/upstream/google-protobuf-dt/README.md)
and 17 Persistence cases. Four Model patches cover all 68
[openHAB Things, Items, and Persistence cases](../fixtures/compatibility/upstream/openhab-models/README.md).
Both candidates use maintained Text sources. The replay checks source identity
and digest verification when a saved package reopens.

The unchanged Protobuf grammar adds 63 numeric and recovery comparisons.
The Java oracle and paired replays compare floating-point bits, including
signed zero and infinities, and verify UTF-16 diagnostic ranges and recovered
graphs. The maintained Model pin passes the installed-Ecore replay. Explicit
canonical Ecore continues to use the staged Model patch.
[Protobuf conformance](../fixtures/compatibility/upstream/google-protobuf-dt/README.md)

The [pinned Pilot reports](../fixtures/native-pilot/v1/README.md) cover entry
admission and construction with the KerML/SysML host. With computed settings
supplied by that host, the completed comparison matched the projected
containment, scalar reads and authored links for the unchanged examples and
library. The independent standalone probe uses an empty behavior package and
stops at the assignment to the derived operand feature.

The [isolated UTF-16 replay](../fixtures/xtext/default-converters/README.md)
checks 111 inputs on native Rust and zero-import WASM. The
`--isolated-strings` staging option applies just the EString wire change to
Text's pinned Model revision. Maintained Text sources use the resulting
generic Model value contract for assignments and reference spellings.

The [opaque datatype replay](../fixtures/xtext/opaque-datatype-text/verify_paired.py)
passes 210 cases on each of native Rust and WASM with the staged Text patch
and five Model patches on Text's pinned revision. The
[paired replay command](../fixtures/compatibility/upstream/xtext/README.md#datatype-conversion-provider-gaps)
uses `--stage-pinned-model` and records the patch and lock hashes. Pass
`--model-revision <commit>` to the standalone replay to check the tracked
files of an exact Model commit.

A generated Xtext 2.38.0 grammar assigns two applications of the same
opaque datatype to separate lists. Its eight inputs compare both lists,
including duplicate values and values following an invalid integer. The
compact parser and document analysis now report the same message and
UTF-16 range for each of the three conversion errors. Text reports the
diagnostic from the installed spelling adapter through its scalar conversion
path. The recovered list contents are checked in the document analysis.
The staged crate `27ccabb013aba6fc6b5a00d2da973d7a889fecf2a22cbd16f00c2a6eae458903`
passed 1,142 native tests with two ignored and all 208 zero-import WASM
controls. Its rebuilt Pilot validation pack produced the same strict
results for 76 diagnostic controls and 94 library resources on both
runtimes. The guarded runs made no Java calls.
[Applied list observations](../fixtures/xtext/opaque-datatype-text/applied-list-observations.json)

Four additional inputs contain two or three conversion errors in one
resource. The generated Xtext parser reports nine diagnostics across those
inputs. Compact parsing records the consumed rule span, omits the failed
assignment, and continues to later input. Its publication transaction rolls
back the invalid resource. Document analysis projects the recovered lists,
including values parsed after the failed assignments.
The staged Text crate
`46b9310e9015868f0cd2c6e10d0f412a42949ea0f966ddea9a9801f5c44257d0`
passed 1,142 native tests with two ignored and all 208 shared zero-import
WASM controls. A fresh paired Xtext replay matched all 8,211 self-host
rows, 44 typed-assignment inputs, 18 reference occurrence controls, 12
cross-resource reference-list controls, and 32 date policy cases. The
guarded native and WASM runs made no Java calls. The rebuilt Pilot pack
`84196f76d7991dbbb9dc6f7255dc2f5bc03a26f29410c199b9da5e87ef1a4b7e`
matched all 76 diagnostic controls and 94 library resources on both
runtimes. Strict construction also matches 112,174 object paths and
classes, 308,360 selected scalar reads, and 19,266 reference targets
across 100 unchanged Pilot resources. Native and WASM produce
byte-identical projections for both comparisons.
[Repeated conversion observations](../fixtures/xtext/opaque-datatype-text/applied-list-observations.json)

Ten more inputs combine token recovery with a conversion failure or place a
token error where it changes which conversion runs. The controls cover
token deletion, insertion inside an `EString` wrapper, extra trailing input,
and mismatches at EOF. The earlier recovered graph differed for
`root number 2147483648 id`. The generated parser reports the overflow and
the missing `DIGITS` token, leaves `count` empty, and appends a null to
`label`. Intersect reported both diagnostics and left both lists empty
because the checked Model validator rejected null as a present value of the
constrained applied attribute. Compact evaluation rolls back every rejected
resource.
The pinned datatype verifier regenerates the parser and replays all 22
inputs with `--observations` pointing to this fixture. Native Rust and WASM
match all 30 recorded diagnostic messages and ranges and 21 model
projections. The staged suite passed 1,142 native tests with two ignored
and all 208 zero-import WASM controls. The focused native control also
passes with the maintained Model pin. Neither Intersect runtime invoked
Java during these checks.
[Mixed recovery observations](../fixtures/xtext/opaque-datatype-text/applied-list-observations.json), [Pinned datatype verifier](../fixtures/xtext/datatype-fragments/verify.py)

Document recovery now passes the recovered empty spelling to the installed
provider for the exact destination application. A successful null keeps its
position in the raw recovered list, including at EOF and between valid
members. The checked model continues to require ordinary attribute validation.
Thirteen additional inputs cover these cases, including repeated missing
members and syntax recovery that resumes before another assignment. When the
provider rejects the empty spelling, document analysis reports its message
at the empty rule span. At that stage, six compact cases reported the token
repair or EOF mismatch in place of the provider's error. One of those cases
also lost the later repair diagnostics. Fresh Xtext 2.38.0 generation verified
all 35 inputs. On
both runtimes, document analysis matches all 35 model projections and 56
diagnostic messages and ranges. Staged Text crate
`8c265eedbc3d9ff4162929d284415669fb19073d4fcd9c2cc31010dca1af2aae`
passed 1,142 native tests with two ignored and all 208 zero-import WASM
controls. The paired replay matches 8,211 fresh Xtext self-host rows on both
targets. The focused native test passes with the maintained Model pin.
The rebuilt Pilot pack
`4525b3e5b0878ea626c84e575df34d141908a2ea71f72c26d37c7cfbe562eec9`
matches strict construction for 100 unchanged resources and strict
diagnostics for 76 controls and 94 library resources. Native and WASM
projections are byte-identical. The guarded Intersect runs invoked no Java.
[Applied list observations](../fixtures/xtext/opaque-datatype-text/applied-list-observations.json)

Compact parsing now consults the installed converter for a recovered empty
value of the exact destination application. Insertion and EOF use a
zero-width diagnostic at the call boundary. When resynchronization discards
tokens, both parsers report the converter's error over the discarded span
and retain the mismatch on the first discarded token. Diagnostics from the
remainder of the resource still reach the caller. Compact evaluation rolls
back each rejected resource. Fifteen additional inputs cover these paths,
including supplementary characters before the call, repeated empty failures,
and resynchronization over several tokens. The focused test with the
maintained Model pin matches all 90 diagnostic messages and ranges and all
50 document model projections from fresh Xtext 2.38.0 generation.
The staged Text crate
`ebc1c430cff20e89991c91448aa19c6f533e58813a81c6758e6f5c667ceb5de3`
passes those checks on both runtimes, along with 1,142 native tests with two
ignored, 208 zero-import WASM controls, and all 8,211 fresh Xtext self-host
rows. The rebuilt Pilot pack
`b6090c2c2c9b3de4e3343e986fd36c3de84e57eb8741eaa1d0bd61e2e771e8d2`
matches strict construction across 100 unchanged resources and strict
diagnostics across 76 controls and 94 library resources. Native and WASM
produce byte-identical Pilot projections. The guarded Intersect runs
invoked no Java.
[Empty conversion and resynchronization observations](../fixtures/xtext/opaque-datatype-text/applied-list-observations.json)

Thirteen additional inputs put lexer failures before, within, and after
datatype calls, including inputs with no token available at EOF. The
generated parser reports a conversion issue on the enclosing rule before
the lexical and syntax issues on its child nodes. Both Intersect paths now
use the call boundary for this order while preserving each diagnostic's
original source range. A lexer error attached outside the call keeps its
position in the diagnostic sequence. The focused maintained-pin test
matches all 63 model projections and 125 diagnostic messages, ranges,
and orderings from fresh Xtext 2.38.0 generation. Compact mode rolls back
each rejected resource. Staged Text crate
`b3063f693550c03a46b61ada927fba4d0ba3cb5acd91b5af749a79024c1b191a`
passed 1,142 native tests with two ignored and all 208 zero-import WASM
controls. Both runtimes matched 8,211 fresh Xtext self-host rows. The rebuilt
Pilot pack
`55bf06aff3d3167d741a8fc30738089386bc5c916849b00bff83e8ce0fce0451`
matched strict construction across 100 unchanged resources and diagnostics
for 76 controls and 94 library resources. Native and WASM Pilot projections
were byte-identical. Neither Intersect runtime invoked Java.
[Mixed lexer and converter observations](../fixtures/xtext/opaque-datatype-text/applied-list-observations.json)

The [paired object assignment replay](../fixtures/xtext/object-scalar-assignment/verify_paired.py)
stages the Text patch with local Model and an explicit Ecore provider. It
checks the destination provider during admission and converts typed results
from keywords, terminals, datatype rules and presence assignments. Native
Rust and zero-import WASM agree with the pinned Xtext observations on the 13
grammar verdicts, all 44 constructed or recovered model projections, 25
present object payloads and ten syntax diagnostic ranges. During linked
construction, NativeV82 records the position and target of each successfully
resolved occurrence in a unique non-containment reference list. Model checks
those positions while validating the construction, preserving the four
repeated-reference graphs that Xtext accepts. The same replay compares 18
inputs across default, explicit unique, and explicit non-unique references.
Generic Model validation still rejects duplicate values without construction
evidence. The [combined observations](../fixtures/xtext/object-scalar-assignment/combined-observations.json)
compare raw parse acceptance and validated publication at their corresponding
stages. Both engines retain the 11 unresolved proxies in six recovered inputs
and refuse publication after validation. The replay checks all 34 ordered
reference occurrences and their converted spellings, positions, and UTF-16
ranges, including escaped names and references after a supplementary character.
The [resource-set reference lists](../fixtures/xtext/resource-index/reference-list-links-observations.json)
check both uniqueness declarations across 12 resource sets. The paired replay
matches ordered targets and unresolved slots when the host changes which
resources are visible or their order.
The guarded control also compares four inputs against the generated Xtext
parser. It replays an explicitly selected typed assignment after restoring
the same source-bound definition from a pack in HostCache and Revalidate
modes. Restored execution requires the admitted converter contract. Missing
or substituted converters are rejected without publishing a partial model.
The draft parser accepts the conversion registry for each invocation.
The paired object assignment replay accepts `--with-opaque` to apply all three
patches to the same temporary Text build and run both suites on native Rust and
WASM. This checks typed assignments and reference occurrences alongside opaque
datatype admission, materialization, and recovery. With
`--stage-pinned-model`, the verifier archives the Model revision selected by
Text's lock and applies the 27 recorded Model patches. The combined native and
zero-import WASM replay passes on that clean candidate. The result records the
Model revision, tree and patch hashes. These capabilities still require the
staged Model and Text patches.
Add `--with-date-policy` to verify the explicit UTC and regional date resolvers
and exact scalar controls on the same pair.
If a typed assignment needs a conversion registry, admission reports the
missing registry at the assignment even when inference retained its datatype.

```sh
python -B fixtures/xtext/object-scalar-assignment/verify_paired.py \
  --model ../intersect-model --stage-pinned-model --with-opaque --with-date-policy
```

Add the pinned Java oracle to include Xtext self-hosting and live Ecore getter
controls in the same native executable and zero-import WASM module. This uses
the 28-patch Model candidate. The run also checks nullable nominal lists and
isolated UTF-16 assignments. Its report identifies the staged Text crate, the
Text and Model patches, the shared replay lock, and the Java projection digest.

```sh
python -B fixtures/xtext/object-scalar-assignment/verify_paired.py \
  --model ../intersect-model --stage-pinned-model --with-opaque --with-date-policy \
  --self-host-jdk "$XTEXT_JDK" --self-host-maven-cache "$XTEXT_MAVEN_CACHE"
```

The [NativeV82 Pilot replay](../fixtures/native-pilot/v1/README.md#construction-with-the-language-host)
used the same staged Text crate and Model patches. The KerML/SysML host rebuilt
the pack from 104 verified inputs. Native Rust and zero-import WASM matched
fresh Pilot projections of six examples and all 94 library resources, including
112,174 object paths and classes and 19,266 authored reference targets.

The [empty keyword observations](../fixtures/xtext/grammar-admission/empty-keyword-observations.json)
cover nine grammar refusals and four model inputs using an optional terminal
fragment. NativeV82 validates authored keyword text before specializing parser
rules, including keywords inside a constant-false or disabled parameter guard.
The compiler reports the original literal range in ordinary compilation and
inference.

The [grammar identity observations](../fixtures/xtext/grammar-admission/grammar-identity-observations.json)
compare four naming refusals and two executable escaped names. Two more names
pass Xtext grammar validation. The Java generator fails on the uppercase
namespace in `UPPERNAMESPACE.Valid`, and `javac` rejects the generated package
for `true.Valid`. Native Rust and WASM retain both names through package
reload and construct the same model as an executable control with the same
parser body.

The [grammar name validation replay](../fixtures/xtext/grammar-admission/grammar-name-validation-observations.json)
compares 13 errors across six rejected grammars through ordinary and
inferred NativeV82 compilation. An unqualified lowercase name receives
both naming errors. Linking and first-rule errors retain their order
relative to naming errors. A parent with an invalid name still supplies
authored declarations for checking the child.

The [namespace advisory replay](../fixtures/xtext/grammar-admission/namespace-advisory-observations.json)
records one warning per uppercase namespace segment at the authored grammar
name. Its five grammars add five warnings and two executable Java controls.
Three generators fail after grammar validation. Intersect retains the names
and matches the models from the control parser body. An uncoded warning
serializes with a null issue code. Rust callers can use
`GrammarWarning::issue_code()` to read it as an option.

The [metamodel naming replay](../fixtures/xtext/grammar-admission/metamodel-naming-observations.json)
matches three warnings across seven grammars, including an escaped name
and a metamodel with an alias. The warning applies to an uppercase first
letter in the generated name. Four Java generators produce executable
controls. Three stop after validation with a package naming error.
Intersect constructs the expected model in all seven cases.

The [disabled guard observations](../fixtures/xtext/grammar-admission/disabled-guard-observations.json)
compare unresolved calls and missing arguments before specialization. NativeV82
reports an unresolved call at the rule name, including when the call supplies
arguments. A resolved terminal call under a disabled guard is omitted from the
parser program. The shared control compares three inputs for that grammar.

The [classifier range observations](../fixtures/xtext/grammar-admission/classifier-range-observations.json)
compare five unresolved classifiers in cross-references, return declarations
and actions, plus two inputs using a valid escaped classifier. When an alias
resolves to imported packages, NativeV82 locates the missing classifier at
the name itself, including its caret escape. The control converts Intersect's
UTF-8 byte ranges to the oracle's UTF-16 offsets.

The [cross-reference alternative observations](../fixtures/xtext/terminal-references/alternative-admission-observations.json)
compare four rejected declarations and three inputs using separate assignments.
NativeV82 checks direct cross-reference branches in the authored grammar before
specialization. This catches the same error in a disabled guard or an unused
rule and reports the alternative's original source range. Nested alternatives
with one reference per inner choice remain covered by the grouped-reference
control.

The [unordered predicate observations](../fixtures/xtext/unordered/predicate-observations.json)
cover 26 grammars and 203 generated-parser inputs. Xtext admits a first-token
predicate (`->`) on an unordered group and rejects a full syntactic predicate
(`=>`). In the tested overlapping choices with an unordered group, lookahead
can exit the member loop before the selected parser branch enforces required
members, including when overlapping branches share a required suffix. A
first-token predicate on an alternative's opening keyword can resolve the
choice even when the unordered group occurs later or on the competing branch.
The shared native and WASM check compares admission, parse verdicts,
constructed and recovered models, and issue and leaf ranges.

The [unordered member usage observations](../fixtures/xtext/unordered/member-usage-observations.json)
compare seven ordered diagnostics from six rejected grammars. NativeV82
validates authored members before specializing parameter guards. It reports
each action and unassigned object-rule call at its authored span, including
both calls in a single alternative member. Ordinary and inferred package
compilation share the check. Two executable companion grammars compare
ten inputs with actions inside first-token or full predicate groups.
The pinned Xtext replay matched the fixture. The maintained dependency pair
passed 1,142 native tests with two ignored and all 208 zero-import WASM
tests. Text Clippy passed on all targets. The Intersect runs made no Java
calls.

The [scoped unordered observations](../fixtures/xtext/unordered/scoped-first-observations.json)
add 30 cases with a hidden-token policy on the group fragment or on a member
rule. The shared control compares recovery and leaf placement when comments
fall at the scope boundary.

The [guarded unordered observations](../fixtures/xtext/unordered/guarded-observations.json)
compare nine grammar refusals and nine model inputs. NativeV82 validates full
syntactic predicates against the authored call graph before specializing
guards. The controls cover inline groups, recursive calls, qualified ancestor
calls, and guards on the predicate and on the called rule. Two valid grammars
exercise a disabled member and a guard on a whole group. Their checks compare
verdicts, constructed and recovered models, and diagnostic ranges. Token
leaves are compared where the Java projection spans the complete input.

The [single-member specialization observations](../fixtures/xtext/unordered/specialized-single-member-observations.json)
compare 30 inputs spanning required, optional and repeated members, a
quantified group, a parameterized rule and an ordinary keyword-led loop.
When specialization removes every other member, NativeV82 executes the
surviving member with its authored cardinality. For a required loop with a
known leading keyword, a mismatch on that keyword fails the first iteration
before body recovery can write any values. The controls compare exact syntax
messages for the constant-guard and ordinary-loop cases, and model projections
and diagnostic ranges across the corpus.

The [all-disabled unordered observations](../fixtures/xtext/unordered/all-disabled-observations.json)
cover 25 grammars, 16 generator refusals and 13 model inputs. NativeV82
reports the authored group when every member is disabled in a default entry or
in a specialization selected by a satisfiable call. Calls from unused rules
can select a specialization. Calls below an impossible guard cannot.
The corpus covers calls through ancestors and overrides, including a
replacement that stays unused when its caller is also replaced. The shared
test compares admission, parse verdicts, model projections and diagnostic
ranges. It uses the default parser generated for each grammar.

The [required nullable member observations](../fixtures/xtext/unordered/required-nullable-member-observations.json)
record 101 cases across ten generated parsers. Xtext accepts a required
fragment member whose body can match empty input. When that member comes
first, `type b open a end` commits to the empty fragment before `type b`,
leaves `open a` unconsumed, and recovers the model with member `b`. Reversing
the declarations accepts the same input and sets the name to `a`. With two
nullable required members, Xtext also accepts the group before `end` with no
member tokens. NativeV82 selects the earliest eligible member on the first
lookahead token. This order also applies after the nullable member has been
selected. A literal-led optional body inside the fragment enters on its
opening token even when a sibling member starts with the same token. The
shared native and WASM test covers both declaration orders, a three-member
group, a second caller of the fragment, and a caller suffix that starts with
a member token.

The [quantified unordered observations](../fixtures/xtext/unordered/nested-empty-member-observations.json)
cover 35 grammars, 14 generator refusals and 27 model inputs. NativeV82
rejects a quantifier whose operand has an empty prediction path through a
multi-member unordered group. The path can pass through fragment calls and
alternatives. A required token in the sequence or a first-token predicate
can prevent the empty path. The compiler checks the reachable parser
program, including the selected local or inherited parameter specialization.
The shared native and WASM checks compare admission, model projections and
diagnostic ranges.

The [singleton unordered observations](../fixtures/xtext/unordered/singleton-empty-member-observations.json)
add 17 grammars, ten generator refusals and four model inputs.
NativeV82 keeps the authored boundary during admission when specialization
folds the group into one member. This distinguishes an intrinsically empty
member from an optional literal whose cardinality folds into the enclosing
quantifier. The compilation-only boundary also follows inherited rules.
Nullable repetition admission now also agrees for the unused rule and the
unselected inherited specialization in this fixture.

The [emitted parser rule observations](../fixtures/xtext/parser-quantifiers/emitted-rule-observations.json)
cover eight grammars, three generator refusals and seven model inputs.
NativeV82 uses the emitted rule set for nullable repetition admission,
quantified unordered admission, and parser keyword collection. A surviving
call can select its target even in an unused declaration. A call removed
by a false guard and an unreferenced `@Exported` rule leave the target
unselected. Lowered unordered transitions follow their selected parser
body, so keywords in an omitted group remain available as identifiers.

The [emitted parameter observations](../fixtures/xtext/parser-quantifiers/emitted-parameter-observations.json)
cover eight grammars, four generator refusals and five model inputs.
NativeV82 uses satisfiable authored calls to select non-default parser
specializations. It materializes a viable caller when the existing
specializations do not represent the call, so the shared source compiler
checks the selected target. The controls include a Boolean argument, a
constant-false guard, a contradictory guard, a qualified ancestor call,
and a keyword introduced by the selected target. The unused caller's own
spelling remains an identifier.

The [disabled specialization observations](../fixtures/xtext/imported-parameters/disabled-specialization-observations.json)
cover five grammars and three model inputs. NativeV82 validates call
arguments inside disabled guards and keeps a resolvable authored spelling
for lowering. It instantiates the specialization only if an enabled call
selects it. An ambiguous specialization under a false guard can therefore
leave the grammar valid and its literals available as identifiers. A viable
call from a different declaration still selects the specialization and
triggers admission checks.
An additional generated grammar with 130 disabled calls to distinct
parameter combinations compiles in Xtext and NativeV82. The previous native
lowering exhausted the specialization declaration budget on those calls.

The [emitted choice observations](../fixtures/xtext/parser-quantifiers/emitted-choice-observations.json)
cover six grammars, three generator refusals and four model inputs.
NativeV82 applies parser prediction checks to the emitted rules. An
ambiguous unreferenced rule and an ambiguous all-false specialization can
stay in the declaration graph when neither is selected. A surviving call
from an unselected declaration still selects the target for prediction
checks. The model inputs cover an identifier that would otherwise be a
keyword and an object constructed by the selected specialization.

The [nullable optional observations](../fixtures/xtext/parser-quantifiers/nullable-optional-observations.json)
cover 22 grammars, 13 generator refusals and ten model inputs. NativeV82
rejects an optional parser body with an unguarded empty prediction path.
A local first-token or full syntactic predicate can resolve the entry
decision. A predicate after a nullable prefix or inside a called rule
does not resolve that decision in the observed grammars. The controls
include a nested optional that collapses to one quantifier, a consuming
suffix, and a choice with an unguarded empty branch.

The [empty entry predicate observations](../fixtures/xtext/first-token-predicates/empty-entry-observations.json)
cover 18 grammars and 12 model inputs. When a first-token predicate has
an empty FIRST set and its body can succeed without consuming input,
NativeV82 uses the existing zero-width speculative prediction path.
The continuation selects the branch, and the real parse executes any
construction action. The controls include a guarded call, an action
followed by an assignment, recovery at EOF, and a rootless parse when a
token-bearing predicate skips its action. Called rules with a body erased
by guard specialization are rejected, with controls for an unreferenced
fragment and an empty default entry.

The [productive first-token repeat observations](../fixtures/xtext/parser-quantifiers/productive-first-repeat-observations.json)
cover 20 grammars and 62 model inputs. NativeV82 uses the matched
keyword to make a distinct optional component consume in the current
iteration, including when the component assigns a feature. A first-token
predicate also lets a repeat omit a trailing erased fallback alternative.
The graph checks the continuation before allowing a productive loop to
consume a token shared with its exit.
Guarded calls to fragments with optional keywords use the same greedy
keyword decisions as the fragment's ordinary callers. This includes a
single optional keyword and chains of mandatory forwarding fragments.
The controls compare grouped calls, assignments, and recovery when the
shared fragment consumes a keyword that the caller also requires. The
ordinary-only control leaves that keyword for the caller. Separate
generation probes accepted empty and full-predicate loops whose decisions can
enter again without consuming input. NativeV82 requires progress for
first-token repeats. The full-predicate case below can report non-progress
during execution.
Assigned calls to nullable object-producing rules use the same greedy
keyword decisions while preserving their construction actions. The shared
completion proof checks the actual call and return edges. The controls
compare object counts and containment order over repeated calls, plus
recovery and a zero-width construction through an ordinary caller.
Assigned datatype calls also preserve the converted value of each
iteration. The string cases cover a two-keyword value, a later assignment
that replaces it, and the recovery of a required loop.

The [first-token choice observations](../fixtures/xtext/parser-quantifiers/nullable-choice-first-repeat-observations.json)
compare 41 inputs across 11 grammars and record four generation refusals.
The controls cover trailing optional groups, nullable sequences and nullable
calls in `*` and `+` groups. Within the qualified choices, the first branch
that can consume a shared starting token owns recovery. A nullable called
rule applies its own hidden-token policy when parsing the selected branch.
The controls also exercise a repeat inside a full predicate and a token
shared with the enclosing suffix.
The [predicated branch observations](../fixtures/xtext/parser-quantifiers/predicated-branch-first-repeat-observations.json)
cover 35 inputs across eight grammars. Full predicates on earlier branches
are evaluated in source order under the applicable hidden-token policy.
After they fail, the trailing nullable branch can consume the shared token.
The controls cover full and first-token predicates on branch prefixes,
multiple full predicates and a required repeat with a shared suffix.
In two cases the selected fallback consumes nothing. Java timed out and
Intersect reports `Non-consuming grammar repetition`.

The [nullable predicate-prefix observations](../fixtures/xtext/parser-quantifiers/nullable-full-head-first-repeat-observations.json)
cover 51 inputs across 11 grammars. A nullable full predicate contributes
its own starting tokens to the enclosing first-token test. Its suffix can
start the branch after another alternative admits that token. The controls
cover hidden-token overrides, parameter specialization that erases a
predicate body, direct repetitions, and required suffixes that share the
repeat's starter. The 49 terminating cases compare models, diagnostics, and
token leaves. In the two Java timeouts, Intersect reports `Non-consuming
grammar repetition`.

The [empty predicate-prefix observations](../fixtures/xtext/parser-quantifiers/empty-head-first-repeat-observations.json)
cover 49 inputs across 14 grammars whose first-token test has no starting
tokens after specialization. When the body has required syntax, its own
starting tokens feed the normal lookahead decision, including when a suffix
shares those tokens. The controls cover choices and all three quantifiers.
The corpus also includes two generation refusals where a nullable body and
its required suffix compete on the sole starting token. The 45 terminating
cases compare models, diagnostics, and token leaves.
In four cases a nullable repeat can re-enter an empty body. Java timed out
and Intersect reports `Non-consuming grammar repetition`.

The [empty branch and group observations](../fixtures/xtext/parser-quantifiers/empty-first-branch-and-group-observations.json)
cover 18 inputs across seven grammars. NativeV82 admits first-token repeats
whose starters disappear through erased groups or through empty predicates
in multiple branches. The 12 terminating cases match Java's models,
diagnostics, and token leaves. The six Java timeouts return Intersect's
`Non-consuming grammar repetition` diagnostic. The controls include `*`,
`+`, and `?`, along with required syntax after an erased group.

The [mixed erased branch observations](../fixtures/xtext/parser-quantifiers/mixed-erased-branch-first-repeat-observations.json)
cover 31 inputs across 10 admitted grammars and one generator refusal.
Retained starters determine repeat entry when specialization removes another
branch's starters. Within an entered repeat, an earlier empty full predicate
can still select its branch. The controls cover required and nullable
fallbacks, multiple erased predicates, and two or more retained branches.
The 24 terminating cases compare models, diagnostics, and token leaves.
Intersect reports `Non-consuming grammar repetition` on the seven Java
timeouts.

The [nullable earlier branch observations](../fixtures/xtext/parser-quantifiers/mixed-nullable-full-branch-first-repeat-observations.json)
cover 30 inputs across seven admitted grammars where an earlier full
predicate can consume input or match empty before a nullable suffix. NativeV82
retains branch order after the first-token repeat enters. A speculative call
applies the called rule's hidden-token policy to its local decisions. The 21
terminating cases compare models, diagnostics, and token leaves, including
required repeats and compound predicates. Intersect reports `Non-consuming
grammar repetition` on the nine inputs where Java times out or exhausts its
bounded heap.

The [nullable predicate choice observations](../fixtures/xtext/parser-quantifiers/nullable-full-choice-first-repeat-observations.json)
cover 49 inputs across ten admitted grammars and three generator refusals.
An inline optional choice can distinguish a shared starter during the full
predicate and commit to the first eligible arm when parsing. Admission
requires a reachable starter for every arm of that choice. A called
nullable choice keeps its local decision and uses the called rule's token
policy. Controls cover explicit and inherited visibility, a called fallback,
other callers that share the callee's starters, and recovery both before
and after shared lookahead selects an arm. The 35 terminating inputs compare
models, diagnostics, and token leaves. Document analysis reports `Non-consuming
grammar repetition` on the 14 Java nonterminating inputs. In one of these
cases, strict evaluation stops at the missing keyword before document
recovery would retry the repetition.

The [inline predicate call observations](../fixtures/xtext/parser-quantifiers/scoped-inline-full-choice-first-repeat-observations.json)
cover 68 inputs across 14 admitted grammars. NativeV82 selects the
speculative arm under the caller's token policy, then applies the selected
call's policy when matching its body. Controls include distinct starters,
choices that need a third token, and a nested call that changes visibility
again. Choices under `?` and `*` retain their separate speculative and
parse decisions when combined with other nullable members, including a
required choice repetition nested in an optional group. The 53
terminating inputs compare models, diagnostics, and token leaves. Intersect
reports `Non-consuming grammar repetition` on the 15 inputs where Xtext
does not terminate.

The [called choice shared-starter observations](../fixtures/xtext/parser-quantifiers/called-nullable-choice-shared-starter-observations.json)
cover 39 inputs across eight admitted grammars and four generator refusals.
When a consuming arm and the nullable fallback share a starter, NativeV82
selects the consuming arm. The nullable arm can still consume its own
distinct starters and can match empty at a caller's continuation. The
choice reads tokens under the called rule's policy, including when it
inherits visibility. Controls cover an explicit first-token guard, a
fallback supplied by another rule, and object actions before or inside
the choice. The 18 terminating inputs compare models, diagnostics, and
token leaves. Intersect reports `Non-consuming grammar repetition` on
the 21 inputs where Xtext does not terminate.

The [called choice full-predicate observations](../fixtures/xtext/parser-quantifiers/called-nullable-choice-full-predicate-observations.json)
cover 57 inputs across 13 admitted grammars and one matching generator
refusal. A failed full predicate leaves the shared starter available to
the nullable fallback. Controls
cover multiple guarded arms, mandatory syntax after a predicate, and an
operand call that changes token visibility again. A nullable or erased
predicate does not contribute the following required token to an enclosing
first-token guard. Competing predicates retain declaration order, including
choices that mix first-token and full predicates. The 39 terminating inputs
compare models, diagnostics, and token leaves. Intersect detects
non-consuming repetition on the 18 inputs where Xtext does not terminate.

The [called predicated fallback observations](../fixtures/xtext/parser-quantifiers/called-nullable-predicated-fallback-observations.json)
cover 42 inputs across ten admitted grammars. A first-token guard on the
whole fallback still needs a matching token when the fallback body is
nullable. A guard inside an optional group only applies when the group
enters. Full predicates on the fallback evaluate under the called rule's
token policy, including when lookahead reaches a nullable suffix. Controls
cover nested groups, an erased full predicate, and a guarded fallback
whose only starter is already claimed by an earlier arm. The 33 terminating
inputs compare models, diagnostics, and token leaves. Intersect detects
non-consuming repetition on the other nine inputs.

The [called choice delegation observations](../fixtures/xtext/parser-quantifiers/called-nullable-choice-delegation-observations.json)
cover 39 inputs across 11 admitted grammars. A mandatory delegation chain
can lead to a nullable choice while keeping each call's token policy and
construction behavior. The controls cover inherited and explicitly
overridden visibility, parameter specialization, and datatype and object
returns. The 29 terminating inputs compare models, diagnostics, and token
leaves. Intersect detects non-consuming repetition on the other ten inputs.
A separate admission control distinguishes an erased inline alternative
from a call whose entire specialized rule body is absent. First-token
analysis rejects the latter with a grammar diagnostic. Eclipse Xtext
fails generation for the same source.

The [delegation with optional members observations](../fixtures/xtext/parser-quantifiers/called-nullable-choice-delegation-members-observations.json)
cover 57 inputs across 15 admitted grammars. NativeV82 qualifies nullable
choices reached through sequences with optional or repeated members,
including choices in a fallback arm. The controls cover shared starters,
consecutive delegated choices, object construction, and a nested
token-visibility override. Direct first-token repetitions also admit calls
to these choices and retain error recovery in the selected call. The 47
terminating inputs compare models, diagnostics, and token leaves. Intersect
detects non-consuming repetition on the other ten inputs.

The [inline nullable-choice repetition observations](../fixtures/xtext/parser-quantifiers/inline-nullable-choice-repetition-observations.json)
cover 43 inputs across ten admitted grammars. NativeV82 qualifies calls
to nullable choices within inline repetition sequences and as the final
arm of a repeated choice. The controls cover consecutive calls, shared
suffix starters, object construction, scoped tokens, and required
repetitions. The 41 terminating inputs compare models, diagnostics, and
token leaves. Intersect detects non-consuming repetition on the other two
inputs.

The [inline nested nullable-choice observations](../fixtures/xtext/parser-quantifiers/inline-nested-nullable-choice-repetition-observations.json)
cover 35 inputs across eight admitted grammars. NativeV82 qualifies nullable
choices written directly inside repeated sequences or inside rules called
from a guarded repetition. Each choice uses its own continuation and honors
authored predicates and local token visibility. The cases include nested
fallbacks, required repetitions, and recovery. The 30 terminating inputs
compare models, diagnostics, and token leaves on native Rust and WASM.
Intersect detects non-consuming repetition on the other five inputs.

The [inline trailing nullable-choice observations](../fixtures/xtext/parser-quantifiers/inline-trailing-nullable-choice-observations.json)
cover 30 inputs across seven admitted grammars. The final arm of the
repeated choice is itself a nullable choice. NativeV82 binds each nested
decision to its own continuation, including when the outer arm has an
entry guard. The controls cover shared prefixes, full predicates, local
token visibility, required repetition, and recovery. The 28 terminating
inputs compare models, diagnostics, and token leaves on native Rust and
WASM. Intersect detects non-consuming repetition on the other two inputs.

The [explicit trailing predicate observations](../fixtures/xtext/parser-quantifiers/explicit-trailing-nullable-choice-observations.json)
compare 41 inputs across eight admitted grammars with an authored first-token
or full predicate on the nullable final arm. NativeV82 preserves the branch
test, including when preceding full predicates share the same initial token.
It selects a successful first-token arm before recovering its syntax and
reports a failed full predicate at the choice. The controls compare models,
diagnostics, and token leaves on native Rust and WASM.

The [quantified and prefix first-token observations](../fixtures/xtext/parser-quantifiers/quantified-and-prefix-trailing-first-observations.json)
compare 50 inputs across eleven admitted grammars. NativeV82 binds a
first-token predicate on a required prefix to that prefix's starters.
The suffix remains available after the arm is selected. A guarded optional
arm can select its nested choice, and a guarded star retains its own
iteration decision after the outer choice commits. The controls compare
models, diagnostics, and token leaves on native Rust and WASM.

The [trailing nullable star observations](../fixtures/xtext/parser-quantifiers/trailing-first-nullable-star-observations.json)
cover 31 inputs across eight admitted grammars. NativeV82 verifies the
inner nullable star with the same proof used for a standalone guarded
repetition. The outer choice and the inner repetition keep their own
entry decisions. The 30 terminating inputs compare models, diagnostics,
and token leaves on native Rust and WASM, including scoped tokens,
competing full predicates, and optional suffixes. Intersect detects
non-consuming repetition on the other input.

The [trailing nullable plus observations](../fixtures/xtext/parser-quantifiers/trailing-first-nullable-plus-observations.json)
cover 31 inputs across eight admitted grammars. NativeV82 admits a
guarded required repetition of a nullable call or inline choice in the
final arm. An optional suffix can run after the required repetition
starts. The 29 terminating inputs compare models, diagnostics, and
token leaves on native Rust and WASM. Intersect detects non-consuming
repetition on the other two inputs.

The [earlier nullable first-token arm observations](../fixtures/xtext/parser-quantifiers/earlier-nullable-first-arms-observations.json)
compare 14 grammars. A required first-token guard can select an earlier
nullable arm. The arm retains its own continuation when recovering or
calling another rule. Both runtimes match Xtext on 39 inputs across ten
admitted grammars and refuse four grammars whose earlier quantified arm
shadows a later unguarded alternative.

The [earlier quantified first-token choice observations](../fixtures/xtext/parser-quantifiers/earlier-quantified-first-choice-observations.json)
cover 27 inputs across eight admitted grammars. Within a guarded
repetition, the choice can select an earlier nullable quantified arm
on a token from a later guarded arm. The inner quantifier checks entry
using its own predicate. The 24 terminating inputs compare models,
diagnostics, and token leaves on native Rust and WASM. Intersect detects
non-consuming repetition on the other three inputs.

The [ordinary quantified first-token choice observations](../fixtures/xtext/parser-quantifiers/ordinary-earlier-quantified-first-choice-observations.json)
cover 27 inputs across seven admitted grammars. In an ordinary choice,
a continuation token outside the arms' starting sets selects the
earlier nullable required repetition. The repetition reports its own
entry error. The controls compare models, diagnostics, and token leaves
on native Rust and WASM at end of input, with multiple callers, and
with scoped token visibility.

The [ordinary quantified continuation overlap observations](../fixtures/xtext/parser-quantifiers/ordinary-quantified-follow-overlap-observations.json)
cover 47 inputs across twelve admitted grammars. NativeV82 uses the parser
graph to find a distinguishing prefix when a guarded arm and a continuation
share their first token. It applies declaration order when the paths
rejoin and the nullable arm has priority. Lookahead uses the current
hidden-token policy. The controls compare models, diagnostics, and token
leaves on native Rust and WASM.

The [competing full-predicate tie observations](../fixtures/xtext/parser-quantifiers/ordinary-quantified-competing-full-tie-observations.json)
cover 15 inputs across three admitted grammars. In a shared
continuation, NativeV82 checks the results of earlier full predicates
that cover their whole arms. If all competing tests fail, the
nullable arm can report its own required-loop error. The controls
compare models, diagnostics, and token leaves on native Rust and WASM.

The [competing prefix tie observations](../fixtures/xtext/parser-quantifiers/ordinary-quantified-competing-prefix-tie-observations.json)
cover 26 inputs across six admitted grammars. NativeV82 follows the
syntax of the earlier arms to their boundaries. A shared continuation
can select the nullable arm after that syntax becomes unreachable.
The controls compare models, diagnostics, and token leaves on native
Rust and WASM, including calls, optional suffixes, and choices with
both full-arm and prefix guards.

The [later unguarded arm observations](../fixtures/xtext/parser-quantifiers/ordinary-quantified-later-unguarded-observations.json)
compare 24 inputs across six admitted grammars and three generation
refusals. NativeV82 uses the same continuation lookahead before later
unguarded arms. It refuses a later arm when its complete paths all
rejoin a continuation already available to the nullable arm. The
controls cover partially overlapping alternatives, multi-token arms,
and terminal references.

The [guarded and called continuation observations](../fixtures/xtext/parser-quantifiers/ordinary-quantified-guarded-follow-shadow-observations.json)
cover 23 inputs across five admitted grammars and 14 generation refusals.
NativeV82 checks first-token guards, nested full predicates, and exact rule
returns when proving that an optional continuation shadows a later arm.
The proof follows grammar token paths even through a rule with a local
hidden-token policy. Runtime lookahead continues to use the token visibility
at the decision. The native and WASM controls compare models, diagnostics,
and token leaves.

The [caller continuation observations](../fixtures/xtext/parser-quantifiers/ordinary-quantified-caller-follow-shadow-observations.json)
cover 11 generation refusals and 25 inputs across five admitted grammars.
When the proof reaches a rule exit without a live return stack, NativeV82
follows authored call sites. Different sites can cover different token
paths of the same shadowed arm. The controls include a transitive caller,
partial coverage, required followers, and optional continuations with
distinguishing second tokens. Repeating followers cover local and caller
contexts, including a guarded repetition. The native and WASM controls compare models,
diagnostics, and whole-document token leaves.

The [predicate placement observations](../fixtures/xtext/parser-quantifiers/ordinary-quantified-predicate-placement-observations.json)
compare eight generation refusals and 116 inputs across eighteen admitted
grammars. A first-token or full predicate at the later arm's entry preserves
the arm in the tested grammars. A predicate after a consumed token can leave
an arm shadowed, including when a called rule contains the predicate. The
controls also cover choices between two first-token-guarded repetitions with
nullable bodies.

Five grammars exercise a full predicate on an inline repetition with a
nullable choice. NativeV82 uses the operand's checked local choice both
to predict and to execute the iteration. The iteration must consume a
source token. The controls cover standalone star and plus repetitions,
competing arms, and an optional form of the same body. The five repeat
grammars also replay from saved source packages. Scoped token tables encode
keyword and terminal keys as ordered pairs for JSON.

The [full-predicate repetition call observations](../fixtures/xtext/parser-quantifiers/full-repeat-called-choice-observations.json)
compare 124 terminating inputs across twenty grammars. The controls cover terminal
starters, nested predicates, required suffixes that share a starter, and
calls with local hidden-token policies. A nullable called rule also works
when the repetition has a required token after the call. The shared controls
replay saved packages and compare models, diagnostics, and document leaves.

NativeV82 also admits a whole-predicate call to a datatype rule with a proved
leading nullable choice. The choice preserves its consuming starters and
uses authored continuations for the nullable arm. Controls exercise the same
rule with a regular caller and a repeated caller. Four inputs exhaust the
Java oracle's heap. Intersect detects that the iteration has made no progress
and stops without publishing a model.

The [object-call observations](../fixtures/xtext/parser-quantifiers/full-repeat-object-choice-observations.json)
compare 60 inputs across ten admitted grammars. NativeV82 binds the proved
nullable choice for a containment assignment, including through forwarding
rules. The compiler verifies the actual object call's return with the same
scoped optional decision that the parser executes. The cases cover
contained objects, recovery with and without an explicit action, hidden
tokens, ordinary calls to the same rule, and a datatype forwarding control.
Both targets replay saved packages.

The [forwarding wrapper observations](../fixtures/xtext/parser-quantifiers/full-repeat-forwarding-wrapper-observations.json)
compare 24 terminating inputs across four grammars. NativeV82 follows
grouped calls and predicates on a rule's sole call to the choice proved
in the operand's scope. The qualification checks the wrapper's actual
rule exit. Both targets compare saved-package models, diagnostics, and
leaves. On two inputs that exhaust the Java oracle's heap, Intersect
detects a non-consuming iteration and stops without publishing a model.

The [forwarding suffix observations](../fixtures/xtext/parser-quantifiers/full-repeat-forwarding-suffix-observations.json)
compare 90 terminating inputs across fourteen admitted grammars. NativeV82
binds the call to its actual return and verifies the optional decision
whether the predicate covers the call or also covers the suffix. The
fixture covers grouped predicates and calls, and compares construction
and recovery when a direct caller takes or skips the suffix. Both targets
replay saved packages. When a guarded forwarding call's leading choice
has a final nullable arm, its consuming branches commit before an optional
suffix can take the same starter. The controls include multiple consuming
arms and a multi-token suffix. Both compilers refuse two grammars where
an earlier nullable arm shadows a later consuming arm. Six inputs exhaust the Java oracle's heap.
Intersect detects non-consuming repetitions and stops without publishing
a model.

The [forwarding suffix chain observations](../fixtures/xtext/parser-quantifiers/forwarding-suffix-chain-observations.json)
compare 106 inputs across fourteen admitted grammars. NativeV82 follows successive
no-token exits to the actual predicate and rule stops. It replays scoped
take-or-exit decisions for both optional and star suffixes. Completion
follows the call and required syntax through the actual predicate boundary,
with controls for required syntax inside and outside the predicate. The
tests compare contained models, diagnostics, and token
leaves after saved-package replay.

The [suffix-call observations](../fixtures/xtext/parser-quantifiers/forwarding-suffix-call-observations.json)
compare 151 inputs across thirty-five admitted grammars. Completion traverses
required datatype calls to their actual returns, including calls with local
hidden tokens. During rule resynchronization, a failed starter of a call with
a local empty path can be left for the following required parser call.
An empty match through a delegated call can advance recovery to the next
rule's starter and preserve its value or object. Preceding syntax on a path
reachable from the entry can expose the nullable rule's starters. The recovery
set is shared by all callers of that occurrence. Actions, predicates and
leading forwarding rules can leave the set intact, and unused rules do not
contribute starters. Token recovery keeps the pending diagnostic and
suppresses subsequent reports until the next successful match. Both targets
compare saved-package models, diagnostics, and leaves.

The [required nullable call observations](../fixtures/xtext/parser-quantifiers/required-nullable-call-observations.json)
compare eight grammars and 22 inputs. NativeV82 binds each required object call
to its actual return and verifies the decisions inside its callee. Ordinary
optional decisions can leave a matching token for the caller or consume it
when lookahead selects the callee. The controls cover keyword and terminal
matches, multiple callers and recovery when overlapping continuations
select the earlier branch. Datatype calls preserve both absent and converted
values. A qualified whole-Full repeat retains the local keyword choice used
to prove that its iterations consume input.

The [nullable dispatch observations](../fixtures/xtext/prediction/nullable-dispatch-observations.json)
compare ten grammars, including two generation refusals, and 33 model
inputs. An unassigned required call forwards its object even when it
consumes no input, and uses the same continuation proof as an assigned
call. When alternatives share EOF at decision entry, declaration order
resolves the empty input and a distinct first token can select a later
alternative. The controls compare invalid-token recovery and verify that a
fully shadowed later branch still fails grammar admission.

The [fragment current-object observations](../fixtures/xtext/datatype-fragments/current-object-observations.json)
cover eight grammars and 18 inputs. An authored object fragment creates
the caller's concrete object when its branch has no current object yet.
Typed and transitive fragments use that same object for their assignments,
and a nullable fragment can establish it without consuming a token. The
controls include recovery, explicit construction and delegation on other
branches, and two grammars that try to replace the object after the fragment.

The [abstract construction observations](../fixtures/xtext/resource-index/abstract-construction-observations.json)
compare eight admitted grammars and 16 model inputs. NativeV82 validates
classifier references and feature types during admission, then checks
instantiability when the selected branch creates an object. The controls
cover implicit assignment and fragment construction, simple and assigned
actions, concrete delegation, and abstract interfaces. A construction
failure leaves no model for that resource. The native and WASM controls
also verify that ordinary batch evaluation preserves neighboring resources.

The [unordered current-object observations](../fixtures/xtext/unordered/current-object-observations.json)
compare eight grammars and 26 inputs. NativeV82 follows the group members
to determine whether any path creates a current object and whether the
group can finish without one. The controls cover required and optional
assignments, nested groups, fragment members, recovery, and syntax-only
groups followed by an action or a delegated call.

The [unordered replacement observations](../fixtures/xtext/unordered/current-replacement-observations.json)
compare eight grammars and 15 inputs, including two generation refusals.
A later simple action or delegated call can replace a current object
established solely by unordered members. NativeV82 discards the superseded
object and its detached containment descendants while preserving the parsed
source. The controls cover several groups in sequence, delegation without a
root, nested replacements, and recovery after construction.

The [equivalent member observations](../fixtures/xtext/unordered/equivalent-required-member-observations.json)
record 947 cases across 89 generated parsers. When members recognize the
same fixed token sequence, NativeV82 matches the whole sequence and selects
the earliest remaining member. A distinct member can commit at its
distinguishing token, including when its sequence extends another member's
complete sequence. The decision can commit before optional or repeated
syntax once the consuming prefix distinguishes the member. If an optional
or repeated tail can be omitted after a shared complete match, declaration
order selects among the completed candidates. A required longer prefix takes
precedence when it matches. For branching prefixes, NativeV82 follows the
member-local prediction graph across optional syntax, repetition and
alternatives. A repeated prefix can reuse the same graph state on every
iteration. It records a selection when one member remains or when members
can return on the same token sequence. Optional members remain eligible in
declaration order, and the group can exit once its required members have
been selected. Lookahead uses the group's hidden-token policy. The selected
rule applies its own policy, which can make a comment visible during
parsing. Group lookahead follows the members' consuming syntax through
predicate bodies and nullable calls. A first-token predicate on a nullable
prefix still permits its empty path in group lookahead. The selected
member evaluates its own predicates. Recovery inside a member can
synchronize at the opening tokens of the original group. The shared native
and WASM test compares model writes, diagnostic spans and recovery for
truncated, extra and reordered members.

The [independent member width observations](../fixtures/xtext/unordered/independent-member-width-observations.json)
cover 173 inputs across thirty generated parsers, including required groups of
up to 65 members and 12-member groups with optional members. When every
member has a distinct opening keyword or an unqualified terminal token,
NativeV82 generates one fragment per member and tracks available members at
runtime. The terminal-led examples cover later declarations, inheritance
across two ancestor levels, a local terminal override, and token spellings
with a shared opening character. The shared test compares forward and reverse
order, missing and repeated members, model writes and diagnostic ranges.
When subset lowering would exceed the declaration budget, a chain of
mandatory parser fragments that inherit the caller's hidden-token policy can
also prove distinct opening tokens. The compiler rechecks those tokens after
grammar composition. The controls include forward fragment calls and a
child override that changes an inherited member's opening keyword.
Wide members with shared openings can also use runtime membership when each
has a distinct mandatory token prefix and none is a prefix of another. That
proof can follow keywords, named terminals, assignments and calls to
mandatory fragments that inherit the caller's hidden-token policy. The
runtime reads only as far as needed to distinguish the member. The controls
compare shared two- and three-token decisions, mixed keywords and terminals,
hidden comments between tokens, truncated members, and the recovered model
and error attachment.
When no fixed prefix suffices, wide groups use the parser prediction graph
to distinguish members. The compiler follows branching frontiers and reuses
the same frontier across loops. The runtime filters out used members, chooses
the earliest available member among equal completions, and prefers a longer
member when its additional tokens match. The controls cover alternatives,
optional and repeated syntax, declaration order, partially overlapping
completions and the model writes that distinguish tied members.
The same graph records members that can return before reading a token. While
one is available, selection uses the current token and declaration order.
Executing a member removes it from the available set even when it returns
without consuming input. The controls include nullable members before and
after consuming members and an eight-member group with no required tokens.
The 65-member control runs under the 100,000-step workbench default.
NativeV82 builds and charges for the lexer initial frontier once per source
and charges a lookup for each reuse. Each token still uses the same lexer
transitions and terminal matcher.
The wide-group graph still requires every member to be selectable.

The [wide overlapping member controls](../fixtures/xtext/unordered/wide-overlapping-member-observations.json)
compare equivalent bodies, shared prefixes, branching, repetition, and
nullable members in fifteen-member groups. A selected nullable member can
use up its membership without reading input. A single-token option in a
selected member consumes its token even when that token can start the
caller's suffix. The controls compare model field writes, rejected exits,
and recovery with both default and fixed lookahead.

The [smaller nullable group controls](../fixtures/xtext/unordered/subset-nullable-member-observations.json)
compare 30 inputs across five grammars using explicit remaining-member
states. They exercise empty member selection, default and fixed lookahead,
and a caller suffix that starts with a token also used by the group. Inline
and nested members both reject extra tokens after the member has been used.

The [mixed nullable and required member controls](../fixtures/xtext/unordered/mixed-nullable-required-member-observations.json)
compare 118 inputs across thirteen grammars, including both unordered-group
representations and default, one-token, and two-token lookahead. In the
table-driven cases, a caller's opening token can advance prediction before
outstanding membership rules out the exit. The diagnostic names the next
visible token and keeps its range at the rejected exit. The two-member
control checks the inline membership diagnostic.

The [shared caller opening controls](../fixtures/xtext/unordered/mixed-nullable-shared-exit-observations.json)
compare 96 inputs across eleven grammars. With satisfied membership, an
inline loop can exit and let the caller recover a missing token. A table
decision can reject the same input inside the group. The cases cover both
member orders, narrow and wide groups, default and fixed lookahead, and the
model values retained after recovery.

The [backtracking caller opening controls](../fixtures/xtext/unordered/mixed-nullable-backtracking-exit-observations.json)
compare 68 inputs across eight grammars. For the proved decision shape,
eligible members are tried in declaration order. A consuming member must
match its whole syntax before committing. A member made of optional tokens
can match empty and is selected only once. The cases cover failed probes,
successful fallback with distinct model writes, and recovery after the
caller has started.

The [distinct caller opening controls](../fixtures/xtext/unordered/mixed-nullable-backtracking-disjoint-exit-observations.json)
compare 88 inputs across ten grammars. The consuming member still needs a
whole-member match when the caller begins with a different token. An
eligible empty member can precede the caller's exit. The controls cover
both declaration orders, two-member and wide groups, fixed lookahead,
hidden comments, and incomplete caller suffixes.

The [multiple caller controls](../fixtures/xtext/unordered/mixed-nullable-backtracking-multiple-callers-observations.json)
compare 144 inputs across twelve grammars. Backtracking uses the set of
known caller openings to decide when to leave the unordered group. After
membership is satisfied, the active caller checks its own suffix. The
controls cover distinct and overlapping openings, fixed lookahead, and
end of input as one of the caller's continuations.

The [nullable caller opening controls](../fixtures/xtext/unordered/mixed-nullable-backtracking-nullable-caller-observations.json)
compare 146 inputs across fourteen grammars. The caller can share an
opening token with the nullable member alone. An eligible member may
consume that token before the caller; after the member has been used, the
caller can consume it. The controls include two-member and wide groups,
one and multiple callers, fixed lookahead, and caller suffixes ending
immediately after the shared token.

The [multiple nullable member controls](../fixtures/xtext/unordered/multiple-nullable-backtracking-member-observations.json)
compare 151 inputs across fourteen grammars. With competing openings,
backtracking tries eligible members in declaration order, including earlier
nullable members that can commit without reading input. Distinct openings
select their members directly. The controls cover three-member and wide
groups, both positions of the required member, and inline and table-driven
diagnostics under default and fixed lookahead.

The [partial overlap controls](../fixtures/xtext/unordered/partially-overlapping-nullable-member-observations.json)
compare 140 inputs across twelve grammars. Prediction distinguishes openings
with one route from those that reach several members or a caller exit.
Only a competing opening can advance the rejected-token message. The
controls reverse the nullable members, check both group representations,
and compare retained model values after recovery. They also cover openings
shared only by the nullable members.

The [shared consuming opening controls](../fixtures/xtext/unordered/overlapping-consuming-and-nullable-members-observations.json)
compare 363 inputs across 24 grammars. Several consuming members can
share an opening with one or more nullable members. Prediction keeps every
eligible member for that opening and probes competing operands in
declaration order. The controls cover alternative openings, bare shared
tokens, incomplete operands, longer common prefixes, and nullable members
before or after consuming ones. They also compare the diagnostic ranges,
messages, and model values produced by inline and table-driven recovery.

The [compound optional member controls](../fixtures/xtext/unordered/compound-optional-member-observations.json)
compare 216 inputs across twelve grammars. While choosing a nullable member,
an optional choice can skip until one of its branches is determined. A
selected branch must then match the rest of its syntax during speculation.
After the member is selected, its optional expression applies the complete
match before writing model fields. The controls cover narrow and wide
groups, choices with disjoint or shared openings, and fixed lookahead.

The [called and repeated nullable member controls](../fixtures/xtext/unordered/called-and-repeated-nullable-member-observations.json)
compare 240 inputs across twelve grammars. Prediction follows finite
parser-rule calls through their local returns when they inherit the active
hidden-token policy. Repeated operands can consume several matching
occurrences during speculation. A malformed occurrence after a matching
one can still rule out the member. The controls cover chained calls,
hidden comments, narrow and wide groups, and retained scalar and list
values under default and fixed lookahead.

The [scoped and recursive nullable member controls](../fixtures/xtext/unordered/scoped-and-recursive-nullable-member-observations.json)
compare 267 inputs across twelve grammars. An optional or repeated
parser-rule call can use its own hidden-token policy or call itself.
The syntax evaluator follows each call to the local operand boundary and
restores the caller's policy on return. A successful repeated probe advances
to the next occurrence. The controls compare nested calls, comments within
and between scopes, incomplete occurrences, and scalar and list values
under default and fixed lookahead.

The [nested calls in nullable members](../fixtures/xtext/unordered/nested-call-nullable-member-observations.json)
compare 294 inputs across twelve grammars. The enclosing optional
expression can begin with a literal before a recursive call. When a
leading scoped call returns empty, prediction can continue to the next
required token. The controls check both unordered-group representations,
default and fixed lookahead, and the fields retained after recovery.

The [recursive choices in nullable members](../fixtures/xtext/unordered/recursive-choice-nullable-member-observations.json)
compare 354 inputs across twelve grammars. Prediction reads the tokens
needed to distinguish the alternatives of an optional or repeated
expression. Once those tokens identify an alternative, the syntax
evaluator checks the whole operand, including recursive calls. The
controls cover disjoint and shared openings, repeated occurrences,
wide groups, and recovered scalar and list values.

The [overlapping choices in nullable members](../fixtures/xtext/unordered/overlapping-choice-nullable-member-observations.json)
compare 588 inputs across eighteen grammars. A shorter alternative can
finish while a longer one remains possible. During member speculation,
prediction can use the remaining tokens of the member or the next
iteration to distinguish the alternatives. One-token lookahead and
committed model construction instead try the applicable alternatives in
declaration order. The controls cover finite token sequences, recursive
calls, both declaration orders, wide groups, and repeated expressions.

The [first-token declaration order observations](../fixtures/xtext/first-token-predicates/decision-order-observations.json)
cover 14 grammars and 130 inputs. A visible first-token predicate resolves
overlapping alternatives that reach the same continuation in declaration
order. The corpus includes guards before and after the fallback, alternatives
with different model writes, and choices with shared or competing suffixes.
A guard on a third branch leaves a conflict between two unguarded branches.
The [full-predicate declaration order observations](../fixtures/xtext/guard-sequences/declaration-order-observations.json)
cover 25 grammars and 200 inputs. A visible full predicate (`=>`) can resolve
alternatives in declaration order once they reach the same continuation.
A failed operand cannot be selected, and its syntax can still determine how
far prediction reads before committing to another alternative. The controls
include competing suffixes, mixed guards, nested guarded choices, and
required unordered members that distinguish a branch from its fallback.
The declaration-order controls compare `evaluate` with the bounded evaluator
and document analysis. Ordinary NativeV82 uses the standard grammar-analysis
grant for predicate proofs when the caller omits the execution step ceiling.
A supplied ceiling still covers both the proof and the token reads.

The [unguarded choice observations](../fixtures/xtext/prediction/unguarded-overlap-observations.json)
cover 37 inputs across five generated parsers. Ordinary NativeV82 uses
declaration order for shared input when every alternative has a complete
winning token sequence. The controls cover reversed declaration order,
repetition, and calls across parser rules. A fully shadowed alternative
is refused by both compilers.

The [prefix choice observations](../fixtures/xtext/prediction/prefix-choice-observations.json)
and [quantifier observations](../fixtures/xtext/prediction/continuation-choice-observations.json)
add 156 inputs and two generation refusals. The proof checks that each branch
can win with its authored caller continuations. A shared end-of-input path
can settle a choice, including a choice between entering an optional group and
skipping it. The controls compare accepted and recovered models and diagnostic
ranges for choices at rule ends and before required or optional suffixes.
For the two required-suffix grammars that report ANTLR diagnostic 202, the
replay checks the diagnostic along with the behavior of the generated parser.

The [shared choice boundary observations](../fixtures/xtext/prediction/shared-choice-boundary-observations.json)
cover ten grammars, five generation refusals and 28 model inputs.
After consuming a common prefix, alternatives that can finish at the same
decision boundary give priority to the earlier completing alternative.
Other alternatives can still win on distinct tokens. A choice whose
alternatives can finish at entry keeps their distinct first tokens and
reports an unmatched token at the choice. The corpus compares exact
diagnostics, recovered models and leaves.

The [required repetition lookahead observations](../fixtures/xtext/prediction/required-repeat-lookahead-observations.json)
cover twelve grammars and 73 inputs. A required repetition with a verified
continuation conflict uses its take-or-exit decision before the first
iteration. If lookahead reserves the input for the suffix, an early-exit
diagnostic is reported before the body can assign a feature or construct a
child. Required loops led by terminals, calls or choices also select their
first iteration before attempting body recovery. The cases cover fragment
callers, keyword and terminal overlaps, containment, and optional and
repeated controls.

Six further grammars isolate a first-token-guarded fragment repetition
whose suffix can start another instance of the same fragment. Xtext 2.38.0
emits an inline loop decision for the shorter grammar. It reports a missing
required iteration at `:` for `root : ;`. Adding one required keyword to the
fragment makes the generator emit a ten-state table in the reduced grammar.
The table-driven loop reports an unexpected `;` while retaining the range
at `:`. The longer table-driven variants reproduce that result. A control
with a disjoint suffix reaches the called rule and highlights the `;` itself.
This excludes a rule that always reports the furthest token reached during
required-loop prediction.

All six grammars validate and compile in a fresh Xtext replay. The shared
suite checks the 51 inputs, including the projected values of 24 accepted
models and 27 recovered models. Both parser modes name the opening token
when the first required iteration fails to start. The compact parser also
names that token when the enclosing choice requires a starter and the
bounded graph walk rules it out for every arm.

For an inline repetition with one hidden-token policy and default lookahead,
a failed enclosing lookahead can still leave a complete first iteration. The
parser now probes through that iteration's boundary before reporting an
early exit. An explicit limit on the compiled decision takes precedence.
In both inline variants, `root : alpha : ;` reports the semicolon after
the second colon and retains the same recovered values as Xtext.
[Required repetition decision observations](../fixtures/xtext/prediction/required-repeat-decision-observations.json)

The native and zero-import WASM projections agree on all 51 cases. The
rebuilt staged Pilot pack reproduces the prior 13 controls and 94 library
rows. Its SHA-256 is
`960ef9c13e847f11bb0d8fb1b011899a269408ec9361c7579c611c06892030e4`.

The continuation controls cover a second iteration, comments, EOF, and a
partially typed name. When a continuation fails, Intersect rechecks the
guarded operand through the current iteration's boundary. If the operand
completes, the parser commits it before predicting another iteration. In
`root : p0 alpha : ;` both engines retain `alpha` and report the syntax
error at the second colon.

The table can commit the first required iteration when the consumed
prefix forms a complete short operand and the next token starts a longer
form. The bounded graph walk follows unguarded transitions under one
hidden-token policy. The ordinary parser then parses and recovers the
longer form. In `root : p0 alpha . ;`, both engines retain `alpha .` and
report the missing identifier at `;`. The same behavior holds after an
additional segment and across a hidden comment.

When a guarded table decision rejects at EOF, compact parsing uses the
actual failed fragment call to find an unconditional required keyword in
the caller. It reports that mismatch after the primary diagnostic and
attaches it to the last source token, including trailing hidden trivia.
Two callers of the same fragment expect different keywords, and one path
returns through another fragment before reaching the keyword. A control
whose caller ends after the fragment reports only the original diagnostic.
Both parser modes match messages, ranges and models for all 18 cases
across three grammars. The rebuilt staged Pilot pack reproduces the prior
13 controls and 94 library rows on native Rust and zero-import WASM. Its
SHA-256 is `40132e8e3c6138795e5d1438433ba9a2fa916ef727efee4aecc1addcf5836515`.
[Required repetition continuation observations](../fixtures/xtext/prediction/required-repeat-continuation-observations.json)

Replay the Java observations in an empty working directory.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/prediction/required-repeat-decision-observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir "$XTEXT_REPLAY_DIR"
```

### Full-predicate repetition failures

An independent grammar reduces the malformed Pilot constraint to a full
predicate on a repeated item followed by an optional result. A three-token
shared prefix stays inline. Six- and nine-token shared prefixes produce
tables in Xtext 2.38.0. Adding tokens exclusively inside the repeated item
keeps the repeat inline. The enclosing decision determines where the
diagnostic belongs. Native Rust and zero-import WASM produced identical
diagnostic and model projections on all 104 inputs.

The table-driven variants reject an incomplete `assert` at the repeat
opening. Those same variants report later failed lookahead when both the
item and the result can start. Intersect now follows both frontiers and
checks the full predicate when only the item remains. It rejects before
constructing the invalid result, so both toolchains leave its name unset.
The shared regression checks all 104 inputs for document and compact
diagnostics and constructed or recovered models. The native and WASM
projections match Xtext's messages and ranges in both parser modes. In the
unguarded grammar the repeat reaches an assigned choice between a terminal and a longer
keyword-led sequence. Under default lookahead, the compact parser uses the
required opening token of each arm to report the rejected semicolon.
[Full-predicate repetition observations](../fixtures/xtext/prediction/full-repeat-failure-observations.json)

The table-cutoff replay covers four- and five-token shared prefixes and a
three-token prefix with additional keyword spellings. Each opening token
available only to the repeated item contributes a guarded accept state.
Xtext keeps a state for each token even when several tokens lead to the
same parser rule. The graph count matches all 40 cases. The original
three-token inline control retains its diagnostic behavior.
[Table-cutoff observations](../fixtures/xtext/prediction/full-repeat-table-cutoff-observations.json)

The fragment proof counts table states on routes that need no nested
predicate and checks all authored callers before ruling out a repeat exit.
It follows the widened operand through nested guards to identify its
opening tokens. Once the opening is matched, a failed widened completion
proves that the table reports the rejection at the opening.

A local hidden-token policy can participate when every effective override
hides a subset of the active policy, including any policy restored by an
outer caller. The parser graph must also have no transition that matches
a token removed by that projection. The bounded check preserves every
successful operand or exit path in the widened graph. When that graph can
complete, the existing completion evaluator checks the actual call
policies before the parser commits or constructs a repeated member.

The shared regression covers all 25 inputs across two independent
grammars, including the three formerly unmatched diagnostics and the
recovered membership difference. With a rule-local `hidden()`,
`guarded^okay;` completes and `guarded^okay ;` fails at the opening
`guarded`. A following ordinary item verifies that the enclosing hidden
policy is restored. The pinned Java replay verified all 25 inputs, and the
1,141 native and 207 shared zero-import WASM tests passed. Two native
tests remained ignored.
[Fragment predicate observations](../fixtures/xtext/prediction/fragment-repeat-predicate-observations.json)

The fragment-boundary change preserved the preceding 104 full-repeat and
40 table-cutoff projections. The rebuilt staged Pilot pack reproduces the prior
13-control and 94-library-row projections on native Rust and zero-import
WASM, including six matching syntax errors and seven located link ranges.
Its pack SHA-256 is
`6300e2f1fd9411b02ea9a663a46bed68b80bb94b330076195d4f59a4797284ae`.
The unchanged projection SHA-256 is
`4bd43a9c7ca484471ea7d01253dc94f8fd927c3264d133a99ecfb062cfbe501c`.

Replay the independent cases with the existing pinned Xtext verifier.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/prediction/full-repeat-failure-observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir "$XTEXT_REPLAY_DIR"
```

### Other repetition lookahead controls

The [guarded repetition lookahead observations](../fixtures/xtext/prediction/guarded-repeat-lookahead-observations.json)
cover 19 grammars, four generation refusals and 65 model inputs. A
first-token predicate on an ordinary required repetition still lets the
take-or-exit decision reserve a shared token for the suffix. For the
covered nullable loops, the matching token commits a productive iteration,
including inline optional keywords and calls to object and datatype rules.
A single optional keyword inline or in a fragment can still leave the
grammar with a fully shadowed exit, which the compiler rejects. The
shared check compares recovered models, syntax messages and leaves.

The [guarded terminal repetition observations](../fixtures/xtext/prediction/guarded-terminal-repeat-observations.json)
compare 37 model inputs and four generation refusals across 15 grammars.
An optional member can consume a declared terminal or a literal keyword.
Within the guarded sequence, the first matching member consumes the token
even when a later member accepts the same token. The predictive proof uses
resolved parser token identities. The cases cover a custom terminal,
fragments, datatype values, object construction, recovered models and
token leaves.

The [guarded compound repetition observations](../fixtures/xtext/prediction/guarded-compound-repeat-observations.json)
cover 10 grammars, 31 model inputs and two generation refusals. The
compiler computes each optional member's FIRST set and checks that its
body cannot succeed without consuming a token. That lets a guarded loop
commit to groups and calls as well as single tokens. The cases compare
syntax recovery and constructed values for inline groups, fragments,
datatype rules and object rules. A nullable rule called from the loop
uses the same optional decisions when called from ordinary syntax.

The [nested predicate observations](../fixtures/xtext/prediction/nested-predicate-completion-observations.json)
compare 76 inputs across fifteen grammars. Predicates around the same
unquantified operand share a decision and use full lookahead when either
wrapper requests it. Completion can traverse a first-token guard when
every path into its operand requires a matching token before the guard
boundary. The controls cover grouped and sibling guards, assignments,
fragment calls, nullable operands, and quantifier boundaries.

The [nested choice observations](../fixtures/xtext/prediction/nested-predicate-choice-observations.json)
compare 200 inputs across twenty-three grammars. A full probe can shorten an inline
trailing first-token-guarded expression while the committed parser executes
the complete expression. The probe uses the shorter arm at end of input
when a longer arm shares its prefix. A required suffix inside the probe
keeps the full expression, and a parser call keeps the called rule's
own decisions. Controls cover optional arms, shared and disjoint starters,
and different positions of the outer full predicate. A shared outer starter
still goes through the original choice, including when the shortened probe
succeeds.

The [projected prefix observations](../fixtures/xtext/prediction/projected-prefix-observations.json)
compare 143 inputs across twelve grammars. The probe completes an optional,
repeated, choice or rule-call prefix using its original decisions before
evaluating the inline tail. Scoped calls keep their hidden-token policy.
A single-token quantifier that shares the tail's starter leaves one
occurrence for the tail. The tests compare recovered models and token leaves
when the committed choice fails after the shortened probe succeeds.

The [compound prefix observations](../fixtures/xtext/prediction/projected-compound-prefix-observations.json)
compare 205 inputs across thirteen grammars. A compound optional or repeated
prefix uses the first distinguishing token. If the shortened tail can
consume the entire prefix word, the probe checks whether another tail can
start after that word. Controls cover lexical alternatives in the prefix,
an optional separator, and nullable calls with scoped hidden tokens.

The [guarded nested repetition observations](../fixtures/xtext/prediction/guarded-nested-repeat-observations.json)
cover 16 grammars, 40 model inputs and three generation refusals. An
inner star can supply progress for a guarded outer loop when one
iteration of the inner body must consume input. The inner star keeps
its cardinality and completes repeated matches before returning to the
outer loop. The controls cover singleton and mixed sequences, required
outer loops, explicit inner predicates, named calls and members that
share an opening token.

The [guarded nullable member observations](../fixtures/xtext/prediction/guarded-nullable-member-observations.json)
cover 20 grammars, 58 model inputs and three generation refusals. A
guarded loop can include a required call to a nullable rule when its members
establish progress on their opening tokens. The call still executes
when another member opens the iteration. The controls compare empty
scalar results, empty constructed children, nested calls and unquantified
groups. A first-token predicate can stop at a required assignment or
group even when the parser can continue beyond it without consuming
input.

The [hidden-token branch observations](../fixtures/xtext/prediction/scoped-branch-observations.json)
compare 78 inputs across 16 grammars. A full predicate at a choice entry
probes each called rule under its hidden-token policy. A rejected probe
leaves branch selection and recovery to the choice. The controls place
comments before, inside and after calls with different policies. A nullable
operand can succeed on an empty return when its own scoped decision selects
that return. A failed consuming branch cannot fall back to the empty path
within the probe. The controls compare returned strings, recovered models,
syntax messages and leaves.

The [scoped nullable quantifier observations](../fixtures/xtext/prediction/scoped-nullable-repeat-observations.json)
compare 25 inputs across six grammars. Optional and repeated groups probe
nullable calls under the called rule's hidden-token policy. A failed probe
leaves the input available to the enclosing suffix or required-loop
recovery. After a successful probe, prediction still checks whether to
enter the group when the operand can return without reading a token.

The [nullable full-predicate repeat observations](../fixtures/xtext/prediction/scoped-empty-repeat-admission-observations.json)
cover 36 inputs across eight grammars. NativeV82 admits these `*` and `+`
groups and uses the operand's scoped decisions with either inherited or
explicit hidden tokens. The 25 terminating Java cases match Intersect's
parse outcomes, models, syntax diagnostics, and token leaves. The eleven cases
where Java times out or exhausts the heap report `Non-consuming grammar
repetition` in native Rust and WASM. The controls include a continuation at
end of input, a nullable rule shared with an ordinary caller, and a nullable
repeat called from rules with different suffix tokens. They also verify
successful repetitions that leave a shared opening token for the suffix.

The [guarded continuation observations](../fixtures/xtext/prediction/guarded-continuation-choice-observations.json)
cover 66 inputs across six generated parsers and one fully shadowed refusal.
An enclosing choice follows the body of a predicate reached after a matched
token. The controls cover first-token and full predicates, shared suffixes
across calls, and recovery after both branches reach the same continuation.

The [composed scalar observations](../fixtures/xtext/datatype-rules/composed-scalar-observations.json)
cover 45 inputs across five generated parsers. An enclosing string rule
retains the inner rule's recognized text, including integer spellings such
as `0008` and text that would fail the inner rule's own conversion. Xtext
also refuses two datatype rules that call an enum declaration.

The [named entry observations](../fixtures/xtext/imported-parameters/entry-selection-observations.json)
cover incoming calls outside the default resource's call graph. A call can
expose an unparameterized rule or its all-false parameter context when the
arguments and enclosing guards permit it. The native and WASM controls compare
ordinary entry names for all 31 generated grammars, plus entry verdicts and
successful models for eight focused grammars. The [qualified entry controls](../fixtures/xtext/named-retained-entries/qualified-specializations.json)
also verify exact ancestor selection from Boolean contexts outside the default
call graph.

Imported Ecore instance type names select portable scalar bindings and known
type relations from the declared metadata. The Xtext profile implements
standard value conversion with those portable values. Java exception text
stays in the comparison evidence.

After evaluation feedback, prioritize API/error consistency and module decomposition
where actual consumer needs justify it. Preserve historical profile/source/format
contracts until a documented compatibility change permits retirement. Component-store
design proposals are separate future work and are not alpha release promises.
