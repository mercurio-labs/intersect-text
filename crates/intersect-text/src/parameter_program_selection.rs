use super::*;

impl Builder {
    /// Satisfiable authored calls can select specializations for generation
    /// even when the caller is unused by the default entry.
    pub(super) fn select_specializations(&mut self, grammars: &[GrammarInference]) -> Result<()> {
        let candidates: BTreeSet<_> = self
            .inputs
            .iter()
            .enumerate()
            .flat_map(|(source, input)| {
                input
                    .syntax
                    .rules
                    .iter()
                    .enumerate()
                    .filter_map(move |(rule, declaration)| {
                        contains_guarded_group(&declaration.value.body).then_some((source, rule))
                    })
            })
            .collect();
        if candidates.is_empty()
            && !self.inputs.iter().any(|input| {
                input
                    .syntax
                    .rules
                    .iter()
                    .any(|rule| rule.value.parameters.is_some())
            })
        {
            return Ok(());
        }
        let mut context_work = grammar::GrammarAnalysisWorkBudget::default().units();
        let mut work = context_work;
        let mut checked = BTreeSet::new();
        let mut witnesses = BTreeMap::new();
        // A used grammar is generated with its own default entry as well.
        for (source, input) in self.inputs.iter().enumerate() {
            if let Some(rule) = input
                .syntax
                .rules
                .iter()
                .position(|rule| rule.value.kind == RuleKind::Parser)
                && candidates.contains(&(source, rule))
            {
                let parameters = input.syntax.rules[rule]
                    .value
                    .parameters
                    .as_deref()
                    .unwrap_or_default();
                let values = vec![false; parameters.len()];
                self.check_unordered_context((source, rule), &values, &mut context_work)?;
                checked.insert(((source, rule), values));
            }
        }
        for context in 0..self.inputs.len() {
            let mut callers: Vec<_> = self
                .declarations
                .values()
                .filter_map(|declarations| effective_declaration(declarations, context))
                .collect();
            let mut scanned = BTreeSet::new();
            while let Some(caller) = callers.pop() {
                if !scanned.insert(caller) {
                    continue;
                }
                let (source, ordinal) = caller;
                let input = &self.inputs[source];
                let declaration = &input.syntax.rules[ordinal];
                if !matches!(
                    declaration.value.kind,
                    RuleKind::Parser | RuleKind::Fragment
                ) {
                    continue;
                }
                let parameters = declaration.value.parameters.as_deref().unwrap_or_default();
                let indices = parameters
                    .iter()
                    .enumerate()
                    .map(|(index, name)| (name.value.as_str(), index))
                    .collect();
                let mut pending = vec![(&declaration.value.body, Vec::new())];
                while let Some((node, mut guards)) = pending.pop() {
                    let (name, arguments, span) = match &node.value {
                        ElementKind::Call { rule, arguments } => (
                            rule.value.as_str(),
                            arguments.as_deref(),
                            rule.start..rule.end,
                        ),
                        ElementKind::CrossReference { spelling: None, .. } => {
                            ("ID", None, node.start..node.end)
                        }
                        _ => {
                            if let ElementKind::Guard { condition, .. } = &node.value {
                                guards.push(condition.as_ref());
                            }
                            pending
                                .extend(node.children().rev().map(|child| (child, guards.clone())));
                            continue;
                        }
                    };
                    let Some(target) = self.selection_call_target(grammars, source, context, name)
                    else {
                        continue;
                    };
                    let check_group = candidates.contains(&target);
                    let retain_caller = name.contains("::") && !scanned.contains(&target);
                    let effective_formals = self.inputs[target.0].syntax.rules[target.1]
                        .value
                        .parameters
                        .as_deref()
                        .unwrap_or_default();
                    let formals = input
                        .parameters
                        .get(name)
                        .map_or(effective_formals, Vec::as_slice);
                    if formals.len() != effective_formals.len() {
                        // Rebinding changes the body, but only positions
                        // present in both declarations can transfer values.
                        let message = if arguments
                            .unwrap_or_default()
                            .iter()
                            .any(|argument| argument.value.parameter.is_none())
                        {
                            format!(
                                "Expected {} arguments but got {}",
                                effective_formals.len(),
                                formals.len()
                            )
                        } else {
                            let missing =
                                effective_formals.get(formals.len()..).unwrap_or_default();
                            match missing {
                                [parameter] => {
                                    format!("Missing argument for parameter {}", parameter.value)
                                }
                                _ => {
                                    let names = missing
                                        .iter()
                                        .map(|parameter| parameter.value.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    format!(
                                        "{} missing arguments for the following parameters: {names}",
                                        missing.len()
                                    )
                                }
                            }
                        };
                        return Err(Diagnostic::at_source(
                            &input.source.id,
                            span.start,
                            span.end,
                            message,
                        ));
                    }
                    let select_non_default = !formals.is_empty();
                    if !check_group && !retain_caller && !select_non_default {
                        continue;
                    }
                    if formals.is_empty()
                        && checked.contains(&(target, Vec::new()))
                        && !retain_caller
                    {
                        continue;
                    }
                    let constraints = guards.iter().map(|guard| (*guard, Some(true))).chain(
                        arguments
                            .unwrap_or_default()
                            .iter()
                            .map(|argument| (&argument.value.value, None)),
                    );
                    let mut retain_caller = retain_caller;
                    visit_feasible_parameters(
                        &input.source.id,
                        &indices,
                        constraints,
                        &mut work,
                        |partial| {
                            if retain_caller {
                                callers.push(target);
                                retain_caller = false;
                            }
                            if !check_group && !select_non_default {
                                return Ok(false);
                            }
                            let mut values = vec![false; parameters.len()];
                            for (value, partial) in values.iter_mut().zip(partial) {
                                *value = partial.unwrap_or(false);
                            }
                            let arguments = parameters::arguments(
                                &input.source.id,
                                parameters,
                                &values,
                                formals,
                                arguments,
                                node,
                                true,
                            )?;
                            if check_group && checked.insert((target, arguments.clone())) {
                                self.check_unordered_context(
                                    target,
                                    &arguments,
                                    &mut context_work,
                                )?;
                            }
                            if select_non_default && arguments.iter().any(|value| *value) {
                                let selected = (context, target, arguments);
                                let witness = (declaration.value.name.value.clone(), values);
                                if self.names.contains_key(&witness) {
                                    witnesses.insert(selected, None);
                                } else {
                                    witnesses.entry(selected).or_insert(Some(witness));
                                }
                            }
                            Ok(!formals.is_empty())
                        },
                    )?;
                }
            }
        }
        for (name, values) in witnesses.into_values().flatten() {
            // Materialize a viable caller so the ordinary source compiler
            // sees and validates the selected target through a real call.
            self.state(&name, values)?;
        }
        Ok(())
    }

    fn check_unordered_context(
        &self,
        (source, rule): (usize, usize),
        values: &[bool],
        work: &mut usize,
    ) -> Result<()> {
        let input = &self.inputs[source];
        let declaration = &input.syntax.rules[rule].value;
        let body = &declaration.body;
        *work = work
            .checked_sub(body.end.saturating_sub(body.start).max(1))
            .ok_or_else(|| {
                Diagnostic::at_source(
                    &input.source.id,
                    body.start,
                    body.end,
                    "Unordered specialization admission work budget exceeded",
                )
            })?;
        let parameters = declaration.parameters.as_deref().unwrap_or_default();
        let selected = |guard| parameters::condition(&input.source.id, parameters, values, guard);
        let mut pending = vec![body];
        while let Some(node) = pending.pop() {
            if let ElementKind::Guard { condition, .. } = &node.value
                && !selected(condition)?
            {
                continue;
            }
            if let ElementKind::Unordered(members) = &node.value {
                let mut all_disabled = true;
                for member in members {
                    match member_guard(member) {
                        Some(guard) if !selected(guard)? => {}
                        _ => {
                            all_disabled = false;
                            break;
                        }
                    }
                }
                if all_disabled {
                    return Err(Diagnostic::at_source(
                        &input.source.id,
                        node.start,
                        node.end,
                        "All members of the selected unordered group are disabled",
                    ));
                }
            }
            pending.extend(node.children().rev());
        }
        Ok(())
    }

    fn selection_call_target(
        &self,
        grammars: &[GrammarInference],
        source: usize,
        context: usize,
        call: &str,
    ) -> Option<(usize, usize)> {
        if let Some((_, name)) = call.rsplit_once("::") {
            let binding = grammars[source].scope.rules.get(call)?;
            self.declarations
                .get(name)?
                .iter()
                .copied()
                .find(|(index, _)| self.inputs[*index].source.id == binding.declaration.source)
        } else {
            effective_declaration(self.declarations.get(call)?, context)
        }
    }
}

fn effective_declaration(
    declarations: &[(usize, usize)],
    context: usize,
) -> Option<(usize, usize)> {
    let index = declarations
        .partition_point(|(source, _)| *source <= context)
        .checked_sub(1)?;
    declarations.get(index).copied()
}

fn contains_guarded_group(body: &Element) -> bool {
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if let ElementKind::Unordered(members) = &node.value
            && members.iter().all(|member| member_guard(member).is_some())
        {
            return true;
        }
        pending.extend(node.children());
    }
    false
}

fn member_guard(mut member: &Element) -> Option<&Element> {
    loop {
        member = match &member.value {
            ElementKind::Guard { condition, .. } => return Some(condition),
            ElementKind::Group(inner)
            | ElementKind::Cardinality { element: inner, .. }
            | ElementKind::Predicate { element: inner, .. } => inner,
            _ => return None,
        };
    }
}
