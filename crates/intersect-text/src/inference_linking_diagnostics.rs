//! Recover independent name-resolution diagnostics after authored inference fails.
use super::*;
use grammar::SourceAdmissionFailure;
use grammar::actions::{REPEATED_TYPE_CHANGE, TypeChange, repeated_type_changes};
use std::cell::OnceCell;

struct LinkingDiagnostics {
    links: Vec<Diagnostic>,
    inference: Vec<Diagnostic>,
    grammar_validation: Option<Diagnostic>,
    rule_validation: Vec<Diagnostic>,
    recover_features: bool,
}

#[derive(Default)]
pub(super) struct MetamodelAdmissionDiagnostics {
    pub(super) inference: Vec<Diagnostic>,
    pub(super) validation: Vec<Diagnostic>,
}

impl MetamodelAdmissionDiagnostics {
    pub(super) fn is_empty(&self) -> bool {
        self.inference.is_empty() && self.validation.is_empty()
    }
}

enum UnresolvedClassifier<'a> {
    Sealed { alias: &'a str },
    NoPackage { classifier_resolved: bool },
    NoDeclaredPackage,
}

impl UnresolvedClassifier<'_> {
    fn creation_error(&self, local: &str) -> String {
        match self {
            Self::Sealed { alias } => format!("Cannot create type '{local}' in alias {alias}"),
            Self::NoPackage {
                classifier_resolved: true,
            } => format!("Cannot find EPackage for type '{local}'"),
            Self::NoPackage {
                classifier_resolved: false,
            } => format!("Cannot create type for {local} because its EPackage is unknown."),
            Self::NoDeclaredPackage => "Cannot create type without declared package.".into(),
        }
    }

    fn classifier_resolved(&self) -> bool {
        matches!(
            self,
            Self::NoPackage {
                classifier_resolved: true
            }
        )
    }
}

pub(super) enum ClassifierLookupFailure {
    MissingAlias(SourceSpan),
    MissingImported(SourceSpan),
    MissingPackage(SourceSpan),
    Other(Diagnostic),
}

impl ClassifierLookupFailure {
    pub(super) fn diagnostic(self, name: &Located<String>) -> Diagnostic {
        match self {
            Self::MissingAlias(span) => {
                let alias = name.value.split("::").next().unwrap_or(&name.value);
                Diagnostic::from_span(span, format!("Unknown metamodel alias {alias}"))
            }
            Self::MissingImported(span) => {
                let local = name.value.rsplit("::").next().unwrap_or(&name.value);
                Diagnostic::from_span(span, format!("Unknown classifier {local}"))
            }
            Self::MissingPackage(span) => Diagnostic::from_span(
                span,
                UnresolvedClassifier::NoDeclaredPackage.creation_error(&name.value),
            ),
            Self::Other(diagnostic) => diagnostic,
        }
    }
}

impl From<Diagnostic> for ClassifierLookupFailure {
    fn from(diagnostic: Diagnostic) -> Self {
        Self::Other(diagnostic)
    }
}

impl Engine<'_> {
    pub(super) fn empty_generated_package_diagnostics(&self, recover: bool) -> Vec<Diagnostic> {
        if !self.explicit_parser_calls || self.packages.is_empty() {
            return Vec::new();
        }
        let classifiers = recover.then(|| self.authored_generated_classifiers());
        let empty: BTreeMap<_, _> = self
            .packages
            .iter()
            .filter_map(|package| {
                let alias = package.alias.as_deref().unwrap_or("");
                let occupied = classifiers
                    .as_ref()
                    .is_some_and(|used| used.contains_key(alias));
                (package.classifiers.is_empty() && !occupied).then_some((alias, &package.name))
            })
            .collect();
        let mut diagnostics = Vec::new();
        for entry in &self.syntax.metamodels {
            let alias = entry
                .value
                .alias
                .as_ref()
                .map_or("", |alias| alias.value.as_str());
            if let Some(name) = &entry.value.generated_name
                && empty.get(alias) == Some(&&name.value)
            {
                let error = self.at(
                    &entry.value.uri,
                    format!("Generated package '{}' may not be empty.", name.value),
                );
                diagnostics.push(error);
            }
        }
        diagnostics
    }

    // A generated declaration owns classifiers by alias even if another
    // declaration has the same URI. Colliding namespaces never reach emission.
    pub(super) fn authored_generated_classifiers<'a>(
        &'a self,
    ) -> BTreeMap<&'a str, BTreeSet<&'a str>> {
        let generated: BTreeMap<_, _> = self
            .packages
            .iter()
            .map(|package| {
                (
                    package.alias.as_deref().unwrap_or(""),
                    package.namespace.as_str(),
                )
            })
            .collect();
        let scalar = self.local_scalar_rule_names();
        let mut classifiers = BTreeMap::<_, BTreeSet<_>>::new();
        let mut record = |name: &'a Located<String>| {
            let (alias, local) = name.value.split_once("::").unwrap_or(("", &name.value));
            let resolved = self.resolve_type_id(name);
            let (alias, target) = match resolved {
                Ok(target) => (alias, Some(target)),
                Err(ClassifierLookupFailure::MissingAlias(_)) => {
                    ("", self.alias_fallback_type(name))
                }
                Err(_) => return,
            };
            if let Some((&alias, &namespace)) = generated.get_key_value(alias)
                && target.is_some_and(|id| id.namespace == namespace)
            {
                classifiers.entry(alias).or_default().insert(local);
            }
        };
        for declaration in &self.syntax.rules {
            let rule = &declaration.value;
            if matches!(rule.kind, RuleKind::Terminal | RuleKind::TerminalFragment) || rule.wildcard
            {
                continue;
            }
            if let Some(name) = &rule.return_type {
                record(name);
            } else if !scalar.contains(&rule.name.value) || rule.kind == RuleKind::Enum {
                record(&rule.name);
            }
            let mut elements = vec![&rule.body];
            while let Some(element) = elements.pop() {
                if let ElementKind::Action { ty, .. } = &element.value {
                    record(ty);
                }
                elements.extend(element.children());
            }
        }
        classifiers
    }

    fn recovered_object_call(
        &self,
        name: &str,
        scalar: &OnceCell<BTreeSet<String>>,
    ) -> Option<bool> {
        let Some(binding) = self.binding(name) else {
            return self.rules.get(name).map(|ty| self.class(ty));
        };
        if binding.kind != RuleKind::Parser || binding.wildcard {
            return Some(false);
        }
        if let Some(ty) = binding.target {
            return Some(self.class(&ty));
        }
        let declaration = self
            .syntax
            .rules
            .iter()
            .find(|rule| self.span(rule) == binding.declaration)?;
        let scalar = scalar.get_or_init(|| self.local_scalar_rule_names());
        let name = &declaration.value.name.value;
        if scalar.contains(name) {
            return Some(false);
        }
        if let Some(ret) = &declaration.value.return_type {
            let ty = self.resolve_type_id(ret).ok()?;
            return Some(self.class(&ty) || self.is_generated_namespace(&ty.namespace));
        }
        Some(true)
    }

    /// Check current-object use on the authored tree of a rejected grammar.
    /// An unresolved delegate stops that path, but an action's classifier
    /// is independent of whether a current object was already established.
    fn recovered_current_flow(
        &self,
        element: &Element,
        current: bool,
        predicate: Option<&Element>,
        scalar: &OnceCell<BTreeSet<String>>,
        errors: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        match &element.value {
            ElementKind::Assignment { .. } => Some(true),
            ElementKind::Action { feature, .. } => {
                if current && feature.is_none() {
                    errors.push(self.at(element, "An unassigned action is not allowed, when the 'current' was already created."));
                }
                Some(true)
            }
            ElementKind::Call { rule, .. } => {
                let object = self.recovered_object_call(&rule.value, scalar)?;
                if current && object {
                    errors.push(self.at(predicate.unwrap_or(element), "An unassigned rule call is not allowed, when the 'current' was already created."));
                }
                Some(current || object)
            }
            ElementKind::Sequence(items)
            | ElementKind::Guard {
                elements: items, ..
            } => items.iter().try_fold(current, |current, item| {
                self.recovered_current_flow(item, current, None, scalar, errors)
            }),
            ElementKind::Alternatives(items) => items
                .iter()
                .filter_map(|item| self.recovered_current_flow(item, current, None, scalar, errors))
                .reduce(|left, right| left || right),
            ElementKind::Group(value) => {
                self.recovered_current_flow(value, current, None, scalar, errors)
            }
            ElementKind::Cardinality {
                element: value,
                operator,
            } => {
                let output = self.recovered_current_flow(value, current, None, scalar, errors)?;
                if matches!(operator, '*' | '+') && !current && output {
                    self.recovered_current_flow(value, output, None, scalar, errors)?;
                }
                Some(output)
            }
            ElementKind::Predicate { element: value, .. } => {
                self.recovered_current_flow(value, current, Some(element), scalar, errors)
            }
            // Unordered members have their own validation and do not
            // establish the enclosing rule's current-object state.
            _ => Some(current),
        }
    }

    fn recovered_type_change<'a>(
        &self,
        mut element: &'a Element,
        scalar: &OnceCell<BTreeSet<String>>,
    ) -> TypeChange<'a, Element> {
        let mut cardinality = '1';
        while let ElementKind::Group(inner) | ElementKind::Cardinality { element: inner, .. } =
            &element.value
        {
            if let ElementKind::Cardinality { operator, .. } = &element.value {
                cardinality = *operator;
            }
            element = inner;
        }
        match &element.value {
            ElementKind::Predicate { element: inner, .. } => {
                if let ElementKind::Call { rule, .. } = &inner.value
                    && self.recovered_object_call(&rule.value, scalar) == Some(true)
                {
                    TypeChange::Delegate(Some(element.start..element.end))
                } else {
                    TypeChange::Transparent(inner)
                }
            }
            ElementKind::Guard {
                elements: items, ..
            }
            | ElementKind::Sequence(items)
            | ElementKind::Alternatives(items) => TypeChange::Compound {
                items,
                sequence: !matches!(element.value, ElementKind::Alternatives(_)),
                repeats: matches!(cardinality, '*' | '+'),
            },
            ElementKind::Action { .. } => TypeChange::Action,
            ElementKind::Call { rule, .. }
                if !matches!(cardinality, '?' | '*')
                    && self.recovered_object_call(&rule.value, scalar) == Some(true) =>
            {
                TypeChange::Delegate(Some(element.start..element.end))
            }
            _ => TypeChange::None,
        }
    }

    fn local_scalar_rule_names(&self) -> BTreeSet<String> {
        let names = self
            .syntax
            .rules
            .iter()
            .map(|rule| rule.value.name.value.as_str())
            .collect();
        self.scalar_rule_names(&names).0
    }

    fn recovered_scalar_rule_names(&self) -> Option<BTreeSet<String>> {
        (!self.recovered_headers.is_empty()).then(|| self.local_scalar_rule_names())
    }

    fn recovered_header_target(
        &self,
        name: &Located<String>,
        scalar: &BTreeSet<String>,
    ) -> Option<TypeId> {
        if scalar.contains(&name.value) && self.referenced_ecore() {
            return Some(TypeId::builtin("EString"));
        }
        self.existing_default_classifier(name)
            .ok()
            .flatten()
            .or_else(|| {
                let namespace = self.default_namespace().ok()?;
                self.is_generated_namespace(&namespace).then(|| TypeId {
                    namespace,
                    name: name.value.clone(),
                })
            })
    }

    fn recovered_override_target(
        &self,
        rule: &syntax::Rule,
        scalar: &OnceCell<BTreeSet<String>>,
    ) -> Option<TypeId> {
        match &rule.return_type {
            Some(ty) => self.resolve_type_id(ty).ok(),
            None if rule.wildcard => None,
            None => self.rules.get(&rule.name.value).cloned().or_else(|| {
                self.recovered_header_target(
                    &rule.name,
                    scalar.get_or_init(|| self.local_scalar_rule_names()),
                )
            }),
        }
    }

    fn recovered_override_error(
        &self,
        declaration: &Located<syntax::Rule>,
        scalar: &OnceCell<BTreeSet<String>>,
    ) -> Option<Diagnostic> {
        let rule = &declaration.value;
        let parent = self.inherited?;
        let prior = parent.effective_rules().get(&rule.name.value)?;
        if self.explicit_parser_calls && rule.wildcard {
            return self.check_fragment_override(declaration, None).err();
        }
        let target = self.recovered_override_target(rule, scalar)?;
        if !parent.recovered_headers().is_some_and(|headers| {
            headers.contains(&(prior.declaration.source.clone(), prior.declaration.start))
        }) {
            if self.explicit_parser_calls {
                return self
                    .check_rule_override(declaration, &target, Some(prior))
                    .err();
            }
            return None;
        }
        let ty = rule.return_type.as_ref()?;
        let message = match &prior.target {
            None => "Cannot determine return type of overridden rule.",
            Some(inherited) if inherited != &target && !self.class(inherited) => {
                "Cannot inherit from datatype rule and return another type."
            }
            _ => return None,
        };
        Some(self.at(ty, message))
    }

    fn collect_classifier_diagnostics<'a>(
        &self,
        name: &'a Located<String>,
        classifiers: &mut Vec<Diagnostic>,
        recover_features: &mut bool,
    ) -> Option<(&'a str, UnresolvedClassifier<'a>)> {
        let (alias, local) = name.value.split_once("::")?;
        match self.resolve_type_id(name) {
            Err(ClassifierLookupFailure::MissingPackage(_)) => {
                Some((local, UnresolvedClassifier::NoDeclaredPackage))
            }
            Err(ClassifierLookupFailure::MissingImported(span)) => {
                classifiers.push(missing_classifier(span, local));
                Some((local, UnresolvedClassifier::Sealed { alias }))
            }
            Err(ClassifierLookupFailure::MissingAlias(span)) => {
                let alias = alias.strip_prefix('^').unwrap_or(alias);
                classifiers.push(Diagnostic::from_span(
                    span,
                    format!(
                        "Couldn't resolve reference to AbstractMetamodelDeclaration '{alias}'."
                    ),
                ));

                let span = self.classifier_span(name, local);
                if let Some(fallback) = self.alias_fallback_type(name) {
                    if self.is_generated_namespace(&fallback.namespace)
                        || self.types.contains_key(&fallback)
                    {
                        *recover_features = true;
                        return None;
                    }
                    classifiers.push(missing_classifier(span, local));
                    return Some((local, UnresolvedClassifier::Sealed { alias: "null" }));
                }
                classifiers.push(Diagnostic::from_span(
                    span,
                    format!("Cannot find meta model for type '{local}'"),
                ));
                let classifier_resolved = self.scoped_classifier(local).is_some();
                *recover_features |= classifier_resolved;
                Some((
                    local,
                    UnresolvedClassifier::NoPackage {
                        classifier_resolved,
                    },
                ))
            }
            _ => None,
        }
    }

    fn is_generated_namespace(&self, namespace: &str) -> bool {
        self.packages
            .iter()
            .any(|package| package.namespace == namespace)
    }

    pub(super) fn alias_fallback_type(&self, name: &Located<String>) -> Option<TypeId> {
        let (_, local) = name.value.split_once("::")?;
        let scope = self.default_classifier_namespaces();
        let imported = scope
            .iter()
            .filter(|namespace| !self.is_generated_namespace(namespace));
        let mut matching = imported
            .clone()
            .filter(|namespace| self.has_classifier(namespace, local));
        let namespace = match (matching.next(), matching.next()) {
            (Some(namespace), None) => namespace,
            (None, None) => unique(
                scope
                    .iter()
                    .filter(|namespace| self.is_generated_namespace(namespace)),
            )
            .or_else(|| unique(imported))?,
            _ => return None,
        };
        Some(TypeId {
            namespace: namespace.clone(),
            name: local.into(),
        })
    }

    pub(super) fn scoped_classifier(&self, local: &str) -> Option<TypeId> {
        let namespace = unique(
            self.current_aliases()
                .values()
                .flatten()
                .filter(|namespace| self.has_classifier(namespace, local)),
        )?;
        Some(TypeId {
            namespace: namespace.clone(),
            name: local.into(),
        })
    }

    // This fresh engine is used only after admission has failed. Its recovered
    // classifier bindings and generated declarations never leave the report.
    pub(super) fn recover_alias_feature_diagnostics(mut self) -> Vec<Diagnostic> {
        self.alias_feature_diagnostics = Some(Vec::new());
        if self
            .initialize()
            .and_then(|_| self.infer_types())
            .and_then(|()| self.infer_hierarchy())
            .and_then(|()| self.materialize_skeleton())
            .is_ok()
        {
            let _ = self.infer_features();
        }
        self.alias_feature_diagnostics.unwrap_or_default()
    }

    pub(super) fn record_alias_feature_error(
        &mut self,
        owner: &TypeId,
        feature: &str,
        detail: String,
        element: &Element,
    ) {
        let error = self.at(element, format!("Cannot find compatible feature {feature} in sealed EClass {} from imported package {}: {detail}", owner.name, owner.namespace));
        if let Some(diagnostics) = self.alias_feature_diagnostics.as_mut()
            && !diagnostics.contains(&error)
        {
            diagnostics.push(error);
        }
    }

    pub(super) fn alias_feature_type_error(&self, existing: &Feature, actual: &Feature) -> String {
        let feature = &existing.name;
        let kind = match (existing.reference, actual.reference) {
            (true, true) => "reference",
            (false, false) => "attribute",
            _ => "feature",
        };
        let stored = self.classifier_label(&existing.target);
        let expected = self.classifier_label(&actual.target);
        format!(
            "The existing {kind} '{feature}' has an incompatible type {stored}. The expected type is {expected}."
        )
    }

    fn classifier_label(&self, id: &TypeId) -> String {
        let mut label = format!("'{}'", id.name);
        let instance = self
            .imports
            .iter()
            .chain(self.skeleton.iter())
            .find_map(|schema| {
                let datatype = schema.datatypes.get(self.key(schema, id)?)?;
                datatype
                    .instance_type_name()
                    .or_else(|| datatype.instance_class_name())
            })
            .map(str::to_owned)
            .or_else(|| builtin_instance_type(id));
        if let Some(instance) = instance {
            label.push_str(&format!(" [{instance}]"));
        }
        label
    }

    fn has_classifier(&self, namespace: &str, local: &str) -> bool {
        self.types.contains_key(&TypeId {
            namespace: namespace.into(),
            name: local.into(),
        })
    }

    pub(super) fn classifier_span(&self, name: &Located<String>, local: &str) -> SourceSpan {
        let mut span = self.span(name);
        if let Some(prefix) = self
            .bundle
            .source(&span.source)
            .ok()
            .and_then(|source| source.text.get(span.start..span.end))
            .and_then(|authored| authored.strip_suffix(local))
        {
            span.start = span.end - local.len() - usize::from(prefix.ends_with('^'));
        }
        span
    }

    pub(super) fn linking_diagnostics(
        &self,
        primary: Diagnostic,
        recover: impl FnOnce() -> Vec<Diagnostic>,
    ) -> SourceAdmissionFailure {
        let primary_message = &primary.message;
        let argument_count = (primary_message.starts_with("Expected ")
            && primary_message.contains(" arguments but got "))
            || primary_message.contains(" missing arguments for the following parameters: ");
        let no_formals =
            primary_message.starts_with("Rule ") && primary_message.ends_with(" has no arguments.");
        if !self.explicit_parser_calls {
            return primary.into();
        }
        let recover_links = argument_count
            || no_formals
            || [
                "Unknown metamodel alias ",
                "Unknown classifier ",
                "Unknown value rule ",
                "Unknown cross-reference spelling rule ",
                "Cannot resolve type ",
                "Couldn't resolve reference to Parameter ",
                "Arguments can only be used with parser rules.",
                "Invalid number of arguments for rule ",
                "Duplicate value for parameter ",
                "Missing argument for parameter ",
                "Out of sequence named argument. ",
            ]
            .iter()
            .any(|prefix| primary_message.starts_with(prefix));
        let scalar = OnceCell::new();
        // A return-type error on a different rule can supersede this override
        // error. Identify the original failure before collecting the phases.
        let override_failure = !recover_links
            && self.syntax.rules.iter().any(|declaration| {
                declaration.start <= primary.start
                    && primary.end <= declaration.end
                    && self.recovered_override_error(declaration, &scalar).as_ref()
                        == Some(&primary)
            });
        if !recover_links && !override_failure {
            return primary.into();
        }
        let diagnostics = self.collect_linking_diagnostics(None);
        if !override_failure
            && !diagnostics
                .links
                .iter()
                .chain(&diagnostics.inference)
                .chain(&diagnostics.rule_validation)
                .any(|error| {
                    error.source == primary.source
                        && error.start == primary.start
                        && error.end == primary.end
                })
        {
            return primary.into();
        }
        let recovered = if diagnostics.recover_features {
            recover()
        } else {
            Vec::new()
        };
        let mut errors = diagnostics
            .links
            .into_iter()
            .chain(recovered)
            .chain(diagnostics.inference)
            .chain(diagnostics.grammar_validation)
            .chain(self.empty_generated_package_diagnostics(true))
            .chain(diagnostics.rule_validation);
        match errors.next() {
            Some(first) => SourceAdmissionFailure::with_related(first, errors.collect()),
            None => primary.into(),
        }
    }

    pub(super) fn collect_authored_diagnostics(
        &self,
        parse: Vec<Diagnostic>,
        grammar_names: Vec<Diagnostic>,
        mut authored: Vec<Diagnostic>,
        first_rule: Option<grammar::first_rule::Issue>,
        recover: impl FnOnce() -> Vec<Diagnostic>,
        metamodels: &MetamodelAdmissionDiagnostics,
    ) -> Vec<Diagnostic> {
        let diagnostics = self.collect_linking_diagnostics(first_rule);
        let recovered = if diagnostics.recover_features {
            recover()
        } else {
            Vec::new()
        };
        // Metamodel checks visit each declaration after the grammar's own checks.
        let mut metamodel_validation = self.empty_generated_package_diagnostics(true);
        metamodel_validation.extend(metamodels.validation.iter().cloned());
        metamodel_validation.sort_by_key(|diagnostic| diagnostic.start);
        // Visit rule declarations and body elements in authored order.
        authored.extend(diagnostics.rule_validation);
        authored.sort_by_key(|diagnostic| diagnostic.start);
        // Parse errors are recorded before the retained tree is linked.
        parse
            .into_iter()
            .chain(diagnostics.links)
            .chain(recovered)
            .chain(metamodels.inference.iter().cloned())
            .chain(diagnostics.inference)
            .chain(diagnostics.grammar_validation)
            .chain(grammar_names)
            .chain(metamodel_validation)
            .chain(authored)
            .collect()
    }

    pub(super) fn reject_with_declarations(
        &self,
        report: SourceAdmissionFailure,
        retain: bool,
    ) -> RejectedInference {
        // Preserve authored rule names for descendant linking. Partial types and
        // generated packages cannot qualify as inherited executable definitions.
        let declarations = retain.then(|| {
            let mut recovered_headers = self
                .inherited
                .and_then(PreparedInference::recovered_headers)
                .cloned()
                .unwrap_or_default();
            recovered_headers.extend(
                self.recovered_headers
                    .iter()
                    .map(|start| (self.source.id.clone(), *start)),
            );
            let scalar = self.recovered_scalar_rule_names();
            let mut effective_rules = self
                .inherited
                .map(|parent| parent.effective_rules().clone())
                .unwrap_or_default();
            let rules: BTreeMap<_, _> = self
                .syntax
                .rules
                .iter()
                .filter_map(|rule| {
                    let name = &rule.value.name.value;
                    let mut binding = self.binding(name)?;
                    if let Some(scalar) = &scalar {
                        if self.recovered_headers.contains(&rule.start) {
                            binding.target = self.recovered_header_target(&rule.value.name, scalar);
                        } else if binding.target.is_none() {
                            binding.target = rule
                                .value
                                .return_type
                                .as_ref()
                                .and_then(|ty| self.resolve_type_id(ty).ok());
                        }
                    }
                    // An unresolved explicit return remains visible to
                    // descendant validation with its original rule identity.
                    if binding.kind == RuleKind::Parser
                        && binding.target.is_none()
                        && rule
                            .value
                            .return_type
                            .as_ref()
                            .is_some_and(|ty| self.resolve_type_id(ty).is_err())
                    {
                        recovered_headers.insert((self.source.id.clone(), rule.start));
                    }
                    binding.target = binding.target.filter(|target| {
                        self.types
                            .get(target)
                            .is_some_and(|info| info.generated.is_none())
                    });
                    Some((name.clone(), binding))
                })
                .collect();
            effective_rules.extend(rules.clone());
            let mut grammars = self
                .inherited
                .map(|parent| parent.grammars().to_vec())
                .unwrap_or_default();
            grammars.push(self.describe_grammar(rules, None, BTreeSet::new()));
            PreparedInference::Library(Box::new(LibraryInference {
                source: self.source.id.clone(),
                bundle: self.bundle.clone(),
                grammars,
                effective_rules,
                recovered_headers,
                classifiers: self
                    .types
                    .iter()
                    .filter(|(_, info)| info.generated.is_none())
                    .map(|(id, info)| (id.clone(), info.clone()))
                    .collect(),
                imports: self.imports.clone(),
                generic_schemas: self.generic_schemas.clone(),
            }))
        });
        RejectedInference {
            report,
            declarations,
        }
    }

    fn recovered_first_rule(&self, ecore_in_scope: bool) -> Option<grammar::first_rule::Issue> {
        use grammar::first_rule;
        if !self.contextual_first_rule || !self.explicit_parser_calls {
            return None;
        }
        let implicit_scalars = OnceCell::new();
        let (summary, first) =
            first_rule::classify(self.syntax, self.used_first_rule_summary(), |declaration| {
                let rule = &declaration.value;
                let datatype = if rule.wildcard {
                    false
                } else if let Some(name) = &rule.return_type {
                    self.resolve_type_id(name)
                        .ok()
                        .and_then(|id| self.types.get(&id))
                        .is_some_and(|info| info.kind != ClassifierKind::Class)
                } else {
                    ecore_in_scope
                        && implicit_scalars
                            .get_or_init(|| {
                                let names = self
                                    .syntax
                                    .rules
                                    .iter()
                                    .map(|rule| rule.value.name.value.as_str())
                                    .collect();
                                self.scalar_rule_names(&names).0
                            })
                            .contains(&rule.name.value)
                };
                Ok::<_, std::convert::Infallible>(datatype)
            })
            .ok()?;
        first_rule::check(first, summary.contains_non_datatype_parser).err()
    }

    fn collect_linking_diagnostics(
        &self,
        first_rule: Option<grammar::first_rule::Issue>,
    ) -> LinkingDiagnostics {
        let mut links = Vec::new();
        let mut type_errors = Vec::new();
        let mut hierarchy_errors = Vec::new();
        let mut incomplete_hierarchy = false;
        let mut feature_errors = Vec::new();
        let mut feature_action_errors = Vec::new();
        let mut argument_validation_errors = Vec::new();
        let mut hidden_validation_errors = Vec::new();
        let mut current_errors = Vec::new();
        let current_scalar_rules = OnceCell::new();
        let generated_classifiers = OnceCell::new();
        let mut recover_features = false;
        let mut failed_assignments = BTreeSet::new();
        let ecore_in_scope = self.referenced_ecore();
        // Link each hidden list on its owning declaration before walking children.
        if self.explicit_parser_calls
            && let Some(policy) = &self.syntax.hidden
        {
            self.collect_hidden_policy(policy, &mut links, &mut hidden_validation_errors);
        }
        for declaration in &self.syntax.rules {
            let rule = &declaration.value;
            let override_error = self.recovered_override_error(declaration, &current_scalar_rules);
            if self.explicit_parser_calls
                && let Some(policy) = &rule.hidden
            {
                self.collect_hidden_policy(policy, &mut links, &mut hidden_validation_errors);
            }
            let model_rule =
                matches!(rule.kind, RuleKind::Parser | RuleKind::Fragment) && !rule.wildcard;
            if let Some(name) = &rule.return_type
                && let Some((local, unresolved)) =
                    self.collect_classifier_diagnostics(name, &mut links, &mut recover_features)
            {
                type_errors.push(self.at(name, unresolved.creation_error(local)));
            } else if matches!(rule.kind, RuleKind::Terminal | RuleKind::TerminalFragment)
                && let Some(name) = &rule.return_type
                && let Some(id) = match self.resolve_type_id(name) {
                    Ok(id) => Some(id),
                    Err(ClassifierLookupFailure::MissingAlias(_)) => self.alias_fallback_type(name),
                    Err(_) => None,
                }
                && self.is_generated_namespace(&id.namespace)
                && !self.types.contains_key(&id)
            {
                type_errors.push(self.at(
                    name,
                    format!("Cannot create datatype {}. If this is supposed to return EString, make sure you have imported '{ECORE}'", id.name),
                ));
            } else if self.recovered_headers.contains(&declaration.start)
                || (model_rule && rule.return_type.is_none())
            {
                let scalar = current_scalar_rules.get_or_init(|| self.local_scalar_rule_names());
                if (self.recovered_headers.contains(&declaration.start)
                    || !scalar.contains(&rule.name.value))
                    && self.recovered_header_target(&rule.name, scalar).is_none()
                {
                    let failure = if self.current_aliases().get("").is_some_and(Vec::is_empty) {
                        UnresolvedClassifier::NoDeclaredPackage
                    } else {
                        UnresolvedClassifier::NoPackage {
                            classifier_resolved: false,
                        }
                    };
                    type_errors.push(self.at(&rule.name, failure.creation_error(&rule.name.value)));
                }
            }
            if rule.kind == RuleKind::Parser && !rule.wildcard {
                self.recovered_current_flow(
                    &rule.body,
                    false,
                    None,
                    &current_scalar_rules,
                    &mut current_errors,
                );
                feature_errors.extend(
                    repeated_type_changes(&rule.body, |element| {
                        self.recovered_type_change(element, &current_scalar_rules)
                    })
                    .into_iter()
                    .map(|(start, end)| {
                        Diagnostic::at_source(
                            self.current_source(),
                            start,
                            end,
                            REPEATED_TYPE_CHANGE,
                        )
                    }),
                );
            }
            let mut hierarchy_failed = false;
            let mut unresolved_unassigned_call = false;
            let mut pending: Vec<(&Element, Option<&Element>, Option<&Element>)> =
                vec![(&rule.body, None, None)];
            while let Some((element, assignment, predicate)) = pending.pop() {
                match &element.value {
                    ElementKind::Assignment {
                        operator, value, ..
                    } if model_rule => {
                        if operator != "?="
                            && matches!(&value.value, ElementKind::Sequence(items) if items.is_empty())
                        {
                            feature_errors.push(
                                self.at(element, "Cannot derive type from incomplete assignment."),
                            );
                        } else if !ecore_in_scope
                            && let Some(missing) = implicit_assignment_type(operator, value)
                        {
                            failed_assignments.insert((element.start, element.end));
                            feature_errors
                                .push(self.at(element, format!("Cannot resolve type {missing}")));
                        }
                    }
                    ElementKind::Action { ty, .. } | ElementKind::CrossReference { ty, .. } => {
                        if let Some((local, unresolved)) = self.collect_classifier_diagnostics(
                            ty,
                            &mut links,
                            &mut recover_features,
                        ) {
                            if matches!(element.value, ElementKind::Action { .. }) {
                                if model_rule && unresolved.classifier_resolved() {
                                    feature_action_errors
                                        .push(self.at(ty, unresolved.creation_error(local)));
                                } else if model_rule && !hierarchy_failed {
                                    hierarchy_errors
                                        .push(self.at(ty, unresolved.creation_error(local)));
                                    hierarchy_failed = true;
                                    incomplete_hierarchy = true;
                                }
                            } else if let Some(assignment) = assignment
                                && !unresolved.classifier_resolved()
                                && failed_assignments.insert((assignment.start, assignment.end))
                            {
                                feature_errors
                                    .push(self.at(assignment, "Cannot resolve type null"));
                            }
                        } else if let Some(assignment) = assignment
                            && model_rule
                            && matches!(element.value, ElementKind::CrossReference { .. })
                            && let Ok(id) = self.resolve_type_id(ty)
                            && self.is_generated_namespace(&id.namespace)
                            && !self.types.contains_key(&id)
                        {
                            let (alias, name) =
                                ty.value.split_once("::").unwrap_or(("", &ty.value));
                            if !generated_classifiers
                                .get_or_init(|| self.authored_generated_classifiers())
                                .get(alias)
                                .is_some_and(|names| names.contains(name))
                                && failed_assignments.insert((assignment.start, assignment.end))
                            {
                                feature_errors
                                    .push(self.at(assignment, "Cannot resolve type null"));
                            }
                        } else if model_rule
                            && matches!(
                                element.value,
                                ElementKind::Action {
                                    feature: Some(_),
                                    ..
                                }
                            )
                        {
                            // A retained assigned action can still report a
                            // feature error after an authored syntax failure.
                            recover_features = true;
                        }
                    }
                    ElementKind::Call { rule, arguments } => {
                        let binding = self.binding(&rule.value);
                        // A rule reference belongs to the call, before its argument children.
                        if binding.is_none() {
                            let name = if rule.value.starts_with("super::") {
                                "super".into()
                            } else {
                                rule.value.replace("::", ".")
                            };
                            links.push(
                                self.at(rule, format!("{name} cannot be resolved to a rule")),
                            );
                        }
                        if let Some(arguments) = arguments {
                            parameters::collect_argument_diagnostics(
                                self,
                                rule,
                                declaration.value.parameters.as_deref().unwrap_or_default(),
                                binding.as_ref(),
                                arguments,
                                &mut links,
                            );
                        }
                        if let Some(binding) = binding {
                            argument_validation_errors.extend(
                                parameters::argument_validation_diagnostics(
                                    self,
                                    rule,
                                    &binding.parameters,
                                    arguments.as_deref().unwrap_or_default(),
                                ),
                            );
                            continue;
                        }
                        let call = predicate.unwrap_or(element);
                        let spelling = (predicate.is_some() || arguments.is_some())
                            .then(|| self.source.text.get(call.start..call.end))
                            .flatten();
                        if model_rule && assignment.is_none() {
                            hierarchy_failed = true;
                            incomplete_hierarchy = true;
                            unresolved_unassigned_call = true;
                            if let Some(spelling) = spelling {
                                hierarchy_errors
                                    .push(self.at(call, format!("Cannot find rule {spelling}")));
                            }
                        } else if model_rule && let Some(spelling) = spelling {
                            feature_errors
                                .push(self.at(call, format!("Cannot find type for '{spelling}'.")));
                        }
                    }
                    _ => {}
                }
                let assignment = matches!(element.value, ElementKind::Assignment { .. })
                    .then_some(element)
                    .or(assignment);
                let predicate =
                    matches!(&element.value, ElementKind::Predicate { .. }).then_some(element);
                pending.extend(
                    element
                        .children()
                        .rev()
                        .map(|child| (child, assignment, predicate)),
                );
            }
            if let Some(error) = override_error {
                if !hierarchy_failed {
                    hierarchy_errors.push(error);
                    incomplete_hierarchy = true;
                } else if unresolved_unassigned_call
                    && rule.kind == RuleKind::Parser
                    && self
                        .recovered_override_target(rule, &current_scalar_rules)
                        .is_some_and(|id| !self.class(&id))
                {
                    hierarchy_errors.push(self.at(
                        &rule.name,
                        "Datatype rules may only use other datatype rules, lexer rules and keywords.",
                    ));
                }
            }
        }
        // Return types and the rule hierarchy must resolve before feature inference.
        let type_errors_absent = type_errors.is_empty();
        let inference = if !type_errors_absent {
            type_errors
        } else if incomplete_hierarchy {
            hierarchy_errors
        } else {
            // Resolve action types before inferring assigned features.
            feature_action_errors.extend(feature_errors);
            feature_action_errors
        };
        // Merge the rule checks in authored order.
        current_errors.sort_by_key(|diagnostic| diagnostic.start);
        current_errors.dedup();
        current_errors.extend(argument_validation_errors);
        current_errors.extend(hidden_validation_errors);
        current_errors.sort_by_key(|diagnostic| diagnostic.start);
        // Grammar-level checks run after the retained declarations are linked and inferred.
        let grammar_validation = first_rule
            .or_else(|| self.recovered_first_rule(ecore_in_scope))
            .map(|issue| issue.diagnostic(self.syntax, Some(&self.source.text)));
        LinkingDiagnostics {
            links,
            inference,
            grammar_validation,
            rule_validation: current_errors,
            recover_features: recover_features && !incomplete_hierarchy && type_errors_absent,
        }
    }
}

pub(super) fn implicit_assignment_type(operator: &str, value: &Element) -> Option<&'static str> {
    if operator == "?=" {
        Some("null")
    } else {
        keyword_assignment(value).then_some("EString")
    }
}

fn keyword_assignment(element: &Element) -> bool {
    match &element.value {
        ElementKind::Keyword(_) => true,
        ElementKind::Group(inner)
        | ElementKind::Cardinality { element: inner, .. }
        | ElementKind::Predicate { element: inner, .. } => keyword_assignment(inner),
        ElementKind::Alternatives(items) => {
            !items.is_empty() && items.iter().all(keyword_assignment)
        }
        ElementKind::Sequence(items) if items.len() == 1 => keyword_assignment(&items[0]),
        _ => false,
    }
}

fn unique<T>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let first = items.next()?;
    items.next().is_none().then_some(first)
}

fn builtin_instance_type(id: &TypeId) -> Option<String> {
    if id.namespace != ECORE {
        return None;
    }
    let document =
        intersect_model::definitions::ecore::Document::parse(compiler::standard_datatype_source())
            .ok()?;
    let classifier = document.root.children.iter().find(|node| {
        node.name.local == "eClassifiers"
            && node
                .attributes
                .iter()
                .any(|attribute| attribute.name.local == "name" && attribute.value == id.name)
    })?;
    ["instanceTypeName", "instanceClassName"]
        .iter()
        .find_map(|name| {
            classifier
                .attributes
                .iter()
                .find(|attribute| attribute.name.local == *name)
                .map(|attribute| attribute.value.clone())
        })
}

fn missing_classifier(span: SourceSpan, local: &str) -> Diagnostic {
    Diagnostic::from_span(
        span,
        format!("Couldn't resolve reference to EClassifier '{local}'."),
    )
}
