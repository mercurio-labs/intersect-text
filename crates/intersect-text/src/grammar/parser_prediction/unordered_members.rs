use super::quantified_follow::{Frontier, Positions};
use super::{
    AnalysisConfiguration, Edge, ParserPrediction, PredictionInput, PredictionSymbol,
    analysis_charge, charge, runtime_work_read,
};
use crate::grammar::{Grammar, Kind, unordered};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

// Pinned Xtext decision layout, used when binding recovery behavior.
const MIN_TABLE_STATES: usize = 10;

type MemberPrefixes<'a> = BTreeMap<&'a str, MemberPrefix>;
type MemberRoots<'a> = BTreeMap<&'a str, usize>;
struct OptionalOperand {
    body: usize,
    plan: OptionalOperandPlan,
    repeats: bool,
}

enum OptionalOperandPlan {
    Tokens(Vec<MemberFrontier>),
    Completion {
        stop: usize,
        opening: OptionalOpening,
    },
}

enum OptionalOpening {
    FirstTokens(BTreeSet<PredictionSymbol>),
    Choice(Vec<CompletionFrontier>),
    OverlappingChoice {
        frontiers: Vec<CompletionFrontier>,
        ordered_probe: bool,
    },
}

enum OptionalMatch {
    Absent,
    Incomplete,
    Complete,
}
#[derive(Default)]
struct ContinuationFrontier {
    edges: BTreeMap<PredictionSymbol, ContinuationTarget>,
    distinguishes_both_outcomes: bool,
}

struct ContinuationMember<'a> {
    name: &'a str,
    openings: BTreeSet<PredictionSymbol>,
    distinct_opening: bool,
}

enum ContinuationTarget {
    Pending(usize),
    Member,
    MemberAtEnd,
}

enum CompletionTarget {
    Pending(usize),
    Members(BTreeSet<usize>),
}

type CompletionFrontier = BTreeMap<PredictionSymbol, CompletionTarget>;
type CompletionPositions = BTreeMap<CompletionRoute, Positions>;
enum CompletionContinuation<'a> {
    Unordered(&'a Frontier),
    Optional {
        follow: &'a Frontier,
        member_end: usize,
        lookahead: Option<u32>,
    },
    Disjoint,
}
#[derive(Default)]
struct ExitFrontier {
    transitions: BTreeMap<PredictionSymbol, Option<usize>>,
    accepts_at_cutoff: bool,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct CompletionRoute {
    member: usize,
    stop: Option<usize>,
}

#[derive(Default)]
struct MemberFrontier {
    completed: BTreeSet<usize>,
    transitions: BTreeMap<PredictionSymbol, usize>,
    nullable_first: BTreeMap<usize, BTreeSet<PredictionSymbol>>,
    consuming_first: BTreeMap<PredictionSymbol, usize>,
    sole_linear_member: bool,
}

fn selection_path(state: usize) -> String {
    format!("@unordered-prefix/{state}")
}

fn checked_member_selection_path(state: usize) -> String {
    format!("@unordered-check-selection/{state}/recovery")
}

fn checked_exit_openings_path(group: &str) -> String {
    format!("@unordered-exit-openings/{group}/recovery")
}

fn member_operands_path(state: usize) -> String {
    format!("@unordered-operands/{state}/recovery")
}

fn mixed_backtracking_openings(key: impl std::fmt::Display) -> String {
    format!("@unordered-mixed-backtracking-openings/{key}")
}

fn mixed_backtracking_exit(key: impl std::fmt::Display) -> String {
    format!("@unordered-mixed-backtracking-exit/{key}")
}

fn mixed_backtracking_operands(state: usize) -> String {
    format!("@unordered-mixed-backtracking-operands/{state}/recovery")
}

fn mixed_empty_operand(state: usize) -> String {
    format!("@unordered-mixed-empty-operand/{state}/recovery")
}

fn mixed_optional_operands(state: usize) -> String {
    format!("@unordered-mixed-optional-operands/{state}")
}

fn mixed_optional_body(state: usize) -> String {
    format!("@unordered-mixed-optional-body/{state}")
}

fn mixed_optional_completion(state: usize) -> String {
    format!("@unordered-mixed-optional-call/{state}/recovery")
}

fn mixed_ordered_optional_choice(state: usize) -> String {
    format!("@unordered-mixed-ordered-choice/{state}/recovery")
}

fn mixed_ordered_optional_probe(state: usize) -> String {
    format!("@unordered-mixed-ordered-probe/{state}/recovery")
}

fn member_continuations_path(state: usize) -> String {
    format!("@unordered-member-continuations/{state}/recovery")
}

fn competing_members_path(state: usize) -> String {
    format!("@unordered-competing/{state}/recovery")
}

struct MemberTokens {
    tokens: Vec<PredictionSymbol>,
    can_end: bool,
}

struct MemberPrefix {
    tokens: Vec<PredictionSymbol>,
    extensions: BTreeSet<PredictionSymbol>,
}

fn completion_decision_states(
    frontiers: &[CompletionFrontier],
    prefix_length: usize,
    limit: usize,
    remaining: &mut usize,
) -> Result<usize, String> {
    let mut states = prefix_length.min(limit);
    let mut seen_outcomes = BTreeSet::new();
    let mut seen = BTreeSet::from([0]);
    let mut pending = VecDeque::from([(0, prefix_length)]);
    while let Some((index, depth)) = pending.pop_front() {
        if depth >= limit {
            continue;
        }
        let mut outcomes = BTreeSet::new();
        for target in frontiers[index].values() {
            analysis_charge(remaining)?;
            match target {
                CompletionTarget::Pending(next) if seen.insert(*next) => {
                    states += 1;
                    pending.push_back((*next, depth + 1));
                }
                CompletionTarget::Members(members) => {
                    for member in members {
                        analysis_charge(remaining)?;
                        outcomes.insert(*member);
                    }
                }
                CompletionTarget::Pending(_) => {}
            }
        }
        // Commitment reached through another lookahead state contributes
        // another outcome before those choices are consolidated.
        states += outcomes.intersection(&seen_outcomes).count();
        seen_outcomes.extend(outcomes);
    }
    Ok(states)
}

fn member_starts_with_predicate(mut body: &super::Expr) -> bool {
    loop {
        if body.first_set_predicated || matches!(body.kind, Kind::SyntacticPredicate(_)) {
            return true;
        }
        let Kind::Sequence(items) = &body.kind else {
            return false;
        };
        let Some(first) = items.first() else {
            return false;
        };
        body = first;
    }
}

fn selection_prefixes<'a>(
    members: &BTreeMap<&'a str, MemberTokens>,
    remaining: &mut usize,
) -> Result<Option<MemberPrefixes<'a>>, String> {
    let mut prefixes = BTreeMap::new();
    for (&name, member) in members {
        let mut width = 1;
        let mut extensions = BTreeSet::new();
        let mut tied_completion = false;
        for (&other, candidate) in members {
            if name == other {
                continue;
            }
            let mut shared = 0;
            for (left, right) in member.tokens.iter().zip(&candidate.tokens) {
                analysis_charge(remaining)?;
                if left != right {
                    break;
                }
                shared += 1;
            }
            // A variable suffix is outside the selection only if the known
            // tokens distinguish it from every other member first.
            if (!member.can_end && shared == member.tokens.len())
                || (!candidate.can_end && shared == candidate.tokens.len())
            {
                return Ok(None);
            }
            if shared == member.tokens.len() {
                // Equal or shorter members are eligible after the full word.
                // A longer competing prefix can still extend this match.
                width = member.tokens.len();
                if let Some(next) = candidate.tokens.get(shared) {
                    extensions.insert(next.clone());
                } else {
                    tied_completion = true;
                }
            } else {
                width = width.max(shared + 1);
            }
        }
        if tied_completion {
            // The shared complete word can select an eligible member in
            // declaration order, including when the input ends there.
            extensions.clear();
        }
        prefixes.insert(
            name,
            MemberPrefix {
                tokens: member.tokens[..width].to_vec(),
                extensions,
            },
        );
    }
    Ok(Some(prefixes))
}

impl ParserPrediction {
    pub(super) fn bind_compact_unordered_continuations(
        &mut self,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        for (name, rule) in &grammar.rules {
            if !unordered::compact_rule(name)
                || unordered::compact_uses_branching(name)
                || name.ends_with("-required")
            {
                continue;
            }
            let Kind::Alternative(members) = &rule.body.kind else {
                return Err("Invalid compact unordered group".into());
            };
            let mut openings = Vec::new();
            let mut prefixes = Vec::new();
            let shared_states_needed = MIN_TABLE_STATES.saturating_sub(members.len() + 2);
            for member in members {
                analysis_charge(remaining)?;
                let Kind::Call(member) = &member.kind else {
                    return Err("Invalid compact unordered group member".into());
                };
                let (prefix, work) =
                    unordered::compact_member_prefix(grammar, name, &grammar.rules[member].body)
                        .ok_or("Missing compact unordered member opening")?;
                *remaining = remaining
                    .checked_sub(work)
                    .ok_or("Grammar prediction budget exceeded")?;
                openings.push(ContinuationMember {
                    name: member,
                    openings: BTreeSet::from([prefix[0].clone()]),
                    distinct_opening: prefix.len() == 1,
                });
                prefixes.push(prefix);
            }
            let required = format!("{name}-required");
            // Compact lowering already proved distinct mandatory prefixes.
            // Count the member outcomes and one chain of unresolved prefixes.
            if grammar.parser_lookahead.is_none()
                && (shared_states_needed == 0
                    || has_shared_prefix(&prefixes, shared_states_needed, remaining)?)
            {
                if let Some(words) = self
                    .complete_member_words(openings.iter().map(|member| member.name), remaining)?
                {
                    self.bind_linear_checked_exit(
                        grammar,
                        (name, &required),
                        &words,
                        true,
                        remaining,
                    )?;
                } else {
                    self.bind_linear_checked_exit(
                        grammar,
                        (name, &required),
                        &prefixes,
                        false,
                        remaining,
                    )?;
                }
                self.bind_unordered_exit_check(name);
                if self.rules.contains_key(&required) {
                    self.bind_unordered_exit_check(&required);
                }
            }
            self.bind_unordered_group_continuations(
                entry_end,
                (name, &required),
                &openings,
                remaining,
            )?;
            self.bind_compact_used_suffix_check(
                name,
                openings.iter().map(|member| member.name),
                None,
                remaining,
            )?;
            if unordered::compact_uses_prefix(name)
                || self.compact_unordered_checks_used_suffix(name)
            {
                let mut competing = BTreeSet::new();
                for member in openings {
                    self.collect_unordered_competing_openings(
                        member.name,
                        &mut competing,
                        remaining,
                    )?;
                }
                if !competing.is_empty() {
                    self.first_guards.insert(
                        format!("@unordered-compact-suffix/{name}"),
                        competing.clone(),
                    );
                    if self.rules.contains_key(&required) {
                        self.first_guards
                            .insert(format!("@unordered-compact-suffix/{required}"), competing);
                    }
                }
            }
        }
        Ok(())
    }

    fn bind_unordered_group_continuations(
        &mut self,
        entry_end: (usize, usize),
        (name, required): (&str, &str),
        members: &[ContinuationMember<'_>],
        remaining: &mut usize,
    ) -> Result<(), String> {
        if members.is_empty() {
            return Ok(());
        }
        let (start, stop) = self.rules[name];
        let (continuations, exit_positions) =
            self.unordered_exit_frontier((name, required), entry_end, remaining)?;
        let mut completion = None;
        'members: for member in members {
            if !member
                .openings
                .iter()
                .any(|token| continuations.contains_key(token))
            {
                continue;
            }
            if completion.is_none() {
                completion = Some(self.unordered_completion_tokens(
                    (start, stop),
                    entry_end,
                    (&continuations, &exit_positions),
                    remaining,
                )?);
            }
            let completion = completion
                .as_ref()
                .ok_or("Missing unordered completion tokens")?;
            let (start, stop) = self.rules[member.name];
            let (member_tokens, _) = self.prefix_frontier(
                [(start, Vec::new())],
                entry_end,
                Some(stop),
                false,
                remaining,
            )?;
            let mut graph = vec![ContinuationFrontier::default()];
            for opening in &member.openings {
                analysis_charge(remaining)?;
                let Some(suffix) = continuations.get(opening) else {
                    graph[0]
                        .edges
                        .insert(opening.clone(), ContinuationTarget::Member);
                    continue;
                };
                let Some(body) = member_tokens.get(opening) else {
                    continue 'members;
                };
                let allowance = (*remaining).min(8_000);
                let mut work = allowance;
                let frontiers = self.unordered_continuation_frontiers(
                    (body.clone(), suffix.clone()),
                    stop,
                    entry_end,
                    completion,
                    member.distinct_opening,
                    &mut work,
                );
                *remaining -= allowance - work;
                let frontiers = match frontiers {
                    Err(error) if work == 0 || error == "Parser recovery call depth exceeded" => {
                        continue 'members;
                    }
                    other => other?,
                };
                // A member root must cover every opening that competes with
                // the suffix before it can replace the general decision.
                let Some(frontiers) = frontiers else {
                    continue 'members;
                };
                let offset = graph.len();
                graph[0]
                    .edges
                    .insert(opening.clone(), ContinuationTarget::Pending(offset));
                for mut frontier in frontiers {
                    for target in frontier.edges.values_mut() {
                        analysis_charge(remaining)?;
                        if let ContinuationTarget::Pending(next) = target {
                            *next += offset;
                        }
                    }
                    graph.push(frontier);
                }
            }
            self.bind_unordered_continuation(member.name, graph, remaining)?;
        }
        Ok(())
    }

    fn unordered_exit_frontier(
        &self,
        (name, required): (&str, &str),
        entry_end: (usize, usize),
        remaining: &mut usize,
    ) -> Result<(Frontier, Positions), String> {
        self.prefix_frontier(
            self.unordered_exit_positions(name, required),
            entry_end,
            None,
            false,
            remaining,
        )
    }

    fn unordered_exit_positions(&self, name: &str, required: &str) -> Positions {
        let mut exits = Positions::from([(self.rules[name].1, Vec::new())]);
        if let Some(&(_, stop)) = self.rules.get(required) {
            exits.insert((stop, Vec::new()));
        }
        exits
    }

    fn unordered_completion_tokens(
        &self,
        (start, stop): (usize, usize),
        entry_end: (usize, usize),
        (continuations, exit_positions): (&Frontier, &Positions),
        remaining: &mut usize,
    ) -> Result<Frontier, String> {
        let (mut tokens, _) = self.prefix_frontier(
            [(start, Vec::new())],
            entry_end,
            Some(stop),
            false,
            remaining,
        )?;
        for (symbol, positions) in continuations {
            analysis_charge(remaining)?;
            tokens
                .entry(symbol.clone())
                .or_default()
                .extend(positions.iter().cloned());
        }
        for (state, returns) in exit_positions {
            analysis_charge(remaining)?;
            if returns.is_empty() && self.states[*state].follow.contains(&entry_end.1) {
                tokens.entry(PredictionSymbol::End).or_default();
                break;
            }
        }
        Ok(tokens)
    }

    fn unordered_continuation_frontiers(
        &self,
        root: (Positions, Positions),
        stop: usize,
        entry_end: (usize, usize),
        completion: &Frontier,
        distinct_opening: bool,
        remaining: &mut usize,
    ) -> Result<Option<Vec<ContinuationFrontier>>, String> {
        let mut known = BTreeMap::from([(root.clone(), 0)]);
        let mut pending = VecDeque::from([(0, root)]);
        let mut frontiers = vec![ContinuationFrontier::default()];
        let mut distinguishes = false;
        while let Some((index, (body, suffix))) = pending.pop_front() {
            analysis_charge(remaining)?;
            let (mut body_tokens, seen) =
                self.prefix_frontier(body, entry_end, Some(stop), false, remaining)?;
            let completes_member = seen.contains(&(stop, Vec::new()));
            if !self.prefix_predicates_covered(seen, stop, remaining)? {
                return Ok(None);
            }
            let (suffix_tokens, _) =
                self.prefix_frontier(suffix, entry_end, None, false, remaining)?;
            if completes_member {
                // A member can finish before the competing suffix. Tokens
                // that start the next member or exit the loop can prove entry.
                for (symbol, positions) in completion {
                    analysis_charge(remaining)?;
                    body_tokens
                        .entry(symbol.clone())
                        .or_default()
                        .extend(positions.iter().cloned());
                }
            }
            let mut suffix_only = false;
            for symbol in suffix_tokens.keys() {
                analysis_charge(remaining)?;
                if !body_tokens.contains_key(symbol) {
                    suffix_only = true;
                    break;
                }
            }
            let mut member_only = false;
            for (symbol, body) in body_tokens {
                analysis_charge(remaining)?;
                let next = if let Some(suffix) = suffix_tokens.get(&symbol) {
                    if symbol == PredictionSymbol::End {
                        if !completes_member || !distinct_opening {
                            return Ok(None);
                        }
                        // Both paths finish on the input boundary. Prefer
                        // the member and check its eligibility after selection.
                        distinguishes = true;
                        frontiers[index]
                            .edges
                            .insert(symbol, ContinuationTarget::MemberAtEnd);
                        continue;
                    }
                    let pair = (body, suffix.clone());
                    let next = if let Some(&next) = known.get(&pair) {
                        next
                    } else {
                        let next = frontiers.len();
                        known.insert(pair.clone(), next);
                        pending.push_back((next, pair));
                        frontiers.push(ContinuationFrontier::default());
                        next
                    };
                    ContinuationTarget::Pending(next)
                } else {
                    // The remaining member body runs after commitment.
                    distinguishes = true;
                    member_only = true;
                    ContinuationTarget::Member
                };
                frontiers[index].edges.insert(symbol, next);
            }
            frontiers[index].distinguishes_both_outcomes = member_only && suffix_only;
        }
        Ok(distinguishes.then_some(frontiers))
    }

    fn bind_unordered_continuation(
        &mut self,
        member: &str,
        frontiers: Vec<ContinuationFrontier>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let root = self.state()?;
        let accepted = self.state()?;
        self.states[accepted].accepting = true;
        let mut end_tie = None;
        let nodes = std::iter::once(Ok(root))
            .chain((1..frontiers.len()).map(|_| self.state()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut splits = Vec::new();
        for (node, frontier) in nodes.iter().zip(frontiers) {
            if frontier.distinguishes_both_outcomes {
                splits.push(*node);
            }
            for (symbol, next) in frontier.edges {
                analysis_charge(remaining)?;
                let target = match next {
                    ContinuationTarget::Pending(next) => nodes[next],
                    ContinuationTarget::Member => accepted,
                    ContinuationTarget::MemberAtEnd => {
                        if let Some(target) = end_tie {
                            target
                        } else {
                            let target = self.state()?;
                            self.states[target].accepting = true;
                            end_tie = Some(target);
                            target
                        }
                    }
                };
                self.states[*node].edges.push(Edge::Token(symbol, target));
            }
        }
        if !splits.is_empty() {
            self.decisions.insert(
                format!("@unordered-continuation-splits/{root}/recovery"),
                super::Decision {
                    entries: splits,
                    exit: None,
                },
            );
        }
        self.decisions.insert(
            format!("@unordered-continuation/{member}"),
            super::Decision {
                // The optional second state marks an entry that deferred
                // its membership check until the end-of-input tie resolved.
                entries: std::iter::once(root).chain(end_tie).collect(),
                exit: None,
            },
        );
        Ok(())
    }

    pub(crate) fn unordered_member_continuation(
        &self,
        member: &str,
    ) -> Option<(usize, Option<usize>)> {
        let entries = &self
            .decisions
            .get(&format!("@unordered-continuation/{member}"))?
            .entries;
        Some((*entries.first()?, entries.get(1).copied()))
    }

    pub(crate) fn select_unordered_continuation<E>(
        &self,
        mut node: usize,
        mut tokens_left: Option<u32>,
        mut read: impl FnMut(usize) -> Result<PredictionSymbol, E>,
    ) -> Result<Option<usize>, E> {
        while let Some(state) = self.states.get(node) {
            if state.accepting {
                return Ok(Some(node));
            }
            if state.edges.is_empty() || tokens_left == Some(0) {
                return Ok(None);
            }
            let symbol = read(state.edges.len())?;
            if let Some(tokens) = &mut tokens_left {
                *tokens -= 1;
            }
            let target = state.edges.iter().find_map(|edge| match edge {
                Edge::Token(expected, next) if *expected == symbol => Some(*next),
                _ => None,
            });
            let Some(next) = target else {
                return Ok(None);
            };
            node = next;
        }
        Ok(None)
    }

    pub(super) fn bind_unordered_member_selection(
        &mut self,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for (name, rule) in &grammar.rules {
            if let Some(group) = unordered::member_group(name) {
                groups.entry(group).or_default().push(name);
            }
            let body = &rule.body;
            if unordered::member_rule(name)
                && matches!(body.cardinality, '+' | '*')
                && let Some(path) = &body.prediction_path
                && let Some(openings) = self.unordered_member_openings(grammar, name, remaining)?
            {
                self.first_guards
                    .insert(format!("@unordered-repeat/{path}"), openings);
            }
        }
        if groups.is_empty() {
            return Ok(());
        }
        let group_entries: BTreeMap<_, _> = unordered::initial_states(grammar.rules.keys())
            .into_iter()
            .filter_map(|name| Some((unordered::state_group(name)?, name)))
            .collect();
        let mut groups_with_roots = BTreeMap::new();
        let mut groups_with_suffix_checks = BTreeMap::new();
        let mut groups_with_exit_checks = BTreeSet::new();
        let mut linear_roots = BTreeMap::new();
        for (group, members) in groups {
            if members.len() < 2 {
                continue;
            }
            if grammar.profile == crate::grammar::Profile::NativeV82
                && let Some(&entry) = group_entries.get(group)
                && unordered::required_state(entry, &grammar.rules[entry].body)
                && members
                    .iter()
                    .any(|name| self.has_committed_nullable_member(name))
            {
                let allowance = (*remaining).min(8_000);
                let mut work = allowance;
                let proof = self.branching_member_frontiers(&members, &mut work, true);
                *remaining -= allowance - work;
                match proof {
                    Ok(Some((frontiers, _))) => {
                        self.bind_mixed_nullable_exit(
                            grammar,
                            (group, entry, &format!("{group}.required")),
                            &frontiers[0],
                            &members,
                            remaining,
                        )?;
                        if self
                            .first_guards
                            .contains_key(&mixed_backtracking_openings(group))
                        {
                            let roots =
                                self.bind_member_frontiers(&members, &frontiers, remaining)?;
                            self.bind_nullable_member_openings(
                                &frontiers[0],
                                &members
                                    .iter()
                                    .map(|name| roots[name.as_str()])
                                    .collect::<Vec<_>>(),
                            );
                            groups_with_roots.insert(group, roots);
                            continue;
                        }
                    }
                    Ok(None) => {}
                    Err(error) if work == 0 || error == "Parser prediction call depth exceeded" => {
                    }
                    Err(error) => return Err(error),
                }
            }
            let mut words = BTreeMap::new();
            for member in &members {
                if let Some(tokens) = self.leading_member_tokens(member, remaining)? {
                    words.insert(member.as_str(), tokens);
                }
            }
            let mut complete_words = BTreeSet::new();
            let equivalent = words
                .values()
                .filter(|member| member.can_end)
                .any(|member| !complete_words.insert(&member.tokens));
            let mut starts = BTreeSet::new();
            if !equivalent
                && !grammar.parser_lookahead.is_some_and(|limit| limit > 0)
                && words.len() == members.len()
                && !words
                    .values()
                    .any(|member| !starts.insert(&member.tokens[0]))
            {
                continue;
            }
            let continuation_entry = group_entries
                .get(group)
                .copied()
                .filter(|_| grammar.profile == crate::grammar::Profile::NativeV82);
            let complete = equivalent || words.values().all(|member| member.can_end);
            let linear =
                if words.len() == members.len() && (complete || continuation_entry.is_some()) {
                    selection_prefixes(&words, remaining)?.filter(|selection| {
                        complete
                            || selection
                                .values()
                                .any(|prefix| !prefix.extensions.is_empty())
                    })
                } else {
                    None
                };
            let mut completion_states = 0;
            let mut continuations_bound = false;
            let mut equivalent_completion = equivalent;
            let roots = match linear {
                Some(selection) => {
                    if let Some(entry) = continuation_entry
                        && complete
                        && !equivalent
                        && selection
                            .values()
                            .all(|prefix| prefix.extensions.is_empty())
                        && self.bind_linear_subset_checked_exit(
                            grammar,
                            (group, entry),
                            &selection,
                            &words,
                            remaining,
                        )?
                    {
                        groups_with_exit_checks.insert(group);
                    }
                    let mut roots = BTreeMap::new();
                    let mut follow = None;
                    let mut exit_openings = BTreeSet::new();
                    let mut overlaps = Vec::new();
                    for (&member, MemberPrefix { tokens, extensions }) in &selection {
                        let following = if let Some(entry) = continuation_entry
                            && !extensions.is_empty()
                        {
                            if follow.is_none() {
                                let entry_end = self.entry_end_of_input(&grammar.entry)?;
                                let required = format!("{group}.required");
                                let (tokens, _) = self.unordered_exit_frontier(
                                    (entry, &required),
                                    entry_end,
                                    remaining,
                                )?;
                                exit_openings.extend(tokens.into_keys());
                                let mut following = exit_openings.clone();
                                for word in words.values() {
                                    analysis_charge(remaining)?;
                                    following.insert(word.tokens[0].clone());
                                }
                                follow = Some(following);
                            }
                            // A single following token can distinguish these paths.
                            let following = follow
                                .as_ref()
                                .filter(|tokens| tokens.is_disjoint(extensions));
                            if following.is_none() {
                                overlaps.push(member);
                            }
                            following
                        } else {
                            None
                        };
                        let root = if let Some(following) = following {
                            // A complete member that prefixes a longer one
                            // needs a token that can follow the short body.
                            self.bind_linear_member_prefix(tokens, Some(following), remaining)?
                        } else if let Some(&root) = linear_roots.get(tokens) {
                            root
                        } else {
                            let root = self.bind_linear_member_prefix(tokens, None, remaining)?;
                            linear_roots.insert(tokens.clone(), root);
                            root
                        };
                        roots.insert(member, root);
                    }
                    if let Some(entry) = continuation_entry
                        && !overlaps.is_empty()
                    {
                        let entry_end = self.entry_end_of_input(&grammar.entry)?;
                        let required = format!("{group}.required");
                        overlaps.sort_unstable_by_key(|member| selection[member].tokens.len());
                        let mut bound = BTreeSet::new();
                        let mut default_completion = false;
                        let mut default_states = None;
                        let one_shared_member_opening = grammar.parser_lookahead.is_none()
                            && overlaps.len() == 1
                            && words
                                .values()
                                .map(|word| &word.tokens[0])
                                .collect::<BTreeSet<_>>()
                                .len()
                                + 1
                                == words.len();
                        for member in overlaps {
                            if bound.contains(member) {
                                continue;
                            }
                            let prefix = &selection[member].tokens;
                            let mut family = vec![member];
                            for (&name, word) in &words {
                                analysis_charge(remaining)?;
                                if word.tokens.len() > prefix.len()
                                    && word.tokens.starts_with(prefix)
                                {
                                    family.push(name);
                                }
                            }
                            if family.len() < 2 {
                                continue;
                            }
                            let allowance = (*remaining).min(8_000);
                            let mut work = allowance;
                            let proof = self.unordered_completion_overlap(
                                (entry, &required),
                                entry_end,
                                (prefix, &family),
                                &words,
                                &mut work,
                            );
                            *remaining -= allowance - work;
                            let frontiers = match proof {
                                Err(error)
                                    if work == 0
                                        || error == "Parser recovery call depth exceeded" =>
                                {
                                    continue;
                                }
                                other => other?,
                            };
                            if let Some(frontiers) = frontiers {
                                // The completion family adds separate
                                // decision states when it opens on a different
                                // token from the caller's suffix.
                                if !exit_openings.contains(&prefix[0]) {
                                    if let Some(limit) = grammar.parser_lookahead {
                                        completion_states =
                                            completion_states.max(completion_decision_states(
                                                &frontiers,
                                                prefix.len(),
                                                limit as usize,
                                                remaining,
                                            )?);
                                    } else {
                                        default_completion = true;
                                        if one_shared_member_opening && family.len() == 2 {
                                            default_states = Some(completion_decision_states(
                                                &frontiers,
                                                prefix.len(),
                                                usize::MAX,
                                                remaining,
                                            )?);
                                        }
                                    }
                                }
                                for (index, name) in family.into_iter().enumerate() {
                                    let root = self.bind_completion_prefix(
                                        prefix,
                                        &frontiers,
                                        Some(index),
                                        remaining,
                                    )?;
                                    roots.insert(name, root);
                                    bound.insert(name);
                                }
                            }
                        }
                        if default_completion
                            && let Some(root) = self.bind_completion_caller_prefix(
                                grammar,
                                (group, entry),
                                &words,
                                remaining,
                            )?
                        {
                            self.bind_default_completion_exit(
                                (group, entry),
                                words.len(),
                                default_states,
                                root,
                            )?;
                        }
                    }
                    Some(roots)
                }
                None => {
                    let allowance = (*remaining).min(8_000);
                    let mut work = allowance;
                    let result = self.branching_member_frontiers(&members, &mut work, false);
                    *remaining -= allowance - work;
                    match result {
                        Ok(Some((frontiers, has_tie))) => {
                            equivalent_completion |= has_tie;
                            let mut separates = false;
                            // Even when the siblings distinguish themselves,
                            // the caller's suffix may still compete for entry.
                            if let Some(entry) = continuation_entry {
                                if !has_tie {
                                    self.bind_subset_unordered_continuations(
                                        grammar,
                                        (group, entry),
                                        members.iter().map(|member| member.as_str()),
                                        remaining,
                                    )?;
                                    continuations_bound = members.iter().any(|member| {
                                        self.unordered_member_continuation(member).is_some()
                                    });
                                }
                                // Equivalent members also need the table's
                                // exit check when their shared prefix repeats.
                                if (has_tie || separating_member_frontiers(&frontiers, remaining)?)
                                    && let Some(check_exit) = self.branching_unordered_exit_policy(
                                        grammar,
                                        (group, entry),
                                        &frontiers,
                                        members.len(),
                                        remaining,
                                    )?
                                {
                                    separates = true;
                                    if check_exit {
                                        groups_with_exit_checks.insert(group);
                                    }
                                }
                            }
                            if has_tie
                                || continuations_bound
                                || separates
                                || grammar.parser_lookahead.is_some_and(|limit| limit > 0)
                                || members.iter().any(|member| {
                                    self.entry_predicate(self.rules[*member].0).is_some()
                                })
                            {
                                Some(self.bind_member_frontiers(&members, &frontiers, remaining)?)
                            } else {
                                None
                            }
                        }
                        Err(error) if error == "Grammar prediction budget exceeded" => None,
                        Err(error) => return Err(error),
                        Ok(None) => None,
                    }
                }
            };
            if let Some(mut roots) = roots {
                if let Some(entry) = continuation_entry {
                    if !continuations_bound {
                        let consuming = roots
                            .iter()
                            .filter_map(|(&member, &root)| {
                                (!self.states[root].accepting).then_some(member)
                            })
                            .collect::<Vec<_>>();
                        self.bind_subset_unordered_continuations(
                            grammar,
                            (group, entry),
                            consuming,
                            remaining,
                        )?;
                    }
                    if let Some(lookahead) = grammar.parser_lookahead.filter(|limit| *limit > 1)
                        && (completion_states > 0
                            || !unordered::required_state(entry, &grammar.rules[entry].body))
                        && self.requires_used_suffix_check(
                            roots.keys().copied(),
                            Some(lookahead),
                            completion_states,
                            remaining,
                        )?
                    {
                        let first = self
                            .decisions
                            .get(&format!("rule/{entry}/choice"))
                            .and_then(|decision| decision.entries.first().copied())
                            .ok_or("Missing unordered entry decision")?;
                        let checks_completion = completion_states > 0;
                        groups_with_suffix_checks.insert(group, (first, checks_completion));
                        if checks_completion {
                            // The entry decision also needs to distinguish a
                            // viable caller exit from a rejected member prefix.
                            self.bind_completion_caller_prefix(
                                grammar,
                                (group, entry),
                                &words,
                                remaining,
                            )?;
                            self.decisions.insert(
                                format!("@unordered-group-lookahead/{group}/recovery"),
                                super::Decision {
                                    entries: vec![first],
                                    exit: None,
                                },
                            );
                        }
                    }
                    for (&member, root) in &mut roots {
                        analysis_charge(remaining)?;
                        if let Some((continuation, _)) = self.unordered_member_continuation(member)
                        {
                            *root =
                                self.intersect_unordered_prefixes(*root, continuation, remaining)?;
                        }
                    }
                }
                let mut recovery = BTreeSet::new();
                for &root in roots.values() {
                    for edge in &self.states[root].edges {
                        analysis_charge(remaining)?;
                        if let Edge::Token(symbol, _) = edge {
                            recovery.insert(symbol.clone());
                        }
                    }
                }
                self.first_guards
                    .insert(format!("@unordered-recovery/{group}"), recovery);
                if continuation_entry.is_some()
                    && equivalent_completion
                    && grammar.parser_lookahead.is_none()
                    && !grammar.parser_backtracking
                    && !groups_with_exit_checks.contains(group)
                    && !self.unordered_checks_group_lookahead(group)
                    && let Some(&root) = roots.values().next()
                {
                    // An inline choice can leave after its first member.
                    // The group's predicate then checks required membership.
                    self.decisions
                        .entry(format!("@unordered-inline-membership/{group}/recovery"))
                        .or_insert_with(|| super::Decision {
                            entries: vec![root],
                            exit: None,
                        });
                }
                groups_with_roots.insert(group, roots);
            }
        }
        for (name, rule) in &grammar.rules {
            let Some(group) =
                unordered::state_group(name).or_else(|| name.strip_suffix(".required"))
            else {
                continue;
            };
            let Some(group_roots) = groups_with_roots.get(group) else {
                continue;
            };
            let checked_exit = groups_with_exit_checks.contains(group)
                || self
                    .decisions
                    .contains_key(&format!("@unordered-direct-nullable-exit/{group}/recovery"));
            if checked_exit {
                self.bind_unordered_exit_check(name);
            }
            let branches = match &rule.body.kind {
                Kind::Alternative(items) => items,
                _ => std::slice::from_ref(&rule.body),
            };
            let mut entries = Vec::new();
            let mut selected_members = Vec::new();
            let mut exit = None;
            for (index, branch) in branches.iter().enumerate() {
                let Kind::Sequence(items) = &branch.kind else {
                    return Err("Invalid unordered member branch".into());
                };
                if items.is_empty() {
                    // Lowering appends the explicit empty branch after all
                    // remaining member choices.
                    exit = Some(index);
                    continue;
                }
                let Some(super::Expr {
                    kind: Kind::Call(member),
                    ..
                }) = items.first()
                else {
                    return Err("Missing unordered member call".into());
                };
                let root = *group_roots
                    .get(member.as_str())
                    .ok_or("Unknown unordered member prefix")?;
                entries.push(root);
                selected_members.push(member.as_str());
            }
            if exit.is_some()
                && let Some(&(first, check_available)) = groups_with_suffix_checks.get(group)
            {
                let mut used = Vec::new();
                let mut available = Vec::new();
                for &member in group_roots.keys() {
                    analysis_charge(remaining)?;
                    if let Some((root, _)) = self.unordered_member_continuation(member) {
                        if !selected_members.contains(&member) {
                            used.push(root);
                        } else if check_available {
                            available.push(root);
                        }
                    }
                }
                for (availability, roots) in [("used", used), ("available", available)] {
                    if !roots.is_empty() {
                        // Use the full group's limit even when this subset
                        // has no choice of its own.
                        self.decisions.insert(
                            format!("@unordered-subset-{availability}-suffix/{name}/recovery"),
                            super::Decision {
                                entries: std::iter::once(first).chain(roots).collect(),
                                exit: None,
                            },
                        );
                    }
                }
            }
            if entries.is_empty() {
                if self.unordered_checks_mixed_nullable_exit(group)
                    && self
                        .first_guards
                        .contains_key(&mixed_backtracking_openings(group))
                {
                    self.bind_unordered_exit_check(name);
                    self.bind_unordered_nullable_exit_check(name);
                }
                continue;
            }
            let first = if let Some(&first) = self
                .decisions
                .get(&format!("rule/{name}/choice"))
                .and_then(|decision| decision.entries.first())
            {
                first
            } else {
                let (start, _) = self.rules[name];
                self.decisions.insert(
                    format!("rule/{name}/member-prefix"),
                    super::Decision {
                        entries: vec![start],
                        exit: None,
                    },
                );
                start
            };
            self.states[first].unordered_member_selection = true;
            if checked_exit {
                self.decisions.insert(
                    checked_member_selection_path(first),
                    super::Decision {
                        entries: vec![first],
                        exit: None,
                    },
                );
            }
            self.bind_unordered_lookahead(
                first,
                grammar,
                selected_members.iter().copied(),
                group_roots.values().copied(),
                remaining,
            )?;
            self.bind_mixed_nullable_operands(group, first, selected_members, remaining)?;
            self.decisions
                .insert(selection_path(first), super::Decision { entries, exit });
        }
        Ok(())
    }

    fn bind_completion_caller_prefix(
        &mut self,
        grammar: &Grammar,
        (group, entry): (&str, &str),
        words: &BTreeMap<&str, MemberTokens>,
        remaining: &mut usize,
    ) -> Result<Option<usize>, String> {
        if !unordered::required_state(entry, &grammar.rules[entry].body)
            || words.values().any(|word| !word.can_end)
        {
            return Ok(None);
        }
        let required = format!("{group}.required");
        let prefixes: Vec<_> = words.values().map(|word| word.tokens.as_slice()).collect();
        self.bind_linear_checked_exit(grammar, (entry, &required), &prefixes, true, remaining)?;
        Ok(self.unordered_checked_exit_prefix(group))
    }

    fn bind_default_completion_exit(
        &mut self,
        (group, entry): (&str, &str),
        members: usize,
        shared_member_states: Option<usize>,
        caller_prefix: usize,
    ) -> Result<(), String> {
        if let Some(shared_member_states) = shared_member_states
            && let [Edge::Token(_, after_opening)] = self.states[caller_prefix].edges.as_slice()
            && let [Edge::Token(_, exit)] = self.states[*after_opening].edges.as_slice()
            && !self.states[*after_opening].accepting
            && self.states[*exit].accepting
        {
            // The member family includes the entry state. The sole shared
            // caller opening adds one state. Each member and the exit have
            // one outcome.
            let states = shared_member_states + members + 2;
            if states >= MIN_TABLE_STATES {
                let first = self
                    .decisions
                    .get(&format!("rule/{entry}/choice"))
                    .and_then(|decision| decision.entries.first().copied())
                    .ok_or("Missing unordered entry decision")?;
                self.decisions.insert(
                    format!("@unordered-group-lookahead/{group}/recovery"),
                    super::Decision {
                        entries: vec![first],
                        exit: None,
                    },
                );
                return Ok(());
            }
            self.decisions.insert(
                format!("@unordered-inline-membership/{group}/recovery"),
                super::Decision {
                    entries: vec![caller_prefix],
                    exit: None,
                },
            );
        } else {
            self.decisions.insert(
                format!("@unordered-membership-exit/{group}/recovery"),
                super::Decision {
                    entries: vec![caller_prefix],
                    exit: None,
                },
            );
        }
        Ok(())
    }

    fn bind_linear_subset_checked_exit(
        &mut self,
        grammar: &Grammar,
        (group, entry): (&str, &str),
        selection: &MemberPrefixes<'_>,
        words: &BTreeMap<&str, MemberTokens>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let needed = MIN_TABLE_STATES.saturating_sub(selection.len() + 2);
        let prefixes: Vec<_> = selection
            .values()
            .map(|prefix| prefix.tokens.as_slice())
            .collect();
        let limit = grammar.parser_lookahead.filter(|&limit| limit > 0);
        let mut checked = needed == 0
            || match limit {
                None => has_enough_shared_prefixes(&prefixes, needed, needed, remaining)?,
                Some(limit) => {
                    // A shared prefix can still decide member eligibility at
                    // the token limit, without reading the next token.
                    limit as usize >= needed.saturating_sub(1)
                        && has_shared_prefix(&prefixes, needed, remaining)?
                }
            };
        if !checked && limit.is_none() {
            return Ok(false);
        }

        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let required = format!("{group}.required");
        let (exits, positions) =
            self.unordered_exit_frontier((entry, &required), entry_end, remaining)?;
        let frontiers = linear_member_frontiers(
            words.values().map(|word| word.tokens.as_slice()),
            true,
            remaining,
        )?;
        let exit = self.checked_exit_prefixes(&exits, &frontiers, entry_end, limit, remaining)?;
        if let Some(limit) = limit
            && !checked
        {
            let exit_slots = exit.as_ref().map_or(0, |(_, slots)| *slots)
                + self.unordered_exit_slots(
                    (&exits, &positions),
                    entry_end.1,
                    |token| frontiers[0].transitions.contains_key(token),
                    remaining,
                )?;
            let needed = needed.saturating_sub(exit_slots.saturating_sub(1));
            checked = has_enough_shared_prefixes(&prefixes, needed, limit as usize, remaining)?;
        }
        if checked && let Some((prefix, _)) = exit {
            self.bind_checked_exit_prefixes(group, prefix, remaining)?;
        }
        Ok(checked)
    }

    fn branching_unordered_exit_policy(
        &mut self,
        grammar: &Grammar,
        (group, entry): (&str, &str),
        frontiers: &[MemberFrontier],
        member_count: usize,
        remaining: &mut usize,
    ) -> Result<Option<bool>, String> {
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let required = format!("{group}.required");
        let (exits, positions) =
            self.unordered_exit_frontier((entry, &required), entry_end, remaining)?;
        let openings = &frontiers[0].transitions;
        let limit = grammar.parser_lookahead.filter(|&limit| limit > 0);
        let Some((prefix, shared_exit_slots)) =
            self.checked_exit_prefixes(&exits, frontiers, entry_end, limit, remaining)?
        else {
            return Ok(None);
        };
        let mut needed = MIN_TABLE_STATES.saturating_sub(member_count + 2);
        if limit.is_some() && needed > 0 {
            let exit_slots = shared_exit_slots
                + self.unordered_exit_slots(
                    (&exits, &positions),
                    entry_end.1,
                    |token| openings.contains_key(token),
                    remaining,
                )?;
            needed = needed.saturating_sub(exit_slots.saturating_sub(1));
        }
        let check_exit = branching_member_checks_exit(frontiers, needed, limit, remaining)?;
        if check_exit {
            self.bind_checked_exit_prefixes(group, prefix, remaining)?;
        }
        Ok(Some(check_exit))
    }

    fn bind_linear_checked_exit(
        &mut self,
        grammar: &Grammar,
        entries: (&str, &str),
        prefixes: &[impl AsRef<[PredictionSymbol]>],
        complete_words: bool,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let frontiers = linear_member_frontiers(
            prefixes.iter().map(AsRef::as_ref),
            complete_words,
            remaining,
        )?;
        self.bind_group_checked_exit(grammar, entries, &frontiers, remaining)
    }

    fn complete_member_words<'a>(
        &self,
        members: impl Iterator<Item = &'a str>,
        remaining: &mut usize,
    ) -> Result<Option<Vec<Vec<PredictionSymbol>>>, String> {
        let mut words = Vec::new();
        for member in members {
            let Some(word) = self.leading_member_tokens(member, remaining)? else {
                return Ok(None);
            };
            if !word.can_end {
                return Ok(None);
            }
            words.push(word.tokens);
        }
        Ok(Some(words))
    }

    fn bind_group_checked_exit(
        &mut self,
        grammar: &Grammar,
        (entry, required): (&str, &str),
        frontiers: &[MemberFrontier],
        remaining: &mut usize,
    ) -> Result<(), String> {
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let (exits, _) = self.unordered_exit_frontier((entry, required), entry_end, remaining)?;
        let limit = grammar.parser_lookahead.filter(|&limit| limit > 0);
        if let Some((prefix, _)) =
            self.checked_exit_prefixes(&exits, frontiers, entry_end, limit, remaining)?
        {
            let group = unordered::state_group(entry)
                .or_else(|| entry.rsplit_once('.').map(|(group, _)| group))
                .ok_or("Missing unordered group name")?;
            self.bind_checked_exit_prefixes(group, prefix, remaining)?;
        }
        Ok(())
    }

    fn bind_mixed_nullable_exit(
        &mut self,
        grammar: &Grammar,
        (group, entry, required): (&str, &str, &str),
        first: &MemberFrontier,
        members: &[&String],
        remaining: &mut usize,
    ) -> Result<(), String> {
        let nullable_count = first.completed.len();
        if nullable_count == 0 || nullable_count > 1 && !grammar.parser_backtracking {
            return Ok(());
        }
        let mut shared_consuming_opening = false;
        for &routes in first.consuming_first.values() {
            analysis_charge(remaining)?;
            if routes > 1 {
                shared_consuming_opening = true;
                break;
            }
        }
        // Entry, accepting states, and the conditional member states.
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let (exits, _) = self.unordered_exit_frontier((entry, required), entry_end, remaining)?;
        let opens_nullable = |token| {
            first
                .nullable_first
                .values()
                .any(|tokens| tokens.contains(token))
        };
        let mut shared_exit = !exits.is_empty();
        let mut separate_exit = false;
        let mut nullable_exit = false;
        for token in exits.keys() {
            analysis_charge(remaining)?;
            let shares_member = first.transitions.contains_key(token);
            shared_exit &= shares_member;
            if !shares_member {
                nullable_exit |= opens_nullable(token);
                separate_exit |= !opens_nullable(token);
            }
        }
        let mut mixed_selection = !exits.is_empty() && grammar.parser_backtracking;
        let mut empty_operands = BTreeSet::new();
        let mut compound_operands = Vec::new();
        if mixed_selection {
            for &nullable in &first.completed {
                let states = self.rules[members[nullable]];
                match self.optional_token_count(states, remaining)? {
                    Some(count) if count > 1 => {
                        empty_operands.insert(nullable);
                    }
                    Some(_) => {}
                    None => match self.compound_optional_words(grammar, states, remaining)? {
                        Some(options) => {
                            if options.len() > 1 {
                                empty_operands.insert(nullable);
                            }
                            compound_operands.push((states.0, options));
                        }
                        None => {
                            mixed_selection = false;
                            break;
                        }
                    },
                }
            }
        }
        if (nullable_count > 1 || shared_consuming_opening) && !mixed_selection {
            return Ok(());
        }
        let mut backtracks = mixed_selection;
        if backtracks && nullable_count > 1 && !nullable_exit && !shared_consuming_opening {
            let mut starters: BTreeSet<_> = first.transitions.keys().collect();
            backtracks = exits.keys().any(|token| starters.contains(token));
            for token in first.nullable_first.values().flatten() {
                analysis_charge(remaining)?;
                if !starters.insert(token) {
                    backtracks = true;
                    break;
                }
            }
        }
        let openings = if backtracks {
            self.bind_mixed_probe_openings(first, &exits, &empty_operands, members, remaining)?
        } else {
            BTreeSet::new()
        };
        let counts_probe_openings = shared_consuming_opening
            || backtracks && nullable_count > 1 && !empty_operands.is_empty();
        let conditional_states = if counts_probe_openings {
            // Count the openings that need another decision before a member
            // can be selected, including those shared with nullable operands.
            openings.len()
        } else if mixed_selection && !backtracks {
            0
        } else {
            members.len() - nullable_count
        };
        let states = members.len() + 2 + conditional_states;
        let separate_exit_state = usize::from(
            !counts_probe_openings || exits.keys().any(|token| !openings.contains(token)),
        );
        let direct = mixed_selection && !backtracks;
        let fixed_beyond_opening = grammar.parser_lookahead.is_some_and(|limit| limit > 1);
        let mut checks_exit = if shared_consuming_opening {
            states >= MIN_TABLE_STATES || fixed_beyond_opening
        } else {
            (!direct && separate_exit || backtracks && nullable_exit)
                && states + separate_exit_state >= MIN_TABLE_STATES
                || backtracks
                    && (states >= MIN_TABLE_STATES || nullable_count > 1 && fixed_beyond_opening)
        };
        if !shared_consuming_opening
            && !checks_exit
            && fixed_beyond_opening
            && (shared_exit && states + separate_exit_state == MIN_TABLE_STATES
                || backtracks && nullable_exit)
        {
            // With room to read the caller's second token, a fixed decision
            // can retain a separate state for the competing exit. The
            // nullable-only opening retains the backtracking probe states.
            for (opening, targets) in &exits {
                let nullable_opening = backtracks
                    && !first.transitions.contains_key(opening)
                    && opens_nullable(opening);
                if !shared_exit && !nullable_opening {
                    continue;
                }
                let (next, _) = self.prefix_frontier(
                    targets.iter().cloned(),
                    entry_end,
                    None,
                    false,
                    remaining,
                )?;
                if next
                    .keys()
                    .any(|token| nullable_opening || *token != PredictionSymbol::End)
                {
                    checks_exit = true;
                    break;
                }
            }
        }
        if checks_exit || states < MIN_TABLE_STATES && (shared_exit || mixed_selection) {
            self.decisions.insert(
                if checks_exit {
                    format!("@unordered-mixed-nullable-exit/{group}/recovery")
                } else {
                    format!("@unordered-mixed-nullable-inline-exit/{group}/recovery")
                },
                super::Decision {
                    entries: vec![self.rules[entry].0],
                    exit: None,
                },
            );
        }
        if direct && states >= MIN_TABLE_STATES {
            self.decisions.insert(
                format!("@unordered-direct-nullable-exit/{group}/recovery"),
                super::Decision {
                    entries: vec![self.rules[entry].0],
                    exit: None,
                },
            );
        }
        if mixed_selection {
            for (start, options) in compound_operands {
                self.bind_compound_optional_operands(start, options, remaining)?;
            }
            self.first_guards
                .insert(mixed_backtracking_openings(group), openings);
            self.first_guards
                .insert(mixed_backtracking_exit(group), exits.into_keys().collect());
        }
        Ok(())
    }

    fn bind_mixed_probe_openings(
        &mut self,
        first: &MemberFrontier,
        exits: &Frontier,
        empty_operands: &BTreeSet<usize>,
        members: &[&String],
        remaining: &mut usize,
    ) -> Result<BTreeSet<PredictionSymbol>, String> {
        let mut routes = BTreeMap::new();
        for (token, &count) in &first.consuming_first {
            analysis_charge(remaining)?;
            routes.insert(token, count);
        }
        for token in exits.keys() {
            analysis_charge(remaining)?;
            *routes.entry(token).or_insert(0) += 1;
        }
        for (&member, tokens) in &first.nullable_first {
            for token in tokens {
                analysis_charge(remaining)?;
                let count = routes.entry(token).or_insert(0);
                if !empty_operands.contains(&member) {
                    *count += 1;
                }
            }
        }
        for &member in empty_operands {
            analysis_charge(remaining)?;
            let start = self.rules[members[member]].0;
            self.decisions.insert(
                mixed_empty_operand(start),
                super::Decision {
                    entries: vec![start],
                    exit: None,
                },
            );
        }
        // The original decision reads past an opening only when it can
        // reach multiple members or an exit before membership is checked.
        Ok(routes
            .into_iter()
            .filter(|(_, count)| *count + empty_operands.len() > 1)
            .map(|(token, _)| token.clone())
            .collect())
    }

    fn optional_token_count(
        &self,
        (mut start, stop): (usize, usize),
        remaining: &mut usize,
    ) -> Result<Option<usize>, String> {
        let mut count = 0;
        while start != stop {
            analysis_charge(remaining)?;
            let [Edge::Epsilon(body), Edge::Epsilon(exit)] = self.states[start].edges.as_slice()
            else {
                return Ok(None);
            };
            let [Edge::Token(_, done)] = self.states[*body].edges.as_slice() else {
                return Ok(None);
            };
            if !matches!(self.states[*done].edges.as_slice(), [Edge::Epsilon(end)] if end == exit) {
                return Ok(None);
            }
            start = *exit;
            count += 1;
        }
        Ok(Some(count))
    }

    fn compound_optional_words(
        &self,
        grammar: &Grammar,
        (mut start, stop): (usize, usize),
        remaining: &mut usize,
    ) -> Result<Option<Vec<OptionalOperand>>, String> {
        // The token plan uses the member's current hidden-token policy.
        // A call that changes that policy needs a different prediction plan.
        let mut scoped_calls = BTreeSet::new();
        for (name, rule) in &grammar.rules {
            analysis_charge(remaining)?;
            if rule.hidden.is_some()
                && let Some(&(entry, _)) = self.rules.get(name)
            {
                scoped_calls.insert(entry);
            }
        }
        let mut options = Vec::new();
        while start != stop {
            analysis_charge(remaining)?;
            let [Edge::Epsilon(body), Edge::Epsilon(exit)] = self.states[start].edges.as_slice()
            else {
                return Ok(None);
            };
            let Some(done) = self.backtracking_boundary(*body) else {
                return Ok(None);
            };
            let [Edge::Epsilon(next)] = self.states[done].edges.as_slice() else {
                return Ok(None);
            };
            let repeats = *next == start;
            if !repeats && next != exit {
                return Ok(None);
            }
            let token_plan = if let Some(frontiers) =
                self.compound_optional_frontiers(*body, (done, &scoped_calls), remaining)?
            {
                let mut separates_choices = true;
                for frontier in &frontiers {
                    analysis_charge(remaining)?;
                    if frontier.completed.len() > 1
                        || !frontier.completed.is_empty() && !frontier.transitions.is_empty()
                    {
                        separates_choices = false;
                        break;
                    }
                }
                separates_choices.then_some(frontiers)
            } else {
                None
            };
            let plan = if let Some(frontiers) = token_plan {
                OptionalOperandPlan::Tokens(frontiers)
            } else {
                let entry_end = self.entry_end_of_input(&grammar.entry)?;
                let Some(opening) = self.optional_completion_opening(
                    (*body, done),
                    (if repeats { start } else { *exit }, stop),
                    (
                        entry_end,
                        grammar.parser_lookahead.filter(|limit| *limit > 0),
                    ),
                    remaining,
                )?
                else {
                    return Ok(None);
                };
                OptionalOperandPlan::Completion {
                    stop: done,
                    opening,
                }
            };
            options.push(OptionalOperand {
                body: *body,
                plan,
                repeats,
            });
            start = *exit;
        }
        Ok(Some(options))
    }

    fn optional_completion_opening(
        &self,
        (body, stop): (usize, usize),
        (exit, member_end): (usize, usize),
        (entry_end, lookahead): ((usize, usize), Option<u32>),
        remaining: &mut usize,
    ) -> Result<Option<OptionalOpening>, String> {
        let edges = &self.states[body].edges;
        if matches!(edges.as_slice(), [Edge::Token(..) | Edge::Call { .. }]) {
            // An empty leading call exposes the token after its return.
            let (tokens, reached) = self.prefix_frontier(
                [(body, Vec::new())],
                entry_end,
                Some(stop),
                false,
                remaining,
            )?;
            return Ok((!reached.contains(&(stop, Vec::new()))
                && !tokens.is_empty()
                && !tokens.contains_key(&PredictionSymbol::End))
            .then(|| OptionalOpening::FirstTokens(tokens.into_keys().collect())));
        }
        if edges.len() < 2 {
            return Ok(None);
        }
        let mut branches = CompletionPositions::new();
        for (member, edge) in edges.iter().enumerate() {
            analysis_charge(remaining)?;
            let Edge::Epsilon(branch) = edge else {
                return Ok(None);
            };
            branches.insert(
                CompletionRoute {
                    member,
                    stop: Some(stop),
                },
                Positions::from([(*branch, Vec::new())]),
            );
        }
        if let Some(frontiers) = self.completion_frontiers(
            branches.clone(),
            edges.len(),
            entry_end,
            CompletionContinuation::Disjoint,
            BTreeMap::new(),
            remaining,
        )? {
            return Ok(Some(OptionalOpening::Choice(frontiers)));
        }
        // A completed branch in the member probe can be distinguished by
        // the remaining syntax of that member or by the end of the probe.
        let (mut follow, reached) = self.prefix_frontier(
            [(exit, Vec::new())],
            entry_end,
            Some(member_end),
            false,
            remaining,
        )?;
        if reached.contains(&(member_end, Vec::new())) {
            follow
                .entry(PredictionSymbol::End)
                .or_default()
                .insert((member_end, Vec::new()));
        }
        Ok(self
            .completion_frontiers(
                branches,
                edges.len(),
                entry_end,
                CompletionContinuation::Optional {
                    follow: &follow,
                    member_end,
                    lookahead,
                },
                BTreeMap::new(),
                remaining,
            )?
            .map(|frontiers| OptionalOpening::OverlappingChoice {
                frontiers,
                ordered_probe: lookahead == Some(1),
            }))
    }

    fn compound_optional_frontiers(
        &self,
        body: usize,
        scope: (usize, &BTreeSet<usize>),
        remaining: &mut usize,
    ) -> Result<Option<Vec<MemberFrontier>>, String> {
        let edges = &self.states[body].edges;
        let mut branches = Vec::new();
        for edge in edges {
            analysis_charge(remaining)?;
            if let Edge::Epsilon(branch) = edge {
                branches.push(*branch);
            }
        }
        if branches.len() < 2 || branches.len() != edges.len() {
            branches = vec![body];
        }
        let mut words = Vec::new();
        for branch in branches {
            let mut branch_words = Vec::new();
            if !self.collect_optional_words(
                (branch, 64),
                scope,
                &mut Vec::new(),
                &mut Vec::new(),
                &mut branch_words,
                remaining,
            )? {
                return Ok(None);
            }
            words.extend(branch_words.into_iter().map(|word| (branch, word)));
        }
        let mut frontiers = linear_member_frontiers(
            words.iter().map(|(_, word)| word.as_slice()),
            true,
            remaining,
        )?;
        let mut origins = vec![BTreeSet::new(); frontiers.len()];
        for (branch, word) in words {
            let mut state = 0;
            for token in word {
                analysis_charge(remaining)?;
                state = frontiers[state].transitions[&token];
                origins[state].insert(branch);
            }
        }
        for (frontier, branches) in frontiers.iter_mut().zip(origins) {
            analysis_charge(remaining)?;
            frontier.sole_linear_member = branches.len() == 1;
        }
        Ok(Some(frontiers))
    }

    fn collect_optional_words(
        &self,
        (state, depth): (usize, usize),
        (stop, scoped_calls): (usize, &BTreeSet<usize>),
        returns: &mut Vec<usize>,
        prefix: &mut Vec<PredictionSymbol>,
        words: &mut Vec<Vec<PredictionSymbol>>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        analysis_charge(remaining)?;
        if state == stop && returns.is_empty() {
            if prefix.is_empty() {
                return Ok(false);
            }
            for _ in prefix.iter() {
                analysis_charge(remaining)?;
            }
            words.push(prefix.clone());
            return Ok(true);
        }
        if depth == 0 {
            return Ok(false);
        }
        let scope = (stop, scoped_calls);
        let node = &self.states[state];
        if node.rule_stop {
            let Some(follow) = returns.pop() else {
                return Ok(false);
            };
            let result = self.collect_optional_words(
                (follow, depth - 1),
                scope,
                returns,
                prefix,
                words,
                remaining,
            );
            returns.push(follow);
            return result;
        }
        if node.edges.is_empty() {
            return Ok(false);
        }
        for edge in &node.edges {
            let matches = match edge {
                Edge::Epsilon(next) => self.collect_optional_words(
                    (*next, depth - 1),
                    scope,
                    returns,
                    prefix,
                    words,
                    remaining,
                )?,
                Edge::Token(symbol, next) if *symbol != PredictionSymbol::End => {
                    prefix.push(symbol.clone());
                    let matches = self.collect_optional_words(
                        (*next, depth - 1),
                        scope,
                        returns,
                        prefix,
                        words,
                        remaining,
                    );
                    prefix.pop();
                    matches?
                }
                Edge::Call { target, follow } if !scoped_calls.contains(target) => {
                    returns.push(*follow);
                    let matches = self.collect_optional_words(
                        (*target, depth - 1),
                        scope,
                        returns,
                        prefix,
                        words,
                        remaining,
                    );
                    returns.pop();
                    matches?
                }
                _ => return Ok(false),
            };
            if !matches {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn bind_compound_optional_operands(
        &mut self,
        start: usize,
        options: Vec<OptionalOperand>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let mut entries = Vec::new();
        for OptionalOperand {
            body,
            plan,
            repeats,
        } in options
        {
            let root = match plan {
                OptionalOperandPlan::Tokens(frontiers) => {
                    self.bind_optional_token_plan(frontiers, remaining)?
                }
                OptionalOperandPlan::Completion { stop, opening } => {
                    analysis_charge(remaining)?;
                    let root = self.state()?;
                    let path = mixed_optional_completion(root);
                    let mut entries = vec![body, stop];
                    match opening {
                        OptionalOpening::FirstTokens(starters) => {
                            self.first_guards.insert(path.clone(), starters);
                        }
                        OptionalOpening::Choice(frontiers) => {
                            entries.push(self.bind_completion_prefix(
                                &[],
                                &frontiers,
                                None,
                                remaining,
                            )?);
                        }
                        OptionalOpening::OverlappingChoice {
                            frontiers,
                            ordered_probe,
                        } => {
                            let [Edge::Epsilon(first), ..] = self.states[body].edges.as_slice()
                            else {
                                return Err("Missing optional choice branches".into());
                            };
                            self.decisions.insert(
                                mixed_ordered_optional_choice(*first),
                                super::Decision {
                                    entries: vec![stop],
                                    exit: None,
                                },
                            );
                            if ordered_probe {
                                self.decisions.insert(
                                    mixed_ordered_optional_probe(root),
                                    super::Decision {
                                        entries: vec![root],
                                        exit: None,
                                    },
                                );
                            }
                            for choice in 0..self.states[body].edges.len() {
                                entries.push(self.bind_completion_prefix(
                                    &[],
                                    &frontiers,
                                    Some(choice),
                                    remaining,
                                )?);
                            }
                        }
                    }
                    self.decisions.insert(
                        path,
                        super::Decision {
                            entries,
                            exit: None,
                        },
                    );
                    root
                }
            };
            entries.push(root);
            if repeats {
                self.states[root].continuation_guard =
                    Some(super::ContinuationGuard::OptionalOperandRepeat);
            }
            self.decisions.insert(
                mixed_optional_body(body),
                super::Decision {
                    entries: vec![root],
                    exit: None,
                },
            );
        }
        self.decisions.insert(
            mixed_optional_operands(start),
            super::Decision {
                entries,
                exit: None,
            },
        );
        Ok(())
    }

    fn bind_optional_token_plan(
        &mut self,
        frontiers: Vec<MemberFrontier>,
        remaining: &mut usize,
    ) -> Result<usize, String> {
        let mut nodes = Vec::new();
        for _ in &frontiers {
            analysis_charge(remaining)?;
            nodes.push(self.state()?);
        }
        for (&node, frontier) in nodes.iter().zip(frontiers) {
            self.states[node].accepting = !frontier.completed.is_empty();
            if frontier.sole_linear_member && !self.states[node].accepting {
                self.states[node].continuation_guard =
                    Some(super::ContinuationGuard::OptionalOperandCommit);
            }
            for (symbol, target) in frontier.transitions {
                analysis_charge(remaining)?;
                self.states[node]
                    .edges
                    .push(Edge::Token(symbol, nodes[target]));
            }
        }
        Ok(nodes[0])
    }

    fn bind_mixed_nullable_operands<'a>(
        &mut self,
        group: &str,
        first: usize,
        members: impl IntoIterator<Item = &'a str>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let Some(openings) = self.first_guards.get(&mixed_backtracking_openings(group)) else {
            return Ok(());
        };
        let openings = openings.clone();
        let caller = self.first_guards[&mixed_backtracking_exit(group)].clone();
        let mut entries = Vec::new();
        for member in members {
            analysis_charge(remaining)?;
            let (start, stop) = self.rules[member];
            entries.extend([start, stop]);
        }
        self.first_guards
            .insert(mixed_backtracking_openings(first), openings);
        self.first_guards
            .insert(mixed_backtracking_exit(first), caller);
        self.decisions.insert(
            mixed_backtracking_operands(first),
            super::Decision {
                entries,
                exit: None,
            },
        );
        if self.unordered_checks_mixed_nullable_exit(group) {
            self.decisions.insert(
                checked_member_selection_path(first),
                super::Decision {
                    entries: vec![first],
                    exit: None,
                },
            );
        }
        Ok(())
    }

    fn bind_nullable_member_openings(&mut self, first: &MemberFrontier, roots: &[usize]) {
        for (&member, tokens) in &first.nullable_first {
            self.first_guards.insert(
                format!("@unordered-nullable-first/{}", roots[member]),
                tokens.clone(),
            );
        }
    }

    fn bind_checked_exit_prefixes(
        &mut self,
        group: &str,
        prefix: Vec<ExitFrontier>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if !prefix[0].transitions.is_empty() {
            let nodes = (0..prefix.len())
                .map(|_| self.state())
                .collect::<Result<Vec<_>, _>>()?;
            let accepted = self.state()?;
            self.states[accepted].accepting = true;
            for (state, frontier) in nodes.iter().copied().zip(prefix) {
                self.states[state].accepting = frontier.accepts_at_cutoff;
                for (token, target) in frontier.transitions {
                    analysis_charge(remaining)?;
                    self.states[state].edges.push(Edge::Token(
                        token,
                        target.map_or(accepted, |index| nodes[index]),
                    ));
                }
            }
            self.decisions.insert(
                checked_exit_openings_path(group),
                super::Decision {
                    entries: vec![nodes[0]],
                    exit: None,
                },
            );
        }
        Ok(())
    }

    fn checked_exit_prefixes(
        &self,
        exits: &Frontier,
        members: &[MemberFrontier],
        entry_end: (usize, usize),
        limit: Option<u32>,
        remaining: &mut usize,
    ) -> Result<Option<(Vec<ExitFrontier>, usize)>, String> {
        let allowance = (*remaining).min(8_000);
        let mut work = allowance;
        let prefix = self.collect_exit_prefixes(exits, members, entry_end, limit, &mut work);
        *remaining -= allowance - work;
        match prefix {
            Err(error) if work == 0 || error == "Parser recovery call depth exceeded" => Ok(None),
            other => other,
        }
    }

    fn collect_exit_prefixes(
        &self,
        exits: &Frontier,
        members: &[MemberFrontier],
        entry_end: (usize, usize),
        limit: Option<u32>,
        remaining: &mut usize,
    ) -> Result<Option<(Vec<ExitFrontier>, usize)>, String> {
        let mut prefixes = vec![ExitFrontier::default()];
        let mut known = BTreeMap::new();
        let mut pending = VecDeque::new();
        let mut exit_slots = 0;
        // The decision sees every authored caller. A caller-only token
        // commits the exit immediately. Follow shared prefixes until the
        // caller separates from the members or the lookahead limit is met.
        for (token, targets) in exits {
            analysis_charge(remaining)?;
            let next = if let Some(&member) = members[0].transitions.get(token) {
                let state = (
                    Some(member),
                    Positions::new(),
                    targets.clone(),
                    limit.map(|limit| limit - 1),
                );
                let index = prefixes.len();
                prefixes.push(ExitFrontier::default());
                known.insert(state.clone(), index);
                pending.push_back((index, state));
                Some(index)
            } else {
                None
            };
            prefixes[0].transitions.insert(token.clone(), next);
        }
        while let Some((index, (member, returns, targets, left))) = pending.pop_front() {
            analysis_charge(remaining)?;
            let frontier = member.map(|member| &members[member]);
            let completed = frontier.is_some_and(|frontier| {
                frontier.sole_linear_member
                    && frontier.transitions.is_empty()
                    && !frontier.completed.is_empty()
            });
            if !completed
                && frontier.is_some_and(|frontier| {
                    frontier.transitions.is_empty() || !frontier.completed.is_empty()
                })
            {
                return Ok(None);
            }
            let member_next = if completed {
                // Predict the original member through the next iteration's
                // syntax. That iteration checks its eligibility when parsed.
                Some(&members[0].transitions)
            } else {
                frontier.map(|frontier| &frontier.transitions)
            };
            if limit.is_some() && frontier.is_some_and(|frontier| frontier.sole_linear_member) {
                // The sibling decision would have committed. This state
                // exists because the caller still competes with that member.
                exit_slots += 1;
            }
            if left == Some(0) {
                // Member selection has priority at the cutoff. When it
                // falls through to the exit, the caller is still viable.
                prefixes[index].accepts_at_cutoff = true;
                continue;
            }
            let (caller_next, seen) =
                self.prefix_frontier(targets, entry_end, None, false, remaining)?;
            if caller_next.is_empty() {
                return Ok(None);
            }
            let (return_next, return_seen) = if returns.is_empty() {
                (Frontier::new(), Positions::new())
            } else {
                self.prefix_frontier(returns, entry_end, None, false, remaining)?
            };
            if !self.prefix_predicates_covered(return_seen, entry_end.0, remaining)? {
                return Ok(None);
            }
            if limit.is_some() {
                exit_slots += self.unordered_exit_slots(
                    (&caller_next, &seen),
                    entry_end.1,
                    |token| {
                        member_next.is_some_and(|next| next.contains_key(token))
                            || return_next.contains_key(token)
                            || (completed && exits.contains_key(token))
                    },
                    remaining,
                )?;
            }
            if !self.prefix_predicates_covered(seen, entry_end.0, remaining)? {
                return Ok(None);
            }
            for (token, targets) in caller_next {
                analysis_charge(remaining)?;
                let member = member_next.and_then(|next| next.get(&token)).copied();
                let mut returned = Positions::new();
                // A completed member can return through any authored caller.
                // Carry those routes alongside members that can still match.
                for positions in [
                    return_next.get(&token),
                    exits.get(&token).filter(|_| completed),
                ]
                .into_iter()
                .flatten()
                {
                    for position in positions {
                        analysis_charge(remaining)?;
                        returned.insert(position.clone());
                    }
                }
                let next = if member.is_some() || !returned.is_empty() {
                    if token == PredictionSymbol::End {
                        return Ok(None);
                    }
                    let state = (member, returned, targets, left.map(|left| left - 1));
                    let next = *known.entry(state.clone()).or_insert_with(|| {
                        let next = prefixes.len();
                        prefixes.push(ExitFrontier::default());
                        pending.push_back((next, state));
                        next
                    });
                    Some(next)
                } else {
                    if completed && token == PredictionSymbol::End {
                        return Ok(None);
                    }
                    None
                };
                prefixes[index].transitions.insert(token, next);
            }
        }
        Ok(Some((prefixes, exit_slots)))
    }

    pub(crate) fn unordered_checked_exit_prefix(&self, group: &str) -> Option<usize> {
        self.decisions
            .get(&checked_exit_openings_path(group))
            .and_then(|decision| decision.entries.first())
            .copied()
    }

    pub(crate) fn unordered_checked_exit_step(
        &self,
        state: usize,
        symbol: &PredictionSymbol,
        remaining: &mut Option<usize>,
    ) -> Result<Option<(usize, bool)>, String> {
        for edge in &self.states[state].edges {
            charge(remaining)?;
            if let Edge::Token(token, target) = edge
                && token == symbol
            {
                return Ok(Some((*target, self.states[*target].accepting)));
            }
        }
        Ok(None)
    }

    fn unordered_exit_slots(
        &self,
        (exits, positions): (&Frontier, &Positions),
        end: usize,
        member_opens: impl Fn(&PredictionSymbol) -> bool,
        remaining: &mut usize,
    ) -> Result<usize, String> {
        // Fixed lookahead retains allocation slots for the distinct
        // transitions that later merge into the same exit outcome.
        let mut exit_targets = BTreeSet::new();
        let mut eof = false;
        for (token, targets) in exits {
            analysis_charge(remaining)?;
            if *token == PredictionSymbol::End {
                eof = true;
            } else if !member_opens(token) {
                exit_targets.insert(targets);
            }
        }
        if !eof {
            for (state, returns) in positions {
                analysis_charge(remaining)?;
                if returns.is_empty() && self.states[*state].follow.contains(&end) {
                    eof = true;
                    break;
                }
            }
        }
        Ok(exit_targets.len() + usize::from(eof))
    }

    fn bind_unordered_lookahead<'a>(
        &mut self,
        first: usize,
        grammar: &Grammar,
        members: impl IntoIterator<Item = &'a str>,
        roots: impl IntoIterator<Item = usize>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let Some(tokens) = grammar.parser_lookahead.and_then(std::num::NonZeroU32::new) else {
            return Ok(());
        };
        self.states[first].lookahead = Some(super::LookaheadLimit {
            tokens,
            operand_stop: None,
            recursive_guard_cutoff: false,
        });
        if grammar.parser_backtracking {
            let mut operands = Vec::new();
            let mut continuations = Vec::new();
            let mut competes_with_suffix = false;
            for member in members {
                analysis_charge(remaining)?;
                let (start, stop) = self.rules[member];
                operands.extend([start, stop]);
                let continuation = self.unordered_member_continuation(member);
                competes_with_suffix |= continuation.is_some();
                // The member start is a placeholder for a missing continuation.
                continuations.push(continuation.map_or(start, |(root, _)| root));
            }
            if competes_with_suffix {
                self.decisions.insert(
                    member_continuations_path(first),
                    super::Decision {
                        entries: continuations,
                        exit: None,
                    },
                );
            }
            let mut competing = Vec::new();
            for root in roots {
                analysis_charge(remaining)?;
                competing.push(root);
            }
            self.decisions.insert(
                member_operands_path(first),
                super::Decision {
                    entries: operands,
                    exit: None,
                },
            );
            self.decisions.insert(
                competing_members_path(first),
                super::Decision {
                    entries: competing,
                    exit: None,
                },
            );
        }
        Ok(())
    }

    fn unordered_member_openings(
        &self,
        grammar: &Grammar,
        member: &str,
        remaining: &mut usize,
    ) -> Result<Option<BTreeSet<PredictionSymbol>>, String> {
        let body = &grammar.rules[member].body;
        if let Some((opening, work)) = grammar.unordered_opening_token(body) {
            *remaining = remaining
                .checked_sub(work)
                .ok_or("Grammar prediction budget exceeded")?;
            return Ok(Some(BTreeSet::from([opening])));
        }
        if grammar.profile != crate::grammar::Profile::NativeV82
            || !member_starts_with_predicate(body)
        {
            return Ok(None);
        }
        let entry = self.entry_end_of_input(&grammar.entry)?;
        let (start, stop) = self.rules[member];
        let allowance = (*remaining).min(8_000);
        let mut work = allowance;
        let opening = (|| {
            let (tokens, seen) =
                self.prefix_frontier([(start, Vec::new())], entry, Some(stop), false, &mut work)?;
            if tokens.is_empty()
                || tokens.contains_key(&PredictionSymbol::End)
                || seen.contains(&(stop, Vec::new()))
                || !self.prefix_predicates_covered(seen, stop, &mut work)?
            {
                return Ok(None);
            }
            Ok(Some(tokens.into_keys().collect()))
        })();
        *remaining -= allowance - work;
        match opening {
            Err(error) if work == 0 || error == "Parser recovery call depth exceeded" => Ok(None),
            other => other,
        }
    }

    fn bind_subset_unordered_continuations<'a>(
        &mut self,
        grammar: &Grammar,
        (group, entry): (&str, &str),
        members: impl IntoIterator<Item = &'a str>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let required = format!("{group}.required");
        self.bind_branching_unordered_continuations(grammar, (entry, &required), members, remaining)
    }

    fn bind_branching_unordered_continuations<'a>(
        &mut self,
        grammar: &Grammar,
        entries: (&str, &str),
        members: impl IntoIterator<Item = &'a str>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let end = self.entry_end_of_input(&grammar.entry)?;
        let mut openings = Vec::new();
        for member in members {
            analysis_charge(remaining)?;
            if let Some(tokens) = self.unordered_member_openings(grammar, member, remaining)? {
                openings.push(ContinuationMember {
                    name: member,
                    openings: tokens,
                    distinct_opening: false,
                });
            }
        }
        self.bind_unordered_group_continuations(end, entries, &openings, remaining)
    }

    fn intersect_unordered_prefixes(
        &mut self,
        left: usize,
        right: usize,
        remaining: &mut usize,
    ) -> Result<usize, String> {
        let root = self.state()?;
        let mut pending = VecDeque::from([((left, right), root)]);
        let mut known = BTreeMap::from([((left, right), root)]);
        while let Some(((left, right), target)) = pending.pop_front() {
            analysis_charge(remaining)?;
            let mut edges = Vec::new();
            for l in self.states[left].edges.clone() {
                analysis_charge(remaining)?;
                let Edge::Token(symbol, next_left) = l else {
                    return Err("Invalid unordered selection prefix".into());
                };
                let mut next = None;
                for edge in &self.states[right].edges {
                    analysis_charge(remaining)?;
                    if let Edge::Token(expected, next_right) = edge
                        && *expected == symbol
                    {
                        next = Some(*next_right);
                        break;
                    }
                }
                let Some(next_right) = next else {
                    continue;
                };
                // Each graph proves one part of selection. Keep reading the
                // other graph after either has accepted its prefix.
                let next = if self.states[next_left].accepting {
                    next_right
                } else if self.states[next_right].accepting {
                    next_left
                } else if let Some(&next) = known.get(&(next_left, next_right)) {
                    next
                } else {
                    let next = self.state()?;
                    let pair = (next_left, next_right);
                    known.insert(pair, next);
                    pending.push_back((pair, next));
                    next
                };
                edges.push(Edge::Token(symbol, next));
            }
            self.states[target].edges = edges;
        }
        Ok(root)
    }

    pub(super) fn bind_compact_branching_members(
        &mut self,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        for (name, group) in &grammar.rules {
            if !unordered::compact_uses_branching(name) {
                continue;
            }
            let Kind::Alternative(branches) = &group.body.kind else {
                return Err("Invalid compact unordered group".into());
            };
            let members: Vec<_> = branches
                .iter()
                .map(|branch| match &branch.kind {
                    Kind::Call(member) => Ok(member),
                    _ => Err("Invalid compact unordered group member"),
                })
                .collect::<Result<_, _>>()?;
            let (frontiers, _) = self
                .branching_member_frontiers(&members, remaining, true)?
                .ok_or("Unordered generated declaration budget exceeded and branching member selection cannot be represented")?;
            if grammar.profile == crate::grammar::Profile::NativeV82 {
                if !frontiers[0].completed.is_empty()
                    && members
                        .iter()
                        .any(|member| unordered::compact_member_optional(member) == Some(false))
                    && let Some((group, _)) = name.rsplit_once('.')
                {
                    self.bind_mixed_nullable_exit(
                        grammar,
                        (group, name, &format!("{name}-required")),
                        &frontiers[0],
                        &members,
                        remaining,
                    )?;
                }
                let mut outcomes = BTreeSet::new();
                for &target in frontiers[0].transitions.values() {
                    analysis_charge(remaining)?;
                    let frontier = &frontiers[target];
                    if frontier.transitions.is_empty()
                        && frontier.completed.len() == 1
                        && let Some(&member) = frontier.completed.first()
                    {
                        outcomes.insert(member);
                    }
                }
                // Distinct committed members, the entry and the exit suffice
                // to prove the decision validates the exit's starting token.
                // These outcomes need one token under any lookahead limit.
                if outcomes.len() >= MIN_TABLE_STATES - 2
                    || has_separating_member_frontiers(
                        &frontiers,
                        MIN_TABLE_STATES.saturating_sub(members.len() + 2),
                        grammar.parser_lookahead,
                        remaining,
                    )?
                {
                    if frontiers[0].completed.is_empty()
                        && !name.ends_with("-required")
                        && separating_member_frontiers(&frontiers, remaining)?
                    {
                        let required = format!("{name}-required");
                        if let Some(words) = self.complete_member_words(
                            members.iter().map(|member| member.as_str()),
                            remaining,
                        )? {
                            self.bind_linear_checked_exit(
                                grammar,
                                (name, &required),
                                &words,
                                true,
                                remaining,
                            )?;
                        } else {
                            self.bind_group_checked_exit(
                                grammar,
                                (name, &required),
                                &frontiers,
                                remaining,
                            )?;
                        }
                    }
                    self.bind_unordered_exit_check(name);
                    if !frontiers[0].completed.is_empty() {
                        self.bind_unordered_nullable_exit_check(name);
                    }
                }
            }
            let mut roots = self.bind_member_frontiers(&members, &frontiers, remaining)?;
            if grammar.profile == crate::grammar::Profile::NativeV82
                && frontiers[0].completed.is_empty()
            {
                if !name.ends_with("-required") {
                    let required = format!("{name}-required");
                    self.bind_branching_unordered_continuations(
                        grammar,
                        (name, &required),
                        members.iter().map(|member| member.as_str()),
                        remaining,
                    )?;
                }
                let mut competing = BTreeSet::new();
                for (&member, root) in &mut roots {
                    analysis_charge(remaining)?;
                    if let Some((continuation, _)) = self.unordered_member_continuation(member) {
                        self.collect_unordered_competing_openings(
                            member,
                            &mut competing,
                            remaining,
                        )?;
                        *root =
                            self.intersect_unordered_prefixes(*root, continuation, remaining)?;
                    }
                }
                if !competing.is_empty() {
                    self.first_guards
                        .insert(format!("@unordered-compact-suffix/{name}"), competing);
                }
            }
            if group.body.cardinality == '*' {
                self.bind_compact_used_suffix_check(
                    name,
                    members.iter().map(|member| member.as_str()),
                    grammar.parser_lookahead.filter(|limit| *limit > 0),
                    remaining,
                )?;
            }
            let entries = members
                .iter()
                .map(|member| roots[member.as_str()])
                .collect::<Vec<_>>();
            self.bind_unordered_lookahead(
                self.rules[name].0,
                grammar,
                members.iter().map(|member| member.as_str()),
                entries.iter().copied(),
                remaining,
            )?;
            if let Some((group, _)) = name.rsplit_once('.') {
                self.bind_mixed_nullable_operands(
                    group,
                    self.rules[name].0,
                    members.iter().map(|member| member.as_str()),
                    remaining,
                )?;
            }
            self.bind_nullable_member_openings(&frontiers[0], &entries);
            if grammar.profile == crate::grammar::Profile::NativeV82 {
                for &member in &frontiers[0].completed {
                    analysis_charge(remaining)?;
                    self.bind_nullable_unordered_member(members[member]);
                }
            }
            self.decisions.insert(
                format!("@unordered-compact/{name}"),
                super::Decision {
                    entries,
                    exit: None,
                },
            );
        }
        Ok(())
    }

    pub(crate) fn unordered_repeat_opening<'p>(
        &self,
        path: &'p str,
    ) -> Option<(&'p str, &BTreeSet<PredictionSymbol>)> {
        let name = path.strip_prefix("rule/")?;
        if name.contains('/') {
            return None;
        }
        let group = unordered::lowered_member_group(name)?;
        let opening = self
            .first_guards
            .get(&format!("@unordered-repeat/{path}"))?;
        Some((group, opening))
    }

    pub(crate) fn has_unordered_repeat_openings(&self) -> bool {
        self.first_guards
            .range::<str, _>((
                std::ops::Bound::Included("@unordered-repeat/"),
                std::ops::Bound::Unbounded,
            ))
            .next()
            .is_some_and(|(path, _)| path.starts_with("@unordered-repeat/"))
    }

    pub(crate) fn extend_unordered_member_recovery(
        &self,
        call_path: &str,
        follow: &mut BTreeSet<PredictionSymbol>,
        remaining: &mut Option<usize>,
    ) -> Result<(), String> {
        let Some(group) = call_path
            .split('/')
            .nth(1)
            .and_then(unordered::member_group)
        else {
            return Ok(());
        };
        if let Some(symbols) = self
            .first_guards
            .get(&format!("@unordered-recovery/{group}"))
        {
            // Rule recovery can synchronize at the loop's original member
            // starts. Eligibility is checked when the group resumes.
            for symbol in symbols {
                charge(remaining)?;
                follow.insert(symbol.clone());
            }
        }
        Ok(())
    }

    fn branching_member_frontiers(
        &self,
        members: &[&String],
        remaining: &mut usize,
        allow_nullable: bool,
    ) -> Result<Option<(Vec<MemberFrontier>, bool)>, String> {
        let mut entries = BTreeSet::new();
        let mut stops = BTreeMap::new();
        for (alternative, name) in members.iter().enumerate() {
            let (start, stop) = self.rules[*name];
            entries.insert(AnalysisConfiguration {
                state: start,
                alternative,
                calls: Vec::new(),
            });
            stops.insert(stop, alternative);
        }
        // Initial empty returns have their own declaration-order policy.
        // Other frontiers retain normal completion and longer matches.
        let mut known = BTreeMap::new();
        let mut pending = VecDeque::from([(0, entries)]);
        let mut frontiers = vec![MemberFrontier::default()];
        let mut completed_members = BTreeSet::new();
        let mut has_tie = false;
        while let Some((index, entries)) = pending.pop_front() {
            analysis_charge(remaining)?;
            if let Some(first) = entries.first()
                && index != 0
                && entries
                    .iter()
                    .all(|entry| entry.alternative == first.alternative)
            {
                frontiers[index].completed.insert(first.alternative);
                completed_members.insert(first.alternative);
                continue;
            }
            let (returned, tokens) = self.unordered_member_frontier(entries, remaining)?;
            let completed: BTreeSet<_> = returned
                .iter()
                .filter_map(|stop| stops.get(stop))
                .copied()
                .collect();
            if index == 0 && !completed.is_empty() {
                if !allow_nullable {
                    return Ok(None);
                }
                for (symbol, rows) in &tokens {
                    let mut consuming = BTreeSet::new();
                    for row in rows {
                        analysis_charge(remaining)?;
                        if completed.contains(&row.alternative) {
                            frontiers[0]
                                .nullable_first
                                .entry(row.alternative)
                                .or_default()
                                .insert(symbol.clone());
                        } else {
                            consuming.insert(row.alternative);
                        }
                    }
                    if !consuming.is_empty() {
                        frontiers[0]
                            .consuming_first
                            .insert(symbol.clone(), consuming.len());
                    }
                }
            }
            has_tie |= completed.len() > 1;
            completed_members.extend(&completed);
            for (symbol, mut rows) in tokens {
                rows.retain(|row| !completed.contains(&row.alternative));
                if rows.is_empty() {
                    continue;
                }
                if symbol == PredictionSymbol::End {
                    return Ok(None);
                }
                analysis_charge(remaining)?;
                // Equal local configurations have identical future decisions
                // regardless of how many times the input crossed a repeat.
                let target = if let Some(&target) = known.get(&rows) {
                    target
                } else {
                    let target = frontiers.len();
                    frontiers.push(MemberFrontier::default());
                    known.insert(rows.clone(), target);
                    pending.push_back((target, rows));
                    target
                };
                frontiers[index].transitions.insert(symbol, target);
            }
            frontiers[index].completed = completed;
        }
        Ok((completed_members.len() == members.len()).then_some((frontiers, has_tie)))
    }

    fn bind_member_frontiers<'a>(
        &mut self,
        members: &[&'a String],
        frontiers: &[MemberFrontier],
        remaining: &mut usize,
    ) -> Result<MemberRoots<'a>, String> {
        let mut incoming = vec![Vec::new(); frontiers.len()];
        for (state, frontier) in frontiers.iter().enumerate() {
            for &target in frontier.transitions.values() {
                analysis_charge(remaining)?;
                incoming[target].push(state);
            }
        }
        let mut roots = BTreeMap::new();
        for (alternative, member) in members.iter().enumerate() {
            let mut live = BTreeSet::new();
            let mut pending = Vec::new();
            for (state, frontier) in frontiers.iter().enumerate() {
                analysis_charge(remaining)?;
                if frontier.completed.contains(&alternative) {
                    live.insert(state);
                    pending.push(state);
                }
            }
            while let Some(state) = pending.pop() {
                for &parent in &incoming[state] {
                    analysis_charge(remaining)?;
                    if live.insert(parent) {
                        pending.push(parent);
                    }
                }
            }
            // Keep only routes that can select this member. Other routes
            // must not read further when that sibling is already used.
            let mut bound = BTreeMap::new();
            for &state in &live {
                analysis_charge(remaining)?;
                let id = self.state()?;
                self.states[id].accepting = frontiers[state].completed.contains(&alternative);
                bound.insert(state, id);
            }
            for (&state, &id) in &bound {
                for (symbol, target) in &frontiers[state].transitions {
                    analysis_charge(remaining)?;
                    if let Some(&next) = bound.get(target) {
                        self.states[id]
                            .edges
                            .push(Edge::Token(symbol.clone(), next));
                    }
                }
            }
            let root = *bound
                .get(&0)
                .ok_or("Unreachable unordered member selection")?;
            roots.insert(member.as_str(), root);
        }
        Ok(roots)
    }

    fn unordered_completion_overlap(
        &self,
        (entry, required): (&str, &str),
        entry_end: (usize, usize),
        (prefix, members): (&[PredictionSymbol], &[&str]),
        words: &BTreeMap<&str, MemberTokens>,
        remaining: &mut usize,
    ) -> Result<Option<Vec<CompletionFrontier>>, String> {
        let mut root = CompletionPositions::from([(
            CompletionRoute {
                member: 0,
                stop: None,
            },
            self.unordered_exit_positions(entry, required),
        )]);
        for (index, member) in members.iter().enumerate().skip(1) {
            let (start, stop) = self.rules[*member];
            let mut positions = Positions::from([(start, Vec::new())]);
            for symbol in prefix {
                let (mut tokens, seen) =
                    self.prefix_frontier(positions, entry_end, Some(stop), false, remaining)?;
                if !self.prefix_predicates_covered(seen, stop, remaining)? {
                    return Ok(None);
                }
                let Some(next) = tokens.remove(symbol) else {
                    return Ok(None);
                };
                positions = next;
            }
            root.insert(
                CompletionRoute {
                    member: index,
                    stop: Some(stop),
                },
                positions,
            );
        }
        let mut starts = BTreeMap::<_, CompletionPositions>::new();
        for (&name, word) in words {
            analysis_charge(remaining)?;
            let (start, stop) = self.rules[name];
            let (mut tokens, seen) = self.prefix_frontier(
                [(start, Vec::new())],
                entry_end,
                Some(stop),
                false,
                remaining,
            )?;
            if !self.prefix_predicates_covered(seen, stop, remaining)? {
                return Ok(None);
            }
            let Some(positions) = tokens.remove(&word.tokens[0]) else {
                return Ok(None);
            };
            // These routes describe what can follow the short member.
            // The eventual selection still belongs to the short member.
            starts.entry(word.tokens[0].clone()).or_default().insert(
                CompletionRoute {
                    member: 0,
                    stop: Some(stop),
                },
                positions,
            );
        }
        let (continuations, exit_positions) =
            self.unordered_exit_frontier((entry, required), entry_end, remaining)?;
        let completion = self.unordered_completion_tokens(
            self.rules[entry],
            entry_end,
            (&continuations, &exit_positions),
            remaining,
        )?;
        self.completion_frontiers(
            root,
            members.len(),
            entry_end,
            CompletionContinuation::Unordered(&completion),
            starts,
            remaining,
        )
    }

    fn completion_frontiers(
        &self,
        root: CompletionPositions,
        member_count: usize,
        entry_end: (usize, usize),
        completion: CompletionContinuation<'_>,
        mut starts: BTreeMap<PredictionSymbol, CompletionPositions>,
        remaining: &mut usize,
    ) -> Result<Option<Vec<CompletionFrontier>>, String> {
        let lookahead = match completion {
            CompletionContinuation::Optional { lookahead, .. } => lookahead,
            _ => None,
        };
        let mut known = BTreeMap::from([((root.clone(), 0), 0)]);
        let mut pending = VecDeque::from([(0, root, 0)]);
        let mut frontiers = vec![CompletionFrontier::new()];
        let mut winners = BTreeSet::new();
        while let Some((index, candidates, depth)) = pending.pop_front() {
            analysis_charge(remaining)?;
            let mut transitions = BTreeMap::<_, CompletionPositions>::new();
            for (route, positions) in candidates {
                let stop = route.stop;
                let (mut tokens, seen) =
                    self.prefix_frontier(positions, entry_end, stop, false, remaining)?;
                if let Some(stop) = stop {
                    let completes = seen.contains(&(stop, Vec::new()));
                    if !self.prefix_predicates_covered(seen, stop, remaining)? {
                        return Ok(None);
                    }
                    if completes {
                        let unordered_follow = match completion {
                            CompletionContinuation::Disjoint => return Ok(None),
                            CompletionContinuation::Optional { .. } if index == 0 => {
                                return Ok(None);
                            }
                            CompletionContinuation::Optional { member_end, .. }
                                if stop == member_end =>
                            {
                                tokens
                                    .entry(PredictionSymbol::End)
                                    .or_default()
                                    .insert((member_end, Vec::new()));
                                None
                            }
                            CompletionContinuation::Optional {
                                follow, member_end, ..
                            } => {
                                // Retain this branch after an overlapping
                                // continuation token, stopping at the
                                // enclosing member's own return.
                                let continued = CompletionRoute {
                                    member: route.member,
                                    stop: Some(member_end),
                                };
                                for (symbol, positions) in follow {
                                    analysis_charge(remaining)?;
                                    transitions
                                        .entry(symbol.clone())
                                        .or_default()
                                        .entry(continued)
                                        .or_default()
                                        .extend(positions.iter().cloned());
                                }
                                None
                            }
                            CompletionContinuation::Unordered(follow) => Some(follow),
                        };
                        if let Some(follow) = unordered_follow {
                            // A complete member can be confirmed by the
                            // next member or by leaving the group.
                            for (symbol, positions) in follow {
                                analysis_charge(remaining)?;
                                tokens
                                    .entry(symbol.clone())
                                    .or_default()
                                    .extend(positions.iter().cloned());
                            }
                        }
                    }
                }
                for (symbol, positions) in tokens {
                    analysis_charge(remaining)?;
                    transitions
                        .entry(symbol)
                        .or_default()
                        .entry(route)
                        .or_default()
                        .extend(positions);
                }
            }
            if index == 0 {
                for (symbol, routes) in std::mem::take(&mut starts) {
                    analysis_charge(remaining)?;
                    transitions.entry(symbol).or_default().extend(routes);
                }
            }
            for (symbol, next) in transitions {
                analysis_charge(remaining)?;
                let mut members = BTreeSet::new();
                for route in next.keys() {
                    analysis_charge(remaining)?;
                    members.insert(route.member);
                }
                // At a fixed cutoff the remaining branches are tried in
                // declaration order. Otherwise equivalent frontiers can
                // share a state regardless of their distance from the root.
                let depth = lookahead.map_or(0, |_| depth + 1);
                let target = if members.len() == 1
                    || lookahead == Some(depth)
                    || (matches!(completion, CompletionContinuation::Unordered(_))
                        && next
                            .keys()
                            .any(|route| route.member == 0 && route.stop.is_some())
                        && self.completion_tie_reaches_group(&next, entry_end, remaining)?)
                {
                    winners.extend(members.iter().copied());
                    CompletionTarget::Members(members)
                } else {
                    if symbol == PredictionSymbol::End {
                        return Ok(None);
                    }
                    let key = (next, depth);
                    let target = if let Some(&target) = known.get(&key) {
                        target
                    } else {
                        let target = frontiers.len();
                        known.insert(key.clone(), target);
                        pending.push_back((target, key.0, depth));
                        frontiers.push(CompletionFrontier::new());
                        target
                    };
                    CompletionTarget::Pending(target)
                };
                frontiers[index].insert(symbol, target);
            }
        }
        Ok((winners.len() == member_count).then_some(frontiers))
    }

    fn completion_tie_reaches_group(
        &self,
        candidates: &CompletionPositions,
        entry_end: (usize, usize),
        remaining: &mut usize,
    ) -> Result<bool, String> {
        // Preserve each choice when its local route can already return to
        // the group. The selected member handles optional tails afterward.
        for (route, positions) in candidates {
            let Some(stop) = route.stop else {
                continue;
            };
            let (_, seen) = self.prefix_frontier(
                positions.iter().cloned(),
                entry_end,
                Some(stop),
                false,
                remaining,
            )?;
            if !seen.contains(&(stop, Vec::new()))
                || !self.prefix_predicates_covered(seen, stop, remaining)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn bind_completion_prefix(
        &mut self,
        prefix: &[PredictionSymbol],
        frontiers: &[CompletionFrontier],
        member: Option<usize>,
        remaining: &mut usize,
    ) -> Result<usize, String> {
        let mut predecessors = vec![Vec::new(); frontiers.len()];
        let mut live = BTreeSet::new();
        let mut pending = VecDeque::new();
        let accepts = |target: &CompletionTarget| {
            matches!(target, CompletionTarget::Members(candidates)
                if member.is_none_or(|member| candidates.contains(&member)))
        };
        for (index, frontier) in frontiers.iter().enumerate() {
            for target in frontier.values() {
                analysis_charge(remaining)?;
                if let CompletionTarget::Pending(next) = target {
                    predecessors[*next].push(index);
                } else if accepts(target) && live.insert(index) {
                    pending.push_back(index);
                }
            }
        }
        while let Some(index) = pending.pop_front() {
            for &prior in &predecessors[index] {
                analysis_charge(remaining)?;
                if live.insert(prior) {
                    pending.push_back(prior);
                }
            }
        }
        let root = self.state()?;
        let accepted = self.state()?;
        self.states[accepted].accepting = true;
        let mut nodes = BTreeMap::from([(0, root)]);
        for &index in &live {
            if index != 0 {
                nodes.insert(index, self.state()?);
            }
        }
        for (&index, &node) in &nodes {
            for (symbol, target) in &frontiers[index] {
                analysis_charge(remaining)?;
                let next = match target {
                    CompletionTarget::Pending(next) if live.contains(next) => nodes[next],
                    target if accepts(target) => accepted,
                    _ => continue,
                };
                self.states[node]
                    .edges
                    .push(Edge::Token(symbol.clone(), next));
            }
        }
        self.prepend_member_tokens(prefix, root, remaining)
    }

    fn bind_linear_member_prefix(
        &mut self,
        prefix: &[PredictionSymbol],
        following: Option<&BTreeSet<PredictionSymbol>>,
        remaining: &mut usize,
    ) -> Result<usize, String> {
        let mut target = self.state()?;
        self.states[target].accepting = true;
        if let Some(following) = following {
            let state = self.state()?;
            for symbol in following {
                analysis_charge(remaining)?;
                self.states[state]
                    .edges
                    .push(Edge::Token(symbol.clone(), target));
            }
            target = state;
        }
        self.prepend_member_tokens(prefix, target, remaining)
    }

    fn prepend_member_tokens(
        &mut self,
        prefix: &[PredictionSymbol],
        mut target: usize,
        remaining: &mut usize,
    ) -> Result<usize, String> {
        for symbol in prefix.iter().rev() {
            analysis_charge(remaining)?;
            let state = self.state()?;
            self.states[state]
                .edges
                .push(Edge::Token(symbol.clone(), target));
            target = state;
        }
        Ok(target)
    }

    pub(super) fn select_unordered_member(
        &self,
        first: usize,
        depth: usize,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        let selection = self
            .decisions
            .get(&selection_path(first))
            .ok_or("Missing unordered member selection")?;
        self.select_available_members(
            selection,
            |_| true,
            (
                first,
                depth,
                self.decisions
                    .contains_key(&checked_member_selection_path(first)),
            ),
            input,
            remaining,
        )
    }

    pub(crate) fn select_compact_branching_member(
        &self,
        name: &str,
        available: &BTreeSet<usize>,
        required: &BTreeSet<usize>,
        (depth, recovery): (usize, bool),
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        let selection = self
            .decisions
            .get(&format!("@unordered-compact/{name}"))
            .ok_or("Missing compact unordered member selection")?;
        let first = self.rules[name].0;
        if self
            .decisions
            .contains_key(&mixed_backtracking_operands(first))
        {
            return self.select_available_members(
                selection,
                |index| available.contains(&index),
                (
                    first,
                    depth,
                    recovery
                        && self
                            .decisions
                            .contains_key(&checked_member_selection_path(first)),
                ),
                input,
                remaining,
            );
        }
        let mut first_nullable = None;
        let mut consuming_required = false;
        for &index in available {
            charge(remaining)?;
            let root = selection.entries[index];
            if self.states[root].accepting {
                first_nullable.get_or_insert(index);
            } else if required.contains(&index) {
                consuming_required = true;
            }
        }
        if let Some(nullable) = first_nullable {
            let symbol = runtime_work_read(input, remaining, "nullable unordered member")?;
            if let Some(symbol) = symbol {
                for &index in available {
                    charge(remaining)?;
                    let root = selection.entries[index];
                    let state = &self.states[root];
                    let mut matches = self
                        .first_guards
                        .get(&format!("@unordered-nullable-first/{root}"))
                        .is_some_and(|first| first.contains(&symbol));
                    for edge in &state.edges {
                        charge(remaining)?;
                        matches |= matches!(edge, Edge::Token(token, _) if *token == symbol);
                    }
                    if matches {
                        return Ok(Some(index.min(nullable)));
                    }
                }
            }
            return Ok((!consuming_required).then_some(nullable));
        }
        self.select_available_members(
            selection,
            |index| available.contains(&index),
            (
                self.rules[name].0,
                depth,
                recovery && self.unordered_checks_exit(name),
            ),
            input,
            remaining,
        )
    }

    fn collect_unordered_competing_openings(
        &self,
        member: &str,
        competing: &mut BTreeSet<PredictionSymbol>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if let Some((root, _)) = self.unordered_member_continuation(member) {
            for edge in &self.states[root].edges {
                analysis_charge(remaining)?;
                if let Edge::Token(symbol, target) = edge
                    && !self.states[*target].accepting
                {
                    competing.insert(symbol.clone());
                }
            }
        }
        Ok(())
    }

    fn bind_compact_used_suffix_check<'a>(
        &mut self,
        name: &str,
        members: impl ExactSizeIterator<Item = &'a str>,
        lookahead: Option<u32>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if self.requires_used_suffix_check(members, lookahead, 0, remaining)? {
            self.decisions.insert(
                format!("@unordered-used-suffix/{name}/recovery"),
                super::Decision {
                    entries: vec![self.rules[name].0],
                    exit: None,
                },
            );
        }
        Ok(())
    }

    fn requires_used_suffix_check<'a>(
        &self,
        members: impl ExactSizeIterator<Item = &'a str>,
        lookahead: Option<u32>,
        completion_states: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        if lookahead == Some(1) {
            return Ok(false);
        }
        // Xtext uses a prediction table at ten states. Count the entry,
        // the exit, each member outcome, and the states that still admit
        // both a member and the suffix. Follow a single path to bound the
        // size. Repeated positions at different depths represent the
        // unfolding of a shared repetition. The state at the token limit
        // can still decide whether the member is eligible.
        let needed = MIN_TABLE_STATES
            .saturating_sub(
                members
                    .len()
                    .saturating_add(2)
                    .saturating_add(completion_states),
            )
            .max(1);
        for member in members {
            analysis_charge(remaining)?;
            let Some((root, _)) = self.unordered_member_continuation(member) else {
                continue;
            };
            let splits = self
                .decisions
                .get(&format!("@unordered-continuation-splits/{root}/recovery"))
                .map_or(&[][..], |decision| decision.entries.as_slice());
            let start = (root, 0usize, 0usize, false);
            let mut pending = VecDeque::from([start]);
            let mut seen = BTreeSet::from([start]);
            while let Some((state, depth, mut extra_outcomes, mut prior_split)) =
                pending.pop_front()
            {
                analysis_charge(remaining)?;
                if lookahead.is_some_and(|limit| depth == limit as usize) {
                    continue;
                }
                if splits.binary_search(&state).is_ok() {
                    // Separate transitions to the member and exit allocate
                    // another two states before duplicate outcomes are merged.
                    extra_outcomes += if prior_split { 2 } else { 0 };
                    prior_split = true;
                    if depth + extra_outcomes >= needed {
                        return Ok(true);
                    }
                }
                let next_depth = depth + 1;
                for edge in &self.states[state].edges {
                    analysis_charge(remaining)?;
                    let Edge::Token(_, target) = edge else {
                        return Err("Invalid unordered continuation state".into());
                    };
                    let next = (*target, next_depth, extra_outcomes, prior_split);
                    if self.states[*target].accepting || !seen.insert(next) {
                        continue;
                    }
                    if next_depth + extra_outcomes >= needed {
                        return Ok(true);
                    }
                    pending.push_back(next);
                }
            }
        }
        Ok(false)
    }

    pub(crate) fn unordered_subset_suffix(
        &self,
        name: &str,
        available: bool,
    ) -> Option<(&[usize], u32)> {
        let availability = if available { "available" } else { "used" };
        let entries = &self
            .decisions
            .get(&format!(
                "@unordered-subset-{availability}-suffix/{name}/recovery"
            ))?
            .entries;
        let (&first, roots) = entries.split_first()?;
        Some((roots, self.states[first].lookahead?.tokens.get()))
    }

    pub(crate) fn compact_unordered_checks_used_suffix(&self, name: &str) -> bool {
        self.decisions
            .contains_key(&format!("@unordered-used-suffix/{name}/recovery"))
    }

    fn bind_unordered_exit_check(&mut self, name: &str) {
        self.decisions.insert(
            format!("@unordered-check-exit/{name}/recovery"),
            super::Decision {
                entries: vec![self.rules[name].0],
                exit: None,
            },
        );
    }

    fn bind_unordered_nullable_exit_check(&mut self, name: &str) {
        self.decisions.insert(
            format!("@unordered-check-nullable-exit/{name}/recovery"),
            super::Decision {
                entries: vec![self.rules[name].0],
                exit: None,
            },
        );
    }

    pub(crate) fn unordered_checks_exit(&self, name: &str) -> bool {
        self.decisions
            .contains_key(&format!("@unordered-check-exit/{name}/recovery"))
    }

    pub(crate) fn unordered_checks_nullable_exit(&self, name: &str) -> bool {
        self.decisions
            .contains_key(&format!("@unordered-check-nullable-exit/{name}/recovery"))
    }

    pub(crate) fn unordered_checks_mixed_nullable_exit(&self, group: &str) -> bool {
        self.decisions
            .contains_key(&format!("@unordered-mixed-nullable-exit/{group}/recovery"))
    }

    pub(crate) fn mixed_backtracking_reads_after(
        &self,
        group: &str,
        symbol: &PredictionSymbol,
    ) -> Option<bool> {
        self.first_guards
            .get(&mixed_backtracking_openings(group))
            .map(|tokens| tokens.contains(symbol))
    }

    pub(crate) fn mixed_backtracking_starts_caller(
        &self,
        group: &str,
        symbol: &PredictionSymbol,
    ) -> bool {
        self.first_guards
            .get(&mixed_backtracking_exit(group))
            .is_some_and(|tokens| tokens.contains(symbol))
    }

    pub(crate) fn unordered_allows_mixed_nullable_inline_exit(&self, name: &str) -> bool {
        unordered::state_group(name).is_some_and(|group| {
            self.decisions.contains_key(&format!(
                "@unordered-mixed-nullable-inline-exit/{group}/recovery"
            ))
        })
    }

    pub(super) fn bind_nullable_unordered_member(&mut self, name: &str) {
        self.decisions.insert(
            format!("@unordered-nullable-member/{name}/recovery"),
            super::Decision {
                entries: vec![self.rules[name].0],
                exit: None,
            },
        );
    }

    pub(crate) fn committed_nullable_member_option(&self, path: &str) -> Option<&PredictionSymbol> {
        let (name, _) = path.strip_prefix("rule/")?.split_once('/')?;
        if !unordered::member_rule(name) || !self.has_committed_nullable_member(name) {
            return None;
        }
        let [body, exit] = self
            .decisions
            .get(&format!("{path}/repeat"))?
            .entries
            .as_slice()
        else {
            return None;
        };
        let [Edge::Token(symbol, done)] = self.states[*body].edges.as_slice() else {
            return None;
        };
        matches!(self.states[*done].edges.as_slice(), [Edge::Epsilon(end)] if end == exit)
            .then_some(symbol)
    }

    fn has_committed_nullable_member(&self, name: &str) -> bool {
        self.decisions
            .contains_key(&format!("@unordered-nullable-member/{name}/recovery"))
    }

    pub(crate) fn unordered_checks_entry_lookahead(&self, name: &str) -> bool {
        let Some(group) = unordered::state_group(name) else {
            return false;
        };
        self.decisions
            .get(&format!("@unordered-group-lookahead/{group}/recovery"))
            .zip(self.decisions.get(&format!("rule/{name}/choice")))
            .is_some_and(|(group, choice)| group.entries.first() == choice.entries.first())
    }

    pub(crate) fn unordered_checks_group_lookahead(&self, group: &str) -> bool {
        self.decisions
            .contains_key(&format!("@unordered-group-lookahead/{group}/recovery"))
    }

    pub(crate) fn unordered_group_exit_prefix(&self, name: &str) -> Option<usize> {
        let group = unordered::state_group(name)?;
        if !self.unordered_checks_group_lookahead(group) {
            return None;
        }
        self.unordered_checked_exit_prefix(group)
    }

    pub(crate) fn unordered_membership_exit_prefix(&self, name: &str) -> Option<usize> {
        if self.is_required_unordered_entry(name) {
            return None;
        }
        let group = unordered::state_group(name)?;
        self.decisions
            .get(&format!("@unordered-membership-exit/{group}/recovery"))
            .and_then(|decision| decision.entries.first().copied())
    }

    pub(crate) fn unordered_has_inline_membership_check(&self, name: &str) -> bool {
        !self.is_required_unordered_entry(name)
            && unordered::state_group(name).is_some_and(|group| {
                self.decisions
                    .contains_key(&format!("@unordered-inline-membership/{group}/recovery"))
                    || (self.unordered_allows_mixed_nullable_inline_exit(name)
                        && self
                            .first_guards
                            .contains_key(&mixed_backtracking_openings(group)))
            })
    }

    pub(crate) fn compact_unordered_lookahead(&self, name: &str) -> Option<u32> {
        let &(start, _) = self.rules.get(name)?;
        self.states[start].lookahead.map(|limit| limit.tokens.get())
    }

    pub(crate) fn compact_unordered_reserves_opening(
        &self,
        name: &str,
        opening: &PredictionSymbol,
    ) -> bool {
        self.first_guards
            .get(&format!("@unordered-compact-suffix/{name}"))
            .is_some_and(|openings| openings.contains(opening))
    }

    pub(crate) fn compact_unordered_suffix_matches(
        &self,
        name: &str,
        entry: &str,
        symbols: impl IntoIterator<Item = PredictionSymbol>,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let entry_end = self.entry_end_of_input(entry)?;
        let base = name.strip_suffix("-required").unwrap_or(name);
        let mut pending = VecDeque::from([(self.rules[base].1, Vec::new())]);
        if let Some(&(_, stop)) = self.rules.get(&format!("{base}-required")) {
            pending.push_back((stop, Vec::new()));
        }
        for symbol in symbols {
            let mut next = Positions::new();
            self.visit_continuation_tokens(
                pending,
                Some(entry_end),
                remaining,
                None,
                false,
                |token, target, returns| {
                    if *token == symbol
                        && let Some(target) = target
                    {
                        next.insert((target, returns.to_vec()));
                    }
                },
            )?;
            if next.is_empty() {
                return Ok(false);
            }
            pending = next.into_iter().collect();
        }
        Ok(true)
    }

    fn probe_mixed_optional_operands(
        &self,
        options: &super::Decision,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<bool, String> {
        for &root in &options.entries {
            let repeats = self.states[root].continuation_guard
                == Some(super::ContinuationGuard::OptionalOperandRepeat);
            loop {
                let checkpoint = input.checkpoint()?;
                match self.read_mixed_option(root, input, remaining, depth)? {
                    OptionalMatch::Absent => {
                        input.rewind(checkpoint)?;
                        break;
                    }
                    // Entering the option commits the probe to its remaining syntax.
                    OptionalMatch::Incomplete => return Ok(false),
                    OptionalMatch::Complete if !repeats => break,
                    OptionalMatch::Complete => {}
                }
            }
        }
        Ok(true)
    }

    fn read_mixed_option(
        &self,
        root: usize,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<OptionalMatch, String> {
        if self.states[root].edges.is_empty() {
            let path = mixed_optional_completion(root);
            let entries = self
                .decisions
                .get(&path)
                .ok_or("Missing optional unordered completion plan")?
                .entries
                .as_slice();
            let position = input.checkpoint()?;
            let (entry, stop, started) = match entries {
                [entry, stop] => {
                    let symbol = runtime_work_read(
                        input,
                        remaining,
                        "optional unordered completion opening",
                    )?;
                    (
                        *entry,
                        *stop,
                        symbol.is_some_and(|token| self.first_guards[&path].contains(&token)),
                    )
                }
                [entry, stop, prefix] => (
                    *entry,
                    *stop,
                    matches!(
                        self.read_mixed_option_tokens(*prefix, input, remaining)?,
                        OptionalMatch::Complete
                    ),
                ),
                [body, stop, prefixes @ ..] if prefixes.len() > 1 => {
                    if self
                        .decisions
                        .contains_key(&mixed_ordered_optional_probe(root))
                    {
                        return Ok(
                            if self
                                .match_ordered_optional_choice(
                                    self.optional_choice_entries(*body),
                                    *stop,
                                    input,
                                    remaining,
                                    depth,
                                )?
                                .is_some()
                            {
                                OptionalMatch::Complete
                            } else {
                                OptionalMatch::Absent
                            },
                        );
                    }
                    let branches = &self.states[*body].edges;
                    if branches.len() != prefixes.len() {
                        return Err("Optional choice prefix count differs from its branches".into());
                    }
                    let mut candidates = Vec::new();
                    for (branch, &prefix) in branches.iter().zip(prefixes) {
                        charge(remaining)?;
                        let Edge::Epsilon(entry) = branch else {
                            return Err("Invalid optional choice branch".into());
                        };
                        if matches!(
                            self.read_mixed_option_tokens(prefix, input, remaining)?,
                            OptionalMatch::Complete
                        ) {
                            candidates.push(*entry);
                        }
                        input.rewind(position)?;
                    }
                    match candidates.as_slice() {
                        [] => return Ok(OptionalMatch::Absent),
                        [entry] => (*entry, *stop, true),
                        _ => {
                            return Ok(
                                if self
                                    .match_ordered_optional_choice(
                                        candidates, *stop, input, remaining, depth,
                                    )?
                                    .is_some()
                                {
                                    OptionalMatch::Complete
                                } else {
                                    OptionalMatch::Absent
                                },
                            );
                        }
                    }
                }
                _ => return Err("Invalid optional unordered completion plan".into()),
            };
            if !started {
                return Ok(OptionalMatch::Absent);
            }
            // The prefix selects an alternative. Check the whole operand
            // from its original position under the active token policies.
            input.rewind(position)?;
            let depth = depth
                .checked_add(1)
                .filter(|depth| *depth <= self.call_depth())
                .ok_or("Parser prediction call depth exceeded")?;
            let matched = self.match_backtracking_operand(
                (entry, stop),
                super::CompletionProductivity::MustConsumeSourceToken,
                input,
                remaining,
                depth,
            )?;
            return Ok(if matched {
                OptionalMatch::Complete
            } else {
                OptionalMatch::Incomplete
            });
        }
        self.read_mixed_option_tokens(root, input, remaining)
    }

    fn read_mixed_option_tokens(
        &self,
        mut state: usize,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<OptionalMatch, String> {
        while !self.states[state].accepting {
            let symbol = runtime_work_read(input, remaining, "optional unordered operand")?;
            let mut target = None;
            for edge in &self.states[state].edges {
                charge(remaining)?;
                if let Edge::Token(token, next) = edge
                    && symbol.as_ref() == Some(token)
                {
                    target = Some(*next);
                    break;
                }
            }
            let Some(next) = target else {
                return Ok(
                    if self.states[state].continuation_guard
                        == Some(super::ContinuationGuard::OptionalOperandCommit)
                    {
                        OptionalMatch::Incomplete
                    } else {
                        OptionalMatch::Absent
                    },
                );
            };
            state = next;
        }
        Ok(OptionalMatch::Complete)
    }

    pub(super) fn mixed_optional_body_root(&self, body: usize) -> Option<usize> {
        self.decisions
            .get(&mixed_optional_body(body))
            .and_then(|decision| decision.entries.first().copied())
    }

    pub(super) fn mixed_optional_choice_stop(&self, first: usize) -> Option<usize> {
        self.decisions
            .get(&mixed_ordered_optional_choice(first))
            .and_then(|decision| decision.entries.first().copied())
    }

    pub(super) fn select_mixed_optional_choice(
        &self,
        branches: impl IntoIterator<Item = usize>,
        stop: usize,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<Option<usize>, String> {
        let position = input.checkpoint()?;
        let mark = input.lookahead_mark();
        let selected = self.match_ordered_optional_choice(branches, stop, input, remaining, depth);
        input.rewind(position)?;
        if let Some(mark) = mark {
            input.restore_lookahead(mark);
        }
        selected
    }

    fn match_ordered_optional_choice(
        &self,
        branches: impl IntoIterator<Item = usize>,
        stop: usize,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<Option<usize>, String> {
        let depth = depth
            .checked_add(1)
            .filter(|depth| *depth <= self.call_depth())
            .ok_or("Parser prediction call depth exceeded")?;
        let position = input.checkpoint()?;
        for (index, entry) in branches.into_iter().enumerate() {
            charge(remaining)?;
            if self.match_backtracking_operand(
                (entry, stop),
                super::CompletionProductivity::MustConsumeSourceToken,
                input,
                remaining,
                depth,
            )? {
                return Ok(Some(index));
            }
            input.rewind(position)?;
        }
        Ok(None)
    }

    fn optional_choice_entries(&self, body: usize) -> impl Iterator<Item = usize> + '_ {
        self.states[body]
            .edges
            .iter()
            .filter_map(|edge| match edge {
                Edge::Epsilon(entry) => Some(*entry),
                _ => None,
            })
    }

    pub(super) fn matches_mixed_optional_body(
        &self,
        root: usize,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        depth: usize,
    ) -> Result<bool, String> {
        if self.states[root].edges.is_empty()
            && let Some(plan) = self.decisions.get(&mixed_optional_completion(root))
            && let [body, stop, prefixes @ ..] = plan.entries.as_slice()
            && prefixes.len() > 1
        {
            // A committed model parse retries the authored alternatives
            // in order, even if the member probe chose a longer branch.
            return Ok(self
                .select_mixed_optional_choice(
                    self.optional_choice_entries(*body),
                    *stop,
                    input,
                    remaining,
                    depth,
                )?
                .is_some());
        }
        let checkpoint = input.checkpoint()?;
        let mark = input.lookahead_mark();
        let result = self.read_mixed_option(root, input, remaining, depth);
        input.rewind(checkpoint)?;
        if let Some(mark) = mark {
            input.restore_lookahead(mark);
        }
        Ok(matches!(result?, OptionalMatch::Complete))
    }

    fn select_available_members(
        &self,
        selection: &super::Decision,
        available: impl Fn(usize) -> bool,
        (first, depth, checked_exit): (usize, usize, bool),
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        if let Some(operands) = self.decisions.get(&mixed_backtracking_operands(first)) {
            let checkpoint = input.checkpoint()?;
            let symbol = runtime_work_read(input, remaining, "nullable unordered backtracking");
            input.rewind(checkpoint)?;
            let Some(symbol) = symbol? else {
                return Ok(None);
            };
            let competing_opening =
                self.first_guards[&mixed_backtracking_openings(first)].contains(&symbol);
            let caller_opening =
                self.first_guards[&mixed_backtracking_exit(first)].contains(&symbol);
            let mark = input.lookahead_mark();
            for (index, &root) in selection.entries.iter().enumerate() {
                charge(remaining)?;
                if !available(index) {
                    continue;
                }
                let state = &self.states[root];
                let [start, stop] = operands
                    .entries
                    .get(index * 2..index * 2 + 2)
                    .ok_or("Missing mixed unordered member operand")?
                else {
                    return Err("Invalid mixed unordered member operand".into());
                };
                if state.accepting
                    && (competing_opening
                        && self.decisions.contains_key(&mixed_empty_operand(*start))
                        || self
                            .first_guards
                            .get(&format!("@unordered-nullable-first/{root}"))
                            .is_some_and(|tokens| tokens.contains(&symbol)))
                {
                    if !competing_opening {
                        return Ok(Some(index));
                    }
                    if let Some(options) = self.decisions.get(&mixed_optional_operands(*start)) {
                        let probe =
                            self.probe_mixed_optional_operands(options, input, remaining, depth);
                        input.rewind(checkpoint)?;
                        if let Some(mark) = mark {
                            input.restore_lookahead(mark);
                        }
                        if !probe? {
                            continue;
                        }
                    }
                    return Ok(Some(index));
                }
                let mut matches = false;
                for edge in &state.edges {
                    charge(remaining)?;
                    matches |= matches!(edge, Edge::Token(token, _) if *token == symbol);
                }
                if matches {
                    if !competing_opening {
                        return Ok(Some(index));
                    }
                    let depth = depth
                        .checked_add(1)
                        .filter(|depth| *depth <= self.call_depth())
                        .ok_or("Parser prediction call depth exceeded")?;
                    let probe = self.probe_backtracking_operand(
                        (*start, *stop),
                        super::CompletionProductivity::Any,
                        input,
                        remaining,
                        depth,
                    );
                    if let Some(mark) = mark {
                        input.restore_lookahead(mark);
                    }
                    if probe? {
                        return Ok(Some(index));
                    }
                }
            }
            let exit = selection.exit.filter(|_| caller_opening);
            if exit.is_none() && checked_exit && competing_opening {
                // The table looks past the opening before rejecting the
                // unavailable or unsuccessful member.
                runtime_work_read(input, remaining, "unordered member opening")?;
                let next = runtime_work_read(input, remaining, "unordered rejecting token");
                let rejected = input.replay_position().and_then(|end| end.checked_sub(1));
                input.rewind(checkpoint)?;
                if next?.is_some()
                    && let Some(rejected) = rejected
                {
                    input.record_fixed_lookahead_mismatch(rejected);
                }
            }
            return Ok(exit);
        }
        charge(remaining)?;
        let mut viable = Vec::new();
        for (alternative, &root) in selection.entries.iter().enumerate() {
            charge(remaining)?;
            if available(alternative) {
                viable.push((alternative, root));
            }
        }
        let mut selected = None;
        let mut tokens_left = self.states[first].lookahead.map(|limit| limit.tokens.get());
        let operands = tokens_left.and_then(|_| self.decisions.get(&member_operands_path(first)));
        let checkpoint = operands.map(|_| input.checkpoint()).transpose()?;
        let mut prefix = Vec::new();
        while !viable.is_empty() {
            let Some(symbol) = runtime_work_read(input, remaining, "unordered member prefix")?
            else {
                break;
            };
            let mut retained = 0;
            let mut complete = None;
            let at_cutoff = tokens_left == Some(1);
            let mut candidates = Vec::new();
            for position in 0..viable.len() {
                charge(remaining)?;
                let (alternative, state) = viable[position];
                let node = self
                    .states
                    .get(state)
                    .ok_or("Dangling unordered member prefix")?;
                for edge in &node.edges {
                    charge(remaining)?;
                    let Edge::Token(token, next) = edge else {
                        return Err("Invalid unordered member prefix".into());
                    };
                    if *token != symbol {
                        continue;
                    }
                    let next_state = self
                        .states
                        .get(*next)
                        .ok_or("Dangling unordered member prefix")?;
                    if next_state.accepting {
                        complete.get_or_insert(alternative);
                    }
                    if at_cutoff {
                        candidates.push(alternative);
                    }
                    if !next_state.edges.is_empty() {
                        viable[retained] = (alternative, *next);
                        retained += 1;
                    }
                    break;
                }
            }
            if operands.is_some() {
                prefix.push(symbol);
            }
            if at_cutoff {
                if let Some((operands, checkpoint)) = operands.zip(checkpoint)
                    && !candidates.is_empty()
                    && (self.unordered_prefix_competes(first, &prefix, remaining)?
                        || self.unordered_suffix_competes(
                            first,
                            &operands.entries,
                            &candidates,
                            &prefix,
                            remaining,
                        )?)
                {
                    let cutoff = if checked_exit {
                        input.replay_position()
                    } else {
                        None
                    };
                    let depth = depth
                        .checked_add(1)
                        .filter(|depth| *depth <= self.call_depth())
                        .ok_or("Parser prediction call depth exceeded")?;
                    charge(remaining)?;
                    input.rewind(checkpoint)?;
                    let mark = input.lookahead_mark();
                    for candidate in candidates {
                        let [start, stop] = operands
                            .entries
                            .get(candidate * 2..candidate * 2 + 2)
                            .ok_or("Missing unordered member operand")?
                        else {
                            return Err("Invalid unordered member operand".into());
                        };
                        let probe = self.probe_backtracking_operand(
                            (*start, *stop),
                            super::CompletionProductivity::Any,
                            input,
                            remaining,
                            depth,
                        );
                        if let Some(mark) = mark {
                            input.restore_lookahead(mark);
                        }
                        if probe? {
                            return Ok(Some(candidate));
                        }
                    }
                    if let Some(cutoff) = cutoff {
                        // Eligibility probes rewound to the opening. The
                        // decision rejects at the next token after its
                        // bounded prefix when no probe can commit.
                        input.rewind(cutoff)?;
                        let unexpected =
                            runtime_work_read(input, remaining, "unordered backtracking cutoff");
                        let position = input.replay_position().and_then(|end| end.checked_sub(1));
                        input.rewind(checkpoint)?;
                        if unexpected?.is_some()
                            && let Some(position) = position
                        {
                            input.record_fixed_lookahead_mismatch(position);
                        }
                    }
                    return Ok(selection.exit);
                }
                selected = candidates.first().copied().or(selected);
                break;
            }
            if let Some(tokens) = &mut tokens_left {
                *tokens -= 1;
            }
            selected = complete.or(selected);
            viable.truncate(retained);
        }
        Ok(selected.or(selection.exit))
    }

    fn unordered_prefix_competes(
        &self,
        first: usize,
        prefix: &[PredictionSymbol],
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let roots = self
            .decisions
            .get(&competing_members_path(first))
            .ok_or("Missing competing unordered members")?;
        let mut found = false;
        for &root in &roots.entries {
            if self
                .unordered_state_after_prefix(root, prefix, remaining)?
                .is_some()
                && std::mem::replace(&mut found, true)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn unordered_suffix_competes(
        &self,
        first: usize,
        operands: &[usize],
        candidates: &[usize],
        prefix: &[PredictionSymbol],
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let Some(continuations) = self.decisions.get(&member_continuations_path(first)) else {
            return Ok(false);
        };
        for &candidate in candidates {
            let continuation = continuations
                .entries
                .get(candidate)
                .ok_or("Missing unordered member continuation")?;
            if operands.get(candidate * 2) != Some(continuation)
                && let Some(state) =
                    self.unordered_state_after_prefix(*continuation, prefix, remaining)?
                // Accepting nodes already resolved the prefix in favor of the member.
                && !self.states[state].accepting
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn unordered_state_after_prefix(
        &self,
        mut state: usize,
        prefix: &[PredictionSymbol],
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        charge(remaining)?;
        for symbol in prefix {
            let mut target = None;
            for edge in &self.states[state].edges {
                charge(remaining)?;
                if let Edge::Token(token, next) = edge
                    && token == symbol
                {
                    target = Some(*next);
                    break;
                }
            }
            let Some(next) = target else {
                return Ok(None);
            };
            state = next;
        }
        Ok(Some(state))
    }

    // Follow the member's deterministic prefix until its own return or its
    // first internal choice. Siblings and authored callers stay outside it.
    fn leading_member_tokens(
        &self,
        name: &str,
        remaining: &mut usize,
    ) -> Result<Option<MemberTokens>, String> {
        let (mut state, stop) = self.rules[name];
        let mut returns = Vec::new();
        let mut tokens = Vec::new();
        while state != stop || !returns.is_empty() {
            analysis_charge(remaining)?;
            let node = &self.states[state];
            state = if node.rule_stop {
                let Some(follow) = returns.pop() else {
                    return Ok(None);
                };
                follow
            } else {
                match node.edges.as_slice() {
                    [Edge::Epsilon(next) | Edge::Action(next)] => *next,
                    [Edge::Token(token, next)] if *token != PredictionSymbol::End => {
                        tokens.push(token.clone());
                        *next
                    }
                    [Edge::Call { target, follow }] if returns.len() < 64 => {
                        returns.push(*follow);
                        *target
                    }
                    edges
                        if edges.len() > 1
                            && edges.iter().all(|edge| matches!(edge, Edge::Epsilon(_))) =>
                    {
                        if tokens.is_empty() {
                            return Ok(None);
                        }
                        let can_end =
                            self.can_omit_member_tail(state, stop, &returns, remaining)?;
                        return Ok(Some(MemberTokens { tokens, can_end }));
                    }
                    _ => return Ok(None),
                }
            };
        }
        Ok((!tokens.is_empty()).then_some(MemberTokens {
            tokens,
            can_end: true,
        }))
    }

    // Follow the exit of optional or repeated syntax to this member's return.
    // Only a zero-token route with the actual local return stack proves it.
    fn can_omit_member_tail(
        &self,
        mut state: usize,
        stop: usize,
        mut returns: &[usize],
        remaining: &mut usize,
    ) -> Result<bool, String> {
        while state != stop || !returns.is_empty() {
            analysis_charge(remaining)?;
            let node = &self.states[state];
            state = if node.rule_stop {
                let Some((&follow, rest)) = returns.split_last() else {
                    return Ok(false);
                };
                returns = rest;
                follow
            } else {
                match node.edges.as_slice() {
                    [Edge::Epsilon(next) | Edge::Action(next)]
                    | [Edge::Epsilon(_), Edge::Epsilon(next)] => *next,
                    _ => return Ok(false),
                }
            };
        }
        Ok(true)
    }
}

fn linear_member_frontiers<'a>(
    words: impl Iterator<Item = &'a [PredictionSymbol]>,
    complete_words: bool,
    remaining: &mut usize,
) -> Result<Vec<MemberFrontier>, String> {
    let mut frontiers = vec![MemberFrontier::default()];
    for (member, word) in words.enumerate() {
        let mut state = 0;
        for token in word {
            analysis_charge(remaining)?;
            state = if let Some(&target) = frontiers[state].transitions.get(token) {
                frontiers[target].sole_linear_member = false;
                target
            } else {
                let target = frontiers.len();
                frontiers[state].transitions.insert(token.clone(), target);
                frontiers.push(MemberFrontier {
                    sole_linear_member: true,
                    ..MemberFrontier::default()
                });
                target
            };
        }
        if complete_words {
            frontiers[state].completed.insert(member);
        }
    }
    Ok(frontiers)
}

fn has_enough_shared_prefixes(
    prefixes: &[&[PredictionSymbol]],
    needed: usize,
    limit: usize,
    remaining: &mut usize,
) -> Result<bool, String> {
    if needed == 0 {
        return Ok(true);
    }
    // Each distinct unresolved prefix contributes a decision state. At the
    // token limit it remains a state that chooses among eligibility guards.
    let max_depth = needed.min(limit);
    let mut seen = BTreeSet::new();
    let mut shared = BTreeSet::new();
    for prefix in prefixes {
        for depth in 1..=prefix.len().min(max_depth) {
            analysis_charge(remaining)?;
            let prefix = &prefix[..depth];
            if !seen.insert(prefix) && shared.insert(prefix) && shared.len() == needed {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn has_shared_prefix(
    prefixes: &[impl AsRef<[PredictionSymbol]>],
    length: usize,
    remaining: &mut usize,
) -> Result<bool, String> {
    for (index, prefix) in prefixes.iter().enumerate() {
        let Some(prefix) = prefix.as_ref().get(..length) else {
            continue;
        };
        for other in &prefixes[..index] {
            analysis_charge(remaining)?;
            if other.as_ref().get(..length) == Some(prefix) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn has_separating_member_frontiers(
    frontiers: &[MemberFrontier],
    shared_states_needed: usize,
    lookahead: Option<u32>,
    remaining: &mut usize,
) -> Result<bool, String> {
    if lookahead.is_some_and(|limit| (limit as usize) < shared_states_needed)
        || !separating_member_frontiers(frontiers, remaining)?
    {
        return Ok(false);
    }
    let mut seen = BTreeSet::from([0]);
    let mut pending = VecDeque::from([(0, 0)]);
    while let Some((state, depth)) = pending.pop_front() {
        analysis_charge(remaining)?;
        if depth == shared_states_needed {
            return Ok(true);
        }
        for &target in frontiers[state].transitions.values() {
            analysis_charge(remaining)?;
            if !frontiers[target].transitions.is_empty() && seen.insert(target) {
                pending.push_back((target, depth + 1));
            }
        }
    }
    Ok(false)
}

fn separating_member_frontiers(
    frontiers: &[MemberFrontier],
    remaining: &mut usize,
) -> Result<bool, String> {
    // A continuing frontier must still be choosing a member. A completed
    // frontier must identify just one member.
    for frontier in frontiers {
        analysis_charge(remaining)?;
        if frontier.completed.len() != usize::from(frontier.transitions.is_empty()) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn branching_member_checks_exit(
    frontiers: &[MemberFrontier],
    mut needed: usize,
    limit: Option<u32>,
    remaining: &mut usize,
) -> Result<bool, String> {
    if needed == 0 {
        return Ok(true);
    }
    let max_depth = limit.map_or(needed, |limit| limit as usize);
    let mut seen = BTreeSet::from([0]);
    let mut committed = BTreeSet::new();
    let mut pending = VecDeque::from([(0, 0)]);
    while let Some((index, depth)) = pending.pop_front() {
        if depth == max_depth {
            continue;
        }
        let mut discovered = BTreeSet::new();
        for &target in frontiers[index].transitions.values() {
            analysis_charge(remaining)?;
            let frontier = &frontiers[target];
            let extra_state = if frontier.transitions.is_empty() {
                // Each member already has one outcome. Fixed lookahead keeps
                // allocations for additional routes to that same outcome.
                limit.is_some()
                    && frontier
                        .completed
                        .first()
                        .is_some_and(|member| !committed.insert(*member))
            } else {
                if limit.is_some() || seen.insert(target) {
                    discovered.insert(target);
                    pending.push_back((target, depth + 1));
                }
                // Each token route allocates a state under fixed lookahead.
                // Without a limit, count sibling transitions separately and
                // visit their shared continuation only once.
                discovered.contains(&target)
            };
            if extra_state {
                needed -= 1;
                if needed == 0 {
                    return Ok(true);
                }
            }
        }
    }
    // Unbounded cyclic decisions check the exit regardless of size.
    Ok(limit.is_none() && member_frontiers_have_cycle(frontiers, remaining)?)
}

fn member_frontiers_have_cycle(
    frontiers: &[MemberFrontier],
    remaining: &mut usize,
) -> Result<bool, String> {
    let mut incoming = vec![0usize; frontiers.len()];
    for frontier in frontiers {
        analysis_charge(remaining)?;
        for &target in frontier.transitions.values() {
            analysis_charge(remaining)?;
            incoming[target] += 1;
        }
    }
    let mut ready = Vec::new();
    for (index, &count) in incoming.iter().enumerate() {
        analysis_charge(remaining)?;
        if count == 0 {
            ready.push(index);
        }
    }
    let mut visited = 0;
    while let Some(index) = ready.pop() {
        analysis_charge(remaining)?;
        visited += 1;
        for &target in frontiers[index].transitions.values() {
            analysis_charge(remaining)?;
            incoming[target] -= 1;
            if incoming[target] == 0 {
                ready.push(target);
            }
        }
    }
    Ok(visited != frontiers.len())
}
