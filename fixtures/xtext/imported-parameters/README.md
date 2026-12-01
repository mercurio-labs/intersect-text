# Imported-only parameter evidence

Pinned Xtext 2.38.0 independent observations; native support remains unqualified.
The 48 exact graphs contain 53 grammar and 53 imported Ecore sources. Metadata
accepts 31 graphs and rejects 17 without changing imported structure. All 31
accepted graphs have generated ordinary parsers. The 91 registered requests
contain 40 rooted successes, 50 rejections and one error-free empty resource.
There are 31 additional unregistered-context probes.

The sources are new imported-only variants of the earlier parameter matrix and
supplemental empty-resource controls. Grammar identities and imported return/action
types are explicit. Original inference graphs, generator obstructions, unexecuted
requests and JVM partial models remain separate and unchanged. Negative graphs use
explicit schema inputs authored from independent partial metamodel projections;
they do not claim successful generation of their original invalid grammars.

Additional cases preserve Unicode producer ranges, aliased/unaliased implicit
returns, observable override behavior and named-entry availability. A declaration
with parameters is not enough to determine whether a no-argument named entry exists:
reachable false contexts can expose an entry while true-only contexts do not.
The first parameterized model entry has its default false context. The captured
unreachable inherited, typed/wildcard fragment and datatype entries remain explicit.

Source hashes cover exact UTF-8 bytes. JVM ranges use UTF-16 code units; the
verifier checks scalar boundaries and their conversion to UTF-8 byte positions.
Declaration references preserve grammar, rule and ordinal, including duplicate names.
Imported before/after metadata and complete rooted/partial/error/empty outcomes are
retained. Rejected JVM partial models are different from native atomic rejection.

Java is an independent verification oracle only. Replay first rebuilds each accepted
case's pinned model-provider scaffold, checks its exact Ecore hashes against the
imported inputs, and then generates the ordinary imported-only parser. The ordinary
grammars generate no new Ecore. Providers are explicitly registered for the main
requests; separate fresh processes retain unregistered-context results.

Run portable integrity checks without Java or network access:

```sh
python -B fixtures/xtext/imported-parameters/verify.py
```

Run a fresh read-only replay with the pinned Maven cache and an explicit JDK:

```sh
python -B fixtures/xtext/imported-parameters/verify.py --replay target/imported-parameter-replay --jdk /path/to/jdk --maven-cache /path/to/.m2/repository
```

Output must be a new directory outside fixtures. Replay compares all metadata,
entry inventories, provider identities and complete runtime observations. There is
no expectation-update mode. Jars, source archive and shared adapters are pinned in
`provenance.json`. Native/WASM/worker/archive/lifecycle adoption and the full original
parameterization/X03/X07/X10/S09 gates remain separate and open.

## Implicit return types during specialization

The [implicit return observations](implicit-return-name-observations.json) cover
28 inputs across eight executable grammars and one grammar refused by Xtext
2.38.0. The cases exercise both parameter values, recovery, token leaves, and
constructed models with [imported classifiers](implicit-return-names.ecore)
whose names include Xtext keywords.

An implicit return resolves through an unaliased import in the declaring grammar.
With only an aliased import, a local rule needs an explicit qualified return.
An inherited rule retains the return type from its declaring grammar. Intersect
preserves that classifier during specialization and writes the caret required
by Xtext syntax when the classifier name is a keyword.

Replay these observations from the repository root with the pinned Java harness.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/imported-parameters/implicit-return-name-observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/.m2/repository \
  --work-dir /path/to/new/implicit-return-replay
```

## Named argument binding and keyword visibility

The [argument binding observations](argument-binding-observations.json) cover
27 inputs across nine executable grammars and three grammar refusals. Fully
named calls can reorder their arguments. Mixed calls require every named
argument to occur at its declared position. References to a repeated formal
name resolve to the first declaration, including an escaped spelling of that
name. NativeV82 reports an unknown, duplicate, or out-of-order named argument
at the offending name. The shared control checks the first reported error.

The [inherited argument observations](inherited-argument-observations.json)
cover 104 inputs across twelve executable grammar graphs. A datatype rule
override may rename or reorder formal names, add formals, or remove them. An
inherited named argument binds against the declaration visible in its
authored source. The resulting values transfer by position to the active
override. A qualified `super::` call keeps the ancestor body and formals.
The replay also checks lexical visibility, recovered models, exact
diagnostics, and reopening retained grammar sources.

Both toolchains reject renamed formals on the object-returning control.
The datatype controls compare calls to different arities, including adding
or removing the entire formal list. Four admission cases compare message
and range for inherited calls with missing or extra arguments. They
include named and positional arguments and a call under a false guard.

Three further graphs use three grammar levels. The middle grammar can
change the arity or inherit the original declaration. The leaf can restore
the original arity or remove the formal list. Calls compare the active
rule, the nearest declaration through `super::`, an explicitly named
grandparent, and a wrapper inherited from the middle grammar that keeps
its own qualified target. The pinned Java harness above replays
`inherited-argument-observations.json`.

The [keyword visibility observations](active-keyword-observations.json) record
28 inputs. NativeV82 collects lexer keywords from the default entry and called
rules. An uncalled rule containing the same literal directly does not reserve
it. Calls outside the default entry graph can reserve keywords, including when
a satisfiable guard on an unused rule can select the all-false target context.
The shared controls compare verdicts, accepted and recovered models, and error
ranges for both corpora.

Ordinary compilation accepts an explicit grammar-analysis grant for
parameterized grammars. The grant applies to analysis of the specialized
program. The source and declaration ceilings also apply during
specialization. The argument-binding controls and two inherited terminal
grammars compare 37 inputs and three grammar refusals under the explicit
default grant. For each admitted grammar, a zero grant fails analysis with
provenance tied to the authored grammar.

Ordinary inspection prepares the same specialized grammar over the original
model selection. `PreparedLanguageDefinition::generated_grammar_sources()`
exposes the exact source text used by specialized declarations. A trusted
ordinary host cache retains those sources and checks their digests and source
references when reopened. The shared controls compare fresh and reopened
draft parse verdicts and the models constructed by accepted inputs. Draft
execution uses an explicit host capability.

The [unselected caller observations](unselected-guard-context-observations.json)
cover 12 inputs where an unselected caller context can pass a constant or a
forwarded Boolean expression to a target rule. NativeV82 follows satisfiable
guard and argument combinations and reserves the keywords present in the
selected target context. If a guard forces the argument false, the keyword
from the target's true context stays available as an identifier. The vocabulary
is compiled into the existing lexer program.

The [guarded terminal observations](guarded-terminal-observations.json) cover
35 inputs and one grammar refusal. A terminal that is used by another terminal
can also emit its own tokens when a satisfiable parser guard calls it. This
works for uncalled parser rules and explicitly qualified ancestor terminals.
An impossible guard leaves the terminal available only to its terminal callers.
An explicitly declared terminal fragment remains ineligible for parser calls.

The [fragment admission observations](guarded-terminal-fragment-observations.json)
cover nine grammar rejections and four model inputs for a valid fragment call
from a terminal. NativeV82 rejects terminal fragments used to spell
cross-references before specializing the grammar, including under false guards.
For an implicit spelling that resolves to a fragment named `ID`, the diagnostic
points to the opening bracket. Explicit spellings point to the referenced rule.

The [fragment declaration observations](terminal-fragment-declaration-observations.json)
cover five rejected declarations and three inputs for a fragment with an escaped
name. The shared control checks that the grammar diagnostic highlights the full
offending token, including the misplaced modifiers and reversed declaration
keyword order. A terminal may call the escaped fragment and emit the combined
token.
