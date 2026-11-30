//! Native token prediction from retained terminal programs and grammar keywords.
//! Prediction commits when only one alternative remains; selected body recognition
//! stays in terminals.rs. Until patterns use an unconstrained prediction loop,
//! while body recognition stops at the first delimiter. This distinction matches
//! the pinned independent lexer controls; no exported decision tables are loaded.
use super::{
    Grammar,
    terminals::{Expression, Operation, Terminal},
};
use intersect_model::definitions::conversion::InvocationContext;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[path = "lexer_initial_prepared.rs"]
mod initial_prepared;
pub use initial_prepared::PreparedLexicalInitial;
pub(super) use initial_prepared::terminal_initials::PreparedTerminalInitials;
#[path = "lexer_initial_reuse.rs"]
mod initial_reuse;
use initial_reuse::InitialFrontier;
pub(super) use initial_reuse::ReusableLexicalInitial;
#[path = "lexer_transition_reuse.rs"]
mod transition_reuse;
use transition_reuse::{Current, Transitions};

const STEP_BUDGET_EXCEEDED: &str = "Execution step budget exceeded during lexical prediction";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Alternative {
    Keyword(String),
    Terminal(String),
    UnitKeyword(Vec<u16>),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Edge {
    low: u16,
    high: u16,
    target: usize,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CardinalityRecovery {
    Exit,
    FailAtEntry,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TokenLookahead {
    Inline,
    Table,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct CaseKeywordAliases {
    spellings: BTreeMap<String, String>,
    unit_spellings: Vec<(Vec<u16>, Vec<u16>)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct State {
    owner: usize,
    accepting: bool,
    #[serde(default, skip_serializing_if = "super::is_false")]
    recursive_boundary: bool,
    #[serde(default, skip_serializing_if = "super::is_false")]
    projects_eof: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token_lookahead: Option<TokenLookahead>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keyword_case: Option<Box<CaseKeywordAliases>>,
    epsilon: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    eof: Vec<usize>,
    edges: Vec<Edge>,
    /// The root of a local choice can retain its committed character set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovered_set: Option<Box<[(u16, u16)]>>,
    /// Corresponding states in the copies of a local choice's continuation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shared_continuation: Option<usize>,
    /// A local nongreedy decision gives its exit priority.
    #[serde(default, skip_serializing_if = "super::is_false")]
    prefer_scan_exit: bool,
    #[serde(default, skip_serializing_if = "super::is_false")]
    optional_choice: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cardinality_recovery: Option<CardinalityRecovery>,
    #[serde(
        default,
        alias = "scan_rewinds_on_failure",
        skip_serializing_if = "super::is_false"
    )]
    rewinds_on_failure: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LexerPrediction {
    alternatives: Vec<Alternative>,
    states: Vec<State>,
    roots: Vec<usize>,
}
#[derive(Clone, Copy, Default)]
struct RecursiveLookahead<'a> {
    targets: Option<&'a BTreeMap<String, Terminal>>,
    remaining: usize,
    project_eof: bool,
}

enum RecursiveConflict {
    RegularCompetitor,
    Unresolved,
}

const UNRESOLVED_RECURSION: &str = "Lexical decision depends on a recursive terminal call";

fn join_literal_repetitions(expression: &mut Expression) {
    match &mut expression.kind {
        Operation::Sequence(items) => {
            let mut remaining = std::mem::take(items).into_iter().peekable();
            while let Some(mut item) = remaining.next() {
                if item.cardinality == '1'
                    && let Some(next) = remaining.peek()
                    && next.cardinality == '*'
                    && matches!((&item.kind, &next.kind), (Operation::Literal(a), Operation::Literal(b)) if a == b)
                {
                    // A literal followed by zero or more copies has the
                    // same prediction loop as one or more copies.
                    item.cardinality = '+';
                    remaining.next();
                }
                join_literal_repetitions(&mut item);
                items.push(item);
            }
        }
        Operation::Alternative(items) => items.iter_mut().for_each(join_literal_repetitions),
        Operation::Call {
            body: Some(body), ..
        } => join_literal_repetitions(body),
        _ => {}
    }
}

#[derive(Default)]
struct ReachabilityStats {
    closures: usize,
    transitions: usize,
    transition_work: usize,
    closure_work: usize,
    eof_work: usize,
    pruned: usize,
}
impl LexerPrediction {
    pub(super) fn compile(
        grammar: &Grammar,
        lexical: &super::LexicalAdditions,
    ) -> Result<Self, String> {
        let (keywords, mut unit_keywords) = grammar.declared_literal_keywords();
        unit_keywords.extend(lexical.unit_keywords.iter().cloned());
        let keywords: BTreeSet<_> = keywords
            .into_iter()
            .chain(lexical.keywords.iter().cloned())
            .collect();
        let mut decision = Self::compile_bounded(|remaining| {
            Self::compile_token_decision(
                grammar,
                (&keywords, &unit_keywords),
                &lexical.parser_terminals,
                remaining,
            )
        })?;
        if grammar.profile == super::Profile::NativeV82
            && let Some(&root) = decision.roots.first()
        {
            decision.states[root].token_lookahead = match decision.requires_full_prediction(false) {
                Ok(true) => Some(TokenLookahead::Table),
                Ok(false) => Some(TokenLookahead::Inline),
                Err(error) if error == STEP_BUDGET_EXCEEDED => None,
                Err(error) => return Err(error),
            };
        }
        Ok(decision)
    }

    pub(super) fn compiled_keywords(&self, grammar: &Grammar) -> Vec<String> {
        let mut words: Vec<_> = self
            .alternatives
            .iter()
            .filter_map(|alternative| match alternative {
                Alternative::Keyword(word) => Some(word.clone()),
                _ => None,
            })
            .chain(grammar.keyword_aliases.keys().cloned())
            .chain(
                self.keyword_case()
                    .into_iter()
                    .flat_map(|case| case.spellings.keys().cloned()),
            )
            .collect();
        words.sort_unstable();
        words
    }

    pub(crate) fn has_unit_keywords(&self) -> bool {
        self.alternatives
            .iter()
            .any(|alternative| matches!(alternative, Alternative::UnitKeyword(_)))
    }

    fn compile_bounded(
        mut build: impl FnMut(usize) -> Result<Self, String>,
    ) -> Result<Self, String> {
        let mut remaining = 0;
        let mut previous_conflict = None;
        loop {
            let (program, conflict) = build(remaining)
                .and_then(|program| {
                    let conflict = program.recursive_conflict()?;
                    Ok((program, conflict))
                })
                .map_err(|error| {
                    if matches!(previous_conflict, Some(RecursiveConflict::Unresolved))
                        && error.contains("budget exceeded")
                    {
                        format!("{UNRESOLVED_RECURSION}. {error}")
                    } else {
                        error
                    }
                })?;
            match conflict {
                None => return Ok(program),
                Some(conflict) if remaining < 64 => {
                    // A truncated call can hide where the alternatives
                    // diverge. Expand each one and prove commitment again.
                    remaining += 1;
                    previous_conflict = Some(conflict);
                }
                Some(RecursiveConflict::Unresolved) => return Err(UNRESOLVED_RECURSION.into()),
                Some(RecursiveConflict::RegularCompetitor) => {
                    return Err("Recursive terminal lookahead nesting budget exceeded".into());
                }
            }
        }
    }

    fn compile_token_decision(
        grammar: &Grammar,
        (keywords, unit_keywords): (&BTreeSet<String>, &BTreeSet<Vec<u16>>),
        parser_terminals: &BTreeSet<String>,
        remaining: usize,
    ) -> Result<Self, String> {
        let mut decision = Self {
            alternatives: Vec::new(),
            states: Vec::new(),
            roots: Vec::new(),
        };
        if grammar.case_insensitive_keywords {
            decision.compile_case_insensitive_keywords(grammar, keywords, unit_keywords)?;
        } else {
            for keyword in keywords {
                if !grammar.keyword_aliases.contains_key(keyword) {
                    decision.add_keyword(
                        Alternative::Keyword(keyword.clone()),
                        &keyword.encode_utf16().collect::<Vec<_>>(),
                        |unit| (unit, unit),
                    )?;
                }
            }
            for keyword in unit_keywords {
                decision.add_keyword(
                    Alternative::UnitKeyword(keyword.clone()),
                    keyword,
                    |unit| (unit, unit),
                )?;
            }
        }
        // Xtext declaration order is the tie breaker after keyword priority.
        let helpers = if grammar.profile == super::Profile::NativeV82 {
            terminal_helpers(grammar, parser_terminals)
        } else {
            BTreeSet::new()
        };
        let mut terminals: Vec<_> = grammar
            .terminals
            .iter()
            .filter(|(name, terminal)| {
                !terminal.fragment
                    && !helpers.contains(name.as_str())
                    // An empty consuming range can leave a declaration in
                    // the grammar with no token path to commit to.
                    && (grammar.profile != super::Profile::NativeV82
                        || !super::terminals::requires_descending_range(&terminal.body))
            })
            .collect();
        terminals.sort_by_key(|(name, terminal)| {
            (
                grammar
                    .terminal_order
                    .iter()
                    .position(|candidate| candidate == *name),
                terminal.start,
            )
        });
        for (name, terminal) in terminals {
            let owner = decision.alternatives.len();
            decision
                .alternatives
                .push(Alternative::Terminal(name.clone()));
            let (start, end) = decision.root(owner)?;
            decision.expression(
                &terminal.body,
                start,
                end,
                owner,
                RecursiveLookahead {
                    targets: Some(&grammar.terminals),
                    remaining,
                    // Token choice can follow the continuation of an EOF
                    // assertion. The selected terminal still matches EOF.
                    project_eof: grammar.profile == super::Profile::NativeV82,
                },
            )?;
        }
        Ok(decision)
    }
    /// Reuse the token decision engine for alternatives within one terminal.
    pub(super) fn terminal_choices(items: &[Expression]) -> Result<Self, String> {
        Self::compile_terminal_choices(items, RecursiveLookahead::default(), &[], None, None)
    }

    pub(super) fn set_recovered_set(&mut self, ranges: Vec<(u16, u16)>) -> Result<(), String> {
        let root = self
            .roots
            .first()
            .and_then(|root| self.states.get_mut(*root))
            .ok_or("Missing recovered terminal choice root")?;
        root.recovered_set = Some(ranges.into_boxed_slice());
        Ok(())
    }

    pub(super) fn recovered_set(&self) -> Option<&[(u16, u16)]> {
        self.roots
            .first()
            .and_then(|root| self.states.get(*root))?
            .recovered_set
            .as_deref()
    }

    pub(super) fn contextual_terminal_choices(
        items: &[Expression],
        recursive_targets: Option<&BTreeMap<String, Terminal>>,
        project_eof: bool,
        consuming_scan_exits: &[&Expression],
    ) -> Result<Self, String> {
        Self::compile_bounded(|remaining| {
            Self::compile_terminal_choices(
                items,
                RecursiveLookahead {
                    targets: recursive_targets,
                    remaining,
                    project_eof,
                },
                consuming_scan_exits,
                None,
                None,
            )
        })
    }

    pub(super) fn contextual_alternatives(
        items: &[Expression],
        continuation: Expression,
        exit: Option<(Expression, bool)>,
        recursive_targets: Option<&BTreeMap<String, Terminal>>,
        project_eof: bool,
    ) -> Result<Self, String> {
        Self::compile_bounded(|remaining| {
            Self::compile_terminal_choices(
                items,
                RecursiveLookahead {
                    targets: recursive_targets,
                    remaining,
                    project_eof,
                },
                &[],
                Some(&continuation),
                exit.as_ref()
                    .map(|(expression, optional)| (expression, *optional)),
            )
        })
    }

    pub(super) fn contextual_scan_choices(
        items: &[Expression],
        mut continuation: Expression,
        recursive_targets: Option<&BTreeMap<String, Terminal>>,
        project_eof: bool,
        delimiter_contains_eof: bool,
        consuming_scan_exits: &[&Expression],
    ) -> Result<Self, String> {
        join_literal_repetitions(&mut continuation);
        Self::compile_bounded(|remaining| {
            let mut decision = Self::compile_terminal_choices(
                items,
                RecursiveLookahead {
                    targets: recursive_targets,
                    remaining,
                    project_eof,
                },
                consuming_scan_exits,
                Some(&continuation),
                None,
            )?;
            if decision.states.iter().any(|state| {
                state.recursive_boundary
                    && (delimiter_contains_eof || state.shared_continuation.is_none())
            }) {
                // A recursive delimiter or an EOF delimiter still needs an
                // independent commitment proof. A shared suffix can contain
                // recursion and its EOF assertion is checked by the matcher.
                for state in &mut decision.states {
                    state.shared_continuation = None;
                }
            } else {
                let root = *decision.roots.first().ok_or("Missing scan decision root")?;
                decision.states[root].prefer_scan_exit = true;
            }
            Ok(decision)
        })
    }

    fn add_keyword(
        &mut self,
        alternative: Alternative,
        units: &[u16],
        variants: fn(u16) -> (u16, u16),
    ) -> Result<(), String> {
        let owner = self.alternatives.len();
        self.alternatives.push(alternative);
        let (start, end) = self.root(owner)?;
        self.literal_with_variants(units, start, end, owner, variants)
    }

    fn compile_case_insensitive_keywords(
        &mut self,
        grammar: &Grammar,
        keywords: &BTreeSet<String>,
        unit_keywords: &BTreeSet<Vec<u16>>,
    ) -> Result<(), String> {
        use super::keyword_case;
        let spellings = keywords
            .iter()
            .filter(|word| !grammar.keyword_aliases.contains_key(*word))
            .map(|word| word.encode_utf16().collect::<Vec<_>>())
            .chain(unit_keywords.iter().cloned())
            .collect::<BTreeSet<_>>();
        // Xtext's keyword map keeps the last UTF-16 spelling for an equivalent
        // key. Only that spelling supplies the emitted lexer alternatives.
        let mut representatives = BTreeMap::new();
        let mut aliases = CaseKeywordAliases::default();
        let mut unique = Vec::new();
        for units in spellings.into_iter().rev() {
            let key = keyword_case::identity(&units);
            match representatives.entry(key) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(units.clone());
                    unique.push(units);
                }
                std::collections::btree_map::Entry::Occupied(entry) => {
                    if let (Ok(text), Ok(representative)) =
                        (String::from_utf16(&units), String::from_utf16(entry.get()))
                    {
                        aliases.spellings.insert(text, representative);
                    } else {
                        aliases.unit_spellings.push((units, entry.get().clone()));
                    }
                }
            }
        }
        aliases
            .unit_spellings
            .sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
        unique.sort_unstable_by(|left, right| {
            right.len().cmp(&left.len()).then_with(|| left.cmp(right))
        });
        for units in unique {
            let alternative = String::from_utf16(&units)
                .map(Alternative::Keyword)
                .unwrap_or_else(|_| Alternative::UnitKeyword(units.clone()));
            self.add_keyword(alternative, &units, keyword_case::variants)?;
        }
        if let Some(&root) = self.roots.first() {
            self.states[root].keyword_case = Some(Box::new(aliases));
        }
        Ok(())
    }

    fn compile_terminal_choices(
        items: &[Expression],
        lookahead: RecursiveLookahead<'_>,
        consuming_scan_exits: &[&Expression],
        continuation: Option<&Expression>,
        exit: Option<(&Expression, bool)>,
    ) -> Result<Self, String> {
        let mut decision = Self {
            alternatives: Vec::new(),
            states: Vec::new(),
            roots: Vec::new(),
        };
        for (owner, item) in items.iter().enumerate() {
            decision
                .alternatives
                .push(Alternative::Terminal(owner.to_string()));
            let (start, end) = decision.root(owner)?;
            if let Some(continuation) = continuation {
                let next = decision.state(owner)?;
                decision.expression(item, start, next, owner, lookahead)?;
                let first_state = decision.states.len();
                decision.expression(continuation, next, end, owner, lookahead)?;
                decision.states[end].shared_continuation = Some(0);
                decision.states[next].shared_continuation = Some(1);
                for (offset, state) in decision.states[first_state..].iter_mut().enumerate() {
                    state.shared_continuation = Some(offset + 2);
                }
            } else {
                decision.expression(item, start, end, owner, lookahead)?;
            }
        }
        if let Some((exit, optional)) = exit {
            let owner = items.len();
            decision
                .alternatives
                .push(Alternative::Terminal(owner.to_string()));
            let (start, end) = decision.root(owner)?;
            decision.expression(exit, start, end, owner, lookahead)?;
            decision.states[end].shared_continuation = Some(0);
            if optional && let Some(&root) = decision.roots.first() {
                decision.states[root].optional_choice = true;
            }
        }
        let mut scan_exit_work = Some(10_000);
        for exit in consuming_scan_exits {
            // Owner 1 exits after a consuming prefix. The remaining suffix
            // keeps its own recognition and recovery.
            let (start, end) = decision.root(1)?;
            decision.expression(exit, start, end, 1, lookahead)?;
            let initial = decision
                .closure([start], &mut scan_exit_work)
                .map_err(|_| "Grammar prediction budget exceeded")?;
            let mut edges = Vec::new();
            for index in initial {
                for edge in &decision.states[index].edges {
                    Self::consume(&mut scan_exit_work)
                        .map_err(|_| "Grammar prediction budget exceeded")?;
                    edges.push(edge.clone());
                }
            }
            decision.states[start].edges = edges;
            decision.states[start].epsilon.clear();
        }
        if let Some(&root) = decision.roots.first() {
            decision.states[root].projects_eof = lookahead.project_eof;
        }
        Ok(decision)
    }

    pub(super) fn choice_exit(&self) -> Option<usize> {
        (self.alternatives.len() > 2 && self.has_shared_continuation())
            .then(|| self.alternatives.len() - 1)
    }

    pub(super) fn configure_cardinality_recovery(&mut self, nongreedy: bool) -> Result<(), String> {
        let recovery = match self.requires_full_prediction(nongreedy) {
            Ok(true) => CardinalityRecovery::FailAtEntry,
            Ok(false) => CardinalityRecovery::Exit,
            // An inconclusive proof does not change grammar admission.
            Err(error) if error == STEP_BUDGET_EXCEEDED => CardinalityRecovery::Exit,
            Err(error) => return Err(error),
        };
        let root = self
            .roots
            .first()
            .and_then(|root| self.states.get_mut(*root))
            .ok_or("Missing terminal cardinality decision root")?;
        root.cardinality_recovery = Some(recovery);
        root.prefer_scan_exit = nongreedy;
        Ok(())
    }

    pub(super) fn prefers_scan_exit(&self) -> bool {
        self.roots
            .first()
            .and_then(|root| self.states.get(*root))
            .is_some_and(|state| state.prefer_scan_exit)
    }

    pub(super) fn configure_lookahead_recovery(&mut self, nongreedy: bool) -> Result<(), String> {
        let rewind = match self.requires_full_prediction(nongreedy) {
            Ok(rewind) => rewind,
            Err(error) if error == STEP_BUDGET_EXCEEDED => false,
            Err(error) => return Err(error),
        };
        let root = self
            .roots
            .first()
            .and_then(|root| self.states.get_mut(*root))
            .ok_or("Missing local terminal decision root")?;
        root.rewinds_on_failure = rewind;
        Ok(())
    }

    pub(super) fn rewinds_on_failure(&self) -> bool {
        self.roots
            .first()
            .and_then(|root| self.states.get(*root))
            .is_some_and(|state| state.rewinds_on_failure)
    }

    pub(super) fn cardinality_fails_at_entry(&self) -> bool {
        matches!(
            self.cardinality_recovery(),
            Some(CardinalityRecovery::FailAtEntry)
        )
    }

    pub(super) fn cardinality_exit_on_no_match(&self) -> Option<usize> {
        self.choice_exit().or_else(|| {
            matches!(self.cardinality_recovery(), Some(CardinalityRecovery::Exit)).then_some(1)
        })
    }
    fn cardinality_recovery(&self) -> Option<CardinalityRecovery> {
        self.roots
            .first()
            .and_then(|root| self.states.get(*root))
            .and_then(|state| state.cardinality_recovery)
    }
    pub(super) fn projects_eof(&self) -> bool {
        self.roots
            .first()
            .and_then(|root| self.states.get(*root))
            .is_some_and(|state| state.projects_eof)
    }
    fn state(&mut self, owner: usize) -> Result<usize, String> {
        if self.states.len() >= 10_000 {
            return Err("Grammar prediction budget exceeded".into());
        }
        let index = self.states.len();
        self.states.push(State {
            owner,
            accepting: false,
            recursive_boundary: false,
            projects_eof: false,
            token_lookahead: None,
            keyword_case: None,
            recovered_set: None,
            shared_continuation: None,
            prefer_scan_exit: false,
            optional_choice: false,
            cardinality_recovery: None,
            rewinds_on_failure: false,
            epsilon: Vec::new(),
            eof: Vec::new(),
            edges: Vec::new(),
        });
        Ok(index)
    }
    fn root(&mut self, owner: usize) -> Result<(usize, usize), String> {
        let start = self.state(owner)?;
        let end = self.state(owner)?;
        self.roots.push(start);
        self.states[end].accepting = true;
        Ok((start, end))
    }
    fn epsilon(&mut self, start: usize, end: usize) {
        self.states[start].epsilon.push(end);
    }
    fn edge(&mut self, start: usize, end: usize, low: u16, high: u16) {
        self.states[start].edges.push(Edge {
            low,
            high,
            target: end,
        });
    }
    fn keyword_case(&self) -> Option<&CaseKeywordAliases> {
        self.roots
            .first()
            .and_then(|root| self.states.get(*root))
            .and_then(|state| state.keyword_case.as_deref())
    }

    pub(crate) fn case_insensitive_keywords(&self) -> bool {
        self.keyword_case().is_some()
    }

    pub(super) fn keyword_spelling<'a>(&'a self, authored: &'a str) -> &'a str {
        self.keyword_case()
            .and_then(|case| case.spellings.get(authored))
            .map_or(authored, String::as_str)
    }

    pub(super) fn unit_keyword_spelling<'a>(&'a self, authored: &'a [u16]) -> &'a [u16] {
        self.keyword_case()
            .and_then(|case| {
                let index = case
                    .unit_spellings
                    .binary_search_by(|(units, _)| units.as_slice().cmp(authored))
                    .ok()?;
                Some(case.unit_spellings[index].1.as_slice())
            })
            .unwrap_or(authored)
    }

    pub(super) fn keyword_unit_matches(&self, expected: u16, actual: u16) -> bool {
        let (lower, upper) = self.keyword_unit_variants(expected);
        actual == lower || actual == upper
    }

    pub(super) fn keyword_unit_variants(&self, expected: u16) -> (u16, u16) {
        if self.case_insensitive_keywords() {
            super::keyword_case::variants(expected)
        } else {
            (expected, expected)
        }
    }

    pub(super) fn keyword_prefix_bytes(&self, input: &str, keyword: &str) -> Option<usize> {
        if !self.case_insensitive_keywords() {
            return input.starts_with(keyword).then_some(keyword.len());
        }
        let mut expected = keyword.encode_utf16().peekable();
        let mut bytes = 0;
        for ch in input.chars() {
            if expected.peek().is_none() {
                break;
            }
            for &mut unit in ch.encode_utf16(&mut [0; 2]) {
                if !self.keyword_unit_matches(expected.next()?, unit) {
                    return None;
                }
            }
            bytes += ch.len_utf8();
        }
        expected.next().is_none().then_some(bytes)
    }

    fn literal(
        &mut self,
        text: &[u16],
        start: usize,
        end: usize,
        owner: usize,
    ) -> Result<(), String> {
        self.literal_with_variants(text, start, end, owner, |unit| (unit, unit))
    }

    fn literal_with_variants(
        &mut self,
        text: &[u16],
        mut start: usize,
        end: usize,
        owner: usize,
        variants: fn(u16) -> (u16, u16),
    ) -> Result<(), String> {
        if text.is_empty() {
            self.epsilon(start, end);
        }
        for (index, &unit) in text.iter().enumerate() {
            let target = if index + 1 == text.len() {
                end
            } else {
                self.state(owner)?
            };
            let (lower, upper) = variants(unit);
            self.edge(start, target, lower, lower);
            if upper != lower {
                self.edge(start, target, upper, upper);
            }
            start = target;
        }
        Ok(())
    }
    fn expression(
        &mut self,
        expr: &Expression,
        start: usize,
        end: usize,
        owner: usize,
        lookahead: RecursiveLookahead<'_>,
    ) -> Result<(), String> {
        let inner_start = self.state(owner)?;
        let inner_end = self.state(owner)?;
        self.epsilon(start, inner_start);
        self.epsilon(inner_end, end);
        if matches!(expr.cardinality, '?' | '*') {
            self.epsilon(start, end);
        }
        if matches!(expr.cardinality, '*' | '+') {
            self.epsilon(inner_end, inner_start);
        }
        match &expr.kind {
            Operation::Literal(text) => self.literal(text, inner_start, inner_end, owner)?,
            Operation::Range(low, high) => {
                if low <= high {
                    self.edge(inner_start, inner_end, *low, *high);
                }
            }
            Operation::Wildcard | Operation::CommittedWildcard => {
                self.edge(inner_start, inner_end, 0, u16::MAX)
            }
            Operation::Eof if lookahead.project_eof => self.epsilon(inner_start, inner_end),
            Operation::Eof => self.states[inner_start].eof.push(inner_end),
            Operation::NotCharacters(_) | Operation::Negated { .. } => {
                for &(low, high) in &expr.first {
                    self.edge(inner_start, inner_end, low, high);
                }
            }
            Operation::Until(delimiter) => {
                self.edge(inner_start, inner_start, 0, u16::MAX);
                self.literal(delimiter, inner_start, inner_end, owner)?;
            }
            Operation::UntilOperand { operand, decision } => {
                // Prediction overapproximates the loop; the separate local
                // nongreedy decision governs committed body recognition.
                self.edge(inner_start, inner_start, 0, u16::MAX);
                self.expression(
                    operand,
                    inner_start,
                    inner_end,
                    owner,
                    RecursiveLookahead {
                        project_eof: lookahead.project_eof
                            || decision.as_ref().is_some_and(Self::projects_eof),
                        ..lookahead
                    },
                )?;
            }
            Operation::Call { name, body } => {
                let target = body
                    .as_ref()
                    .ok_or_else(|| format!("Unresolved terminal call {name}"))?;
                self.expression(target, inner_start, inner_end, owner, lookahead)?;
            }
            Operation::RecursiveRoot { body, .. } => {
                self.expression(body, inner_start, inner_end, owner, lookahead)?;
            }
            Operation::RecursiveCall(name) | Operation::NullableRecursiveCall { name, .. }
                if lookahead.remaining > 0 =>
            {
                let target = lookahead
                    .targets
                    .and_then(|targets| targets.get(name))
                    .ok_or_else(|| format!("Unresolved recursive terminal call {name}"))?;
                self.expression(
                    &target.body,
                    inner_start,
                    inner_end,
                    owner,
                    RecursiveLookahead {
                        remaining: lookahead.remaining - 1,
                        ..lookahead
                    },
                )?;
            }
            Operation::RecursiveCall(_) | Operation::NullableRecursiveCall { .. } => {
                // An empty call passes control to the suffix. Prediction
                // must commit by the first unit of a consuming call.
                if let Operation::NullableRecursiveCall { eof_only, .. } = &expr.kind {
                    if *eof_only {
                        self.states[inner_start].eof.push(inner_end);
                    } else {
                        self.epsilon(inner_start, inner_end);
                    }
                }
                if !expr.first.is_empty() {
                    let boundary = self.state(owner)?;
                    self.states[boundary].recursive_boundary = true;
                    for &(low, high) in &expr.first {
                        self.edge(inner_start, boundary, low, high);
                    }
                }
            }
            Operation::Alternative(items) => {
                for item in items {
                    self.expression(item, inner_start, inner_end, owner, lookahead)?;
                }
            }
            Operation::Sequence(items) => {
                let mut cursor = inner_start;
                for (index, item) in items.iter().enumerate() {
                    let target = if index + 1 == items.len() {
                        inner_end
                    } else {
                        self.state(owner)?
                    };
                    self.expression(item, cursor, target, owner, lookahead)?;
                    cursor = target;
                }
                if items.is_empty() {
                    self.epsilon(inner_start, inner_end);
                }
            }
        }
        Ok(())
    }
    pub fn alternative(&self, index: usize) -> Result<&Alternative, String> {
        self.alternatives
            .get(index)
            .ok_or_else(|| "Invalid lexical alternative".into())
    }
    pub(super) fn alternatives(&self) -> &[Alternative] {
        &self.alternatives
    }
    fn consume(work: &mut Option<usize>) -> Result<(), String> {
        if let Some(remaining) = work {
            if *remaining == 0 {
                return Err(STEP_BUDGET_EXCEEDED.into());
            }
            *remaining -= 1;
        }
        Ok(())
    }
    fn consume_observed(
        work: &mut Option<usize>,
        observation: Option<&InvocationContext<'_>>,
    ) -> Result<(), String> {
        // A finite local clamp never resets the SAME observer's remaining pool.
        // Precharge before each existing canonical work unit.
        if work.is_some_and(|left| left == 0) {
            return Self::consume(work);
        }
        if let Some(observation) = observation {
            observation.work(1)?;
        }
        Self::consume(work)
    }
    fn measure_work<T>(
        work: &mut Option<usize>,
        run: impl FnOnce(&mut Option<usize>) -> Result<T, String>,
    ) -> Result<(T, usize), String> {
        let initial = work.unwrap_or(usize::MAX);
        let mut counter = Some(initial);
        let result = run(&mut counter);
        if work.is_some() {
            *work = counter;
        }
        result.map(|value| (value, initial - counter.unwrap_or(initial)))
    }
    fn closure(
        &self,
        initial: impl IntoIterator<Item = usize>,
        work: &mut Option<usize>,
    ) -> Result<BTreeSet<usize>, String> {
        self.closure_observed(initial, work, None)
    }
    fn closure_observed(
        &self,
        initial: impl IntoIterator<Item = usize>,
        work: &mut Option<usize>,
        observation: Option<&InvocationContext<'_>>,
    ) -> Result<BTreeSet<usize>, String> {
        let mut result: BTreeSet<_> = initial.into_iter().collect();
        let mut pending: Vec<_> = result.iter().copied().collect();
        while let Some(index) = pending.pop() {
            Self::consume_observed(work, observation)?;
            let state = self
                .states
                .get(index)
                .ok_or("Invalid lexical prediction state")?;
            for &next in &state.epsilon {
                Self::consume_observed(work, observation)?;
                if result.insert(next) {
                    pending.push(next);
                }
            }
        }
        self.prune_shared_continuation(&mut result, work, observation)?;
        Ok(result)
    }

    fn prune_shared_continuation(
        &self,
        states: &mut BTreeSet<usize>,
        work: &mut Option<usize>,
        observation: Option<&InvocationContext<'_>>,
    ) -> Result<(), String> {
        // A choice allocates its first root and accepting state before either
        // branch body. Only local alternatives attach continuation identities.
        if !self.has_shared_continuation() {
            return Ok(());
        }
        let prefer_scan_exit = self.states[0].prefer_scan_exit;
        let mut preferred = BTreeMap::new();
        let mut disabled = BTreeSet::new();
        for &index in states.iter() {
            Self::consume_observed(work, observation)?;
            let state = &self.states[index];
            if let Some(position) = state.shared_continuation {
                let owner = preferred.entry(position).or_insert(state.owner);
                if *owner != state.owner {
                    // Ordinary choices prefer their first alternative. A
                    // scan that can reach the same suffix prefers to exit.
                    if prefer_scan_exit && state.owner > *owner {
                        disabled.insert(*owner);
                        *owner = state.owner;
                    } else {
                        disabled.insert(state.owner);
                    }
                }
            }
        }
        if !disabled.is_empty() {
            states.retain(|index| !disabled.contains(&self.states[*index].owner));
        }
        Ok(())
    }

    fn has_shared_continuation(&self) -> bool {
        self.states
            .get(1)
            .is_some_and(|state| state.shared_continuation.is_some())
    }
    pub(crate) fn predict_document_units(
        &self,
        input: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
    ) -> Result<LexicalDecision, String> {
        self.predict_units_with_policy(input, work, false)
    }

    pub fn predict(&self, input: &str, work: &mut Option<usize>) -> Result<usize, String> {
        self.predict_units(input.encode_utf16(), work)
    }
    /// In the pinned lexer, an unresolved cycle or a decision with at least
    /// ten states uses full prediction. Failure then leaves both bodies
    /// unentered. Count the reachable sets before commitment and one stop
    /// state per selectable owner, using the same grammar edges as execution.
    fn requires_full_prediction(&self, nongreedy: bool) -> Result<bool, String> {
        const INLINE_STATE_LIMIT: usize = 10;
        let mut work = Some(10_000);
        let mut stats = ReachabilityStats::default();
        let initial = self.closure(self.roots.iter().copied(), &mut work)?;
        let mut visited = BTreeMap::new();
        let mut committed = BTreeSet::new();
        let mut pending = vec![(initial, false)];
        while let Some((current, finished)) = pending.pop() {
            if finished {
                visited.insert(current, true);
                continue;
            }
            match visited.get(&current) {
                Some(false) => return Ok(true),
                Some(true) => continue,
                None => {}
            }
            let (owners, accepting) = self.frontier_owners(&current, &mut work)?;
            if owners.len() == 1 {
                committed.extend(owners.into_iter().map(|owner| (owner, None)));
            } else if nongreedy && !accepting.is_empty() {
                // A consuming delimiter and the delimiter with its suffix
                // can reach separate accepting states for the same exit.
                committed.extend(current.iter().filter_map(|&index| {
                    let state = &self.states[index];
                    state.accepting.then_some((state.owner, Some(index)))
                }));
            } else {
                committed.extend(accepting.first().map(|&owner| (owner, None)));
                let transitions = self.interval_targets(&current, &mut work, &mut stats)?;
                visited.insert(current.clone(), false);
                pending.push((current, true));
                for (_, targets) in transitions {
                    if !targets.is_empty() {
                        pending.push((self.closure(targets, &mut work)?, false));
                    }
                }
            }
            if visited.len() + committed.len() >= INLINE_STATE_LIMIT {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn recursive_conflict(&self) -> Result<Option<RecursiveConflict>, String> {
        if !self.states.iter().any(|state| state.recursive_boundary) {
            return Ok(None);
        }
        let mut previous = vec![Vec::new(); self.states.len()];
        let mut reaches_boundary = BTreeSet::new();
        let mut pending = Vec::new();
        for (index, state) in self.states.iter().enumerate() {
            if state.recursive_boundary {
                reaches_boundary.insert(index);
                pending.push(index);
            }
            for target in state
                .epsilon
                .iter()
                .chain(state.eof.iter())
                .copied()
                .chain(state.edges.iter().map(|edge| edge.target))
            {
                previous[target].push(index);
            }
        }
        while let Some(index) = pending.pop() {
            for &parent in &previous[index] {
                if reaches_boundary.insert(parent) {
                    pending.push(parent);
                }
            }
        }
        let mut work = Some(10_000);
        let mut stats = ReachabilityStats::default();
        let initial = self.closure(self.roots.iter().copied(), &mut work)?;
        let mut seen = BTreeSet::from([initial.clone()]);
        let mut pending = VecDeque::from([initial]);
        while let Some(current) = pending.pop_front() {
            if current.is_disjoint(&reaches_boundary) {
                continue;
            }
            let (owners, accepting) = self.frontier_owners(&current, &mut work)?;
            if owners.len() <= 1 || (self.prefers_scan_exit() && !accepting.is_empty()) {
                // The scan commits at this frontier before inspecting the
                // rest of a recursive suffix.
                continue;
            }
            if let Some(boundary) = current
                .iter()
                .map(|&index| &self.states[index])
                .find(|state| state.recursive_boundary)
            {
                if current.iter().all(|&index| {
                    self.states[index].owner == boundary.owner || !reaches_boundary.contains(&index)
                }) {
                    return Ok(Some(RecursiveConflict::RegularCompetitor));
                }
                return Ok(Some(RecursiveConflict::Unresolved));
            }
            for (_, targets) in self.interval_targets(&current, &mut work, &mut stats)? {
                if targets.is_disjoint(&reaches_boundary) {
                    continue;
                }
                let closure = self.closure(targets, &mut work)?;
                if seen.insert(closure.clone()) {
                    pending.push_back(closure);
                }
            }
        }
        Ok(None)
    }
    /// Explore the existing prediction graph, including early commitment and
    /// EOF. A selectable alternative is only potentially recognizable by its
    /// body; a never-selectable terminal is provably unreachable.
    pub(super) fn unreachable_terminal(&self) -> Result<Option<&str>, String> {
        self.unreachable_with_budget(10_000)
    }
    pub(super) fn proven_unreachable_branch(&self) -> Result<Option<usize>, String> {
        match self.unreachable_measured(10_000, &mut ReachabilityStats::default()) {
            Ok(Some(branch)) => branch
                .parse()
                .map(Some)
                .map_err(|_| "Missing terminal choice branch index".into()),
            Ok(None) => Ok(None),
            // Exhausting the proof leaves reachability undecided.
            Err(error) if error == STEP_BUDGET_EXCEEDED => Ok(None),
            Err(error) => Err(error),
        }
    }
    fn unreachable_with_budget(&self, budget: usize) -> Result<Option<&str>, String> {
        let mut stats = ReachabilityStats::default();
        self.unreachable_measured(budget, &mut stats).map_err(|message| {
            if message == "Execution step budget exceeded during lexical prediction" {
                format!("Lexical reachability analysis budget exceeded (inconclusive): {} states, {} closures, {} interval transitions, {} pruned; transition work {}, successor closure work {}, EOF work {}", self.states.len(), stats.closures, stats.transitions, stats.pruned, stats.transition_work, stats.closure_work, stats.eof_work)
            } else {
                message
            }
        })
    }
    fn unreachable_measured(
        &self,
        budget: usize,
        stats: &mut ReachabilityStats,
    ) -> Result<Option<&str>, String> {
        let mut work = Some(budget);
        let mut possible = BTreeSet::new();
        let initial = self.closure(self.roots.iter().copied(), &mut work)?;
        let mut seen = BTreeSet::from([initial.clone()]);
        let mut pending = VecDeque::from([initial]);
        while let Some(current) = pending.pop_front() {
            stats.closures += 1;
            let mut owners = BTreeSet::new();
            let mut accepting = BTreeSet::new();
            for &index in &current {
                Self::consume(&mut work)?;
                let state = self
                    .states
                    .get(index)
                    .ok_or("Invalid lexical prediction state")?;
                owners.insert(state.owner);
                if state.accepting {
                    accepting.insert(state.owner);
                }
            }
            if owners.len() == 1 {
                possible.extend(owners);
            } else if owners.iter().all(|owner| {
                possible.contains(owner)
                    || matches!(
                        self.alternatives.get(*owner),
                        Some(Alternative::Keyword(_) | Alternative::UnitKeyword(_))
                    )
            }) {
                // Every NFA edge preserves its token owner. This branch cannot
                // reach an unproven terminal, even if it can select keywords.
                stats.pruned += 1;
            } else {
                let mut at_eof = current.clone();
                let before = work.unwrap_or(0);
                let result = self.close_eof(&mut at_eof, &mut work);
                stats.eof_work += before - work.unwrap_or(0);
                result?;
                let mut eof_owner = None;
                for &index in &at_eof {
                    Self::consume(&mut work)?;
                    let state = self
                        .states
                        .get(index)
                        .ok_or("Invalid lexical prediction state")?;
                    if state.accepting {
                        eof_owner = Some(
                            eof_owner.map_or(state.owner, |owner: usize| owner.min(state.owner)),
                        );
                    }
                }
                possible.extend(eof_owner);
                // Every UTF-16 unit in an interval has the same outgoing edges.
                // Including surrogate units overapproximates possible inputs;
                // it cannot create a false unreachability conclusion.
                let before = work.unwrap_or(0);
                let result = self.interval_targets(&current, &mut work, stats);
                stats.transition_work += before - work.unwrap_or(0);
                for (_, targets) in result? {
                    if targets.is_empty() {
                        possible.extend(accepting.first().copied());
                    } else {
                        let before = work.unwrap_or(0);
                        let result = self.closure(targets, &mut work);
                        stats.closure_work += before - work.unwrap_or(0);
                        let next = result?;
                        if seen.insert(next.clone()) {
                            pending.push_back(next);
                        }
                    }
                }
            }
            if self
                .alternatives
                .iter()
                .enumerate()
                .all(|(index, alternative)| {
                    !matches!(alternative, Alternative::Terminal(_)) || possible.contains(&index)
                })
            {
                return Ok(None);
            }
        }
        Ok(self.alternatives.iter().enumerate().find_map(
            |(index, alternative)| match alternative {
                Alternative::Terminal(name) if !possible.contains(&index) => Some(name.as_str()),
                _ => None,
            },
        ))
    }
    /// Sweep inclusive edge ranges once instead of rescanning every edge for
    /// each character interval. Reference counts retain overlapping edges to
    /// the same target. This partitions the same graph used by `advance`.
    fn interval_targets(
        &self,
        current: &BTreeSet<usize>,
        work: &mut Option<usize>,
        stats: &mut ReachabilityStats,
    ) -> Result<Vec<(u16, BTreeSet<usize>)>, String> {
        self.interval_targets_observed(current, work, stats, None)
    }
    fn interval_targets_observed(
        &self,
        current: &BTreeSet<usize>,
        work: &mut Option<usize>,
        stats: &mut ReachabilityStats,
        observation: Option<&InvocationContext<'_>>,
    ) -> Result<Vec<(u16, BTreeSet<usize>)>, String> {
        let mut events: BTreeMap<u32, Vec<(usize, bool)>> = BTreeMap::new();
        events.entry(0).or_default();
        for &index in current {
            let state = self
                .states
                .get(index)
                .ok_or("Invalid lexical prediction state")?;
            for edge in &state.edges {
                Self::consume_observed(work, observation)?;
                events
                    .entry(u32::from(edge.low))
                    .or_default()
                    .push((edge.target, true));
                events
                    .entry(u32::from(edge.high) + 1)
                    .or_default()
                    .push((edge.target, false));
            }
        }
        let mut active: BTreeMap<usize, usize> = BTreeMap::new();
        let mut intervals = Vec::new();
        for (low, changes) in events {
            if low == 65_536 {
                break;
            }
            for (target, entering) in changes {
                Self::consume_observed(work, observation)?;
                if entering {
                    *active.entry(target).or_default() += 1;
                } else {
                    let count = active
                        .get_mut(&target)
                        .ok_or("Invalid lexical interval boundary")?;
                    *count -= 1;
                    if *count == 0 {
                        active.remove(&target);
                    }
                }
            }
            Self::consume_observed(work, observation)?;
            stats.transitions += 1;
            let mut targets = BTreeSet::new();
            for &target in active.keys() {
                Self::consume_observed(work, observation)?;
                targets.insert(target);
            }
            intervals.push((low as u16, targets));
        }
        Ok(intervals)
    }
    fn close_eof(
        &self,
        current: &mut BTreeSet<usize>,
        work: &mut Option<usize>,
    ) -> Result<(), String> {
        let mut pending: Vec<_> = current.iter().copied().collect();
        while let Some(index) = pending.pop() {
            Self::consume(work)?;
            let state = self
                .states
                .get(index)
                .ok_or("Invalid lexical prediction state")?;
            for &target in state.eof.iter().chain(&state.epsilon) {
                Self::consume(work)?;
                if current.insert(target) {
                    pending.push(target);
                }
            }
        }
        self.prune_shared_continuation(current, work, None)
    }
    fn advance(
        &self,
        current: &BTreeSet<usize>,
        unit: u16,
        work: &mut Option<usize>,
    ) -> Result<BTreeSet<usize>, String> {
        let mut targets = BTreeSet::new();
        for &index in current {
            let state = self
                .states
                .get(index)
                .ok_or("Invalid lexical prediction state")?;
            for edge in &state.edges {
                Self::consume(work)?;
                if edge.low <= unit && unit <= edge.high {
                    targets.insert(edge.target);
                }
            }
        }
        Ok(targets)
    }

    fn max_unit_eof_targets(
        &self,
        current: &BTreeSet<usize>,
        work: &mut Option<usize>,
    ) -> Result<BTreeSet<usize>, String> {
        let mut targets = BTreeSet::new();
        for &index in current {
            let state = self
                .states
                .get(index)
                .ok_or("Invalid lexical prediction state")?;
            for edge in &state.edges {
                Self::consume(work)?;
                // A full-width decision distinguishes EOF from 0xFFFF.
                if edge.low == 0 {
                    return Ok(BTreeSet::new());
                }
                if edge.high == u16::MAX {
                    targets.insert(edge.target);
                }
            }
        }
        Ok(targets)
    }
    pub(super) fn predict_units(
        &self,
        units: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
    ) -> Result<usize, String> {
        self.predict_units_with_policy(units, work, false)?
            .selected()
    }
    /// Reuse only complete input-independent first-frontier facts. All input,
    /// transitions, commitment, EOF and terminal-body work remains canonical.
    pub(crate) fn predict_document_units_with_prepared_initial(
        &self,
        input: impl Iterator<Item = u16>,
        prepared: &PreparedLexicalInitial<'_>,
        work: &mut Option<usize>,
    ) -> Result<LexicalDecision, String> {
        self.predict_units_with_initial::<true>(input, work, false, Some(prepared))
    }
    fn frontier_owners(
        &self,
        current: &BTreeSet<usize>,
        work: &mut Option<usize>,
    ) -> Result<(BTreeSet<usize>, BTreeSet<usize>), String> {
        self.frontier_owners_observed(current, work, None)
    }
    fn frontier_owners_observed(
        &self,
        current: &BTreeSet<usize>,
        work: &mut Option<usize>,
        observation: Option<&InvocationContext<'_>>,
    ) -> Result<(BTreeSet<usize>, BTreeSet<usize>), String> {
        let mut owners = BTreeSet::new();
        let mut accepting = BTreeSet::new();
        for &index in current {
            Self::consume_observed(work, observation)?;
            let state = self
                .states
                .get(index)
                .ok_or("Invalid lexical prediction state")?;
            owners.insert(state.owner);
            if state.accepting {
                accepting.insert(state.owner);
            }
        }
        Ok((owners, accepting))
    }
    pub(super) fn predict_units_with_policy(
        &self,
        units: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
        nongreedy: bool,
    ) -> Result<LexicalDecision, String> {
        self.predict_units_with_initial::<false>(units, work, nongreedy, None)
    }
    fn predict_units_with_initial<const PREPARED: bool>(
        &self,
        units: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
        nongreedy: bool,
        prepared: Option<&PreparedLexicalInitial<'_>>,
    ) -> Result<LexicalDecision, String> {
        self.predict_units_with_frontier::<PREPARED>(units, work, nongreedy, prepared, None, None)
    }
    fn predict_units_with_frontier<const PREPARED: bool>(
        &self,
        mut units: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
        nongreedy: bool,
        prepared: Option<&PreparedLexicalInitial<'_>>,
        initial: Option<InitialFrontier<'_>>,
        mut transitions: Option<&mut Transitions<'_>>,
    ) -> Result<LexicalDecision, String> {
        let first_root = self.roots.first().and_then(|root| self.states.get(*root));
        let token_lookahead = first_root.and_then(|state| state.token_lookahead);
        let optional_exit = first_root
            .filter(|state| state.optional_choice && !self.cardinality_fails_at_entry())
            .and_then(|_| self.choice_exit());
        let exhausted = |accepting: &BTreeSet<usize>, utf16_lookahead, unit, first_unit| {
            // An optional choice falls through to its exit when lookahead
            // ends before it distinguishes the remaining alternatives.
            if let Some(owner) = optional_exit.or_else(|| accepting.first().copied()) {
                return LexicalDecision::Selected(owner);
            }
            // Inline checks inspect later units without advancing the lexer.
            let (utf16_lookahead, unit) = if token_lookahead == Some(TokenLookahead::Inline) {
                (0, first_unit)
            } else {
                (utf16_lookahead, unit)
            };
            LexicalDecision::Unselected {
                utf16_lookahead,
                unit,
            }
        };
        let mut offset = 0usize;
        let mut first_unit = None;
        let mut eof_steps = 0usize;
        let mut first = if PREPARED {
            Some(
                prepared
                    .ok_or("Missing prepared lexical initial frontier")?
                    .seed(self, work)?,
            )
        } else {
            initial
        };
        let mut current = match first {
            Some((initial, _, _)) => Current::Canonical(Cow::Borrowed(initial)),
            None => Current::Canonical(Cow::Owned(self.closure(self.roots.iter().copied(), work)?)),
        };
        loop {
            // The owned Arc keeps these immutable sets independent of current,
            // which EOF closure may materialize and mutate below.
            let retained = if !PREPARED && first.is_none() {
                match transitions.as_mut() {
                    Some(cache) => cache.owner_sets(self, &current, work)?,
                    None => None,
                }
            } else {
                None
            };
            let (owners, mut accepting) = match (first.take(), retained.as_ref()) {
                (Some((_, owners, accepting)), _) => {
                    (Cow::Borrowed(owners), Cow::Borrowed(accepting))
                }
                (None, Some(sets)) => (Cow::Borrowed(&sets.owners), Cow::Borrowed(&sets.accepting)),
                (None, None) => {
                    let (owners, accepting) = self.frontier_owners(&current, work)?;
                    (Cow::Owned(owners), Cow::Owned(accepting))
                }
            };
            if owners.len() == 1
                && let Some(&owner) = owners.first()
            {
                self.alternative(owner)?;
                return Ok(LexicalDecision::Selected(owner));
            }
            if nongreedy && let Some(&owner) = accepting.last() {
                self.alternative(owner)?;
                return Ok(LexicalDecision::Selected(owner));
            }
            let Some(unit) = units.next() else {
                // The pinned Xtext token decision can inspect EOF through
                // its maximum-unit transition. Terminal recognition still
                // sees real EOF and leaves source offsets unchanged.
                if token_lookahead == Some(TokenLookahead::Table) {
                    let targets = self.max_unit_eof_targets(&current, work)?;
                    if !targets.is_empty() {
                        if eof_steps == self.states.len() {
                            return Err("Lexical EOF projection did not reach a decision".into());
                        }
                        eof_steps += 1;
                        current = Current::Canonical(Cow::Owned(self.closure(targets, work)?));
                        continue;
                    }
                }
                // EOF is a zero-width condition, never an unconditional epsilon.
                // Close EOF edges only after the input iterator is exhausted.
                if current.iter().any(|&index| {
                    self.states
                        .get(index)
                        .is_some_and(|state| !state.eof.is_empty())
                }) {
                    // Prepared facts charge each copied record. Ordinary
                    // initial reuse preserves the canonical owned-path debits.
                    if PREPARED && current.is_borrowed() {
                        for _ in current.iter() {
                            Self::consume(work)?;
                        }
                    }
                    if PREPARED && matches!(accepting, Cow::Borrowed(_)) {
                        for _ in accepting.iter() {
                            Self::consume(work)?;
                        }
                    }
                    self.close_eof(current.to_mut()?, work)?;
                    accepting.to_mut().clear();
                    for index in current.iter() {
                        let state = self
                            .states
                            .get(*index)
                            .ok_or("Invalid lexical prediction state")?;
                        if state.accepting {
                            accepting.to_mut().insert(state.owner);
                        }
                    }
                }
                return Ok(exhausted(&accepting, offset, None, first_unit));
            };
            if offset == 0 {
                first_unit = Some(unit);
            }
            let prepared_step = if PREPARED && offset == 0 {
                prepared
                    .ok_or("Missing prepared lexical initial frontier")?
                    .first_step(unit, work)?
            } else {
                None
            };
            if let Some((initial, owners, next_accepting)) = prepared_step {
                if initial.is_empty() {
                    return Ok(exhausted(&accepting, offset, Some(unit), first_unit));
                }
                offset = offset
                    .checked_add(1)
                    .ok_or("Lexical lookahead offset overflow")?;
                current = Current::Canonical(Cow::Borrowed(initial));
                first = Some((initial, owners, next_accepting));
                continue;
            }
            if !PREPARED && let Some(cache) = transitions.as_mut() {
                let next = cache.advance(self, &current, unit, work)?;
                if next.is_empty() {
                    return Ok(exhausted(&accepting, offset, Some(unit), first_unit));
                }
                offset = offset
                    .checked_add(1)
                    .ok_or("Lexical lookahead offset overflow")?;
                current = next;
                continue;
            }
            let targets = self.advance(&current, unit, work)?;
            if targets.is_empty() {
                return Ok(exhausted(&accepting, offset, Some(unit), first_unit));
            }
            offset = offset
                .checked_add(1)
                .ok_or("Lexical lookahead offset overflow")?;
            current = Current::Canonical(Cow::Owned(self.closure(targets, work)?));
        }
    }
}

// A terminal called only by lexer rules has no independent token. Keep its
// resolved body for those callers. Completely unused declarations, parser
// calls (including named entries), and hidden terminals still produce tokens.
pub(super) fn terminal_helpers<'a>(
    grammar: &'a Grammar,
    parser_terminals: &BTreeSet<String>,
) -> BTreeSet<&'a str> {
    use super::{Expr, Kind};

    fn terminal_calls<'a>(expr: &'a Expression, calls: &mut BTreeSet<&'a str>) {
        match &expr.kind {
            Operation::Call { name, .. } => {
                calls.insert(name);
            }
            Operation::Sequence(items) | Operation::Alternative(items) => {
                for item in items {
                    terminal_calls(item, calls);
                }
            }
            Operation::RecursiveRoot { body: operand, .. }
            | Operation::Negated { operand, .. }
            | Operation::UntilOperand { operand, .. } => {
                terminal_calls(operand, calls);
            }
            _ => {}
        }
    }
    fn retain_parser_tokens(expr: &Expr, helpers: &mut BTreeSet<&str>) {
        match &expr.kind {
            Kind::Call(name) | Kind::ScalarReference { rule: name, .. } => {
                helpers.remove(name.as_str());
            }
            Kind::Reference(_) => {
                helpers.remove("ID");
            }
            Kind::Sequence(items) | Kind::Alternative(items) => {
                for item in items {
                    retain_parser_tokens(item, helpers);
                }
            }
            Kind::Assign { value, .. }
            | Kind::BooleanAssign { value, .. }
            | Kind::SyntacticPredicate(value) => retain_parser_tokens(value, helpers),
            _ => {}
        }
    }

    let mut helpers = BTreeSet::new();
    for terminal in grammar.terminals.values() {
        terminal_calls(&terminal.body, &mut helpers);
    }
    for rule in grammar.rules.values() {
        retain_parser_tokens(&rule.body, &mut helpers);
        for hidden in rule.hidden.iter().flatten() {
            helpers.remove(hidden.as_str());
        }
    }
    for hidden in grammar.hidden.iter().flatten() {
        helpers.remove(hidden.as_str());
    }
    helpers.retain(|name| !parser_terminals.contains(*name));
    helpers
}

#[derive(Clone, Copy, Debug)]
pub enum LexicalDecision {
    Selected(usize),
    Unselected {
        utf16_lookahead: usize,
        unit: Option<u16>,
    },
}
impl LexicalDecision {
    pub(super) fn selected(self) -> Result<usize, String> {
        match self {
            Self::Selected(index) => Ok(index),
            Self::Unselected { .. } => Err("No viable lexical alternative".into()),
        }
    }
}

#[cfg(test)]
mod reachability_tests {
    use super::*;
    fn expr(kind: Operation) -> Expression {
        Expression {
            kind,
            cardinality: '1',
            first: vec![],
            nullable: false,
            decision: None,
            cardinality_decision: None,
        }
    }
    fn literal(text: &str) -> Expression {
        expr(Operation::Literal(text.encode_utf16().collect()))
    }
    #[test]
    fn ranges_repetition_and_keyword_priority_have_distinct_witnesses() {
        let mut letters = expr(Operation::Range(u16::from(b'a'), u16::from(b'z')));
        letters.cardinality = '+';
        let mut prediction = LexerPrediction::terminal_choices(&[literal("if"), letters]).unwrap();
        prediction.alternatives[0] = Alternative::Keyword("if".into());
        assert_eq!(prediction.unreachable_terminal().unwrap(), None);
        assert_eq!(prediction.predict("if", &mut None).unwrap(), 0);
        assert_eq!(prediction.predict("iff", &mut None).unwrap(), 1);
        let mut shadow =
            LexerPrediction::terminal_choices(&[literal("if"), literal("if")]).unwrap();
        shadow.alternatives[0] = Alternative::Keyword("if".into());
        assert_eq!(shadow.unreachable_terminal().unwrap(), Some("1"));
    }
    #[test]
    fn eof_is_conditional_and_priority_is_not_shorter_fallback() {
        let eof_a = expr(Operation::Sequence(vec![
            literal("a"),
            expr(Operation::Eof),
        ]));
        let prediction = LexerPrediction::terminal_choices(&[eof_a, literal("ab")]).unwrap();
        assert_eq!(prediction.unreachable_terminal().unwrap(), None);
        assert_eq!(prediction.predict("a", &mut None).unwrap(), 0);
        assert_eq!(prediction.predict("ab", &mut None).unwrap(), 1);
        assert!(prediction.predict("ac", &mut None).is_err());
        let prediction =
            LexerPrediction::terminal_choices(&[literal("ab"), literal("ab")]).unwrap();
        assert_eq!(prediction.unreachable_terminal().unwrap(), Some("1"));
        assert!(prediction.predict("ac", &mut None).is_err());
    }
    #[test]
    fn until_analysis_is_selectability_not_body_equivalence() {
        let prediction = LexerPrediction::terminal_choices(&[
            expr(Operation::Until(vec![u16::from(b'!')])),
            literal("!a"),
        ])
        .unwrap();
        assert_eq!(prediction.unreachable_terminal().unwrap(), None);
        assert_eq!(prediction.predict("!a", &mut None).unwrap(), 1);
        assert_eq!(prediction.predict("!a!", &mut None).unwrap(), 0);
        // The until body stops at the first !; reachability does not certify
        // that the body consumes the whole prediction witness.
    }
    #[test]
    fn exhausted_proof_never_returns_an_unreachable_declaration() {
        let prediction = LexerPrediction::terminal_choices(&[literal("a"), literal("a")]).unwrap();
        assert!(prediction.unreachable_with_budget(0).is_err());
        assert_eq!(
            prediction.unreachable_with_budget(10_000).unwrap(),
            Some("1")
        );
    }

    #[test]
    fn interval_sweep_matches_runtime_edges_for_every_utf16_unit() {
        let mut prediction = LexerPrediction::terminal_choices(&[literal("a")]).unwrap();
        prediction.states[0].edges = vec![
            Edge {
                low: 0,
                high: 10,
                target: 1,
            },
            Edge {
                low: 5,
                high: 15,
                target: 1,
            },
            Edge {
                low: 15,
                high: u16::MAX,
                target: 2,
            },
            Edge {
                low: u16::MAX,
                high: u16::MAX,
                target: 1,
            },
        ];
        let current = BTreeSet::from([0]);
        let intervals = prediction
            .interval_targets(
                &current,
                &mut Some(10_000),
                &mut ReachabilityStats::default(),
            )
            .unwrap();
        let mut selected = 0;
        for unit in 0..=u16::MAX {
            while intervals
                .get(selected + 1)
                .is_some_and(|(low, _)| *low <= unit)
            {
                selected += 1;
            }
            assert_eq!(
                intervals[selected].1,
                prediction.advance(&current, unit, &mut None).unwrap(),
                "unit {unit}"
            );
        }
    }

    #[test]
    fn reachability_matches_exhaustive_literal_prediction_witnesses() {
        let words = ["a", "aa", "ab", "b", "ba", "bb"];
        let mut inputs = vec![String::new()];
        let mut frontier = vec![String::new()];
        // Maximum literal length plus one; x represents every other character.
        for _ in 0..3 {
            frontier = frontier
                .iter()
                .flat_map(|prefix| ['a', 'b', 'x'].map(|c| format!("{prefix}{c}")))
                .collect();
            inputs.extend(frontier.clone());
        }
        for first in words {
            for second in words {
                for third in words {
                    for keyword in [false, true] {
                        let mut prediction = LexerPrediction::terminal_choices(&[
                            literal(first),
                            literal(second),
                            literal(third),
                        ])
                        .unwrap();
                        if keyword {
                            prediction.alternatives[0] = Alternative::Keyword(first.into());
                        }
                        let selected: BTreeSet<_> = inputs
                            .iter()
                            .filter_map(|text| prediction.predict(text, &mut None).ok())
                            .collect();
                        let expected = (usize::from(keyword)..3)
                            .find(|owner| !selected.contains(owner))
                            .map(|owner| owner.to_string());
                        assert_eq!(
                            prediction.unreachable_terminal().unwrap(),
                            expected.as_deref(),
                            "{first}/{second}/{third}, keyword={keyword}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn known_terminal_keyword_branches_are_pruned_without_changing_priority() {
        let keywords: Vec<_> = (0..24).map(|index| format!("word{index:02}")).collect();
        let mut items: Vec<_> = keywords.iter().map(|word| literal(word)).collect();
        let mut identifier = expr(Operation::Alternative(vec![
            expr(Operation::Range(u16::from(b'a'), u16::from(b'z'))),
            expr(Operation::Range(u16::from(b'0'), u16::from(b'9'))),
        ]));
        identifier.cardinality = '+';
        items.push(identifier);
        items.push(literal("zzzz@"));
        let mut prediction = LexerPrediction::terminal_choices(&items).unwrap();
        for (index, keyword) in keywords.into_iter().enumerate() {
            prediction.alternatives[index] = Alternative::Keyword(keyword);
        }
        let mut stats = ReachabilityStats::default();
        assert_eq!(
            prediction.unreachable_measured(10_000, &mut stats).unwrap(),
            None
        );
        assert!(stats.pruned > 0);
        assert_eq!(prediction.predict("word00", &mut None).unwrap(), 0);
        assert_eq!(prediction.predict("word00x", &mut None).unwrap(), 24);
        assert_eq!(prediction.predict("zzzz@", &mut None).unwrap(), 25);
    }
}
