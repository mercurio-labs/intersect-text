//! Decision-local speculation for recursive Xtext parser decisions.
use super::*;

const BOUNDARY_PREFIX: &str = "@parser-backtracking/";
// The token set belongs to the exact compiled rule entry. An empty set
// explicitly replaces the caller's policy with no hidden tokens.
const HIDDEN_POLICY_PREFIX: &str = "@parser-backtracking-hidden/";

fn boundary_path(entry: usize) -> String {
    format!("{BOUNDARY_PREFIX}{entry}/recovery")
}

fn starters_path(entry: usize) -> String {
    format!("@parser-backtracking/{entry}/first")
}

fn prefix_path(entry: usize) -> String {
    format!("@parser-backtracking-prefix/{entry}/recovery")
}

pub(super) struct BacktrackingPrefix {
    pub(super) limit: Option<usize>,
    pub(super) root_stop: usize,
    pub(super) eof: usize,
    pub(super) guarded_join: Option<usize>,
}

#[derive(Clone, Copy)]
pub(super) struct BacktrackingChoiceBoundary<'g> {
    pub(super) exit: usize,
    pub(super) grammar: &'g Grammar,
    pub(super) owner_hidden: Option<&'g [String]>,
}

impl ParserPrediction {
    pub(in crate::grammar) fn bind_backtracking_hidden_policies(
        &mut self,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        for (name, rule) in &grammar.rules {
            analysis_charge(remaining)?;
            let Some(hidden) = &rule.hidden else {
                continue;
            };
            let Some(&(entry, _)) = self.rules.get(name) else {
                continue;
            };
            let mut symbols = BTreeSet::new();
            for token in hidden {
                analysis_charge(remaining)?;
                symbols.insert(PredictionSymbol::Terminal(token.clone()));
            }
            self.first_guards
                .insert(format!("{HIDDEN_POLICY_PREFIX}{entry}"), symbols);
        }
        Ok(())
    }

    pub(super) fn backtracking_hidden_scope(
        &self,
        reachable: &BTreeSet<usize>,
        guards: impl IntoIterator<Item = usize>,
        remaining: &mut usize,
    ) -> Result<Option<ScopedPredicate>, String> {
        let mut scoped_calls = BTreeMap::new();
        for (key, symbols) in self.first_guards.range(HIDDEN_POLICY_PREFIX.to_owned()..) {
            let Some(entry) = key.strip_prefix(HIDDEN_POLICY_PREFIX) else {
                break;
            };
            analysis_charge(remaining)?;
            let entry = entry
                .parse()
                .map_err(|_| "Invalid hidden policy rule entry")?;
            if !reachable.contains(&entry) {
                continue;
            }
            let mut hidden = Vec::with_capacity(symbols.len());
            for symbol in symbols {
                analysis_charge(remaining)?;
                let PredictionSymbol::Terminal(token) = symbol else {
                    return Err("Backtracking hidden policy requires terminal symbols".into());
                };
                hidden.push(token.clone());
            }
            scoped_calls.insert(entry, hidden);
        }
        let mut scoped_follow_decisions = BTreeSet::new();
        for guard in guards {
            analysis_charge(remaining)?;
            let Some(calls) = self.full_call_scopes(guard) else {
                continue;
            };
            let mut scoped = true;
            for call in calls {
                analysis_charge(remaining)?;
                scoped &= scoped_calls.contains_key(call);
            }
            if scoped {
                for &state in self.full_operand_follow(guard) {
                    analysis_charge(remaining)?;
                    if reachable.contains(&state) {
                        scoped_follow_decisions.insert(state);
                    }
                }
            }
        }
        Ok(
            (!scoped_calls.is_empty() || !scoped_follow_decisions.is_empty()).then(|| {
                ScopedPredicate {
                    scoped_calls,
                    scoped_follow_decisions,
                    ..Default::default()
                }
            }),
        )
    }

    pub(in crate::grammar) fn has_repeat_entry_predicate(&self, path: &str) -> bool {
        self.decisions.get(path).is_some_and(|decision| {
            decision.exit == Some(1)
                && decision
                    .entries
                    .first()
                    .is_some_and(|&body| self.backtracking_operand_start(body) != body)
        })
    }

    pub(crate) fn has_local_backtracking_repeat(&self, occurrence: &str) -> bool {
        let path = format!("{occurrence}/repeat");
        self.decisions
            .get(&path)
            .and_then(|decision| decision.entries.first())
            .is_some_and(|&entry| {
                self.states[entry].continuation_guard == Some(ContinuationGuard::BacktrackingChoice)
            })
    }

    /// One-token decisions use the union of authored returns of a nullable
    /// callee. Backtracking also selects a guarded arm directly when its
    /// starter distinguishes it from every other arm.
    pub(in crate::grammar) fn bind_decision_from_starters(
        &mut self,
        path: &str,
        grammar: &Grammar,
        lookahead: Option<std::num::NonZeroU32>,
        backtracking: bool,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some(occurrence) = path
            .strip_suffix("/choice")
            .or_else(|| path.strip_suffix("/repeat"))
        else {
            return Ok(false);
        };
        let decision = self.decisions.get(path).ok_or("Unknown parser choice")?;
        let [first, _, ..] = decision.entries.as_slice() else {
            return Ok(false);
        };
        let first = *first;
        let repeat = decision.exit.is_some();
        let single_token = lookahead == Some(std::num::NonZeroU32::MIN);
        if !single_token && (!backtracking || repeat) {
            return Ok(false);
        }
        let limit = lookahead.map(|tokens| LookaheadLimit {
            tokens,
            operand_stop: None,
            recursive_guard_cutoff: false,
        });
        if repeat {
            if self.backtracking_operand_start(first) == first {
                return Ok(false);
            }
            if !backtracking {
                // The entry predicate itself decides whether to iterate.
                self.states[first].lookahead = limit;
                return Ok(true);
            }
        }
        let guarded = if repeat {
            BTreeSet::from([0])
        } else {
            self.ordered_guard_alternatives(decision, || analysis_charge(remaining))?
        };
        if (!backtracking && !guarded.is_empty()) || (!single_token && guarded.is_empty()) {
            return Ok(false);
        }
        let mut starters = Vec::with_capacity(decision.entries.len());
        for (alternative, &entry) in decision.entries.iter().enumerate() {
            let entry = if guarded.contains(&alternative) {
                self.backtracking_operand_start(entry)
            } else {
                entry
            };
            let Some(tokens) = self.collect_single_token_starters(entry, remaining)? else {
                return Ok(false);
            };
            starters.push(tokens);
        }
        let mut seen = BTreeSet::new();
        let mut overlaps = false;
        for tokens in &starters {
            for token in tokens {
                analysis_charge(remaining)?;
                overlaps |= !seen.insert(token);
            }
        }
        // A recursive choice with a shared suffix can use the exact branch
        // boundary on a shared starter under default or one-token automatic
        // backtracking. Longer limits have their own token frontier.
        let shared_suffix = if backtracking
            && overlaps
            && (lookahead.is_none() || single_token)
            && self.recursive_decisions.contains(path)
            && self.has_shared_suffix_openings(
                &decision.entries,
                self.backtracking_choice_boundary(path, grammar),
                remaining,
            )? {
            // Earlier arms can acquire a whole-arm probe when they overlap.
            // A final arm retains its authored probe, even on a unique opening.
            if self.final_arm_full_predicate(decision).is_some() {
                Some(ContinuationGuard::BacktrackingChoiceWithTrailingPredicate)
            } else {
                Some(ContinuationGuard::BacktrackingChoice)
            }
        } else {
            None
        };
        if overlaps && !single_token && shared_suffix.is_none() {
            let Some([_, end]) = self
                .decisions
                .get(&format!("{occurrence}/recovery"))
                .map(|boundary| boundary.entries.as_slice())
            else {
                return Ok(false);
            };
            let (root_stop, eof) = self.entry_end_of_input(&grammar.entry)?;
            let mut entries = vec![
                lookahead.map_or(0, |limit| limit.get() as usize),
                root_stop,
                eof,
            ];
            if let [leading, fallback] = decision.entries.as_slice()
                && let [Edge::First { target, .. }] = self.states[*leading].edges.as_slice()
                && [*target, *fallback].into_iter().all(|entry| {
                    matches!(self.states[entry].edges.as_slice(),
                        [Edge::Call { follow, .. }] if follow == end)
                })
            {
                entries.push(*end);
            }
            analysis_charge(remaining)?;
            self.decisions.insert(
                prefix_path(first),
                Decision {
                    entries,
                    exit: None,
                },
            );
            return Ok(false);
        }
        if overlaps && !backtracking {
            // This choice needs the bounded, call-aware proof.
            return Ok(false);
        }
        if overlaps && !partition_retains_eof(&starters, remaining)? {
            for tokens in &mut starters {
                tokens.remove(&PredictionSymbol::End);
            }
        }
        if !overlaps {
            self.first_guards.extend(
                decision
                    .entries
                    .iter()
                    .copied()
                    .map(continuation_guard_path)
                    .zip(starters),
            );
            self.states[first].continuation_guard = Some(ContinuationGuard::SingleTokenChoice);
            self.states[first].ordered_choice = true;
            self.states[first].lookahead = limit;
            return Ok(true);
        }
        let stop = if repeat {
            self.backtracking_boundary(first)
                .ok_or("Missing one-token repeat body boundary")?
        } else {
            let [_, stop] = self
                .decisions
                .get(&format!("{occurrence}/recovery"))
                .ok_or("Missing one-token choice boundary")?
                .entries
                .as_slice()
            else {
                return Err("Invalid one-token choice boundary".into());
            };
            *stop
        };
        self.first_guards.extend(
            decision
                .entries
                .iter()
                .copied()
                .map(starters_path)
                .zip(starters),
        );
        self.states[first].continuation_guard =
            Some(shared_suffix.unwrap_or(ContinuationGuard::BacktrackingChoice));
        self.states[first].lookahead = limit;
        self.record_backtracking_operand(first, stop);
        Ok(true)
    }

    pub(super) fn backtracking_prefix_boundary(&self, entry: usize) -> Option<BacktrackingPrefix> {
        let [limit, root_stop, eof, join @ ..] =
            self.decisions.get(&prefix_path(entry))?.entries.as_slice()
        else {
            return None;
        };
        Some(BacktrackingPrefix {
            limit: (*limit != 0).then_some(*limit),
            root_stop: *root_stop,
            eof: *eof,
            guarded_join: join.first().copied(),
        })
    }

    pub(super) fn backtracking_choice_boundary<'g>(
        &self,
        path: &str,
        grammar: &'g Grammar,
    ) -> Option<BacktrackingChoiceBoundary<'g>> {
        let occurrence = path.strip_suffix("/choice")?;
        let [_, stop] = self
            .decisions
            .get(&format!("{occurrence}/recovery"))?
            .entries
            .as_slice()
        else {
            return None;
        };
        let (owner, _) = path.strip_prefix("rule/")?.split_once('/')?;
        Some(BacktrackingChoiceBoundary {
            exit: *stop,
            grammar,
            owner_hidden: grammar.rules.get(owner)?.hidden.as_deref(),
        })
    }

    fn collect_single_token_starters(
        &self,
        entry: usize,
        remaining: &mut usize,
    ) -> Result<Option<BTreeSet<PredictionSymbol>>, String> {
        let mut tokens = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending = vec![entry];
        while let Some(index) = pending.pop() {
            analysis_charge(remaining)?;
            if !visited.insert(index) {
                continue;
            }
            let state = &self.states[index];
            for &follow in &state.follow {
                analysis_charge(remaining)?;
                pending.push(follow);
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(target) | Edge::Action(target) | Edge::Call { target, .. } => {
                        pending.push(*target);
                    }
                    Edge::Token(token, _) => {
                        tokens.insert(token.clone());
                    }
                    Edge::First { .. } | Edge::Full { .. } => return Ok(None),
                }
            }
        }
        Ok(Some(tokens))
    }

    pub(super) fn record_backtracking_operand(&mut self, entry: usize, stop: usize) {
        self.decisions.insert(
            boundary_path(entry),
            Decision {
                entries: vec![stop],
                exit: None,
            },
        );
    }

    pub(in crate::grammar) fn discard_unused_backtracking_operands(&mut self) {
        self.decisions.retain(|path, _| {
            path.strip_prefix(BOUNDARY_PREFIX)
                .and_then(|path| path.strip_suffix("/recovery"))
                .and_then(|entry| entry.parse::<usize>().ok())
                .is_none_or(|entry| {
                    self.states[entry]
                        .continuation_guard
                        .is_some_and(ContinuationGuard::is_backtracking_choice)
                })
        });
    }

    fn admit_recursive_backtracking_repeat(
        &mut self,
        path: &str,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let occurrence = path
            .strip_suffix("/repeat")
            .ok_or("Missing repeat occurrence")?;
        let Some((_, _, expression)) =
            super::super::nullable_repetition::prefix_source_occurrence_with_work(
                grammar, occurrence, remaining,
            )?
        else {
            return Ok(false);
        };
        if super::super::visible_entry_guard(expression) {
            return Ok(false);
        }
        let decision = self.decisions.get(path).ok_or("Unknown parser repeat")?;
        let [entry, _] = decision.entries.as_slice() else {
            return Ok(false);
        };
        let entry = *entry;
        if decision.exit != Some(1) || self.states[entry].continuation_guard.is_some() {
            return Ok(false);
        }
        self.backtracking_boundary(entry)
            .ok_or("Missing repeat operand boundary")?;
        let mut operand = expression.clone();
        operand.cardinality = '1';
        let (starters, nullable) = backtracking_first(&operand, grammar, remaining)?;
        if nullable || starters.is_empty() {
            return Ok(false);
        }
        self.first_guards.insert(starters_path(entry), starters);
        self.states[entry].continuation_guard = Some(ContinuationGuard::BacktrackingChoice);
        Ok(true)
    }

    pub(in crate::grammar) fn admit_backtracking_recursive_choice(
        &mut self,
        path: &str,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        if path.ends_with("/repeat") {
            return self.admit_recursive_backtracking_repeat(path, grammar, remaining);
        }
        let Some(occurrence) = path.strip_suffix("/choice") else {
            return Ok(false);
        };
        let Some((_, rule, expression)) =
            super::super::nullable_repetition::prefix_source_occurrence_with_work(
                grammar, occurrence, remaining,
            )?
        else {
            return Ok(false);
        };
        let super::super::Kind::Alternative(arms) = &expression.kind else {
            return Ok(false);
        };
        if arms.iter().any(super::super::visible_entry_guard) {
            return Ok(false);
        }
        let decision = self.decisions.get(path).ok_or("Unknown parser choice")?;
        let [_, stop] = self
            .decisions
            .get(&format!("{occurrence}/recovery"))
            .ok_or("Missing recursive choice boundary")?
            .entries
            .as_slice()
        else {
            return Err("Invalid recursive choice boundary".into());
        };
        let stop = *stop;
        let [first, ..] = decision.entries.as_slice() else {
            return Ok(false);
        };
        let first = *first;
        if decision.exit.is_some()
            || decision.entries.len() != arms.len()
            || self.states[first].continuation_guard.is_some()
        {
            return Ok(false);
        }
        let mut continuation = None;
        let mut tables = Vec::new();
        for (&entry, arm) in decision.entries.iter().zip(arms) {
            let (mut starters, nullable) = backtracking_first(arm, grammar, remaining)?;
            if nullable {
                if continuation.is_none() {
                    continuation = Some(self.backtracking_nullable_follow(
                        occurrence,
                        grammar,
                        !rule.fragment,
                        remaining,
                    )?);
                }
                if let Some(follow) = &continuation {
                    for symbol in follow {
                        analysis_charge(remaining)?;
                        starters.insert(symbol.clone());
                    }
                }
            }
            if starters.is_empty() {
                return Ok(false);
            }
            tables.push((starters_path(entry), starters));
        }
        self.first_guards.extend(tables);
        self.states[first].continuation_guard = Some(ContinuationGuard::BacktrackingChoice);
        self.record_backtracking_operand(first, stop);
        Ok(true)
    }

    /// Validate each probe after all source decisions have local boundaries.
    /// A nested probe can bind an inner decision regardless of rule name order.
    pub(in crate::grammar) fn verify_backtracking_operands(
        &self,
        remaining: &mut usize,
    ) -> Result<(), super::super::AnalysisError> {
        for (path, decision) in &self.decisions {
            if !path.ends_with("/choice") && !path.ends_with("/repeat") {
                continue;
            }
            let Some(&first) = decision.entries.first() else {
                continue;
            };
            let state = &self.states[first];
            let limited_stop = state.lookahead.and_then(LookaheadLimit::operand_stop);
            let local = self.uses_local_backtracking_choice(first);
            let trailing = self.trailing_backtracking_predicate(decision);
            if limited_stop.is_none() && !local && trailing.is_none() {
                continue;
            }
            let checked = (|| {
                if local || limited_stop.is_some() {
                    let stop = limited_stop
                        .or_else(|| self.backtracking_boundary(first))
                        .ok_or("Missing choice speculation boundary")?;
                    for &entry in decision
                        .entries
                        .iter()
                        .take(decision.entries.len().saturating_sub(1))
                    {
                        self.verify_backtracking_scope(entry, stop, remaining)?;
                    }
                }
                if let Some((entry, stop)) = trailing {
                    self.verify_backtracking_scope(entry, stop, remaining)?;
                }
                Ok(())
            })();
            checked.map_err(|message| super::super::AnalysisError {
                related: None,
                declaration: path.split('/').nth(1).map(str::to_owned),
                producer_declaration: None,
                range: None,
                message,
            })?;
        }
        Ok(())
    }

    fn backtracking_nullable_follow(
        &self,
        occurrence: &str,
        grammar: &Grammar,
        has_entry_wrapper: bool,
        remaining: &mut usize,
    ) -> Result<BTreeSet<PredictionSymbol>, String> {
        let entry = self.entry_end_of_input(&grammar.entry)?;
        let mut work = Some(*remaining);
        let follow = (|| {
            let mut follow = self.continuation_symbols(occurrence, &[], Some(entry), &mut work)?;
            if has_entry_wrapper {
                // The rule's own entry wrapper can expose EOF at its return
                // independently of the authored callers.
                follow.extend(self.continuation_symbols(occurrence, &[], None, &mut work)?);
            }
            Ok(follow)
        })();
        *remaining = work.unwrap_or(0);
        follow
    }

    pub(super) fn backtracking_boundary(&self, entry: usize) -> Option<usize> {
        self.decisions
            .get(&boundary_path(entry))?
            .entries
            .first()
            .copied()
    }

    pub(super) fn uses_local_backtracking_choice(&self, entry: usize) -> bool {
        match self.states[entry].continuation_guard {
            Some(ContinuationGuard::BacktrackingChoice) => true,
            Some(ContinuationGuard::BacktrackingChoiceWithTrailingPredicate) => {
                self.backtracking_boundary(entry).is_some()
            }
            _ => false,
        }
    }

    // A retained group with a single enabled branch forwards to its guard
    // without consuming input. Loop-back edges cannot expose a new guard.
    pub(super) fn entry_predicate(&self, entry: usize) -> Option<(usize, usize)> {
        let mut state = entry;
        loop {
            match self.states.get(state)?.edges.as_slice() {
                [Edge::Epsilon(next)] if *next > state => state = *next,
                [Edge::First { target, .. } | Edge::Full { target, .. }] => {
                    return Some((state, *target));
                }
                _ => return None,
            }
        }
    }

    // Automatic speculation tests the alternative body, including the
    // element carrying an explicit syntactic predicate.
    fn backtracking_operand_start(&self, entry: usize) -> usize {
        self.entry_predicate(entry)
            .map_or(entry, |(_, target)| target)
    }

    pub(super) fn trailing_backtracking_predicate(
        &self,
        decision: &Decision,
    ) -> Option<(usize, usize)> {
        let &first = decision.entries.first()?;
        if self.states[first].continuation_guard
            != Some(ContinuationGuard::BacktrackingChoiceWithTrailingPredicate)
        {
            return None;
        }
        self.final_arm_full_predicate(decision)
    }

    pub(super) fn final_arm_full_predicate(&self, decision: &Decision) -> Option<(usize, usize)> {
        let &entry = decision.entries.last()?;
        let [Edge::Full { stop, .. }] = self.states[entry].edges.as_slice() else {
            return None;
        };
        Some((entry, *stop))
    }

    pub(super) fn select_backtracking_choice(
        &self,
        decision: &Decision,
        stop: usize,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<PredictionOutcome, String> {
        let checkpoint = input.checkpoint()?;
        let first = runtime_work_read(input, remaining, "backtracking_first");
        input.rewind(checkpoint)?;
        let first = first?;
        let mut candidates = Vec::new();
        let explicit_limit = decision
            .entries
            .first()
            .is_some_and(|&entry| self.states[entry].lookahead.is_some());
        for (alternative, &entry) in decision.entries.iter().enumerate() {
            charge(remaining)?;
            if Some(alternative) == decision.exit && !explicit_limit {
                candidates.push(alternative);
                continue;
            }
            let starters = self
                .first_guards
                .get(&starters_path(entry))
                .ok_or("Missing recursive choice starting tokens")?;
            if first.as_ref().is_some_and(|first| starters.contains(first)) {
                candidates.push(alternative);
            }
        }
        // A unique starter selects directly unless the final arm requires
        // its authored predicate. An unguarded final arm or repeat exit can
        // also serve as the fallback for an overlap.
        if let [alternative] = candidates.as_slice()
            && self
                .trailing_backtracking_predicate(decision)
                .is_none_or(|(entry, _)| decision.entries[*alternative] != entry)
        {
            return goal.selected(*alternative);
        }
        self.probe_backtracking_candidates(goal, stop, candidates, input, remaining, depth)
    }

    pub(super) fn probe_backtracking_candidates(
        &self,
        goal: PredictionGoal<'_>,
        stop: usize,
        candidates: impl IntoIterator<Item = usize>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<PredictionOutcome, String> {
        let decision = goal.decision().ok_or("Missing backtracking decision")?;
        let mut candidates = candidates.into_iter().peekable();
        let trailing = self.trailing_backtracking_predicate(decision);
        let productivity = if decision.exit.is_some() {
            CompletionProductivity::MustConsumeSourceToken
        } else {
            CompletionProductivity::Any
        };
        while let Some(alternative) = candidates.next() {
            let entry = *decision
                .entries
                .get(alternative)
                .ok_or("Invalid backtracking candidate")?;
            let authored = trailing.filter(|(guarded, _)| *guarded == entry);
            let fallback = (Some(alternative) == decision.exit
                || alternative + 1 == decision.entries.len())
                && candidates.peek().is_none()
                && authored.is_none();
            if fallback {
                return goal.selected(alternative);
            }
            if self.probe_backtracking_operand(
                authored.unwrap_or((entry, stop)),
                productivity,
                input,
                remaining,
                depth,
            )? {
                return goal.selected(alternative);
            }
        }
        Ok(goal.no_match())
    }

    pub(super) fn probe_backtracking_operand(
        &self,
        (entry, stop): (usize, usize),
        productivity: CompletionProductivity,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<bool, String> {
        let checkpoint = input.checkpoint()?;
        let matched =
            self.match_backtracking_operand((entry, stop), productivity, input, remaining, depth);
        input.rewind(checkpoint)?;
        matched
    }

    /// Read through the exact operand boundary, leaving the input there on success.
    pub(super) fn match_backtracking_operand(
        &self,
        (entry, stop): (usize, usize),
        productivity: CompletionProductivity,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<bool, String> {
        let start = self.backtracking_operand_start(entry);
        let mut analysis = super::super::GrammarAnalysisWorkBudget::default().units();
        let work = self.predicate_proof_work(
            remaining,
            &mut analysis,
            "Backtracking requires a finite shared prediction work budget",
        )?;
        let verification = CompletionVerification::GuardedKeywordAlternatives;
        let (scope, _) = self.verify_backtracking_scope(entry, stop, work)?;
        charge(remaining)?;
        let probe = self.run_prediction_at_depth_with_completion_verification(
            PredictionGoal::Completion {
                start,
                stop,
                scope: &scope,
                productivity,
            },
            input,
            remaining,
            depth,
            verification,
        );
        match probe? {
            PredictionOutcome::Completed(matched) => Ok(matched),
            _ => Err("Choice speculation did not return completion".into()),
        }
    }

    fn verify_backtracking_scope(
        &self,
        entry: usize,
        stop: usize,
        remaining: &mut usize,
    ) -> Result<(CompletionScope<'_>, BTreeSet<usize>), String> {
        self.verify_completion_scope_graph(
            (self.backtracking_operand_start(entry), stop),
            remaining,
            CompletionVerification::GuardedKeywordAlternatives,
            None,
            None,
            true,
        )
    }
}

fn partition_retains_eof(
    starters: &[BTreeSet<PredictionSymbol>],
    remaining: &mut usize,
) -> Result<bool, String> {
    if !starters
        .iter()
        .any(|tokens| tokens.contains(&PredictionSymbol::End))
    {
        return Ok(false);
    }
    let mut partitions: Vec<BTreeSet<PredictionSymbol>> = Vec::new();
    for tokens in starters {
        let mut already_present = false;
        for partition in &partitions {
            analysis_charge(remaining)?;
            if partition == tokens {
                already_present = true;
                break;
            }
        }
        if already_present {
            continue;
        }
        let mut remainder = tokens.clone();
        for index in 0..partitions.len() {
            let existing = &mut partitions[index];
            for _ in 0..existing.len() + remainder.len() {
                analysis_charge(remaining)?;
            }
            let shared: BTreeSet<_> = existing.intersection(&remainder).cloned().collect();
            if shared.is_empty() {
                continue;
            }
            // Splitting an overlapping token set preserves EOF in the
            // intersection. The residual sets contain source tokens only.
            let left: BTreeSet<_> = existing
                .difference(&remainder)
                .filter(|token| **token != PredictionSymbol::End)
                .cloned()
                .collect();
            remainder.retain(|token| *token != PredictionSymbol::End && !existing.contains(token));
            *existing = shared;
            if !left.is_empty() {
                partitions.push(left);
            }
            if remainder.is_empty() {
                break;
            }
        }
        if !remainder.is_empty() {
            partitions.push(remainder);
        }
    }
    Ok(partitions
        .iter()
        .any(|tokens| tokens.contains(&PredictionSymbol::End)))
}

fn backtracking_first(
    expression: &super::super::Expr,
    grammar: &Grammar,
    remaining: &mut usize,
) -> Result<(BTreeSet<PredictionSymbol>, bool), String> {
    let (tokens, nullable) =
        super::super::first_sets::analyze_with_remaining(expression, grammar, 0, remaining)?;
    let symbols = tokens
        .iter()
        .map(|token| prediction_symbol_from_first(token))
        .collect::<Result<_, _>>()?;
    Ok((symbols, nullable))
}
