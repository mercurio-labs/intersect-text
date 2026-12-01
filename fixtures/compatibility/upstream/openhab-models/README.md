# openHAB Things, Items, and Persistence conformance

These grammars are unchanged openHAB Core 4.3.0 sources from commit
`ee8b86d6a481501c289eb75403cd8ad3a5f4d482`. They use the adjacent Sitemap
fixture's [Eclipse Public License 2.0](../openhab-sitemap/LICENSE).

| Fixture | Git blob | Upstream |
| --- | --- | --- |
| [Thing.xtext](Thing.xtext) | `6bce9396bfe092db164820478e54d0e55127bd79` | [openHAB Things](https://github.com/openhab/openhab-core/blob/ee8b86d6a481501c289eb75403cd8ad3a5f4d482/bundles/org.openhab.core.model.thing/src/org/openhab/core/model/thing/Thing.xtext) |
| [Items.xtext](Items.xtext) | `503dc3a72322bb3d8a64b0aa55a2ab079caa68e0` | [openHAB Items](https://github.com/openhab/openhab-core/blob/ee8b86d6a481501c289eb75403cd8ad3a5f4d482/bundles/org.openhab.core.model.item/src/org/openhab/core/model/Items.xtext) |
| [Persistence.xtext](Persistence.xtext) | `a1513a44b706a77ba9a131691f70383308dd57f7` | [openHAB Persistence](https://github.com/openhab/openhab-core/blob/ee8b86d6a481501c289eb75403cd8ad3a5f4d482/bundles/org.openhab.core.model.persistence/src/org/openhab/core/model/persistence/Persistence.xtext) |

The [51 Things and Items cases](observations.json) use the generated Xtext 2.38.0
parsers with default services. They exercise inherited thing and bridge fields,
channel declarations, item groups and enum values, and converted property
lists. The comparison covers grammar admission, parse verdicts, constructed
and recovered graphs, and UTF-16 syntax ranges. For the rootless Thing input,
the resource verdict requires a root in addition to a clean parse. The
object scalar comparison uses the exact lexical payload.

Native Rust and WASM agree on both admissions and all 51 verdicts and
syntax-range sets with the Java reference. All 51 graph projections match,
including the null list member recovered from an unterminated property string.
Text records the empty datatype assignment, and Model preserves its list
position after checking the provider contract.

The added cases cover multi-segment thing and channel identifiers, hidden
comments between segments, item icon and type choices, escaped identifiers,
and malformed suffixes. A lone identifier can begin a repeated Thing rule
and still fail every alternative. Recovery retains the preceding Thing and
reports the invalid token. The
[repeated-rule controls](../../../xtext/parser-quantifiers/repeated-rule-recovery-observations.json)
also verify recovery when another valid item follows the stray identifier.

All [17 Persistence cases](Persistence.observations.json) match on native Rust,
WASM, and the generated Java Xtext parser and linker. Eleven publish a model,
two report unresolved references, and four report syntax errors. They exercise linked
strategy and filter references, default strategy order, duplicate names,
decimal filter bounds, and recovery. The native replay explicitly selects
`XtextResourceScope` for this grammar. It compares resolved references by
graph identity and unresolved references by their model positions and
diagnostic spans. Two cases verify that repeated references preserve their
positions and targets in the inferred non-unique lists. The generated Ecore
declares those lists with `unique="false"`.

The Rust control uses NativeV82. It selects an explicit native Ecore
object-scalar provider for Things and Items. Persistence uses the installed
Ecore datatypes and inherited common terminals, and its standalone replay
matches all 17 cases with Text's maintained Model pin. If the host bundle
explicitly includes the Ecore source, that pin rejects the bundle during
structural preparation.
An isolated copy of that pin (`11c33990a50cb4074d4f97619687a6b33358e560`)
also matches all 17 Persistence cases on both targets with only the
`CanonicalSourcePreparation` admission change. The check recognizes the
bundled Ecore library by source kind, URI, digest, and empty dependency list.
The [candidate patch](canonical-ecore-model.patch) applies to that exact Model
revision and includes a canonical-source regression. It checks rejection for
changed URI, content, or dependencies and verifies that structural compilation
rejects a source with edited bytes and the original digest.

The paired replay saves and reopens each executable package before running
the corpus. It checks that the retained grammar ID and source bundle match
the request. For an explicit Ecore source it also checks that reopening
rejects changed bytes under the original digest. The replay checks byte
equality between native and WASM output and verifies that the WASM module
has no imports. Use `--explicit-ecore-source`
to include the Ecore source in the host bundle and `--model` to select a
candidate Model checkout. openHAB-specific services and arbitrary Java object
behavior are outside this fixture.

Four Model patches on the maintained revision reproduce all three grammar
admissions and 68 model cases with an explicit Ecore source. The staged
provider handles present object-scalar values. Null list members retain their
positions after Model checks that the provider is registered for the exact
plain datatype. Native Rust and zero-import WASM run the maintained Text
sources with that paired Model candidate.

Run from the Text root with Python 3.10 or newer, the pinned Rust toolchain
and WASM target, and Node:

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/compatibility/upstream/openhab-models/observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir /path/to/new-replay

python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/compatibility/upstream/openhab-models/Persistence.observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir /path/to/persistence-replay

python -B fixtures/compatibility/upstream/openhab-models/verify_paired.py \
  --persistence-only

python -B fixtures/compatibility/upstream/openhab-models/verify_paired.py \
  --model ../intersect-model
```

To replay all three grammars with explicit Ecore from Text's locked Model
revision, run these commands from the Text root:

```sh
python -B fixtures/compatibility/upstream/xtext/stage_model_candidate.py \
  --model ../intersect-model --openhab-models --out /tmp/intersect-openhab-models
python -B fixtures/compatibility/upstream/openhab-models/verify_paired.py \
  --explicit-ecore-source --model /tmp/intersect-openhab-models/model
```

Use `--canonical-ecore` when staging Model and `--persistence-only` in the
replay for the 17-case Persistence comparison with the single admission patch.
