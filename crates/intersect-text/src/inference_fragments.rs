//! Handwritten source-bound fragment inference. Execution stays in the shared
//! grammar compiler and interpreter; this module owns metamodel correspondence.
use super::*;

/// Interpret contextual `super` in the inference tree without rewriting the
/// retained source. Qualified names keep the original source spans.
pub(super) fn normalize_qualified_calls(
    syntax: &mut Syntax,
    inherited_super: bool,
) -> BTreeSet<String> {
    let ordinary_super =
        inherited_super || syntax.rules.iter().any(|r| r.value.name.value == "super");
    let mut qualified = BTreeSet::new();
    for declaration in &mut syntax.rules {
        let current = &declaration.value.name.value;
        let mut pending = vec![&mut declaration.value.body];
        while let Some(element) = pending.pop() {
            match &mut element.value {
                ElementKind::Call { rule, .. } => {
                    if rule.value == "super" && !ordinary_super {
                        rule.value = format!("super::{current}");
                    }
                    if rule.value.contains("::") {
                        qualified.insert(rule.value.clone());
                    }
                }
                ElementKind::Sequence(items)
                | ElementKind::Alternatives(items)
                | ElementKind::Unordered(items)
                | ElementKind::Guard {
                    elements: items, ..
                } => pending.extend(items),
                ElementKind::Group(item)
                | ElementKind::Cardinality { element: item, .. }
                | ElementKind::Predicate { element: item, .. }
                | ElementKind::Assignment { value: item, .. }
                | ElementKind::CrossReference {
                    spelling: Some(item),
                    ..
                }
                | ElementKind::Negated(item)
                | ElementKind::Until(item) => pending.push(item),
                _ => {}
            }
        }
    }
    qualified
}

pub(super) fn check_actions(engine: &Engine<'_>, element: &Element) -> Result<()> {
    match &element.value {
        ElementKind::Action { .. } => {
            return Err(engine.at(element, "Actions are not allowed in parser fragments"));
        }
        ElementKind::Unordered(items) if engine.unordered_groups => {
            for item in items {
                check_actions(engine, item)?;
            }
        }
        ElementKind::Sequence(items)
        | ElementKind::Alternatives(items)
        | ElementKind::Guard {
            elements: items, ..
        } => {
            for item in items {
                check_actions(engine, item)?;
            }
        }
        ElementKind::Group(item)
        | ElementKind::Cardinality { element: item, .. }
        | ElementKind::Predicate { element: item, .. }
        | ElementKind::Assignment { value: item, .. } => check_actions(engine, item)?,
        _ => {}
    }
    Ok(())
}

impl Engine<'_> {
    pub(super) fn current_source(&self) -> &SourceId {
        self.fragment_scope
            .as_ref()
            .map_or(&self.source.id, |scope| &scope.source)
    }
    pub(super) fn current_aliases(&self) -> &BTreeMap<String, Vec<String>> {
        self.fragment_scope
            .as_ref()
            .map_or(&self.aliases, |scope| &scope.aliases)
    }
    pub(super) fn binding(&self, name: &str) -> Option<RuleBinding> {
        if let Some(scope) = &self.fragment_scope {
            return scope.rules.get(name).cloned();
        }
        if let Some(local) = name.strip_prefix("super::") {
            return self
                .inherited
                .and_then(|p| p.effective_rules().get(local))
                .cloned();
        }
        if self.explicit_parser_calls
            && let Some((qualifier, local)) = name.rsplit_once("::")
        {
            if grammar::qualified_grammar_matches(qualifier, &self.syntax.name.value)
                && let Some(binding) = self.local_binding(local)
            {
                return Some(binding);
            }
            return self
                .inherited?
                .grammars()
                .iter()
                .rev()
                .find_map(|ancestor| {
                    if grammar::qualified_grammar_matches(qualifier, &ancestor.name) {
                        ancestor.rules.get(local).cloned()
                    } else {
                        None
                    }
                });
        }
        self.local_binding(name).or_else(|| {
            self.inherited
                .and_then(|p| p.effective_rules().get(name))
                .cloned()
        })
    }
    fn local_binding(&self, name: &str) -> Option<RuleBinding> {
        self.syntax
            .rules
            .iter()
            .find(|r| r.value.name.value == name)
            .map(|r| RuleBinding {
                parameters: r.value.parameters.clone().unwrap_or_default(),
                grammar: self.syntax.name.value.clone(),
                declaration: self.span(r),
                kind: r.value.kind,
                target: self.rules.get(name).cloned(),
                wildcard: r.value.wildcard,
                implicit: r.value.return_type.is_none(),
            })
    }
    fn scope_rules(&self) -> BTreeMap<String, RuleBinding> {
        let mut rules = self
            .inherited
            .map(|p| p.effective_rules().clone())
            .unwrap_or_default();
        if let Some(parent) = self.inherited {
            for (name, binding) in parent.effective_rules() {
                rules.insert(format!("super::{name}"), binding.clone());
            }
        }
        for rule in &self.syntax.rules {
            if let Some(binding) = self.binding(&rule.value.name.value) {
                rules.insert(rule.value.name.value.clone(), binding);
            }
        }
        for name in &self.qualified_calls {
            if !rules.contains_key(name)
                && let Some(binding) = self.binding(name)
            {
                rules.insert(name.clone(), binding);
            }
        }
        rules
    }
    pub(super) fn local_scope(&self) -> InferenceScope {
        InferenceScope {
            referenced_ecore: self.referenced_ecore(),
            explicit_parser_calls: self.explicit_parser_calls,
            source: self.source.id.clone(),
            aliases: self.aliases.clone(),
            rules: self.scope_rules(),
            fragments: self
                .syntax
                .rules
                .iter()
                .filter(|r| r.value.kind == RuleKind::Fragment)
                .map(|r| (r.value.name.value.clone(), r.value.body.clone()))
                .collect(),
        }
    }
    pub(super) fn check_rule_override(
        &self,
        rule: &Located<syntax::Rule>,
        id: &TypeId,
        inherited: Option<&RuleBinding>,
    ) -> Result<()> {
        let r = &rule.value;
        // A typed parser fragment replacing a terminal has a return-type
        // conflict before parser fragment category can be considered.
        let fragment_terminal_conflict = self.explicit_parser_calls
            && r.kind == RuleKind::Fragment
            && inherited.is_some_and(|rule| {
                matches!(rule.kind, RuleKind::Terminal | RuleKind::TerminalFragment)
                    && rule.target.as_ref().is_some_and(|prior| prior != id)
            });
        if !fragment_terminal_conflict {
            self.check_fragment_override(rule, Some(id))?;
        }
        if let Some(inherited) = inherited
            && let Some(prior) = inherited.target.as_ref()
        {
            let inherited_terminal = matches!(
                inherited.kind,
                RuleKind::Terminal | RuleKind::TerminalFragment
            );
            if id != prior && !(self.class(id) && self.class(prior)) {
                let message = if !self.explicit_parser_calls {
                    "Override changes the inherited datatype/category"
                } else if inherited.kind == RuleKind::Enum {
                    "Cannot inherit from enum rule and return another type."
                } else if inherited_terminal
                    && matches!(
                        r.kind,
                        RuleKind::Enum | RuleKind::Terminal | RuleKind::TerminalFragment
                    )
                {
                    "Cannot inherit from terminal rule and return another type."
                } else {
                    "Cannot inherit from datatype rule and return another type."
                };
                return Err(if r.kind == RuleKind::Enum {
                    self.at(&r.name, message)
                } else if let Some(ty) = &r.return_type {
                    self.at(ty, message)
                } else if self.explicit_parser_calls {
                    self.at(&r.name, message)
                } else {
                    self.at(rule, message)
                });
            } else if id == prior
                && (inherited.kind == RuleKind::Terminal
                    || self.explicit_parser_calls && inherited_terminal)
                && matches!(r.kind, RuleKind::Parser | RuleKind::Enum)
            {
                let message = match (self.explicit_parser_calls, r.kind) {
                    (true, RuleKind::Enum) => "A enum  rule cannot override a terminal rule.",
                    (true, _) => "A datatype  rule cannot override a terminal rule.",
                    (false, _) => "Only terminal rules can override an inherited terminal rule",
                };
                return Err(self.at(&r.name, message));
            }
        }
        Ok(())
    }
    pub(super) fn check_fragment_override(
        &self,
        rule: &Located<syntax::Rule>,
        target: Option<&TypeId>,
    ) -> Result<()> {
        let Some(prior) = self
            .inherited
            .and_then(|p| p.effective_rules().get(&rule.value.name.value))
        else {
            return Ok(());
        };
        if rule.value.kind == RuleKind::TerminalFragment && prior.kind == RuleKind::Terminal {
            return Err(self.at(
                &rule.value.name,
                format!(
                    "Terminal fragment cannot inherit from terminal rule '{}'",
                    rule.value.name.value
                ),
            ));
        }
        let fragment = rule.value.kind == RuleKind::Fragment;
        if fragment != (prior.kind == RuleKind::Fragment) {
            if self.explicit_parser_calls {
                let message = if fragment {
                    "A fragment rule cannot override a production rule."
                } else {
                    "Only fragment rule can override other fragment rules."
                };
                return Err(self.at(&rule.value.name, message));
            }
            return Err(self.at(rule, "Overrides must preserve parser fragment category"));
        }
        if fragment
            && (rule.value.wildcard != prior.wildcard
                || (!rule.value.wildcard && target != prior.target.as_ref()))
        {
            if self.explicit_parser_calls {
                let name = &rule.value.name;
                return Err(if rule.value.wildcard {
                    self.at(
                        name,
                        "A wildcard fragment rule cannot override a typed fragment rule.",
                    )
                } else if prior.wildcard {
                    self.at(
                        name,
                        "Only wildcard fragment rules can override other wildcard fragments.",
                    )
                } else {
                    self.at(
                        rule.value.return_type.as_ref().unwrap_or(name),
                        "Overriding fragment rules cannot redeclare their type.",
                    )
                });
            }
            return Err(self.at(
                rule,
                "Fragment overrides must preserve wildcard and exact return identity",
            ));
        }
        Ok(())
    }
    fn fragment_body(
        &self,
        binding: &RuleBinding,
        name: &Located<String>,
    ) -> Result<(InferenceScope, Element)> {
        let scope = if binding.declaration.source == self.source.id {
            self.local_scope()
        } else {
            self.inherited
                .and_then(|p| {
                    p.grammars()
                        .iter()
                        .find(|g| g.source == binding.declaration.source)
                })
                .map(|g| g.scope.clone())
                .ok_or_else(|| self.at(name, "Missing exact fragment source context"))?
        };
        let local = name
            .value
            .rsplit_once("::")
            .map_or(name.value.as_str(), |(_, local)| local);
        let body = scope
            .fragments
            .get(local)
            .cloned()
            .ok_or_else(|| self.at(name, "Missing declared fragment body"))?;
        Ok((scope, body))
    }
    pub(super) fn fragment_hierarchy(
        &mut self,
        name: &Located<String>,
        binding: &RuleBinding,
        current: BTreeSet<TypeId>,
        root: &TypeId,
    ) -> Result<BTreeSet<TypeId>> {
        // Wildcard calls inline features, but pinned inference does not derive
        // caller supertypes through their bodies. Preserve that boundary exactly.
        if binding.wildcard {
            return Ok(current);
        }
        let target = binding
            .target
            .as_ref()
            .ok_or_else(|| self.at(name, "Typed fragment has no return identity"))?;
        if !self.class(target) {
            return Ok(current);
        }
        let (scope, body) = self.fragment_body(binding, name)?;
        self.add_parent(root, target, name)?;
        let key = (scope.source.clone(), name.value.clone());
        if !self.active_fragments.insert(key.clone()) {
            return Ok(current);
        }
        if self.active_fragments.len() > 64 {
            return Err(self.at(name, "Fragment inference nesting limit exceeded"));
        }
        let previous = self.fragment_scope.replace(scope);
        let result = self.hierarchy(&body, current, root);
        self.fragment_scope = previous;
        self.active_fragments.remove(&key);
        result
    }
    pub(super) fn fragment_features(
        &mut self,
        name: &Located<String>,
        binding: &RuleBinding,
        current: BTreeSet<TypeId>,
        root: &TypeId,
    ) -> Result<BTreeSet<TypeId>> {
        let (scope, body) = self.fragment_body(binding, name)?;
        let key = (scope.source.clone(), name.value.clone());
        if self.active_fragments.len() >= 64 || !self.active_fragments.insert(key.clone()) {
            return Err(self.at(name, "Cyclic or over-deep wildcard fragment inference"));
        }
        let previous = self.fragment_scope.replace(scope);
        let result = self.features(&body, current, root, None);
        self.fragment_scope = previous;
        self.active_fragments.remove(&key);
        result
    }
}
