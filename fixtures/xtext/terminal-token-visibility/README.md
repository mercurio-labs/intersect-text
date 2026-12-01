# Terminal token visibility

A terminal that is called only by other terminals contributes to their bodies
without competing as an independent token. Parser calls, cross-reference
spellings, and grammar- or rule-level hidden policies keep a terminal visible
to token prediction. An entirely unused terminal can still produce tokens.

Nine clean Xtext 2.38.0 grammars exercise these distinctions, including negation
of a public literal rule and an explicitly typed `EString` cross-reference.
The native and WASM controls compare accepted graphs and token leaves, and
recovered graphs and diagnostic spans. The cross-reference case resolves its
target. Comparing unresolved lazy proxies needs a separate linking control.

```sh
python -B fixtures/xtext/datatype-fragments/verify.py \
  --observations fixtures/xtext/terminal-token-visibility/observations.json \
  --jdk /path/to/jdk --maven-cache /path/to/maven --work-dir /path/to/new-replay
```

## Shadowed terminals and keyword collisions

The [shadowed token observations](shadowed-token-observations.json) cover
130 inputs across 15 executable grammars and four generation refusals.
An earlier terminal can cover all inputs of a later terminal. The later
declaration remains available to parser rules, and those calls still require
that terminal's token. The controls include partial overlap, multiple
earlier terminals, unused declarations, and hidden tokens.

A parser keyword that duplicates an authored, unquantified literal terminal
is a grammar error. The comparison includes grouped literals and inherited
terminals. Keyword validation uses the grammar where the keyword is authored.
Replay with the same command and the shadowed token observation file.

## Keywords bound to terminal tokens

The [keyword token observations](keyword-token-alias-observations.json)
cover 148 inputs across 22 executable grammars and one generation refusal.
A keyword can bind to the token identity of a rule whose lexer body is a
single literal, including a fragment or a rule made literal by range recovery.
A bound keyword has no separate lexer alternative. A fragment contributes
the identity without emitting a token. A visible terminal can emit that token
for parser keywords, literal assignments, and datatype rules.

The controls include grouped, nested, unused, and inherited fragments,
qualified calls to a shadowed fragment, and terminal bodies that split the
same spelling across multiple elements. They
compare parse verdicts, models, recovery ranges, and node leaves.

The [ancestor keyword shadow controls](ancestor-keyword-shadow-observations.json)
compare five grammar refusals and one executable grammar. A qualified call
keeps the original non-fragment terminal in keyword collision checks even
when a child overrides it. The authored call can appear in a parser rule,
inside a terminal body, or under a disabled guard. A child with no call to
the shadowed declaration can use its former literal as a keyword. The replay
also checks every collision when a grammar contains several offending
keyword occurrences.

## Keyword prefixes shared with terminals

The [recovery observations](keyword-terminal-recovery-observations.json)
cover 39 inputs across four generated grammars. A shorter terminal can
accept `go` at EOF, while `gopx` commits to `gopher` and reports the
mismatch at `x`. A longer terminal accepts `gopher7` and leaves `gopher`
to the keyword. A grammar with case-insensitive keywords still recognizes
only the authored lowercase `go` terminal.

The [shadowed terminal prefix controls](shadowed-keyword-prefix-observations.json)
compare 66 inputs across four executable grammars. Qualified ancestor
terminals and parser keywords share prefixes in case-sensitive and
case-insensitive modes. The replay checks token priority, exact assigned
spelling, recovered models, and diagnostic messages and ranges.

The replay checks grammar admission, verdicts, stored and recovered models,
and exact document messages and UTF-16 ranges. Compact evaluation compares
messages on all 39 inputs and ranges on the 32 inputs without supplementary
characters. Run the verifier above with the recovery observation file.
