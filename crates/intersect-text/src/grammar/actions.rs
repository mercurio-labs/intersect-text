//! Shared action admission and bounded current-object flow analysis.
use super::{AnalysisError, Expr, Grammar, Kind, Rule};
use intersect_model::definitions::schema::Schema;
use std::collections::BTreeSet;

pub(super) fn leading(expr: &Expr) -> Option<&str> {
    if expr.cardinality != '1' {
        return None;
    }
    match &expr.kind {
        Kind::Action(class) => Some(class),
        Kind::Sequence(items) => items.first().and_then(leading),
        _ => None,
    }
}

// Assigned values and fragment bodies retain their existing ownership paths.
// This detects only direct unassigned object calls in the enclosing rule.
pub(super) fn has_unassigned_object_call(expr: &Expr, grammar: &Grammar) -> bool {
    match &expr.kind {
        Kind::SyntacticPredicate(value) => has_unassigned_object_call(value, grammar),
        Kind::Call(name) => grammar
            .rules
            .get(name)
            .is_some_and(|rule| !rule.fragment && rule.datatype.is_none()),
        Kind::Sequence(items) | Kind::Alternative(items) => items
            .iter()
            .any(|item| has_unassigned_object_call(item, grammar)),
        _ => false,
    }
}
pub(super) fn simple_count(expr: &Expr) -> usize {
    match &expr.kind {
        Kind::Action(_) => 1,
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => simple_count(value),
        Kind::Sequence(items) | Kind::Alternative(items) => items.iter().map(simple_count).sum(),
        _ => 0,
    }
}

pub(super) fn check(rule: &Rule, schema: &Schema, grammar: &Grammar) -> Result<(), AnalysisError> {
    if rule.uses_current_flow(grammar) {
        return check_current(rule, schema, grammar);
    }
    let actions = simple_count(&rule.body);
    if actions == 0 {
        return Ok(());
    }
    if rule.fragment || rule.datatype.is_some() {
        return Err("Simple actions are unsupported in fragments or datatype rules".into());
    }
    if actions != 1 || leading(&rule.body).is_none() {
        return Err(
            "Only one unconditional leading simple action is supported per object rule".into(),
        );
    }
    let selected = rule.construction_class();
    let class = schema.classes.get(selected).ok_or("Unknown action class")?;
    if grammar.profile != super::Profile::NativeV82 && (class.abstract_type || class.interface_type)
    {
        return Err("A simple action requires a concrete non-interface class".into());
    }
    if !schema.conforms(selected, &rule.class) {
        return Err(format!(
            "Action type {selected} does not conform to rule return type {}",
            rule.class
        )
        .into());
    }
    Ok(())
}

pub(super) fn has_capture(expr: &Expr) -> bool {
    match &expr.kind {
        Kind::Capture { .. } => true,
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => has_capture(value),
        Kind::Sequence(items) | Kind::Alternative(items) => items.iter().any(has_capture),
        _ => false,
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct CurrentClass {
    class: String,
    /// A group member established the current slot and the enclosing
    /// rule has yet to initialize or write to it outside the group.
    from_unordered_group: bool,
}

impl CurrentClass {
    fn established(class: &str) -> Self {
        Self {
            class: class.into(),
            from_unordered_group: false,
        }
    }
}

type Flow = BTreeSet<Option<CurrentClass>>;

fn check_replacement(
    input: &Flow,
    expr: &Expr,
    profile: super::Profile,
    legacy_message: &str,
    replacements: &mut Vec<AnalysisError>,
) -> Result<(), AnalysisError> {
    if input
        .iter()
        .flatten()
        .any(|owner| !owner.from_unordered_group)
    {
        if profile != super::Profile::NativeV82 {
            return Err(legacy_message.into());
        }
        let message = if matches!(expr.kind, Kind::Action(_)) {
            "An unassigned action is not allowed, when the 'current' was already created."
        } else {
            "An unassigned rule call is not allowed, when the 'current' was already created."
        };
        let mut error = AnalysisError::from(message);
        error.range = expr.original_range.clone();
        replacements.push(error);
    }
    Ok(())
}

fn implicit_construction_class<'r>(
    rule: &'r Rule,
    schema: &Schema,
    profile: super::Profile,
) -> Result<&'r str, AnalysisError> {
    let target = schema
        .classes
        .get(&rule.class)
        .ok_or("Unknown implicit construction class")?;
    // The selected parse path can return a concrete subtype. Ordinary V82
    // checks instantiability only if execution actually creates this class.
    if profile != super::Profile::NativeV82 && (target.abstract_type || target.interface_type) {
        return Err("Implicit construction requires a concrete non-interface class".into());
    }
    Ok(&rule.class)
}

fn check_current(rule: &Rule, schema: &Schema, grammar: &Grammar) -> Result<(), AnalysisError> {
    if !grammar.profile.has_current_actions() {
        return Err("Assigned-current actions require NativeV5".into());
    }
    if rule.fragment || rule.datatype.is_some() {
        return Err("Assigned-current actions require an object parser rule".into());
    }
    let mut budget = 10_000;
    let mut replacements = Vec::new();
    let output = flow(
        &rule.body,
        &[None].into(),
        rule,
        schema,
        grammar,
        &mut budget,
        &mut replacements,
    );
    let mut replacements = replacements.into_iter();
    if let Some(mut error) = replacements.next() {
        let mut seen = BTreeSet::new();
        if let Some(range) = &error.range {
            seen.insert((range.start, range.end, error.message.clone()));
        }
        let mut related: Vec<_> = replacements
            .filter_map(|next| {
                let range = next.range?;
                seen.insert((range.start, range.end, next.message.clone()))
                    .then_some(super::RelatedAdmissionDiagnostic {
                        declaration: None,
                        range,
                        message: next.message,
                    })
            })
            .collect();
        // Feature inference can fail independently of current-object tracking.
        // Inspect the resolved rule once admission is already known to fail.
        related.extend(
            repeated_type_changes(&rule.body, |expr| match &expr.kind {
                Kind::SyntacticPredicate(value) => TypeChange::Transparent(value),
                Kind::Sequence(items) | Kind::Alternative(items) => TypeChange::Compound {
                    items,
                    sequence: matches!(expr.kind, Kind::Sequence(_)),
                    repeats: matches!(expr.cardinality, '*' | '+'),
                },
                Kind::Action(_) | Kind::Capture { .. } => TypeChange::Action,
                Kind::Call(name)
                    if !matches!(expr.cardinality, '?' | '*')
                        && grammar
                            .rules
                            .get(name)
                            .is_some_and(|rule| !rule.fragment && rule.datatype.is_none()) =>
                {
                    TypeChange::Delegate(expr.original_range.clone())
                }
                _ => TypeChange::None,
            })
            .into_iter()
            .map(|(start, end)| super::RelatedAdmissionDiagnostic {
                declaration: None,
                range: start..end,
                message: REPEATED_TYPE_CHANGE.into(),
            }),
        );
        error.related = Some(related);
        return Err(error);
    }
    if output?.contains(&None) && !grammar.profile.has_constant_guards() {
        return Err("Current-action rule may finish without an object".into());
    }
    Ok(())
}
pub(crate) const REPEATED_TYPE_CHANGE: &str = "Cannot change type twice within a rule";

pub(crate) enum TypeChange<'a, T> {
    None,
    Action,
    Delegate(Option<std::ops::Range<usize>>),
    Transparent(&'a T),
    Compound {
        items: &'a [T],
        sequence: bool,
        repeats: bool,
    },
}

pub(crate) fn repeated_type_changes<'a, T>(
    body: &'a T,
    classify: impl Fn(&'a T) -> TypeChange<'a, T>,
) -> BTreeSet<(usize, usize)> {
    let mut errors = BTreeSet::new();
    if type_changes(body, &classify, false, &mut 10_000, &mut errors).is_none() {
        errors.clear();
    }
    errors
}

// A required delegate or an action changes the inferred type. A bare optional
// delegate contributes no type change. Compound paths retain changes from
// any arm, and repeated groups must also admit a second iteration.
fn type_changes<'a, T>(
    node: &'a T,
    classify: &impl Fn(&'a T) -> TypeChange<'a, T>,
    changed: bool,
    budget: &mut usize,
    errors: &mut BTreeSet<(usize, usize)>,
) -> Option<bool> {
    *budget = budget.checked_sub(1)?;
    match classify(node) {
        TypeChange::Transparent(value) => type_changes(value, classify, changed, budget, errors),
        TypeChange::Compound {
            items,
            sequence,
            repeats,
        } => {
            let mut output = changed;
            for item in items {
                let input = if sequence { output } else { changed };
                output |= type_changes(item, classify, input, budget, errors)?;
            }
            if !changed && output && repeats {
                for item in items {
                    type_changes(item, classify, true, budget, errors)?;
                }
            }
            Some(output)
        }
        TypeChange::Action => Some(true),
        TypeChange::Delegate(range) => {
            if changed && let Some(span) = range {
                errors.insert((span.start, span.end));
            }
            Some(true)
        }
        TypeChange::None => Some(changed),
    }
}

fn flow(
    expr: &Expr,
    input: &Flow,
    rule: &Rule,
    schema: &Schema,
    grammar: &Grammar,
    budget: &mut usize,
    replacements: &mut Vec<AnalysisError>,
) -> Result<Flow, AnalysisError> {
    let mut output = flow_once(expr, input, rule, schema, grammar, budget, replacements)?;
    if ['*', '+'].contains(&expr.cardinality) {
        loop {
            let mut next = output.clone();
            next.extend(flow_once(
                expr,
                &output,
                rule,
                schema,
                grammar,
                budget,
                replacements,
            )?);
            if next == output {
                break;
            }
            output = next;
        }
    }
    if ['?', '*'].contains(&expr.cardinality) {
        output.extend(input.iter().cloned());
    }
    Ok(output)
}
fn flow_once(
    expr: &Expr,
    input: &Flow,
    rule: &Rule,
    schema: &Schema,
    grammar: &Grammar,
    budget: &mut usize,
    replacements: &mut Vec<AnalysisError>,
) -> Result<Flow, AnalysisError> {
    if *budget == 0 {
        return Err("Grammar current-object analysis budget exceeded".into());
    }
    *budget -= 1;
    match &expr.kind {
        Kind::SyntacticPredicate(value) => {
            flow(value, input, rule, schema, grammar, budget, replacements)
        }
        Kind::Sequence(items) => {
            let mut current = input.clone();
            for item in items {
                current = flow(item, &current, rule, schema, grammar, budget, replacements)?;
            }
            Ok(current)
        }
        Kind::Alternative(items) => {
            let mut output = Flow::new();
            for item in items {
                output.extend(flow(
                    item,
                    input,
                    rule,
                    schema,
                    grammar,
                    budget,
                    replacements,
                )?);
            }
            Ok(output)
        }
        Kind::Call(name) => {
            if super::is_unassigned_scalar_call(name, grammar) {
                return Ok(input.clone());
            }
            let target = grammar
                .rules
                .get(name)
                .ok_or_else(|| format!("Unknown object rule {name}"))?;
            if target.fragment
                && matches!(
                    grammar.profile,
                    super::Profile::NativeV29
                        | super::Profile::NativeV30
                        | super::Profile::NativeV31
                        | super::Profile::NativeV32
                        | super::Profile::NativeV33
                        | super::Profile::NativeV34
                        | super::Profile::NativeV35
                        | super::Profile::NativeV36
                        | super::Profile::NativeV37
                        | super::Profile::NativeV38
                        | super::Profile::NativeV39
                        | super::Profile::NativeV40
                        | super::Profile::NativeV41
                        | super::Profile::NativeV42
                        | super::Profile::NativeV43
                        | super::Profile::NativeV44
                        | super::Profile::NativeV45
                        | super::Profile::NativeV46
                        | super::Profile::NativeV47
                        | super::Profile::NativeV48
                        | super::Profile::NativeV49
                        | super::Profile::NativeV50
                        | super::Profile::NativeV51
                        | super::Profile::NativeV52
                        | super::Profile::NativeV53
                        | super::Profile::NativeV54
                        | super::Profile::NativeV55
                        | super::Profile::NativeV56
                        | super::Profile::NativeV57
                        | super::Profile::NativeV58
                        | super::Profile::NativeV59
                        | super::Profile::NativeV60
                        | super::Profile::NativeV61
                        | super::Profile::NativeV62
                        | super::Profile::NativeV63
                        | super::Profile::NativeV64
                        | super::Profile::NativeV65
                        | super::Profile::NativeV66
                        | super::Profile::NativeV67
                        | super::Profile::NativeV68
                        | super::Profile::NativeV69
                        | super::Profile::NativeV70
                        | super::Profile::NativeV71
                        | super::Profile::NativeV72
                        | super::Profile::NativeV73
                        | super::Profile::NativeV74
                        | super::Profile::NativeV75
                        | super::Profile::NativeV76
                        | super::Profile::NativeV77
                        | super::Profile::NativeV78
                        | super::Profile::NativeV79
                        | super::Profile::NativeV80
                        | super::Profile::NativeV81
                        | super::Profile::NativeV82
                )
            {
                let mut checked = BTreeSet::new();
                let mut output = Flow::new();
                let generated = super::is_generated_unordered_rule(name);
                for owner in input {
                    let class = match owner {
                        Some(owner) => owner.class.as_str(),
                        None if grammar.profile == super::Profile::NativeV82 => {
                            if generated {
                                // The group itself does not create a current object.
                                // Only its members can establish one.
                                let effect =
                                    super::unordered::construction_effect(name, grammar, budget)?;
                                if effect.leaves_empty {
                                    output.insert(None);
                                }
                                if !effect.creates_object {
                                    continue;
                                }
                            }
                            // An authored object fragment always receives the
                            // caller's current object, even on an empty path.
                            implicit_construction_class(rule, schema, grammar.profile)?
                        }
                        None => return Err("Fragment call requires a current object".into()),
                    };
                    super::check_expr(expr, class, schema, grammar, false)?;
                    super::check_fragment_context(
                        expr,
                        class,
                        grammar,
                        schema,
                        &mut checked,
                        budget,
                    )?;
                    output.insert(Some(CurrentClass {
                        class: class.into(),
                        from_unordered_group: generated
                            && owner
                                .as_ref()
                                .is_none_or(|owner| owner.from_unordered_group),
                    }));
                }
                return Ok(output);
            }
            if target.fragment || target.datatype.is_some() {
                return Err("Current-object delegation requires an object rule".into());
            }
            check_replacement(
                input,
                expr,
                grammar.profile,
                "Unassigned object replacement after construction is unsupported",
                replacements,
            )?;
            if !schema.conforms(&target.class, &rule.class) {
                return Err("Current-object delegation return type mismatch".into());
            }
            Ok([Some(CurrentClass::established(&target.class))].into())
        }
        Kind::Capture {
            class,
            feature,
            many,
        } => {
            let target = schema.classes.get(class).ok_or("Unknown capture class")?;
            if grammar.profile != super::Profile::NativeV82
                && (target.abstract_type || target.interface_type)
            {
                return Err("Capture requires a concrete non-interface class".into());
            }
            if !schema.conforms(class, &rule.class) {
                return Err("Capture class does not conform to rule return type".into());
            }
            let field = super::writable_feature(schema, class, feature, *many, grammar)?;
            if !field.reference
                || !(field.containment
                    || field.derived
                        && matches!(
                            grammar.profile,
                            super::Profile::NativeV22
                                | super::Profile::NativeV23
                                | super::Profile::NativeV24
                                | super::Profile::NativeV25
                                | super::Profile::NativeV26
                                | super::Profile::NativeV27
                                | super::Profile::NativeV28
                                | super::Profile::NativeV29
                                | super::Profile::NativeV30
                                | super::Profile::NativeV31
                                | super::Profile::NativeV32
                                | super::Profile::NativeV33
                                | super::Profile::NativeV34
                                | super::Profile::NativeV35
                                | super::Profile::NativeV36
                                | super::Profile::NativeV37
                                | super::Profile::NativeV38
                                | super::Profile::NativeV39
                                | super::Profile::NativeV40
                                | super::Profile::NativeV41
                                | super::Profile::NativeV42
                                | super::Profile::NativeV43
                                | super::Profile::NativeV44
                                | super::Profile::NativeV45
                                | super::Profile::NativeV46
                                | super::Profile::NativeV47
                                | super::Profile::NativeV48
                                | super::Profile::NativeV49
                                | super::Profile::NativeV50
                                | super::Profile::NativeV51
                                | super::Profile::NativeV52
                                | super::Profile::NativeV53
                                | super::Profile::NativeV54
                                | super::Profile::NativeV55
                                | super::Profile::NativeV56
                                | super::Profile::NativeV57
                                | super::Profile::NativeV58
                                | super::Profile::NativeV59
                                | super::Profile::NativeV60
                                | super::Profile::NativeV61
                                | super::Profile::NativeV62
                                | super::Profile::NativeV63
                                | super::Profile::NativeV64
                                | super::Profile::NativeV65
                                | super::Profile::NativeV66
                                | super::Profile::NativeV67
                                | super::Profile::NativeV68
                                | super::Profile::NativeV69
                                | super::Profile::NativeV70
                                | super::Profile::NativeV71
                                | super::Profile::NativeV72
                                | super::Profile::NativeV73
                                | super::Profile::NativeV74
                                | super::Profile::NativeV75
                                | super::Profile::NativeV76
                                | super::Profile::NativeV77
                                | super::Profile::NativeV78
                                | super::Profile::NativeV79
                                | super::Profile::NativeV80
                                | super::Profile::NativeV81
                                | super::Profile::NativeV82
                        ))
            {
                return Err("Current capture requires a containment reference".into());
            }
            for owner in input {
                let owner = owner.as_ref().ok_or_else(|| {
                    let mut failure = AnalysisError::from("Capture requires a current object");
                    if grammar.profile == super::Profile::NativeV82 {
                        failure.range = expr.original_range.clone();
                    }
                    failure
                })?;
                if !schema.conforms(&owner.class, &field.target) {
                    return Err("Capture current-type/feature binding mismatch".into());
                }
            }
            Ok([Some(CurrentClass::established(class))].into())
        }
        Kind::Action(class)
            if matches!(
                grammar.profile,
                super::Profile::NativeV26
                    | super::Profile::NativeV27
                    | super::Profile::NativeV28
                    | super::Profile::NativeV29
                    | super::Profile::NativeV30
                    | super::Profile::NativeV31
                    | super::Profile::NativeV32
                    | super::Profile::NativeV33
                    | super::Profile::NativeV34
                    | super::Profile::NativeV35
                    | super::Profile::NativeV36
                    | super::Profile::NativeV37
                    | super::Profile::NativeV38
                    | super::Profile::NativeV39
                    | super::Profile::NativeV40
                    | super::Profile::NativeV41
                    | super::Profile::NativeV42
                    | super::Profile::NativeV43
                    | super::Profile::NativeV44
                    | super::Profile::NativeV45
                    | super::Profile::NativeV46
                    | super::Profile::NativeV47
                    | super::Profile::NativeV48
                    | super::Profile::NativeV49
                    | super::Profile::NativeV50
                    | super::Profile::NativeV51
                    | super::Profile::NativeV52
                    | super::Profile::NativeV53
                    | super::Profile::NativeV54
                    | super::Profile::NativeV55
                    | super::Profile::NativeV56
                    | super::Profile::NativeV57
                    | super::Profile::NativeV58
                    | super::Profile::NativeV59
                    | super::Profile::NativeV60
                    | super::Profile::NativeV61
                    | super::Profile::NativeV62
                    | super::Profile::NativeV63
                    | super::Profile::NativeV64
                    | super::Profile::NativeV65
                    | super::Profile::NativeV66
                    | super::Profile::NativeV67
                    | super::Profile::NativeV68
                    | super::Profile::NativeV69
                    | super::Profile::NativeV70
                    | super::Profile::NativeV71
                    | super::Profile::NativeV72
                    | super::Profile::NativeV73
                    | super::Profile::NativeV74
                    | super::Profile::NativeV75
                    | super::Profile::NativeV76
                    | super::Profile::NativeV77
                    | super::Profile::NativeV78
                    | super::Profile::NativeV79
                    | super::Profile::NativeV80
                    | super::Profile::NativeV81
                    | super::Profile::NativeV82
            ) =>
        {
            check_replacement(
                input,
                expr,
                grammar.profile,
                "Simple action replacement after construction is unsupported",
                replacements,
            )?;
            let target = schema.classes.get(class).ok_or("Unknown action class")?;
            if grammar.profile != super::Profile::NativeV82
                && (target.abstract_type || target.interface_type)
            {
                return Err("A simple action requires a concrete non-interface class".into());
            }
            if !schema.conforms(class, &rule.class) {
                return Err("Simple action does not conform to rule return type".into());
            }
            Ok([Some(CurrentClass::established(class))].into())
        }
        Kind::Action(_) => Err("Simple actions mixed with current captures are unsupported".into()),
        Kind::Assign { .. } | Kind::BooleanAssign { .. }
            if matches!(
                grammar.profile,
                super::Profile::NativeV28
                    | super::Profile::NativeV29
                    | super::Profile::NativeV30
                    | super::Profile::NativeV31
                    | super::Profile::NativeV32
                    | super::Profile::NativeV33
                    | super::Profile::NativeV34
                    | super::Profile::NativeV35
                    | super::Profile::NativeV36
                    | super::Profile::NativeV37
                    | super::Profile::NativeV38
                    | super::Profile::NativeV39
                    | super::Profile::NativeV40
                    | super::Profile::NativeV41
                    | super::Profile::NativeV42
                    | super::Profile::NativeV43
                    | super::Profile::NativeV44
                    | super::Profile::NativeV45
                    | super::Profile::NativeV46
                    | super::Profile::NativeV47
                    | super::Profile::NativeV48
                    | super::Profile::NativeV49
                    | super::Profile::NativeV50
                    | super::Profile::NativeV51
                    | super::Profile::NativeV52
                    | super::Profile::NativeV53
                    | super::Profile::NativeV54
                    | super::Profile::NativeV55
                    | super::Profile::NativeV56
                    | super::Profile::NativeV57
                    | super::Profile::NativeV58
                    | super::Profile::NativeV59
                    | super::Profile::NativeV60
                    | super::Profile::NativeV61
                    | super::Profile::NativeV62
                    | super::Profile::NativeV63
                    | super::Profile::NativeV64
                    | super::Profile::NativeV65
                    | super::Profile::NativeV66
                    | super::Profile::NativeV67
                    | super::Profile::NativeV68
                    | super::Profile::NativeV69
                    | super::Profile::NativeV70
                    | super::Profile::NativeV71
                    | super::Profile::NativeV72
                    | super::Profile::NativeV73
                    | super::Profile::NativeV74
                    | super::Profile::NativeV75
                    | super::Profile::NativeV76
                    | super::Profile::NativeV77
                    | super::Profile::NativeV78
                    | super::Profile::NativeV79
                    | super::Profile::NativeV80
                    | super::Profile::NativeV81
                    | super::Profile::NativeV82
            ) =>
        {
            let mut output = Flow::new();
            for owner in input {
                let class = match owner {
                    Some(owner) => owner.class.as_str(),
                    None => implicit_construction_class(rule, schema, grammar.profile)?,
                };
                super::check_expr(expr, class, schema, grammar, false)?;
                output.insert(Some(CurrentClass::established(class)));
            }
            Ok(output)
        }
        Kind::Literal(_) | Kind::UnitLiteral(_) => {
            super::check_expr(expr, "", schema, grammar, false)?;
            Ok(input.clone())
        }
        _ => {
            for owner in input {
                super::check_expr(
                    expr,
                    owner
                        .as_ref()
                        .map(|owner| owner.class.as_str())
                        .ok_or("Assignment requires a current object")?,
                    schema,
                    grammar,
                    false,
                )?;
            }
            Ok(input.clone())
        }
    }
}
