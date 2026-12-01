//! NativeV82 lowering shares the authored body of each unordered member.
//! Distinct opening tokens use a group rule with run-time membership;
//! other groups use subset states for prediction and execution.
use super::{Datatype, Expr, Grammar, Kind, PredictionSymbol, Rule};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};
pub(super) mod quantified;
const PREFIX: &str = "@intersect.unordered.";
pub(super) fn generated(name: &str) -> bool {
    name.contains(PREFIX)
}
pub(super) fn state_rule(name: &str) -> bool {
    state_group(name).is_some()
}

pub(super) fn state_group(name: &str) -> Option<&str> {
    if !generated(name) {
        return None;
    }
    let (prefix, _) = name.rsplit_once('.')?;
    prefix.strip_suffix(".state")
}

pub(crate) fn member_rule(name: &str) -> bool {
    lowered_member_group(name).is_some()
}

pub(super) fn lowered_member_group(name: &str) -> Option<&str> {
    if !generated(name) {
        return None;
    }
    let (prefix, _) = name.rsplit_once('.')?;
    [".member", ".required-member", ".optional-member"]
        .into_iter()
        .find_map(|suffix| prefix.strip_suffix(suffix))
}

pub(crate) fn compact_rule(name: &str) -> bool {
    generated(name)
        && [
            ".compact",
            ".compact-required",
            ".compact-keywords",
            ".compact-keywords-required",
            ".compact-branching",
            ".compact-branching-required",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

pub(crate) fn compact_uses_branching(name: &str) -> bool {
    generated(name)
        && (name.ends_with(".compact-branching") || name.ends_with(".compact-branching-required"))
}

pub(super) fn compact_uses_prefix(name: &str) -> bool {
    name.ends_with(".compact-keywords") || name.ends_with(".compact-keywords-required")
}

fn engine_rule(name: &str) -> bool {
    state_rule(name) || compact_rule(name) || generated(name) && name.ends_with(".required")
}

pub(crate) fn compact_member_optional(name: &str) -> Option<bool> {
    if !generated(name) {
        return None;
    }
    let (prefix, _) = name.rsplit_once('.')?;
    if prefix.ends_with(".optional-member") {
        Some(true)
    } else if prefix.ends_with(".required-member") {
        Some(false)
    } else {
        None
    }
}

pub(super) fn member_group(name: &str) -> Option<&str> {
    if !generated(name) {
        return None;
    }
    let (prefix, _) = name.rsplit_once('.')?;
    prefix.strip_suffix(".member")
}

pub(super) fn optional_member_callee<'a>(member: &'a Rule, grammar: &Grammar) -> Option<&'a str> {
    let Kind::Call(name) = &member.body.kind else {
        return None;
    };
    let callee = grammar.rules.get(name)?;
    let body = &callee.body;
    if member.body.cardinality != '1' || !callee.fragment || body.cardinality != '?' {
        return None;
    }
    let mut leading = body;
    while let Kind::Sequence(items) = &leading.kind {
        leading = items.first()?;
        if leading.cardinality != '1' || leading.first_set_predicated {
            return None;
        }
    }
    (matches!(leading.kind, Kind::Literal(_)) && !body.first_set_predicated)
        .then_some(name.as_str())
}
pub(super) fn initial_states<'a>(names: impl Iterator<Item = &'a String>) -> BTreeSet<&'a str> {
    // Each subset state records the remaining member mask. The entry is the
    // state with every member still available.
    let mut groups = BTreeMap::new();
    for name in names.filter(|name| state_rule(name)) {
        if let Some((group, mask)) = name.rsplit_once('.')
            && let Ok(mask) = mask.parse::<usize>()
        {
            let entry = groups.entry(group).or_insert((mask, name.as_str()));
            if mask > entry.0 {
                *entry = (mask, name.as_str());
            }
        }
    }
    groups.into_values().map(|(_, name)| name).collect()
}
pub(crate) fn required_state(name: &str, body: &Expr) -> bool {
    state_rule(name)
        && match &body.kind {
            Kind::Sequence(items) => !items.is_empty(),
            Kind::Alternative(items) => !items
                .iter()
                .any(|item| matches!(&item.kind, Kind::Sequence(items) if items.is_empty())),
            _ => false,
        }
}

#[derive(Clone, Copy, Default)]
pub(super) struct ConstructionEffect {
    pub(super) leaves_empty: bool,
    pub(super) creates_object: bool,
}

impl ConstructionEffect {
    const EMPTY: Self = Self {
        leaves_empty: true,
        creates_object: false,
    };
    const CREATES: Self = Self {
        leaves_empty: false,
        creates_object: true,
    };

    fn choice(self, other: Self) -> Self {
        Self {
            leaves_empty: self.leaves_empty || other.leaves_empty,
            creates_object: self.creates_object || other.creates_object,
        }
    }

    fn then(self, other: Self) -> Self {
        Self {
            leaves_empty: self.leaves_empty && other.leaves_empty,
            creates_object: self.creates_object && (other.leaves_empty || other.creates_object)
                || self.leaves_empty && other.creates_object,
        }
    }
}

/// Generated members can establish a current object but cannot replace it.
/// Summarize paths from an empty current slot without enumerating member orders.
pub(super) fn construction_effect(
    name: &str,
    grammar: &Grammar,
    work: &mut usize,
) -> Result<ConstructionEffect, String> {
    struct Analysis<'a, 'w> {
        grammar: &'a Grammar,
        work: &'w mut usize,
        cache: BTreeMap<&'a str, ConstructionEffect>,
    }

    impl<'a> Analysis<'a, '_> {
        fn charge(&mut self) -> Result<(), String> {
            *self.work = self
                .work
                .checked_sub(1)
                .ok_or("Grammar current-object analysis budget exceeded")?;
            Ok(())
        }

        fn rule(&mut self, name: &str) -> Result<ConstructionEffect, String> {
            self.charge()?;
            if let Some(effect) = self.cache.get(name) {
                return Ok(*effect);
            }
            let Some((name, rule)) = self.grammar.rules.get_key_value(name) else {
                return Ok(ConstructionEffect::EMPTY); // Terminal call.
            };
            if !generated(name) {
                return Ok(if rule.fragment && rule.datatype.is_none() {
                    ConstructionEffect::CREATES
                } else {
                    ConstructionEffect::EMPTY
                });
            }
            let effect = if compact_rule(name) {
                self.compact(&rule.body)?
            } else {
                self.expression(&rule.body)?
            };
            self.cache.insert(name, effect);
            Ok(effect)
        }

        fn compact(&mut self, body: &Expr) -> Result<ConstructionEffect, String> {
            let Kind::Alternative(members) = &body.kind else {
                return Err("Invalid compact unordered member list".into());
            };
            let mut required = ConstructionEffect::EMPTY;
            let mut optional = ConstructionEffect::default();
            let mut any_required = false;
            for member in members {
                let Kind::Call(name) = &member.kind else {
                    return Err("Invalid compact unordered member".into());
                };
                let effect = self.rule(name)?;
                match compact_member_optional(name) {
                    Some(true) => optional = optional.choice(effect),
                    Some(false) => {
                        any_required = true;
                        required = required.then(effect);
                    }
                    None => return Err("Missing compact unordered member cardinality".into()),
                }
            }
            if !any_required && body.cardinality == '+' {
                Ok(optional)
            } else {
                Ok(required.then(ConstructionEffect::EMPTY.choice(optional)))
            }
        }

        fn expression(&mut self, expr: &Expr) -> Result<ConstructionEffect, String> {
            self.charge()?;
            let effect = match &expr.kind {
                Kind::Assign { .. } | Kind::BooleanAssign { .. } => ConstructionEffect::CREATES,
                Kind::Call(name) => self.rule(name)?,
                Kind::SyntacticPredicate(value) => self.expression(value)?,
                Kind::Sequence(items) => items
                    .iter()
                    .try_fold(ConstructionEffect::EMPTY, |effect, item| {
                        Ok::<_, String>(effect.then(self.expression(item)?))
                    })?,
                Kind::Alternative(items) => items
                    .iter()
                    .try_fold(ConstructionEffect::default(), |effect, item| {
                        Ok::<_, String>(effect.choice(self.expression(item)?))
                    })?,
                _ => ConstructionEffect::EMPTY,
            };
            Ok(if matches!(expr.cardinality, '?' | '*') {
                ConstructionEffect::EMPTY.choice(effect)
            } else {
                effect
            })
        }
    }

    Analysis {
        grammar,
        work,
        cache: BTreeMap::new(),
    }
    .rule(name)
}

// A member can be required by the group even if its body returns without
// consuming input. The selected member is removed from the subset either way.
pub(super) fn has_nullable_member(
    name: &str,
    body: &Expr,
    grammar: &Grammar,
    summaries: &mut BTreeMap<String, bool>,
    remaining: &mut usize,
) -> Result<bool, String> {
    if !(state_rule(name) || generated(name) && name.ends_with(".required")) {
        return Ok(false);
    }
    let branches = match &body.kind {
        Kind::Alternative(branches) => branches,
        _ => std::slice::from_ref(body),
    };
    for branch in branches {
        let Kind::Sequence(items) = &branch.kind else {
            return Ok(false);
        };
        let Some(Expr {
            kind: Kind::Call(member),
            ..
        }) = items.first()
        else {
            continue;
        };
        if !summaries.contains_key(member) {
            let (_, nullable) =
                super::first_sets::analyze_with_remaining(&items[0], grammar, 0, remaining)?;
            summaries.insert(member.clone(), nullable);
        }
        if summaries[member] {
            return Ok(true);
        }
    }
    Ok(false)
}
pub(super) fn namespace(name: &str) -> String {
    format!("{:x}", Sha256::digest(name.as_bytes()))
}
#[derive(Default)]
pub(super) struct ParserState {
    pub namespace: String,
    pub pending: Vec<Pending>,
    pub simplify_single_member: bool,
    pub singleton_ranges: SingletonRanges,
}

pub(super) type SingletonRanges = BTreeSet<(usize, usize)>;

/// Folded group boundaries by exact source digest, used only during compilation.
pub(super) type SingletonSources = BTreeMap<String, SingletonRanges>;
pub(super) struct Pending {
    prefix: String,
    range: Range<usize>,
    pub members: Vec<Expr>,
}
fn expression(kind: Kind, range: &Range<usize>) -> Expr {
    Expr {
        original_range: Some(range.clone()),
        first_set_predicated: false,
        prediction_path: None,
        kind,
        cardinality: '1',
    }
}
impl Pending {
    pub fn new(namespace: &str, range: Range<usize>, members: Vec<Expr>) -> Self {
        Self {
            prefix: format!("{PREFIX}{namespace}.g{}", range.start),
            range,
            members,
        }
    }
    pub(super) fn compact_declaration_cost(&self) -> usize {
        self.members.len() + 2
    }

    fn states(&self) -> Result<usize, String> {
        let shift = u32::try_from(self.members.len())
            .map_err(|_| "Unordered planning exceeds definition capacity")?;
        1usize
            .checked_shl(shift)
            .ok_or_else(|| "Unordered planning exceeds definition capacity".into())
    }
    fn state(&self, mask: usize) -> String {
        format!("{}.state.{mask}", self.prefix)
    }
    fn member(&self, index: usize) -> String {
        format!("{}.member.{index}", self.prefix)
    }
    fn entry_name(&self, compact: Option<&str>) -> Result<String, String> {
        if let Some(suffix) = compact {
            return Ok(format!("{}.{suffix}", self.prefix));
        }
        Ok(self.state(
            self.states()?
                .checked_sub(1)
                .ok_or("Missing unordered state")?,
        ))
    }
    fn provisional_name(&self) -> String {
        format!("{}.entry", self.prefix)
    }
    pub fn entry(&self) -> Expr {
        expression(Kind::Call(self.provisional_name()), &self.range)
    }
}
pub(crate) fn member_opening_token<'fragment: 'member, 'member>(
    mut head: &'member Expr,
    is_terminal_token: impl Fn(&str) -> bool,
    fragment_body: impl Fn(&str) -> Option<&'fragment Expr>,
) -> Option<(PredictionSymbol, usize)> {
    let mut calls = 0;
    loop {
        if head.first_set_predicated {
            return None;
        }
        head = match &head.kind {
            Kind::Sequence(items) => items.first()?,
            Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => value,
            Kind::Literal(keyword) => {
                return Some((PredictionSymbol::Keyword(keyword.clone()), calls));
            }
            Kind::Call(name) if is_terminal_token(name) => {
                return Some((PredictionSymbol::Terminal(name.clone()), calls));
            }
            Kind::Call(name) if calls < super::MAX_CALL_DEPTH => {
                calls += 1;
                fragment_body(name)?
            }
            _ => return None,
        };
        if head.cardinality != '1' {
            return None;
        }
    }
}

pub(super) fn opening_fragment_body(rule: &Rule) -> Option<&Expr> {
    (rule.fragment && rule.hidden.is_none()).then_some(&rule.body)
}

// A wide group can use compact branching before the subset budget runs out
// when every member starts with its own keywords. The prediction compiler
// still checks the full frontiers.
fn disjoint_keyword_heads(members: &[Expr]) -> bool {
    let mut group = BTreeSet::new();
    members.iter().all(|member| {
        let mut current = BTreeSet::new();
        let mut pending = vec![(member, true)];
        while let Some((expression, outer)) = pending.pop() {
            if expression.first_set_predicated || (!outer && expression.cardinality != '1') {
                return false;
            }
            match &expression.kind {
                Kind::Literal(keyword) => {
                    current.insert(keyword.as_str());
                }
                Kind::Sequence(items) => {
                    let Some(first) = items.first() else {
                        return false;
                    };
                    pending.push((first, false));
                }
                Kind::Alternative(branches) if !branches.is_empty() => {
                    pending.extend(branches.iter().map(|branch| (branch, false)));
                }
                Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => {
                    pending.push((value, false));
                }
                _ => return false,
            }
        }
        !current.is_empty() && current.into_iter().all(|keyword| group.insert(keyword))
    })
}

impl Grammar {
    pub(crate) fn unordered_opening_token(
        &self,
        member: &Expr,
    ) -> Option<(PredictionSymbol, usize)> {
        let (token, calls) = member_opening_token(
            member,
            |name| {
                self.terminals
                    .get(name)
                    .is_some_and(|terminal| !terminal.fragment)
            },
            |name| self.rules.get(name).and_then(opening_fragment_body),
        )?;
        Some((bind_keyword_symbol(self, token), calls))
    }
}

fn bind_keyword_symbol(grammar: &Grammar, token: PredictionSymbol) -> PredictionSymbol {
    match token {
        PredictionSymbol::Keyword(text) => grammar.keyword_symbol(&text),
        PredictionSymbol::UnitKeyword(units) => grammar.unit_keyword_symbol(&units),
        token => token,
    }
}

// Stop at the first construct with no proven mandatory token. A variable
// suffix cannot participate in the proof that member prefixes are disjoint.
fn mandatory_token_prefix<'fragment: 'member, 'member>(
    member: &'member Expr,
    is_terminal_token: impl Fn(&str) -> bool,
    fragment_body: impl Fn(&str) -> Option<&'fragment Expr>,
    limit: usize,
) -> (Vec<PredictionSymbol>, usize) {
    let limit = limit.min(super::parser_prediction::MAX_PREDICTION_STATES);
    let mut prefix = Vec::new();
    // The outer member cardinality is enforced by group membership.
    let mut pending = vec![(member, true, 0)];
    let mut work = 0;
    while let Some((expr, outer, depth)) = pending.pop() {
        if work == limit {
            break;
        }
        work += 1;
        if expr.first_set_predicated || (!outer && expr.cardinality != '1') {
            break;
        }
        match &expr.kind {
            Kind::Sequence(items) => {
                pending.extend(items.iter().rev().map(|item| (item, false, depth)));
            }
            Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => {
                pending.push((value, false, depth));
            }
            Kind::Literal(keyword) => prefix.push(PredictionSymbol::Keyword(keyword.clone())),
            Kind::Call(name) if is_terminal_token(name) => {
                prefix.push(PredictionSymbol::Terminal(name.clone()));
            }
            Kind::Call(name) if depth < super::MAX_CALL_DEPTH => {
                let Some(body) = fragment_body(name) else {
                    break;
                };
                pending.push((body, false, depth + 1));
            }
            _ => break,
        }
    }
    (prefix, work)
}

pub(crate) fn compact_member_prefix(
    grammar: &Grammar,
    name: &str,
    body: &Expr,
) -> Option<(Vec<PredictionSymbol>, usize)> {
    if compact_uses_prefix(name) {
        let (prefix, work) = mandatory_token_prefix(
            body,
            |name| {
                grammar
                    .terminals
                    .get(name)
                    .is_some_and(|terminal| !terminal.fragment)
            },
            |name| grammar.rules.get(name).and_then(opening_fragment_body),
            grammar.analysis_work_budget.units(),
        );
        (!prefix.is_empty()).then(|| {
            (
                prefix
                    .into_iter()
                    .map(|token| bind_keyword_symbol(grammar, token))
                    .collect(),
                work,
            )
        })
    } else {
        grammar
            .unordered_opening_token(body)
            .map(|(token, calls)| (vec![token], calls))
    }
}

fn unique_prefixes(prefixes: BTreeSet<Vec<PredictionSymbol>>, members: usize) -> bool {
    prefixes.len() == members
        && !prefixes.iter().any(Vec::is_empty)
        && prefixes
            .iter()
            .zip(prefixes.iter().skip(1))
            .all(|(left, right)| !right.starts_with(left))
}

fn resolve_entries(expr: &mut Expr, entries: &BTreeMap<String, String>) {
    match &mut expr.kind {
        Kind::Call(name) => {
            if let Some(entry) = entries.get(name) {
                *name = entry.clone();
            }
        }
        Kind::Sequence(items) | Kind::Alternative(items) => {
            for item in items {
                resolve_entries(item, entries);
            }
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => resolve_entries(value, entries),
        _ => {}
    }
}
fn fragment(parent: &Rule, body: Expr) -> Rule {
    Rule {
        hidden: None,
        enum_literals: BTreeMap::new(),
        enum_unit_literals: Vec::new(),
        inferred_return: false,
        exported: false,
        override_declared: false,
        datatype: parent.datatype.map(|_| Datatype::EString),
        specialized_entry: false,
        specialized_converter: None,
        nominal_return: None,
        fragment: true,
        wildcard: parent.wildcard,
        class: parent.class.clone(),
        body,
    }
}
// Remove the empty path from a nullable member before choosing it. Empty
// members are skipped by the subset-state exit. Nested groups stay contiguous.
fn nullable(expr: &Expr, groups: &BTreeMap<String, (bool, String)>) -> bool {
    matches!(expr.cardinality, '?' | '*')
        || match &expr.kind {
            Kind::Sequence(items) => items.iter().all(|item| nullable(item, groups)),
            Kind::Alternative(items) => items.iter().any(|item| nullable(item, groups)),
            Kind::Call(name) => groups.get(name).is_some_and(|(nullable, _)| *nullable),
            Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => {
                nullable(value, groups)
            }
            _ => false,
        }
}

fn inline_nullable_member(expr: &Expr, groups: &BTreeMap<String, (bool, String)>) -> bool {
    expr.cardinality == '1'
        && matches!(expr.kind, Kind::Sequence(_) | Kind::Alternative(_))
        && nullable(expr, groups)
}
fn copied(expr: &Expr, budget: &mut usize) -> Result<Expr, String> {
    let mut pending = vec![expr];
    while let Some(expr) = pending.pop() {
        *budget = budget
            .checked_sub(1)
            .ok_or("Unordered expression budget exceeded")?;
        match &expr.kind {
            Kind::Sequence(items) | Kind::Alternative(items) => pending.extend(items),
            Kind::Assign { value, .. }
            | Kind::BooleanAssign { value, .. }
            | Kind::SyntacticPredicate(value) => pending.push(value),
            _ => {}
        }
    }
    Ok(expr.clone())
}
fn nonempty(
    expr: &Expr,
    groups: &BTreeMap<String, (bool, String)>,
    budget: &mut usize,
) -> Result<Expr, String> {
    let mut result = copied(expr, budget)?;
    result.cardinality = match result.cardinality {
        '?' => '1',
        '*' => '+',
        other => other,
    };
    result.kind = match &expr.kind {
        Kind::Call(name) if groups.get(name).is_some_and(|(nullable, _)| *nullable) => Kind::Call(
            groups
                .get(name)
                .ok_or("Missing nested unordered group")?
                .1
                .clone(),
        ),
        Kind::Sequence(items) if items.first().is_some_and(|item| nullable(item, groups)) => {
            let mut branches = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let mut sequence = vec![nonempty(item, groups, budget)?];
                for tail in &items[index + 1..] {
                    sequence.push(copied(tail, budget)?);
                }
                branches.push(expression(
                    Kind::Sequence(sequence),
                    expr.original_range
                        .as_ref()
                        .ok_or("Missing authored unordered sequence range")?,
                ));
                if !nullable(item, groups) {
                    break;
                }
            }
            Kind::Alternative(branches)
        }
        Kind::Alternative(items) if items.iter().any(|item| nullable(item, groups)) => {
            Kind::Alternative(
                items
                    .iter()
                    .map(|item| nonempty(item, groups, budget))
                    .collect::<Result<_, _>>()?,
            )
        }
        Kind::Assign {
            feature,
            many,
            value,
        } if nullable(value, groups) => Kind::Assign {
            feature: feature.clone(),
            many: *many,
            value: Box::new(nonempty(value, groups, budget)?),
        },
        Kind::BooleanAssign { feature, value } if nullable(value, groups) => Kind::BooleanAssign {
            feature: feature.clone(),
            value: Box::new(nonempty(value, groups, budget)?),
        },
        other => other.clone(),
    };
    Ok(result)
}
pub(super) fn lower<'a>(
    pending: Vec<Pending>,
    parent: &mut Rule,
    terminal_tokens: &BTreeSet<&str>,
    fragment_body: impl Fn(&str) -> Option<&'a Expr>,
    (remaining, mut later_reserve): (usize, usize),
    analysis_work: usize,
    (native_v82, bounded_lookahead, prefer_compact_unordered): (bool, bool, bool),
) -> Result<Vec<(String, Rule)>, String> {
    // Seven members already need 128 subset states and hundreds of edges.
    // Keep wide groups on the existing token/branching prediction paths so
    // one group cannot exhaust the declaration budget for subsequent groups.
    const WIDE_GROUP_MEMBERS: usize = 7;
    let mut needed = 0usize;
    let mut reserved = 0usize;
    let mut entries = BTreeMap::new();
    let mut groups = BTreeMap::new();
    let mut plans = Vec::new();
    // Only another unordered member can request the nonempty form of an
    // optional group. Ordinary callers always use its regular entry.
    let mut nested_entries = BTreeSet::new();
    if native_v82 {
        for member in pending.iter().flat_map(|group| &group.members) {
            super::visit_rule_calls(member, |name| {
                if generated(name) {
                    nested_entries.insert(name.to_owned());
                }
            });
        }
        later_reserve += pending
            .iter()
            .map(Pending::compact_declaration_cost)
            .sum::<usize>();
    }
    for mut group in pending {
        if native_v82 {
            later_reserve -= group.compact_declaration_cost();
        }
        let mut starts = BTreeSet::new();
        let direct = group.members.iter().all(|member| {
            member_opening_token(member, |name| terminal_tokens.contains(name), |_| None)
                .is_some_and(|(token, _)| starts.insert(token))
        });
        let wide_keyword_group = native_v82
            && group.members.len() >= WIDE_GROUP_MEMBERS
            && disjoint_keyword_heads(&group.members);
        let fits_subsets = !wide_keyword_group
            && group.states().is_ok_and(|states| {
                // Leave room for the compact forms of later groups when
                // considering an expanded subset graph for this one.
                states.saturating_add(group.members.len() + 1)
                    <= remaining
                        .saturating_sub(reserved)
                        .saturating_sub(later_reserve)
            });
        // A compact retry can use distinct starts or mandatory prefixes
        // without changing the decision for a group with overlapping members.
        let try_compact = !fits_subsets || prefer_compact_unordered;
        starts.clear();
        let distinct_tokens = direct
            || try_compact
                && group.members.iter().all(|member| {
                    member_opening_token(
                        member,
                        |name| terminal_tokens.contains(name),
                        &fragment_body,
                    )
                    .is_some_and(|(token, _)| starts.insert(token))
                });
        let compact = if distinct_tokens && !bounded_lookahead {
            Some("compact")
        } else if try_compact
            && !bounded_lookahead
            && unique_prefixes(
                group
                    .members
                    .iter()
                    .map(|member| {
                        mandatory_token_prefix(
                            member,
                            |name| terminal_tokens.contains(name),
                            &fragment_body,
                            analysis_work,
                        )
                        .0
                    })
                    .collect(),
                group.members.len(),
            )
        {
            Some("compact-keywords")
        } else if !fits_subsets {
            Some("compact-branching")
        } else {
            None
        };
        let states = if compact.is_some() {
            1
        } else {
            group.states()?
        };
        let reservation = states
            .checked_add(group.compact_declaration_cost() - 1)
            .ok_or("Unordered generated declaration budget overflow")?;
        reserved = reserved
            .checked_add(reservation)
            .ok_or("Unordered generated declaration budget overflow")?;
        for member in &mut group.members {
            resolve_entries(member, &entries);
        }
        let optional: Vec<_> = group
            .members
            .iter()
            .map(|member| nullable(member, &groups))
            .collect();
        let all_optional = optional.iter().all(|value| *value);
        // Keep the conservative reservation for choosing the same lowering.
        let provisional = group.provisional_name();
        let emit_companion = compact.is_none()
            || all_optional && (!native_v82 || nested_entries.contains(&provisional));
        needed += reservation - usize::from(native_v82 && !emit_companion);
        if needed > remaining {
            return Err("Unordered generated declaration budget exceeded".into());
        }
        let entry = group.entry_name(compact)?;
        let required = if compact.is_some() {
            format!("{entry}-required")
        } else {
            format!("{}.required", group.prefix)
        };
        groups.insert(entry.clone(), (all_optional, required.clone()));
        entries.insert(provisional, entry.clone());
        plans.push((
            group,
            entry,
            compact,
            optional,
            all_optional,
            required,
            emit_companion,
        ));
    }
    resolve_entries(&mut parent.body, &entries);
    let mut rules = Vec::new();
    rules
        .try_reserve(needed)
        .map_err(|_| "Unordered rule allocation failed")?;
    let mut expression_budget = remaining.saturating_mul(64);
    for (mut group, entry, compact, optional, all_optional, required, emit_companion) in plans {
        if compact.is_some() {
            let mut branches = Vec::new();
            for (index, (member, optional)) in std::mem::take(&mut group.members)
                .into_iter()
                .zip(optional)
                .enumerate()
            {
                let kind = if optional {
                    "optional-member"
                } else {
                    "required-member"
                };
                let name = format!("{}.{kind}.{index}", group.prefix);
                // A branching selection can commit an empty match once.
                // A modifier on the member itself still controls omission.
                let body = if native_v82
                    && compact == Some("compact-branching")
                    && optional
                    && inline_nullable_member(&member, &groups)
                {
                    member
                } else {
                    nonempty(&member, &groups, &mut expression_budget)?
                };
                branches.push(expression(Kind::Call(name.clone()), &group.range));
                rules.push((name, fragment(parent, body)));
            }
            let mut body = expression(Kind::Alternative(branches), &group.range);
            body.cardinality = '+';
            if emit_companion {
                rules.push((
                    required.clone(),
                    fragment(parent, copied(&body, &mut expression_budget)?),
                ));
            }
            if all_optional {
                body.cardinality = '*';
            }
            rules.push((entry.clone(), fragment(parent, body)));
            continue;
        }
        let full = group
            .states()?
            .checked_sub(1)
            .ok_or("Missing unordered state")?;
        for mask in 0..group.states()? {
            let mut branches = Vec::new();
            for index in 0..group.members.len() {
                let bit = 1usize
                    .checked_shl(
                        u32::try_from(index).map_err(|_| "Unordered member capacity exceeded")?,
                    )
                    .ok_or("Unordered member capacity exceeded")?;
                if mask & bit == 0 {
                    continue;
                }
                branches.push(expression(
                    Kind::Sequence(vec![
                        expression(Kind::Call(group.member(index)), &group.range),
                        expression(Kind::Call(group.state(mask ^ bit)), &group.range),
                    ]),
                    &group.range,
                ));
            }
            if mask == full {
                let body = expression(Kind::Alternative(branches.clone()), &group.range);
                rules.push((
                    required.clone(),
                    fragment(parent, copied(&body, &mut expression_budget)?),
                ));
            }
            if mask != 0
                && optional
                    .iter()
                    .enumerate()
                    .all(|(index, optional)| mask & (1usize << index) == 0 || *optional)
            {
                branches.push(expression(Kind::Sequence(Vec::new()), &group.range));
            }
            let body = match branches.len() {
                0 => expression(Kind::Sequence(Vec::new()), &group.range),
                1 => branches.pop().ok_or("Missing unordered branch")?,
                _ => expression(Kind::Alternative(branches), &group.range),
            };
            rules.push((group.state(mask), fragment(parent, body)));
        }
        for (index, mut member) in std::mem::take(&mut group.members).into_iter().enumerate() {
            // Choosing an optional/repeated member must consume one occurrence;
            // omission belongs to the remaining-state exit, not another branch.
            if !native_v82 || !inline_nullable_member(&member, &groups) {
                member = nonempty(&member, &groups, &mut expression_budget)?;
            }
            rules.push((group.member(index), fragment(parent, member)));
        }
    }
    // Prune unused generated states: shared prediction requires actual caller
    // FOLLOW context, including for a nullable nested group's ordinary entry.
    let lookup: BTreeMap<_, _> = rules
        .iter()
        .map(|(name, rule)| (name.as_str(), rule))
        .collect();
    let mut called = BTreeSet::new();
    let mut expressions = vec![&parent.body];
    while let Some(expr) = expressions.pop() {
        match &expr.kind {
            Kind::Call(name) => {
                if called.insert(name.clone())
                    && let Some(rule) = lookup.get(name.as_str())
                {
                    expressions.push(&rule.body);
                }
            }
            Kind::Sequence(items) | Kind::Alternative(items) => expressions.extend(items),
            Kind::Assign { value, .. }
            | Kind::BooleanAssign { value, .. }
            | Kind::SyntacticPredicate(value) => expressions.push(value),
            _ => {}
        }
    }
    rules.retain(|(name, _)| called.contains(name));
    Ok(rules)
}

/// Upstream excludes actions and unassigned non-fragment object calls inside
/// unordered members. Syntax-only generated transitions remain explicit here.
pub(super) fn check(grammar: &Grammar, mut work: usize) -> Result<(), String> {
    fn debit(work: &mut usize) -> Result<(), String> {
        *work = work
            .checked_sub(1)
            .ok_or("Unordered validation work budget exceeded")?;
        Ok(())
    }
    fn contains_group(
        expression: &Expr,
        grammar: &Grammar,
        work: &mut usize,
    ) -> Result<bool, String> {
        let mut expressions = vec![expression];
        let mut visited = BTreeSet::new();
        while let Some(expression) = expressions.pop() {
            debit(work)?;
            match &expression.kind {
                Kind::Call(name) => {
                    if generated(name) {
                        return Ok(true);
                    }
                    if visited.insert(name)
                        && let Some(rule) = grammar.rules.get(name)
                    {
                        expressions.push(&rule.body);
                    }
                }
                Kind::Assign { value, .. }
                | Kind::BooleanAssign { value, .. }
                | Kind::SyntacticPredicate(value) => expressions.push(value),
                Kind::Sequence(items) | Kind::Alternative(items) => expressions.extend(items),
                _ => {}
            }
        }
        Ok(false)
    }
    for (name, rule) in &grammar.rules {
        if compact_rule(name) && !compact_uses_branching(name) {
            let Kind::Alternative(members) = &rule.body.kind else {
                return Err("Invalid compact unordered member list".into());
            };
            let mut tokens = BTreeSet::new();
            for member in members {
                let Kind::Call(member_name) = &member.kind else {
                    return Err("Invalid compact unordered member".into());
                };
                let (prefix, calls) = grammar
                    .rules
                    .get(member_name)
                    .and_then(|member| compact_member_prefix(grammar, name, &member.body))
                    .ok_or(
                        "Cannot prove a distinct opening token for the effective unordered group",
                    )?;
                work = work
                    .checked_sub(calls)
                    .ok_or("Unordered validation work budget exceeded")?;
                tokens.insert(prefix);
            }
            if !unique_prefixes(tokens, members.len()) {
                return Err(
                    "Cannot prove distinct opening tokens for the effective unordered group".into(),
                );
            }
        }
        let mut pending = vec![(&rule.body, false)];
        while let Some((expression, assigned)) = pending.pop() {
            debit(&mut work)?;
            // Full predicates speculatively parse their operand. First-token
            // predicates inspect its FIRST set without entering the group.
            if matches!(expression.kind, Kind::SyntacticPredicate(_))
                && contains_group(expression, grammar, &mut work)?
            {
                return Err("Unordered groups cannot occur within syntax predicates".into());
            }
            match &expression.kind {
                Kind::Action(_) | Kind::Capture { .. } if generated(name) => {
                    return Err("Actions cannot occur inside unordered groups".into());
                }
                Kind::Call(target) if generated(name) && !assigned => {
                    if grammar
                        .rules
                        .get(target)
                        .is_some_and(|rule| !rule.fragment && rule.datatype.is_none())
                    {
                        return Err(
                            "Unassigned object calls cannot occur inside unordered groups".into(),
                        );
                    }
                }
                Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => {
                    pending.push((value, true))
                }
                Kind::SyntacticPredicate(value) => pending.push((value, assigned)),
                Kind::Sequence(items) | Kind::Alternative(items) => {
                    pending.extend(items.iter().map(|item| (item, assigned)))
                }
                _ => {}
            }
        }
    }
    Ok(())
}
