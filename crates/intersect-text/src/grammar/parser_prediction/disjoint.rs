//! Conservative compile-time proof over the shared runtime prediction graph.
pub(super) mod call_free;
mod filtered;
mod projection;
mod templates;
use super::backtracking::BacktrackingChoiceBoundary;
use super::{
    AdjacentCharge, AdjacentWorkObservation, AnalysisConfiguration, CompletionVerification,
    ContinuationGuard, Edge, ParserPrediction, PredictionSymbol, ScopedDecision, ScopedPredicate,
    analysis_charge, continuation_guard_path, observed_analysis_charge,
    ordered_choice_boundary_path,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
trait ClosureRetention {
    fn charge(&self, remaining: &mut usize, _category: AdjacentCharge) -> Result<(), String> {
        analysis_charge(remaining)
    }
    fn before_token_row(&self, remaining: &mut usize) -> Result<(), String>;
    fn includes_follow(&self, _stop: usize, _target: usize, _followers: usize) -> bool {
        true
    }
    fn includes_call(&self, _target: usize) -> bool {
        true
    }
    fn skips_call(&self, _target: usize, _remaining: &mut usize) -> Result<bool, String> {
        Ok(false)
    }
    fn stops_operand_at(&self, _state: usize) -> bool {
        false
    }
    fn completes_decision_at(&self, _state: usize) -> bool {
        false
    }
}
struct NoRetention;
impl ClosureRetention for NoRetention {
    fn before_token_row(&self, _: &mut usize) -> Result<(), String> {
        Ok(())
    }
}
struct TemplateRetention;
impl ClosureRetention for TemplateRetention {
    fn before_token_row(&self, remaining: &mut usize) -> Result<(), String> {
        analysis_charge(remaining)
    }
}
struct ObservedTemplateRetention<'a>(Option<&'a AdjacentWorkObservation>);
impl ClosureRetention for ObservedTemplateRetention<'_> {
    fn charge(&self, remaining: &mut usize, category: AdjacentCharge) -> Result<(), String> {
        observed_analysis_charge(remaining, self.0, category)
    }
    fn before_token_row(&self, remaining: &mut usize) -> Result<(), String> {
        self.charge(remaining, AdjacentCharge::TemplateTokenRetention)
    }
}
struct AuthoredChoiceFollow {
    entry_stop: usize,
    eof: usize,
    decision_end: Option<usize>,
}

struct LocalChoiceEnd(usize);
impl ClosureRetention for LocalChoiceEnd {
    fn before_token_row(&self, remaining: &mut usize) -> Result<(), String> {
        analysis_charge(remaining)
    }
    fn completes_decision_at(&self, state: usize) -> bool {
        state == self.0
    }
    fn stops_operand_at(&self, state: usize) -> bool {
        state == self.0
    }
}
impl ClosureRetention for &AuthoredChoiceFollow {
    fn before_token_row(&self, _: &mut usize) -> Result<(), String> {
        Ok(())
    }
    fn includes_follow(&self, stop: usize, target: usize, followers: usize) -> bool {
        stop == self.entry_stop || target != self.eof || followers == 1
    }
    fn completes_decision_at(&self, state: usize) -> bool {
        self.decision_end == Some(state)
    }
}
struct UniformTokenPolicy {
    rules: BTreeMap<usize, usize>,
    guard_overapproximation: bool,
}

struct RequiredTokenPath {
    scopes: BTreeSet<usize>,
    has_calls: bool,
}

struct FullCallBoundaries<'g> {
    rules: BTreeMap<usize, (usize, bool)>,
    hidden: BTreeSet<&'g str>,
}

#[derive(Default)]
struct FullOperandBoundary {
    scopes: BTreeSet<usize>,
    authored_choices: Vec<usize>,
}

fn full_operand_follow_path(entry: usize) -> String {
    format!("@full-operand-follow/{entry}/recovery")
}

struct OperandMove {
    call: Option<usize>,
    successors: BTreeSet<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OperandProgress {
    RequiredToken,
    Nullable,
    BaseReturn,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum PredicateOperand {
    Consuming,
    MayBeEmpty,
    EntireNullableRepeat,
}
impl ClosureRetention for &UniformTokenPolicy {
    fn before_token_row(&self, _: &mut usize) -> Result<(), String> {
        Ok(())
    }
    fn includes_call(&self, target: usize) -> bool {
        self.rules.contains_key(&target)
    }
}
impl ClosureRetention for (&UniformTokenPolicy, usize) {
    fn before_token_row(&self, _: &mut usize) -> Result<(), String> {
        Ok(())
    }
    fn includes_call(&self, target: usize) -> bool {
        self.0.includes_call(target)
    }
    fn stops_operand_at(&self, state: usize) -> bool {
        state == self.1
    }
}
type ExplicitTokenPolicies<'g> = BTreeMap<usize, (usize, BTreeSet<&'g String>)>;
struct ScopedOperandFollow<'a>(&'a BTreeSet<usize>, usize);
impl ClosureRetention for ScopedOperandFollow<'_> {
    fn before_token_row(&self, _: &mut usize) -> Result<(), String> {
        Ok(())
    }
    fn includes_follow(&self, _: usize, target: usize, _: usize) -> bool {
        self.0.contains(&target)
    }
    fn stops_operand_at(&self, state: usize) -> bool {
        state == self.1
    }
}
struct ScopedOperandBoundary(Option<usize>);
impl ClosureRetention for ScopedOperandBoundary {
    fn before_token_row(&self, _: &mut usize) -> Result<(), String> {
        Ok(())
    }
    fn stops_operand_at(&self, state: usize) -> bool {
        self.0 == Some(state)
    }
}
struct StarterVisibility<'g> {
    stop: usize,
    token: &'g str,
    policies: &'g BTreeMap<usize, &'g [String]>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ScopedOpening<'g> {
    state: usize,
    hidden: &'g [String],
    head: &'g str,
    returns: Vec<(usize, Option<&'g [String]>)>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ScopedSuffix<'g> {
    state: usize,
    hidden: &'g [String],
    returns: Vec<(usize, Option<&'g [String]>)>,
}

enum ScopedSuffixStep<'g> {
    Exit,
    Tokens(BTreeSet<ScopedSuffix<'g>>),
    Unsupported,
}

fn hides_terminal(
    hidden: &[String],
    terminal: &str,
    remaining: &mut usize,
) -> Result<bool, String> {
    for name in hidden {
        analysis_charge(remaining)?;
        if name == terminal {
            return Ok(true);
        }
    }
    Ok(false)
}

fn resume_scoped_opening<'g>(
    pending: &mut Vec<ScopedOpening<'g>>,
    next: ScopedOpening<'g>,
    previous: Option<&[String]>,
    terminals: &BTreeSet<&'g str>,
    remaining: &mut usize,
) -> Result<(), String> {
    if let Some(previous) = previous
        && hides_terminal(previous, next.head, remaining)?
    {
        // Skipping stops at the first name visible under the old policy.
        for &head in terminals {
            analysis_charge(remaining)?;
            if !hides_terminal(previous, head, remaining)? {
                for _ in &next.returns {
                    analysis_charge(remaining)?;
                }
                pending.push(ScopedOpening {
                    head,
                    ..next.clone()
                });
            }
        }
    } else {
        pending.push(next);
    }
    Ok(())
}
impl ClosureRetention for StarterVisibility<'_> {
    fn before_token_row(&self, _: &mut usize) -> Result<(), String> {
        Ok(())
    }
    fn stops_operand_at(&self, state: usize) -> bool {
        state == self.stop
    }
    fn skips_call(&self, entry: usize, remaining: &mut usize) -> Result<bool, String> {
        self.policies.get(&entry).map_or(Ok(false), |hidden| {
            hides_terminal(hidden, self.token, remaining)
        })
    }
}
enum Reuse {
    None,
    Exact,
    Relative,
}

fn has_visible_starter(
    tokens: &BTreeSet<PredictionSymbol>,
    hidden: &[String],
    remaining: &mut usize,
) -> Result<bool, String> {
    for symbol in tokens {
        analysis_charge(remaining)?;
        let PredictionSymbol::Terminal(token) = symbol else {
            return Ok(true);
        };
        if !hides_terminal(hidden, token, remaining)? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Debug, Default)]
struct Closure {
    accepting: BTreeSet<usize>,
    returned: BTreeSet<usize>,
    completed_alternatives: BTreeSet<usize>,
    tokens: BTreeMap<PredictionSymbol, BTreeSet<AnalysisConfiguration>>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum PrefixStart<'graph> {
    Token(&'graph PredictionSymbol),
    ReturningCall(usize),
    RecursiveCall(usize),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PrefixReturn {
    entry: usize,
    follow: usize,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PrefixCursor {
    state: usize,
    returns: Vec<PrefixReturn>,
    callers: Vec<usize>,
    predicate_hidden: bool,
}

impl PrefixCursor {
    fn same_position(&self, other: &Self) -> bool {
        self.state == other.state && self.returns == other.returns && self.callers == other.callers
    }

    fn shares_caller_context(&self, other: &Self) -> bool {
        self.callers.starts_with(&other.callers) || other.callers.starts_with(&self.callers)
    }
}

type PrefixFrontier<'graph> = Vec<(PrefixStart<'graph>, PrefixCursor)>;
struct ContinuationQualification {
    entry: usize,
    guard: ContinuationGuard,
    tokens: BTreeSet<PredictionSymbol>,
    scope: Option<ScopedPredicate>,
}
enum PredicateScope {
    Inherited,
    Scoped(ScopedPredicate),
    Unsupported,
}
#[derive(Default)]
struct ScopedOperandChoices {
    local: BTreeMap<usize, ScopedDecision>,
    follow: BTreeSet<usize>,
}
struct CheckedContinuationGuard {
    alternative: usize,
    body: usize,
    recursive_overlap: bool,
}

#[derive(Clone, Copy)]
struct PrefixBoundary {
    owner: usize,
    // A missing stop allows the walk to follow the enclosing continuation.
    stop: Option<usize>,
    expand_recursive_calls: bool,
}

struct PrefixCall {
    recursive: bool,
    returned: bool,
    can_expand: bool,
}

type CycleEntry = (usize, bool);

struct PrefixWitnesses {
    calls: BTreeMap<usize, PrefixCall>,
    overlapping_cycles: BTreeMap<(CycleEntry, CycleEntry), bool>,
    cycle_work: usize,
}

impl Default for PrefixWitnesses {
    fn default() -> Self {
        Self {
            calls: BTreeMap::new(),
            overlapping_cycles: BTreeMap::new(),
            cycle_work: 2000,
        }
    }
}

pub(in crate::grammar) const RECURSIVE_PREFIX_CONFLICT: &str =
    "Parser prediction cannot distinguish recursive alternatives";

pub(super) enum BacktrackingPrefixSelection {
    Selected {
        alternative: usize,
        token: Option<usize>,
    },
    Mismatch(usize),
    GuardedJoin {
        stop: usize,
        candidates: BTreeSet<usize>,
    },
    Inconclusive,
}

impl ParserPrediction {
    // All branches of a guarded whole-call choice return to this exact
    // occurrence. Once competing branches arrive together, their shared
    // caller syntax cannot change which branch supplied the value.
    pub(super) fn bind_guarded_local_choice(
        &mut self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some(occurrence) = path.strip_suffix("/choice") else {
            return Ok(false);
        };
        let Some(decision) = self.decisions.get(path) else {
            return Ok(false);
        };
        let [first, _, ..] = decision.entries.as_slice() else {
            return Ok(false);
        };
        let Some(&end) = self
            .decisions
            .get(&format!("{occurrence}/recovery"))
            .and_then(|boundary| boundary.entries.get(1))
        else {
            return Ok(false);
        };
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[*first].edges.as_slice()
        else {
            return Ok(false);
        };
        if *stop != end
            || !matches!(self.states[*target].edges.as_slice(), [Edge::Call { follow, .. }] if *follow == end)
        {
            return Ok(false);
        }
        let guarded = self.ordered_guard_alternatives(decision, || analysis_charge(remaining))?;
        if guarded.len() != 1 || !guarded.contains(&0) {
            return Ok(false);
        }
        self.bind_ordered_local_join(path, end, remaining)
    }

    // A single-token optional prefix and its exit can both reach the separator
    // after a required operand. The optional takes its body on an exact tie.
    pub(super) fn bind_optional_local_join(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some((rule, offset)) = path
            .strip_suffix("/repeat")
            .and_then(|p| p.rsplit_once("/s"))
        else {
            return Ok(false);
        };
        let Some(owner) = rule
            .strip_prefix("rule/")
            .and_then(|name| grammar.rules.get(name))
        else {
            return Ok(false);
        };
        let (Ok(offset), super::super::Kind::Sequence(items)) =
            (offset.parse::<usize>(), &owner.body.kind)
        else {
            return Ok(false);
        };
        let Some([optional, following @ ..]) = items.get(offset..) else {
            return Ok(false);
        };
        if optional.cardinality != '?' {
            return Ok(false);
        }
        let Some(separator) = following
            .iter()
            .take_while(|item| item.cardinality == '1')
            .position(|item| matches!(item.kind, super::super::Kind::Literal(_)))
        else {
            return Ok(false);
        };
        let Some(decision) = self.decisions.get(path) else {
            return Ok(false);
        };
        let [body, skipped] = decision.entries.as_slice() else {
            return Ok(false);
        };
        let guarded_optional = super::super::visible_entry_guard(optional);
        let qualified_prefix = match self.states[*skipped].edges.as_slice() {
            [Edge::Full { scope: None, .. }] => !guarded_optional,
            [Edge::Call { .. }] => {
                guarded_optional
                    && matches!(
                        self.states[*body].edges.as_slice(),
                        [Edge::Full { scope: None, .. }]
                    )
            }
            _ => false,
        };
        if decision.exit != Some(1) || !qualified_prefix {
            return Ok(false);
        }
        let Some(&end) = self
            .decisions
            .get(&format!("{rule}/s{}/recovery", offset + 1 + separator))
            .and_then(|boundary| boundary.entries.get(1))
        else {
            return Ok(false);
        };
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let (tokens, reached) = self.prefix_frontier(
            [(*body, Vec::new())],
            entry_end,
            Some(*skipped),
            true,
            remaining,
        )?;
        if tokens.is_empty() || reached.contains(&(*skipped, Vec::new())) {
            return Ok(false);
        }
        for positions in tokens.into_values() {
            let (next, reached) =
                self.prefix_frontier(positions, entry_end, Some(*skipped), true, remaining)?;
            if !next.is_empty() || !reached.contains(&(*skipped, Vec::new())) {
                return Ok(false);
            }
        }
        if !self.bind_ordered_local_join(path, end, remaining)? {
            return Ok(false);
        }
        // The local proof covers the overlapping prefixes up to their join.
        // They no longer require a recursive first-token commitment.
        self.recursive_decisions.remove(path);
        Ok(true)
    }

    pub(in crate::grammar) fn bind_guarded_recursive_optional_joins(
        &mut self,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        // Full predicates can discharge admission even when the optional
        // body still needs a local follow check during execution.
        let candidates: Vec<_> = self
            .recursive_decisions
            .iter()
            .filter(|path| {
                self.decisions.get(*path).is_some_and(|decision| {
                    decision.exit.is_some()
                        && decision.entries.first().is_some_and(|entry| {
                            matches!(
                                self.states[*entry].edges.as_slice(),
                                [Edge::Full { scope: None, .. }]
                            )
                        })
                })
            })
            .cloned()
            .collect();
        for path in candidates {
            analysis_charge(remaining)?;
            self.bind_optional_local_join(&path, grammar, remaining)?;
        }
        Ok(())
    }

    fn bind_ordered_local_join(
        &mut self,
        path: &str,
        end: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let decision = self.decisions.get(path).ok_or("Missing local choice")?;
        let allowance = (*remaining).min(20_000);
        let mut work = allowance;
        let proof = self.prove_ordered_local_join(decision, end, &mut work);
        *remaining -= allowance - work;
        match proof {
            Ok(false) => return Ok(false),
            Err(error) if error == "Grammar prediction budget exceeded" && work == 0 => {
                return Ok(false);
            }
            Err(error) => return Err(error),
            Ok(true) => {}
        }
        let first = decision.entries[0];
        self.states[first].ordered_choice = true;
        self.decisions.insert(
            ordered_choice_boundary_path(first),
            super::Decision {
                entries: vec![end],
                exit: None,
            },
        );
        Ok(true)
    }

    fn prove_ordered_local_join(
        &self,
        decision: &super::Decision,
        end: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let initial: BTreeSet<_> = decision
            .entries
            .iter()
            .enumerate()
            .map(|(alternative, &state)| AnalysisConfiguration {
                state,
                alternative,
                calls: Vec::new(),
            })
            .collect();
        let mut pending = VecDeque::from([initial]);
        let mut visited = BTreeSet::new();
        let mut shared_guarded_finish = false;
        let mut at_entry = true;
        while let Some(rows) = pending.pop_front() {
            analysis_charge(remaining)?;
            if rows
                .first()
                .is_none_or(|first| rows.iter().all(|row| row.alternative == first.alternative))
                || !visited.insert(rows.clone())
            {
                continue;
            }
            let closure = self.proof_closure_with_retention(
                rows,
                true,
                remaining,
                self.call_depth(),
                true,
                LocalChoiceEnd(end),
            )?;
            if !closure.returned.is_empty() || !closure.accepting.is_empty() {
                return Ok(false);
            }
            let finished = &closure.completed_alternatives;
            if std::mem::take(&mut at_entry) && !finished.is_empty() {
                return Ok(false);
            }
            if !finished.is_empty() {
                if closure
                    .tokens
                    .values()
                    .flatten()
                    .any(|row| !finished.contains(&row.alternative))
                {
                    return Ok(false);
                }
                if finished.len() > 1 && (finished.len() != 2 || !finished.contains(&0)) {
                    return Ok(false);
                }
                shared_guarded_finish |= finished.len() == 2;
            }
            pending.extend(closure.tokens.into_values());
        }
        Ok(shared_guarded_finish)
    }
    // Syntax-only lookahead can select an arm before backtracking is needed.
    // Follow authored continuations after a rule returns. Restore the cursor
    // before leaving the probe so recovery starts with the selected arm.
    pub(super) fn select_backtracking_prefix(
        &self,
        decision: &super::Decision,
        boundary: super::backtracking::BacktrackingPrefix,
        input: &mut impl super::PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<BacktrackingPrefixSelection, String> {
        let checkpoint = input.checkpoint()?;
        let mark = input.lookahead_mark();
        super::charge(remaining)?;
        let selected = (|| {
            let mut rows = BTreeSet::new();
            for (alternative, &state) in decision.entries.iter().enumerate() {
                super::charge(remaining)?;
                rows.insert(AnalysisConfiguration {
                    state,
                    alternative,
                    calls: Vec::new(),
                });
            }
            let mut analysis = super::super::GrammarAnalysisWorkBudget::default().units();
            let follow = AuthoredChoiceFollow {
                entry_stop: boundary.root_stop,
                eof: boundary.eof,
                decision_end: boundary.guarded_join,
            };
            for inspected in 0..boundary.limit.unwrap_or(usize::MAX) {
                let work = self.predicate_proof_work(
                    remaining,
                    &mut analysis,
                    "Backtracking lookahead requires a finite shared prediction work budget",
                )?;
                let mut closure = match self.proof_closure_with_retention(
                    rows,
                    true,
                    work,
                    self.call_depth(),
                    false,
                    &follow,
                ) {
                    Ok(closure) => closure,
                    Err(error) if *work > 0 && error == "Grammar prediction budget exceeded" => {
                        return Ok(BacktrackingPrefixSelection::Inconclusive);
                    }
                    Err(error) if error == "Caller FOLLOW context required" => {
                        return Ok(BacktrackingPrefixSelection::Inconclusive);
                    }
                    Err(error) => return Err(error),
                };
                if let Some(stop) = boundary.guarded_join
                    && closure.completed_alternatives.len() == decision.entries.len()
                {
                    // The rest of the caller cannot distinguish branches
                    // that completed the same choice. Probe from its start
                    // using each callee's actual hidden-token policy.
                    return Ok(BacktrackingPrefixSelection::GuardedJoin {
                        stop,
                        candidates: closure.completed_alternatives,
                    });
                }
                if !closure.returned.is_empty() || !closure.accepting.is_empty() {
                    return Ok(BacktrackingPrefixSelection::Inconclusive);
                }
                let Some(symbol) =
                    super::runtime_work_read(input, remaining, "backtracking_prefix")?
                else {
                    return Ok(BacktrackingPrefixSelection::Inconclusive);
                };
                let Some(next) = closure.tokens.remove(&symbol) else {
                    // An early syntax-only failure can still be explained by
                    // caller or hidden-token context during scoped prediction.
                    if boundary.limit == Some(inspected + 1)
                        && let Some(position) =
                            input.replay_position().and_then(|end| end.checked_sub(1))
                    {
                        return Ok(BacktrackingPrefixSelection::Mismatch(position));
                    }
                    return Ok(BacktrackingPrefixSelection::Inconclusive);
                };
                if let Some(first) = next.first() {
                    let mut unique = true;
                    for row in &next {
                        super::charge(remaining)?;
                        unique &= row.alternative == first.alternative;
                    }
                    if unique {
                        return Ok(BacktrackingPrefixSelection::Selected {
                            alternative: first.alternative,
                            token: boundary
                                .limit
                                .and_then(|_| input.replay_position()?.checked_sub(1)),
                        });
                    }
                }
                rows = next;
            }
            Ok(BacktrackingPrefixSelection::Inconclusive)
        })();
        input.rewind(checkpoint)?;
        if let Some(mark) = mark {
            input.restore_lookahead(mark);
        }
        selected
    }
    pub(in crate::grammar) fn check_shared_recursive_prefix(
        &self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let Some((owner, _)) = path.strip_prefix("rule/").and_then(|p| p.split_once('/')) else {
            return Ok(());
        };
        let &(rule_start, rule_end) = self.rules.get(owner).ok_or("Unknown decision owner")?;
        let decision = self
            .decisions
            .get(path)
            .ok_or("Unknown parser prediction decision")?;
        let stop = if let Some(occurrence) = path.strip_suffix("/choice") {
            let [_, stop] = self
                .decisions
                .get(&format!("{occurrence}/recovery"))
                .ok_or("Missing parser choice boundary")?
                .entries
                .as_slice()
            else {
                return Err("Invalid parser choice boundary".into());
            };
            *stop
        } else if path.ends_with("/repeat") {
            // The exit alternative starts in the owning rule's continuation.
            rule_end
        } else {
            return Ok(());
        };
        let boundary = PrefixBoundary {
            owner: rule_start,
            stop: Some(stop),
            expand_recursive_calls: false,
        };
        self.check_recursive_prefixes(&decision.entries, boundary, remaining)?;
        if stop == rule_end && self.states[rule_end].follow.is_empty() {
            return Ok(());
        }
        // One branch can reach the join before the other. Compare the rest of
        // the rule and its callers while both alternatives are still viable.
        // Leave work for deferred prediction when this extra walk is inconclusive.
        let allowance = (*remaining).min(2000);
        let mut search_work = allowance;
        let continuation = PrefixBoundary {
            stop: None,
            ..boundary
        };
        let result = (|| {
            self.check_recursive_prefixes(&decision.entries, continuation, &mut search_work)?;
            if let Some(occurrence) = path.strip_suffix("/choice")
                && let Some((_, _, expression)) =
                    super::super::nullable_repetition::prefix_source_occurrence_with_work(
                        grammar,
                        occurrence,
                        &mut search_work,
                    )?
                && let super::super::Kind::Alternative(items) = &expression.kind
                && !items.iter().any(super::super::visible_entry_guard)
            {
                for item in items {
                    if super::super::first_sets::analyze_with_remaining(
                        item,
                        grammar,
                        0,
                        &mut search_work,
                    )?
                    .1
                    {
                        // An empty branch can expose its caller's call where
                        // the other branch spells out the same prefix.
                        return self.check_recursive_prefixes(
                            &decision.entries,
                            PrefixBoundary {
                                expand_recursive_calls: true,
                                ..continuation
                            },
                            &mut search_work,
                        );
                    }
                }
            }
            Ok(())
        })();
        *remaining -= allowance - search_work;
        match result {
            Err(error) if search_work == 0 && error == "Grammar prediction budget exceeded" => {
                Ok(())
            }
            outcome => outcome,
        }
    }

    fn check_recursive_prefixes(
        &self,
        entries: &[usize],
        boundary: PrefixBoundary,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let mut prefixes = BTreeMap::<_, Vec<(usize, PrefixCursor)>>::new();
        let mut recursive_prefixes: Vec<(usize, usize, PrefixCursor)> = Vec::new();
        let mut witnesses = PrefixWitnesses::default();
        for (alternative, &entry) in entries.iter().enumerate() {
            let frontier = self.recursive_prefix_frontier(
                PrefixCursor {
                    state: entry,
                    returns: Vec::new(),
                    callers: Vec::new(),
                    predicate_hidden: false,
                },
                boundary,
                None,
                &mut witnesses,
                remaining,
            )?;
            for (head, cursor) in frontier {
                if let PrefixStart::RecursiveCall(target) = head {
                    for (other_alternative, other_target, other) in &recursive_prefixes {
                        analysis_charge(remaining)?;
                        if *other_alternative != alternative
                            && !other.same_position(&cursor)
                            && other.shares_caller_context(&cursor)
                            && self.recursive_prefixes_overlap(
                                (*other_target, other.predicate_hidden),
                                (target, cursor.predicate_hidden),
                                boundary,
                                &mut witnesses,
                                remaining,
                            )?
                        {
                            return Err(RECURSIVE_PREFIX_CONFLICT.into());
                        }
                    }
                    recursive_prefixes.push((alternative, target, cursor));
                    continue;
                }
                let earlier = prefixes.entry(head).or_default();
                for &(other_alternative, ref other) in earlier.iter() {
                    analysis_charge(remaining)?;
                    if other_alternative == alternative
                        || other.same_position(&cursor)
                        || !other.shares_caller_context(&cursor)
                    {
                        continue;
                    }
                    if self.shared_recursive_prefix(
                        (other.clone(), cursor.clone()),
                        boundary,
                        &mut witnesses,
                        remaining,
                    )? {
                        return Err(RECURSIVE_PREFIX_CONFLICT.into());
                    }
                }
                earlier.push((alternative, cursor));
            }
        }
        Ok(())
    }

    // A leading predicate can decide a recursive overlap caused by
    // taking the nullable alternative and continuing beyond the join.
    pub(super) fn admit_continuation_guard(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some(occurrence) = path.strip_suffix("/choice") else {
            return Ok(false);
        };
        let (Some(decision), Some(boundary)) = (
            self.decisions.get(path),
            self.decisions.get(&format!("{occurrence}/recovery")),
        ) else {
            return Ok(false);
        };
        let [_, join] = boundary.entries.as_slice() else {
            return Ok(false);
        };
        if decision.entries.len() < 2 {
            return Ok(false);
        }
        let join = *join;
        let guards: Vec<_> = decision
            .entries
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(index, entry)| match self.states[entry].edges.as_slice() {
                [Edge::First { target, .. } | Edge::Full { target, .. }] => Some((index, *target)),
                _ => None,
            })
            .collect();
        if guards.is_empty() {
            return Ok(false);
        }
        let allowance = (*remaining).min(2000);
        let mut work = allowance;
        let result = (|| {
            let Some((owner, _, expression)) =
                super::super::nullable_repetition::prefix_source_occurrence_with_work(
                    grammar, occurrence, &mut work,
                )?
            else {
                return Ok(None);
            };
            let super::super::Kind::Alternative(items) = &expression.kind else {
                return Ok(None);
            };
            if items.len() != decision.entries.len() {
                return Ok(None);
            }
            let mut fallback_index = None;
            for (index, alternative) in items.iter().enumerate() {
                analysis_charge(&mut work)?;
                if guards
                    .binary_search_by_key(&index, |&(index, _)| index)
                    .is_ok()
                    || !super::super::first_sets::analyze_with_remaining(
                        alternative,
                        grammar,
                        0,
                        &mut work,
                    )?
                    .1
                {
                    continue;
                }
                if fallback_index.replace(index).is_some()
                    || super::super::visible_entry_guard(alternative)
                {
                    return Ok(None);
                }
            }
            let Some(fallback_index) = fallback_index else {
                return Ok(None);
            };
            let &(start, _) = self.rules.get(owner).ok_or("Unknown decision owner")?;
            let boundary = PrefixBoundary {
                owner: start,
                stop: None,
                expand_recursive_calls: true,
            };
            let mut checked_guards = Vec::new();
            for &(index, body) in &guards {
                let guarded = &items[index];
                // Compare the whole alternative for overlap. The runtime
                // evaluates the predicate up to its own authored stop.
                if guarded.cardinality != '1' || !super::super::visible_entry_guard(guarded) {
                    return Ok(None);
                }
                let recursive_overlap =
                    match self.check_recursive_prefixes(&[body, join], boundary, &mut work) {
                        Err(error) if error == RECURSIVE_PREFIX_CONFLICT => true,
                        Ok(()) => false,
                        Err(error) => return Err(error),
                    };
                checked_guards.push(CheckedContinuationGuard {
                    alternative: index,
                    body,
                    recursive_overlap,
                });
            }
            if !checked_guards.iter().any(|guard| guard.recursive_overlap) {
                return Ok(None);
            }
            self.continuation_guard_tokens(
                (start, join),
                (&decision.entries, &checked_guards, fallback_index),
                grammar,
                &mut work,
            )
        })();
        *remaining -= allowance - work;
        match result {
            Err(error) if error == "Grammar prediction budget exceeded" => Ok(false),
            Ok(Some(guards)) => {
                for ContinuationQualification {
                    entry,
                    guard,
                    tokens,
                    scope,
                } in guards
                {
                    if !tokens.is_empty() {
                        self.first_guards
                            .insert(continuation_guard_path(entry), tokens);
                    }
                    self.states[entry].continuation_guard = Some(guard);
                    if let Some(scope) = scope {
                        let [Edge::Full { scope: operand, .. }] =
                            self.states[entry].edges.as_mut_slice()
                        else {
                            return Err("Scoped predicate lacks its operand".into());
                        };
                        *operand = Some(Box::new(scope));
                    }
                }
                Ok(true)
            }
            Err(error)
                if matches!(
                    error.as_str(),
                    "Full-predicate shared-prefix proof requires explicit overapproximation"
                        | "Guarded shared-prefix proof remains unsupported"
                        | "Incompatible token policy in shared-prefix proof"
                ) =>
            {
                Ok(false)
            }
            Ok(None) => Ok(false),
            Err(error) => Err(error),
        }
    }

    // The predicate resolves only its overlap with the nullable branch.
    // Additional alternatives must be distinguished from that pair by their
    // first tokens. On a shared sibling token, the earlier alternative wins.
    fn continuation_guard_tokens(
        &self,
        (owner, join): (usize, usize),
        (entries, guards, fallback_index): (&[usize], &[CheckedContinuationGuard], usize),
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<Option<Vec<ContinuationQualification>>, String> {
        let (policy, explicit) = self.scoped_token_policies(grammar, remaining)?;
        let mut scopes = Vec::new();
        for guard in guards {
            let entry = entries[guard.alternative];
            let scope = match self.scoped_predicate_operand(
                entry,
                &policy,
                &explicit,
                PredicateOperand::Consuming,
                remaining,
            )? {
                PredicateScope::Inherited => None,
                PredicateScope::Scoped(scope) => Some(scope),
                PredicateScope::Unsupported => return Ok(None),
            };
            scopes.push(scope);
        }
        if let ([guard], [None]) = (guards, scopes.as_slice())
            && guard.alternative < fallback_index
            && entries.len() == 2
        {
            return Ok(Some(vec![ContinuationQualification {
                entry: entries[guard.alternative],
                guard: ContinuationGuard::Leading,
                tokens: BTreeSet::new(),
                scope: None,
            }]));
        }
        if !policy.rules.contains_key(&owner) {
            return Ok(None);
        }
        let continuation = self.continuation_first_tokens(join, &policy, remaining)?;
        let mut guarded = BTreeSet::new();
        let mut earlier_guards = Vec::new();
        let mut admitted = Vec::new();
        let mut overlapping_tokens = BTreeSet::new();
        let mut other_guard_tokens = BTreeSet::new();
        for (
            &CheckedContinuationGuard {
                alternative: index,
                body,
                recursive_overlap,
            },
            scope,
        ) in guards.iter().zip(scopes)
        {
            let entry = entries[index];
            let tokens = match &scope {
                Some(scope) => scope.first.clone(),
                None => self.continuation_first_tokens(body, &policy, remaining)?,
            };
            if tokens.is_empty() {
                return Ok(None);
            }
            if recursive_overlap {
                overlapping_tokens.extend(tokens.iter().cloned());
            } else {
                other_guard_tokens.extend(tokens.iter().cloned());
            }
            for (other, other_tokens, other_scoped) in &earlier_guards {
                analysis_charge(remaining)?;
                if tokens.is_disjoint(other_tokens) {
                    continue;
                }
                // Overlapping token operands can commit in authored order
                // before the nullable branch. A later guard can also be
                // masked by the nullable branch on every shared first token.
                let nullable_owns_overlap = || {
                    tokens.intersection(other_tokens).all(|symbol| {
                        *symbol != PredictionSymbol::End && continuation.contains(symbol)
                    })
                };
                if !self.full_predicates_have_distinct_keywords(entry, *other, remaining)?
                    && !((index < fallback_index || nullable_owns_overlap())
                        && self.ordered_token_predicates(
                            [(*other, *other_scoped), (entry, scope.is_some())],
                            &policy,
                            remaining,
                        )?)
                {
                    return Ok(None);
                }
            }
            let (policy, selected) = if index < fallback_index {
                (ContinuationGuard::Leading, BTreeSet::new())
            } else {
                // Earlier nullable branches own the first tokens supplied
                // by their authored continuations.
                let shared: BTreeSet<_> = tokens
                    .intersection(&continuation)
                    .filter(|symbol| **symbol != PredictionSymbol::End)
                    .cloned()
                    .collect();
                if shared.is_empty() {
                    return Ok(None);
                }
                if scope.is_some()
                    && self
                        .continuation_first_tokens(entries[fallback_index], &policy, remaining)?
                        .intersection(&tokens)
                        .any(|token| !shared.contains(token))
                {
                    return Ok(None);
                }
                (ContinuationGuard::Shadowed, shared)
            };
            guarded.extend(tokens.iter().cloned());
            earlier_guards.push((entry, tokens, scope.is_some()));
            admitted.push(ContinuationQualification {
                entry,
                guard: policy,
                tokens: selected,
                scope,
            });
        }
        // A guard whose branch has no recursive conflict still participates
        // in this decision on tokens shared with a conflicting guard.
        if !other_guard_tokens.is_subset(&overlapping_tokens) {
            return Ok(None);
        }
        let mut priorities: BTreeMap<usize, BTreeSet<PredictionSymbol>> = BTreeMap::new();
        if entries.len() > 2 {
            let mut paired =
                self.continuation_first_tokens(entries[fallback_index], &policy, remaining)?;
            paired.extend(guarded.iter().cloned());
            let mut token_owners = BTreeMap::new();
            for (index, &entry) in entries.iter().enumerate() {
                if index == fallback_index
                    || guards
                        .binary_search_by_key(&index, |guard| guard.alternative)
                        .is_ok()
                {
                    continue;
                }
                let tokens = self.continuation_first_tokens(entry, &policy, remaining)?;
                if tokens.is_empty() || !paired.is_disjoint(&tokens) {
                    return Ok(None);
                }
                let mut selectable = false;
                for token in tokens {
                    match token_owners.entry(token) {
                        std::collections::btree_map::Entry::Vacant(owner) => {
                            owner.insert(entry);
                            selectable = true;
                        }
                        std::collections::btree_map::Entry::Occupied(owner) => {
                            priorities
                                .entry(*owner.get())
                                .or_default()
                                .insert(owner.key().clone());
                        }
                    }
                }
                if !selectable {
                    return Err(
                        "Parser prediction cannot select a fully shadowed alternative".into(),
                    );
                }
            }
        }
        admitted.extend(
            priorities
                .into_iter()
                .map(|(entry, tokens)| ContinuationQualification {
                    entry,
                    guard: ContinuationGuard::Preferred,
                    tokens,
                    scope: None,
                }),
        );
        Ok(Some(admitted))
    }

    fn continuation_first_tokens(
        &self,
        state: usize,
        policy: &UniformTokenPolicy,
        remaining: &mut usize,
    ) -> Result<BTreeSet<PredictionSymbol>, String> {
        self.proof_closure_with_retention(
            [AnalysisConfiguration {
                state,
                alternative: 0,
                calls: Vec::new(),
            }]
            .into(),
            policy.guard_overapproximation,
            remaining,
            self.call_depth(),
            false,
            policy,
        )
        .map(|closure| closure.tokens.into_keys().collect())
    }

    fn scoped_token_policies<'g>(
        &self,
        grammar: &'g super::Grammar,
        remaining: &mut usize,
    ) -> Result<(UniformTokenPolicy, ExplicitTokenPolicies<'g>), String> {
        let mut global = BTreeSet::new();
        for token in grammar.hidden.iter().flatten() {
            analysis_charge(remaining)?;
            global.insert(token);
        }
        let mut inherited = BTreeMap::new();
        let mut explicit = BTreeMap::new();
        for (name, &(entry, stop)) in &self.rules {
            analysis_charge(remaining)?;
            let rule = grammar.rules.get(name).ok_or("Unknown prediction rule")?;
            let Some(hidden) = &rule.hidden else {
                inherited.insert(entry, stop);
                continue;
            };
            let mut local = BTreeSet::new();
            for token in hidden {
                analysis_charge(remaining)?;
                local.insert(token);
            }
            explicit.insert(entry, (stop, local));
        }
        // An inherited rule can be entered from an explicitly scoped
        // caller. Admit redundant overrides only when every possible
        // incoming policy yields the same visible token stream.
        if explicit.values().all(|(_, hidden)| *hidden == global) {
            inherited.extend(explicit.iter().map(|(&entry, &(stop, _))| (entry, stop)));
        }
        let policy = UniformTokenPolicy {
            rules: inherited,
            guard_overapproximation: false,
        };
        Ok((policy, explicit))
    }

    pub(in crate::grammar) fn bind_scoped_decision_predicates(
        &mut self,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if !grammar.rules.values().any(|rule| rule.hidden.is_some()) {
            return Ok(());
        }
        let mut entries = Vec::new();
        for (path, decision) in &self.decisions {
            analysis_charge(remaining)?;
            let alternatives = if path.ends_with("/choice") && decision.exit.is_none() {
                decision.entries.as_slice()
            } else if let [enter, _] = decision.entries.as_slice()
                && path.ends_with("/repeat")
                && decision.exit == Some(1)
            {
                std::slice::from_ref(enter)
            } else {
                continue;
            };
            for &entry in alternatives {
                analysis_charge(remaining)?;
                if matches!(
                    self.states[entry].edges.as_slice(),
                    [Edge::Full { scope: None, .. }]
                ) {
                    entries.push(entry);
                }
            }
        }
        if entries.is_empty() {
            return Ok(());
        }
        let (policy, explicit) = self.scoped_token_policies(grammar, remaining)?;
        for entry in entries {
            let allowance = (*remaining).min(2000);
            let mut work = allowance;
            let scope = self.scoped_predicate_operand(
                entry,
                &policy,
                &explicit,
                PredicateOperand::MayBeEmpty,
                &mut work,
            );
            *remaining -= allowance - work;
            match scope {
                Ok(PredicateScope::Scoped(plan)) => {
                    let [Edge::Full { scope, .. }] = self.states[entry].edges.as_mut_slice() else {
                        return Err("Scoped decision lacks its full predicate".into());
                    };
                    *scope = Some(Box::new(plan));
                }
                Ok(PredicateScope::Inherited | PredicateScope::Unsupported) => {}
                Err(error) if error == "Grammar prediction budget exceeded" => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    pub(in crate::grammar) fn bind_scoped_empty_repeats(
        &mut self,
        grammar: &super::Grammar,
        paths: &BTreeSet<String>,
        remaining: &mut usize,
    ) -> Result<BTreeSet<String>, String> {
        if paths.is_empty() {
            return Ok(BTreeSet::new());
        }
        let (policy, explicit) = self.scoped_token_policies(grammar, remaining)?;
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let mut local_decisions = BTreeMap::new();
        let mut bound = paths.clone();
        let mut called_choices = Vec::new();
        for path in paths {
            analysis_charge(remaining)?;
            let Some(decision) = self.decisions.get(path) else {
                return Err("Missing nullable repeat decision".into());
            };
            let [entry, _] = decision.entries.as_slice() else {
                return Err("Missing nullable repeat entry and exit".into());
            };
            let entry = *entry;
            let PredicateScope::Scoped(mut plan) = self.scoped_predicate_operand(
                entry,
                &policy,
                &explicit,
                PredicateOperand::EntireNullableRepeat,
                remaining,
            )?
            else {
                return Err("Nullable repetitions are unsupported".into());
            };
            if decision.exit != Some(1) || !plan.nullable {
                return Err("Missing scoped nullable repeat proof".into());
            }
            if let [Edge::Full { target, stop, .. }] = self.states[entry].edges.as_slice()
                && let [
                    Edge::Call {
                        target: callee,
                        follow,
                    },
                ] = self.states[*target].edges.as_slice()
                && follow == stop
            {
                called_choices.push((*callee, entry));
            }
            let occurrence = path.strip_suffix("/repeat").ok_or("Invalid repeat path")?;
            let mut work = Some(*remaining);
            let continuation =
                self.continuation_symbols(occurrence, &[], Some(entry_end), &mut work);
            *remaining = work.unwrap_or(0);
            let continuation = continuation?;
            if continuation.len() == 1
                && self
                    .first_guards
                    .get(occurrence)
                    .is_some_and(BTreeSet::is_empty)
            {
                let (_, _, expression) =
                    super::super::nullable_repetition::prefix_source_occurrence_with_work(
                        grammar, path, remaining,
                    )?
                    .ok_or("Missing empty first-token repeat source")?;
                let (first, _) = super::super::first_sets::analyze_with_remaining(
                    expression, grammar, 0, remaining,
                )?;
                if first.len() == 1
                    && let Some(symbol) = first.first()
                    && continuation.contains(&super::prediction_symbol_from_first(symbol)?)
                {
                    return Err("Ambiguous continuation of a guarded optional repetition".into());
                }
            }
            for (&state, local) in &plan.scoped_decisions {
                analysis_charge(remaining)?;
                for _ in &local.tokens {
                    analysis_charge(remaining)?;
                }
                local_decisions.insert(state, local.clone());
            }
            // Replay a proved choice inside this inline operand. Decisions
            // reached through calls can also execute outside the repeat.
            let prefix = format!("{occurrence}/");
            for (choice, decision) in self.decisions.range(prefix.clone()..) {
                analysis_charge(remaining)?;
                if !choice.starts_with(&prefix) {
                    break;
                }
                if let Some(base) = choice.strip_suffix("/choice")
                    && let Some(recovery) = self.decisions.get(&format!("{base}/recovery"))
                    && let [start, _] = recovery.entries.as_slice()
                    && let Some(local) = plan.scoped_decisions.get(start)
                    && decision.exit.is_none()
                    && decision.entries.contains(&local.fallback)
                    && decision
                        .entries
                        .iter()
                        .all(|&entry| self.states[entry].continuation_guard.is_none())
                {
                    let mut by_entry = BTreeMap::<usize, BTreeSet<PredictionSymbol>>::new();
                    for (token, &entry) in &local.tokens {
                        analysis_charge(remaining)?;
                        by_entry.entry(entry).or_default().insert(token.clone());
                    }
                    for &entry in &decision.entries {
                        analysis_charge(remaining)?;
                        self.first_guards.insert(
                            continuation_guard_path(entry),
                            by_entry.remove(&entry).unwrap_or_default(),
                        );
                        self.states[entry].continuation_guard =
                            Some(ContinuationGuard::ScopedChoice {
                                fallback: entry == local.fallback,
                            });
                    }
                    bound.insert(choice.clone());
                    plan.productive_repeat = true;
                }
            }
            if !plan.productive_repeat {
                for token in continuation {
                    analysis_charge(remaining)?;
                    plan.first.insert(token);
                }
            }
            plan.entire_empty_repeat = true;
            let [Edge::Full { scope, .. }] = self.states[entry].edges.as_mut_slice() else {
                return Err("Scoped repeat lacks its whole full predicate".into());
            };
            *scope = Some(Box::new(plan));
        }

        // An entire operand call can qualify the called rule's leading choice.
        // Its consuming branches keep the proved starters. Its nullable arm
        // also considers the continuations of the authored calls.
        for (callee, repeat_entry) in called_choices {
            let mut rule = None;
            for (name, &(start, stop)) in &self.rules {
                analysis_charge(remaining)?;
                if start == callee {
                    rule = grammar.rules.get(name).map(|rule| (rule, start, stop));
                    break;
                }
            }
            // A forwarding rule preserves the called operand's decision.
            // The scoped proof below still has to contain that exact choice.
            while let Some((current, start, stop)) = rule {
                let body = &current.body;
                if body.cardinality != '1' {
                    break;
                }
                let target =
                    if let Some(target) = self.forwarding_guard_target(start, stop, remaining)? {
                        let mut next = None;
                        for (name, &(start, stop)) in &self.rules {
                            analysis_charge(remaining)?;
                            if start == target {
                                next = grammar.rules.get(name).map(|rule| (rule, start, stop));
                                break;
                            }
                        }
                        rule = next;
                        continue;
                    } else if !body.first_set_predicated {
                        super::super::guarded_repeat::target(&body.kind)
                    } else {
                        None
                    };
                let Some(target) = target else {
                    break;
                };
                analysis_charge(remaining)?;
                rule = grammar
                    .rules
                    .get(target)
                    .zip(self.rules.get(target))
                    .map(|(rule, &(start, stop))| (rule, start, stop));
            }
            let Some((choice, branches)) = rule
                .and_then(|(rule, _, _)| super::super::guarded_repeat::nullable_choice(&rule.body))
            else {
                continue;
            };
            let Some(path) = choice.prediction_path.as_deref() else {
                continue;
            };
            let [
                Edge::Full {
                    scope: Some(plan), ..
                },
            ] = self.states[repeat_entry].edges.as_slice()
            else {
                continue;
            };
            let key = format!("{path}/choice");
            if !bound.contains(&key)
                && !self.is_bound_nullable_choice(&key)
                && let Some(&start) = self
                    .decisions
                    .get(&format!("{path}/recovery"))
                    .and_then(|decision| decision.entries.first())
                && let Some(local) = plan.scoped_decisions.get(&start)
                && let Some(decision) = self.decisions.get(&key)
                && decision.entries.last() == Some(&local.fallback)
                && decision
                    .entries
                    .iter()
                    .all(|&entry| self.states[entry].continuation_guard.is_none())
            {
                let mut work = Some(*remaining);
                let follow = self.continuation_symbols(path, &[], Some(entry_end), &mut work);
                *remaining = work.unwrap_or(0);
                self.bind_first_choice(path, branches, grammar, Some(follow?), remaining)?;
                bound.insert(key);
            }
        }

        // The operand proof may choose a take/exit decision locally. Replay
        // that decision when the selected iteration calls the rule.
        for (path, decision) in &self.decisions {
            analysis_charge(remaining)?;
            let Some(base) = path.strip_suffix("/repeat") else {
                continue;
            };
            let [body, exit] = decision.entries.as_slice() else {
                continue;
            };
            let Some(recovery) = self.decisions.get(&format!("{base}/recovery")) else {
                continue;
            };
            let [start, _] = recovery.entries.as_slice() else {
                continue;
            };
            let Some(local) = local_decisions.get(start) else {
                continue;
            };
            let source = super::super::nullable_repetition::prefix_source_occurrence_with_work(
                grammar, path, remaining,
            )?;
            if decision.exit != Some(1)
                || !source.is_some_and(|(_, _, expr)| matches!(expr.cardinality, '?' | '*'))
                || local.fallback != *exit
                || local.tokens.is_empty()
            {
                continue;
            }
            let mut first = BTreeSet::new();
            for (token, &target) in &local.tokens {
                analysis_charge(remaining)?;
                if target == *body {
                    first.insert(token.clone());
                }
            }
            if !first.is_empty() && self.states[*body].continuation_guard.is_none() {
                self.first_guards
                    .insert(continuation_guard_path(*body), first);
                self.states[*body].continuation_guard = Some(ContinuationGuard::ScopedOptional);
                bound.insert(path.clone());
            }
        }
        Ok(bound)
    }

    fn scoped_predicate_operand(
        &self,
        entry: usize,
        inherited: &UniformTokenPolicy,
        explicit: &ExplicitTokenPolicies<'_>,
        operand: PredicateOperand,
        remaining: &mut usize,
    ) -> Result<PredicateScope, String> {
        let [Edge::Full { target, stop, .. }] = self.states[entry].edges.as_slice() else {
            return Ok(PredicateScope::Inherited);
        };
        if operand != PredicateOperand::EntireNullableRepeat
            && explicit
                .keys()
                .all(|entry| inherited.rules.contains_key(entry))
        {
            return Ok(PredicateScope::Inherited);
        }

        let (body, stop) = (*target, *stop);
        let mut reachable = BTreeSet::new();
        let mut calls = BTreeMap::new();
        let mut guards = BTreeSet::new();
        let mut pending = vec![body];
        while let Some(index) = pending.pop() {
            analysis_charge(remaining)?;
            let state = &self.states[index];
            if index == stop || state.rule_stop || !reachable.insert(index) {
                continue;
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(target) | Edge::Action(target) | Edge::Token(_, target) => {
                        pending.push(*target);
                    }
                    Edge::First { target, .. } | Edge::Full { target, .. } => {
                        guards.insert(index);
                        pending.push(*target);
                    }
                    Edge::Call { target, follow } => {
                        if let Some((_, hidden)) = explicit.get(target) {
                            calls.insert(*target, hidden);
                        }
                        pending.push(*target);
                        pending.push(*follow);
                    }
                }
            }
        }
        if operand != PredicateOperand::EntireNullableRepeat && calls.is_empty() {
            return Ok(PredicateScope::Inherited);
        }
        let mut rules = inherited.rules.clone();
        rules.extend(explicit.iter().map(|(&entry, &(stop, _))| (entry, stop)));
        let rules = UniformTokenPolicy {
            rules,
            guard_overapproximation: true,
        };
        let nullable = !self.productive_token_operand(
            body,
            stop,
            &rules,
            OperandProgress::RequiredToken,
            remaining,
        )?;
        if nullable
            && (operand == PredicateOperand::Consuming
                || !self.productive_token_operand(
                    body,
                    stop,
                    &rules,
                    OperandProgress::Nullable,
                    remaining,
                )?)
        {
            return Ok(PredicateScope::Unsupported);
        }
        let first = self.continuation_first_tokens(body, &rules, remaining)?;

        // A complete call with one policy throughout needs only a single
        // speculative scope. Other operands switch policies on real calls.
        if !nullable
            && guards.is_empty()
            && self.full_operand_follow(entry).is_empty()
            && let [Edge::Call { target, follow }] = self.states[body].edges.as_slice()
            && *follow == stop
            && let Some(hidden) = calls.get(target)
            && calls.values().all(|policy| policy == hidden)
        {
            return Ok(PredicateScope::Scoped(ScopedPredicate {
                hidden: hidden.iter().map(|token| (*token).clone()).collect(),
                first,
                nullable,
                entire_empty_repeat: false,
                productive_repeat: false,
                scoped_calls: BTreeMap::new(),
                scoped_decisions: BTreeMap::new(),
                scoped_follow_decisions: BTreeSet::new(),
            }));
        }
        let Some(choices) = self.scoped_operand_choices(
            (entry, body, stop),
            &reachable,
            guards,
            &rules,
            operand == PredicateOperand::EntireNullableRepeat,
            remaining,
        )?
        else {
            return Ok(PredicateScope::Unsupported);
        };
        let mut scoped_calls = BTreeMap::new();
        for (entry, hidden) in calls {
            for _ in hidden {
                analysis_charge(remaining)?;
            }
            scoped_calls.insert(entry, hidden.iter().map(|token| (*token).clone()).collect());
        }
        Ok(PredicateScope::Scoped(ScopedPredicate {
            hidden: Vec::new(),
            first,
            nullable,
            entire_empty_repeat: false,
            productive_repeat: false,
            scoped_calls,
            scoped_decisions: choices.local,
            scoped_follow_decisions: choices.follow,
        }))
    }

    fn scoped_operand_choices(
        &self,
        (operand_entry, body, stop): (usize, usize, usize),
        reachable: &BTreeSet<usize>,
        mut guards: BTreeSet<usize>,
        rules: &UniformTokenPolicy,
        bind_forwarded_choices: bool,
        remaining: &mut usize,
    ) -> Result<Option<ScopedOperandChoices>, String> {
        let mut authored_choices = BTreeSet::new();
        for guard in std::iter::once(operand_entry).chain(guards.iter().copied()) {
            analysis_charge(remaining)?;
            for &choice in self.full_operand_follow(guard) {
                analysis_charge(remaining)?;
                authored_choices.insert(choice);
            }
        }
        let mut choices = BTreeMap::new();
        for (path, decision) in &self.decisions {
            analysis_charge(remaining)?;
            if path.ends_with("/choice") || path.ends_with("/repeat") {
                choices.insert(decision.entries.as_slice(), (path.as_str(), decision.exit));
            }
        }
        let mut forwarded_choices = BTreeSet::new();
        if bind_forwarded_choices {
            for &guard in &guards {
                let Some(mut entry) = self.forwarding_guard_callee(guard, remaining)? else {
                    continue;
                };
                // Only the callee's entry decision can commit before the
                // optional suffix. Stop at any intervening consuming syntax.
                while reachable.contains(&entry) {
                    analysis_charge(remaining)?;
                    match self.states[entry].edges.as_slice() {
                        [Edge::Action(next) | Edge::Epsilon(next)] => entry = *next,
                        _ => {
                            forwarded_choices.insert(entry);
                            break;
                        }
                    }
                }
            }
        }
        let mut qualified = ScopedOperandChoices::default();
        for &index in reachable {
            analysis_charge(remaining)?;
            let state = &self.states[index];
            if state.edges.len() <= 1 {
                continue;
            }
            // Select the actual grammar alternative before running its
            // dependencies. The cursor can have only one active policy.
            let mut entries = Vec::new();
            for edge in &state.edges {
                analysis_charge(remaining)?;
                let Edge::Epsilon(target) = edge else {
                    return Ok(None);
                };
                entries.push(*target);
            }
            let Some(&(path, exit)) = choices.get(entries.as_slice()) else {
                return Ok(None);
            };
            let mut guarded = false;
            for entry in &entries {
                analysis_charge(remaining)?;
                guarded |= guards.remove(entry);
            }
            if authored_choices.contains(&index) {
                let epsilon_end =
                    |mut state: usize, remaining: &mut usize| -> Result<usize, String> {
                        while state != stop {
                            analysis_charge(remaining)?;
                            let [Edge::Epsilon(next)] = self.states[state].edges.as_slice() else {
                                break;
                            };
                            state = *next;
                        }
                        Ok(state)
                    };
                if let ([body, fallback], Some(1)) = (entries.as_slice(), exit)
                    && epsilon_end(*fallback, remaining)? == stop
                    && let [Edge::Token(symbol, end)] =
                        self.states[epsilon_end(*body, remaining)?].edges.as_slice()
                    && epsilon_end(*end, remaining)? == stop
                    && *symbol != PredictionSymbol::End
                {
                    // At the exact predicate stop either path completes
                    // the operand. The real parser still selects the option
                    // against its authored callers outside speculation.
                    analysis_charge(remaining)?;
                    qualified.local.insert(
                        index,
                        ScopedDecision {
                            tokens: BTreeMap::from([(symbol.clone(), *body)]),
                            fallback: *fallback,
                        },
                    );
                    continue;
                }
                if self
                    .verify_completion_decision_with_verification(
                        path,
                        remaining,
                        CompletionVerification::GuardedKeywordAlternatives,
                    )
                    .is_err()
                {
                    return Ok(None);
                }
                qualified.follow.insert(index);
                continue;
            }
            if exit.is_none()
                && entries.last().is_some_and(|&entry| {
                    matches!(
                        self.states[entry].continuation_guard,
                        Some(
                            ContinuationGuard::CalledFirstChoice
                                | ContinuationGuard::CalledChoiceArm
                                | ContinuationGuard::CalledFull
                        )
                    )
                })
            {
                // Completion selects the bound choice with the call's
                // active policy before traversing the selected arm.
                continue;
            }
            if exit.is_none() && self.choice_commits_in_rule(&entries, rules, remaining)? {
                continue;
            }
            if let ([body, _], Some(1)) = (entries.as_slice(), exit)
                && self.states[*body].continuation_guard
                    == Some(ContinuationGuard::SpeculativeOptional)
            {
                // The optional already owns the enclosed choice's replay.
                // Select under the caller's policy before entering any
                // explicitly scoped calls in the selected arm.
                continue;
            }
            // Reuse the authored first-token commitment under the callee's
            // active token policy, including when the caller shares its starter.
            if let ([body, fallback], Some(1)) = (entries.as_slice(), exit)
                && self.states[*body].continuation_guard == Some(ContinuationGuard::Leading)
                && let [Edge::First { path, .. }] = self.states[*body].edges.as_slice()
                && let Some(symbols) = self.first_guards.get(path)
                && !symbols.is_empty()
            {
                let mut tokens = BTreeMap::new();
                for symbol in symbols {
                    analysis_charge(remaining)?;
                    tokens.insert(symbol.clone(), *body);
                }
                qualified.local.insert(
                    index,
                    ScopedDecision {
                        tokens,
                        fallback: *fallback,
                    },
                );
                continue;
            }
            let local = if guarded {
                None
            } else {
                self.scoped_nullable_decision(
                    &entries,
                    exit,
                    rules,
                    (reachable, stop),
                    forwarded_choices.contains(&index),
                    remaining,
                )?
            };
            match local {
                Some(decision) => {
                    qualified.local.insert(index, decision);
                }
                None => {
                    // A choice or repetition may need its authored callers to
                    // distinguish the branches. Keep the exact canonical
                    // completion decision instead of committing on FIRST.
                    if self
                        .verify_completion_decision_with_verification(
                            path,
                            remaining,
                            CompletionVerification::GuardedKeywordAlternatives,
                        )
                        .is_err()
                    {
                        return Ok(None);
                    }
                    qualified.follow.insert(index);
                }
            }
        }
        for guard in guards {
            if self.full_call_scopes(guard).is_none()
                && !self.first_guard_has_required_frontier(guard, remaining)?
                && !self.required_suffix_guard(guard, (body, stop), reachable, remaining)?
                && !self.is_forwarding_guard(guard, remaining)?
            {
                return Ok(None);
            }
        }
        Ok(Some(qualified))
    }

    /// A first-token guard outside a decision can be traversed by completion
    /// when every branch of its operand must first match one of its tokens.
    pub(super) fn first_guard_has_required_frontier(
        &self,
        guard: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let [Edge::First { path, target }] = self.states[guard].edges.as_slice() else {
            return Ok(false);
        };
        let Some([entry, exit]) = self
            .decisions
            .get(&format!("{path}/recovery"))
            .map(|decision| decision.entries.as_slice())
        else {
            return Ok(false);
        };
        let Some(tokens) = self.first_guards.get(path) else {
            return Ok(false);
        };
        if *entry != guard {
            return Ok(false);
        }
        let mut pending = vec![*target];
        let mut seen = BTreeSet::new();
        let mut matched = false;
        while let Some(at) = pending.pop() {
            analysis_charge(remaining)?;
            let state = &self.states[at];
            if at == *exit || state.rule_stop || state.edges.is_empty() {
                return Ok(false);
            }
            if !seen.insert(at) {
                continue;
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(next) | Edge::Action(next) => pending.push(*next),
                    Edge::Token(symbol, _)
                        if *symbol != PredictionSymbol::End && tokens.contains(symbol) =>
                    {
                        matched = true;
                    }
                    // Calls can apply a different hidden-token policy. A
                    // nested predicate needs its own completion binding.
                    _ => return Ok(false),
                }
            }
        }
        Ok(matched)
    }

    // Traversal and a standalone probe match the same required token path
    // when both apply the same hidden-token policy at each exact rule call.
    pub(super) fn full_guard_has_required_token_path(
        &self,
        guard: usize,
        (completion_start, completion_stop): (usize, usize),
        scoped: Option<&ScopedPredicate>,
        backtracking: bool,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[guard].edges.as_slice()
        else {
            return Ok(false);
        };
        if let Some(calls) = self.full_call_scopes(guard) {
            if calls.is_empty() && self.full_operand_follow(guard).is_empty() {
                return Ok(true);
            }
            // Nested decisions select under the active policy. Completion
            // enters these called policies only while traversing that selection.
            if let Some(plan) = scoped {
                for call in calls {
                    analysis_charge(remaining)?;
                    if !plan.scoped_calls.contains_key(call) {
                        return Ok(false);
                    }
                }
                for choice in self.full_operand_follow(guard) {
                    analysis_charge(remaining)?;
                    if !plan.scoped_follow_decisions.contains(choice) {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
        }
        if self
            .required_token_path(*target, *stop, None, remaining)?
            .is_some()
        {
            return Ok(true);
        }
        // Completion already binds the operand's source decisions. With
        // the same exit and call frame they see the same tail in either
        // probe, including when a choice or repetition consumes a prefix
        // and then fails. Token and epsilon edges preserve the input policy.
        if *stop != completion_stop {
            return Ok(false);
        }
        if self.has_token_graph(*target, *stop, true, remaining)? {
            return self.completion_guard_outside_calls(
                guard,
                completion_start,
                completion_stop,
                remaining,
            );
        }
        if !backtracking {
            return Ok(false);
        }
        // Automatic speculation installs the source hidden policy for every
        // reachable called rule. Follow the compiled call returns to check
        // the guarded operand under that same policy and exact boundary.
        Ok(self.productive_called_operand(
            *target,
            *stop,
            OperandProgress::RequiredToken,
            false,
            remaining,
        )? && self.completion_guard_outside_calls(
            guard,
            completion_start,
            completion_stop,
            remaining,
        )?)
    }

    // Check a token and epsilon subgraph at its exact exit. The choice
    // verifier still checks the nested decisions and repetition progress.
    fn has_token_graph(
        &self,
        start: usize,
        stop: usize,
        must_consume: bool,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![(start, !must_consume)];
        let mut visited = BTreeSet::new();
        let mut reached_exit = false;
        while let Some((at, consumed)) = pending.pop() {
            analysis_charge(remaining)?;
            if at == stop {
                if !consumed {
                    return Ok(false);
                }
                reached_exit = true;
                continue;
            }
            if !visited.insert((at, consumed)) {
                continue;
            }
            let state = &self.states[at];
            if state.rule_stop || state.accepting || state.edges.is_empty() {
                return Ok(false);
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(next) => pending.push((*next, consumed)),
                    Edge::Token(symbol, next) if *symbol != PredictionSymbol::End => {
                        pending.push((*next, true));
                    }
                    _ => return Ok(false),
                }
            }
        }
        Ok(reached_exit)
    }

    pub(super) fn backtracking_suffix_reaches_exit(
        &self,
        start: usize,
        stop: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        // The distinguishing token has already supplied progress. The
        // remaining suffix can have an empty return, including a rule call.
        if self.has_token_graph(start, stop, false, remaining)? {
            return Ok(true);
        }
        // For this structural check, follow the syntax inside a predicate.
        // Completion still verifies each reachable guard before speculation.
        self.productive_called_operand(start, stop, OperandProgress::Nullable, true, remaining)
    }

    pub(super) fn backtracking_suffixes_have_distinct_openings(
        &self,
        earlier: usize,
        later: usize,
        boundary: BacktrackingChoiceBoundary<'_>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let BacktrackingChoiceBoundary {
            exit,
            grammar,
            owner_hidden,
        } = boundary;
        let Some(earlier_tokens) = self.backtracking_suffix_opening_tokens(earlier, remaining)?
        else {
            return Ok(false);
        };
        let Some(later_tokens) = self.backtracking_suffix_opening_tokens(later, remaining)? else {
            return Ok(false);
        };
        for token in &later_tokens {
            analysis_charge(remaining)?;
            if earlier_tokens.contains(token) {
                return Ok(false);
            }
        }
        let mut terminals = BTreeMap::new();
        for (index, tokens) in [&earlier_tokens, &later_tokens].into_iter().enumerate() {
            for symbol in tokens {
                analysis_charge(remaining)?;
                if let PredictionSymbol::Terminal(token) = symbol {
                    terminals.insert(token.as_str(), index);
                }
            }
        }
        if !terminals.is_empty() {
            let caller_hidden = owner_hidden.or(grammar.hidden.as_deref());
            let mut inherited_policy_hides_starter = false;
            for token in caller_hidden.into_iter().flatten() {
                analysis_charge(remaining)?;
                if terminals.contains_key(token.as_str()) {
                    inherited_policy_hides_starter = true;
                }
            }
            let mut policies = BTreeMap::new();
            let mut affected = BTreeMap::new();
            for (name, rule) in &grammar.rules {
                analysis_charge(remaining)?;
                let (Some(hidden), Some(&(entry, _))) = (&rule.hidden, self.rules.get(name)) else {
                    continue;
                };
                policies.insert(entry, hidden.as_slice());
                let mut hides_starter = [false; 2];
                for token in hidden {
                    analysis_charge(remaining)?;
                    if let Some(&index) = terminals.get(token.as_str()) {
                        hides_starter[index] = true;
                    }
                }
                if hides_starter != [false; 2] {
                    affected.insert(entry, hides_starter);
                }
            }
            if inherited_policy_hides_starter || !affected.is_empty() {
                let choice = [earlier, later, exit];
                let earlier_opening = self.backtracking_opening_states(earlier, exit, remaining)?;
                let later_opening = self.backtracking_opening_states(later, exit, remaining)?;
                let mut needs_later_witness = false;
                let mut later_has_exclusive_prefix = false;
                let mut caller_hides_starter = inherited_policy_hides_starter;
                let mut callee_hides_starter = [false; 2];
                for (&entry, &[hides_earlier, hides_later]) in &affected {
                    analysis_charge(remaining)?;
                    let in_earlier = earlier_opening.contains(&entry);
                    let in_later = later_opening.contains(&entry);
                    if self.backtracking_policy_reaches(entry, &choice, &policies, remaining)? {
                        if in_earlier || in_later {
                            return Ok(false);
                        }
                        caller_hides_starter = true;
                        continue;
                    }
                    callee_hides_starter[0] |= in_earlier && hides_earlier;
                    callee_hides_starter[1] |= in_later && hides_later;
                    needs_later_witness |= in_earlier && hides_later;
                }
                if caller_hides_starter || callee_hides_starter != [false; 2] {
                    // Each arm needs a reachable context with a visible
                    // starter. The two contexts can be different.
                    let Some(&(root, _)) = self.rules.get(&grammar.entry) else {
                        return Ok(false);
                    };
                    let root_hidden = policies
                        .get(&root)
                        .copied()
                        .or(grammar.hidden.as_deref())
                        .unwrap_or_default();
                    for ((opening, tokens), hides_own_starter) in
                        [(earlier, &earlier_tokens), (later, &later_tokens)]
                            .into_iter()
                            .zip(callee_hides_starter)
                    {
                        let authored_tokens = tokens;
                        let surviving;
                        let tokens = if hides_own_starter {
                            surviving = self.backtracking_starters_visible_in_callees(
                                opening, exit, tokens, &policies, remaining,
                            )?;
                            &surviving
                        } else {
                            tokens
                        };
                        let mut visible = has_visible_starter(tokens, root_hidden, remaining)?
                            && self.backtracking_policy_reaches(
                                root,
                                &[opening],
                                &policies,
                                remaining,
                            )?;
                        for (&entry, hidden) in &policies {
                            if visible {
                                break;
                            }
                            analysis_charge(remaining)?;
                            if has_visible_starter(tokens, hidden, remaining)?
                                && self.backtracking_policy_reaches(
                                    entry,
                                    &[opening],
                                    &policies,
                                    remaining,
                                )?
                                && self.backtracking_policy_reaches(
                                    root,
                                    &[entry],
                                    &BTreeMap::new(),
                                    remaining,
                                )?
                            {
                                visible = true;
                            }
                        }
                        if !visible {
                            let mut excluded = BTreeSet::new();
                            if opening == later {
                                excluded = self.backtracking_opening_hidden(
                                    choice,
                                    &earlier_opening,
                                    &policies,
                                    caller_hidden,
                                    remaining,
                                )?;
                                // The later arm can win on a scoped prefix
                                // when the earlier arm must see the original
                                // head and cannot match it as a starter.
                                for symbol in &earlier_tokens {
                                    analysis_charge(remaining)?;
                                    if let PredictionSymbol::Terminal(token) = symbol {
                                        excluded.insert(token.as_str());
                                    }
                                }
                            }
                            let root_policy = std::iter::once((root, root_hidden));
                            for (entry, hidden) in root_policy
                                .chain(policies.iter().map(|(&entry, &hidden)| (entry, hidden)))
                            {
                                analysis_charge(remaining)?;
                                if self.backtracking_policy_reaches(
                                    entry,
                                    &[opening],
                                    &policies,
                                    remaining,
                                )? && (entry == root
                                    || self.backtracking_policy_reaches(
                                        root,
                                        &[entry],
                                        &BTreeMap::new(),
                                        remaining,
                                    )?)
                                    && (self.backtracking_scope_exposes_starter(
                                        (opening, authored_tokens),
                                        boundary,
                                        hidden,
                                        &policies,
                                        &excluded,
                                        remaining,
                                    )? || (opening == later
                                        && self.backtracking_scoped_suffix_witness(
                                            [earlier, later],
                                            &earlier_tokens,
                                            boundary,
                                            hidden,
                                            &policies,
                                            remaining,
                                        )?))
                                {
                                    visible = true;
                                    later_has_exclusive_prefix |= opening == later;
                                    break;
                                }
                            }
                        }
                        if !visible {
                            return Ok(false);
                        }
                    }
                }
                if needs_later_witness && !later_has_exclusive_prefix {
                    let skipped = self.backtracking_opening_hidden(
                        choice,
                        &earlier_opening,
                        &policies,
                        caller_hidden,
                        remaining,
                    )?;
                    if !self.later_opening_blocks_earlier(
                        later,
                        exit,
                        &earlier_tokens,
                        &skipped,
                        remaining,
                    )? {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(
            self.backtracking_suffix_reaches_exit(earlier, exit, remaining)?
                && self.backtracking_suffix_reaches_exit(later, exit, remaining)?,
        )
    }

    fn backtracking_scope_exposes_starter<'g>(
        &self,
        (opening, starters): (usize, &'g BTreeSet<PredictionSymbol>),
        boundary: BacktrackingChoiceBoundary<'g>,
        initial: &'g [String],
        policies: &BTreeMap<usize, &'g [String]>,
        excluded: &BTreeSet<&str>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some(lexer) = &boundary.grammar.lexical_prediction else {
            return Ok(false);
        };
        let mut terminals = BTreeSet::new();
        for policy in policies.values() {
            analysis_charge(remaining)?;
            for token in *policy {
                analysis_charge(remaining)?;
                terminals.insert(token.as_str());
            }
        }
        for token in starters {
            analysis_charge(remaining)?;
            if let PredictionSymbol::Terminal(token) = token {
                terminals.insert(token.as_str());
            }
        }
        let mut pending = Vec::new();
        let mut emitted = BTreeSet::new();
        for alternative in lexer.alternatives() {
            analysis_charge(remaining)?;
            if let super::super::LexicalAlternative::Terminal(head) = alternative
                && terminals.contains(head.as_str())
            {
                emitted.insert(head.as_str());
            }
        }
        for &head in &emitted {
            analysis_charge(remaining)?;
            if !excluded.contains(head) && !hides_terminal(initial, head, remaining)? {
                pending.push(ScopedOpening {
                    state: opening,
                    hidden: initial,
                    head,
                    returns: Vec::new(),
                });
            }
        }
        let mut visited = BTreeSet::new();
        while let Some(mut current) = pending.pop() {
            analysis_charge(remaining)?;
            for _ in &current.returns {
                analysis_charge(remaining)?;
            }
            if (current.state == boundary.exit && current.returns.is_empty())
                || !visited.insert(current.clone())
            {
                continue;
            }
            let state = &self.states[current.state];
            if state.rule_stop {
                if let Some((follow, parent)) = current.returns.pop() {
                    let previous = parent.map(|_| current.hidden);
                    current.state = follow;
                    current.hidden = parent.unwrap_or(current.hidden);
                    resume_scoped_opening(&mut pending, current, previous, &emitted, remaining)?;
                }
                continue;
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                for _ in &current.returns {
                    analysis_charge(remaining)?;
                }
                match edge {
                    Edge::Epsilon(target)
                    | Edge::Action(target)
                    | Edge::First { target, .. }
                    | Edge::Full { target, .. } => {
                        pending.push(ScopedOpening {
                            state: *target,
                            ..current.clone()
                        });
                    }
                    Edge::Call { target, follow } if current.returns.len() < self.call_depth() => {
                        let mut next = current.clone();
                        let scoped = policies.get(target).copied();
                        let previous = scoped.map(|_| current.hidden);
                        next.returns.push((*follow, previous));
                        next.hidden = scoped.unwrap_or(current.hidden);
                        next.state = *target;
                        resume_scoped_opening(&mut pending, next, previous, &emitted, remaining)?;
                    }
                    Edge::Token(symbol, _) if starters.contains(symbol) => {
                        let hidden_head = hides_terminal(current.hidden, current.head, remaining)?;
                        let matches = match symbol {
                            PredictionSymbol::Terminal(token) => {
                                !hides_terminal(current.hidden, token, remaining)?
                                    && (hidden_head || current.head == token)
                            }
                            PredictionSymbol::Keyword(_) | PredictionSymbol::UnitKeyword(_) => {
                                hidden_head
                            }
                            PredictionSymbol::End => false,
                        };
                        if matches {
                            return Ok(true);
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(false)
    }

    // The original head can match the earlier arm while being skipped by
    // the later one. Replay raw tokens in both suffixes until a token consumed
    // by the later suffix rules out the earlier one.
    fn backtracking_scoped_suffix_witness<'g>(
        &self,
        [earlier, later]: [usize; 2],
        earlier_starters: &BTreeSet<PredictionSymbol>,
        boundary: BacktrackingChoiceBoundary<'g>,
        hidden: &'g [String],
        policies: &BTreeMap<usize, &'g [String]>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some(lexer) = &boundary.grammar.lexical_prediction else {
            return Ok(false);
        };
        let allowance = (*remaining).min(4000);
        let mut work = allowance;
        let result = (|| {
            use super::super::LexicalAlternative;

            let mut alphabet = BTreeSet::new();
            for alternative in lexer.alternatives() {
                analysis_charge(&mut work)?;
                alphabet.insert(match alternative {
                    LexicalAlternative::Keyword(token) => PredictionSymbol::Keyword(token.clone()),
                    LexicalAlternative::UnitKeyword(token) => {
                        PredictionSymbol::UnitKeyword(token.clone())
                    }
                    LexicalAlternative::Terminal(token) => {
                        PredictionSymbol::Terminal(token.clone())
                    }
                });
            }
            let starts = [earlier, later].map(|state| {
                BTreeSet::from([ScopedSuffix {
                    state,
                    hidden,
                    returns: Vec::new(),
                }])
            });
            let mut pending = VecDeque::from([(true, starts)]);
            let mut seen = BTreeSet::new();
            while let Some((first, [earlier, later])) = pending.pop_front() {
                analysis_charge(&mut work)?;
                for token in &alphabet {
                    analysis_charge(&mut work)?;
                    if first
                        && !matches!(
                            token,
                            PredictionSymbol::Terminal(name)
                                if earlier_starters.contains(token)
                                    && !hides_terminal(hidden, name, &mut work)?
                        )
                    {
                        continue;
                    }
                    let ScopedSuffixStep::Tokens(earlier_next) = self.scoped_suffix_step(
                        &earlier,
                        token,
                        boundary.exit,
                        policies,
                        &mut work,
                    )?
                    else {
                        continue;
                    };
                    match self.scoped_suffix_step(
                        &later,
                        token,
                        boundary.exit,
                        policies,
                        &mut work,
                    )? {
                        ScopedSuffixStep::Exit if earlier.is_empty() => {
                            // The token at the join belongs to the caller. A
                            // mismatch there cannot establish exclusivity.
                            return Ok(true);
                        }
                        ScopedSuffixStep::Tokens(later_next) if !later_next.is_empty() => {
                            let next = [earlier_next, later_next];
                            for row in next.iter().flatten() {
                                analysis_charge(&mut work)?;
                                for _ in &row.returns {
                                    analysis_charge(&mut work)?;
                                }
                            }
                            if seen.insert(next.clone()) {
                                pending.push_back((false, next));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(false)
        })();
        *remaining -= allowance - work;
        match result {
            Err(error) if work == 0 && error == "Grammar prediction budget exceeded" => Ok(false),
            outcome => outcome,
        }
    }

    fn scoped_suffix_step<'g>(
        &self,
        rows: &BTreeSet<ScopedSuffix<'g>>,
        token: &PredictionSymbol,
        exit: usize,
        policies: &BTreeMap<usize, &'g [String]>,
        remaining: &mut usize,
    ) -> Result<ScopedSuffixStep<'g>, String> {
        let mut pending = Vec::new();
        let mut seen = BTreeSet::new();
        let mut next = BTreeSet::new();
        for row in rows {
            analysis_charge(remaining)?;
            for _ in &row.returns {
                analysis_charge(remaining)?;
            }
            pending.push(row.clone());
        }
        while let Some(mut row) = pending.pop() {
            analysis_charge(remaining)?;
            for _ in &row.returns {
                analysis_charge(remaining)?;
            }
            if row.state == exit && row.returns.is_empty() {
                return Ok(ScopedSuffixStep::Exit);
            }
            if !seen.insert(row.clone()) {
                continue;
            }
            let hidden = match token {
                PredictionSymbol::Terminal(name) => hides_terminal(row.hidden, name, remaining)?,
                _ => false,
            };
            let state = &self.states[row.state];
            if state.rule_stop {
                let Some(&(follow, parent)) = row.returns.last() else {
                    return Ok(ScopedSuffixStep::Unsupported);
                };
                if parent.is_some() && hidden {
                    next.insert(row);
                } else {
                    row.returns.pop();
                    row.hidden = parent.unwrap_or(row.hidden);
                    row.state = follow;
                    pending.push(row);
                }
                continue;
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                for _ in &row.returns {
                    analysis_charge(remaining)?;
                }
                match edge {
                    Edge::Epsilon(target) | Edge::Action(target) => {
                        pending.push(ScopedSuffix {
                            state: *target,
                            ..row.clone()
                        });
                    }
                    Edge::Call { target, follow } => {
                        let scoped = policies.get(target).copied();
                        if scoped.is_some() && hidden {
                            next.insert(row.clone());
                            continue;
                        }
                        if row.returns.len() >= self.call_depth() {
                            return Ok(ScopedSuffixStep::Unsupported);
                        }
                        let mut called = row.clone();
                        called.state = *target;
                        called.returns.push((*follow, scoped.map(|_| row.hidden)));
                        called.hidden = scoped.unwrap_or(row.hidden);
                        pending.push(called);
                    }
                    Edge::Token(expected, target) => {
                        if hidden {
                            next.insert(row.clone());
                        } else if expected == token {
                            next.insert(ScopedSuffix {
                                state: *target,
                                ..row.clone()
                            });
                        }
                    }
                    Edge::First { .. } | Edge::Full { .. } => {
                        return Ok(ScopedSuffixStep::Unsupported);
                    }
                }
            }
        }
        Ok(ScopedSuffixStep::Tokens(next))
    }

    fn backtracking_starters_visible_in_callees(
        &self,
        opening: usize,
        exit: usize,
        tokens: &BTreeSet<PredictionSymbol>,
        policies: &BTreeMap<usize, &[String]>,
        remaining: &mut usize,
    ) -> Result<BTreeSet<PredictionSymbol>, String> {
        let mut visible = BTreeSet::new();
        for symbol in tokens {
            analysis_charge(remaining)?;
            if let PredictionSymbol::Terminal(token) = symbol {
                // A raw starter can survive only if the path to its first
                // match never installs a policy that skips it. A return
                // restores a policy the same token has already survived.
                let closure = self.proof_closure_with_retention(
                    [AnalysisConfiguration {
                        state: opening,
                        alternative: 0,
                        calls: Vec::new(),
                    }]
                    .into(),
                    true,
                    remaining,
                    self.call_depth(),
                    true,
                    StarterVisibility {
                        stop: exit,
                        token,
                        policies,
                    },
                )?;
                if !closure.tokens.contains_key(symbol) {
                    continue;
                }
            }
            visible.insert(symbol.clone());
        }
        Ok(visible)
    }

    fn backtracking_policy_reaches(
        &self,
        entry: usize,
        targets: &[usize],
        policies: &BTreeMap<usize, &[String]>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![entry];
        let mut visited = BTreeSet::new();
        while let Some(at) = pending.pop() {
            analysis_charge(remaining)?;
            if targets.contains(&at) {
                return Ok(true);
            }
            // A rule stop returns only to its real caller. The call edge
            // already queued that continuation, except for the scoped root.
            if self.states[at].accepting || self.states[at].rule_stop || !visited.insert(at) {
                continue;
            }
            for edge in &self.states[at].edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Call { target, follow } => {
                        // The inherited policy resumes at the return, but a
                        // callee with its own policy cannot carry it inside.
                        if !policies.contains_key(target) {
                            pending.push(*target);
                        }
                        pending.push(*follow);
                    }
                    Edge::Epsilon(target)
                    | Edge::Action(target)
                    | Edge::Token(_, target)
                    | Edge::First { target, .. }
                    | Edge::Full { target, .. } => pending.push(*target),
                }
            }
        }
        Ok(false)
    }

    fn backtracking_opening_states(
        &self,
        entry: usize,
        stop: usize,
        remaining: &mut usize,
    ) -> Result<BTreeSet<usize>, String> {
        let mut work = Some(*remaining);
        let positions = self.visit_continuation_tokens(
            VecDeque::from([(entry, Vec::new())]),
            None,
            &mut work,
            Some(stop),
            false,
            |_, _, _| {},
        );
        *remaining = work.unwrap_or_default();
        let mut states = BTreeSet::new();
        for (state, _) in positions? {
            analysis_charge(remaining)?;
            states.insert(state);
        }
        Ok(states)
    }

    fn backtracking_opening_hidden<'g>(
        &self,
        choice: [usize; 3],
        opening: &BTreeSet<usize>,
        policies: &BTreeMap<usize, &'g [String]>,
        inherited: Option<&'g [String]>,
        remaining: &mut usize,
    ) -> Result<BTreeSet<&'g str>, String> {
        let [earlier, _, _] = choice;
        // A required call with its own policy installs it before matching.
        // The inherited policy leaves the competing starter visible until then.
        let inherits = !matches!(
            self.states[earlier].edges.as_slice(),
            [Edge::Call { target, .. }] if policies.contains_key(target)
        );
        let mut skipped = BTreeSet::new();
        if inherits {
            for token in inherited.into_iter().flatten() {
                analysis_charge(remaining)?;
                skipped.insert(token.as_str());
            }
        }
        for (&entry, tokens) in policies {
            analysis_charge(remaining)?;
            // A nullable call can enter and restore its policy before the
            // first match. Caller policies may also be active between calls.
            if opening.contains(&entry)
                || (inherits
                    && self.backtracking_policy_reaches(entry, &choice, policies, remaining)?)
            {
                for token in *tokens {
                    analysis_charge(remaining)?;
                    skipped.insert(token.as_str());
                }
            }
        }
        Ok(skipped)
    }

    // When the earlier probe skips a later starter, the later arm still
    // needs to be able to win. Follow its consumed prefix until the earlier
    // call would see an incompatible visible token. The probe must encounter
    // that token before it can match its own starter or read the caller tail.
    fn later_opening_blocks_earlier(
        &self,
        later: usize,
        exit: usize,
        earlier_tokens: &BTreeSet<PredictionSymbol>,
        hidden: &BTreeSet<&str>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![AnalysisConfiguration {
            state: later,
            alternative: 0,
            calls: Vec::new(),
        }];
        let mut visited = BTreeSet::new();
        let mut blocked = false;
        while let Some(row) = pending.pop() {
            analysis_charge(remaining)?;
            if !visited.insert(row.clone()) {
                continue;
            }
            let closure = self.proof_closure_with_retention(
                [row].into(),
                true,
                remaining,
                self.call_depth(),
                true,
                ScopedOperandBoundary(Some(exit)),
            )?;
            if !closure.returned.is_empty()
                || !closure.accepting.is_empty()
                || closure.tokens.is_empty()
            {
                return Ok(false);
            }
            for (symbol, targets) in closure.tokens {
                analysis_charge(remaining)?;
                if symbol == PredictionSymbol::End || earlier_tokens.contains(&symbol) {
                    return Ok(false);
                }
                if matches!(symbol, PredictionSymbol::Terminal(token) if hidden.contains(token.as_str()))
                {
                    for target in targets {
                        analysis_charge(remaining)?;
                        pending.push(target);
                    }
                } else {
                    blocked = true;
                }
            }
        }
        Ok(blocked)
    }

    fn backtracking_suffix_opening_tokens(
        &self,
        state: usize,
        remaining: &mut usize,
    ) -> Result<Option<BTreeSet<PredictionSymbol>>, String> {
        analysis_charge(remaining)?;
        match self.states[state].edges.as_slice() {
            [Edge::Token(symbol, _)] if *symbol != PredictionSymbol::End => {
                Ok(Some(BTreeSet::from([symbol.clone()])))
            }
            [Edge::Call { target, .. }] => {
                let mut tokens = BTreeSet::new();
                // An empty return could start at the caller's continuation.
                let complete =
                    self.visit_initial_openings(&[*target], remaining, |symbol, _| {
                        symbol != PredictionSymbol::End && tokens.insert(symbol)
                    })?;
                Ok(complete.then_some(tokens))
            }
            _ => Ok(None),
        }
    }

    fn productive_called_operand(
        &self,
        start: usize,
        stop: usize,
        progress: OperandProgress,
        guard_overapproximation: bool,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut rules = BTreeMap::new();
        for &(entry, exit) in self.rules.values() {
            analysis_charge(remaining)?;
            rules.insert(entry, exit);
        }
        self.productive_token_operand(
            start,
            stop,
            &UniformTokenPolicy {
                rules,
                guard_overapproximation,
            },
            progress,
            remaining,
        )
    }

    // The same state can occur in different call frames. A static stop only
    // establishes an exact completion boundary in the probe's own frame.
    fn completion_guard_outside_calls(
        &self,
        guard: usize,
        start: usize,
        stop: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![(start, false)];
        let mut visited = BTreeSet::new();
        while let Some((at, called)) = pending.pop() {
            analysis_charge(remaining)?;
            if called && at == guard {
                return Ok(false);
            }
            let state = &self.states[at];
            if (!called && at == stop) || state.rule_stop || !visited.insert((at, called)) {
                continue;
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(next)
                    | Edge::Action(next)
                    | Edge::Token(_, next)
                    | Edge::First { target: next, .. }
                    | Edge::Full { target: next, .. } => pending.push((*next, called)),
                    Edge::Call { target, follow } => {
                        pending.push((*target, true));
                        pending.push((*follow, called));
                    }
                }
            }
        }
        Ok(true)
    }

    pub(super) fn full_call_scopes(&self, guard: usize) -> Option<&[usize]> {
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[guard].edges.as_slice()
        else {
            return None;
        };
        let decision = self.decisions.get(&super::full_call_boundary_path(guard))?;
        match decision.entries.as_slice() {
            [entry, exit, calls @ ..]
                if entry == target && exit == stop && decision.exit.is_none() =>
            {
                Some(calls)
            }
            _ => None,
        }
    }

    pub(super) fn full_operand_follow(&self, guard: usize) -> &[usize] {
        self.decisions
            .get(&full_operand_follow_path(guard))
            .map_or(&[], |decision| decision.entries.as_slice())
    }

    pub(in crate::grammar) fn bind_full_call_boundaries(
        &mut self,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let mut call_boundaries = None;
        let mut qualified = Vec::new();
        for (guard, state) in self.states.iter().enumerate() {
            let [
                Edge::Full {
                    target,
                    stop,
                    scope: None,
                },
            ] = state.edges.as_slice()
            else {
                continue;
            };
            let boundaries = match &call_boundaries {
                Some(boundaries) => boundaries,
                None => {
                    let mut rules = BTreeMap::new();
                    let mut hidden = BTreeSet::new();
                    for token in grammar.hidden.iter().flatten() {
                        analysis_charge(remaining)?;
                        hidden.insert(token.as_str());
                    }
                    for (name, &(entry, stop)) in &self.rules {
                        analysis_charge(remaining)?;
                        let local = &grammar.rules[name].hidden;
                        rules.insert(entry, (stop, local.is_some()));
                        for token in local.iter().flatten() {
                            analysis_charge(remaining)?;
                            hidden.insert(token.as_str());
                        }
                    }
                    call_boundaries.insert(FullCallBoundaries { rules, hidden })
                }
            };
            let boundary = match self.required_token_path(
                *target,
                *stop,
                Some(&boundaries.rules),
                remaining,
            )? {
                Some(path) if path.has_calls => Some(FullOperandBoundary {
                    scopes: path.scopes,
                    ..FullOperandBoundary::default()
                }),
                Some(_) => None,
                None => self.operand_with_exact_end(
                    *target,
                    *stop,
                    Some(boundaries),
                    grammar.parser_backtracking,
                    remaining,
                )?,
            };
            if let Some(boundary) = boundary {
                let mut entries = vec![*target, *stop];
                entries.extend(boundary.scopes);
                qualified.push((guard, entries, boundary.authored_choices));
            }
        }
        for (guard, entries, authored_choices) in qualified {
            self.decisions.insert(
                super::full_call_boundary_path(guard),
                super::Decision {
                    entries,
                    exit: None,
                },
            );
            if !authored_choices.is_empty() {
                self.decisions.insert(
                    full_operand_follow_path(guard),
                    super::Decision {
                        entries: authored_choices,
                        exit: None,
                    },
                );
            }
        }
        Ok(())
    }

    fn required_token_path(
        &self,
        mut at: usize,
        stop: usize,
        calls: Option<&BTreeMap<usize, (usize, bool)>>,
        remaining: &mut usize,
    ) -> Result<Option<RequiredTokenPath>, String> {
        let mut matched = false;
        let mut returns = Vec::new();
        let mut visited = BTreeSet::new();
        let mut scopes = BTreeSet::new();
        let mut has_calls = false;
        loop {
            analysis_charge(remaining)?;
            if at == stop && returns.is_empty() {
                return Ok(matched.then_some(RequiredTokenPath { scopes, has_calls }));
            }
            for _ in &returns {
                analysis_charge(remaining)?;
            }
            if !visited.insert((at, returns.clone())) {
                return Ok(None);
            }
            if let Some(&(rule_stop, follow)) = returns.last()
                && at == rule_stop
            {
                returns.pop();
                at = follow;
                continue;
            }
            match self.states[at].edges.as_slice() {
                [Edge::Epsilon(next) | Edge::Action(next)] => at = *next,
                [Edge::Token(symbol, next)] if *symbol != PredictionSymbol::End => {
                    matched = true;
                    at = *next;
                }
                [Edge::Epsilon(body), Edge::Epsilon(exit)]
                    if calls.is_none() && matched && *exit == stop =>
                {
                    // A single optional token cannot invalidate a matched prefix.
                    analysis_charge(remaining)?;
                    let [Edge::Token(symbol, next)] = self.states[*body].edges.as_slice() else {
                        return Ok(None);
                    };
                    if *symbol == PredictionSymbol::End {
                        return Ok(None);
                    }
                    let mut tail = *next;
                    for _ in 0..self.states.len() {
                        analysis_charge(remaining)?;
                        if tail == stop {
                            return Ok(Some(RequiredTokenPath { scopes, has_calls }));
                        }
                        let [Edge::Epsilon(next)] = self.states[tail].edges.as_slice() else {
                            return Ok(None);
                        };
                        tail = *next;
                    }
                    return Ok(None);
                }
                [Edge::Call { target, follow }] if returns.len() < self.call_depth() => {
                    let Some(&(rule_stop, scoped)) = calls.and_then(|rules| rules.get(target))
                    else {
                        return Ok(None);
                    };
                    if scoped {
                        scopes.insert(*target);
                    }
                    has_calls = true;
                    returns.push((rule_stop, *follow));
                    at = *target;
                }
                _ => return Ok(None),
            }
        }
    }

    // A token that can only finish the operand gives the same stopping
    // boundary to a standalone probe and to traversal inside completion.
    pub(super) fn full_guard_has_delimited_operand(
        &self,
        guard: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[guard].edges.as_slice()
        else {
            return Ok(false);
        };
        self.operand_with_exact_end(*target, *stop, None, false, remaining)
            .map(|scopes| scopes.is_some())
    }

    fn operand_with_exact_end(
        &self,
        target: usize,
        stop: usize,
        boundaries: Option<&FullCallBoundaries<'_>>,
        backtracking: bool,
        remaining: &mut usize,
    ) -> Result<Option<FullOperandBoundary>, String> {
        let calls = boundaries.map(|boundaries| &boundaries.rules);
        let mut pending = vec![(target, stop)];
        let mut reached = BTreeSet::new();
        let mut epsilon_predecessors = BTreeMap::<usize, Vec<usize>>::new();
        let mut tokens = Vec::new();
        let mut internal_tokens = BTreeSet::new();
        let mut scopes = BTreeSet::new();
        let mut call_returns = Vec::new();
        let mut contains_guards = false;
        while let Some((at, end)) = pending.pop() {
            analysis_charge(remaining)?;
            if at == end || !reached.insert((at, end)) {
                continue;
            }
            let state = &self.states[at];
            if state.rule_stop || state.accepting || state.edges.is_empty() {
                return Ok(None);
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(next) | Edge::Action(next) => {
                        if end == stop {
                            epsilon_predecessors.entry(*next).or_default().push(at);
                        }
                        pending.push((*next, end));
                    }
                    Edge::Token(symbol, next) if *symbol != PredictionSymbol::End => {
                        if end == stop {
                            tokens.push((symbol, *next));
                        } else {
                            internal_tokens.insert(symbol);
                        }
                        pending.push((*next, end));
                    }
                    Edge::First { path, target }
                        if boundaries.is_some() && self.first_guards.contains_key(path) =>
                    {
                        contains_guards = true;
                        pending.push((*target, end));
                    }
                    Edge::Full { target, .. } if boundaries.is_some() => {
                        contains_guards = true;
                        pending.push((*target, end));
                    }
                    Edge::Call { target, follow } => {
                        let Some(&(callee_stop, scoped)) =
                            calls.and_then(|rules| rules.get(target))
                        else {
                            return Ok(None);
                        };
                        if scoped {
                            scopes.insert(*target);
                        }
                        if end == stop {
                            call_returns.push(*follow);
                        }
                        pending.push((*target, callee_stop));
                        pending.push((*follow, end));
                    }
                    _ => return Ok(None),
                }
            }
        }
        let mut final_states = BTreeSet::new();
        let mut pending = vec![stop];
        while let Some(at) = pending.pop() {
            analysis_charge(remaining)?;
            if final_states.insert(at) {
                pending.extend(epsilon_predecessors.get(&at).into_iter().flatten().copied());
            }
        }
        if calls.is_some() && call_returns.is_empty() {
            return Ok(None);
        }
        let mut unique_delimiter = !final_states.contains(&target);
        for follow in call_returns {
            analysis_charge(remaining)?;
            unique_delimiter &= !final_states.contains(&follow);
        }
        for &at in &final_states {
            if at == stop {
                continue;
            }
            for edge in &self.states[at].edges {
                analysis_charge(remaining)?;
                unique_delimiter &= matches!(edge, Edge::Epsilon(next) | Edge::Action(next) if final_states.contains(next));
            }
        }
        let mut delimiters = BTreeSet::new();
        for (symbol, next) in tokens {
            analysis_charge(remaining)?;
            if final_states.contains(&next) {
                delimiters.insert(symbol);
            } else {
                internal_tokens.insert(symbol);
            }
        }
        unique_delimiter &= !delimiters.is_empty() && delimiters.is_disjoint(&internal_tokens);
        let mut uniform_visibility = true;
        if !unique_delimiter {
            let Some(boundaries) = boundaries else {
                return Ok(None);
            };
            // A shared raw token stream can be projected to the same
            // symbols for every policy only if no matched symbol is hidden.
            for symbol in internal_tokens.iter().chain(&delimiters) {
                analysis_charge(remaining)?;
                if matches!(symbol, PredictionSymbol::Terminal(name) if boundaries.hidden.contains(name.as_str()))
                {
                    uniform_visibility = false;
                    break;
                }
            }
        }
        let can_check_exact_end = !contains_guards && (unique_delimiter || uniform_visibility);
        let bind_authored_follow = !scopes.is_empty() || (backtracking && contains_guards);
        if !bind_authored_follow && !can_check_exact_end {
            return Ok(None);
        }
        let mut rules = BTreeMap::new();
        for (&entry, &(end, _)) in calls.into_iter().flatten() {
            analysis_charge(remaining)?;
            rules.insert(entry, end);
        }
        let policy = UniformTokenPolicy {
            rules,
            guard_overapproximation: contains_guards,
        };
        if !self.productive_token_operand(
            target,
            stop,
            &policy,
            OperandProgress::RequiredToken,
            remaining,
        )? {
            return Ok(None);
        }
        let mut boundary = FullOperandBoundary {
            scopes,
            ..FullOperandBoundary::default()
        };
        if can_check_exact_end
            && (unique_delimiter
                || self.operand_has_exact_frontiers(&reached, &policy, remaining)?
                || self.prefix_free_operand(target, stop, &policy, remaining)?)
        {
            return Ok(Some(boundary));
        }
        // This shape check overapproximates nested guards. Replay authored
        // decisions under the same lexical policies in both traversals.
        // Completion separately verifies that each nested guard is bound.
        if !bind_authored_follow {
            return Ok(None);
        }
        for (state, _) in reached {
            analysis_charge(remaining)?;
            if self.states[state].edges.len() > 1 {
                boundary.authored_choices.push(state);
            }
        }
        Ok((!boundary.authored_choices.is_empty()).then_some(boundary))
    }

    // Check finite frontiers within each rule. Paths matching a shared token
    // advance together. A nonnullable call can advance as a unit if all paths
    // for that starter make the same call. The callee's endpoint is checked
    // separately, so recursion does not unroll the caller's return stack.
    fn operand_has_exact_frontiers(
        &self,
        reached: &BTreeSet<(usize, usize)>,
        policy: &UniformTokenPolicy,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut call_first = BTreeMap::new();
        let mut frontiers = Vec::new();
        for &(at, end) in reached {
            analysis_charge(remaining)?;
            if self.states[at].edges.len() > 1 {
                frontiers.push((end, BTreeSet::from([at])));
            }
        }
        let mut visited = BTreeSet::new();
        while let Some((end, states)) = frontiers.pop() {
            analysis_charge(remaining)?;
            let mut pending = Vec::new();
            for &state in &states {
                analysis_charge(remaining)?;
                pending.push(state);
            }
            if !visited.insert((end, states)) {
                continue;
            }
            let mut seen = BTreeSet::new();
            let mut moves = BTreeMap::<PredictionSymbol, OperandMove>::new();
            let mut record = |symbol: &PredictionSymbol, call, successor| {
                let step = moves.entry(symbol.clone()).or_insert_with(|| OperandMove {
                    call,
                    successors: BTreeSet::new(),
                });
                if step.call != call {
                    return false;
                }
                step.successors.insert(successor);
                true
            };
            let mut ended = false;
            while let Some(state) = pending.pop() {
                analysis_charge(remaining)?;
                if state == end {
                    ended = true;
                    continue;
                }
                if !seen.insert(state) {
                    continue;
                }
                for edge in &self.states[state].edges {
                    analysis_charge(remaining)?;
                    match edge {
                        Edge::Epsilon(next) | Edge::Action(next) => pending.push(*next),
                        Edge::Token(symbol, next) => {
                            if !record(symbol, None, *next) {
                                return Ok(false);
                            }
                        }
                        Edge::Call { target, follow } => {
                            if let std::collections::btree_map::Entry::Vacant(entry) =
                                call_first.entry(*target)
                            {
                                let closure = self.proof_closure_with_retention(
                                    [AnalysisConfiguration {
                                        state: *target,
                                        alternative: 0,
                                        calls: Vec::new(),
                                    }]
                                    .into(),
                                    false,
                                    remaining,
                                    self.call_depth(),
                                    true,
                                    (policy, policy.rules[target]),
                                )?;
                                if !closure.returned.is_empty()
                                    || !closure.accepting.is_empty()
                                    || closure.tokens.is_empty()
                                {
                                    return Ok(false);
                                }
                                entry.insert(closure.tokens.into_keys().collect::<BTreeSet<_>>());
                            }
                            for symbol in &call_first[target] {
                                analysis_charge(remaining)?;
                                if !record(symbol, Some(*target), *follow) {
                                    return Ok(false);
                                }
                            }
                        }
                        _ => return Ok(false),
                    }
                }
            }
            if ended && !moves.is_empty() {
                return Ok(false);
            }
            for step in moves.into_values() {
                analysis_charge(remaining)?;
                if step.successors.len() > 1 {
                    frontiers.push((end, step.successors));
                }
            }
        }
        Ok(true)
    }

    // A completed path cannot share its entire token prefix with a path
    // that needs more input. At a rule return the closure uses the exact
    // call's follow state, never another caller's continuation.
    fn prefix_free_operand(
        &self,
        start: usize,
        stop: usize,
        policy: &UniformTokenPolicy,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![BTreeSet::from([AnalysisConfiguration {
            state: start,
            alternative: 0,
            calls: Vec::new(),
        }])];
        let mut seen = BTreeSet::new();
        while let Some(rows) = pending.pop() {
            analysis_charge(remaining)?;
            for row in &rows {
                analysis_charge(remaining)?;
                for _ in &row.calls {
                    analysis_charge(remaining)?;
                }
            }
            if !seen.insert(rows.clone()) {
                continue;
            }
            let closure = match self.proof_closure_with_retention(
                rows,
                false,
                remaining,
                self.call_depth(),
                true,
                (policy, stop),
            ) {
                Ok(closure) => closure,
                // A depth limit leaves this optional proof inconclusive.
                // Exhaustion of the shared analysis budget still propagates.
                Err(error) if *remaining > 0 && error == "Grammar prediction budget exceeded" => {
                    return Ok(false);
                }
                Err(error) => return Err(error),
            };
            if !closure.accepting.is_empty()
                || closure.returned.iter().any(|&state| state != stop)
                || (!closure.returned.is_empty() && !closure.tokens.is_empty())
            {
                return Ok(false);
            }
            pending.extend(closure.tokens.into_values());
        }
        Ok(true)
    }

    // A predicate around a rule's sole call has no branch to choose in
    // that rule. Completion traverses the actual call with its token policy.
    pub(super) fn is_forwarding_guard(
        &self,
        guard: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        for &(start, _) in self.rules.values() {
            analysis_charge(remaining)?;
            if guard == start {
                let Some((_, follow, operand_stop)) =
                    self.forwarding_guard_call(start, remaining)?
                else {
                    return Ok(false);
                };
                // The predicate probes the same call and suffix that
                // completion traverses. Fan-outs get their own proof.
                return self.forwarding_suffix(follow, operand_stop, true, remaining);
            }
        }
        Ok(false)
    }

    fn forwarding_guard_callee(
        &self,
        guard: usize,
        remaining: &mut usize,
    ) -> Result<Option<usize>, String> {
        for &(start, stop) in self.rules.values() {
            analysis_charge(remaining)?;
            if guard == start {
                return self.forwarding_guard_target(start, stop, remaining);
            }
        }
        Ok(None)
    }

    fn forwarding_guard_target(
        &self,
        start: usize,
        stop: usize,
        remaining: &mut usize,
    ) -> Result<Option<usize>, String> {
        let Some((target, follow, operand_stop)) = self.forwarding_guard_call(start, remaining)?
        else {
            return Ok(None);
        };
        if self.forwarding_suffix(follow, operand_stop, false, remaining)?
            && self.forwarding_suffix(operand_stop, stop, false, remaining)?
        {
            return Ok(Some(target));
        }
        Ok(None)
    }

    fn forwarding_guard_call(
        &self,
        start: usize,
        remaining: &mut usize,
    ) -> Result<Option<(usize, usize, usize)>, String> {
        analysis_charge(remaining)?;
        let (operand, operand_stop) = match self.states[start].edges.as_slice() {
            [Edge::First { path, target }] => {
                let Some([entry, exit]) = self
                    .decisions
                    .get(&format!("{path}/recovery"))
                    .map(|decision| decision.entries.as_slice())
                else {
                    return Ok(None);
                };
                if *entry != start {
                    return Ok(None);
                }
                (*target, *exit)
            }
            [Edge::Full { target, stop, .. }] => (*target, *stop),
            _ => return Ok(None),
        };
        analysis_charge(remaining)?;
        let [Edge::Call { target, follow }] = self.states[operand].edges.as_slice() else {
            return Ok(None);
        };
        Ok(Some((*target, *follow, operand_stop)))
    }

    // Check a suffix's path to the actual stop, taking the exit edge of
    // each optional or repeated decision. Fan-outs are verified separately.
    fn forwarding_suffix(
        &self,
        mut at: usize,
        stop: usize,
        allow_tokens: bool,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut seen = BTreeSet::new();
        while at != stop {
            analysis_charge(remaining)?;
            if !seen.insert(at) {
                return Ok(false);
            }
            match self.states[at].edges.as_slice() {
                [Edge::Epsilon(exit)] | [Edge::Epsilon(_), Edge::Epsilon(exit)] => at = *exit,
                [Edge::Token(symbol, exit)] if allow_tokens && *symbol != PredictionSymbol::End => {
                    at = *exit;
                }
                [Edge::Call { follow, .. }] if allow_tokens => at = *follow,
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// A guard outside a decision entry can be traversed as syntax after a
    /// required token. The guarded body itself enforces the token match.
    pub(super) fn required_suffix_guard(
        &self,
        guard: usize,
        (start, stop): (usize, usize),
        reached: &BTreeSet<usize>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        // A full predicate whose specialized operand is an epsilon edge
        // has no token constraint, even at the start of the completion.
        if self.full_predicate_is_epsilon(guard) {
            return analysis_charge(remaining).map(|()| true);
        }
        let mut empty_predecessors = BTreeMap::<usize, Vec<usize>>::new();
        let mut call_predecessors = BTreeMap::<usize, Vec<(usize, usize)>>::new();
        let mut call_progress = BTreeMap::new();
        let mut token_entries = BTreeSet::new();
        let mut boundaries = BTreeSet::from([start]);
        for &state in reached {
            analysis_charge(remaining)?;
            if state == stop || self.states[state].rule_stop {
                continue;
            }
            for edge in &self.states[state].edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Token(PredictionSymbol::End, next) => {
                        boundaries.insert(*next);
                    }
                    Edge::Token(_, next) => {
                        token_entries.insert(*next);
                    }
                    Edge::Epsilon(next)
                    | Edge::Action(next)
                    | Edge::First { target: next, .. }
                    | Edge::Full { target: next, .. } => {
                        empty_predecessors.entry(*next).or_default().push(state);
                    }
                    Edge::Call { target, follow } => {
                        boundaries.insert(*target);
                        call_predecessors
                            .entry(*follow)
                            .or_default()
                            .push((state, *target));
                    }
                }
            }
        }
        // Walk backwards through zero-width edges. Reaching a call boundary
        // or the operand entrance would leave a path without a proven token.
        let mut predecessor = false;
        let mut pending = vec![guard];
        let mut visited = BTreeSet::new();
        while let Some(state) = pending.pop() {
            analysis_charge(remaining)?;
            if !visited.insert(state) {
                continue;
            }
            if boundaries.contains(&state) {
                return Ok(false);
            }
            predecessor |= token_entries.contains(&state);
            let calls = call_predecessors.get(&state);
            for &(source, target) in calls.into_iter().flatten() {
                analysis_charge(remaining)?;
                let consumes = match call_progress.entry(target) {
                    std::collections::btree_map::Entry::Occupied(proof) => *proof.get(),
                    std::collections::btree_map::Entry::Vacant(proof) => {
                        let first = self.proof_closure(
                            [AnalysisConfiguration {
                                state: target,
                                alternative: 0,
                                calls: Vec::new(),
                            }]
                            .into(),
                            true,
                            remaining,
                            self.call_depth(),
                            true,
                        )?;
                        *proof.insert(
                            first.returned.is_empty()
                                && !first.tokens.is_empty()
                                && !first.tokens.contains_key(&PredictionSymbol::End),
                        )
                    }
                };
                if consumes {
                    predecessor = true;
                } else {
                    pending.push(source);
                }
            }
            if let Some(sources) = empty_predecessors.get(&state) {
                pending.extend(sources.iter().copied());
            } else if calls.is_none() && !token_entries.contains(&state) {
                return Ok(false);
            }
        }
        if !predecessor {
            return Ok(false);
        }
        self.required_suffix_body(guard, remaining)
    }

    fn required_suffix_body(&self, guard: usize, remaining: &mut usize) -> Result<bool, String> {
        match self.states[guard].edges.as_slice() {
            [Edge::First { target, path }] => {
                let Some(tokens) = self.first_guards.get(path) else {
                    return Ok(false);
                };
                let stop = self
                    .decisions
                    .get(&format!("{path}/recovery"))
                    .and_then(|boundary| match boundary.entries.as_slice() {
                        [entry, stop] if *entry == guard => Some(*stop),
                        _ => None,
                    });
                let first = self.proof_closure_with_retention(
                    [AnalysisConfiguration {
                        state: *target,
                        alternative: 0,
                        calls: Vec::new(),
                    }]
                    .into(),
                    true,
                    remaining,
                    self.call_depth(),
                    true,
                    ScopedOperandBoundary(stop),
                )?;
                Ok(first.returned.iter().all(|&state| Some(state) == stop)
                    && first.accepting.is_empty()
                    && !first.tokens.contains_key(&PredictionSymbol::End)
                    && first.tokens.keys().eq(tokens))
            }
            [Edge::Full { target, stop, .. }] => {
                let mut rules = BTreeMap::new();
                for &(start, end) in self.rules.values() {
                    analysis_charge(remaining)?;
                    rules.insert(start, end);
                }
                let policy = UniformTokenPolicy {
                    rules,
                    guard_overapproximation: true,
                };
                self.productive_token_operand(
                    *target,
                    *stop,
                    &policy,
                    OperandProgress::Nullable,
                    remaining,
                )
            }
            _ => Ok(false),
        }
    }

    // Disjoint opening tokens determine the alternative within this scope.
    // An empty branch or repeat exit is the default; the caller is parsed
    // after the actual return, using the restored lexical policy.
    fn scoped_nullable_decision(
        &self,
        entries: &[usize],
        exit: Option<usize>,
        rules: &UniformTokenPolicy,
        (reachable, stop): (&BTreeSet<usize>, usize),
        forwarded_choice: bool,
        remaining: &mut usize,
    ) -> Result<Option<ScopedDecision>, String> {
        let mut tokens = BTreeMap::new();
        let mut fallback = exit.map(|exit| entries[exit]);
        let mut returns = BTreeSet::new();
        for (alternative, &entry) in entries.iter().enumerate() {
            let first = self.proof_closure_with_retention(
                [AnalysisConfiguration {
                    state: entry,
                    alternative,
                    calls: Vec::new(),
                }]
                .into(),
                rules.guard_overapproximation,
                remaining,
                self.call_depth(),
                true,
                (rules, stop),
            )?;
            if !first.accepting.is_empty() {
                return Ok(None);
            }
            if !first.returned.is_empty()
                && exit != Some(alternative)
                && fallback.replace(entry).is_some()
            {
                return Ok(None);
            }
            returns.extend(first.returned);
            for token in first.tokens.into_keys() {
                analysis_charge(remaining)?;
                if tokens.insert(token, entry).is_some() {
                    return Ok(None);
                }
            }
        }
        let Some(fallback) = fallback else {
            return Ok(None);
        };
        if forwarded_choice && exit.is_none() && entries.last() == Some(&fallback) {
            // The forwarded rule chooses its consuming arm before the
            // optional suffix can consume the same starter at the return.
            return Ok(Some(ScopedDecision { tokens, fallback }));
        }
        let follow = self.proof_closure_with_retention(
            returns
                .into_iter()
                .map(|state| AnalysisConfiguration {
                    state,
                    alternative: 0,
                    calls: Vec::new(),
                })
                .collect(),
            true,
            remaining,
            self.call_depth(),
            false,
            ScopedOperandFollow(reachable, stop),
        )?;
        if follow
            .tokens
            .keys()
            .any(|symbol| tokens.get(symbol).is_some_and(|&entry| entry != fallback))
        {
            return Ok(None);
        }
        Ok(Some(ScopedDecision { tokens, fallback }))
    }

    // The completion predictor commits as soon as one alternative survives.
    // Ordinary lookahead follows rule edges in the current token stream.
    // A callee changes the policy only during the selected parse.
    fn choice_commits_in_rule(
        &self,
        entries: &[usize],
        rules: &UniformTokenPolicy,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![
            entries
                .iter()
                .enumerate()
                .map(|(alternative, &state)| AnalysisConfiguration {
                    state,
                    alternative,
                    calls: Vec::new(),
                })
                .collect::<BTreeSet<_>>(),
        ];
        let mut seen = BTreeSet::new();
        while let Some(rows) = pending.pop() {
            analysis_charge(remaining)?;
            if rows
                .first()
                .is_none_or(|first| rows.iter().all(|row| row.alternative == first.alternative))
                || !seen.insert(rows.clone())
            {
                continue;
            }
            let closure = match self.proof_closure_with_retention(
                rows,
                rules.guard_overapproximation,
                remaining,
                self.call_depth(),
                true,
                rules,
            ) {
                Ok(closure) => closure,
                Err(error) if error == "Incompatible token policy in shared-prefix proof" => {
                    return Ok(false);
                }
                Err(error) => return Err(error),
            };
            if !closure.accepting.is_empty() || !closure.returned.is_empty() {
                return Ok(false);
            }
            pending.extend(closure.tokens.into_values());
        }
        Ok(true)
    }

    fn ordered_token_predicates(
        &self,
        entries: [(usize, bool); 2],
        policy: &UniformTokenPolicy,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut saw_full = false;
        for (entry, already_productive) in entries {
            match self.states[entry].edges.as_slice() {
                [Edge::First { path, .. }]
                    if self
                        .first_guards
                        .get(path)
                        .is_some_and(|tokens| !tokens.is_empty()) => {}
                [Edge::Full { target, stop, .. }] => {
                    saw_full = true;
                    if !already_productive
                        && !self.productive_token_operand(
                            *target,
                            *stop,
                            policy,
                            OperandProgress::RequiredToken,
                            remaining,
                        )?
                    {
                        return Ok(false);
                    }
                }
                _ => return Ok(false),
            }
        }
        Ok(saw_full)
    }

    // Check every operand path up to its authored stop. Calls return to their
    // own follow states. Repeated paths must consume a token before returning
    // to the same position. Require a nonempty operand when it must provide
    // prediction evidence. Inline syntax may return empty.
    fn productive_token_operand(
        &self,
        start: usize,
        stop: usize,
        policy: &UniformTokenPolicy,
        progress: OperandProgress,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut token_starts = vec![(start, Vec::<PrefixReturn>::new(), 0usize, false)];
        let mut pending = Vec::new();
        let mut visiting = BTreeSet::new();
        let mut complete = BTreeSet::new();
        let mut recursive_returns = BTreeMap::new();
        let mut reached_stop = false;
        // Traverse only zero-token edges on the active stack. A token
        // successor starts a new walk once that stack is empty.
        while let Some((position, finished)) = pending
            .pop()
            .or_else(|| token_starts.pop().map(|position| (position, false)))
        {
            analysis_charge(remaining)?;
            if finished {
                visiting.remove(&position);
                complete.insert(position);
                continue;
            }
            if complete.contains(&position) {
                continue;
            }
            if position.0 == stop && position.1.is_empty() {
                if progress == OperandProgress::RequiredToken && !position.3 {
                    return Ok(false);
                }
                reached_stop = true;
                complete.insert(position);
                continue;
            }
            if !visiting.insert(position.clone()) {
                return Ok(false);
            }
            let (state, returns, advanced_frames, consumed) = position;
            pending.push(((state, returns.clone(), advanced_frames, consumed), true));
            let state = &self.states[state];
            if state.rule_stop {
                let Some((frame, parents)) = returns.split_last() else {
                    return Ok(false);
                };
                pending.push((
                    (
                        frame.follow,
                        parents.to_vec(),
                        advanced_frames.min(parents.len()),
                        consumed,
                    ),
                    false,
                ));
                continue;
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                let next = match edge {
                    Edge::Epsilon(next) | Edge::Action(next) => {
                        (*next, returns.clone(), advanced_frames, consumed)
                    }
                    Edge::First { path, target }
                        if policy.guard_overapproximation
                            && self.first_guards.contains_key(path) =>
                    {
                        (*target, returns.clone(), advanced_frames, consumed)
                    }
                    Edge::Full { target, .. } if policy.guard_overapproximation => {
                        (*target, returns.clone(), advanced_frames, consumed)
                    }
                    Edge::Token(symbol, next) if *symbol != PredictionSymbol::End => {
                        token_starts.push((*next, returns.clone(), returns.len(), true));
                        continue;
                    }
                    Edge::Call { target, follow } => {
                        let Some(&callee_stop) = policy.rules.get(target) else {
                            return Ok(false);
                        };
                        if let Some(index) = returns.iter().position(|frame| frame.entry == *target)
                        {
                            if index >= advanced_frames {
                                return Ok(false);
                            }
                            if progress != OperandProgress::BaseReturn {
                                if let std::collections::btree_map::Entry::Vacant(summary) =
                                    recursive_returns.entry(*target)
                                {
                                    // Prove a real return without relying on
                                    // the summary being checked. The exact
                                    // first closure identifies empty returns.
                                    let has_base_return = self.productive_token_operand(
                                        *target,
                                        callee_stop,
                                        policy,
                                        OperandProgress::BaseReturn,
                                        remaining,
                                    )?;
                                    let first = self.proof_closure_with_retention(
                                        [AnalysisConfiguration {
                                            state: *target,
                                            alternative: 0,
                                            calls: Vec::new(),
                                        }]
                                        .into(),
                                        policy.guard_overapproximation,
                                        remaining,
                                        self.call_depth(),
                                        true,
                                        policy,
                                    )?;
                                    if !has_base_return {
                                        return Ok(false);
                                    }
                                    summary.insert((
                                        !first.returned.is_empty(),
                                        !first.tokens.is_empty(),
                                    ));
                                }
                                let (nullable, consuming) = recursive_returns[target];
                                if nullable {
                                    pending.push((
                                        (*follow, returns.clone(), advanced_frames, consumed),
                                        false,
                                    ));
                                }
                                if consuming {
                                    token_starts.push((
                                        *follow,
                                        returns.clone(),
                                        returns.len(),
                                        true,
                                    ));
                                }
                            }
                            continue;
                        }
                        if returns.len() >= self.call_depth() {
                            return Ok(false);
                        }
                        let mut next_returns = returns.clone();
                        next_returns.push(PrefixReturn {
                            entry: *target,
                            follow: *follow,
                        });
                        (*target, next_returns, advanced_frames, consumed)
                    }
                    _ => return Ok(false),
                };
                pending.push((next, false));
            }
        }
        Ok(reached_stop)
    }

    // Two full predicates can share an opening keyword when their mandatory
    // keyword sequences disagree before either predicate can complete.
    fn full_predicates_have_distinct_keywords(
        &self,
        left: usize,
        right: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let [
            Edge::Full {
                target: left,
                stop: left_stop,
                ..
            },
        ] = self.states[left].edges.as_slice()
        else {
            return Ok(false);
        };
        let [
            Edge::Full {
                target: right,
                stop: right_stop,
                ..
            },
        ] = self.states[right].edges.as_slice()
        else {
            return Ok(false);
        };
        let (mut left, mut right) = (*left, *right);
        while left != *left_stop && right != *right_stop {
            analysis_charge(remaining)?;
            match (
                self.states[left].edges.as_slice(),
                self.states[right].edges.as_slice(),
            ) {
                ([Edge::Epsilon(next)], _) => left = *next,
                (_, [Edge::Epsilon(next)]) => right = *next,
                (
                    [Edge::Token(PredictionSymbol::Keyword(a), next_left)],
                    [Edge::Token(PredictionSymbol::Keyword(b), next_right)],
                ) => {
                    if a != b {
                        return Ok(true);
                    }
                    (left, right) = (*next_left, *next_right);
                }
                _ => return Ok(false),
            }
        }
        Ok(false)
    }

    // Follow epsilon edges and helper calls without reading input. Keep exact
    // return frames so lookahead cannot escape the owning alternative.
    fn recursive_prefix_frontier<'graph>(
        &'graph self,
        first: PrefixCursor,
        PrefixBoundary {
            owner,
            stop,
            expand_recursive_calls,
        }: PrefixBoundary,
        cycle_entry: Option<usize>,
        witnesses: &mut PrefixWitnesses,
        remaining: &mut usize,
    ) -> Result<PrefixFrontier<'graph>, String> {
        let mut pending = vec![first];
        let mut visited = BTreeSet::new();
        let mut frontier = Vec::new();
        while let Some(cursor) = pending.pop() {
            analysis_charge(remaining)?;
            if Some(cursor.state) == stop && cursor.returns.is_empty() {
                continue;
            }
            if !visited.insert(cursor.clone()) {
                continue;
            }
            let state = &self.states[cursor.state];
            if state.rule_stop {
                let mut cursor = cursor;
                if let Some(frame) = cursor.returns.pop() {
                    cursor.state = frame.follow;
                    pending.push(cursor);
                } else if stop.is_none()
                    && cycle_entry.is_none()
                    && cursor.callers.len() < self.call_depth()
                {
                    for &follow in &state.follow {
                        analysis_charge(remaining)?;
                        let mut next = cursor.clone();
                        next.state = follow;
                        next.callers.push(follow);
                        pending.push(next);
                    }
                }
                continue;
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(next)
                    | Edge::First { target: next, .. }
                    | Edge::Full { target: next, .. }
                        if cursor.predicate_hidden || matches!(edge, Edge::Epsilon(_)) =>
                    {
                        // A predicate after a token or model action is inside
                        // the branch. Its operand can still reach the same call.
                        pending.push(PrefixCursor {
                            state: *next,
                            ..cursor.clone()
                        });
                    }
                    Edge::Action(next) => {
                        // The action consumes no input and is never executed
                        // by prediction. It ends entry-predicate visibility.
                        pending.push(PrefixCursor {
                            state: *next,
                            predicate_hidden: true,
                            ..cursor.clone()
                        });
                    }
                    Edge::Token(symbol, next) if *symbol != PredictionSymbol::End => {
                        frontier.push((
                            PrefixStart::Token(symbol),
                            PrefixCursor {
                                state: *next,
                                predicate_hidden: true,
                                ..cursor.clone()
                            },
                        ));
                    }
                    Edge::Call { target, follow } => {
                        if let std::collections::btree_map::Entry::Vacant(witness) =
                            witnesses.calls.entry(*target)
                        {
                            let result = if *target == owner {
                                PrefixCall {
                                    recursive: true,
                                    returned: false,
                                    can_expand: false,
                                }
                            } else {
                                let (recursive, returned) = self.recursion_and_return_witness(
                                    *target,
                                    self.call_depth(),
                                    remaining,
                                    None,
                                    None,
                                )?;
                                let can_expand = if recursive {
                                    !self.prefix_rule_can_reenter(*target, remaining)?
                                } else {
                                    returned
                                };
                                PrefixCall {
                                    recursive,
                                    returned,
                                    can_expand,
                                }
                            };
                            witness.insert(result);
                        }
                        let witness = &witnesses.calls[target];
                        if witness.recursive {
                            frontier.push((PrefixStart::RecursiveCall(*target), cursor.clone()));
                        } else if witness.returned
                            && cursor.returns.len() + cursor.callers.len() < self.call_depth()
                        {
                            // A shared helper can continue directly. Comparing
                            // it with another spelling requires its token path.
                            frontier.push((
                                PrefixStart::ReturningCall(*target),
                                PrefixCursor {
                                    state: *follow,
                                    ..cursor.clone()
                                },
                            ));
                        }
                        // A cycle probe follows intermediate rules. A guard
                        // probe can also compare inline tokens with a call body.
                        // Neither expands an entry already on the stack.
                        let expand = witness.can_expand
                            || cycle_entry
                                .or(expand_recursive_calls.then_some(owner))
                                .is_some_and(|entry| {
                                    *target != entry
                                        && !cursor
                                            .returns
                                            .iter()
                                            .any(|frame| frame.entry == *target)
                                });
                        if expand && cursor.returns.len() + cursor.callers.len() < self.call_depth()
                        {
                            let mut returns = cursor.returns.clone();
                            returns.push(PrefixReturn {
                                entry: *target,
                                follow: *follow,
                            });
                            pending.push(PrefixCursor {
                                state: *target,
                                returns,
                                ..cursor.clone()
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(frontier)
    }

    // A call can reach some recursive rule without belonging to that cycle.
    // Follow such a wrapper's real tokens, but keep recursive entries opaque.
    fn prefix_rule_can_reenter(&self, entry: usize, remaining: &mut usize) -> Result<bool, String> {
        let mut pending = vec![entry];
        let mut visited = BTreeSet::new();
        while let Some(index) = pending.pop() {
            analysis_charge(remaining)?;
            if !visited.insert(index) || self.states[index].rule_stop {
                continue;
            }
            for edge in &self.states[index].edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Call { target, follow } => {
                        if *target == entry {
                            return Ok(true);
                        }
                        pending.extend([*target, *follow]);
                    }
                    Edge::Epsilon(target)
                    | Edge::Action(target)
                    | Edge::Token(_, target)
                    | Edge::First { target, .. }
                    | Edge::Full { target, .. } => pending.push(*target),
                }
            }
        }
        Ok(false)
    }

    fn shared_recursive_prefix(
        &self,
        first: (PrefixCursor, PrefixCursor),
        boundary: PrefixBoundary,
        witnesses: &mut PrefixWitnesses,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![first];
        let mut visited = BTreeSet::new();
        while let Some((left, right)) = pending.pop() {
            analysis_charge(remaining)?;
            if left.same_position(&right) || !visited.insert((left.clone(), right.clone())) {
                continue;
            }
            let left =
                self.recursive_prefix_frontier(left, boundary, None, witnesses, remaining)?;
            let right =
                self.recursive_prefix_frontier(right, boundary, None, witnesses, remaining)?;
            for (left_head, left_cursor) in left {
                for (right_head, right_cursor) in &right {
                    analysis_charge(remaining)?;
                    if left_cursor.same_position(right_cursor)
                        || !left_cursor.shares_caller_context(right_cursor)
                    {
                        continue;
                    }
                    match (&left_head, right_head) {
                        (
                            PrefixStart::RecursiveCall(left_target),
                            PrefixStart::RecursiveCall(right_target),
                        ) => {
                            if self.recursive_prefixes_overlap(
                                (*left_target, left_cursor.predicate_hidden),
                                (*right_target, right_cursor.predicate_hidden),
                                boundary,
                                witnesses,
                                remaining,
                            )? {
                                return Ok(true);
                            }
                        }
                        _ if &left_head == right_head => {
                            pending.push((left_cursor.clone(), right_cursor.clone()));
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(false)
    }

    fn recursive_prefixes_overlap(
        &self,
        left: CycleEntry,
        right: CycleEntry,
        boundary: PrefixBoundary,
        witnesses: &mut PrefixWitnesses,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        if left.0 == right.0 {
            return Ok(true);
        }
        // Wrappers will expose their actual recursive calls in the ordinary
        // prefix walk. Only cycle entries are considered as restart points.
        if witnesses.calls[&left.0].can_expand || witnesses.calls[&right.0].can_expand {
            return Ok(false);
        }
        let key = (left, right);
        if let Some(&overlap) = witnesses.overlapping_cycles.get(&key) {
            return Ok(overlap);
        }
        // This is an early witness search. An inconclusive attempt must leave
        // work for the ordinary predictor. Charge its actual cost to the same
        // compiler budget, across all cycle pairs of this choice.
        let allowance = (*remaining).min(witnesses.cycle_work);
        if allowance == 0 {
            return Ok(false);
        }
        let mut search_work = allowance;
        let result = self.has_matching_recursive_cycles(key, boundary, witnesses, &mut search_work);
        let spent = allowance - search_work;
        *remaining -= spent;
        witnesses.cycle_work -= spent;
        match result {
            Ok(overlap) => {
                witnesses.overlapping_cycles.insert(key, overlap);
                Ok(overlap)
            }
            Err(error) if search_work == 0 && error == "Grammar prediction budget exceeded" => {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    // Both rules must return to their own recursive entry after the same
    // nonempty token sequence. A rule may start its next cycle while the other
    // still consumes tokens from its current cycle. The pending return suffix
    // stays outside this proof, which ends at reentry.
    fn has_matching_recursive_cycles(
        &self,
        (left_entry, right_entry): (CycleEntry, CycleEntry),
        boundary: PrefixBoundary,
        witnesses: &mut PrefixWitnesses,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let start = |state, predicate_hidden| PrefixCursor {
            state,
            returns: Vec::new(),
            callers: Vec::new(),
            predicate_hidden,
        };
        let mut pending = vec![(
            start(left_entry.0, left_entry.1),
            start(right_entry.0, right_entry.1),
            false,
        )];
        let mut visited = BTreeSet::new();
        while let Some((left, right, matched_token)) = pending.pop() {
            analysis_charge(remaining)?;
            if !visited.insert((left.clone(), right.clone(), matched_token)) {
                continue;
            }
            let left_heads = self.recursive_prefix_frontier(
                left.clone(),
                boundary,
                Some(left_entry.0),
                witnesses,
                remaining,
            )?;
            let right_heads = self.recursive_prefix_frontier(
                right.clone(),
                boundary,
                Some(right_entry.0),
                witnesses,
                remaining,
            )?;
            if matched_token {
                let left_reenters = left_heads
                    .iter()
                    .any(|(head, _)| *head == PrefixStart::RecursiveCall(left_entry.0));
                let right_reenters = right_heads
                    .iter()
                    .any(|(head, _)| *head == PrefixStart::RecursiveCall(right_entry.0));
                if left_reenters && right_reenters {
                    return Ok(true);
                }
                if left_reenters {
                    pending.push((start(left_entry.0, true), right, true));
                }
                if right_reenters {
                    pending.push((left, start(right_entry.0, true), true));
                }
            }
            for (left_head, left_cursor) in left_heads {
                if matches!(left_head, PrefixStart::RecursiveCall(_)) {
                    continue;
                }
                for (right_head, right_cursor) in &right_heads {
                    analysis_charge(remaining)?;
                    if &left_head == right_head {
                        pending.push((
                            left_cursor.clone(),
                            right_cursor.clone(),
                            matched_token || matches!(left_head, PrefixStart::Token(_)),
                        ));
                    }
                }
            }
        }
        Ok(false)
    }

    /// Completion's prerequisite uses the existing conservative proof with the
    /// same caller-owned work allowance; no per-decision allowance is created.
    pub(super) fn verify_completion_decision_remaining(
        &self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        self.verify_disjoint_remaining(path, false, Reuse::Relative, remaining)
    }
    pub(super) fn verify_completion_decision_with_verification(
        &self,
        path: &str,
        remaining: &mut usize,
        verification: CompletionVerification,
    ) -> Result<(), String> {
        match verification {
            CompletionVerification::Legacy => {
                self.verify_completion_decision_remaining(path, remaining)
            }
            CompletionVerification::GuardOverapproximation
            | CompletionVerification::GuardedKeywordAlternatives => {
                self.verify_disjoint_remaining(path, true, Reuse::Relative, remaining)
            }
            CompletionVerification::BoundedGuardOverapproximation
            | CompletionVerification::InputCheckedCompletion => {
                self.verify_disjoint_with_discovery_remaining(path, remaining, Some(2000))
            }
        }
    }

    // A source-owned compiler graph supplies these real repeat/fanout entries.
    // This proves iteration progress and exact loop topology, NOT disjointness.
    // The already-existing completion executor must select each actual-input
    // branch with the canonical Decision predictor, checkpoint and rewind.
    pub(super) fn input_checked_literal_repeat(
        &self,
        path: &str,
        decision: &super::Decision,
        points: &[usize],
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let [body, end] = decision.entries.as_slice() else {
            return Ok(false);
        };
        if !path.ends_with("/repeat")
            || decision.exit != Some(1)
            || body == end
            || points.is_empty()
        {
            return Ok(false);
        }
        analysis_charge(remaining)?;
        let body_state = self
            .states
            .get(*body)
            .ok_or("Dangling input-checked repeat body")?;
        let [Edge::Token(PredictionSymbol::Keyword(literal), call)] = body_state.edges.as_slice()
        else {
            return Ok(false);
        };
        if literal.is_empty() || body_state.accepting || body_state.rule_stop {
            return Ok(false);
        }
        analysis_charge(remaining)?;
        let call_state = self
            .states
            .get(*call)
            .ok_or("Dangling input-checked token continuation")?;
        let [Edge::Call { follow, .. }] = call_state.edges.as_slice() else {
            return Ok(false);
        };
        if call_state.accepting || call_state.rule_stop || follow == end {
            return Ok(false);
        }
        for &point in points {
            analysis_charge(remaining)?;
            let choice = self
                .states
                .get(point)
                .ok_or("Dangling input-checked repeat choice")?;
            if choice.accepting
                || choice.rule_stop
                || !matches!(choice.edges.as_slice(),
                [Edge::Epsilon(a),Edge::Epsilon(b)] if a==body && b==end)
            {
                return Ok(false);
            }
            // '+' returns directly to its completed-iteration choice. '*'
            // returns through its one real back edge. Optional/ordinary choices
            // do not satisfy either loop shape; initial entry is not rewritten.
            if *follow != point {
                analysis_charge(remaining)?;
                let back = self
                    .states
                    .get(*follow)
                    .ok_or("Dangling input-checked repeat back edge")?;
                if back.accepting
                    || back.rule_stop
                    || !matches!(back.edges.as_slice(),
                    [Edge::Epsilon(target)] if *target==point)
                {
                    return Ok(false);
                }
            }
        }
        // Only after direct structural eligibility use the SAME charged closure
        // walker. No Call/guard can precede the mandatory visible nonempty token;
        // no depth error is caught and no incomplete proof becomes eligibility.
        let confirmed = self.proof_closure(
            [AnalysisConfiguration {
                state: *body,
                alternative: 0,
                calls: Vec::new(),
            }]
            .into(),
            true,
            remaining,
            0,
            true,
        )?;
        if !confirmed.accepting.is_empty()
            || !confirmed.returned.is_empty()
            || confirmed.tokens.len() != 1
        {
            return Err("Input-checked progress proof changed".into());
        }
        let (_, targets) = confirmed
            .tokens
            .first_key_value()
            .ok_or("Missing input-checked token row")?;
        analysis_charge(remaining)?;
        if targets.len() != 1
            || targets
                .iter()
                .any(|row| row.state != *call || !row.calls.is_empty())
        {
            return Err("Input-checked token continuation changed".into());
        }
        Ok(true)
    }

    // Exact Call -> mandatory literal -> repeat return. A successful callee
    // return must cross that consuming edge, even if the callee is nullable.
    // This proves progress, not disjointness or successful callee termination.
    pub(super) fn input_checked_call_suffix_repeat(
        &self,
        path: &str,
        decision: &super::Decision,
        points: &[usize],
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let [body, end] = decision.entries.as_slice() else {
            return Ok(false);
        };
        if !path.ends_with("/repeat")
            || decision.exit != Some(1)
            || body == end
            || points.is_empty()
        {
            return Ok(false);
        }
        analysis_charge(remaining)?;
        let body_state = self
            .states
            .get(*body)
            .ok_or("Dangling input-checked suffix body")?;
        let [Edge::Call { target, follow }] = body_state.edges.as_slice() else {
            return Ok(false);
        };
        if body_state.accepting || body_state.rule_stop || follow == end {
            return Ok(false);
        }
        // Do not hide malformed targets merely because this local proof does
        // not need to execute or statically expand the callee's language.
        analysis_charge(remaining)?;
        self.states
            .get(*target)
            .ok_or("Dangling input-checked suffix callee")?;
        analysis_charge(remaining)?;
        let suffix = self
            .states
            .get(*follow)
            .ok_or("Dangling input-checked suffix token")?;
        let [Edge::Token(PredictionSymbol::Keyword(word), done)] = suffix.edges.as_slice() else {
            return Ok(false);
        };
        if word.is_empty() || suffix.accepting || suffix.rule_stop || done == end {
            return Ok(false);
        }
        for &point in points {
            analysis_charge(remaining)?;
            let choice = self
                .states
                .get(point)
                .ok_or("Dangling input-checked suffix choice")?;
            if choice.accepting
                || choice.rule_stop
                || !matches!(choice.edges.as_slice(),
                [Edge::Epsilon(a), Edge::Epsilon(b)] if a == body && b == end)
            {
                return Ok(false);
            }
            if *done != point {
                analysis_charge(remaining)?;
                let back = self
                    .states
                    .get(*done)
                    .ok_or("Dangling input-checked suffix back edge")?;
                if back.accepting
                    || back.rule_stop
                    || !matches!(back.edges.as_slice(),
                    [Edge::Epsilon(next)] if *next == point)
                {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    // An exact ordinary Alternative has no iteration progress obligation.
    // InputChecked still executes its existing per-input canonical Decision.
    // This does not certify an acyclic call graph or authorize recursive First
    // commitment; the enclosing scope refuses that metadata before this check.
    pub(super) fn input_checked_ordinary_choice(
        &self,
        path: &str,
        decision: &super::Decision,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        if !path.ends_with("/choice") || decision.exit.is_some() || decision.entries.len() < 2 {
            return Ok(false);
        }
        // The enclosing scope already bound every exact ordered fanout to this
        // same Decision. Entry guards retain their existing priority/visibility
        // route; this additional path grants none of their authority.
        for &entry in &decision.entries {
            analysis_charge(remaining)?;
            let state = self
                .states
                .get(entry)
                .ok_or("Dangling input-checked choice entry")?;
            if state.accepting || state.rule_stop {
                return Ok(false);
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                if matches!(edge, Edge::First { .. } | Edge::Full { .. }) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    // Conditional multiway eligibility only. The enclosing scope binds every
    // actual ordered fanout and checks all nested decisions, guard visibility
    // and escaped returns. The source companion separately binds every entry.
    // No FIRST/disjointness or recursive commitment authority is produced here.
    pub(super) fn input_checked_multiway_choice(
        &self,
        path: &str,
        decision: &super::Decision,
        reached: &BTreeSet<usize>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        if !path.ends_with("/choice") || decision.exit.is_some() || decision.entries.len() < 2 {
            return Ok(false);
        }
        for (ordinal, &entry) in decision.entries.iter().enumerate() {
            analysis_charge(remaining)?;
            let state = self
                .states
                .get(entry)
                .ok_or("Dangling input-checked multiway entry")?;
            if state.accepting || state.rule_stop || state.edges.is_empty() {
                return Ok(false);
            }
            // This ordered prefix check is actual paid work, not a rule-name or
            // source-token shortcut. Preserve all distinct alternative owners.
            for &previous in &decision.entries[..ordinal] {
                analysis_charge(remaining)?;
                if previous == entry {
                    return Ok(false);
                }
            }
            let levels = usize::BITS as usize - reached.len().max(1).leading_zeros() as usize;
            for _ in 0..1 + 2 * levels {
                analysis_charge(remaining)?;
            }
            if !reached.contains(&entry) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // Exact Call(body) | (Guard(prefix) Call(the SAME body)) shape, where
    // Guard is Full or a source-bound First over one canonical prefix Call. This
    // proves a bound per-input replay site, never global disjointness or a
    // commitment for the earlier unguarded alternative. All ordinary entries
    // and the post-guard continuation share one canonical callee and join.
    pub(super) fn input_checked_asymmetric_guarded_choice(
        &self,
        path: &str,
        decision: &super::Decision,
        reached: &BTreeSet<usize>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        self.input_checked_asymmetric_guarded_shape(path, decision, Some(reached), remaining)
    }

    // A shape-only exclusion preserves the qualified direct-prefix pair route.
    // None additionally requires one prefix Call and never grants authority;
    // Some(reached) retains the original broader Full-prefix witness unchanged.
    pub(super) fn input_checked_asymmetric_guarded_shape(
        &self,
        path: &str,
        decision: &super::Decision,
        reached: Option<&BTreeSet<usize>>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let [plain, guarded] = decision.entries.as_slice() else {
            return Ok(false);
        };
        if !path.ends_with("/choice") || decision.exit.is_some() || plain == guarded {
            return Ok(false);
        }
        for &entry in &decision.entries {
            analysis_charge(remaining)?;
            let state = self
                .states
                .get(entry)
                .ok_or("Dangling input-checked guarded entry")?;
            if state.accepting || state.rule_stop {
                return Ok(false);
            }
        }
        let [
            Edge::Call {
                target: body,
                follow: join,
            },
        ] = self.states[*plain].edges.as_slice()
        else {
            return Ok(false);
        };
        // Normalize two EXISTING canonical guard representations. Full already
        // records the operand end. First is eligible only when its actual operand
        // is one canonical Call, whose real return supplies that SAME boundary.
        let (prefix, suffix, prefix_callee) = match self.states[*guarded].edges.as_slice() {
            [Edge::Full { target, stop, .. }] => (*target, *stop, None),
            [
                Edge::First {
                    path: guard_path,
                    target,
                },
            ] => {
                let base = path
                    .strip_suffix("/choice")
                    .ok_or("Missing guarded choice base")?;
                let comparison = 1usize
                    .checked_add(base.len().max(guard_path.len()).div_ceil(64))
                    .ok_or("Input-checked guard path comparison overflow")?;
                for _ in 0..comparison {
                    analysis_charge(remaining)?;
                }
                let Some(branch) = guard_path
                    .strip_prefix(base)
                    .and_then(|tail| tail.strip_prefix("/a1"))
                else {
                    return Ok(false);
                };
                analysis_charge(remaining)?;
                if !branch.is_empty() && !branch.starts_with('/') {
                    return Ok(false);
                }
                let levels =
                    usize::BITS as usize - self.first_guards.len().max(1).leading_zeros() as usize;
                let lookup = levels
                    .checked_mul(2)
                    .and_then(|n| n.checked_mul(1 + guard_path.len().div_ceil(64)))
                    .and_then(|n| n.checked_add(1))
                    .ok_or("Input-checked First guard lookup overflow")?;
                for _ in 0..lookup {
                    analysis_charge(remaining)?;
                }
                if self
                    .first_guards
                    .get(guard_path)
                    .is_none_or(|symbols| symbols.is_empty())
                {
                    return Ok(false);
                }
                analysis_charge(remaining)?;
                let operand = self
                    .states
                    .get(*target)
                    .ok_or("Dangling input-checked First operand")?;
                let [
                    Edge::Call {
                        target: callee,
                        follow,
                    },
                ] = operand.edges.as_slice()
                else {
                    return Ok(false);
                };
                (*target, *follow, Some(*callee))
            }
            _ => return Ok(false),
        };
        let (prefix, suffix) = (&prefix, &suffix);
        if prefix == suffix || suffix == join || prefix == body {
            return Ok(false);
        }
        if reached.is_none() {
            // Only the previously qualified single-prefix pair bypasses fresh
            // conditional admission. Complex Full operands need their own new
            // conditional obligation even when the broader old shape could fit.
            analysis_charge(remaining)?;
            let operand = self
                .states
                .get(*prefix)
                .ok_or("Dangling direct-prefix pair exclusion")?;
            if !matches!(operand.edges.as_slice(),
                [Edge::Call { follow, .. }] if follow == suffix)
            {
                return Ok(false);
            }
        }
        for index in [*plain, *guarded, *body, *join, *prefix, *suffix] {
            if let Some(reached) = reached {
                let levels = usize::BITS as usize - reached.len().max(1).leading_zeros() as usize;
                let lookup = levels
                    .checked_mul(2)
                    .and_then(|n| n.checked_add(1))
                    .ok_or("Input-checked guarded lookup overflow")?;
                for _ in 0..lookup {
                    analysis_charge(remaining)?;
                }
                if !reached.contains(&index) {
                    return Ok(false);
                }
            }
            analysis_charge(remaining)?;
            if self.states.get(index).is_none_or(|state| state.accepting) {
                return Ok(false);
            }
        }
        analysis_charge(remaining)?;
        if self.states[*prefix].rule_stop
            || self.states[*suffix].rule_stop
            || !matches!(self.states[*suffix].edges.as_slice(),
                [Edge::Call { target, follow }] if target == body && follow == join)
        {
            return Ok(false);
        }
        let mut owners = 0usize;
        let mut prefix_owners = 0usize;
        for &(start, stop) in self.rules.values() {
            analysis_charge(remaining)?;
            // Operand endpoints are fresh source-expression states, not a
            // foreign rule start/stop smuggled into the Full boundary.
            if [start, stop].iter().any(|i| i == prefix || i == suffix) {
                return Ok(false);
            }
            analysis_charge(remaining)?;
            let prefix_owner = prefix_callee == Some(start);
            if start != *body && !prefix_owner {
                continue;
            }
            if start == *body {
                owners += 1;
            }
            if prefix_owner {
                prefix_owners += 1;
            }
            analysis_charge(remaining)?;
            let end = self
                .states
                .get(stop)
                .ok_or("Dangling input-checked callee stop")?;
            if !end.rule_stop || end.accepting || !end.edges.is_empty() {
                return Ok(false);
            }
        }
        Ok(owners == 1 && (prefix_callee.is_none() || prefix_owners == 1))
    }

    // This exact control flow executes at most once per invocation: body ends
    // at a fresh done state whose sole edge is the actual optional end. Unlike
    // a loop it needs no consuming-progress proof, even for a nullable callee.
    pub(super) fn input_checked_one_shot_optional(
        &self,
        path: &str,
        decision: &super::Decision,
        points: &[usize],
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let [body, end] = decision.entries.as_slice() else {
            return Ok(false);
        };
        if !path.ends_with("/repeat")
            || decision.exit != Some(1)
            || body == end
            || points.is_empty()
        {
            return Ok(false);
        }
        analysis_charge(remaining)?;
        let state = self
            .states
            .get(*body)
            .ok_or("Dangling input-checked optional body")?;
        if state.accepting || state.rule_stop {
            return Ok(false);
        }
        let done = match state.edges.as_slice() {
            [Edge::Call { target, follow }] => {
                analysis_charge(remaining)?;
                self.states
                    .get(*target)
                    .ok_or("Dangling input-checked optional callee")?;
                *follow
            }
            [Edge::Token(PredictionSymbol::Keyword(word), target)] if !word.is_empty() => *target,
            _ => return Ok(false),
        };
        if done == *body || done == *end {
            return Ok(false);
        }
        analysis_charge(remaining)?;
        let completed = self
            .states
            .get(done)
            .ok_or("Dangling input-checked optional done")?;
        if completed.accepting
            || completed.rule_stop
            || !matches!(completed.edges.as_slice(),
            [Edge::Epsilon(target)] if target == end)
        {
            return Ok(false);
        }
        for &point in points {
            analysis_charge(remaining)?;
            if point == *end || point == done {
                return Ok(false);
            }
            let choice = self
                .states
                .get(point)
                .ok_or("Dangling input-checked optional choice")?;
            if choice.accepting
                || choice.rule_stop
                || !matches!(choice.edges.as_slice(),
                [Edge::Epsilon(a),Edge::Epsilon(b)] if a == body && b == end)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Prove disjointness without using guards or model actions to resolve overlap.
    pub fn verify_disjoint_decision(&self, path: &str) -> Result<(), String> {
        self.verify_disjoint(path, false, Reuse::None)
    }
    /// Prove the larger language obtained by removing admitted guard restrictions.
    pub(crate) fn verify_disjoint_with_guard_overapproximation(
        &self,
        path: &str,
    ) -> Result<(), String> {
        self.verify_disjoint(path, true, Reuse::None)
    }
    /// Reuse exact syntax closures; their construction and propagation share the
    /// same proof budget. Return stacks and call-depth checks remain intact.
    pub(crate) fn verify_disjoint_with_cached_closures(&self, path: &str) -> Result<(), String> {
        self.verify_disjoint(path, true, Reuse::Exact)
    }
    /// Reuse internal syntax work while applying exact caller continuations.
    pub(crate) fn verify_disjoint_with_relative_closures(&self, path: &str) -> Result<(), String> {
        self.verify_disjoint(path, true, Reuse::Relative)
    }
    /// Try a sufficient significant-token proof, then retain exact relative
    /// closure analysis with the same attempt's remaining work allowance.
    pub(crate) fn verify_disjoint_with_projection(&self, path: &str) -> Result<(), String> {
        self.verify_disjoint_with_projection_remaining(path, &mut 10_000)
    }
    pub(crate) fn verify_disjoint_with_certificates(&self, path: &str) -> Result<(), String> {
        self.verify_disjoint_with_certificates_remaining(path, &mut 10_000)
    }
    /// Filter exact caller-aware closures without changing runtime prediction.
    pub(crate) fn verify_disjoint_with_filtered_closures(&self, path: &str) -> Result<(), String> {
        self.verify_disjoint_with_filtered_remaining(path, &mut 10_000)
            .map_err(|message| format!("{message} at prediction decision {path}"))
    }
    fn verify_disjoint_with_filtered_remaining(
        &self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        self.verify_disjoint_with_discovery_remaining(path, remaining, None)
    }
    /// Preserve fallback room when binary initial FIRST discovery is too wide.
    #[cfg(test)]
    pub(crate) fn verify_disjoint_with_bounded_discovery(&self, path: &str) -> Result<(), String> {
        self.verify_disjoint_with_bounded_discovery_remaining(path, &mut 10_000)
    }
    pub(in crate::grammar) fn verify_disjoint_with_bounded_discovery_remaining(
        &self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        self.verify_disjoint_with_discovery_remaining(path, remaining, Some(2000))
            .map_err(|message| format!("{message} at prediction decision {path}"))
    }
    pub(super) fn verify_disjoint_with_discovery_remaining(
        &self,
        path: &str,
        remaining: &mut usize,
        discovery: Option<usize>,
    ) -> Result<(), String> {
        let roots = &self
            .decisions
            .get(path)
            .ok_or("Unknown parser prediction decision")?
            .entries;
        if roots.len() != 2 {
            return self.verify_disjoint_with_certificates_remaining(path, remaining);
        }
        let (projected, exhausted) = if let Some(allowance) = discovery {
            match projection::prove_with_bounded_discovery(self, roots, remaining, allowance)? {
                projection::Discovery::Proven => (true, false),
                projection::Discovery::Inconclusive => (false, false),
                projection::Discovery::Exhausted => (false, true),
            }
        } else {
            (projection::prove(self, roots, remaining)?, false)
        };
        if projected {
            return Ok(());
        }
        let filtered = if exhausted {
            filtered::prove_with_callee_fence(self, roots, remaining)?
        } else {
            filtered::prove(self, roots, remaining)?
        };
        if filtered {
            return Ok(());
        }
        self.verify_disjoint_remaining(path, true, Reuse::Relative, remaining)
    }

    pub(super) fn single_initial_overlap(
        &self,
        entries: &[usize],
        remaining: &mut usize,
    ) -> Result<Option<[usize; 2]>, String> {
        let mut owners = BTreeMap::new();
        let mut pair = None;
        let complete = self.visit_initial_openings(entries, remaining, |symbol, state| {
            match owners.entry(symbol) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(state);
                }
                std::collections::btree_map::Entry::Occupied(slot) => {
                    let current = [*slot.get(), state];
                    if pair.is_some_and(|previous| previous != current) {
                        return false;
                    }
                    pair = Some(current);
                }
            }
            true
        })?;
        Ok(if complete { pair } else { None })
    }

    /// Each overlapping opening must have a structurally equivalent suffix.
    /// Automatic speculation can compare the suffixes of fully guarded arms
    /// directly, including distinct token sequences at the choice boundary.
    pub(super) fn has_shared_suffix_openings(
        &self,
        entries: &[usize],
        backtracking_boundary: Option<BacktrackingChoiceBoundary<'_>>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut owners = BTreeMap::<_, Vec<_>>::new();
        if !self.visit_initial_openings(entries, remaining, |symbol, state| {
            owners.entry(symbol).or_default().push(state);
            true
        })? {
            return Ok(false);
        }
        let mut has_overlap = false;
        for arms in owners.values().filter(|arms| arms.len() > 1) {
            has_overlap = true;
            let mut fallback = None;
            for &arm in arms {
                analysis_charge(remaining)?;
                if !matches!(
                    self.states[arm].edges.as_slice(),
                    [Edge::Full { .. } | Edge::First { .. }]
                ) && fallback.replace(arm).is_some()
                {
                    return Ok(false);
                }
            }
            let (anchor, suffix, distinct_suffix_exit) = if let Some(fallback) = fallback {
                (fallback, fallback, None)
            } else if backtracking_boundary.is_some()
                && let Some(&anchor) = arms.first()
                && let Some(suffix) = self.full_predicate_suffix_start(anchor)
            {
                (anchor, suffix, backtracking_boundary)
            } else {
                return Ok(false);
            };
            for &arm in arms {
                analysis_charge(remaining)?;
                if arm != anchor {
                    let Some(stop) = self.full_predicate_suffix_start(arm) else {
                        return Ok(false);
                    };
                    // For automatic speculation the anchor precedes this arm.
                    if !self.suffixes_have_same_shape(
                        suffix,
                        stop,
                        distinct_suffix_exit,
                        remaining,
                    )? {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(has_overlap)
    }

    // Caller tokens can reach a nullable arm. Only complete, consuming
    // frontiers establish which alternatives can share an opening token.
    fn visit_initial_openings(
        &self,
        entries: &[usize],
        remaining: &mut usize,
        mut visit: impl FnMut(PredictionSymbol, usize) -> bool,
    ) -> Result<bool, String> {
        for (alternative, &state) in entries.iter().enumerate() {
            analysis_charge(remaining)?;
            let initial = AnalysisConfiguration {
                state,
                alternative,
                calls: Vec::new(),
            };
            let proof =
                self.proof_closure([initial].into(), true, remaining, self.call_depth(), true)?;
            if !proof.returned.is_empty() || !proof.accepting.is_empty() || proof.tokens.is_empty()
            {
                return Ok(false);
            }
            for symbol in proof.tokens.into_keys() {
                analysis_charge(remaining)?;
                if !visit(symbol, state) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    fn verify_disjoint_with_certificates_remaining(
        &self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let roots = &self
            .decisions
            .get(path)
            .ok_or("Unknown parser prediction decision")?
            .entries;
        if roots.len() == 2 {
            return self.verify_disjoint_with_projection_remaining(path, remaining);
        }
        if roots.len() > 2 {
            // Retain cheap exact proofs before speculative summary work. This
            // allowance is carved out of this attempt, never refunded on failure.
            let allowance = (*remaining).min(1000);
            let mut early = allowance;
            let result = self.verify_disjoint_remaining(path, true, Reuse::Relative, &mut early);
            *remaining -= allowance - early;
            match result {
                Ok(()) => return Ok(()),
                Err(message) if message == "Grammar prediction budget exceeded" => {}
                Err(message) => return Err(message),
            }
            if projection::prove_certificates(self, roots, remaining)? {
                return Ok(());
            }
        }
        self.verify_disjoint_remaining(path, true, Reuse::Relative, remaining)
    }
    fn verify_disjoint_with_projection_remaining(
        &self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let roots = &self
            .decisions
            .get(path)
            .ok_or("Unknown parser prediction decision")?
            .entries;
        // Use the projected strategy for binary conflicts. Larger decisions
        // retain the existing proof directly, without speculative budget cost.
        if roots.len() != 2 {
            return self.verify_disjoint_remaining(path, true, Reuse::Relative, remaining);
        }
        if projection::prove(self, roots, remaining)? {
            return Ok(());
        }
        self.verify_disjoint_remaining(path, true, Reuse::Relative, remaining)
    }
    fn verify_disjoint(
        &self,
        path: &str,
        guard_overapproximation: bool,
        reuse: Reuse,
    ) -> Result<(), String> {
        self.verify_disjoint_remaining(path, guard_overapproximation, reuse, &mut 10_000)
    }

    fn charge_retained_disjoint_row(
        call_depth: usize,
        retained: &mut Option<usize>,
    ) -> Result<(), String> {
        // NativeV82's larger work grant must account for retained geometry.
        // Charge fixed row and map overhead plus the two indices in each
        // saved return frame before cloning either the row or its key.
        if let Some(remaining) = retained {
            let units = 8 + 2 * call_depth;
            let available = *remaining;
            *remaining = available.saturating_sub(units);
            if available < units {
                return Err("Grammar prediction budget exceeded".into());
            }
        }
        Ok(())
    }

    fn verify_disjoint_remaining(
        &self,
        path: &str,
        guard_overapproximation: bool,
        reuse: Reuse,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let decision = self
            .decisions
            .get(path)
            .ok_or("Unknown parser prediction decision")?;
        let initial: BTreeSet<_> = decision
            .entries
            .iter()
            .enumerate()
            .map(|(alternative, state)| AnalysisConfiguration {
                state: *state,
                alternative,
                calls: Vec::new(),
            })
            .collect();
        let mut pending = VecDeque::from([initial]);
        let mut visited = BTreeSet::new();
        let mut cache = BTreeMap::new();
        let mut templates = BTreeMap::new();
        // Bound ordinary proof geometry independently of the step allowance.
        // Checked runtime admission owns the limits for its companion proof.
        // The same count applies to native and wasm32 allocator layouts.
        let mut retained = (self.ordered_guard_choices && self.runtime_requirement.is_none())
            .then_some(16 * 1024 * 1024);
        while let Some(configurations) = pending.pop_front() {
            analysis_charge(remaining)?;
            if configurations
                .iter()
                .map(|row| row.alternative)
                .collect::<BTreeSet<_>>()
                .len()
                < 2
                || visited.contains(&configurations)
            {
                continue;
            }
            for row in &configurations {
                Self::charge_retained_disjoint_row(row.calls.len(), &mut retained)?;
            }
            visited.insert(configurations.clone());
            let Closure {
                accepting, tokens, ..
            } = if matches!(reuse, Reuse::Exact | Reuse::Relative) {
                let mut combined = Closure::default();
                for row in configurations {
                    analysis_charge(remaining)?;
                    Self::charge_retained_disjoint_row(row.calls.len(), &mut retained)?;
                    let key = (row.state, row.calls.clone());
                    if !cache.contains_key(&key) {
                        // Alternative labels do not affect syntax closure. Use one
                        // local label and restore the caller's label on propagation.
                        let seed = AnalysisConfiguration {
                            alternative: 0,
                            ..row.clone()
                        };
                        let result = if matches!(reuse, Reuse::Relative) {
                            self.relative_proof_closure(
                                [seed].into(),
                                guard_overapproximation,
                                &mut templates,
                                remaining,
                            )?
                        } else {
                            self.proof_closure(
                                [seed].into(),
                                guard_overapproximation,
                                remaining,
                                64,
                                false,
                            )?
                        };
                        for targets in result.tokens.values() {
                            for target in targets {
                                Self::charge_retained_disjoint_row(
                                    target.calls.len(),
                                    &mut retained,
                                )?;
                            }
                        }
                        cache.insert(key.clone(), result);
                    }
                    let result = cache.get(&key).ok_or("Missing cached prediction closure")?;
                    if !result.accepting.is_empty() {
                        combined.accepting.insert(row.alternative);
                    }
                    for (symbol, targets) in &result.tokens {
                        for target in targets {
                            analysis_charge(remaining)?;
                            Self::charge_retained_disjoint_row(target.calls.len(), &mut retained)?;
                            combined.tokens.entry(symbol.clone()).or_default().insert(
                                AnalysisConfiguration {
                                    alternative: row.alternative,
                                    ..target.clone()
                                },
                            );
                        }
                    }
                }
                combined
            } else {
                self.proof_closure(
                    configurations,
                    guard_overapproximation,
                    remaining,
                    64,
                    false,
                )?
            };
            if accepting.len() > 1 {
                let guarded =
                    self.ordered_guard_alternatives(decision, || analysis_charge(remaining))?;
                if accepting.difference(&guarded).count() <= 1 {
                    // Both branches can reach the same continuation. The
                    // visible predicate permits declaration order to settle it.
                    continue;
                }
                return Err("Ambiguous parser prediction requires predicate resolution".into());
            }
            if !accepting.is_empty()
                && tokens
                    .values()
                    .flatten()
                    .any(|row| !accepting.contains(&row.alternative))
            {
                return Err("Ambiguous parser prediction requires predicate resolution".into());
            }
            pending.extend(tokens.into_values());
        }
        Ok(())
    }
    // Look for a short exact overlap before projection explores recursive
    // continuations. Charge the speculative work to the deferred proof pool.
    pub(super) fn try_admit_repeat_overlap(
        &mut self,
        path: &str,
        entry: &str,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        if !path.ends_with("/repeat") {
            return Ok(false);
        }
        let allowance = (*remaining).min(2000);
        let mut work = allowance;
        let outcome = match self.verify_disjoint_remaining(path, true, Reuse::Relative, &mut work) {
            Err(error) if error == "Ambiguous parser prediction requires predicate resolution" => {
                self.admit_ordered_choice(path, entry, &mut work)
            }
            _ => Ok(false),
        };
        *remaining -= allowance - work;
        match outcome {
            Err(error) if error == "Grammar prediction budget exceeded" => Ok(false),
            outcome => outcome,
        }
    }

    /// Certify a partially overlapping unguarded choice using the same token
    /// graph as lookahead. A later branch needs a complete winning witness.
    pub(super) fn admit_ordered_choice(
        &mut self,
        path: &str,
        entry: &str,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        self.admit_ordered_choice_with_policy(path, entry, remaining, false)
    }

    pub(super) fn admit_ordered_choice_with_policy(
        &mut self,
        path: &str,
        entry: &str,
        remaining: &mut usize,
        allow_shadowed_alternatives: bool,
    ) -> Result<bool, String> {
        self.admit_ordered_choice_inner(path, entry, remaining, allow_shadowed_alternatives, None)
    }

    /// A later alternative must win on some prefix within the configured limit.
    /// Entry predicates use their own recognition scope.
    pub(in crate::grammar) fn bind_limited_lookahead(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        limit: std::num::NonZeroU32,
        backtracking: bool,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        if limit.get() == 1
            && self.bind_decision_from_starters(
                path,
                grammar,
                Some(limit),
                backtracking,
                remaining,
            )?
        {
            return Ok(true);
        }
        let decision = self
            .decisions
            .get(path)
            .ok_or("Unknown parser prediction decision")?;
        let guarded = !self
            .ordered_guard_alternatives(decision, || analysis_charge(remaining))?
            .is_empty();
        if !self.admit_ordered_choice_inner(
            path,
            &grammar.entry,
            remaining,
            backtracking,
            Some(limit),
        )? {
            return Err(format!(
                "An alternative is unreachable with parser lookahead {} at {path}",
                limit
            ));
        }
        // Visible predicates still need their source completion proof.
        Ok(!guarded)
    }

    pub(super) fn admit_ordered_choice_inner(
        &mut self,
        path: &str,
        entry: &str,
        remaining: &mut usize,
        allow_shadowed_alternatives: bool,
        lookahead: Option<std::num::NonZeroU32>,
    ) -> Result<bool, String> {
        let Some(decision) = self.decisions.get(path) else {
            return Ok(false);
        };
        if !(path.ends_with("/choice") && decision.exit.is_none() && decision.entries.len() >= 2
            || path.ends_with("/repeat") && decision.exit == Some(1) && decision.entries.len() == 2)
        {
            return Ok(false);
        }
        let guarded = if lookahead.is_some() && self.has_repeat_entry_predicate(path) {
            BTreeSet::from([0])
        } else if lookahead.is_some() {
            self.ordered_guard_alternatives(decision, || analysis_charge(remaining))?
        } else {
            BTreeSet::new()
        };
        let (entry_stop, eof) = self.entry_end_of_input(entry)?;
        // Recovery and named invocations can return directly to EOF. When a
        // rule has authored callers, that extra path cannot establish a win in
        // the generation-time decision at an authored call site.
        let decision_end = path
            .strip_suffix("/choice")
            .and_then(|occurrence| self.decisions.get(&format!("{occurrence}/recovery")))
            .and_then(|occurrence| match occurrence.entries.as_slice() {
                [start, end] if start != end && occurrence.exit.is_none() => Some(*end),
                _ => None,
            });
        let follow = AuthoredChoiceFollow {
            entry_stop,
            eof,
            decision_end,
        };
        let initial: BTreeSet<_> = decision
            .entries
            .iter()
            .enumerate()
            .map(|(alternative, &state)| AnalysisConfiguration {
                state,
                alternative,
                calls: Vec::new(),
            })
            .collect();
        let mut pending = VecDeque::from([(0, initial)]);
        let mut visited = BTreeSet::new();
        let mut winners = BTreeSet::new();
        let mut shared_end = false;
        let mut shared_decision_end = false;
        let mut first_frontier = true;
        let mut cutoff_conflict = false;
        while let Some((depth, configurations)) = pending.pop_front() {
            analysis_charge(remaining)?;
            if lookahead.is_some_and(|limit| depth == limit.get()) {
                let mut candidates = BTreeSet::new();
                for row in configurations {
                    analysis_charge(remaining)?;
                    candidates.insert(row.alternative);
                }
                cutoff_conflict |= candidates.len() > 1;
                if super::guarded_cutoff_resolves(&candidates, &guarded) {
                    winners.extend(candidates);
                } else if let Some(winner) = candidates.first() {
                    winners.insert(*winner);
                }
                continue;
            }
            // A sole alternative with a complete win cannot change the
            // result. Exploring its remaining syntax can unfold recursion.
            if configurations.first().is_some_and(|row| {
                winners.contains(&row.alternative)
                    && configurations
                        .iter()
                        .all(|other| row.alternative == other.alternative)
            }) {
                continue;
            }
            if !visited.insert((depth, configurations.clone())) {
                continue;
            }
            let at_entry = std::mem::take(&mut first_frontier);
            let Closure {
                mut accepting,
                mut tokens,
                completed_alternatives,
                ..
            } = match self.proof_closure_with_retention(
                configurations,
                // After a token, the enclosing choice follows only the
                // predicate's body. Its guard belongs to the later decision.
                !at_entry || !guarded.is_empty(),
                remaining,
                64,
                false,
                &follow,
            ) {
                Ok(closure) => closure,
                Err(error)
                    if matches!(
                        error.as_str(),
                        "Full-predicate shared-prefix proof requires explicit overapproximation"
                            | "Guarded shared-prefix proof remains unsupported"
                    ) =>
                {
                    return Ok(false);
                }
                Err(error) => return Err(error),
            };
            shared_decision_end |= completed_alternatives.len() > 1;
            if !at_entry
                && completed_alternatives.len() > 1
                && let Some(&preferred) = completed_alternatives.first()
            {
                if super::guarded_cutoff_resolves(&completed_alternatives, &guarded) {
                    // At the local join, earlier predicates can leave the
                    // shared token path to a later alternative.
                    winners.extend(completed_alternatives.iter().copied());
                } else {
                    let allowed = |alternative| {
                        alternative == preferred || !completed_alternatives.contains(&alternative)
                    };
                    accepting.retain(|&alternative| allowed(alternative));
                    for rows in tokens.values_mut() {
                        rows.retain(|row| allowed(row.alternative));
                    }
                }
            }
            if let Some(&winner) = accepting.first() {
                if tokens
                    .values()
                    .flatten()
                    .any(|row| !accepting.contains(&row.alternative))
                {
                    return Ok(false);
                }
                winners.insert(winner);
            }
            // Nullable alternatives can share EOF at entry and still have
            // distinct first tokens. After a shared prefix, an earlier
            // completed branch can also shadow a later extension.
            let preferred = tokens.get(&PredictionSymbol::End).and_then(|end| {
                let first = end.iter().map(|row| row.alternative).min()?;
                end.iter()
                    .any(|row| row.alternative != first)
                    .then_some(first)
            });
            shared_end |= !at_entry && preferred.is_some();
            for (symbol, mut rows) in tokens {
                if let Some(preferred) = preferred
                    && (symbol == PredictionSymbol::End
                        || (!at_entry && rows.iter().all(|row| row.alternative >= preferred)))
                {
                    rows.retain(|row| row.alternative == preferred);
                }
                if !rows.is_empty() {
                    pending.push_back((if lookahead.is_some() { depth + 1 } else { 0 }, rows));
                }
            }
        }
        if winners.len() == decision.entries.len()
            || (allow_shadowed_alternatives && !winners.is_empty())
        {
            let first = decision.entries[0];
            let lookahead = lookahead
                .map(|tokens| {
                    let operand_stop = if cutoff_conflict && allow_shadowed_alternatives {
                        let stop = if decision.exit.is_some() {
                            self.backtracking_boundary(first)
                                .ok_or("Missing repetition operand boundary")?
                        } else {
                            decision_end.ok_or("Missing choice operand boundary")?
                        };
                        Some(
                            u16::try_from(stop + 1)
                                .ok()
                                .and_then(std::num::NonZeroU16::new)
                                .ok_or(
                                    "Lookahead operand boundary exceeds the prediction graph limit",
                                )?,
                        )
                    } else {
                        None
                    };
                    Ok::<_, String>(super::LookaheadLimit {
                        tokens,
                        operand_stop,
                        recursive_guard_cutoff: false,
                    })
                })
                .transpose()?;
            let state = self
                .states
                .get_mut(first)
                .ok_or("Dangling ordered choice entry")?;
            state.lookahead = lookahead.or(state.lookahead);
            if !guarded.is_empty() {
                return Ok(true);
            }
            state.ordered_choice = true;
            state.ordered_choice_shared_end = shared_end;
            if let Some(end) = decision_end.filter(|_| shared_decision_end) {
                analysis_charge(remaining)?;
                // Like source recovery records, this is an occurrence
                // boundary rather than an executable choice.
                self.decisions.insert(
                    ordered_choice_boundary_path(first),
                    super::Decision {
                        entries: vec![end],
                        exit: None,
                    },
                );
            }
            return Ok(true);
        }
        Ok(false)
    }
    pub(super) fn unordered_member_frontier(
        &self,
        configurations: BTreeSet<AnalysisConfiguration>,
        remaining: &mut usize,
    ) -> Result<(BTreeSet<usize>, super::AnalysisTokens), String> {
        // Selection sees the group's current token stream. The member's
        // rule-local hidden policy takes effect when the selected call runs.
        // Follow the members' consuming syntax across nullable returns.
        // Their local decisions evaluate predicates when the member runs.
        let closure = self.proof_closure(configurations, true, remaining, 64, true)?;
        Ok((closure.returned, closure.tokens))
    }

    fn proof_closure(
        &self,
        configurations: BTreeSet<AnalysisConfiguration>,
        guard_overapproximation: bool,
        remaining: &mut usize,
        depth_limit: usize,
        boundary_returns: bool,
    ) -> Result<Closure, String> {
        self.proof_closure_with_retention(
            configurations,
            guard_overapproximation,
            remaining,
            depth_limit,
            boundary_returns,
            NoRetention,
        )
    }
    fn proof_closure_with_retention<R: ClosureRetention>(
        &self,
        configurations: BTreeSet<AnalysisConfiguration>,
        guard_overapproximation: bool,
        remaining: &mut usize,
        depth_limit: usize,
        boundary_returns: bool,
        retention: R,
    ) -> Result<Closure, String> {
        let mut closure: VecDeque<_> = configurations.into_iter().collect();
        let mut closed = BTreeSet::new();
        let mut accepting = BTreeSet::new();
        let mut returned = BTreeSet::new();
        let mut completed_alternatives = BTreeSet::new();
        let mut tokens: BTreeMap<PredictionSymbol, BTreeSet<AnalysisConfiguration>> =
            BTreeMap::new();
        while let Some(row) = closure.pop_front() {
            retention.charge(remaining, AdjacentCharge::TemplateClosureState)?;
            if !closed.insert(row.clone()) {
                continue;
            }
            if row.calls.is_empty() {
                let completed = retention.completes_decision_at(row.state);
                if completed {
                    completed_alternatives.insert(row.alternative);
                }
                if retention.stops_operand_at(row.state) {
                    if !completed {
                        returned.insert(row.state);
                    }
                    continue;
                }
            }
            let state = self
                .states
                .get(row.state)
                .ok_or("Dangling parser prediction state")?;
            if state.accepting {
                accepting.insert(row.alternative);
            }
            if state.rule_stop {
                if boundary_returns && row.calls.is_empty() {
                    returned.insert(row.state);
                } else {
                    self.proof_return_with_retention(row, remaining, &mut closure, &retention)?;
                }
                continue;
            }
            for edge in &state.edges {
                retention.charge(remaining, AdjacentCharge::TemplateClosureEdge)?;
                if matches!(edge, Edge::Token(..)) {
                    retention.before_token_row(remaining)?;
                }
                let mut next = row.clone();
                match edge {
                    Edge::Epsilon(target) | Edge::Action(target) => next.state = *target,
                    Edge::First { path, target }
                        if guard_overapproximation && self.first_guards.contains_key(path) =>
                    {
                        next.state = *target;
                    }
                    Edge::Full { target, .. } if guard_overapproximation => {
                        next.state = *target;
                    }
                    Edge::Full { .. } => return Err(
                        "Full-predicate shared-prefix proof requires explicit overapproximation"
                            .into(),
                    ),
                    Edge::First { .. } => {
                        return Err("Guarded shared-prefix proof remains unsupported".into());
                    }
                    Edge::Token(symbol, target) => {
                        next.state = *target;
                        tokens.entry(symbol.clone()).or_default().insert(next);
                        continue;
                    }
                    Edge::Call { target, follow } => {
                        if retention.skips_call(*target, remaining)? {
                            continue;
                        }
                        if !retention.includes_call(*target) {
                            return Err("Incompatible token policy in shared-prefix proof".into());
                        }
                        if next.calls.len() >= depth_limit {
                            return Err("Grammar prediction budget exceeded".into());
                        }
                        next.calls.push((row.state, *follow));
                        next.state = *target;
                    }
                }
                closure.push_back(next);
            }
        }
        Ok(Closure {
            accepting,
            tokens,
            returned,
            completed_alternatives,
        })
    }
    fn proof_return(
        &self,
        row: AnalysisConfiguration,
        remaining: &mut usize,
        pending: &mut VecDeque<AnalysisConfiguration>,
    ) -> Result<(), String> {
        self.proof_return_with_retention(row, remaining, pending, &NoRetention)
    }
    fn proof_return_with_retention<R: ClosureRetention>(
        &self,
        row: AnalysisConfiguration,
        remaining: &mut usize,
        pending: &mut VecDeque<AnalysisConfiguration>,
        retention: &R,
    ) -> Result<(), String> {
        if let Some(((_, follow), rest)) = row.calls.split_last() {
            pending.push_back(AnalysisConfiguration {
                state: *follow,
                calls: rest.to_vec(),
                ..row
            });
        } else {
            let state = self
                .states
                .get(row.state)
                .ok_or("Dangling parser prediction state")?;
            if state.follow.is_empty() {
                return Err("Caller FOLLOW context required".into());
            }
            for target in &state.follow {
                retention.charge(remaining, AdjacentCharge::TemplateCallerlessFollow)?;
                if !retention.includes_follow(row.state, *target, state.follow.len()) {
                    continue;
                }
                pending.push_back(AnalysisConfiguration {
                    state: *target,
                    ..row.clone()
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Decision, State};
    use super::*;

    #[test]
    fn operand_end_rejects_a_complete_prefix_with_a_live_continuation() {
        let mut program = program();
        let policy = UniformTokenPolicy {
            rules: BTreeMap::new(),
            guard_overapproximation: false,
        };
        program.states.push(State {
            edges: vec![Edge::Epsilon(0), Edge::Epsilon(1)],
            ..State::default()
        });
        let reached = BTreeSet::from([(2, 4), (5, 4)]);
        assert!(
            program
                .prefix_free_operand(5, 4, &policy, &mut 100)
                .unwrap()
        );
        assert!(
            program
                .operand_has_exact_frontiers(&reached, &policy, &mut 100)
                .unwrap()
        );
        program.states[2].edges.push(Edge::Epsilon(4));
        assert!(
            !program
                .prefix_free_operand(5, 4, &policy, &mut 100)
                .unwrap()
        );
        assert!(
            !program
                .operand_has_exact_frontiers(&reached, &policy, &mut 100)
                .unwrap()
        );
    }

    #[test]
    fn pinned_connector_replays_the_original_relative_proof_budget_failure() {
        // Generated native graph, not a hand-lowered substitute for the grammar.
        // This negative control preserves the obstruction; it awards no support.
        use sha2::Digest as _;
        let raw = include_str!("../../../assets/fixtures/xtext/connector-prediction/program.json");
        assert_eq!(
            format!("{:x}", sha2::Sha256::digest(raw.as_bytes())),
            "c1206e3c6817f35a891dfa1f19c3ab5f26e436baebdcd79a7f63fb8cc0d87aab"
        );
        let program: ParserPrediction = serde_json::from_str(raw).unwrap();
        let path = "rule/Connector/s2/s0/choice";
        assert_eq!(program.states.len(), 1710);
        assert_eq!(program.rules.len(), 273);
        assert_eq!(program.decisions.len(), 298);
        assert_eq!(program.first_guards.len(), 2);
        assert_eq!(program.decisions[path].entries.len(), 2);
        assert_eq!(
            program
                .verify_disjoint_with_relative_closures(path)
                .unwrap_err(),
            "Grammar prediction budget exceeded"
        );
    }
    fn program() -> ParserPrediction {
        let token =
            |text: &str, target| Edge::Token(PredictionSymbol::Keyword(text.into()), target);
        ParserPrediction {
            call_depth: crate::grammar::DEFAULT_CALL_DEPTH as u16,
            allow_empty_choices: false,
            ordered_guard_choices: false,
            states: vec![
                State {
                    edges: vec![token("a", 2)],
                    ..State::default()
                },
                State {
                    edges: vec![token("a", 3)],
                    ..State::default()
                },
                State {
                    edges: vec![token("b", 4)],
                    ..State::default()
                },
                State {
                    edges: vec![token("c", 4)],
                    ..State::default()
                },
                State {
                    accepting: true,
                    ..State::default()
                },
            ],
            rules: BTreeMap::new(),
            decisions: [(
                "choice".into(),
                Decision {
                    entries: vec![0, 1],
                    exit: None,
                },
            )]
            .into(),
            first_guards: BTreeMap::new(),
            recursive_decisions: BTreeSet::new(),
            runtime_requirement: None,
        }
    }
    #[test]
    fn proof_agrees_with_shared_runtime_and_rejects_duplicate_paths() {
        let mut program = program();
        program.verify_disjoint_decision("choice").unwrap();
        for (suffix, expected) in [("b", 0), ("c", 1)] {
            let mut symbols = [
                PredictionSymbol::Keyword("a".into()),
                PredictionSymbol::Keyword(suffix.into()),
            ]
            .into_iter();
            assert_eq!(
                program
                    .predict("choice", || Ok(symbols.next()), &mut Some(1000))
                    .unwrap(),
                Some(expected)
            );
        }
        program.states[3].edges = program.states[2].edges.clone();
        assert!(
            program
                .verify_disjoint_decision("choice")
                .unwrap_err()
                .contains("Ambiguous")
        );
        assert!(program.verify_disjoint_decision("missing").is_err());
    }
    #[test]
    fn proof_rejects_exhausted_work_and_calls_and_unresolved_guards() {
        let mut wide = program();
        wide.states[0].edges = vec![Edge::Epsilon(2); 10000];
        assert!(
            wide.verify_disjoint_decision("choice")
                .unwrap_err()
                .contains("budget")
        );
        let mut recursive = program();
        recursive.states[0].edges = vec![Edge::Call {
            target: 0,
            follow: 4,
        }];
        assert!(
            recursive
                .verify_disjoint_decision("choice")
                .unwrap_err()
                .contains("budget")
        );
        let mut guarded = program();
        guarded.states[0].edges = vec![Edge::First {
            path: "guard".into(),
            target: 2,
        }];
        assert!(
            guarded
                .verify_disjoint_decision("choice")
                .unwrap_err()
                .contains("Guarded")
        );
    }
    #[test]
    fn proof_rejects_accepting_conflicts_and_missing_follow() {
        let mut mixed = program();
        mixed.states[0] = State {
            accepting: true,
            ..State::default()
        };
        assert!(
            mixed
                .verify_disjoint_decision("choice")
                .unwrap_err()
                .contains("Ambiguous")
        );
        mixed.states[0] = State {
            rule_stop: true,
            ..State::default()
        };
        assert!(
            mixed
                .verify_disjoint_decision("choice")
                .unwrap_err()
                .contains("FOLLOW")
        );
    }
    #[test]
    fn admitted_guard_overapproximation_proves_only_disjoint_paths() {
        let mut guarded = program();
        let original = guarded.states[0].edges.clone();
        let body = guarded.states.len();
        guarded.states.push(State {
            edges: original,
            ..State::default()
        });
        guarded.states[0].edges = vec![Edge::First {
            path: "guard".into(),
            target: body,
        }];
        assert!(
            guarded
                .verify_disjoint_with_guard_overapproximation("choice")
                .unwrap_err()
                .contains("Guarded")
        );
        guarded.first_guards.insert(
            "guard".into(),
            [PredictionSymbol::Keyword("a".into())].into(),
        );
        assert!(
            guarded
                .verify_disjoint_decision("choice")
                .unwrap_err()
                .contains("Guarded")
        );
        guarded
            .verify_disjoint_with_guard_overapproximation("choice")
            .unwrap();
        for (suffix, expected) in [("b", 0), ("c", 1)] {
            let mut tokens = [
                PredictionSymbol::Keyword("a".into()),
                PredictionSymbol::Keyword(suffix.into()),
            ]
            .into_iter();
            assert_eq!(
                guarded
                    .predict("choice", || Ok(tokens.next()), &mut Some(1000))
                    .unwrap(),
                Some(expected)
            );
        }
        guarded.states[3].edges = guarded.states[2].edges.clone();
        assert!(
            guarded
                .verify_disjoint_with_guard_overapproximation("choice")
                .unwrap_err()
                .contains("Ambiguous")
        );
        let mut wide = program();
        wide.states[0].edges = vec![Edge::Epsilon(2); 10000];
        assert!(
            wide.verify_disjoint_with_guard_overapproximation("choice")
                .unwrap_err()
                .contains("budget")
        );
    }
    #[test]
    fn cached_closures_preserve_return_contexts_ambiguity_and_limits() {
        let mut shared = program();
        shared.states[0].edges = vec![Edge::Call {
            target: 5,
            follow: 2,
        }];
        shared.states[1].edges = vec![Edge::Call {
            target: 5,
            follow: 3,
        }];
        shared.states.push(State {
            edges: vec![Edge::Token(PredictionSymbol::Keyword("a".into()), 6)],
            ..State::default()
        });
        shared.states.push(State {
            rule_stop: true,
            ..State::default()
        });
        shared.verify_disjoint_decision("choice").unwrap();
        shared
            .verify_disjoint_with_cached_closures("choice")
            .unwrap();
        for (suffix, expected) in [("b", 0), ("c", 1)] {
            let mut tokens = [
                PredictionSymbol::Keyword("a".into()),
                PredictionSymbol::Keyword(suffix.into()),
            ]
            .into_iter();
            assert_eq!(
                shared
                    .predict("choice", || Ok(tokens.next()), &mut Some(1000))
                    .unwrap(),
                Some(expected)
            );
        }
        shared.states[3].edges = shared.states[2].edges.clone();
        assert!(
            shared
                .verify_disjoint_with_cached_closures("choice")
                .unwrap_err()
                .contains("Ambiguous")
        );
        let mut wide = program();
        wide.states[0].edges = vec![Edge::Epsilon(2); 10000];
        assert!(
            wide.verify_disjoint_with_cached_closures("choice")
                .unwrap_err()
                .contains("budget")
        );
        let mut deep = program();
        deep.states[0].edges = vec![Edge::Call {
            target: 0,
            follow: 4,
        }];
        assert!(
            deep.verify_disjoint_with_cached_closures("choice")
                .unwrap_err()
                .contains("budget")
        );
        let mut unknown = program();
        unknown.states[0].edges = vec![Edge::First {
            path: "missing".into(),
            target: 2,
        }];
        assert!(
            unknown
                .verify_disjoint_with_cached_closures("choice")
                .unwrap_err()
                .contains("Guarded")
        );
    }
    #[test]
    fn relative_closures_preserve_return_contexts_ambiguity_and_limits() {
        let mut shared = program();
        shared.states[0].edges = vec![Edge::Call {
            target: 5,
            follow: 2,
        }];
        shared.states[1].edges = vec![Edge::Call {
            target: 5,
            follow: 3,
        }];
        shared.states.push(State {
            edges: vec![Edge::Token(PredictionSymbol::Keyword("a".into()), 6)],
            ..State::default()
        });
        shared.states.push(State {
            rule_stop: true,
            ..State::default()
        });
        shared.verify_disjoint_decision("choice").unwrap();
        shared
            .verify_disjoint_with_relative_closures("choice")
            .unwrap();
        for (suffix, expected) in [("b", 0), ("c", 1)] {
            let mut tokens = [
                PredictionSymbol::Keyword("a".into()),
                PredictionSymbol::Keyword(suffix.into()),
            ]
            .into_iter();
            assert_eq!(
                shared
                    .predict("choice", || Ok(tokens.next()), &mut Some(1000))
                    .unwrap(),
                Some(expected)
            );
        }
        shared.states[3].edges = shared.states[2].edges.clone();
        assert!(
            shared
                .verify_disjoint_with_relative_closures("choice")
                .unwrap_err()
                .contains("Ambiguous")
        );
        let mut wide = program();
        wide.states[0].edges = vec![Edge::Epsilon(2); 10000];
        assert!(
            wide.verify_disjoint_with_relative_closures("choice")
                .unwrap_err()
                .contains("budget")
        );
        let mut deep = program();
        deep.states[0].edges = vec![Edge::Call {
            target: 0,
            follow: 4,
        }];
        assert!(
            deep.verify_disjoint_with_relative_closures("choice")
                .unwrap_err()
                .contains("budget")
        );
        let mut unknown = program();
        unknown.states[0].edges = vec![Edge::First {
            path: "missing".into(),
            target: 2,
        }];
        assert!(
            unknown
                .verify_disjoint_with_relative_closures("choice")
                .unwrap_err()
                .contains("Guarded")
        );
    }
    #[test]
    fn relative_templates_preserve_boundary_returns_and_remaining_depth() {
        let mut context = program();
        context.states.push(State {
            rule_stop: true,
            ..State::default()
        });
        context.states.push(State {
            edges: vec![Edge::Epsilon(5)],
            ..State::default()
        });
        let mut cache = BTreeMap::new();
        for (follow, symbol, alternative) in [(2, "b", 0), (3, "c", 1)] {
            let seed = AnalysisConfiguration {
                state: 6,
                alternative,
                calls: vec![(alternative, follow)],
            };
            let result = context
                .relative_proof_closure([seed].into(), true, &mut cache, &mut 1000)
                .unwrap();
            let rows = &result.tokens[&PredictionSymbol::Keyword(symbol.into())];
            assert_eq!(rows.len(), 1);
            let row = rows.first().unwrap();
            assert_eq!(row.alternative, alternative);
            assert!(row.calls.is_empty());
        }
        let seed = AnalysisConfiguration {
            state: 6,
            alternative: 0,
            calls: Vec::new(),
        };
        assert!(
            context
                .relative_proof_closure([seed].into(), true, &mut cache, &mut 1000)
                .unwrap_err()
                .contains("FOLLOW")
        );
        let mut called = program();
        called.states[0].edges = vec![Edge::Call {
            target: 5,
            follow: 2,
        }];
        called.states.push(State {
            edges: vec![Edge::Token(PredictionSymbol::Keyword("a".into()), 6)],
            ..State::default()
        });
        called.states.push(State {
            rule_stop: true,
            ..State::default()
        });
        let mut cache = BTreeMap::new();
        let prefix = vec![(1, 3); 63];
        let seed = AnalysisConfiguration {
            state: 0,
            alternative: 1,
            calls: prefix.clone(),
        };
        let result = called
            .relative_proof_closure([seed].into(), true, &mut cache, &mut 1000)
            .unwrap();
        let row = result.tokens[&PredictionSymbol::Keyword("a".into())]
            .first()
            .unwrap();
        assert_eq!(row.calls.len(), 64);
        assert_eq!(&row.calls[..63], prefix);
        assert_eq!(row.calls[63], (0, 2));
        let seed = AnalysisConfiguration {
            state: 0,
            alternative: 1,
            calls: vec![(1, 3); 64],
        };
        assert!(
            called
                .relative_proof_closure([seed].into(), true, &mut cache, &mut 1000)
                .unwrap_err()
                .contains("budget")
        );
        let seed = AnalysisConfiguration {
            state: 0,
            alternative: 0,
            calls: Vec::new(),
        };
        let mut work = 1;
        assert!(
            called
                .relative_proof_closure([seed].into(), true, &mut cache, &mut work)
                .is_err()
        );
        assert_eq!(work, 0);
    }
}
