//! Handwritten declaration-position binding and boolean environments. Both
//! structural inference and executable specialization consume these checks.
use super::*;

fn at<T>(source: &SourceId, node: &Located<T>, message: impl Into<String>) -> Diagnostic {
    Diagnostic::from_span(
        SourceSpan {
            source: source.clone(),
            start: node.start,
            end: node.end,
        },
        message,
    )
}

pub(super) fn condition(
    source: &SourceId,
    parameters: &[Located<String>],
    values: &[bool],
    node: &Element,
) -> Result<bool> {
    partial_condition(source, node, &mut |reference, name| {
        let index = parameters
            .iter()
            .position(|parameter| parameter.value == name)
            .ok_or_else(|| at(source, reference, format!("Unknown rule parameter {name}")))?;
        values
            .get(index)
            .copied()
            .map(Some)
            .ok_or_else(|| at(source, reference, "Missing boolean parameter environment"))
    })?
    .ok_or_else(|| at(source, node, "Missing boolean parameter environment"))
}

/// With a partial environment, `None` means the condition still depends on a
/// parameter whose value has not been selected.
pub(super) fn partial_condition(
    source: &SourceId,
    node: &Element,
    parameter: &mut impl FnMut(&Element, &str) -> Result<Option<bool>>,
) -> Result<Option<bool>> {
    match &node.value {
        ElementKind::ConditionLiteral(value) => Ok(Some(*value)),
        ElementKind::Parameter(name) => parameter(node, name),
        ElementKind::ConditionNot(value) => {
            Ok(partial_condition(source, value, parameter)?.map(|value| !value))
        }
        ElementKind::Group(value) => partial_condition(source, value, parameter),
        ElementKind::ConditionAnd(items) | ElementKind::ConditionOr(items) => {
            let identity = matches!(node.value, ElementKind::ConditionAnd(_));
            let mut result = Some(identity);
            for item in items {
                let next = partial_condition(source, item, parameter)?;
                if result == Some(!identity) || next == Some(!identity) {
                    result = Some(!identity);
                } else if next.is_none() {
                    result = None;
                }
            }
            Ok(result)
        }
        _ => Err(at(source, node, "Expected a boolean parameter condition")),
    }
}

fn argument_index(
    target: &[Located<String>],
    position: usize,
    argument: &syntax::Argument,
) -> Option<usize> {
    match &argument.parameter {
        Some(name) => target
            .iter()
            .position(|parameter| parameter.value == name.value),
        None => Some(position),
    }
}

pub(super) fn arguments(
    source: &SourceId,
    parameters: &[Located<String>],
    values: &[bool],
    target: &[Located<String>],
    supplied: Option<&[Located<syntax::Argument>]>,
    call: &Element,
    precise_named_spans: bool,
) -> Result<Vec<bool>> {
    if target.is_empty() {
        return if supplied.is_some() {
            Err(at(source, call, "Called rule has no parameters"))
        } else {
            Ok(vec![])
        };
    }
    let supplied = supplied.unwrap_or_default();
    let mut selected = BTreeSet::new();
    let mut result = vec![false; target.len()];
    let mixed = supplied.iter().any(|a| a.value.parameter.is_some())
        && supplied.iter().any(|a| a.value.parameter.is_none());
    let named_error = |name: Option<&Located<String>>, message: String| match name {
        Some(name) if precise_named_spans => at(source, name, message),
        _ => at(source, call, message),
    };
    let mut out_of_order = None;
    for (position, argument) in supplied.iter().enumerate() {
        let index = argument_index(target, position, &argument.value).ok_or_else(|| {
            let name = argument.value.parameter.as_ref();
            named_error(
                name,
                format!(
                    "Unknown called-rule parameter {}",
                    name.map_or("", |name| name.value.as_str())
                ),
            )
        })?;
        if index >= target.len() {
            return Err(at(
                source,
                call,
                format!(
                    "Expected {} rule arguments, got {}",
                    target.len(),
                    supplied.len()
                ),
            ));
        }
        if !selected.insert(index) {
            return Err(named_error(
                argument.value.parameter.as_ref(),
                format!("Duplicate value for parameter {}", target[index].value),
            ));
        }
        if mixed
            && index != position
            && let Some(name) = &argument.value.parameter
        {
            out_of_order.get_or_insert(name);
        }
        result[index] = condition(source, parameters, values, &argument.value.value)?;
    }
    if selected.len() != target.len() {
        return Err(at(
            source,
            call,
            format!(
                "Expected {} rule arguments, got {}",
                target.len(),
                selected.len()
            ),
        ));
    }
    if let Some(name) = out_of_order {
        return Err(named_error(
            Some(name),
            "Out of sequence named rule argument".into(),
        ));
    }
    Ok(result)
}

fn parser_target(target: Option<&RuleBinding>) -> Option<&RuleBinding> {
    target.filter(|binding| matches!(binding.kind, RuleKind::Parser | RuleKind::Fragment))
}

/// Link each argument to its formal parameter, then link its value expression.
pub(super) fn collect_argument_diagnostics(
    engine: &Engine<'_>,
    rule: &Located<String>,
    caller: &[Located<String>],
    target: Option<&RuleBinding>,
    supplied: &[Located<syntax::Argument>],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let parser = parser_target(target);
    let rule_name = rule
        .value
        .rsplit("::")
        .next()
        .unwrap_or(&rule.value)
        .trim_start_matches('^');
    for (position, argument) in supplied.iter().enumerate() {
        if let Some(name) = &argument.value.parameter {
            if !parser.is_some_and(|binding| {
                binding
                    .parameters
                    .iter()
                    .any(|parameter| parameter.value == name.value)
            }) {
                diagnostics.push(engine.at(
                    name,
                    format!("Couldn't resolve reference to Parameter '{}'.", name.value),
                ));
            }
        } else {
            let message = match parser.map(|binding| binding.parameters.len()) {
                None => Some("Arguments can only be used with parser rules.".into()),
                Some(0) => Some(format!("Rule {rule_name} has no arguments.")),
                Some(count) if position >= count => Some(format!(
                    "Invalid number of arguments for rule {rule_name}, expecting {count} but was {}",
                    position + 1
                )),
                Some(_) => None,
            };
            if let Some(message) = message {
                diagnostics.push(engine.at(argument, message));
                continue;
            }
        }
        // Walk every reference without evaluating the boolean expression.
        let _ = partial_condition(
            engine.current_source(),
            &argument.value.value,
            &mut |reference, name| {
                if !caller.iter().any(|parameter| parameter.value == name) {
                    diagnostics.push(engine.at(
                        reference,
                        format!("Couldn't resolve reference to Parameter '{name}'."),
                    ));
                }
                Ok(None)
            },
        );
    }
}

pub(super) fn argument_validation_diagnostics(
    engine: &Engine<'_>,
    rule: &Located<String>,
    target: &[Located<String>],
    supplied: &[Located<syntax::Argument>],
) -> Vec<Diagnostic> {
    let mut selected = BTreeSet::new();
    let mut duplicates = Vec::new();
    let mut misordered = Vec::new();
    let mut unresolved = false;
    let mut positional = false;
    for (position, argument) in supplied.iter().enumerate() {
        positional |= argument.value.parameter.is_none();
        let Some(index) =
            argument_index(target, position, &argument.value).filter(|&index| index < target.len())
        else {
            unresolved = true;
            continue;
        };
        if !selected.insert(index) {
            let message = format!("Duplicate value for parameter {}", target[index].value);
            duplicates.push(match &argument.value.parameter {
                Some(name) => engine.at(name, message),
                None => engine.at(argument, message),
            });
        }
        if index != position
            && let (Some(name), Some(expected)) = (&argument.value.parameter, target.get(position))
        {
            misordered.push(engine.at(
                name,
                format!(
                    "Out of sequence named argument. Expected value for {}",
                    expected.value
                ),
            ));
        }
    }
    if unresolved || !duplicates.is_empty() {
        return duplicates;
    }
    if selected.len() != target.len() {
        let message = if positional {
            format!(
                "Expected {} arguments but got {}",
                target.len(),
                selected.len()
            )
        } else {
            let missing: Vec<_> = target
                .iter()
                .enumerate()
                .filter(|(position, _)| !selected.contains(position))
                .map(|(_, parameter)| parameter.value.as_str())
                .collect();
            match missing.as_slice() {
                [only] => format!("Missing argument for parameter {only}"),
                _ => format!(
                    "{} missing arguments for the following parameters: {}",
                    missing.len(),
                    missing.join(", ")
                ),
            }
        };
        return vec![engine.at(rule, message)];
    }
    if positional { misordered } else { Vec::new() }
}

fn walk(
    engine: &Engine<'_>,
    parameters: &[Located<String>],
    values: &[bool],
    element: &Element,
) -> Result<()> {
    match &element.value {
        ElementKind::Call {
            rule,
            arguments: supplied,
        } => {
            if let Some(target) = engine.binding(&rule.value) {
                if engine.explicit_parser_calls
                    && let Some(supplied) = supplied.as_deref()
                {
                    let mut diagnostics = Vec::new();
                    collect_argument_diagnostics(
                        engine,
                        rule,
                        parameters,
                        Some(&target),
                        supplied,
                        &mut diagnostics,
                    );
                    if let Some(diagnostic) = diagnostics.into_iter().next() {
                        return Err(diagnostic);
                    }
                }
                let resolved = arguments(
                    engine.current_source(),
                    parameters,
                    values,
                    &target.parameters,
                    supplied.as_deref(),
                    element,
                    engine.explicit_parser_calls,
                );
                if let Err(primary) = resolved {
                    if engine.explicit_parser_calls {
                        let supplied = supplied.as_deref().unwrap_or_default();
                        return Err(argument_validation_diagnostics(
                            engine,
                            rule,
                            &target.parameters,
                            supplied,
                        )
                        .into_iter()
                        .next()
                        .unwrap_or(primary));
                    }
                    return Err(primary);
                }
            } else if engine.explicit_parser_calls {
                return Err(engine.at(rule, format!("Unknown value rule {}", rule.value)));
            } else if supplied.is_some() {
                return Err(engine.at(element, "Missing called-rule parameter declaration"));
            }
        }
        ElementKind::Guard {
            condition: expression,
            elements,
        } => {
            condition(engine.current_source(), parameters, values, expression)?;
            for element in elements {
                walk(engine, parameters, values, element)?;
            }
        }
        ElementKind::Sequence(items)
        | ElementKind::Alternatives(items)
        | ElementKind::Unordered(items) => {
            for item in items {
                walk(engine, parameters, values, item)?;
            }
        }
        ElementKind::Group(item)
        | ElementKind::Cardinality { element: item, .. }
        | ElementKind::Predicate { element: item, .. }
        | ElementKind::Assignment { value: item, .. }
        | ElementKind::Negated(item)
        | ElementKind::Until(item) => walk(engine, parameters, values, item)?,
        ElementKind::CrossReference {
            spelling: Some(item),
            ..
        } => walk(engine, parameters, values, item)?,
        ElementKind::Range { left, right } => {
            walk(engine, parameters, values, left)?;
            walk(engine, parameters, values, right)?;
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn check_rule(engine: &Engine<'_>, rule: &Located<syntax::Rule>) -> Result<()> {
    let parameters = rule.value.parameters.as_deref().unwrap_or_default();
    if !engine.explicit_parser_calls {
        check_override(engine, rule)?;
    }
    walk(
        engine,
        parameters,
        &vec![false; parameters.len()],
        &rule.value.body,
    )
}

pub(super) fn check_override(engine: &Engine<'_>, rule: &Located<syntax::Rule>) -> Result<()> {
    let parameters = rule.value.parameters.as_deref().unwrap_or_default();
    if let Some(prior) = engine
        .inherited
        .and_then(|p| p.effective_rules().get(&rule.value.name.value))
        && !parameters
            .iter()
            .map(|p| &p.value)
            .eq(prior.parameters.iter().map(|p| &p.value))
    {
        return Err(engine.at(
            rule,
            "Parameter list is incompatible with the inherited rule",
        ));
    }
    Ok(())
}

// Pinned Xtext validates authored construction order before parameter guards are
// flattened. Executable object flow stays in the shared grammar and interpreter.
#[derive(Clone, Copy, Default)]
struct AuthoredCurrent {
    // Unassigned actions and calls see construction outside unordered members.
    possibly_created: bool,
    // A capture needs a current object along every path, including unordered ones.
    definitely_present: bool,
}
impl AuthoredCurrent {
    const PRESENT: Self = Self {
        possibly_created: true,
        definitely_present: true,
    };

    fn either(self, other: Self) -> Self {
        Self {
            possibly_created: self.possibly_created || other.possibly_created,
            definitely_present: self.definitely_present && other.definitely_present,
        }
    }
}

pub(super) fn check_authored_actions(
    engine: &Engine<'_>,
    rule: &Located<syntax::Rule>,
) -> Result<()> {
    fn current(
        engine: &Engine<'_>,
        caller: &syntax::Rule,
        node: &Element,
        input: AuthoredCurrent,
        repeated: bool,
    ) -> Result<AuthoredCurrent> {
        match &node.value {
            ElementKind::Sequence(items)
            | ElementKind::Guard {
                elements: items, ..
            } => {
                let mut output = input;
                for item in items {
                    output = current(engine, caller, item, output, repeated)?;
                }
                Ok(output)
            }
            ElementKind::Alternatives(items) => {
                let mut branches = items.iter();
                let Some(first) = branches.next() else {
                    return Ok(input);
                };
                let mut output = current(engine, caller, first, input, repeated)?;
                for item in branches {
                    output = output.either(current(engine, caller, item, input, repeated)?);
                }
                Ok(output)
            }
            ElementKind::Unordered(items) => {
                let mut output = input;
                for item in items {
                    output.definitely_present |=
                        current(engine, caller, item, input, repeated)?.definitely_present;
                }
                Ok(output)
            }
            ElementKind::Group(item) | ElementKind::Predicate { element: item, .. } => {
                current(engine, caller, item, input, repeated)
            }
            ElementKind::Cardinality { element, operator } => {
                let output = current(
                    engine,
                    caller,
                    element,
                    input,
                    repeated || matches!(operator, '*' | '+'),
                )?;
                Ok(if matches!(operator, '?' | '*') {
                    input.either(output)
                } else {
                    output
                })
            }
            ElementKind::Assignment { .. } => Ok(AuthoredCurrent::PRESENT),
            ElementKind::Action { feature, .. } => {
                if feature.is_some() && engine.explicit_parser_calls {
                    if caller.kind == RuleKind::Fragment {
                        return Err(engine.at(node, "Actions are not allowed in parser fragments"));
                    }
                    if !input.definitely_present {
                        return Err(engine.at(node, "Capture requires a current object"));
                    }
                }
                if feature.is_none() && (input.possibly_created || repeated) {
                    return Err(engine.at(node, "An unassigned action is not allowed when current was already created or the action is repeated"));
                }
                Ok(AuthoredCurrent::PRESENT)
            }
            ElementKind::Call { rule, .. } => {
                let binding = engine.binding(&rule.value).or_else(|| {
                    if engine.explicit_parser_calls && rule.value == "super" {
                        engine
                            .inherited?
                            .effective_rules()
                            .get(&caller.name.value)
                            .cloned()
                    } else {
                        None
                    }
                });
                let Some(binding) = binding else {
                    return Ok(input);
                };
                let object = binding.wildcard
                    || binding
                        .target
                        .as_ref()
                        .is_some_and(|target| engine.class(target));
                if engine.explicit_parser_calls
                    && object
                    && binding.kind == RuleKind::Parser
                    && (input.possibly_created || repeated)
                {
                    return Err(engine.at(
                        node,
                        "An unassigned rule call is not allowed when current was already created or the call is repeated",
                    ));
                }
                Ok(match (object, binding.kind) {
                    (true, RuleKind::Parser) => AuthoredCurrent::PRESENT,
                    (true, RuleKind::Fragment) => AuthoredCurrent {
                        possibly_created: true,
                        ..input
                    },
                    _ => input,
                })
            }
            _ => Ok(input),
        }
    }
    if matches!(rule.value.kind, RuleKind::Parser | RuleKind::Fragment)
        && (rule.value.wildcard || engine.class(&engine.rule_type(&rule.value.name)?))
    {
        current(
            engine,
            &rule.value,
            &rule.value.body,
            AuthoredCurrent {
                possibly_created: rule.value.kind == RuleKind::Fragment,
                ..Default::default()
            },
            false,
        )?;
    }
    Ok(())
}
