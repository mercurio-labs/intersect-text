use super::{
    Decision, Edge, MAX_PREDICTION_STATES, ParserPrediction, PredictionInput, PredictionSymbol,
    ScopedPredicate, analysis_charge, charge, runtime_work_read,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Position = (usize, Vec<usize>);
pub(super) type Frontier = BTreeMap<PredictionSymbol, BTreeSet<Position>>;

#[derive(Clone, Copy)]
pub(super) enum ContinuationWalk {
    Existing {
        entry: Option<(usize, usize)>,
        witness_only: bool,
    },
    Fragment {
        callers: bool,
        unguarded: bool,
    },
}

pub(super) struct QuantifiedFollow {
    starts: BTreeMap<PredictionSymbol, Prefix>,
}

enum Prefix {
    Continuation(Vec<usize>),
    Ordinary,
    Tokens {
        next: BTreeMap<PredictionSymbol, Self>,
        otherwise: Option<Box<Self>>,
    },
}

pub(super) type Positions = BTreeSet<Position>;

struct FollowProof<'a> {
    entry: (usize, usize),
    choice_end: usize,
    earlier_full: &'a [usize],
}

#[derive(Clone, Copy)]
enum Earlier<'a> {
    Possible(&'a Positions),
    Complete,
    Absent,
}

impl<'a> Earlier<'a> {
    fn after(frontier: Option<&'a Frontier>, token: &PredictionSymbol) -> Self {
        match frontier {
            Some(frontier) => frontier.get(token).map_or(Self::Absent, Self::Possible),
            None => Self::Complete,
        }
    }
}

pub(super) enum FollowSelection {
    Continuation,
    Ordinary,
    NoMatch,
}

fn decision_path(entry: usize) -> String {
    format!("@quantified-follow/{entry}/recovery")
}

impl Prefix {
    fn node_count(&self) -> usize {
        match self {
            Self::Tokens { next, otherwise } => {
                1 + next.values().map(Self::node_count).sum::<usize>()
                    + otherwise.as_deref().map_or(0, Self::node_count)
            }
            Self::Continuation(_) | Self::Ordinary => 1,
        }
    }
}

fn guarded_extension_path(first: usize, role: &str) -> String {
    format!("@guarded-token-extension/{first}/{role}")
}

fn cyclic_choice_path(first: usize) -> String {
    format!("@cyclic-choice/{first}")
}

impl ParserPrediction {
    pub(super) fn has_cyclic_choice(&self, first: usize) -> bool {
        self.first_guards.contains_key(&cyclic_choice_path(first))
    }

    pub(in crate::grammar) fn bind_cyclic_choices(
        &mut self,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let mut cyclic_entries = Vec::new();
        for (path, decision) in &self.decisions {
            let [first, _, ..] = decision.entries.as_slice() else {
                continue;
            };
            let Some(path) = path.strip_suffix("/choice") else {
                continue;
            };
            let Some(join) = self
                .decisions
                .get(&format!("{path}/recovery"))
                .and_then(|decision| decision.entries.get(1))
            else {
                continue;
            };
            let entry = self.entry_end_of_input(&grammar.entry)?;
            let allowance = (*remaining).min(4_096);
            let mut work = allowance;
            let proof = self.choice_has_shared_cycle(&decision.entries, *join, entry, &mut work);
            *remaining -= allowance - work;
            match proof {
                Ok(true) => cyclic_entries.push(*first),
                Ok(false) => {}
                Err(error) if work == 0 || error == "Parser recovery call depth exceeded" => {}
                Err(error) => return Err(error),
            }
        }
        for entry in cyclic_entries {
            self.first_guards
                .insert(cyclic_choice_path(entry), BTreeSet::new());
        }
        Ok(())
    }

    fn choice_has_shared_cycle(
        &self,
        arms: &[usize],
        join: usize,
        entry: (usize, usize),
        work: &mut usize,
    ) -> Result<bool, String> {
        for (index, &left) in arms.iter().enumerate() {
            for &right in &arms[index + 1..] {
                if self.arm_pair_has_shared_cycle([left, right], join, entry, work)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn arm_pair_has_shared_cycle(
        &self,
        arms: [usize; 2],
        join: usize,
        entry: (usize, usize),
        work: &mut usize,
    ) -> Result<bool, String> {
        let mut stack = vec![(arms.map(|state| (state, Vec::new())), false)];
        let mut active = BTreeSet::new();
        let mut seen = BTreeSet::new();
        while let Some(([left, right], leave)) = stack.pop() {
            analysis_charge(work)?;
            let pair = [left, right];
            if leave {
                active.remove(&pair);
                continue;
            }
            if active.contains(&pair) {
                // Each edge reads a token matched by both arms. Returning to
                // the same positions and return stacks proves a shared loop.
                return Ok(true);
            }
            if !seen.insert(pair.clone()) {
                continue;
            }
            let (left, _) =
                self.prefix_frontier([pair[0].clone()], entry, Some(join), true, work)?;
            let (right, _) =
                self.prefix_frontier([pair[1].clone()], entry, Some(join), true, work)?;
            active.insert(pair.clone());
            stack.push((pair, true));
            for (token, left) in left {
                if matches!(token, PredictionSymbol::End) {
                    continue;
                }
                if let Some(right) = right.get(&token) {
                    for left in &left {
                        for right in right {
                            analysis_charge(work)?;
                            stack.push(([left.clone(), right.clone()], false));
                        }
                    }
                }
            }
        }
        Ok(false)
    }

    pub(super) fn check_quantified_arm_reachability(
        &self,
        arm: usize,
        choice_end: usize,
        entry: (usize, usize),
        remaining: &mut usize,
    ) -> Result<(), String> {
        let allowance = (*remaining).min(4096);
        let mut work = allowance;
        let outcome = self.quantified_arm_is_shadowed(arm, choice_end, entry, &mut work);
        *remaining -= allowance - work;
        match outcome {
            Ok(true) => {
                Err("A nullable quantified arm shadows a later unguarded alternative".into())
            }
            Ok(false) => Ok(()),
            Err(error) if work == 0 || error == "Parser recovery call depth exceeded" => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn quantified_arm_is_shadowed(
        &self,
        arm: usize,
        choice_end: usize,
        entry: (usize, usize),
        work: &mut usize,
    ) -> Result<bool, String> {
        let resume = (choice_end, Vec::new());
        let (_, resume_positions) =
            self.prefix_frontier([resume.clone()], entry, None, true, work)?;
        let start: (Positions, Positions) = ([(arm, Vec::new())].into(), [resume.clone()].into());
        let mut pending = VecDeque::from([start]);
        let mut seen = BTreeSet::new();
        let mut completed = false;
        while let Some((arm, follow)) = pending.pop_front() {
            analysis_charge(work)?;
            if !seen.insert((arm.clone(), follow.clone())) {
                continue;
            }
            let (arm, arm_positions) =
                self.prefix_frontier(arm, entry, Some(choice_end), false, work)?;
            let (follow, follow_positions) =
                self.prefix_frontier(follow, entry, None, true, work)?;
            if arm_positions.contains(&resume) {
                // Every complete path through the later arm must rejoin its
                // continuation on a path the nullable arm can already take.
                if follow_positions.is_disjoint(&resume_positions) {
                    return Ok(false);
                }
                completed = true;
            }
            for (token, arm_next) in arm {
                analysis_charge(work)?;
                let Some(follow_next) = follow.get(&token) else {
                    return Ok(false);
                };
                pending.push_back((arm_next, follow_next.clone()));
            }
        }
        Ok(completed)
    }

    pub(super) fn bind_quantified_follow(
        &mut self,
        entry: usize,
        plan: QuantifiedFollow,
    ) -> Result<bool, String> {
        let root = Prefix::Tokens {
            next: plan.starts,
            otherwise: None,
        };
        if root.node_count() > MAX_PREDICTION_STATES.saturating_sub(self.states.len()) {
            return Ok(false);
        }
        let root = self.emit_follow_prefix(root)?;
        self.decisions.insert(
            decision_path(entry),
            Decision {
                entries: vec![root],
                exit: None,
            },
        );
        Ok(true)
    }

    fn emit_follow_prefix(&mut self, prefix: Prefix) -> Result<usize, String> {
        let at = self.state()?;
        match prefix {
            Prefix::Continuation(mut earlier_full) => {
                earlier_full.sort_unstable();
                self.states[at].accepting = true;
                self.states[at].follow = earlier_full;
            }
            Prefix::Ordinary => self.states[at].rule_stop = true,
            Prefix::Tokens { next, otherwise } => {
                for (symbol, child) in next {
                    let next = self.emit_follow_prefix(child)?;
                    self.states[at].edges.push(Edge::Token(symbol, next));
                }
                if let Some(otherwise) = otherwise {
                    let next = self.emit_follow_prefix(*otherwise)?;
                    self.states[at].follow.push(next);
                }
            }
        }
        Ok(at)
    }

    pub(super) fn predict_quantified_follow(
        &self,
        entry: usize,
        first: Option<&PredictionSymbol>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        earlier_full_failed: impl Fn(&[usize], &mut Option<usize>) -> Result<bool, String>,
    ) -> Result<FollowSelection, String> {
        let root = self
            .decisions
            .get(&decision_path(entry))
            .and_then(|decision| decision.entries.first())
            .copied()
            .ok_or("Missing quantified continuation lookahead")?;
        let Some(mut at) = self.follow_transition(root, first, remaining)? else {
            return Ok(FollowSelection::Ordinary);
        };
        charge(remaining)?;
        let checkpoint = input.checkpoint()?;
        // This is lookahead at the choice. Even when the prefix represents
        // caller syntax, it uses the token visibility at the choice.
        let result = (|| {
            loop {
                let state = self
                    .states
                    .get(at)
                    .ok_or("Dangling quantified continuation prefix")?;
                if state.accepting {
                    // A shared continuation takes precedence after its
                    // competing whole-arm predicates have failed.
                    return Ok(
                        if state.follow.is_empty() || earlier_full_failed(&state.follow, remaining)?
                        {
                            FollowSelection::Continuation
                        } else {
                            FollowSelection::Ordinary
                        },
                    );
                }
                if state.rule_stop {
                    return Ok(FollowSelection::Ordinary);
                }
                let token = runtime_work_read(input, remaining, "quantified_follow")?;
                let Some(next) = self
                    .follow_transition(at, token.as_ref(), remaining)?
                    .or_else(|| state.follow.first().copied())
                else {
                    return Ok(FollowSelection::NoMatch);
                };
                at = next;
            }
        })();
        input.rewind(checkpoint)?;
        result
    }

    fn follow_transition(
        &self,
        at: usize,
        symbol: Option<&PredictionSymbol>,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        let state = self
            .states
            .get(at)
            .ok_or("Dangling quantified continuation prefix")?;
        for edge in &state.edges {
            charge(remaining)?;
            let Edge::Token(token, next) = edge else {
                return Err("Quantified continuation prefix requires token edges".into());
            };
            if Some(token) == symbol {
                return Ok(Some(*next));
            }
        }
        Ok(None)
    }

    pub(super) fn prove_quantified_follow(
        &self,
        path: &str,
        arms: &[usize],
        (earlier_syntax, earlier_full): (&[usize], &BTreeMap<PredictionSymbol, Vec<usize>>),
        entry: (usize, usize),
        shared: &BTreeSet<PredictionSymbol>,
        remaining: &mut usize,
    ) -> Result<Option<QuantifiedFollow>, String> {
        let continuation = self
            .decisions
            .get(&format!("{path}/recovery"))
            .and_then(|decision| decision.entries.get(1))
            .copied()
            .ok_or("Missing quantified choice continuation")?;
        let allowance = (*remaining).min(4096);
        let mut work = allowance;
        let outcome = (|| {
            let (follow, _) =
                self.prefix_frontier([(continuation, Vec::new())], entry, None, false, &mut work)?;
            let (bodies, _) = self.prefix_frontier(
                arms.iter().map(|&arm| (arm, Vec::new())),
                entry,
                None,
                false,
                &mut work,
            )?;
            let (earlier, earlier_positions) = self.prefix_frontier(
                earlier_syntax.iter().map(|&arm| (arm, Vec::new())),
                entry,
                Some(continuation),
                false,
                &mut work,
            )?;
            let earlier =
                (!earlier_positions.contains(&(continuation, Vec::new()))).then_some(earlier);
            let mut starts = BTreeMap::new();
            for token in shared {
                analysis_charge(&mut work)?;
                if let (Some(follow), Some(bodies)) = (follow.get(token), bodies.get(token)) {
                    let prefix = self.distinguish_follow(
                        follow,
                        bodies,
                        Earlier::after(earlier.as_ref(), token),
                        &FollowProof {
                            entry,
                            choice_end: continuation,
                            earlier_full: earlier_full.get(token).map_or(&[], Vec::as_slice),
                        },
                        1,
                        &mut work,
                    )?;
                    if !matches!(prefix, Prefix::Ordinary) {
                        starts.insert(token.clone(), prefix);
                    }
                }
            }
            Ok((!starts.is_empty()).then_some(QuantifiedFollow { starts }))
        })();
        *remaining -= allowance - work;
        match outcome {
            Err(error) if work == 0 || error == "Parser recovery call depth exceeded" => Ok(None),
            other => other,
        }
    }

    fn distinguish_follow(
        &self,
        follow: &Positions,
        bodies: &Positions,
        earlier: Earlier<'_>,
        proof: &FollowProof<'_>,
        depth: usize,
        work: &mut usize,
    ) -> Result<Prefix, String> {
        if depth >= self.call_depth() {
            return Ok(Prefix::Ordinary);
        }
        let (follow, follow_positions) =
            self.prefix_frontier(follow.iter().cloned(), proof.entry, None, false, work)?;
        let (bodies, body_positions) =
            self.prefix_frontier(bodies.iter().cloned(), proof.entry, None, false, work)?;
        if !follow_positions.is_disjoint(&body_positions) {
            return self.resolve_follow_tie(earlier, proof, depth, work);
        }
        if follow.is_empty() {
            return Ok(Prefix::Ordinary);
        }
        let earlier = self.earlier_frontier(earlier, proof, work)?;
        let mut tokens = BTreeMap::new();
        for (token, next) in &follow {
            analysis_charge(work)?;
            let prefix = if let Some(body_next) = bodies.get(token) {
                self.distinguish_follow(
                    next,
                    body_next,
                    Earlier::after(earlier.as_ref(), token),
                    proof,
                    depth + 1,
                    work,
                )?
            } else {
                Prefix::Continuation(Vec::new())
            };
            tokens.insert(token.clone(), prefix);
        }
        for token in bodies.into_keys() {
            analysis_charge(work)?;
            tokens.entry(token).or_insert(Prefix::Ordinary);
        }
        Ok(Prefix::Tokens {
            next: tokens,
            otherwise: None,
        })
    }

    fn earlier_frontier(
        &self,
        earlier: Earlier<'_>,
        proof: &FollowProof<'_>,
        work: &mut usize,
    ) -> Result<Option<Frontier>, String> {
        match earlier {
            Earlier::Complete => Ok(None),
            Earlier::Absent => Ok(Some(Frontier::new())),
            Earlier::Possible(positions) => {
                let (tokens, seen) = self.prefix_frontier(
                    positions.iter().cloned(),
                    proof.entry,
                    Some(proof.choice_end),
                    false,
                    work,
                )?;
                Ok((!seen.contains(&(proof.choice_end, Vec::new()))).then_some(tokens))
            }
        }
    }

    fn resolve_follow_tie(
        &self,
        earlier: Earlier<'_>,
        proof: &FollowProof<'_>,
        depth: usize,
        work: &mut usize,
    ) -> Result<Prefix, String> {
        if depth >= self.call_depth() {
            return Ok(Prefix::Ordinary);
        }
        let Some(earlier) = self.earlier_frontier(earlier, proof, work)? else {
            return Ok(Prefix::Ordinary);
        };
        // The continuation and arm paths have rejoined. Earlier guarded
        // prefixes can still win if the rest of their arm is reachable.
        // Whole-arm predicates are checked by the runtime on its own input.
        for _ in proof.earlier_full {
            analysis_charge(work)?;
        }
        let fallback = Prefix::Continuation(proof.earlier_full.to_vec());
        if earlier.is_empty() {
            return Ok(fallback);
        }
        let mut next = BTreeMap::new();
        for (token, positions) in earlier {
            analysis_charge(work)?;
            let prefix =
                self.resolve_follow_tie(Earlier::Possible(&positions), proof, depth + 1, work)?;
            next.insert(token, prefix);
        }
        Ok(Prefix::Tokens {
            next,
            otherwise: Some(Box::new(fallback)),
        })
    }

    pub(in crate::grammar) fn bind_guarded_token_extension(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        work: &mut usize,
    ) -> Result<bool, String> {
        let allowance = (*work).min(2_000);
        let mut probe_work = allowance;
        let result = self.try_bind_guarded_token_extension(path, grammar, &mut probe_work);
        *work -= allowance - probe_work;
        match result {
            Err(error) if probe_work == 0 || error == "Parser recovery call depth exceeded" => {
                Ok(false)
            }
            outcome => outcome,
        }
    }

    fn try_bind_guarded_token_extension(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        work: &mut usize,
    ) -> Result<bool, String> {
        let Some(occurrence) = path.strip_suffix("/choice") else {
            return Ok(false);
        };
        let Some(Decision {
            entries,
            exit: None,
        }) = self.decisions.get(path)
        else {
            return Ok(false);
        };
        let [guarded, plain, extension] = entries.as_slice() else {
            return Ok(false);
        };
        let (guarded, plain, extension) = (*guarded, *plain, *extension);
        if self.states[guarded].continuation_guard.is_some() {
            return Ok(false);
        }
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[guarded].edges.as_slice()
        else {
            return Ok(false);
        };
        let Some(Decision {
            entries: boundary,
            exit: None,
        }) = self.decisions.get(&format!("{occurrence}/recovery"))
        else {
            return Ok(false);
        };
        let [start, end] = boundary.as_slice() else {
            return Ok(false);
        };
        let (start, end) = (*start, *end);
        if *stop != end {
            return Ok(false);
        }
        let guarded_body = *target;
        let entry = self.entry_end_of_input(&grammar.entry)?;
        let hidden_entries: BTreeSet<_> = grammar
            .rules
            .iter()
            .filter_map(|(name, rule)| {
                rule.hidden
                    .as_ref()
                    .and_then(|_| self.rules.get(name).map(|(start, _)| *start))
            })
            .collect();
        let Some(guarded_tokens) = self.exact_choice_token(
            [(guarded_body, Vec::new())],
            end,
            entry,
            &hidden_entries,
            work,
        )?
        else {
            return Ok(false);
        };
        let Some(plain_tokens) =
            self.exact_choice_token([(plain, Vec::new())], end, entry, &hidden_entries, work)?
        else {
            return Ok(false);
        };
        if guarded_tokens.is_empty()
            || guarded_tokens == plain_tokens
            || !guarded_tokens.is_subset(&plain_tokens)
        {
            return Ok(false);
        }
        let (starts, seen) =
            self.prefix_frontier([(extension, Vec::new())], entry, Some(end), false, work)?;
        if seen.contains(&(end, Vec::new()))
            || !self.plain_choice_positions(&seen, end, &hidden_entries, false, work)?
            || !starts.keys().eq(plain_tokens.iter())
        {
            return Ok(false);
        }
        let (follow, _) = self.prefix_frontier([(end, Vec::new())], entry, None, false, work)?;
        let mut extension_tokens = None;
        for (_, positions) in starts {
            let (tokens, seen) = self.prefix_frontier(positions, entry, Some(end), false, work)?;
            if tokens.is_empty()
                || seen.contains(&(end, Vec::new()))
                || !self.plain_choice_positions(&seen, end, &hidden_entries, false, work)?
            {
                return Ok(false);
            }
            for (symbol, positions) in &tokens {
                analysis_charge(work)?;
                let Some(caller) = follow.get(symbol) else {
                    continue;
                };
                // A shared token must return to this exact choice. Its
                // plain arm can then absorb the extension's last token.
                for (target, _) in caller {
                    analysis_charge(work)?;
                    if *target != start {
                        return Ok(false);
                    }
                }
                let Some(final_tokens) = self.exact_choice_token(
                    positions.iter().cloned(),
                    end,
                    entry,
                    &hidden_entries,
                    work,
                )?
                else {
                    return Ok(false);
                };
                if final_tokens.is_empty() || !final_tokens.is_subset(&plain_tokens) {
                    return Ok(false);
                }
            }
            let tokens: BTreeSet<_> = tokens.into_keys().collect();
            if extension_tokens
                .as_ref()
                .is_some_and(|other| *other != tokens)
            {
                return Ok(false);
            }
            extension_tokens = Some(tokens);
        }
        let Some(extension_tokens) = extension_tokens else {
            return Ok(false);
        };
        let shared_extensions = extension_tokens
            .iter()
            .filter(|token| follow.contains_key(*token))
            .cloned()
            .collect();
        self.first_guards
            .insert(guarded_extension_path(guarded, "shared"), shared_extensions);
        self.states[guarded].continuation_guard =
            Some(super::ContinuationGuard::TokenExtensionChoice);
        self.first_guards
            .insert(guarded_extension_path(guarded, "guard"), guarded_tokens);
        self.first_guards
            .insert(guarded_extension_path(guarded, "plain"), plain_tokens);
        self.first_guards.insert(
            guarded_extension_path(guarded, "extension"),
            extension_tokens,
        );
        self.first_guards.insert(
            guarded_extension_path(guarded, "follow"),
            follow.into_keys().collect(),
        );
        Ok(true)
    }

    // A complete one-token predicate can share an opener with a plain
    // name. A third arm may also extend the plain name after a distinct
    // opener and delimiter. Prove that delimiter before following any
    // syntax inside the third arm.
    pub(super) fn bind_guarded_name_extension(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let allowance = (*remaining).min(8_000);
        let mut work = allowance;
        let bound = self.try_bind_guarded_name_extension(path, grammar, &mut work);
        *remaining -= allowance - work;
        match bound {
            Err(error) if work == 0 && error == "Grammar prediction budget exceeded" => Ok(false),
            outcome => outcome,
        }
    }

    fn try_bind_guarded_name_extension(
        &mut self,
        path: &str,
        grammar: &super::Grammar,
        work: &mut usize,
    ) -> Result<bool, String> {
        let Some(occurrence) = path.strip_suffix("/choice") else {
            return Ok(false);
        };
        let Some(Decision {
            entries,
            exit: None,
        }) = self.decisions.get(path)
        else {
            return Ok(false);
        };
        let [first, plain, extension] = entries.as_slice() else {
            return Ok(false);
        };
        let (first, plain, extension) = (*first, *plain, *extension);
        if self.states[first].continuation_guard.is_some() {
            return Ok(false);
        }
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[first].edges.as_slice()
        else {
            return Ok(false);
        };
        let end = *stop;
        if !self
            .decisions
            .get(&format!("{occurrence}/recovery"))
            .is_some_and(|boundary| boundary.entries.get(1) == Some(&end))
            || !matches!(self.states[*target].edges.as_slice(), [Edge::Call { follow, .. }] if *follow == end)
        {
            return Ok(false);
        }
        let owner = self.entry_end_of_input(&grammar.entry)?;
        let hidden_entries = grammar
            .rules
            .iter()
            .filter_map(|(name, rule)| {
                rule.hidden
                    .as_ref()
                    .and_then(|_| self.rules.get(name).map(|(start, _)| *start))
            })
            .collect();
        let Some(guarded) =
            self.exact_choice_token([(*target, Vec::new())], end, owner, &hidden_entries, work)?
        else {
            return Ok(false);
        };
        let (plain_openers, plain_seen) =
            self.prefix_frontier([(plain, Vec::new())], owner, Some(end), false, work)?;
        let (extension_openers, extension_seen) =
            self.prefix_frontier([(extension, Vec::new())], owner, Some(end), false, work)?;
        if guarded.is_empty()
            || extension_openers.is_empty()
            || plain_seen.contains(&(end, Vec::new()))
            || extension_seen.contains(&(end, Vec::new()))
            || !self.plain_choice_positions(&plain_seen, end, &hidden_entries, false, work)?
            || !self.plain_choice_positions(&extension_seen, end, &hidden_entries, true, work)?
        {
            return Ok(false);
        }
        for symbol in &guarded {
            analysis_charge(work)?;
            let Some(positions) = plain_openers.get(symbol) else {
                return Ok(false);
            };
            let (_, reached) =
                self.prefix_frontier(positions.iter().cloned(), owner, Some(end), false, work)?;
            if extension_openers.contains_key(symbol)
                || !reached.contains(&(end, Vec::new()))
                || !self.plain_choice_positions(&reached, end, &hidden_entries, false, work)?
            {
                return Ok(false);
            }
        }
        let mut follow = None;
        for (symbol, positions) in extension_openers {
            let Some(plain_positions) = plain_openers.get(&symbol) else {
                continue;
            };
            let (next, seen) = self.prefix_frontier(positions, owner, Some(end), false, work)?;
            let (plain_next, plain_seen) = self.prefix_frontier(
                plain_positions.iter().cloned(),
                owner,
                Some(end),
                false,
                work,
            )?;
            if next.is_empty()
                || seen.contains(&(end, Vec::new()))
                || !self.plain_choice_positions(&seen, end, &hidden_entries, true, work)?
                || !self.plain_choice_positions(&plain_seen, end, &hidden_entries, false, work)?
                || next.keys().any(|token| plain_next.contains_key(token))
            {
                return Ok(false);
            }
            if plain_seen.contains(&(end, Vec::new())) {
                let follow = match &follow {
                    Some(follow) => follow,
                    None => {
                        let (symbols, _) =
                            self.prefix_frontier([(end, Vec::new())], owner, None, false, work)?;
                        follow.insert(symbols)
                    }
                };
                if next.keys().any(|token| follow.contains_key(token)) {
                    return Ok(false);
                }
            }
        }
        self.first_guards
            .insert(super::continuation_guard_path(first), guarded);
        self.states[first].continuation_guard = Some(if follow.is_some() {
            super::ContinuationGuard::LeadingFullWithFollow
        } else {
            super::ContinuationGuard::LeadingFull
        });
        self.states[first].ordered_choice = true;
        self.recursive_decisions.remove(path);
        Ok(true)
    }

    fn exact_choice_token(
        &self,
        starts: impl IntoIterator<Item = Position>,
        end: usize,
        entry: (usize, usize),
        hidden_entries: &BTreeSet<usize>,
        work: &mut usize,
    ) -> Result<Option<BTreeSet<PredictionSymbol>>, String> {
        let (tokens, seen) = self.prefix_frontier(starts, entry, Some(end), false, work)?;
        if seen.contains(&(end, Vec::new()))
            || !self.plain_choice_positions(&seen, end, hidden_entries, false, work)?
        {
            return Ok(None);
        }
        let mut exact = BTreeSet::new();
        for (symbol, positions) in tokens {
            let (next, seen) = self.prefix_frontier(positions, entry, Some(end), false, work)?;
            if !next.is_empty()
                || !seen.contains(&(end, Vec::new()))
                || !self.plain_choice_positions(&seen, end, hidden_entries, false, work)?
            {
                return Ok(None);
            }
            exact.insert(symbol);
        }
        Ok(Some(exact))
    }

    fn plain_choice_positions(
        &self,
        seen: &Positions,
        end: usize,
        hidden_entries: &BTreeSet<usize>,
        allow_first: bool,
        work: &mut usize,
    ) -> Result<bool, String> {
        for (state, returns) in seen {
            analysis_charge(work)?;
            if *state == end && returns.is_empty() {
                continue;
            }
            for edge in &self.states[*state].edges {
                analysis_charge(work)?;
                match edge {
                    Edge::Token(_, _) | Edge::Epsilon(_) => {}
                    Edge::Call { target, .. } if !hidden_entries.contains(target) => {}
                    Edge::First { .. }
                        if allow_first
                            && self.first_guard_has_required_frontier(*state, work)? => {}
                    _ => return Ok(false),
                }
            }
        }
        Ok(true)
    }

    pub(super) fn has_guarded_token_extension(&self, first: usize) -> bool {
        self.states[first].continuation_guard
            == Some(super::ContinuationGuard::TokenExtensionChoice)
    }

    pub(super) fn select_guarded_token_extension(
        &self,
        first: usize,
        input: &mut impl PredictionInput,
        work: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        let matches = |role, token: &PredictionSymbol| {
            self.first_guards
                .get(&guarded_extension_path(first, role))
                .is_some_and(|tokens| tokens.contains(token))
        };
        let Some(start) = runtime_work_read(input, work, "guarded token extension")? else {
            return Ok(None);
        };
        charge(work)?;
        if !matches("plain", &start) {
            return Ok(None);
        }
        let next = runtime_work_read(input, work, "guarded token extension")?;
        charge(work)?;
        Ok(
            if let Some(next) = next.as_ref().filter(|token| matches("extension", token)) {
                if matches("shared", next) && !matches("guard", &start) {
                    let follow = runtime_work_read(input, work, "guarded token extension")?;
                    charge(work)?;
                    follow
                        .as_ref()
                        .is_some_and(|token| matches("plain", token))
                        .then_some(1)
                } else {
                    Some(2)
                }
            } else if matches("guard", &start) {
                Some(0)
            } else if next.as_ref().is_some_and(|token| matches("follow", token)) {
                Some(1)
            } else {
                None
            },
        )
    }

    pub(super) fn prefix_frontier(
        &self,
        positions: impl IntoIterator<Item = Position>,
        entry: (usize, usize),
        stop: Option<usize>,
        witness_only: bool,
        work: &mut usize,
    ) -> Result<(Frontier, BTreeSet<Position>), String> {
        let mut pending = VecDeque::new();
        for position in positions {
            analysis_charge(work)?;
            pending.push_back(position);
        }
        let mut frontier = Frontier::new();
        let mut remaining = Some(*work);
        let result = self.visit_continuation_tokens(
            pending,
            Some(entry),
            &mut remaining,
            stop,
            witness_only,
            |symbol, target, returns| {
                if let Some(target) = target {
                    frontier
                        .entry(symbol.clone())
                        .or_default()
                        .insert((target, returns.to_vec()));
                }
            },
        );
        *work = remaining.unwrap_or(0);
        result.map(|positions| (frontier, positions))
    }

    fn first_guard_covers_target(
        &self,
        path: &str,
        target: Position,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let Some(guard) = self.first_guards.get(path) else {
            return Ok(false);
        };
        let mut any = false;
        let mut covered = true;
        // This walk overapproximates the operand's next symbols. A guard
        // can be crossed only if it accepts every one of those symbols.
        self.visit_continuation_tokens(
            VecDeque::from([target]),
            None,
            remaining,
            None,
            false,
            |symbol, _, _| {
                any = true;
                covered &= guard.contains(symbol);
            },
        )?;
        Ok(any && covered)
    }

    // A surrounding decision can follow the consuming operand when the
    // predicate's own token paths support it. Execution still runs the
    // member's local decision, including predicate and recovery behavior.
    pub(super) fn prefix_predicates_covered(
        &self,
        positions: Positions,
        stop: usize,
        work: &mut usize,
    ) -> Result<bool, String> {
        self.prefix_predicates_covered_with_scope(positions, stop, work, false)
    }

    pub(super) fn choice_predicates_covered(
        &self,
        positions: Positions,
        stop: usize,
        work: &mut usize,
    ) -> Result<bool, String> {
        self.prefix_predicates_covered_with_scope(positions, stop, work, true)
    }

    fn prefix_predicates_covered_with_scope(
        &self,
        positions: Positions,
        stop: usize,
        work: &mut usize,
        allow_scoped_operands: bool,
    ) -> Result<bool, String> {
        let mut remaining = Some(*work);
        let result = (|| {
            for (state, returns) in positions {
                charge(&mut remaining)?;
                if state == stop && returns.is_empty() {
                    continue;
                }
                for edge in &self.states[state].edges {
                    charge(&mut remaining)?;
                    let covered = match edge {
                        Edge::First { path, target } => self.first_guard_covers_target(
                            path,
                            (*target, returns.clone()),
                            &mut remaining,
                        )?,
                        Edge::Full {
                            target,
                            stop,
                            scope,
                        } => {
                            (scope.is_none() || allow_scoped_operands)
                                && self.full_operand_has_witness(
                                    *target,
                                    *stop,
                                    scope.as_deref(),
                                    &mut remaining,
                                )?
                        }
                        _ => true,
                    };
                    if !covered {
                        return Ok(false);
                    }
                }
            }
            Ok(true)
        })();
        *work = remaining.unwrap_or(0);
        result
    }

    pub(super) fn full_operand_has_witness(
        &self,
        target: usize,
        stop: usize,
        scope: Option<&ScopedPredicate>,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let hidden = scope.map_or(&[][..], |scope| scope.hidden.as_slice());
        let must_consume = scope.is_some_and(|scope| !scope.nullable);
        let mut operands = vec![(target, stop, hidden, scope, None, must_consume)];
        let mut seen_operands = BTreeSet::new();
        while let Some((target, stop, hidden, scope, scope_site, must_consume)) = operands.pop() {
            charge(remaining)?;
            if !seen_operands.insert((target, stop, hidden, scope_site, must_consume)) {
                continue;
            }
            let mut pending = vec![(target, Vec::new(), hidden, !must_consume)];
            let mut seen = BTreeSet::new();
            let mut completed = false;
            // Each full predicate must reach its own operand boundary.
            // Nested predicates share the outer proof's work grant.
            while let Some((at, returns, hidden, consumed)) = pending.pop() {
                charge(remaining)?;
                if !seen.insert((at, returns.clone(), hidden, consumed)) {
                    continue;
                }
                if at == stop && returns.is_empty() {
                    if !consumed {
                        return Ok(false);
                    }
                    completed = true;
                    continue;
                }
                let state = self.states.get(at).ok_or("Dangling recovery state")?;
                if state.rule_stop {
                    let Some((&(follow, outer_hidden), rest)) = returns.split_last() else {
                        return Ok(false);
                    };
                    pending.push((follow, rest.to_vec(), outer_hidden, consumed));
                    continue;
                }
                for (index, edge) in state.edges.iter().enumerate() {
                    charge(remaining)?;
                    match edge {
                        Edge::Epsilon(next) | Edge::Action(next) => {
                            pending.push((*next, returns.clone(), hidden, consumed));
                        }
                        Edge::Token(symbol, next) => {
                            if let PredictionSymbol::Terminal(name) = symbol {
                                for _ in hidden {
                                    charge(remaining)?;
                                }
                                if hidden.contains(name) {
                                    return Ok(false);
                                }
                            }
                            pending.push((*next, returns.clone(), hidden, true));
                        }
                        Edge::Call { target, follow } => {
                            if returns.len() >= self.call_depth() {
                                return Ok(false);
                            }
                            let mut called = returns.clone();
                            called.push((*follow, hidden));
                            let hidden = scope
                                .and_then(|scope| scope.scoped_calls.get(target))
                                .map_or(hidden, Vec::as_slice);
                            pending.push((*target, called, hidden, consumed));
                        }
                        Edge::First { path, target } => {
                            if !self.first_guard_covers_target(
                                path,
                                (*target, returns.iter().map(|(follow, _)| *follow).collect()),
                                remaining,
                            )? {
                                return Ok(false);
                            }
                            pending.push((*target, returns.clone(), hidden, consumed));
                        }
                        Edge::Full {
                            target,
                            stop,
                            scope: nested_scope,
                        } => {
                            let (probe_hidden, probe_scope, probe_site) =
                                if let Some(nested_scope) = nested_scope.as_deref() {
                                    // The uniform proof has no scoped context.
                                    if scope.is_none() {
                                        return Ok(false);
                                    }
                                    (
                                        nested_scope.hidden.as_slice(),
                                        Some(nested_scope),
                                        Some((at, index)),
                                    )
                                } else {
                                    (hidden, scope, scope_site)
                                };
                            // A predicate with its own plan uses that plan's
                            // nullability. An inherited operand can follow an
                            // empty path without inheriting a progress claim.
                            let probe_must_consume =
                                nested_scope.as_ref().is_some_and(|scope| !scope.nullable);
                            operands.push((
                                *target,
                                *stop,
                                probe_hidden,
                                probe_scope,
                                probe_site,
                                probe_must_consume,
                            ));
                            // The consuming path keeps the enclosing policy
                            // until one of its own calls changes it.
                            pending.push((*target, returns.clone(), hidden, consumed));
                        }
                    }
                }
            }
            if !completed {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn visit_continuation_tokens<'a>(
        &'a self,
        pending: VecDeque<Position>,
        authored_entry: Option<(usize, usize)>,
        remaining: &mut Option<usize>,
        stop: Option<usize>,
        witness_only: bool,
        visit: impl FnMut(&'a PredictionSymbol, Option<usize>, &[usize]),
    ) -> Result<BTreeSet<Position>, String> {
        self.walk_continuation_tokens(
            pending,
            ContinuationWalk::Existing {
                entry: authored_entry,
                witness_only,
            },
            remaining,
            stop,
            visit,
        )
    }

    pub(super) fn walk_continuation_tokens<'a>(
        &'a self,
        mut pending: VecDeque<Position>,
        walk: ContinuationWalk,
        remaining: &mut Option<usize>,
        stop: Option<usize>,
        mut visit: impl FnMut(&'a PredictionSymbol, Option<usize>, &[usize]),
    ) -> Result<BTreeSet<Position>, String> {
        let mut seen = BTreeSet::new();
        while let Some((at, returns)) = pending.pop_front() {
            charge(remaining)?;
            if !seen.insert((at, returns.clone())) {
                continue;
            }
            if stop == Some(at) && returns.is_empty() {
                continue;
            }
            let state = self.states.get(at).ok_or("Dangling recovery state")?;
            if state.rule_stop {
                if let Some((&target, rest)) = returns.split_last() {
                    pending.push_back((target, rest.to_vec()));
                    continue;
                }
                match walk {
                    ContinuationWalk::Existing {
                        entry: Some((entry_stop, eof)),
                        ..
                    } => {
                        // A choice can be shadowed by an authored caller even
                        // when it has no live return.
                        for &target in &state.follow {
                            charge(remaining)?;
                            if at == entry_stop || target != eof || state.follow.len() == 1 {
                                pending.push_back((target, Vec::new()));
                            }
                        }
                    }
                    ContinuationWalk::Fragment { callers: true, .. } => {
                        for &target in &state.follow {
                            charge(remaining)?;
                            pending.push_back((target, Vec::new()));
                        }
                    }
                    _ => visit(&PredictionSymbol::End, None, &[]),
                }
                continue;
            }
            for edge in &state.edges {
                charge(remaining)?;
                match edge {
                    Edge::Epsilon(target) | Edge::Action(target) => {
                        pending.push_back((*target, returns.clone()));
                    }
                    Edge::First { path, target } => {
                        let crosses = match walk {
                            ContinuationWalk::Fragment { unguarded, .. } => !unguarded,
                            ContinuationWalk::Existing {
                                witness_only: true, ..
                            } => self.first_guard_covers_target(
                                path,
                                (*target, returns.clone()),
                                remaining,
                            )?,
                            _ => true,
                        };
                        if crosses {
                            pending.push_back((*target, returns.clone()));
                        }
                    }
                    Edge::Full {
                        target,
                        stop,
                        scope,
                    } => {
                        let crosses = match walk {
                            ContinuationWalk::Fragment { unguarded, .. } => !unguarded,
                            ContinuationWalk::Existing {
                                witness_only: true, ..
                            } => {
                                scope.is_none()
                                    && self
                                        .full_operand_has_witness(*target, *stop, None, remaining)?
                            }
                            _ => true,
                        };
                        if crosses {
                            pending.push_back((*target, returns.clone()));
                        }
                    }
                    Edge::Token(symbol, target) => visit(symbol, Some(*target), &returns),
                    Edge::Call { target, follow } => {
                        // Admission compares grammar token paths. A call
                        // keeps its exact return even with a local token policy.
                        if returns.len() >= self.call_depth() {
                            return Err("Parser recovery call depth exceeded".into());
                        }
                        let mut called = returns.clone();
                        called.push(*follow);
                        pending.push_back((*target, called));
                    }
                }
            }
        }
        Ok(seen)
    }
}
