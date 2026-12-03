# Shared frozen source loading

The user approved the shared-loader/cache boundary correction on 2026-11-18.
`intersect-load` is an unpublished, language-neutral Text-owned package below
both headless language runtimes and graphical hosts. Text itself does not depend
on it. It consumes Text/Model, never Views, KerML, an application, clocks or I/O.

The loader orchestrates parsing, unique linking, implicit/default completion,
structural validation and language-rule checks. Hosts supply the parser, prepared
Rcore scopes, finite budgets and an optional phase observer. Model publication
and graphical candidate transactions remain responsibilities of the consuming
host. This extraction adds no language-specific semantics or execution engine.

`FrozenLoad`, `LoadDiagnostic`, `LoadPhase`, `load_frozen`, `check`,
`violation_code` and `violation_object` retain the previous shared host signatures
and behavior. The initial implementation bytes were copied unchanged from Views
a4816a6, `crates/intersect-view-host/src/load.rs`, SHA-256
8990593de89562daa09839bd56407cde0cafad561c355c7cd0caa94a5c29094f.
The only appended production declaration is the new crate's `SOURCE_IDENTITY`.
`crates/intersect-load/PROVENANCE.json` preserves the earlier port provenance.
Views can provide compatibility reexports; headless KerML imports this crate
directly and no longer requires the view host for loading.

A diagnostic says what it is about in fields, so that no host or client has to
take its message apart. A name that did not resolve to one element has the code
`Unresolved`, the name as written in `name`, the feature in `feature`, and in
`candidates` how many elements the name could mean: none, or more than one.
`candidates` is absent when the lookup itself failed, as it does while a name
it depends on is unresolved. A structural `Unresolved` or `ReferenceCycle`
violation carries the same `name` and `feature` (`violation_reference`). The
parser's own three problems have the codes `Syntax`, `TrailingInput` and
`Lexical` (`parse_code`). The messages are unchanged.

The loader opts into Model's checked scoped compiler identity. Its actual
normal/build dependency context and source bytes contribute to language-program
compatibility. Builds use `python -B tools/compiler_build.py -- <cargo command>`;
this repository's thin launcher delegates to the single implementation in the
immutable selected Model source. `--report -- test ...` retains the shared test
report runner. A missing or stale context refuses instead of weakening pack
compatibility. See Model's docs/scoped-compiler-identity.md for the bounded
native/WASM profile, features, target checks and unsupported custom build flags.

This isolated branch retains the recorded Text 4247679 runtime source baseline
and updates the paired Model source/locks for the approved host-only helper.
Newer develop component-session changes remain preserved on their own branches;
they are not incorporated into this correction. Original worktrees, M13 artifacts
and unfinished M14 changes remain untouched.

Qualification is recorded separately. Real catalog-language fixtures cover
multi-resource construction/link navigation, parse/link/structural errors,
language-rule error and warning diagnostics, and exact phase callbacks. The same
fixture is compiled in a separate executable against the immutable old host to
compare complete outputs without retaining a second production implementation.
Full language packs and consumers still require their own acceptance evidence.

## Occurrence-aware linking

`load_frozen_with_occurrences` uses the same load phases with a host-provided
linker. The linker supplies each proxy's live feature position and receives
the corresponding Text reference metadata, including its exact UTF-16
spelling when present. Navigation and unresolved link diagnostics use that
occurrence's source span. The ordinary entry point continues to use the
configured Rcore scope for scalar spellings.

The local paired Model replay drives the occurrence-aware entry point through
`Resolver::resolve_occurrence`. The maintained Model pin predates that
resolver hook. Completion and validation still use the same configured Rcore
services in both entry points.

The [frozen reference replay](../fixtures/xtext/imported-assignment-v66/verify_frozen_occurrences.py)
stages the loader with the local Model checkout. It compares 18 inputs against
the pinned Xtext observations. Model admits the four repeated-reference graphs
when linking records the matching target at each repeated source position.
The replay also checks reference order, navigation, and the ranges of syntax
and unresolved-reference diagnostics. The occurrence evidence applies to the
current construction. The maintained dependency still needs the new Model API.

```sh
python -B fixtures/xtext/imported-assignment-v66/verify_frozen_occurrences.py \
  --model ../intersect-model
```
