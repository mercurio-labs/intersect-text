# openHAB Sitemap conformance

[Sitemap.xtext](Sitemap.xtext) is the unchanged grammar from openHAB Core
4.3.0 at commit `ee8b86d6a481501c289eb75403cd8ad3a5f4d482`. The Git blob
is `f91d868378a11b37376dca3282ceb3ee751deaec` and the SHA-256 digest is
`4b4dd9e2101ac8dae60827d872a6e19dad8a7efcceca1e10d9dbd61684e7812e`.
[Upstream source](https://github.com/openhab/openhab-core/blob/ee8b86d6a481501c289eb75403cd8ad3a5f4d482/bundles/org.openhab.core.model.sitemap/src/org/openhab/core/model/sitemap/Sitemap.xtext)
[Eclipse Public License 2.0](LICENSE)

The pinned Xtext 2.38.0 generator admitted the original grammar and compiled
the Java parser. [Observations](Sitemap.observations.json) cover 67 valid
inputs and 205 failures. The cases exercise unordered widget options,
nested widgets, condition lists, button definitions, leading digits in an
overridden identifier terminal, boxed booleans, and exact decimal scale.
The comparison uses the generated parser's default services.

NativeV82 prefers compact prediction for wide unordered groups whose
members have disjoint leading keywords. This avoids spending the generated
declaration budget on the subset of available members at each step.
The shared native and WASM control uses a 224-declaration host grant and
compares verdicts, constructed and recovered trees, and 237 diagnostic
messages and ranges. The required-member diagnostics use the portable
membership reason. The malformed decimal uses the portable conversion
reason. The tree comparison preserves the order of values in each
containment feature.
The smallest grant that admits the unchanged grammar is 224. Its compiled
package retains 215 parser rules, eight terminals, and the shadowed inherited
`ID` terminal. Of the parser rules, 177 represent unordered groups: 18
branching entries, 141 optional members, and 18 required members. Prediction
and execution use the member rule identities to track which branches can
still run. The default grant of 128 rejects the grammar during unordered
lowering. Grants from 217 through 223 complete lowering and fail the retained
declaration check after composition.

The expanded replay adds 58 inputs covering empty and partially filled
required widget options, subsequent widget recovery, nested frames,
reordered required options, and visibility, icon, and button lists. The
unchanged grammar runs these cases at the smaller grant.

A further 58 inputs check how numbers and identifiers compete at the
start of item names, commands, condition operands, and widget options.
The replay includes decimal scale, leading digits, hidden trivia within
signed values, and UTF-16 ranges after supplementary characters. It
compares the next widget's model after numeric errors.

The 53 icon and grouped-option controls cover the exclusive `icon=`,
`icon=[`, and `staticIcon=` forms, qualified and hyphenated icon names,
conditional icon and color lists, and following widgets inside and outside
a nested frame. They compare constructed and recovered models and 47 syntax
diagnostics, including ranges after a supplementary character.

For recovery inside a compact unordered member, the parser uses the authored
call continuations. The generated dispatch to the member contributes no
separate synchronization point. Thirteen controls cover trailing commas,
missing delimiters and missing values in widget lists, including nested
widgets and UTF-16 ranges after supplementary characters.

The compiler qualifies an exit check for wide default-lookahead groups
with enough distinct, first-token member outcomes to require a prediction
table in Xtext 2.38.0. The runtime checks the actual caller continuation
when no eligible member can start. This retains the following widget
after a duplicate option, and the controls check the earlier value remains
intact. The corpus includes a duplicate option for each of the 18 widget
types and compares 25 exact diagnostic messages across the new cases.

Eleven numeric controls cover integer overflow at a matched token, the
maximum valid integer, a preceding deleted token, and errors later in the
same widget or in a following widget. One existing control compares the
range of a malformed decimal and the subsequent missing-member issue.
Compact parsing keeps the separate diagnostics after a committed conversion
fails. Document analysis matches the recovered widget tree and compact
evaluation rejects the source.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/compatibility/upstream/openhab-sitemap/Sitemap.observations.json \
  --jdk "$XTEXT_JDK" --maven-cache "$XTEXT_MAVEN_CACHE" --work-dir /path/to/new-replay
```
