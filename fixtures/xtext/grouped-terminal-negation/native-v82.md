# NativeV82 terminal-negation conformance

The [frozen cohort](README.md) records the earlier NativeV62 boundary. The NativeV82 comparisons below cover generated lexer recovery.

The NativeV82 [helper-call observations](helper-call-observations.json)
cover 21 inputs across three generated parsers. A grouped callee under
terminal negation can be an explicit fragment or a terminal used only by the
lexer. The resolved body contributes its one-unit exclusions. The controls
also combine the call with a singleton alternative. They compare acceptance,
models and diagnostic ranges, and compare leaves where Xtext retains a node
model. Each Java generation records ANTLR error 100 and compiles the output
produced by generator recovery.

The [parser-visible observations](visible-call-recovery-observations.json)
cover 45 inputs across five parsers. For a negated call to a parser-visible
flat set of literals and ranges, the authored alternatives still determine
token prediction. After commitment, the recovered called body matches the
singleton and range alternatives and treats an invalid multi-unit set member
as UTF-16 unit zero. That unit does not enter the caller's exclusion set.
The controls include nested ordinary callers and a grammar without the negated
call where the standalone `ab` alternative retains its ordinary behavior.
Java replay for both files uses
`../datatype-fragments/verify.py --observations FILE --jdk JDK --maven-cache CACHE --work-dir NEW_OUTPUT`.

The NativeV82 [inline-sequence observations](inline-sequence-recovery-observations.json)
cover 114 inputs from 17 generated parsers and ten admission refusals. After
the generator reports an end-of-alternative error for an inline sequence,
the recovered lexer uses the first set element. The native compiler retains
and resolves the entire operand and prepares its active set element. The
controls include range and fragment heads, nested groups, quantified and
Until suffixes, and UTF-16 unit zero. EOF written in an operand is rejected
even inside an Until expression. EOF in a fragment called from the discarded suffix belongs to
the fragment's declaration, and the lexer can still recover at the inline
sequence. Other refusal controls cover nested negation and alternatives
with a sequence branch. A sequence supplied as the body of a negated rule
call remains outside this recovery rule. Use the same replay command.

The [called sequence admission observations](callee-sequence-admission-observations.json)
record eleven grammars without an executable lexer. For ten, ANTLR generated
source after reporting errors, but Java compilation failed. For a called
alternative with a sequence branch, ANTLR failed during generation. NativeV82
rejects all eleven during grammar preparation. The controls cover fragment
and visible calls, an alias chain, a range head, and quantifiers on the
negated operand or in the called sequence. Use the same Java replay command
and shared native/WASM delimiter control.

The [transitive call observations](transitive-call-recovery-observations.json)
cover 152 inputs across 17 generated parsers. Calls used by the retained
negation set reach their effective terminal declarations through fragments,
aliases and unions. A recovered set in a called rule changes that rule's
committed matcher, including when an ordinary terminal calls it. Token
prediction uses the authored alternatives. Calls in a discarded inline
sequence suffix leave the called rule's ordinary matcher intact and still
count as authored calls when computing standalone token visibility. The controls
compare parse verdicts, constructed models, diagnostic ranges and node leaves.
Use the same Java replay command and the shared native/WASM delimiter control.

The [inherited call observations](inherited-call-recovery-observations.json)
cover 90 inputs across nine generated child grammars. A qualified terminal call
to an unshadowed ancestor shares its lexer program with ordinary calls. If the
child overrides that terminal, an explicitly retained ancestor keeps its own
matcher, including when both declarations supply parser tokens. Unqualified
calls inside inherited terminals and aliases resolve against the effective
declarations. The controls include calls through `super::` and by qualified
grammar name across two inheritance levels. Use the same Java replay command
and shared native/WASM delimiter control.
