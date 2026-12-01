//! Prediction can exit an unordered group before required membership is
//! checked. Quantifier admission needs the empty paths through that decision.
use super::{
    Expr, Grammar, Kind, SingletonRanges, SingletonSources, compact_rule, engine_rule, generated,
    initial_states,
};
use crate::grammar::AnalysisError;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum EmptyPath {
    #[default]
    Consumes,
    Empty,
    Unordered,
}

fn debit(work: &mut usize) -> Result<(), String> {
    *work = work
        .checked_sub(1)
        .ok_or("Quantified unordered validation work budget exceeded")?;
    Ok(())
}

fn expression_path(
    expr: &Expr,
    paths: &BTreeMap<&str, EmptyPath>,
    singletons: Option<&SingletonRanges>,
    include_cardinality: bool,
    work: &mut usize,
) -> Result<EmptyPath, String> {
    debit(work)?;
    let path = match &expr.kind {
        Kind::Action(_) | Kind::Capture { .. } => EmptyPath::Empty,
        Kind::Call(name) | Kind::ScalarReference { rule: name, .. } => {
            paths.get(name.as_str()).copied().unwrap_or_default()
        }
        Kind::Sequence(items) => {
            let mut path = EmptyPath::Empty;
            for item in items {
                let child = expression_path(item, paths, singletons, true, work)?;
                if child == EmptyPath::Consumes {
                    path = child;
                    break;
                }
                path = path.max(child);
            }
            path
        }
        Kind::Alternative(items) => {
            let mut path = EmptyPath::Consumes;
            for item in items {
                path = path.max(expression_path(item, paths, singletons, true, work)?);
            }
            path
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => expression_path(value, paths, singletons, true, work)?,
        _ => EmptyPath::Consumes,
    };
    // A first-token predicate requires a token before entering the operand.
    let path = if expr.first_set_predicated {
        EmptyPath::Consumes
    } else {
        path
    };
    let path = if include_cardinality && matches!(expr.cardinality, '?' | '*') {
        path.max(EmptyPath::Empty)
    } else {
        path
    };
    if path == EmptyPath::Empty
        && let Some(ranges) = singletons
        && let Some(range) = &expr.original_range
        && ranges.contains(&(range.start, range.end))
    {
        return Ok(EmptyPath::Unordered);
    }
    Ok(path)
}

fn group_path(
    body: &Expr,
    paths: &BTreeMap<&str, EmptyPath>,
    work: &mut usize,
) -> Result<EmptyPath, String> {
    if body.cardinality == '*' {
        return Ok(EmptyPath::Unordered);
    }
    let branches = match &body.kind {
        Kind::Alternative(branches) => branches,
        _ => std::slice::from_ref(body),
    };
    for branch in branches {
        debit(work)?;
        let member = match &branch.kind {
            // The subset state exits if there are no remaining required members.
            Kind::Sequence(items) => match items.first() {
                Some(member) => member,
                None => return Ok(EmptyPath::Unordered),
            },
            // Compact groups call the member directly.
            _ => branch,
        };
        if expression_path(member, paths, None, true, work)? != EmptyPath::Consumes {
            return Ok(EmptyPath::Unordered);
        }
    }
    Ok(EmptyPath::Consumes)
}

pub(in crate::grammar) fn check(
    grammar: &Grammar,
    singleton_sources: &SingletonSources,
    emitted: &BTreeSet<&str>,
    mut work: usize,
) -> Result<(), AnalysisError> {
    if singleton_sources.is_empty() && !grammar.rules.keys().any(|name| engine_rule(name)) {
        return Ok(());
    }
    let mut quantifiers = Vec::new();
    let mut callers = BTreeMap::<&str, BTreeSet<&str>>::new();
    for &name in emitted {
        debit(&mut work)?;
        let rule = grammar
            .rules
            .get(name)
            .ok_or("Missing emitted parser rule")?;
        let mut pending = vec![&rule.body];
        while let Some(expr) = pending.pop() {
            debit(&mut work)?;
            if matches!(expr.cardinality, '?' | '*' | '+')
                && !(engine_rule(name) && std::ptr::eq(expr, &rule.body))
            {
                quantifiers.push((name, expr));
            }
            match &expr.kind {
                Kind::Call(target) | Kind::ScalarReference { rule: target, .. } => {
                    if grammar.rules.contains_key(target) {
                        callers.entry(target).or_default().insert(name);
                    }
                }
                Kind::Sequence(items) | Kind::Alternative(items) => pending.extend(items),
                Kind::Assign { value, .. }
                | Kind::BooleanAssign { value, .. }
                | Kind::SyntacticPredicate(value) => pending.push(value),
                _ => {}
            }
        }
    }
    if quantifiers.is_empty() {
        return Ok(());
    }
    let entries = initial_states(grammar.rules.keys());
    let singletons = |name: &str| {
        let source = &grammar.declaration_sources.get(name)?.source;
        singleton_sources.get(&source.sha256)
    };
    let mut paths = BTreeMap::new();
    let mut pending = emitted.clone();
    while let Some(name) = pending.pop_first() {
        debit(&mut work)?;
        let body = &grammar.rules[name].body;
        let path = if entries.contains(name)
            || compact_rule(name)
            || generated(name) && name.ends_with(".required")
        {
            group_path(body, &paths, &mut work)?
        } else {
            expression_path(body, &paths, singletons(name), true, &mut work)?
        };
        if path > paths.get(name).copied().unwrap_or_default() {
            paths.insert(name, path);
            if let Some(callers) = callers.get(name) {
                for &caller in callers {
                    debit(&mut work)?;
                    pending.insert(caller);
                }
            }
        }
    }
    for (name, expr) in quantifiers {
        if expression_path(expr, &paths, singletons(name), false, &mut work)?
            == EmptyPath::Unordered
        {
            return Err(AnalysisError {
                related: None,
                declaration: Some(name.to_owned()),
                producer_declaration: Some(name.to_owned()),
                range: expr.original_range.clone(),
                message: "A quantified unordered group has an empty prediction path".into(),
            });
        }
    }
    Ok(())
}
