//! Explicit productive whole-Full repeat capability on the SAME completion engine.
use super::{
    CompletionProductivity, CompletionVerification, ContinuationGuard, Decision, DecisionBoundary,
    Edge, ParserPrediction, PredictionGoal, PredictionInput, PredictionOutcome, PredictionSymbol,
    RuleLocalCompletionDecision, analysis_charge, charge, continuation_guard_path,
    prediction_symbol_from_first, runtime_work_read,
};
use crate::grammar::{Expr, Kind};
use std::collections::BTreeSet;

#[derive(Debug)]
pub(super) enum DeferredChoiceProof {
    Unsupported,
    RequiresRuntimeBoundary,
    Qualified,
}

pub(crate) struct CalledKeywordRepeat<'a> {
    keywords: &'a BTreeSet<PredictionSymbol>,
    second_token_keywords: Option<&'a BTreeSet<PredictionSymbol>>,
    body_starters: Option<&'a BTreeSet<PredictionSymbol>>,
}

fn called_tail<'a>(grammar: &'a super::Grammar, name: &str) -> Option<(&'a str, &'a [Expr])> {
    let rule = grammar.rules.get(name)?;
    let Kind::Sequence(parts) = &rule.body.kind else {
        return None;
    };
    if rule.hidden.is_some() || rule.body.cardinality != '1' || rule.body.first_set_predicated {
        return None;
    }
    let (last, prefix) = parts.split_last()?;
    if prefix.is_empty() || last.cardinality != '1' || last.first_set_predicated {
        return None;
    }
    let kind = match &last.kind {
        Kind::Assign { value, .. } if value.cardinality == '1' && !value.first_set_predicated => {
            &value.kind
        }
        kind => kind,
    };
    let Kind::Call(tail) = kind else {
        return None;
    };
    Some((tail, prefix))
}

impl ParserPrediction {
    fn nullable_full_operand(
        &self,
        path: &str,
        callee: &str,
        remaining: &mut usize,
    ) -> Result<(usize, usize), String> {
        analysis_charge(remaining)?;
        let decision = self
            .decisions
            .get(path)
            .ok_or("Unknown productive nullable repeat decision")?;
        let Decision {
            entries,
            exit: Some(1),
        } = decision
        else {
            return Err("Productive nullable repeat needs its exact ordered exit decision".into());
        };
        let [body, end] = entries.as_slice() else {
            return Err("Productive nullable repeat needs exactly body and exit entries".into());
        };
        analysis_charge(remaining)?;
        let occurrence = self
            .decisions
            .get(&format!(
                "{}/recovery",
                path.strip_suffix("/repeat")
                    .ok_or("Productive nullable repeat path has no repeat suffix")?
            ))
            .ok_or("Productive nullable repeat has no original occurrence")?;
        let [start, actual_end] = occurrence.entries.as_slice() else {
            return Err("Invalid productive nullable repeat occurrence".into());
        };
        if occurrence.exit.is_some() || actual_end != end || start == end {
            return Err("Productive nullable repeat occurrence boundary differs".into());
        }
        analysis_charge(remaining)?;
        if !matches!(self.states.get(*start).ok_or("Dangling nullable repeat entry")?.edges.as_slice(), [Edge::Epsilon(actual_body), Edge::Epsilon(actual_exit)] if actual_body == body && actual_exit == end)
        {
            return Err("Productive nullable repeat fan-out differs from its source order".into());
        }
        analysis_charge(remaining)?;
        let (target, stop) = match self
            .states
            .get(*body)
            .ok_or("Dangling nullable repeat body")?
            .edges
            .as_slice()
        {
            [Edge::Full { target, stop, .. }] => (*target, *stop),
            _ => {
                return Err(
                    "Productive nullable repeat needs the entire visible Full operand".into(),
                );
            }
        };
        analysis_charge(remaining)?;
        if !matches!(self.states.get(stop).ok_or("Dangling nullable operand stop")?.edges.as_slice(), [Edge::Epsilon(back)] if back == start)
        {
            return Err(
                "Productive nullable repeat stop does not return to its actual loop entry".into(),
            );
        }
        analysis_charge(remaining)?;
        let &(rule_start, rule_stop) = self
            .rules
            .get(callee)
            .ok_or("Unknown productive nullable repeat callee")?;
        analysis_charge(remaining)?;
        if !matches!(self.states.get(target).ok_or("Dangling nullable operand call")?.edges.as_slice(), [Edge::Call {target: actual_target, follow}] if *actual_target == rule_start && *follow == stop)
        {
            return Err(
                "Productive nullable repeat differs from its exact callee/return context".into(),
            );
        }
        analysis_charge(remaining)?;
        let returned = self
            .states
            .get(rule_stop)
            .ok_or("Dangling nullable callee stop")?;
        if !returned.rule_stop {
            return Err("Productive nullable callee has no actual rule stop".into());
        }
        let mut present = false;
        for follow in &returned.follow {
            analysis_charge(remaining)?;
            if *follow == stop {
                present = true;
                break;
            }
        }
        if !present {
            return Err("Productive nullable call has no matching actual return".into());
        }
        Ok((target, stop))
    }

    pub(super) fn verify_productive_nullable_full_repeat(
        &self,
        path: &str,
        callee: &str,
        keyword: &str,
        remaining: &mut usize,
    ) -> Result<usize, String> {
        let (start, stop) = self.nullable_full_operand(path, callee, remaining)?;
        analysis_charge(remaining)?;
        let optional_path = format!("rule/{callee}/s1/repeat");
        let local =
            self.nullable_keyword_local_decision(&optional_path, callee, keyword, remaining)?;
        // Do not waive an optional/fan-out/guard proof. Failure remains explicit.
        self.verify_completion_scope_with_local_decision(
            start,
            stop,
            remaining,
            CompletionVerification::GuardOverapproximation,
            Some(local),
        )?;
        Ok(local.decision.entries[0])
    }

    fn nullable_keyword_optional_binding<'p>(
        &'p self,
        path: &str,
        owner: &str,
        keyword: &str,
        remaining: &mut usize,
    ) -> Result<(&'p Decision, usize, usize), String> {
        analysis_charge(remaining)?;
        let &(rule_start, rule_stop) = self
            .rules
            .get(owner)
            .ok_or("Unknown bounded nullable keyword rule")?;
        analysis_charge(remaining)?;
        let decision = self
            .decisions
            .get(path)
            .ok_or("Unknown bounded nullable keyword decision")?;
        let [body, end] = decision.entries.as_slice() else {
            return Err("Bounded keyword optional needs ordered body/exit entries".into());
        };
        if decision.exit != Some(1) || *end != rule_stop {
            return Err("Bounded keyword optional differs from its actual rule stop".into());
        }
        analysis_charge(remaining)?;
        let occurrence = self
            .decisions
            .get(&format!(
                "{}/recovery",
                path.strip_suffix("/repeat")
                    .ok_or("Bounded keyword optional has no actual occurrence")?
            ))
            .ok_or("Bounded keyword optional lacks its original occurrence")?;
        let [start, actual_end] = occurrence.entries.as_slice() else {
            return Err("Invalid bounded keyword optional occurrence".into());
        };
        if occurrence.exit.is_some() || actual_end != end {
            return Err("Bounded keyword optional occurrence escapes the rule".into());
        }
        analysis_charge(remaining)?;
        if !matches!(self.states.get(rule_start).ok_or("Dangling bounded keyword rule entry")?.edges.as_slice(), [Edge::Action(target)] if target == start)
        {
            return Err("Bounded keyword rule differs from its exact local action".into());
        }
        analysis_charge(remaining)?;
        if !matches!(self.states.get(*start).ok_or("Dangling bounded keyword optional start")?.edges.as_slice(), [Edge::Epsilon(actual_body),Edge::Epsilon(actual_end)] if actual_body==body && actual_end==end)
        {
            return Err("Bounded keyword optional fan-out differs from its source".into());
        }
        analysis_charge(remaining)?;
        let done = match self
            .states
            .get(*body)
            .ok_or("Dangling bounded keyword optional body")?
            .edges
            .as_slice()
        {
            [Edge::Token(PredictionSymbol::Keyword(actual), target)] if actual == keyword => {
                *target
            }
            _ => {
                return Err(
                    "Bounded keyword optional differs from its exact consuming keyword".into(),
                );
            }
        };
        analysis_charge(remaining)?;
        if !matches!(self.states.get(done).ok_or("Dangling bounded keyword optional completion")?.edges.as_slice(),[Edge::Epsilon(target)] if target == end)
        {
            return Err("Bounded keyword optional completion escapes its rule".into());
        }
        analysis_charge(remaining)?;
        if !self
            .states
            .get(rule_stop)
            .ok_or("Dangling bounded keyword rule stop")?
            .rule_stop
        {
            return Err("Bounded keyword optional needs its actual rule stop".into());
        }
        Ok((decision, *start, rule_stop))
    }

    fn nullable_keyword_local_decision<'p>(
        &'p self,
        path: &'p str,
        owner: &str,
        keyword: &str,
        remaining: &mut usize,
    ) -> Result<RuleLocalCompletionDecision<'p>, String> {
        let (decision, entry, stop) =
            self.nullable_keyword_optional_binding(path, owner, keyword, remaining)?;
        Ok(RuleLocalCompletionDecision {
            path,
            decision,
            entry,
            stop,
        })
    }

    #[cfg(test)]
    pub(in crate::grammar) fn verify_nullable_deferred_decision(
        &self,
        path: &str,
        grammar: &super::Grammar,
    ) -> Result<(), String> {
        // Explicit historical regression wrapper; production lends its phase pool.
        self.verify_nullable_deferred_decision_with_remaining(path, grammar, &mut 10_000)
    }
    pub(in crate::grammar) fn verify_nullable_deferred_decision_with_remaining(
        &self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if let Some(proof) =
            grammar.qualified_nullable_keyword_optional_with_work(path, remaining)?
        {
            self.nullable_keyword_local_decision(path, proof.owner(), proof.keyword(), remaining)?;
            Ok(())
        } else {
            self.verify_disjoint_with_discovery_remaining(path, remaining, Some(2000))
        }
    }

    pub(in crate::grammar) fn verify_deferred_decision_with_callee_predicate(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if self.quantified_leading_keyword(path, grammar).is_some() {
            return analysis_charge(remaining);
        }
        if let Some((_, prefixes)) = self.ordered_suffix_predicates(path, grammar) {
            for (start, stop) in prefixes {
                self.verify_completion_scope_with_verification(
                    start,
                    stop,
                    remaining,
                    CompletionVerification::GuardOverapproximation,
                )?;
            }
            return Ok(());
        }
        if !grammar.parser_backtracking
            && !self.has_limited_lookahead(path)
            && self.bind_guarded_name_extension(path, grammar, remaining)?
        {
            return Ok(());
        }
        if self.recursive_decisions.contains(path) {
            let decision = self.decisions.get(path).ok_or("Unknown recursive choice")?;
            let overlap = if self.ordered_guard_choices && decision.exit.is_none() {
                self.single_initial_overlap(&decision.entries, remaining)?
            } else {
                None
            };
            if let Some(pair) = overlap
                && self
                    .recursive_full_predicate_for_overlap(decision, pair, remaining)?
                    .is_some_and(|pair| !pair.guard_precedes_fallback)
            {
                return Ok(());
            }
            // Prove the branch winners of a shared suffix before exploring
            // it with multiple recursive return stacks.
            let pair = match decision.entries.as_slice() {
                [first, second] => Some([*first, *second]),
                _ => overlap,
            };
            let pair_with_fallback = if let Some([first, second]) = pair {
                self.full_predicate_before_shared_suffix(second, first, remaining)?
                    || (self.has_limited_lookahead(path)
                        && self.full_predicate_before_shared_suffix(first, second, remaining)?)
            } else {
                false
            };
            let shared_suffix = pair_with_fallback
                || (decision.exit.is_none()
                    && (pair.is_none() || grammar.parser_backtracking)
                    && self.has_shared_suffix_openings(
                        &decision.entries,
                        grammar
                            .parser_backtracking
                            .then(|| self.backtracking_choice_boundary(path, grammar))
                            .flatten(),
                        remaining,
                    )?);
            let trailing_predicate = if shared_suffix
                && grammar.parser_backtracking
                && self.final_arm_full_predicate(decision).is_some()
            {
                decision.entries.first().copied()
            } else {
                None
            };
            if shared_suffix && self.bind_recursive_guard_cutoff(path, grammar, true, remaining)? {
                if let Some(first) = trailing_predicate {
                    self.states[first].continuation_guard =
                        Some(ContinuationGuard::BacktrackingChoiceWithTrailingPredicate);
                }
                return Ok(());
            }
        }
        if self.admit_continuation_guard(path, grammar, remaining)?
            || self.try_admit_repeat_overlap(path, &grammar.entry, remaining)?
            || (!grammar.parser_backtracking
                && !self.has_limited_lookahead(path)
                && (self.bind_guarded_local_choice(path, remaining)?
                    || self.bind_optional_local_join(path, grammar, remaining)?))
        {
            return Ok(());
        }
        let outcome = if self.requires_rule_local_keyword_optional(path) {
            self.verify_nullable_deferred_decision_with_remaining(path, grammar, remaining)
        } else {
            self.verify_disjoint_with_discovery_remaining(path, remaining, Some(2000))
        };
        match outcome {
            Err(error)
                if error == "Grammar prediction budget exceeded"
                    && *remaining != 0
                    && (self.verify_leading_callee_predicate(path, remaining)?
                        || self
                            .bind_recursive_guard_cutoff(path, grammar, false, remaining)?) =>
            {
                Ok(())
            }
            Err(error)
                if error == "Ambiguous parser prediction requires predicate resolution"
                    && self.admit_ordered_choice_with_policy(
                        path,
                        &grammar.entry,
                        remaining,
                        grammar.parser_backtracking && path.ends_with("/choice"),
                    )? =>
            {
                Ok(())
            }
            Err(error)
                if error == "Ambiguous parser prediction requires predicate resolution"
                    && !grammar.parser_backtracking
                    && !self.has_limited_lookahead(path)
                    && self.bind_called_keyword_predicate(path, grammar, remaining)? =>
            {
                Ok(())
            }
            outcome => outcome,
        }
    }

    // A required call forwards its callee's leading one-keyword predicate
    // to the enclosing choice. The original rule still owns the syntax
    // and model actions. Calls with a local hidden policy need a separate
    // cursor proof before their predicate can be evaluated at the caller.
    fn bind_called_keyword_predicate(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some(occurrence) = path.strip_suffix("/choice") else {
            return Ok(false);
        };
        let Some((_, _, choice)) =
            super::super::nullable_repetition::prefix_source_occurrence_with_work(
                grammar, occurrence, remaining,
            )?
        else {
            return Ok(false);
        };
        let Kind::Alternative(arms) = &choice.kind else {
            return Ok(false);
        };
        if choice.cardinality != '1' {
            return Ok(false);
        }
        let Some(arm) = arms.first() else {
            return Ok(false);
        };
        let Kind::Call(name) = &arm.kind else {
            return Ok(false);
        };
        if arm.cardinality != '1' || super::super::visible_entry_guard(arm) {
            return Ok(false);
        }
        let mut name = name;
        let keyword = loop {
            analysis_charge(remaining)?;
            let Some(rule) = grammar.rules.get(name) else {
                return Ok(false);
            };
            if rule.hidden.is_some() {
                return Ok(false);
            }
            let first = match &rule.body.kind {
                Kind::Sequence(parts) if rule.body.cardinality == '1' => parts.first(),
                _ => Some(&rule.body),
            };
            let Some(Expr {
                cardinality: '1',
                kind,
                first_set_predicated,
                ..
            }) = first
            else {
                return Ok(false);
            };
            match (first_set_predicated, kind) {
                (true, Kind::Literal(keyword)) => break keyword,
                (false, Kind::SyntacticPredicate(operand)) => match operand.as_ref() {
                    Expr {
                        cardinality: '1',
                        kind: Kind::Literal(keyword),
                        ..
                    } => break keyword,
                    _ => return Ok(false),
                },
                (false, Kind::Call(target)) if matches!(rule.body.kind, Kind::Call(_)) => {
                    name = target;
                }
                _ => return Ok(false),
            }
        };
        let Some(&entry) = self
            .decisions
            .get(path)
            .and_then(|decision| decision.entries.first())
        else {
            return Ok(false);
        };
        if !matches!(self.states[entry].edges.as_slice(), [Edge::Call { .. }]) {
            return Ok(false);
        }
        let symbol = grammar.keyword_symbol(keyword);
        // Limit speculation before trying either proof. In particular, the
        // ordinary proof must not enumerate the shared recursive language.
        let allowance = (*remaining).min(2_000);
        let mut work = allowance;
        let shared =
            self.bind_called_shared_recursive_tail(path, grammar, arms, name, &symbol, &mut work);
        *remaining -= allowance - work;
        match shared {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(error) if error == "Grammar prediction budget exceeded" && work == 0 => {}
            Err(error) => return Err(error),
        }
        if self.recursive_decisions.contains(path) {
            return Ok(false);
        }
        let target = self.state()?;
        let guard_path = format!("{path}/called-keyword");
        self.first_guards
            .insert(guard_path.clone(), [symbol].into());
        self.states[target].edges = std::mem::take(&mut self.states[entry].edges);
        self.states[entry].edges.push(Edge::First {
            path: guard_path,
            target,
        });
        let allowance = (*remaining).min(2_000);
        let mut work = allowance;
        let proof = self.verify_disjoint_with_discovery_remaining(path, &mut work, Some(allowance));
        *remaining -= allowance - work;
        proof.map(|()| true)
    }

    // In a guarded choice with a common recursive tail, the guarded keyword
    // selects the arm before the shared call. Prove that each competing arm
    // can consume the same prefix and returns immediately after that call.
    fn bind_called_shared_recursive_tail(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        arms: &[Expr],
        preferred: &str,
        keyword: &PredictionSymbol,
        work: &mut usize,
    ) -> Result<bool, String> {
        let Some((tail, prefix)) = called_tail(grammar, preferred) else {
            return Ok(false);
        };
        let mut tokens = vec![keyword.clone()];
        for expr in prefix.iter().skip(1) {
            analysis_charge(work)?;
            let Expr {
                cardinality: '1',
                first_set_predicated: false,
                kind: Kind::Literal(text),
                ..
            } = expr
            else {
                return Ok(false);
            };
            tokens.push(grammar.keyword_symbol(text));
        }
        let Some(&(tail_entry, _)) = self.rules.get(tail) else {
            return Ok(false);
        };
        if !self.recursion_witness(tail_entry, self.call_depth(), work)? {
            return Ok(false);
        }
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let mut partition = Vec::with_capacity(arms.len());
        partition.push(BTreeSet::from([keyword.clone()]));
        let mut seen = BTreeSet::new();
        let mut shared = false;
        for arm in &arms[1..] {
            let (starts, nullable) =
                crate::grammar::first_sets::analyze_with_remaining(arm, grammar, 0, work)?;
            if nullable || crate::grammar::visible_entry_guard(arm) {
                return Ok(false);
            }
            let mut starts = starts
                .iter()
                .map(|symbol| prediction_symbol_from_first(symbol))
                .collect::<Result<BTreeSet<_>, _>>()?;
            if starts.remove(keyword) {
                let Expr {
                    cardinality: '1',
                    kind: Kind::Call(fallback),
                    ..
                } = arm
                else {
                    return Ok(false);
                };
                let Some((fallback_tail, fallback_prefix)) = called_tail(grammar, fallback) else {
                    return Ok(false);
                };
                if shared || tail != fallback_tail {
                    return Ok(false);
                }
                let index = fallback_prefix.len();
                let Some(&stop) = self
                    .decisions
                    .get(&format!("rule/{fallback}/s{index}/recovery"))
                    .and_then(|point| point.entries.first())
                else {
                    return Ok(false);
                };
                let Some(&(start, _)) = self.rules.get(fallback) else {
                    return Ok(false);
                };
                let mut positions = BTreeSet::from([(start, Vec::new())]);
                for token in &tokens {
                    let (mut frontier, _) =
                        self.prefix_frontier(positions, entry_end, Some(stop), true, work)?;
                    let Some(next) = frontier.remove(token) else {
                        return Ok(false);
                    };
                    positions = next;
                }
                let (_, reached) =
                    self.prefix_frontier(positions, entry_end, Some(stop), true, work)?;
                if !reached.contains(&(stop, Vec::new())) {
                    return Ok(false);
                }
                shared = true;
            }
            for token in &starts {
                analysis_charge(work)?;
                if !seen.insert(token.clone()) {
                    return Ok(false);
                }
            }
            partition.push(starts);
        }
        if !shared {
            return Ok(false);
        }
        let decision = self.decisions.get(path).ok_or("Missing called choice")?;
        if decision.entries.len() != partition.len() || decision.exit.is_some() {
            return Ok(false);
        }
        self.first_guards.extend(
            decision
                .entries
                .iter()
                .copied()
                .map(continuation_guard_path)
                .zip(partition),
        );
        self.states[decision.entries[0]].continuation_guard =
            Some(ContinuationGuard::SingleTokenChoice);
        Ok(true)
    }

    fn bind_recursive_guard_cutoff(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        shared_suffix: bool,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let has_limit = self.has_limited_lookahead(path);
        if (grammar.parser_backtracking && (!shared_suffix || !has_limit))
            || !path.ends_with("/choice")
            || !self.recursive_decisions.contains(path)
        {
            return Ok(false);
        }
        let decision = self.decisions.get(path).ok_or("Missing recursive choice")?;
        let guarded = self.ordered_guard_alternatives(decision, || analysis_charge(remaining))?;
        if guarded.is_empty() || (guarded.contains(&0) && !shared_suffix) {
            return Ok(false);
        }
        let &first = decision
            .entries
            .first()
            .ok_or("Missing recursive choice entry")?;
        let end = self.entry_end_of_input(&grammar.entry)?;
        for alternative in guarded {
            if let [Edge::Full { target, stop, .. }] =
                self.states[decision.entries[alternative]].edges.as_slice()
            {
                let (starters, reached) = self.prefix_frontier(
                    [(*target, Vec::new())],
                    end,
                    Some(*stop),
                    false,
                    remaining,
                )?;
                if starters.is_empty() || reached.contains(&(*stop, Vec::new())) {
                    return Ok(false);
                }
            }
        }
        if !has_limit {
            let limit = grammar
                .parser_lookahead
                .and_then(std::num::NonZeroU32::new)
                .unwrap_or(std::num::NonZeroU32::MIN);
            // A default cutoff is available only when the bounded proof
            // finds a winning prefix for every branch.
            if shared_suffix {
                if !self.admit_ordered_choice_inner(
                    path,
                    &grammar.entry,
                    remaining,
                    false,
                    Some(limit),
                )? {
                    return Ok(false);
                }
            } else {
                self.bind_limited_lookahead(path, grammar, limit, false, remaining)?;
            }
        }
        let limit = self.states[first]
            .lookahead
            .as_mut()
            .ok_or_else(|| format!("Missing qualified recursive guard cutoff at {path}"))?;
        limit.recursive_guard_cutoff = true;
        Ok(true)
    }

    pub(crate) fn requires_rule_local_keyword_optional(&self, path: &str) -> bool {
        self.decisions
            .get(path)
            .and_then(|decision| decision.entries.first())
            .is_some_and(|entry| self.states[*entry].rule_local_keyword_optional)
    }

    // Compare both branch graphs up to their distinct final tokens. Matching
    // call targets share a parser, so the proof follows their continuations
    // without expanding the called rule. Epsilon edges preserve branch order.
    pub(super) fn has_shared_call_with_distinct_final_tokens(
        &self,
        guard: usize,
        fallback: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let [Edge::Full { target, stop, .. }] = self.states[guard].edges.as_slice() else {
            return Ok(false);
        };
        if !matches!(
            self.states[*target].edges.as_slice(),
            [Edge::Token(symbol, _)] if *symbol != PredictionSymbol::End
        ) {
            return Ok(false);
        }
        let mut pending = vec![(*target, fallback)];
        let mut visited = std::collections::BTreeSet::new();
        let mut saw_call = false;
        let mut saw_final_difference = false;
        while let Some((guarded, fallback)) = pending.pop() {
            analysis_charge(remaining)?;
            if !visited.insert((guarded, fallback)) {
                continue;
            }
            let left_edges = &self.states[guarded].edges;
            let right_edges = &self.states[fallback].edges;
            if left_edges.is_empty() || left_edges.len() != right_edges.len() {
                return Ok(false);
            }
            for (left, right) in left_edges.iter().zip(right_edges) {
                analysis_charge(remaining)?;
                match (left, right) {
                    (Edge::Epsilon(left), Edge::Epsilon(right)) => pending.push((*left, *right)),
                    (Edge::Token(left, next_left), Edge::Token(right, next_right))
                        if *left != PredictionSymbol::End && *right != PredictionSymbol::End =>
                    {
                        if left == right {
                            pending.push((*next_left, *next_right));
                        } else if next_left == stop && next_right == stop {
                            saw_final_difference = true;
                        } else {
                            return Ok(false);
                        }
                    }
                    (
                        Edge::Call {
                            target: left,
                            follow: next_left,
                        },
                        Edge::Call {
                            target: right,
                            follow: next_right,
                        },
                    ) if left == right => {
                        saw_call = true;
                        pending.push((*next_left, *next_right));
                    }
                    _ => return Ok(false),
                }
            }
        }
        Ok(saw_call && saw_final_difference)
    }

    fn leading_keyword_tail_path(body: usize) -> String {
        format!("@leading-keyword-tail/{body}")
    }

    pub(in crate::grammar) fn bind_leading_keyword_predicates(
        &mut self,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let mut plans = Vec::new();
        for (path, decision) in &self.decisions {
            let [body, exit] = decision.entries.as_slice() else {
                continue;
            };
            if !self.states[*exit].rule_stop
                || !matches!(
                    self.states[*body].edges.as_slice(),
                    [Edge::Full { scope: None, .. }]
                )
                || self.states[*body].lookahead.is_some()
            {
                continue;
            }
            let Some(keyword) = self.quantified_leading_keyword(path, grammar) else {
                if let Some((keywords, stop)) =
                    self.called_keyword_repeat(path, grammar, remaining)?
                {
                    let entry = self.entry_end_of_input(&grammar.entry)?;
                    let allowance = (*remaining).min(4_096);
                    let mut work = allowance;
                    let proof =
                        self.called_keyword_second_tokens(&keywords, stop, *exit, entry, &mut work);
                    *remaining -= allowance - work;
                    match proof {
                        Ok((shared, starters)) => {
                            if !shared.is_empty() {
                                plans.push((format!("@called-keyword-second/{path}"), shared));
                                plans.push((format!("@called-keyword-body/{path}"), starters));
                            }
                            plans.push((Self::called_keyword_repeat_path(path), keywords));
                        }
                        Err(error)
                            if work == 0 || error == "Parser recovery call depth exceeded" => {}
                        Err(error) => return Err(error),
                    }
                }
                continue;
            };
            let Some((_, stop)) = self.full_keyword_operand(*body) else {
                continue;
            };
            let entry = self.entry_end_of_input(&grammar.entry)?;
            // A full predicate on the keyword alone cannot decide the repeat
            // when a caller can consume that same keyword after the rule returns.
            // Bind the next body token only when the source graph distinguishes
            // taking the body from leaving the keyword to a caller.
            let allowance = (*remaining).min(4_096);
            let mut work = allowance;
            let proof = (|| {
                let (after_guard, seen) = self.prefix_frontier(
                    [(stop, Vec::new())],
                    entry,
                    Some(*exit),
                    false,
                    &mut work,
                )?;
                if after_guard.is_empty() || seen.contains(&(*exit, Vec::new())) {
                    return Ok::<_, String>(BTreeSet::new());
                }
                let (following, _) =
                    self.prefix_frontier([(*exit, Vec::new())], entry, None, false, &mut work)?;
                let Some(shared) = following.get(&PredictionSymbol::Keyword(keyword.into())) else {
                    return Ok(BTreeSet::new());
                };
                let (after_exit, _) =
                    self.prefix_frontier(shared.iter().cloned(), entry, None, false, &mut work)?;
                if after_exit
                    .keys()
                    .any(|token| !after_guard.contains_key(token))
                {
                    Ok(after_guard.into_keys().collect())
                } else {
                    Ok(BTreeSet::new())
                }
            })();
            *remaining -= allowance - work;
            match proof {
                Ok(symbols) if !symbols.is_empty() => {
                    plans.push((Self::leading_keyword_tail_path(*body), symbols))
                }
                Ok(_) => {}
                Err(error) if work == 0 || error == "Parser recovery call depth exceeded" => {}
                Err(error) => return Err(error),
            }
        }
        self.first_guards.extend(plans);
        Ok(())
    }

    fn full_keyword_operand(&self, guard: usize) -> Option<(&str, usize)> {
        let [Edge::Full { target, stop, .. }] = self.states.get(guard)?.edges.as_slice() else {
            return None;
        };
        let token = self.after_optional_action(*target, *stop)?;
        let [Edge::Token(PredictionSymbol::Keyword(keyword), next)] =
            self.states.get(token)?.edges.as_slice()
        else {
            return None;
        };
        (next == stop && target != stop).then_some((keyword, *stop))
    }

    pub(super) fn leading_keyword_tail(&self, body: usize) -> Option<&BTreeSet<PredictionSymbol>> {
        self.first_guards
            .get(&Self::leading_keyword_tail_path(body))
    }

    pub(super) fn predict_leading_keyword_tail(
        &self,
        body: usize,
        tail: &BTreeSet<PredictionSymbol>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<usize, String> {
        let (keyword, _) = self
            .full_keyword_operand(body)
            .ok_or("Missing leading keyword operand")?;
        let opening = runtime_work_read(input, remaining, "leading_keyword_tail")?;
        if !matches!(opening, Some(PredictionSymbol::Keyword(actual)) if actual == keyword) {
            return Ok(1);
        }
        let second = runtime_work_read(input, remaining, "leading_keyword_tail")?;
        Ok(usize::from(
            !second.is_some_and(|symbol| tail.contains(&symbol)),
        ))
    }

    // A quantified occurrence can commit on its leading full keyword
    // predicate when the guard uses the current input's hidden policy.
    fn quantified_leading_keyword(&self, path: &str, grammar: &super::Grammar) -> Option<&str> {
        let guard = self.quantified_leading_guard(path, grammar)?;
        self.full_keyword_operand(guard).map(|(keyword, _)| keyword)
    }

    fn quantified_leading_guard(&self, path: &str, grammar: &super::Grammar) -> Option<usize> {
        let occurrence = self
            .decisions
            .get(&format!("{}/recovery", path.strip_suffix("/repeat")?))?;
        let decision = self.decisions.get(path)?;
        let [start, occurrence_end] = occurrence.entries.as_slice() else {
            return None;
        };
        let [body, end] = decision.entries.as_slice() else {
            return None;
        };
        if occurrence.exit.is_some() || decision.exit != Some(1) || occurrence_end != end {
            return None;
        }
        // A checked local join can distinguish taking the keyword from
        // leaving the same token for the required continuation.
        if self
            .decisions
            .contains_key(&super::ordered_choice_boundary_path(*body))
        {
            return None;
        }
        let entry = self.states.get(*start)?.edges.as_slice();
        let optional = matches!(entry, [Edge::Epsilon(enter), Edge::Epsilon(exit)] if enter == body && exit == end);
        let required = matches!(entry, [Edge::Epsilon(enter)] if enter == body);
        let guard = match self.states.get(*body)?.edges.as_slice() {
            [Edge::Full { .. }] if optional => *body,
            [Edge::Call { target, follow }] => {
                let continuation = self.states.get(*follow)?.edges.as_slice();
                let optional_exit =
                    optional && matches!(continuation, [Edge::Epsilon(exit)] if exit == end);
                let required_repeat = required
                    && matches!(continuation, [Edge::Epsilon(repeat), Edge::Epsilon(exit)] if repeat == body && exit == end);
                if (!optional_exit && !required_repeat)
                    || !self.rule_inherits_hidden(*target, grammar)
                {
                    return None;
                }
                *target
            }
            _ => return None,
        };
        Some(guard)
    }

    pub(crate) fn predict_quantified_leading_keyword(
        &self,
        path: &str,
        grammar: &super::Grammar,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Option<Result<Option<usize>, String>> {
        let keyword = self.quantified_leading_keyword(path, grammar)?;
        let first = *self.decisions.get(path)?.entries.first()?;
        if self.leading_keyword_tail(first).is_some() {
            return None;
        }
        Some((|| {
            charge(remaining)?;
            let symbol = input.read(remaining)?;
            Ok(
                matches!(symbol, Some(PredictionSymbol::Keyword(actual)) if actual == keyword)
                    .then_some(0),
            )
        })())
    }

    fn called_keyword_repeat_path(path: &str) -> String {
        format!("@called-keyword-repeat/{path}")
    }

    pub(crate) fn has_called_keyword_repeats(&self) -> bool {
        self.first_guards
            .range::<str, _>((
                std::ops::Bound::Included("@called-keyword-repeat/"),
                std::ops::Bound::Unbounded,
            ))
            .next()
            .is_some_and(|(key, _)| key.starts_with("@called-keyword-repeat/"))
    }

    pub(crate) fn called_keyword_repeat_plan(
        &self,
        decision: &str,
    ) -> Option<CalledKeywordRepeat<'_>> {
        Some(CalledKeywordRepeat {
            keywords: self
                .first_guards
                .get(&Self::called_keyword_repeat_path(decision))?,
            second_token_keywords: self
                .first_guards
                .get(&format!("@called-keyword-second/{decision}")),
            body_starters: self
                .first_guards
                .get(&format!("@called-keyword-body/{decision}")),
        })
    }

    fn called_keyword_repeat(
        &self,
        path: &str,
        grammar: &super::Grammar,
        work: &mut usize,
    ) -> Result<Option<(BTreeSet<PredictionSymbol>, usize)>, String> {
        let Some(guard) = self.quantified_leading_guard(path, grammar) else {
            return Ok(None);
        };
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[guard].edges.as_slice()
        else {
            return Ok(None);
        };
        let Some(at) = self.after_optional_action(*target, *stop) else {
            return Ok(None);
        };
        let [Edge::Call { target, follow }] = self.states[at].edges.as_slice() else {
            return Ok(None);
        };
        if follow != stop || self.states[*target].edges.len() < 2 {
            return Ok(None);
        }
        let mut callee = None;
        for (name, (entry, end)) in &self.rules {
            analysis_charge(work)?;
            if entry == target {
                callee = Some((name, end));
                break;
            }
        }
        let Some((name, callee_stop)) = callee else {
            return Ok(None);
        };
        if !grammar
            .rules
            .get(name)
            .is_some_and(|rule| rule.hidden.is_none())
        {
            return Ok(None);
        }
        let mut keywords = BTreeSet::new();
        for arm in &self.states[*target].edges {
            analysis_charge(work)?;
            let Edge::Epsilon(branch) = arm else {
                return Ok(None);
            };
            let [Edge::Token(keyword @ PredictionSymbol::Keyword(_), end)] =
                self.states[*branch].edges.as_slice()
            else {
                return Ok(None);
            };
            if end != callee_stop || !keywords.insert(keyword.clone()) {
                return Ok(None);
            }
        }
        Ok(Some((keywords, *stop)))
    }

    // Some callers can leave the operator as follow syntax. If that path
    // has a different next token, the repeat must recognize a body starter.
    fn called_keyword_second_tokens(
        &self,
        keywords: &BTreeSet<PredictionSymbol>,
        guard_stop: usize,
        exit: usize,
        entry: (usize, usize),
        work: &mut usize,
    ) -> Result<(BTreeSet<PredictionSymbol>, BTreeSet<PredictionSymbol>), String> {
        let (body, reached) =
            self.prefix_frontier([(guard_stop, Vec::new())], entry, Some(exit), false, work)?;
        if body.is_empty() || reached.contains(&(exit, Vec::new())) {
            return Ok((BTreeSet::new(), BTreeSet::new()));
        }
        let (following, _) =
            self.prefix_frontier([(exit, Vec::new())], entry, None, false, work)?;
        let mut shared = BTreeSet::new();
        for keyword in keywords {
            analysis_charge(work)?;
            let Some(after_opening) = following.get(keyword) else {
                continue;
            };
            let (after_exit, _) =
                self.prefix_frontier(after_opening.iter().cloned(), entry, None, false, work)?;
            for symbol in after_exit.keys() {
                analysis_charge(work)?;
                if !body.contains_key(symbol) {
                    shared.insert(keyword.clone());
                    break;
                }
            }
        }
        Ok((shared, body.into_keys().collect()))
    }

    /// A nonnullable one-token guard can exclude entry immediately. On a
    /// match, commit only when the actual continuation cannot consume that token.
    pub(crate) fn predict_called_keyword_repeat<'caller>(
        &self,
        occurrence: &str,
        plan: CalledKeywordRepeat<'_>,
        callers: impl Iterator<Item = &'caller str>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<Option<bool>, String> {
        charge(remaining)?;
        let checkpoint = input.checkpoint()?;
        let prior_lookahead = input.lookahead_mark();
        let symbol = runtime_work_read(input, remaining, "called_keyword_repeat")?;
        let Some(symbol) = symbol.filter(|symbol| plan.keywords.contains(symbol)) else {
            return Ok(Some(false));
        };
        let callers = callers.collect::<Vec<_>>();
        let following = self.recovery_symbols_with_work(occurrence, &callers, remaining);
        match following {
            Ok(following) if !following.contains(&symbol) => {
                if let Some(keywords) = plan.second_token_keywords
                    && keywords.contains(&symbol)
                {
                    let starters = plan
                        .body_starters
                        .ok_or("Missing keyword repeat body frontier")?;
                    let next = runtime_work_read(input, remaining, "called_keyword_repeat")?;
                    return Ok(Some(next.is_some_and(|token| starters.contains(&token))));
                }
                Ok(Some(true))
            }

            result => {
                input.rewind(checkpoint)?;
                if let Some(mark) = prior_lookahead {
                    input.restore_lookahead(mark);
                }
                result.map(|_| None)
            }
        }
    }

    pub(crate) fn has_scoped_repeat_predicate(&self, occurrence: &str) -> bool {
        matches!(
            self.repeat_entry_edge(occurrence),
            Some(Edge::Full { scope: Some(_), .. })
        )
    }

    pub(crate) fn repeat_first_guard(&self, occurrence: &str) -> Option<&str> {
        match self.repeat_entry_edge(occurrence) {
            Some(Edge::First { path, .. }) => Some(path),
            _ => None,
        }
    }

    pub(crate) fn repeat_entry_keyword(&self, occurrence: &str) -> Option<&str> {
        match self.repeat_entry_edge(occurrence) {
            Some(Edge::Token(PredictionSymbol::Keyword(keyword), _)) => Some(keyword),
            _ => None,
        }
    }

    pub(in crate::grammar) fn bind_required_repeat_lookahead(
        &mut self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let Some(occurrence) = path.strip_suffix("/repeat") else {
            return Ok(());
        };
        analysis_charge(remaining)?;
        let (Some(recovery), Some(decision)) = (
            self.decisions.get(&format!("{occurrence}/recovery")),
            self.decisions.get(path),
        ) else {
            return Ok(());
        };
        let ([start, end], [body, exit]) =
            (recovery.entries.as_slice(), decision.entries.as_slice())
        else {
            return Ok(());
        };
        // '+' initially has only the body edge. Its verified take/exit
        // choice belongs to the continuation after that body.
        if recovery.exit.is_none()
            && decision.exit == Some(1)
            && end == exit
            && matches!(self.states[*start].edges.as_slice(), [Edge::Epsilon(enter)] if enter == body)
        {
            analysis_charge(remaining)?;
            self.decisions.insert(
                format!("{occurrence}/required-repeat-lookahead/recovery"),
                super::Decision {
                    entries: vec![*start, *end],
                    exit: None,
                },
            );
        }
        Ok(())
    }

    pub(crate) fn predicts_required_repeat_entry(&self, occurrence: &str) -> bool {
        self.decisions
            .contains_key(&format!("{occurrence}/required-repeat-lookahead/recovery"))
    }

    fn repeat_entry_edge(&self, occurrence: &str) -> Option<&Edge> {
        let decision = self.decisions.get(&format!("{occurrence}/repeat"))?;
        let [enter, _] = decision.entries.as_slice() else {
            return None;
        };
        match self.states[*enter].edges.as_slice() {
            [edge] if decision.exit == Some(1) => Some(edge),
            _ => None,
        }
    }

    // Both alternatives lead with visible Full predicates. When the first
    // operand is a single keyword, the fallback may call a rule made up of
    // nonempty keyword sequences.
    fn ordered_suffix_predicates(
        &self,
        path: &str,
        grammar: &super::Grammar,
    ) -> Option<(bool, [(usize, usize); 2])> {
        let (base, repeat) = path
            .strip_suffix("/repeat")
            .map(|base| (base, true))
            .or_else(|| path.strip_suffix("/choice").map(|base| (base, false)))?;
        let repetition = self.decisions.get(&format!("{base}/repeat")).or_else(|| {
            (!repeat)
                .then(|| {
                    self.decisions
                        .get(&format!("{}/repeat", base.strip_suffix("/s0")?))
                })
                .flatten()
        })?;
        let [enter, _] = repetition.entries.as_slice() else {
            return None;
        };
        let choice = self.decisions.get(&format!("{base}/choice")).or_else(|| {
            repeat
                .then(|| self.decisions.get(&format!("{base}/s0/choice")))
                .flatten()
        })?;
        let [first, second] = choice.entries.as_slice() else {
            return None;
        };
        if repetition.exit != Some(1)
            || choice.exit.is_some()
            || !matches!(self.states.get(*enter)?.edges.as_slice(), [Edge::Epsilon(left), Edge::Epsilon(right)] if left == first && right == second)
        {
            return None;
        }
        let [
            Edge::Full {
                target: left,
                stop: left_stop,
                ..
            },
        ] = self.states.get(*first)?.edges.as_slice()
        else {
            return None;
        };
        let [
            Edge::Full {
                target: right,
                stop: right_stop,
                ..
            },
        ] = self.states.get(*second)?.edges.as_slice()
        else {
            return None;
        };
        let right_operand = self.after_optional_action(*right, *right_stop)?;
        let right_edges = &self.states.get(right_operand)?.edges;
        let flat_choice = right_edges.len() >= 2
            && right_edges.iter().all(
                |edge| matches!(edge, Edge::Epsilon(state) if self.is_single_keyword(*state, *right_stop)),
            );
        let keyword_rule = matches!(right_edges.as_slice(),
            [Edge::Call { target, follow }]
                if follow == right_stop
                    && self.is_single_keyword(self.after_optional_action(*left, *left_stop)?, *left_stop)
                    && self.rule_inherits_hidden(*target, grammar)
                    && self.is_keyword_sequence_rule(*target)
        );
        if left == left_stop
            || right == right_stop
            || !(self.is_single_keyword(right_operand, *right_stop) || flat_choice || keyword_rule)
        {
            return None;
        }
        Some((repeat, [(*left, *left_stop), (*right, *right_stop)]))
    }

    fn after_optional_action(&self, start: usize, stop: usize) -> Option<usize> {
        Some(match self.states.get(start)?.edges.as_slice() {
            [Edge::Action(next)] if *next != stop => *next,
            _ => start,
        })
    }

    fn is_single_keyword(&self, start: usize, stop: usize) -> bool {
        self.states.get(start).is_some_and(|state| {
            matches!(state.edges.as_slice(), [Edge::Token(PredictionSymbol::Keyword(_), end)] if *end == stop)
        })
    }

    pub(super) fn guarded_keyword_alternatives(
        &self,
        decision: &Decision,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let [first, fallback @ ..] = decision.entries.as_slice() else {
            return Ok(false);
        };
        if decision.exit.is_some() || fallback.is_empty() {
            return Ok(false);
        }
        let Some([Edge::Full { target, stop, .. }]) =
            self.states.get(*first).map(|state| state.edges.as_slice())
        else {
            return Ok(false);
        };
        let Some([Edge::Token(PredictionSymbol::Keyword(prefix), next)]) =
            self.states.get(*target).map(|state| state.edges.as_slice())
        else {
            return Ok(false);
        };
        // The predicate must consume beyond the shared prefix. Every branch
        // ends at the same join, so the guard never inspects the caller tail.
        if next == stop {
            return Ok(false);
        }
        let mut cursor = *next;
        while cursor != *stop {
            analysis_charge(remaining)?;
            let Some([Edge::Token(PredictionSymbol::Keyword(_), next)]) =
                self.states.get(cursor).map(|state| state.edges.as_slice())
            else {
                return Ok(false);
            };
            cursor = *next;
        }
        let mut keywords = std::collections::BTreeSet::new();
        for &entry in fallback {
            analysis_charge(remaining)?;
            let Some([Edge::Token(PredictionSymbol::Keyword(keyword), end)]) =
                self.states.get(entry).map(|state| state.edges.as_slice())
            else {
                return Ok(false);
            };
            if end != stop || !keywords.insert(keyword) {
                return Ok(false);
            }
        }
        Ok(keywords.contains(prefix))
    }

    pub(super) fn keyword_input_excludes(
        &self,
        start: usize,
        stop: usize,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let checkpoint = input.checkpoint()?;
        // Pay for both the lookahead and its rewind before moving the reader.
        charge(remaining)?;
        charge(remaining)?;
        let symbol = input.read(remaining);
        input.rewind(checkpoint)?;
        let Some(symbol @ (PredictionSymbol::Keyword(_) | PredictionSymbol::End)) = symbol? else {
            return Ok(false);
        };
        let mut analysis = super::super::GrammarAnalysisWorkBudget::default().units();
        let work = self.predicate_proof_work(
            remaining,
            &mut analysis,
            "Full syntactic predicate requires a finite shared prediction work budget",
        )?;
        self.keyword_frontier_excludes(start, stop, &symbol, work)
    }

    pub(super) fn keyword_frontier_excludes(
        &self,
        start: usize,
        stop: usize,
        symbol: &PredictionSymbol,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut pending = vec![start];
        let mut reached = std::collections::BTreeSet::new();
        let mut saw_keyword = false;
        while let Some(index) = pending.pop() {
            analysis_charge(remaining)?;
            if index == stop {
                return Ok(false);
            }
            if !reached.insert(index) {
                continue;
            }
            let state = self
                .states
                .get(index)
                .ok_or("Dangling predicate frontier")?;
            // A return before reading a keyword would depend on the caller's
            // continuation. Leave any such operand to the full verifier.
            if state.rule_stop || state.accepting || state.edges.is_empty() {
                return Ok(false);
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Token(candidate @ PredictionSymbol::Keyword(_), _)
                        if candidate != symbol =>
                    {
                        saw_keyword = true;
                    }
                    Edge::Token(_, _) => return Ok(false),
                    Edge::Epsilon(target)
                    | Edge::Action(target)
                    | Edge::First { target, .. }
                    | Edge::Full { target, .. }
                    | Edge::Call { target, .. } => pending.push(*target),
                }
            }
        }
        Ok(saw_keyword)
    }

    fn rule_inherits_hidden(&self, target: usize, grammar: &super::Grammar) -> bool {
        self.rules.iter().any(|(name, (entry, _))| {
            *entry == target
                && grammar
                    .rules
                    .get(name)
                    .is_some_and(|rule| rule.hidden.is_none())
        })
    }

    fn is_keyword_sequence_rule(&self, start: usize) -> bool {
        let token_sequence = |mut cursor: usize| {
            // A compiled straight-line sequence cannot visit more states
            // than the program contains.
            for _ in 0..self.states.len() {
                let Some(state) = self.states.get(cursor) else {
                    return false;
                };
                let [Edge::Token(PredictionSymbol::Keyword(_), next)] = state.edges.as_slice()
                else {
                    return false;
                };
                if self.states.get(*next).is_some_and(|state| state.rule_stop) {
                    return true;
                }
                cursor = *next;
            }
            false
        };
        self.states
            .get(start)
            .is_some_and(|state| match state.edges.as_slice() {
                [Edge::Token(PredictionSymbol::Keyword(_), _)] => token_sequence(start),
                branches if branches.len() >= 2 => branches
                    .iter()
                    .all(|edge| matches!(edge, Edge::Epsilon(entry) if token_sequence(*entry))),
                _ => false,
            })
    }

    pub(crate) fn predict_ordered_suffix_predicates(
        &self,
        path: &str,
        grammar: &super::Grammar,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Option<Result<Option<usize>, String>> {
        let (repeat, prefixes) = self.ordered_suffix_predicates(path, grammar)?;
        Some((|| {
            let verification = CompletionVerification::GuardOverapproximation;
            for (alternative, (start, stop)) in prefixes.into_iter().enumerate() {
                if self.keyword_input_excludes(start, stop, input, remaining)? {
                    continue;
                }
                let mut analysis = super::super::GrammarAnalysisWorkBudget::default().units();
                let work = self.predicate_proof_work(
                    remaining,
                    &mut analysis,
                    "Full syntactic predicate requires a finite shared prediction work budget",
                )?;
                let scope = self.verify_completion_scope_with_verification(
                    start,
                    stop,
                    work,
                    verification,
                )?;
                let checkpoint = input.checkpoint()?;
                charge(remaining)?;
                let result = self.run_prediction_at_depth_with_completion_verification(
                    PredictionGoal::Completion {
                        start,
                        stop,
                        scope: &scope,
                        productivity: CompletionProductivity::MustConsumeSourceToken,
                    },
                    input,
                    remaining,
                    0,
                    verification,
                );
                input.rewind(checkpoint)?;
                match result? {
                    PredictionOutcome::Completed(true) => {
                        return Ok(Some(if repeat { 0 } else { alternative }));
                    }
                    PredictionOutcome::Completed(false) => {}
                    _ => return Err("Suffix predicate returned a parser decision".into()),
                }
            }
            Ok(None)
        })())
    }

    // A mandatory leading predicate in the first callee supplies a checked,
    // productive prefix. The ordinary predictor resolves both alternatives
    // against each input and still reports unresolved ambiguity.
    fn verify_leading_callee_predicate(
        &self,
        path: &str,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        let Some(decision) = self
            .decisions
            .get(path)
            .filter(|decision| decision.exit.is_none())
        else {
            return Ok(false);
        };
        let pair = match decision.entries.as_slice() {
            [first, second] => Some([*first, *second]),
            entries => self.single_initial_overlap(entries, remaining)?,
        };
        let Some([first, second]) = pair else {
            return Ok(false);
        };
        let [Edge::Call { target, .. }] = self.states[first].edges.as_slice() else {
            return Ok(false);
        };
        if match self.states[second].edges.as_slice() {
            [Edge::Full { .. } | Edge::First { .. }] => true,
            [Edge::Call { target: other, .. }] => other == target,
            _ => false,
        } {
            return Ok(false);
        }
        let [Edge::Full { target, stop, .. }] = self.states[*target].edges.as_slice() else {
            return Ok(false);
        };
        let (_, reached) = self.verify_completion_scope_with_reach(
            *target,
            *stop,
            remaining,
            CompletionVerification::InputCheckedCompletion,
            None,
        )?;
        let mut keyword = None;
        for index in reached {
            analysis_charge(remaining)?;
            if index == *stop || self.states[index].rule_stop {
                continue;
            }
            for edge in &self.states[index].edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Token(PredictionSymbol::Keyword(text), end) if end == stop => {
                        if keyword.is_some_and(|previous| previous != text) {
                            return Ok(false);
                        }
                        keyword = Some(text);
                    }
                    Edge::Epsilon(end)
                    | Edge::Action(end)
                    | Edge::Token(_, end)
                    | Edge::Call { follow: end, .. }
                    | Edge::First { target: end, .. }
                    | Edge::Full { target: end, .. }
                        if end == stop =>
                    {
                        return Ok(false);
                    }
                    _ => {}
                }
            }
        }
        Ok(keyword.is_some() && target != stop)
    }

    // Selected ONLY by the actual InputChecked runtime companion in the fresh
    // compiler. This is a per-input replay obligation, not global disjointness,
    // a repeat record, or authority for a serialized/untyped program.
    pub(in crate::grammar) fn verify_input_checked_deferred_decision_with_remaining(
        &self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        match self.input_checked_source_choice(path, grammar, remaining)? {
            DeferredChoiceProof::Qualified => Ok(()),
            proof => {
                // Eligibility declines keep the literal old proof and SAME
                // actual remaining pool. Qualification errors never retry.
                let old =
                    self.verify_nullable_deferred_decision_with_remaining(path, grammar, remaining);
                if matches!(proof, DeferredChoiceProof::RequiresRuntimeBoundary) {
                    old.map_err(|message| format!("{message}; final recursive-first metadata requires an exact runtime completion boundary at {path}"))
                } else {
                    old
                }
            }
        }
    }

    pub(super) fn input_checked_source_choice(
        &self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<DeferredChoiceProof, String> {
        self.input_checked_source_choice_inner(path, grammar, remaining, false)
    }

    pub(super) fn input_checked_runtime_source_choice(
        &self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        source_choice_lookup_work(self.recursive_decisions.len(), path.len(), remaining)?;
        if !self.recursive_decisions.contains(path) {
            return Ok(false);
        }
        Ok(matches!(
            self.input_checked_source_choice_inner(path, grammar, remaining, true)?,
            DeferredChoiceProof::Qualified
        ))
    }

    fn input_checked_source_choice_inner(
        &self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
        allow_runtime_boundary: bool,
    ) -> Result<DeferredChoiceProof, String> {
        analysis_charge(remaining)?;
        if !grammar.profile.supports_guarded_runtime() || !path.ends_with("/choice") {
            return Ok(DeferredChoiceProof::Unsupported);
        }
        // A cheap MAY filter avoids traversing whole owners for unrelated
        // choices. It grants no proof; all endpoints and fanout are checked by
        // the same completion-scope verifier and guarded-choice witness below.
        source_choice_lookup_work(self.decisions.len(), path.len(), remaining)?;
        let decision = self
            .decisions
            .get(path)
            .ok_or("Unknown deferred input-checked choice")?;
        let multiway = decision.entries.len() >= 3 && decision.exit.is_none();
        if multiway && !allow_runtime_boundary {
            return Ok(DeferredChoiceProof::RequiresRuntimeBoundary);
        }
        if !multiway && decision.entries.len() != 2 {
            return Ok(DeferredChoiceProof::Unsupported);
        }
        let plain = decision
            .entries
            .first()
            .ok_or("Missing deferred choice entry")?;
        let guarded = decision
            .entries
            .get(1)
            .ok_or("Missing deferred guarded choice entry")?;
        analysis_charge(remaining)?;
        let plain = self
            .states
            .get(*plain)
            .ok_or("Dangling deferred plain choice entry")?;
        analysis_charge(remaining)?;
        let guarded = self
            .states
            .get(*guarded)
            .ok_or("Dangling deferred guarded choice entry")?;
        if !multiway
            && (decision.exit.is_some()
                || !matches!(plain.edges.as_slice(), [Edge::Call { .. }])
                || !matches!(
                    guarded.edges.as_slice(),
                    [Edge::Full { .. }] | [Edge::First { .. }]
                ))
        {
            return Ok(DeferredChoiceProof::Unsupported);
        }
        source_choice_lookup_work(self.recursive_decisions.len(), path.len(), remaining)?;
        if self.recursive_decisions.contains(path) && !allow_runtime_boundary {
            return Ok(DeferredChoiceProof::RequiresRuntimeBoundary);
        }
        let base = path
            .strip_suffix("/choice")
            .ok_or("Missing deferred choice suffix")?;
        let Some((owner, rule, expression)) =
            super::super::nullable_repetition::prefix_source_occurrence_with_work(
                grammar, base, remaining,
            )?
        else {
            return Ok(DeferredChoiceProof::Unsupported);
        };
        analysis_charge(remaining)?;
        if expression.cardinality != '1'
            || expression.first_set_predicated
            || !matches!(&expression.kind, super::super::Kind::Alternative(items) if items.len() == decision.entries.len())
        {
            return Ok(DeferredChoiceProof::Unsupported);
        }
        source_choice_lookup_work(grammar.declaration_sources.len(), owner.len(), remaining)?;
        let source = grammar
            .declaration_sources
            .get(owner)
            .ok_or("Deferred choice requires original owner source")?;
        for expression in [&rule.body, expression] {
            analysis_charge(remaining)?;
            let range = expression
                .original_range
                .as_ref()
                .ok_or("Deferred choice lacks original source interval")?;
            if source.start >= source.end
                || range.start >= range.end
                || range.start < source.start
                || range.end > source.end
            {
                return Err("Deferred choice source interval differs from its owner".into());
            }
        }
        // Same source-scoped hidden policy required by runtime completion
        // admission. An override remains on the existing conservative route.
        let hidden = grammar.hidden.as_deref().unwrap_or(&[]);
        if let Some(actual) = rule.hidden.as_deref() {
            analysis_charge(remaining)?;
            for (left, right) in actual.iter().zip(hidden) {
                for _ in 0..(1 + left.len().max(right.len()).div_ceil(64)) {
                    analysis_charge(remaining)?;
                }
            }
            if actual != hidden {
                return Ok(DeferredChoiceProof::Unsupported);
            }
        }
        source_choice_lookup_work(self.rules.len(), owner.len(), remaining)?;
        let &(start, stop) = self
            .rules
            .get(owner)
            .ok_or("Deferred choice has no actual prediction owner")?;
        let (scope, reached) = self.verify_completion_scope_with_reach(
            start,
            stop,
            remaining,
            CompletionVerification::InputCheckedCompletion,
            None,
        )?;
        if !(if multiway {
            self.input_checked_multiway_choice(path, decision, &reached, remaining)?
        } else {
            self.input_checked_asymmetric_guarded_choice(path, decision, &reached, remaining)?
        }) {
            return Ok(DeferredChoiceProof::Unsupported);
        }
        for bound in scope.decisions.values() {
            for _ in 0..(1 + bound.path.len().max(path.len()).div_ceil(64)) {
                analysis_charge(remaining)?;
            }
            if bound.path == path {
                analysis_charge(remaining)?;
                if !std::ptr::eq(bound.decision, decision) {
                    return Err("Deferred choice differs from exact completion binding".into());
                }
                return Ok(DeferredChoiceProof::Qualified);
            }
        }
        Err("Deferred choice lacks an exact owner completion binding".into())
    }

    pub(in crate::grammar) fn verify_required_object_call_with_nullable_full_source(
        &self,
        grammar: &super::Grammar,
        owner: &str,
        path: &str,
        callee: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        self.verify_required_object_call_with_source_companion(
            grammar, owner, path, callee, remaining, None,
        )
    }

    pub(in crate::grammar) fn verify_required_object_call_with_source_companion(
        &self,
        grammar: &super::Grammar,
        owner: &str,
        path: &str,
        callee: &str,
        remaining: &mut usize,
        companion: Option<&mut super::RuntimeGuardedAdmission>,
    ) -> Result<(), String> {
        let Some((proof, repeat_path)) = grammar
            .qualified_required_nullable_full_call_with_work(owner, path, callee, remaining)?
        else {
            return if let Some(companion) = companion {
                companion.verify_required_input_checked_call(
                    grammar, self, owner, path, callee, remaining,
                )
            } else if grammar.profile == super::super::Profile::NativeV82
                && !self.requires_runtime_capability()
            {
                let (start, end) = self.required_object_call_binding(path, callee, remaining)?;
                self.verify_completion_scope_with_verification(
                    start,
                    end,
                    remaining,
                    CompletionVerification::GuardedKeywordAlternatives,
                )?;
                Ok(())
            } else {
                self.verify_required_object_call(path, callee, remaining)
            };
        };
        // Shared ordinary binding checks the actual mandatory Call occurrence,
        // callee, real return and exact stop before the stronger proof is used.
        let (start, end) = self.required_object_call_binding(path, callee, remaining)?;
        let (full_start, full_stop) =
            self.nullable_full_operand(&repeat_path, callee, remaining)?;
        analysis_charge(remaining)?;
        if start != full_start || end != full_stop {
            return Err(
                "Required nullable Call differs from its productive whole-Full boundary".into(),
            );
        }
        analysis_charge(remaining)?;
        let optional_path = format!("rule/{callee}/s1/repeat");
        let local = self.nullable_keyword_local_decision(
            &optional_path,
            callee,
            proof.keyword(),
            remaining,
        )?;
        self.verify_completion_scope_with_local_decision(
            start,
            end,
            remaining,
            CompletionVerification::GuardOverapproximation,
            Some(local),
        )?;
        Ok(())
    }

    pub(super) fn verify_nullable_keyword_optional_binding(
        &self,
        path: &str,
        owner: &str,
        keyword: &str,
        remaining: &mut usize,
    ) -> Result<(), String> {
        self.nullable_keyword_optional_binding(path, owner, keyword, remaining)?;
        Ok(())
    }

    /// Exact-rule local decision capability. The new checked profile source
    /// qualifies this action+optional-keyword rule; other callers of that rule
    /// intentionally receive this local greedy choice too. No caller suffix is read.
    pub fn predict_rule_bounded_keyword_optional_with_replay_input(
        &self,
        path: &str,
        owner: &str,
        keyword: &str,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        verification: CompletionVerification,
    ) -> Result<Option<usize>, String> {
        let mut analysis = super::super::GrammarAnalysisWorkBudget::default().units();
        let work = self.predicate_proof_work(
            remaining,
            &mut analysis,
            "Bounded nullable keyword optional requires a finite shared work budget",
        )?;
        let (decision, _, stop) =
            self.nullable_keyword_optional_binding(path, owner, keyword, work)?;
        match self.run_prediction_at_depth_with_completion_verification(
            PredictionGoal::Decision {
                decision,
                recursive_first: self.recursive_decisions.contains(path),
                boundary: Some(DecisionBoundary {
                    live: false,
                    stop,
                    returns: &[],
                }),
                scoped_predicate: None,
            },
            input,
            remaining,
            0,
            verification,
        )? {
            PredictionOutcome::Selected(selected) => Ok(selected),
            PredictionOutcome::Completed(_) | PredictionOutcome::InitialPrepared(_) => {
                Err("Bounded keyword optional returned completion".into())
            }
        }
    }

    /// Explicit low-level capability; a checked language host must additionally
    /// qualify its canonical authored nullable whole-Full source occurrence.
    /// Uses no second recognizer, model action, token tape or new allowance.
    pub fn predict_productive_nullable_full_repeat_with_replay_input(
        &self,
        path: &str,
        callee: &str,
        keyword: &str,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        verification: CompletionVerification,
    ) -> Result<Option<usize>, String> {
        let mut analysis = super::super::GrammarAnalysisWorkBudget::default().units();
        let work = self.predicate_proof_work(
            remaining,
            &mut analysis,
            "Productive nullable repeat requires a finite shared work budget",
        )?;
        let (start, stop) = self.nullable_full_operand(path, callee, work)?;
        analysis_charge(work)?;
        let optional_path = format!("rule/{callee}/s1/repeat");
        let local = self.nullable_keyword_local_decision(&optional_path, callee, keyword, work)?;
        let scope = self.verify_completion_scope_with_local_decision(
            start,
            stop,
            work,
            verification,
            Some(local),
        )?;
        let checkpoint = input.checkpoint()?;
        // Reserve cleanup before any speculative input change; never refund it.
        charge(remaining)?;
        let result = (|| {
            charge(remaining)?;
            self.run_prediction_at_depth_with_local_decision(
                PredictionGoal::Completion {
                    start,
                    stop,
                    scope: &scope,
                    productivity: CompletionProductivity::MustConsumeSourceToken,
                },
                input,
                remaining,
                0,
                verification,
                Some(local),
            )
        })();
        let restored = input.rewind(checkpoint);
        if let Err(error) = restored {
            return Err(match result {
                Err(original) => format!("{original}; productive repeat rewind failed: {error}"),
                Ok(_) => error,
            });
        }
        match result? {
            PredictionOutcome::Completed(true) => Ok(Some(0)),
            PredictionOutcome::Completed(false) => Ok(None),
            PredictionOutcome::InitialPrepared(_) => {
                Err("Unexpected initial preparation outcome for productive completion".into())
            }
            PredictionOutcome::Selected(_) => {
                Err("Productive completion returned a decision".into())
            }
        }
    }
}

fn source_choice_lookup_work(
    count: usize,
    key_bytes: usize,
    remaining: &mut usize,
) -> Result<(), String> {
    let levels = usize::BITS as usize - count.max(1).leading_zeros() as usize;
    let work = levels
        .checked_mul(2)
        .and_then(|n| n.checked_mul(1 + key_bytes.div_ceil(64)))
        .and_then(|n| n.checked_add(1))
        .ok_or("Deferred source-choice lookup work overflow")?;
    for _ in 0..work {
        analysis_charge(remaining)?;
    }
    Ok(())
}
