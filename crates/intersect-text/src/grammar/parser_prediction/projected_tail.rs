// Copyright (c) 2026 Mercurio Labs
// SPDX-License-Identifier: MIT

use super::{
    Decision, Edge, ParserPrediction, PredictionInput, PredictionSymbol, ScopedPredicate,
    runtime_work_read,
};
use super::{analysis_charge, charge};
use std::collections::{BTreeSet, VecDeque};

type Word<'a> = Vec<&'a PredictionSymbol>;

fn common_prefix(word: &Word<'_>, other: &Word<'_>, work: &mut usize) -> Result<usize, String> {
    let mut common = 0;
    for (head, other) in word.iter().zip(other) {
        analysis_charge(work)?;
        if head != other {
            break;
        }
        common += 1;
    }
    Ok(common)
}

pub(super) struct TrailingProbe<'a> {
    prefix: Word<'a>,
    pub(super) prefix_stop: Option<usize>,
    shared_repeat: Option<SharedRepeat<'a>>,
    alternatives: Vec<Word<'a>>,
}

struct SharedRepeat<'a> {
    bodies: Vec<RepeatBody<'a>>,
    tail_starters: BTreeSet<&'a PredictionSymbol>,
    once: bool,
    called_rule: Option<usize>,
}

struct RepeatBody<'a> {
    word: Word<'a>,
    shared: usize,
}

struct ProjectedArm<'a> {
    words: Vec<Word<'a>>,
    guarded_path: Option<&'a str>,
}

impl ParserPrediction {
    pub(super) fn trailing_probe(
        &self,
        mut at: usize,
        stop: usize,
        work: &mut usize,
    ) -> Result<Option<TrailingProbe<'_>>, String> {
        let start = at;
        let mut prefix = Vec::new();
        for _ in 0..self.states.len() {
            analysis_charge(work)?;
            if at == stop {
                break;
            }
            match self.states[at].edges.as_slice() {
                [Edge::Epsilon(next) | Edge::Action(next)] => at = *next,
                [Edge::Token(symbol, next)] if *symbol != PredictionSymbol::End => {
                    prefix.push(symbol);
                    at = *next;
                }
                _ => {
                    if let Some(alternatives) = self.project_tail_at(at, stop, work)? {
                        return Ok(Some(TrailingProbe {
                            prefix,
                            prefix_stop: None,
                            shared_repeat: None,
                            alternatives,
                        }));
                    }
                    if let Some((shared_repeat, alternatives)) =
                        self.shared_repeat_before_tail(at, stop, work)?
                    {
                        return Ok(Some(TrailingProbe {
                            prefix,
                            prefix_stop: None,
                            shared_repeat: Some(shared_repeat),
                            alternatives,
                        }));
                    }
                    return self.project_after_prefix(start, at, stop, work);
                }
            }
        }
        Ok(None)
    }

    fn shared_repeat_before_tail(
        &self,
        at: usize,
        stop: usize,
        work: &mut usize,
    ) -> Result<Option<(SharedRepeat<'_>, Vec<Word<'_>>)>, String> {
        let (at, called_follow) = match self.states[at].edges.as_slice() {
            [Edge::Call { target, follow }] => (*target, Some(*follow)),
            _ => (at, None),
        };
        let [Edge::Epsilon(body), Edge::Epsilon(exit)] = self.states[at].edges.as_slice() else {
            return Ok(None);
        };
        if called_follow.is_some() && !self.states[*exit].rule_stop {
            return Ok(None);
        }
        let Some((words, end)) = self.repeat_words(*body, at, *exit, work)? else {
            return Ok(None);
        };
        let tail = called_follow.unwrap_or(*exit);
        let Some(alternatives) = self.project_tail_after_optional(tail, stop, work)? else {
            return Ok(None);
        };
        let mut tail_starters = BTreeSet::new();
        for alternative in &alternatives {
            analysis_charge(work)?;
            let Some(&starter) = alternative.first() else {
                return Ok(None);
            };
            tail_starters.insert(starter);
        }
        let mut bodies = Vec::new();
        let mut overlap = false;
        for word in words {
            let mut shared = 0;
            for alternative in &alternatives {
                analysis_charge(work)?;
                let common = common_prefix(&word, alternative, work)?;
                if common == word.len()
                    && alternative
                        .get(common)
                        .is_some_and(|next| tail_starters.contains(next))
                {
                    // The next token would still leave both decisions viable.
                    return Ok(None);
                }
                shared = shared.max(common);
            }
            if called_follow.is_some() && shared == word.len() {
                // A called rule's return-sensitive choice can depend on
                // its other callers. This projection needs a distinction
                // within its actual repeat body.
                return Ok(None);
            }
            overlap |= shared > 0;
            bodies.push(RepeatBody { word, shared });
        }
        if !overlap {
            return Ok(None);
        }
        for (path, decision) in &self.decisions {
            analysis_charge(work)?;
            if path.ends_with("/repeat")
                && decision.entries == [*body, *exit]
                && decision.exit == Some(1)
            {
                return Ok(Some((
                    SharedRepeat {
                        bodies,
                        tail_starters,
                        once: end == *exit,
                        called_rule: called_follow.map(|_| at),
                    },
                    alternatives,
                )));
            }
        }
        Ok(None)
    }

    fn repeat_words(
        &self,
        mut body: usize,
        repeat: usize,
        tail: usize,
        work: &mut usize,
    ) -> Result<Option<(Vec<Word<'_>>, usize)>, String> {
        for _ in 0..self.states.len() {
            analysis_charge(work)?;
            let edges = self.states[body].edges.as_slice();
            match edges {
                [Edge::Epsilon(next) | Edge::Action(next)] => body = *next,
                edges if edges.len() > 1 => {
                    let mut words = Vec::new();
                    let mut starters = BTreeSet::new();
                    let mut end = None;
                    for edge in edges {
                        analysis_charge(work)?;
                        let Edge::Epsilon(branch) = edge else {
                            return Ok(None);
                        };
                        let Some((word, branch_end)) =
                            self.repeat_word(*branch, repeat, tail, work)?
                        else {
                            return Ok(None);
                        };
                        if end.is_some_and(|end| end != branch_end) || !starters.insert(word[0]) {
                            return Ok(None);
                        }
                        words.push(word);
                        end = Some(branch_end);
                    }
                    return Ok(end.map(|end| (words, end)));
                }
                _ => {
                    return Ok(self
                        .repeat_word(body, repeat, tail, work)?
                        .map(|(word, end)| (vec![word], end)));
                }
            }
        }
        Ok(None)
    }

    fn project_tail_after_optional(
        &self,
        at: usize,
        stop: usize,
        work: &mut usize,
    ) -> Result<Option<Vec<Word<'_>>>, String> {
        if let Some(words) = self.project_tail_at(at, stop, work)? {
            return Ok(Some(words));
        }
        let [Edge::Epsilon(body), Edge::Epsilon(after)] = self.states[at].edges.as_slice() else {
            return Ok(None);
        };
        let Some((prefix, end)) = self.repeat_word(*body, at, *after, work)? else {
            return Ok(None);
        };
        if end != *after {
            return Ok(None);
        }
        let Some(mut words) = self.project_tail_at(*after, stop, work)? else {
            return Ok(None);
        };
        let mut prefixed = Vec::new();
        for word in &words {
            analysis_charge(work)?;
            if word.is_empty() || word.first() == prefix.first() {
                return Ok(None);
            }
            let mut branch = Vec::new();
            for &symbol in prefix.iter().chain(word) {
                analysis_charge(work)?;
                branch.push(symbol);
            }
            prefixed.push(branch);
        }
        words.extend(prefixed);
        Ok(Some(words))
    }

    fn repeat_word(
        &self,
        mut at: usize,
        repeat: usize,
        tail: usize,
        work: &mut usize,
    ) -> Result<Option<(Word<'_>, usize)>, String> {
        let mut word = Vec::new();
        for _ in 0..self.states.len() {
            analysis_charge(work)?;
            if at == repeat || at == tail {
                return Ok((!word.is_empty()).then_some((word, at)));
            }
            match self.states[at].edges.as_slice() {
                [Edge::Epsilon(next) | Edge::Action(next)] => at = *next,
                [Edge::Token(symbol, next)] if *symbol != PredictionSymbol::End => {
                    word.push(symbol);
                    at = *next;
                }
                _ => break,
            }
        }
        Ok(None)
    }

    fn project_tail_at(
        &self,
        at: usize,
        stop: usize,
        work: &mut usize,
    ) -> Result<Option<Vec<Word<'_>>>, String> {
        match self.states[at].edges.as_slice() {
            [Edge::First { .. }] => Ok(self
                .project_tail_arm(at, at, stop, work)?
                .map(|arm| arm.words)),
            [Edge::Epsilon(body), Edge::Epsilon(exit)] if *exit == stop => {
                if let Some(arm) = self.project_tail_arm(at, *body, stop, work)?
                    && let Some(path) = arm.guarded_path
                    && self
                        .decisions
                        .get(&format!("{path}/repeat"))
                        .is_some_and(|decision| {
                            decision.entries == [*body, stop] && decision.exit == Some(1)
                        })
                {
                    // The shortened tail has an explicit zero-token exit.
                    return Ok(Some(vec![Vec::new()]));
                }
                self.project_tail_choice(at, stop, work)
            }
            edges if edges.len() > 1 => self.project_tail_choice(at, stop, work),
            _ => Ok(None),
        }
    }

    fn project_after_prefix(
        &self,
        start: usize,
        from: usize,
        stop: usize,
        work: &mut usize,
    ) -> Result<Option<TrailingProbe<'_>>, String> {
        if self.first_guards.is_empty() {
            return Ok(None);
        }
        let mut pending = vec![from];
        let mut seen = BTreeSet::new();
        while let Some(at) = pending.pop() {
            analysis_charge(work)?;
            if at == stop || !seen.insert(at) {
                continue;
            }
            if at != from
                && let Some(alternatives) = self.project_tail_at(at, stop, work)?
                && self.separate_prefix(start, at, stop, &alternatives, work)?
            {
                return Ok(Some(TrailingProbe {
                    prefix: Vec::new(),
                    prefix_stop: Some(at),
                    shared_repeat: None,
                    alternatives,
                }));
            }
            if at != from
                && let Some((shared_repeat, alternatives)) =
                    self.shared_repeat_before_tail(at, stop, work)?
                && self.separate_prefix(start, at, stop, &alternatives, work)?
            {
                return Ok(Some(TrailingProbe {
                    prefix: Vec::new(),
                    prefix_stop: Some(at),
                    shared_repeat: Some(shared_repeat),
                    alternatives,
                }));
            }
            for edge in &self.states[at].edges {
                analysis_charge(work)?;
                match edge {
                    Edge::Epsilon(next) | Edge::Action(next) | Edge::Token(_, next) => {
                        pending.push(*next);
                    }
                    // Look for an inline tail only in the current rule.
                    Edge::Call { follow, .. } => pending.push(*follow),
                    Edge::First { .. } | Edge::Full { .. } => {}
                }
            }
        }
        Ok(None)
    }

    fn separate_prefix(
        &self,
        start: usize,
        tail: usize,
        stop: usize,
        alternatives: &[Word<'_>],
        work: &mut usize,
    ) -> Result<bool, String> {
        let mut starters = BTreeSet::new();
        for word in alternatives {
            analysis_charge(work)?;
            let Some(&symbol) = word.first() else {
                return Ok(false);
            };
            starters.insert(symbol);
        }
        let mut pending = vec![(start, false)];
        let mut seen = BTreeSet::new();
        while let Some((at, called)) = pending.pop() {
            analysis_charge(work)?;
            if at == tail && !called {
                continue;
            }
            if at == stop || at == tail {
                return Ok(false);
            }
            if !seen.insert((at, called)) {
                continue;
            }
            let state = &self.states[at];
            if state.edges.is_empty() {
                if called && state.rule_stop {
                    continue;
                }
                return Ok(false);
            }
            for edge in &state.edges {
                analysis_charge(work)?;
                match edge {
                    Edge::Epsilon(next) | Edge::Action(next) => pending.push((*next, called)),
                    Edge::Token(symbol, next)
                        if *symbol != PredictionSymbol::End && !starters.contains(symbol) =>
                    {
                        pending.push((*next, called));
                    }
                    Edge::Call { target, follow } => {
                        pending.push((*target, true));
                        pending.push((*follow, called));
                    }
                    _ => return Ok(false),
                }
            }
        }
        Ok(true)
    }

    fn project_tail_choice(
        &self,
        at: usize,
        stop: usize,
        work: &mut usize,
    ) -> Result<Option<Vec<Word<'_>>>, String> {
        // Bind the exact authored choice and its stop. A required suffix in
        // the probe, or a call into a separate rule, keeps the ordinary probe.
        let edges = self.states[at].edges.as_slice();
        let mut alternatives = Vec::new();
        let mut guarded_path = None;
        for edge in edges {
            analysis_charge(work)?;
            let Edge::Epsilon(entry) = edge else {
                return Ok(None);
            };
            let (body, optional) = match self.states[*entry].edges.as_slice() {
                [Edge::Epsilon(body), Edge::Epsilon(exit)] if *exit == stop => (*body, true),
                _ => (*entry, false),
            };
            let Some(arm) = self.project_tail_arm(*entry, body, stop, work)? else {
                return Ok(None);
            };
            if optional {
                if arm.guarded_path.is_none() {
                    return Ok(None);
                }
                alternatives.push(Vec::new());
            }
            guarded_path = guarded_path.or(arm.guarded_path);
            alternatives.extend(arm.words);
        }
        // The guarded arm's ancestry can identify the fan-out without
        // scanning other decisions or unrelated rules.
        while let Some((parent, child)) = guarded_path.and_then(|path| path.rsplit_once('/')) {
            analysis_charge(work)?;
            guarded_path = Some(parent);
            if !child.strip_prefix('a').is_some_and(|index| {
                !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
            }) {
                continue;
            }
            let Some(boundary) = self.decisions.get(&format!("{parent}/recovery")) else {
                continue;
            };
            if boundary.entries != [at, stop] {
                continue;
            }
            let Some(decision) = self.decisions.get(&format!("{parent}/choice")) else {
                continue;
            };
            if decision.entries.len() != edges.len() {
                return Ok(None);
            }
            for (entry, edge) in decision.entries.iter().zip(edges) {
                analysis_charge(work)?;
                if !matches!(edge, Edge::Epsilon(target) if target == entry) {
                    return Ok(None);
                }
            }
            return Ok(Some(alternatives));
        }
        Ok(None)
    }

    fn project_tail_arm(
        &self,
        entry: usize,
        mut at: usize,
        stop: usize,
        work: &mut usize,
    ) -> Result<Option<ProjectedArm<'_>>, String> {
        let mut word = Vec::new();
        for _ in 0..self.states.len() {
            analysis_charge(work)?;
            if at == stop {
                return Ok(Some(ProjectedArm {
                    words: vec![word],
                    guarded_path: None,
                }));
            }
            match self.states[at].edges.as_slice() {
                [Edge::Epsilon(next) | Edge::Action(next)] => at = *next,
                [Edge::Token(symbol, next)] if *symbol != PredictionSymbol::End => {
                    word.push(symbol);
                    at = *next;
                }
                [Edge::First { path, .. }] if self.states[at].continuation_guard.is_none() => {
                    // An already bound continuation guard may have been
                    // introduced by prediction preparation. Its operand
                    // cannot be abbreviated as an authored inline guard.
                    let Some(boundary) = self.decisions.get(&format!("{path}/recovery")) else {
                        return Ok(None);
                    };
                    if boundary.entries != [at, stop] && boundary.entries != [entry, stop] {
                        return Ok(None);
                    }
                    let Some(tokens) = self.first_guards.get(path) else {
                        return Ok(None);
                    };
                    let mut words = Vec::new();
                    for token in tokens {
                        analysis_charge(work)?;
                        if *token == PredictionSymbol::End {
                            return Ok(None);
                        }
                        let mut alternative = Vec::with_capacity(word.len() + 1);
                        for &symbol in &word {
                            analysis_charge(work)?;
                            alternative.push(symbol);
                        }
                        alternative.push(token);
                        words.push(alternative);
                    }
                    return Ok((!words.is_empty()).then_some(ProjectedArm {
                        words,
                        guarded_path: Some(path),
                    }));
                }
                _ => break,
            }
        }
        Ok(None)
    }
}

impl TrailingProbe<'_> {
    pub(super) fn has_distinct_start(
        &self,
        program: &ParserPrediction,
        start: usize,
        decision: &Decision,
        alternative: usize,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let mut starts = BTreeSet::new();
        if let Some(stop) = self.prefix_stop {
            let positions = program.visit_continuation_tokens(
                VecDeque::from([(start, Vec::new())]),
                None,
                remaining,
                Some(stop),
                false,
                |symbol, _, _| {
                    starts.insert(symbol.clone());
                },
            )?;
            if positions.contains(&(stop, Vec::new())) {
                for word in &self.alternatives {
                    charge(remaining)?;
                    let Some(&first) = word.first() else {
                        return Ok(false);
                    };
                    starts.insert(first.clone());
                }
            }
        } else if let Some(&first) = self.prefix.first() {
            starts.insert(first.clone());
        } else {
            for word in &self.alternatives {
                charge(remaining)?;
                let Some(&first) = word.first() else {
                    return Ok(false);
                };
                starts.insert(first.clone());
            }
        }
        let mut siblings = VecDeque::new();
        for (index, &entry) in decision.entries.iter().enumerate() {
            charge(remaining)?;
            if index != alternative {
                siblings.push_back((entry, Vec::new()));
            }
        }
        let mut distinct = true;
        program.visit_continuation_tokens(
            siblings,
            None,
            remaining,
            None,
            false,
            |symbol, _, _| distinct &= !starts.contains(symbol),
        )?;
        Ok(distinct)
    }

    pub(super) fn matches(
        mut self,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        scope: Option<&ScopedPredicate>,
    ) -> Result<bool, String> {
        for expected in self.prefix {
            if runtime_work_read(input, remaining, "full_choice_prefix")?.as_ref() != Some(expected)
            {
                return Ok(false);
            }
        }
        if let Some(repeat) = &self.shared_repeat {
            let hidden = repeat
                .called_rule
                .and_then(|rule| scope.and_then(|scope| scope.scoped_calls.get(&rule)));
            if let Some(hidden) = hidden {
                for _ in hidden {
                    charge(remaining)?;
                }
                input.enter_predicate_hidden(hidden, remaining)?;
            }
            let advanced = repeat.advance_before_tail(input, remaining);
            if hidden.is_some() {
                input.leave_predicate_hidden();
            }
            if !advanced? {
                return Ok(false);
            }
        }
        for index in 0.. {
            let mut complete = false;
            let mut continuing = false;
            for word in &self.alternatives {
                charge(remaining)?;
                complete |= word.len() == index;
                continuing |= word.len() > index;
            }
            if !continuing {
                return Ok(complete);
            }
            let token = runtime_work_read(input, remaining, "full_choice_token")?;
            if token
                .as_ref()
                .is_none_or(|symbol| *symbol == PredictionSymbol::End)
            {
                return Ok(complete);
            }
            // When a completed arm shares the prefix of a longer arm, the
            // isolated choice selects it only at the end of the probe input.
            for _ in &self.alternatives {
                charge(remaining)?;
            }
            self.alternatives
                .retain(|word| word.get(index).copied() == token.as_ref());
        }
        Ok(false)
    }
}

impl SharedRepeat<'_> {
    fn advance_before_tail(
        &self,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        loop {
            charge(remaining)?;
            let start = input.checkpoint()?;
            let first = runtime_work_read(input, remaining, "full_choice_repeat")?;
            let mut selected = None;
            for body in &self.bodies {
                charge(remaining)?;
                if body.word.first().copied() == first.as_ref() {
                    selected = Some(body);
                    break;
                }
            }
            let Some(body) = selected else {
                input.rewind(start)?;
                return Ok(true);
            };
            for (index, &expected) in body.word.iter().enumerate().skip(1) {
                if runtime_work_read(input, remaining, "full_choice_repeat")?.as_ref()
                    != Some(expected)
                {
                    if index > body.shared {
                        // The repeat was already selected at the first
                        // token beyond its common prefix with the tail.
                        return Ok(false);
                    }
                    input.rewind(start)?;
                    return Ok(true);
                }
            }
            if body.shared == body.word.len() {
                // The tail also matches the repetition word. Take the
                // repetition only if another tail can start just after it.
                charge(remaining)?;
                let end = input.checkpoint()?;
                let following = runtime_work_read(input, remaining, "full_choice_repeat_follow")?;
                if !following
                    .as_ref()
                    .is_some_and(|symbol| self.tail_starters.contains(symbol))
                {
                    input.rewind(start)?;
                    return Ok(true);
                }
                input.rewind(end)?;
            }
            if self.once {
                return Ok(true);
            }
        }
    }
}
