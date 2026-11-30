//! Shared rule prediction for first-token-guarded repetitions.
use super::{Expr, Grammar, Kind, Rule, emitted_parser_rules, first_sets};
use std::collections::{BTreeMap, BTreeSet};

fn ungroup(mut kind: &Kind) -> Option<&Kind> {
    while let Kind::Sequence(items) = kind {
        let [item] = items.as_slice() else {
            break;
        };
        if item.cardinality != '1' || item.first_set_predicated {
            return None;
        }
        kind = &item.kind;
    }
    Some(kind)
}

pub(super) fn target(kind: &Kind) -> Option<&str> {
    if let Kind::Call(name) = ungroup(kind)? {
        Some(name)
    } else {
        None
    }
}

fn repeat_target(kind: &Kind) -> Option<&str> {
    match ungroup(kind)? {
        Kind::Assign { value, .. } if value.cardinality == '1' && !value.first_set_predicated => {
            target(&value.kind)
        }
        _ => target(kind),
    }
}

#[derive(Default)]
pub(super) struct Prepared {
    calls: BTreeMap<String, bool>,
    inline: BTreeMap<String, InlineRepeat>,
    pub rules: BTreeSet<String>,
    pub nullable_choices: BTreeSet<String>,
    pub quantified_choices: BTreeMap<String, usize>,
}

enum InlineRepeat {
    OptionalMembers {
        may_shadow_exit: bool,
    },
    TrailingBranch {
        body: TrailingBody,
        ordered: Option<OrderedRepeatChoice>,
        trailing_has_starters: bool,
        may_shadow_exit: bool,
    },
}

#[derive(Clone, Copy)]
enum TrailingBody {
    Optional,
    OptionalChoice,
    GuardedRepeat,
    Members,
    Choice,
    Call,
    FirstPrefix,
    Full,
    Required,
}

pub(super) struct OrderedRepeatChoice {
    pub nullable_full_arms: Vec<usize>,
    pub nullable_first_arms: Vec<usize>,
    pub nullable_quantified_arms: Vec<usize>,
    pub authored_trailing_guard: bool,
    pub nullable_trailing_arm: bool,
    pub prefix_starters: Option<BTreeSet<String>>,
}

impl Prepared {
    fn retain_rules(&mut self, progress: Progress<'_>) {
        self.rules
            .extend(progress.rules.into_iter().map(str::to_owned));
        self.nullable_choices
            .extend(progress.nullable_choices.into_iter().map(str::to_owned));
    }

    pub(super) fn call_may_shadow_exit(&self, kind: &Kind) -> Option<bool> {
        repeat_target(kind).and_then(|name| self.calls.get(name).copied())
    }

    pub(super) fn qualifies_nullable_repeat(&self, path: &str, kind: &Kind) -> bool {
        self.inline.contains_key(path) || self.call_may_shadow_exit(kind).is_some()
    }

    pub(super) fn prepare_inline(&self, path: &str, kind: &mut Kind) -> Option<bool> {
        match self.inline.get(path)? {
            InlineRepeat::OptionalMembers { may_shadow_exit } => {
                mark_skippable_members(inline_members_mut(kind)?);
                Some(*may_shadow_exit)
            }
            InlineRepeat::TrailingBranch {
                body,
                ordered,
                trailing_has_starters,
                may_shadow_exit,
            } => {
                prepare_trailing_branch(kind, *body, ordered.as_ref(), *trailing_has_starters)?;
                Some(*may_shadow_exit)
            }
        }
    }

    pub(super) fn ordered_repeat_choice(&self, path: &str) -> Option<&OrderedRepeatChoice> {
        match self.inline.get(path)? {
            InlineRepeat::TrailingBranch { ordered, .. } => ordered.as_ref(),
            InlineRepeat::OptionalMembers { .. } => None,
        }
    }
}

/// Follow only transparent, mandatory fragment calls. The normal call-depth
/// limit bounds the search before fragment-cycle validation runs.
fn guarded_rule<'g>(grammar: &'g Grammar, name: &str) -> Option<(&'g str, &'g Rule)> {
    let mut current = grammar.rules.get_key_value(name)?;
    for _ in 0..grammar.prediction_call_depth() {
        let (name, rule) = current;
        if rule.fragment
            && rule.body.cardinality == '1'
            && !rule.body.first_set_predicated
            && let Some(next) = target(&rule.body.kind)
        {
            current = grammar.rules.get_key_value(next)?;
        } else {
            return Some((name, rule));
        }
    }
    None
}

pub(super) fn skippable_member(expr: &Expr) -> bool {
    matches!(expr.cardinality, '?' | '*') && !matches!(expr.kind, Kind::SyntacticPredicate(_))
}

fn required_call(member: &Expr) -> Option<&str> {
    (member.cardinality == '1' && !member.first_set_predicated)
        .then(|| repeat_target(&member.kind))
        .flatten()
}

pub(super) fn required_group(member: &Expr) -> Option<&[Expr]> {
    if member.cardinality == '1'
        && !member.first_set_predicated
        && let Kind::Sequence(items) = &member.kind
    {
        return Some(items);
    }
    None
}

#[derive(Default)]
struct Progress<'g> {
    starts: BTreeSet<String>,
    rules: BTreeSet<&'g str>,
    nullable_choices: BTreeSet<&'g str>,
    crosses_erased: bool,
}

impl<'g> Progress<'g> {
    fn merge(&mut self, nested: Self) {
        self.starts.extend(nested.starts);
        self.rules.extend(nested.rules);
        self.nullable_choices.extend(nested.nullable_choices);
        self.crosses_erased |= nested.crosses_erased;
    }
}

fn prove_members<'g>(
    members: &[Expr],
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
    allow_nullable_choices: bool,
) -> Result<Option<Progress<'g>>, String> {
    if members.is_empty() {
        return Ok(None);
    }
    let mut progress = Progress::default();
    for member in members {
        *remaining = remaining
            .checked_sub(1)
            .ok_or("Guarded repetition analysis work budget exceeded")?;
        if erased_member(member) {
            progress.crosses_erased = true;
            continue;
        }
        if skippable_member(member) {
            let ((tokens, _), facts) =
                first_sets::analyze_occurrence_with_remaining(member, grammar, 0, remaining)?;
            if tokens.is_empty() {
                return Ok(None);
            }
            if facts.body_nullable != Some(false) {
                if !allow_nullable_choices
                    || member.cardinality != '*'
                    || !member.first_set_predicated
                {
                    return Ok(None);
                }
                let Some(nested) =
                    prove_nullable_guarded_repeat(member, grammar, remaining, active)?
                else {
                    return Ok(None);
                };
                progress.merge(nested);
            }
            progress.starts.extend(tokens);
            continue;
        }
        let nested = if allow_nullable_choices && let Some(branches) = required_choice(member) {
            prove_nullable_choice(branches, grammar, remaining, active)?
        } else if let Some(group) = required_group(member) {
            prove_members(group, grammar, remaining, active, allow_nullable_choices)?
        } else if let Some(name) = required_call(member) {
            prove_rule(name, grammar, remaining, active, allow_nullable_choices)?
                .map(|(progress, _)| progress)
        } else {
            None
        };
        let Some(nested) = nested else {
            return Ok(None);
        };
        progress.merge(nested);
    }
    Ok((!progress.starts.is_empty()).then_some(progress))
}

fn prove_rule<'g>(
    name: &str,
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
    allow_nullable_choices: bool,
) -> Result<Option<(Progress<'g>, bool)>, String> {
    let Some((name, rule)) = guarded_rule(grammar, name) else {
        return Ok(None);
    };
    if active.len() >= grammar.prediction_call_depth() || !active.insert(name) {
        return Ok(None);
    }
    let (proof, is_choice) =
        if allow_nullable_choices && let Some((_, branches)) = nullable_choice(&rule.body) {
            (
                prove_nullable_choice(branches, grammar, remaining, active),
                true,
            )
        } else if let Some(members) = rule_members(&rule.body) {
            (
                prove_members(members, grammar, remaining, active, allow_nullable_choices),
                false,
            )
        } else {
            (Ok(None), false)
        };
    active.remove(name);
    let Some(mut progress) = proof? else {
        return Ok(None);
    };
    if is_choice {
        progress.nullable_choices.insert(name);
    } else if progress.nullable_choices.is_empty() || required_call(&rule.body).is_none() {
        // Plain delegation to a choice adds no local optional decision.
        progress.rules.insert(name);
    }
    let may_shadow_exit = !rule.fragment || progress.starts.len() > 1;
    Ok(Some((progress, may_shadow_exit)))
}

fn prove_nullable_choice<'g>(
    branches: &[Expr],
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<Progress<'g>>, String> {
    let Some((fallback, earlier)) = branches.split_last() else {
        return Ok(None);
    };
    if earlier.is_empty() {
        return Ok(None);
    }
    let mut first = BTreeSet::new();
    let mut unconditional = BTreeSet::new();
    let mut unguarded = BTreeSet::new();
    for (index, branch) in branches.iter().enumerate() {
        let is_fallback = index + 1 == branches.len();
        let guard = super::visible_entry_guard_expression(branch);
        let full = full_branch(branch);
        let (starts, nullable) = first_sets::analyze_with_remaining(branch, grammar, 0, remaining)?;
        // Full predicates can leave a shared starter for another guarded arm.
        // A first-token guard already claims its starter once reached.
        let competing = if full {
            &unguarded
        } else if guard.is_some() {
            &unconditional
        } else {
            &first
        };
        let erased_fallback = is_fallback
            && nullable_full_branch_parts(branch).is_some_and(|(operand, suffix)| {
                super::erased_parser_body(operand) && suffix.iter().all(erased_member)
            });
        if (starts.is_empty() && !erased_fallback)
            || (!is_fallback && super::overlaps(competing, &starts))
            || nullable != is_fallback
        {
            return Ok(None);
        }
        if let Some(guard) = guard {
            let qualified = full
                || (guard.first_set_predicated
                    && first_sets::analyze_predicate(guard, grammar, remaining)?.0 == starts);
            if !qualified {
                return Ok(None);
            }
        }
        if !full {
            unconditional.extend(starts.iter().cloned());
        }
        if guard.is_none() {
            unguarded.extend(starts.iter().cloned());
        }
        first.extend(starts);
    }
    if nullable_full_branch_parts(fallback).is_some() {
        return Ok(
            prove_nullable_full_branch(fallback, grammar, remaining, active)?.map(
                |mut progress| {
                    progress.starts = first;
                    progress
                },
            ),
        );
    }
    let Some(members) = called_fallback_members(fallback) else {
        return Ok(None);
    };
    Ok(
        prove_members(members, grammar, remaining, active, true)?.map(|mut progress| {
            progress.starts = first;
            progress
        }),
    )
}

pub(super) fn nullable_choice(mut body: &Expr) -> Option<(&Expr, &[Expr])> {
    while body.cardinality == '1' && !body.first_set_predicated {
        match &body.kind {
            Kind::Alternative(branches) => return Some((body, branches)),
            Kind::Sequence(items) => {
                let [choice] = &items[action_prefix(items)..] else {
                    break;
                };
                body = choice;
            }
            _ => break,
        }
    }
    None
}

pub(super) fn required_choice(member: &Expr) -> Option<&[Expr]> {
    if member.cardinality == '1'
        && !member.first_set_predicated
        && let Kind::Alternative(branches) = &member.kind
    {
        Some(branches)
    } else {
        None
    }
}

fn prepare_nullable_choice(mut body: &mut Expr) -> Result<(), String> {
    while body.cardinality == '1' && !body.first_set_predicated {
        match &mut body.kind {
            Kind::Alternative(branches) => {
                return prepare_choice_fallback(branches)
                    .ok_or_else(|| "Missing nullable predicate fallback".into());
            }
            Kind::Sequence(items) => {
                let start = action_prefix(items);
                let [choice] = &mut items[start..] else { break };
                body = choice;
            }
            _ => break,
        }
    }
    Err("Missing nullable predicate choice".into())
}

fn prepare_choice_fallback(branches: &mut [Expr]) -> Option<()> {
    let fallback = branches.last_mut()?;
    if full_branch(fallback) {
        prepare_nullable_full_branch(fallback)?;
    } else {
        let leaf = unwrap_branch_mut(fallback)?;
        if skippable_member(leaf)
            && let Kind::Sequence(items) = &mut leaf.kind
            && let [body] = items.as_mut_slice()
        {
            // Both guards test the same first tokens on the sole required body.
            remove_redundant_first(body);
        }
        prepare_rule_members(leaf);
    }
    Some(())
}

fn remove_redundant_first(mut body: &mut Expr) {
    while body.cardinality == '1' {
        if body.first_set_predicated {
            body.first_set_predicated = false;
            return;
        }
        let Kind::Sequence(items) = &mut body.kind else {
            return;
        };
        let [member] = items.as_mut_slice() else {
            return;
        };
        body = member;
    }
}

pub(super) fn called_fallback_members(mut branch: &Expr) -> Option<&[Expr]> {
    // An authored first-token guard can wrap the optional member. Its
    // enclosing choice still admits the empty arm on caller continuations.
    while branch.cardinality == '1'
        && let Kind::Sequence(items) = &branch.kind
        && let [member] = items.as_slice()
    {
        branch = member;
    }
    rule_members(branch)
}

pub(super) fn inline_skippable_choice(member: &Expr) -> Option<(&Expr, &[Expr])> {
    if !skippable_member(member) {
        return None;
    }
    let mut choice = member;
    if let Kind::Sequence(items) = &member.kind
        && let [item] = items.as_slice()
    {
        choice = unwrap_branch(item);
    }
    if let Kind::Alternative(branches) = &choice.kind {
        Some((choice, branches))
    } else {
        None
    }
}

pub(super) fn inline_members(kind: &Kind) -> Option<&[Expr]> {
    let Kind::Sequence(items) = kind else {
        return None;
    };
    if let [item] = items.as_slice() {
        if item.cardinality == '1' && !item.first_set_predicated {
            return inline_members(&item.kind);
        }
        // The caller handles a single '?' separately. A single '*' must
        // retain its ability to consume more than one body occurrence.
        return (item.cardinality == '*' && skippable_member(item)).then_some(items);
    }
    (!items.is_empty()
        && items.iter().all(|item| {
            skippable_member(item)
                || erased_member(item)
                || required_call(item).is_some()
                || required_group(item).is_some()
                || required_choice(item).is_some()
        }))
    .then_some(items)
}

fn inline_members_mut(kind: &mut Kind) -> Option<&mut [Expr]> {
    let Kind::Sequence(items) = kind else {
        return None;
    };
    if items.len() == 1 && items[0].cardinality == '1' && !items[0].first_set_predicated {
        return inline_members_mut(&mut items[0].kind);
    }
    Some(items)
}

fn unwrap_branch(mut branch: &Expr) -> &Expr {
    while branch.cardinality == '1' && !branch.first_set_predicated {
        let Kind::Sequence(items) = &branch.kind else {
            break;
        };
        let [item] = items.as_slice() else { break };
        branch = item;
    }
    branch
}

pub(super) fn full_branch(branch: &Expr) -> bool {
    super::visible_entry_guard_expression(branch).is_some_and(|guard| {
        guard.cardinality == '1'
            && !guard.first_set_predicated
            && matches!(guard.kind, Kind::SyntacticPredicate(_))
    })
}

fn erased_member(expr: &Expr) -> bool {
    expr.cardinality == '1'
        && !expr.first_set_predicated
        && (super::erased_parser_body(expr)
            || matches!(&expr.kind, Kind::SyntacticPredicate(body) if super::erased_parser_body(body)))
}

pub(super) fn nullable_full_branch_parts(branch: &Expr) -> Option<(&Expr, &[Expr])> {
    let leaf = unwrap_branch(branch);
    let (head, suffix) = match &leaf.kind {
        Kind::Sequence(items) => items.split_first()?,
        _ => (leaf, &[][..]),
    };
    let head = unwrap_branch(head);
    let Kind::SyntacticPredicate(operand) = &head.kind else {
        return None;
    };
    (head.cardinality == '1' && !head.first_set_predicated).then_some((operand, suffix))
}

pub(super) fn first_guarded_prefix(branch: &Expr) -> Option<(&Expr, &[Expr])> {
    let Kind::Sequence(items) = &unwrap_branch(branch).kind else {
        return None;
    };
    let (head, suffix) = items.split_first()?;
    let head = unwrap_branch(head);
    (matches!(head.cardinality, '1' | '+') && head.first_set_predicated && !suffix.is_empty())
        .then_some((head, suffix))
}

fn prove_trailing_branch<'g>(
    repeat: &Expr,
    grammar: &'g Grammar,
    allow_ordered_choice: bool,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<(InlineRepeat, Progress<'g>)>, String> {
    let Some(Kind::Alternative(branches)) = ungroup(&repeat.kind) else {
        return Ok(None);
    };
    let Some((last, earlier)) = branches.split_last() else {
        return Ok(None);
    };
    if earlier.is_empty() {
        return Ok(None);
    }
    let guarded_leaf = unwrap_branch(last);
    let leaf = unwrap_branch_for_members(guarded_leaf);
    let guard = super::visible_entry_guard_expression(last);
    let first_guard = guarded_leaf.first_set_predicated;
    let full_guard = full_branch(last);
    let ((first, nullable), facts) =
        first_sets::analyze_occurrence_with_remaining(leaf, grammar, 0, remaining)?;
    let first_prefix = nullable.then(|| first_guarded_prefix(last)).flatten();
    let authored_trailing_guard = guard.is_some() || first_prefix.is_some();
    // Empty first-token predicates use the separate completion proof.
    if authored_trailing_guard
        && first_sets::analyze_predicate(repeat, grammar, remaining)?
            .0
            .is_empty()
    {
        return Ok(None);
    }
    if first.is_empty()
        || (guard.is_some() && !(first_guard || full_guard || first_prefix.is_some()))
    {
        return Ok(None);
    }
    let (body, mut progress) = if !nullable {
        if !allow_ordered_choice
            || (authored_trailing_guard && !(first_guard || full_guard))
            || !earlier.iter().any(super::visible_entry_guard)
        {
            return Ok(None);
        }
        (TrailingBody::Required, Progress::default())
    } else if leaf.cardinality == '?'
        && skippable_member(leaf)
        && facts.body_nullable == Some(false)
    {
        (TrailingBody::Optional, Progress::default())
    } else if allow_ordered_choice && first_guard && matches!(leaf.cardinality, '*' | '+') {
        let progress = if facts.body_nullable == Some(false) {
            Progress::default()
        } else {
            let Some(progress) = prove_nullable_guarded_repeat(leaf, grammar, remaining, active)?
            else {
                return Ok(None);
            };
            progress
        };
        (TrailingBody::GuardedRepeat, progress)
    } else if allow_ordered_choice
        && first_guard
        && leaf.cardinality == '?'
        && let Some(branches) = optional_choice(leaf)
        && let Some(progress) = prove_nullable_choice(branches, grammar, remaining, active)?
    {
        (TrailingBody::OptionalChoice, progress)
    } else if !allow_ordered_choice || leaf.cardinality != '1' {
        return Ok(None);
    } else if let Some((head, suffix)) = first_prefix {
        let Some(progress) = prove_first_prefix(head, suffix, grammar, remaining, active)? else {
            return Ok(None);
        };
        (TrailingBody::FirstPrefix, progress)
    } else if let Some(name) = repeat_target(&leaf.kind)
        && let Some((progress, _)) =
            prove_rule(name, grammar, remaining, active, allow_ordered_choice)?
    {
        (TrailingBody::Call, progress)
    } else if let Some(members) = inline_members(&leaf.kind)
        && let Some(progress) =
            prove_members(members, grammar, remaining, active, allow_ordered_choice)?
    {
        (TrailingBody::Members, progress)
    } else if let Kind::Alternative(branches) = &leaf.kind
        && let Some(progress) = prove_nullable_choice(branches, grammar, remaining, active)?
    {
        (TrailingBody::Choice, progress)
    } else if full_guard
        && let Some(progress) = prove_nullable_full_branch(last, grammar, remaining, active)?
    {
        (TrailingBody::Full, progress)
    } else {
        return Ok(None);
    };
    let mut order_choice = authored_trailing_guard
        || !matches!(body, TrailingBody::Optional)
        || (allow_ordered_choice && earlier.iter().any(super::visible_entry_guard));
    let mut earlier_starts = BTreeSet::new();
    let mut unguarded_starts = BTreeSet::new();
    let mut earlier_overlap = false;
    let mut nullable_full_arms = Vec::new();
    let mut nullable_first_arms = Vec::new();
    let mut nullable_quantified_arms = Vec::new();
    let mut prefix_starters = first_prefix
        .map(|(head, _)| {
            first_sets::analyze_predicate(head, grammar, remaining).map(|first| first.0)
        })
        .transpose()?;
    for (index, branch) in earlier.iter().enumerate() {
        let (starts, nullable) = first_sets::analyze_with_remaining(branch, grammar, 0, remaining)?;
        if let Some(allowed) = &mut prefix_starters {
            allowed.extend(first_sets::analyze_predicate(branch, grammar, remaining)?.0);
        }
        let leaf = unwrap_branch(branch);
        let empty_full = matches!(leaf.kind, Kind::SyntacticPredicate(_)) && erased_member(leaf);
        if starts.is_empty() && !empty_full {
            return Ok(None);
        }
        if nullable {
            if !allow_ordered_choice {
                return Ok(None);
            }
            let branch_progress = if leaf.cardinality == '1' && leaf.first_set_predicated {
                nullable_first_arms.push(index);
                prove_first_operand(leaf, grammar, remaining, active)?
            } else if matches!(leaf.cardinality, '*' | '+')
                && leaf.first_set_predicated
                && branches[index + 1..].iter().all(|later| {
                    super::visible_entry_guard_expression(later)
                        .is_some_and(|guard| guard.cardinality == '1')
                })
            {
                nullable_quantified_arms.push(index);
                prove_nullable_guarded_repeat(leaf, grammar, remaining, active)?
            } else {
                nullable_full_arms.push(index);
                prove_nullable_full_branch(branch, grammar, remaining, active)?
            };
            let Some(branch_progress) = branch_progress else {
                return Ok(None);
            };
            progress.merge(branch_progress);
            order_choice = true;
        }
        order_choice |= super::overlaps(&starts, &first);
        if !full_branch(branch) {
            earlier_overlap |= super::overlaps(&starts, &unguarded_starts);
            unguarded_starts.extend(starts.iter().cloned());
        }
        earlier_starts.extend(starts);
    }
    if matches!(body, TrailingBody::Required)
        && nullable_full_arms.is_empty()
        && nullable_first_arms.is_empty()
        && nullable_quantified_arms.is_empty()
    {
        return Ok(None);
    }
    let trailing_has_starters = !authored_trailing_guard
        && (!order_choice
            || !first_sets::analyze_predicate(last, grammar, remaining)?
                .0
                .is_empty());
    if order_choice
        && (!allow_ordered_choice
            || earlier_overlap
            || earlier.iter().enumerate().any(|(index, branch)| {
                !nullable_quantified_arms.contains(&index)
                    && super::visible_entry_guard_expression(branch)
                        .is_some_and(|guard| guard.cardinality != '1')
            }))
    {
        return Ok(None);
    }
    earlier_starts.extend(first);
    let may_shadow_exit = prefix_starters.as_ref().unwrap_or(&earlier_starts).len() > 1;
    Ok(Some((
        InlineRepeat::TrailingBranch {
            body,
            ordered: order_choice.then_some(OrderedRepeatChoice {
                nullable_full_arms,
                nullable_first_arms,
                nullable_quantified_arms,
                authored_trailing_guard,
                nullable_trailing_arm: nullable,
                prefix_starters,
            }),
            trailing_has_starters,
            may_shadow_exit,
        },
        progress,
    )))
}

fn prove_nullable_guarded_repeat<'g>(
    repeat: &Expr,
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<Progress<'g>>, String> {
    if first_sets::analyze_predicate(repeat, grammar, remaining)?
        .0
        .is_empty()
    {
        return Ok(None);
    }
    if let Some(name) = repeat_target(&repeat.kind) {
        return Ok(
            prove_rule(name, grammar, remaining, active, true)?.map(|(progress, _)| progress)
        );
    }
    Ok(
        prove_inline_repeat(repeat, grammar, true, remaining, active)?
            .map(|(_, progress)| progress),
    )
}

fn prove_inline_repeat<'g>(
    repeat: &Expr,
    grammar: &'g Grammar,
    allow_ordered_choice: bool,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<(InlineRepeat, Progress<'g>)>, String> {
    if let Some(members) = inline_members(&repeat.kind)
        && let Some(progress) =
            prove_members(members, grammar, remaining, active, allow_ordered_choice)?
        && (!progress.crosses_erased
            || !first_sets::analyze_predicate(repeat, grammar, remaining)?
                .0
                .is_empty())
    {
        return Ok(Some((
            InlineRepeat::OptionalMembers {
                may_shadow_exit: progress.starts.len() > 1,
            },
            progress,
        )));
    }
    prove_trailing_branch(repeat, grammar, allow_ordered_choice, remaining, active)
}

fn prove_first_prefix<'g>(
    head: &Expr,
    suffix: &[Expr],
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<Progress<'g>>, String> {
    let head = if head.cardinality == '+' {
        prove_nullable_guarded_repeat(head, grammar, remaining, active)?
    } else {
        prove_first_operand(head, grammar, remaining, active)?
    };
    let Some(mut progress) = head else {
        return Ok(None);
    };
    if !suffix.iter().all(erased_member) {
        let Some(tail) = prove_members(suffix, grammar, remaining, active, true)? else {
            return Ok(None);
        };
        progress.merge(tail);
    }
    Ok(Some(progress))
}

fn prove_first_operand<'g>(
    operand: &Expr,
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<Progress<'g>>, String> {
    let kind = &unwrap_branch_for_members(operand).kind;
    if let Kind::Alternative(branches) = kind {
        prove_nullable_choice(branches, grammar, remaining, active)
    } else if let Some(name) = repeat_target(kind) {
        Ok(prove_rule(name, grammar, remaining, active, true)?.map(|(progress, _)| progress))
    } else if let Some(members) = inline_members(kind) {
        prove_members(members, grammar, remaining, active, true)
    } else {
        Ok(None)
    }
}

fn prove_nullable_full_branch<'g>(
    branch: &Expr,
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<Progress<'g>>, String> {
    let Some((operand, suffix)) = nullable_full_branch_parts(branch) else {
        return Ok(None);
    };
    let mut progress = Progress::default();
    if !super::erased_parser_body(operand) {
        let Some(members) = rule_members(operand) else {
            return Ok(None);
        };
        let Some(head) = prove_members(members, grammar, remaining, active, true)? else {
            return Ok(None);
        };
        progress.merge(head);
    }
    if !suffix.iter().all(erased_member) {
        let Some(tail) = prove_members(suffix, grammar, remaining, active, true)? else {
            return Ok(None);
        };
        progress.merge(tail);
    }
    Ok(Some(progress))
}

fn optional_choice(optional: &Expr) -> Option<&[Expr]> {
    let Kind::Sequence(items) = &optional.kind else {
        return None;
    };
    let [body] = items.as_slice() else {
        return None;
    };
    required_choice(unwrap_branch(body))
}

fn prepare_trailing_branch(
    mut kind: &mut Kind,
    body: TrailingBody,
    ordered: Option<&OrderedRepeatChoice>,
    trailing_has_starters: bool,
) -> Option<()> {
    while let Kind::Sequence(items) = kind {
        let [item] = items.as_mut_slice() else {
            return None;
        };
        kind = &mut item.kind;
    }
    let Kind::Alternative(branches) = kind else {
        return None;
    };
    let (last, earlier) = branches.split_last_mut()?;
    let authored_trailing_guard = ordered.is_some_and(|choice| choice.authored_trailing_guard);
    let nullable_fallback = ordered.is_some()
        && !matches!(body, TrailingBody::Required)
        && earlier.iter().any(full_branch);
    let leaf = unwrap_branch_mut(last)?;
    match body {
        TrailingBody::Optional if nullable_fallback && !authored_trailing_guard => {
            leaf.first_set_predicated = true;
        }
        // Entry on the last branch's first token requires its optional body.
        TrailingBody::Optional => leaf.cardinality = '1',
        TrailingBody::OptionalChoice => {
            leaf.cardinality = '1';
            let Kind::Alternative(branches) = &mut unwrap_branch_mut(leaf)?.kind else {
                return None;
            };
            prepare_choice_fallback(branches)?;
        }
        TrailingBody::GuardedRepeat => {}
        TrailingBody::Members => mark_skippable_members(inline_members_mut(&mut leaf.kind)?),
        TrailingBody::Choice => {
            let Kind::Alternative(branches) = &mut leaf.kind else {
                return None;
            };
            prepare_choice_fallback(branches)?;
        }
        TrailingBody::FirstPrefix => {
            let Kind::Sequence(items) = &mut leaf.kind else {
                return None;
            };
            let (head, suffix) = items.split_first_mut()?;
            prepare_first_operand(head)?;
            mark_skippable_members(suffix);
        }
        TrailingBody::Full => prepare_nullable_full_branch(last)?,
        TrailingBody::Call | TrailingBody::Required => {}
    }
    if let Some(ordered) = ordered {
        for (index, branch) in earlier.iter_mut().enumerate() {
            if ordered.nullable_full_arms.contains(&index) {
                prepare_nullable_full_branch(branch)?;
            }
            if ordered.nullable_first_arms.contains(&index) {
                prepare_first_operand(branch)?;
            }
            if !super::visible_entry_guard(branch) {
                branch.first_set_predicated = true;
            }
        }
        if !ordered.authored_trailing_guard && !nullable_fallback && trailing_has_starters {
            last.first_set_predicated = true;
        }
    }
    Some(())
}

fn prepare_first_operand(operand: &mut Expr) -> Option<()> {
    let leaf = unwrap_branch_mut(operand)?;
    if leaf.cardinality == '1' {
        if let Kind::Alternative(branches) = &mut leaf.kind {
            prepare_choice_fallback(branches)?;
        } else if let Some(members) = inline_members_mut(&mut leaf.kind) {
            mark_skippable_members(members);
        }
    }
    Some(())
}

fn prepare_nullable_full_branch(branch: &mut Expr) -> Option<()> {
    let leaf = unwrap_branch_mut(branch)?;
    let head = if let Kind::Sequence(items) = &mut leaf.kind {
        let (head, suffix) = items.split_first_mut()?;
        mark_skippable_members(suffix);
        unwrap_branch_mut(head)?
    } else {
        leaf
    };
    let Kind::SyntacticPredicate(operand) = &mut head.kind else {
        return None;
    };
    prepare_rule_members(operand);
    Some(())
}

fn unwrap_branch_mut(branch: &mut Expr) -> Option<&mut Expr> {
    if branch.cardinality != '1'
        || !matches!(&branch.kind, Kind::Sequence(items) if items.len() == 1)
    {
        return Some(branch);
    }
    let Kind::Sequence(items) = &mut branch.kind else {
        return None;
    };
    unwrap_branch_mut(items.first_mut()?)
}

pub(super) fn ordered_choice(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let mut choice = expr;
    if let Kind::Sequence(items) = &choice.kind {
        let [child] = items.as_slice() else {
            return None;
        };
        choice = unwrap_branch(child);
    }
    let Kind::Alternative(branches) = &choice.kind else {
        return None;
    };
    Some((choice, unwrap_branch_for_members(branches.last()?)))
}

pub(super) fn unwrap_branch_for_members(mut branch: &Expr) -> &Expr {
    while branch.cardinality == '1' {
        let Kind::Sequence(items) = &branch.kind else {
            break;
        };
        let [item] = items.as_slice() else { break };
        branch = item;
    }
    branch
}

pub(super) fn rule_members(body: &Expr) -> Option<&[Expr]> {
    if skippable_member(body) || required_call(body).is_some() || required_choice(body).is_some() {
        return Some(std::slice::from_ref(body));
    }
    if body.cardinality == '1'
        && !body.first_set_predicated
        && let Kind::Sequence(items) = &body.kind
    {
        let members = &items[action_prefix(items)..];
        if let [member] = members {
            return rule_members(member);
        }
        return Some(members);
    }
    None
}

fn action_prefix(items: &[Expr]) -> usize {
    items
        .iter()
        .take_while(|item| {
            item.cardinality == '1'
                && !item.first_set_predicated
                && matches!(item.kind, Kind::Action(_))
        })
        .count()
}

fn mark_skippable_members(members: &mut [Expr]) {
    for member in members {
        if skippable_member(member) {
            member.first_set_predicated = true;
        } else if member.cardinality == '1' && !member.first_set_predicated {
            match &mut member.kind {
                Kind::Sequence(items) => mark_skippable_members(items),
                Kind::Alternative(branches) => {
                    let _ = prepare_choice_fallback(branches);
                }
                _ => {}
            }
        }
    }
}

fn prepare_rule_members(body: &mut Expr) {
    if body.cardinality == '1'
        && !body.first_set_predicated
        && let Kind::Sequence(items) = &mut body.kind
    {
        let prefix = action_prefix(items);
        let members = &mut items[prefix..];
        if let [member] = members {
            prepare_rule_members(member);
        } else {
            mark_skippable_members(members);
        }
    } else {
        mark_skippable_members(std::slice::from_mut(body));
    }
}

fn check_quantified_choice_arms(
    repeat: &Expr,
    grammar: &Grammar,
    remaining: &mut usize,
) -> Result<(), String> {
    let Some(Kind::Alternative(arms)) = ungroup(&repeat.kind) else {
        return Ok(());
    };
    let mut unguarded_later_arm = false;
    for arm in arms.iter().rev() {
        *remaining = remaining
            .checked_sub(1)
            .ok_or("Guarded repetition analysis work budget exceeded")?;
        let operand = unwrap_branch(arm);
        if unguarded_later_arm
            && operand.first_set_predicated
            && matches!(operand.cardinality, '*' | '+')
        {
            let (_, facts) =
                first_sets::analyze_occurrence_with_remaining(operand, grammar, 0, remaining)?;
            if facts.body_nullable == Some(true) {
                // The first-token test belongs to the quantified body. The
                // arm can reach its continuation without passing that test.
                return Err(
                    "A nullable quantified arm shadows a later unguarded alternative".into(),
                );
            }
        }
        unguarded_later_arm |= super::visible_entry_guard_expression(arm).is_none();
    }
    Ok(())
}

fn prove_quantified_choice<'g>(
    arms: &[Expr],
    grammar: &'g Grammar,
    remaining: &mut usize,
    active: &mut BTreeSet<&'g str>,
) -> Result<Option<(usize, Progress<'g>)>, String> {
    let Some((_, earlier)) = arms.split_last() else {
        return Ok(None);
    };
    for (index, arm) in earlier.iter().enumerate().rev() {
        *remaining = remaining
            .checked_sub(1)
            .ok_or("Guarded repetition analysis work budget exceeded")?;
        let operand = unwrap_branch(arm);
        if operand.first_set_predicated && operand.cardinality == '+' {
            let (_, facts) =
                first_sets::analyze_occurrence_with_remaining(operand, grammar, 0, remaining)?;
            if facts.body_nullable == Some(true) {
                return Ok(
                    prove_nullable_guarded_repeat(operand, grammar, remaining, active)?
                        .map(|progress| (index, progress)),
                );
            }
        }
    }
    Ok(None)
}

pub(super) fn prepare(
    grammar: &mut Grammar,
    allow_ordered_choice: bool,
    work: usize,
) -> Result<Prepared, String> {
    let mut remaining = work;
    let mut prepared = Prepared::default();
    let mut active = BTreeSet::new();
    let mut pending: Vec<(String, &Expr)> = emitted_parser_rules(grammar)
        .into_iter()
        .filter_map(|name| {
            let rule = grammar.rules.get(name)?;
            Some((format!("rule/{name}"), &rule.body))
        })
        .collect();
    while let Some((path, expr)) = pending.pop() {
        if allow_ordered_choice
            && expr.cardinality == '1'
            && let Kind::Alternative(arms) = &expr.kind
            && let Some((index, progress)) =
                prove_quantified_choice(arms, grammar, &mut remaining, &mut active)?
        {
            prepared.quantified_choices.insert(path.clone(), index);
            prepared.retain_rules(progress);
        }
        if expr.first_set_predicated && matches!(expr.cardinality, '*' | '+') {
            check_quantified_choice_arms(expr, grammar, &mut remaining)?;
            if let Some(name) = repeat_target(&expr.kind) {
                if !prepared.calls.contains_key(name)
                    && let Some((progress, may_shadow_exit)) = prove_rule(
                        name,
                        grammar,
                        &mut remaining,
                        &mut active,
                        allow_ordered_choice,
                    )?
                    && (!progress.crosses_erased
                        || !first_sets::analyze_predicate(expr, grammar, &mut remaining)?
                            .0
                            .is_empty())
                {
                    prepared.calls.insert(name.to_owned(), may_shadow_exit);
                    prepared.retain_rules(progress);
                }
            } else if let Some((choice, progress)) = prove_inline_repeat(
                expr,
                grammar,
                allow_ordered_choice,
                &mut remaining,
                &mut active,
            )? {
                prepared.inline.insert(path.clone(), choice);
                prepared.retain_rules(progress);
            }
        }
        match &expr.kind {
            Kind::Sequence(items) | Kind::Alternative(items) => {
                let segment = if matches!(expr.kind, Kind::Sequence(_)) {
                    's'
                } else {
                    'a'
                };
                pending.extend(
                    items
                        .iter()
                        .enumerate()
                        .map(|(index, item)| (format!("{path}/{segment}{index}"), item)),
                );
            }
            Kind::Assign { value, .. }
            | Kind::BooleanAssign { value, .. }
            | Kind::SyntacticPredicate(value) => pending.push((format!("{path}/value"), value)),
            _ => {}
        }
    }
    for name in &prepared.rules {
        let rule = grammar
            .rules
            .get_mut(name)
            .ok_or("Missing guarded repeat rule")?;
        // Ordinary calls share the same member decisions and construction.
        prepare_rule_members(&mut rule.body);
    }
    for name in &prepared.nullable_choices {
        let rule = grammar
            .rules
            .get_mut(name)
            .ok_or("Missing rule with a nullable predicate choice")?;
        prepare_nullable_choice(&mut rule.body)?;
    }
    Ok(prepared)
}
