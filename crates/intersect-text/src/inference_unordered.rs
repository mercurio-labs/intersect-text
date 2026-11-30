use super::*;

#[derive(Clone, Copy)]
enum CalledRule {
    Local(usize),
    InheritedUnordered,
    Other,
}

impl Engine<'_> {
    /// Validate authored unordered groups before evaluating parameter guards.
    /// Propagate predicate reachability over the reverse call graph, including
    /// recursive rules. Ancestors retain their own binding context.
    pub(super) fn check_unordered_usage(
        &self,
    ) -> std::result::Result<BTreeSet<String>, grammar::SourceAdmissionFailure> {
        let rules = &self.syntax.rules;
        let local: BTreeMap<_, _> = rules
            .iter()
            .enumerate()
            .map(|(index, rule)| (rule.value.name.value.as_str(), index))
            .collect();
        let mut targets = BTreeMap::new();
        let mut callers = vec![Vec::new(); rules.len()];
        let mut contains_group = vec![false; rules.len()];
        let mut predicates = Vec::new();
        let mut member_errors = Vec::new();
        let mut pending = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            pending.push((&rule.value.body, None, false, false));
            while let Some((element, start, unordered, assigned)) = pending.pop() {
                let unordered = unordered || matches!(element.value, ElementKind::Unordered(_));
                let assigned = assigned || matches!(element.value, ElementKind::Assignment { .. });
                let start = match &element.value {
                    ElementKind::Predicate {
                        first_token: false, ..
                    } => start.or(Some(element.start)),
                    ElementKind::Unordered(_) => {
                        contains_group[index] = true;
                        if let Some(start) = start {
                            predicates.push((start, None));
                        }
                        start
                    }
                    ElementKind::Call { rule, .. } => {
                        let name = rule.value.as_str();
                        if unordered
                            && !assigned
                            && self.rule_kind(name) == Some(RuleKind::Parser)
                            && self.rule_type(rule).is_ok_and(|ty| self.class(&ty))
                        {
                            member_errors.push(self.at(
                                element,
                                "Unassigned rule calls may not be used in unordered groups.",
                            ));
                        }
                        let target = targets.entry(name).or_insert_with(|| {
                            let (qualifier, local_name) =
                                name.rsplit_once("::").unwrap_or(("", name));
                            if (qualifier.is_empty()
                                || grammar::qualified_grammar_matches(
                                    qualifier,
                                    &self.syntax.name.value,
                                ))
                                && let Some(&id) = local.get(local_name)
                            {
                                return CalledRule::Local(id);
                            }
                            if let Some(binding) = self.binding(name)
                                && self.inherited.is_some_and(|parent| {
                                    parent.grammars().iter().any(|ancestor| {
                                        ancestor.source == binding.declaration.source
                                            && ancestor.unordered_rules.contains(local_name)
                                    })
                                })
                            {
                                return CalledRule::InheritedUnordered;
                            }
                            CalledRule::Other
                        });
                        match *target {
                            CalledRule::Local(callee) => {
                                callers[callee].push(index);
                                if let Some(start) = start {
                                    predicates.push((start, Some(callee)));
                                }
                            }
                            CalledRule::InheritedUnordered => {
                                contains_group[index] = true;
                                if let Some(start) = start {
                                    predicates.push((start, None));
                                }
                            }
                            CalledRule::Other => {}
                        }
                        start
                    }
                    ElementKind::Action { .. } if unordered => {
                        member_errors
                            .push(self.at(element, "Actions may not be used in unordered groups."));
                        start
                    }
                    _ => start,
                };
                pending.extend(
                    element
                        .children()
                        .rev()
                        .map(|child| (child, start, unordered, assigned)),
                );
            }
        }
        let mut affected: Vec<_> = contains_group
            .iter()
            .enumerate()
            .filter_map(|(index, contains)| contains.then_some(index))
            .collect();
        while let Some(callee) = affected.pop() {
            for &caller in &callers[callee] {
                if !contains_group[caller] {
                    contains_group[caller] = true;
                    affected.push(caller);
                }
            }
        }
        if let Some(start) = predicates
            .into_iter()
            .filter_map(|(start, target)| {
                target
                    .is_none_or(|rule| contains_group[rule])
                    .then_some(start)
            })
            .min()
        {
            return Err(Diagnostic::at_source(
                &self.source.id,
                start,
                start + 2,
                "Unordered groups cannot occur within syntax predicates",
            )
            .into());
        }
        let mut member_errors = member_errors.into_iter();
        if let Some(first) = member_errors.next() {
            return Err(grammar::SourceAdmissionFailure::with_related(
                first,
                member_errors.collect(),
            ));
        }
        Ok(rules
            .iter()
            .zip(contains_group)
            .filter(|(_, contains)| *contains)
            .map(|(rule, _)| rule.value.name.value.clone())
            .collect())
    }
}
