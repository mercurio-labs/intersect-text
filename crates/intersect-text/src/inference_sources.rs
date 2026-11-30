//! Exact source-world preparation for language-owned inference. No source
//! rewriting or alternate parser: syntax and executable composition stay shared.
use super::*;

pub(super) fn infer(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
) -> Result<InferredMetamodels> {
    infer_with_conversions(bundle, entry, limits, None)
}
pub(super) fn infer_with_conversions(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<InferredMetamodels> {
    prepare_with_conversions(
        bundle,
        entry,
        limits,
        conversions,
        SourceValidation::default(),
    )
    .map_err(grammar::SourceAdmissionFailure::primary)?
    .into_model()
}

pub(super) fn infer_with_profile(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    profile: grammar::Profile,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<InferredMetamodels> {
    infer_with_profile_report(bundle, entry, limits, profile, conversions)
        .map_err(grammar::SourceAdmissionFailure::primary)
}

pub(super) fn infer_with_profile_report(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    profile: grammar::Profile,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> AdmissionResult<InferredMetamodels> {
    prepare_with_conversions(
        bundle,
        entry,
        limits,
        conversions,
        SourceValidation {
            select_imported_entry: profile == grammar::Profile::NativeV82,
            ..profile_validation(profile, None)
        },
    )?
    .into_model()
    .map_err(Into::into)
}

pub(super) fn prepare(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
) -> Result<PreparedInference> {
    prepare_with_conversions(bundle, entry, limits, None, SourceValidation::default())
        .map_err(grammar::SourceAdmissionFailure::primary)
}
pub(super) fn prepare_with_profile(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    profile: grammar::Profile,
) -> Result<PreparedInference> {
    prepare_with_profile_and_conversions(bundle, entry, limits, profile, None)
}
pub(super) fn prepare_with_profile_and_conversions(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    profile: grammar::Profile,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<PreparedInference> {
    prepare_with_materialized_imports_report(bundle, entry, limits, profile, conversions, None)
        .map_err(grammar::SourceAdmissionFailure::primary)
}

pub(super) fn prepare_with_materialized_imports_report(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    profile: grammar::Profile,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    materialized_imports: Option<&Schema>,
) -> AdmissionResult<PreparedInference> {
    prepare_with_conversions(
        bundle,
        entry,
        limits,
        conversions,
        profile_validation(profile, materialized_imports),
    )
}

fn profile_validation(
    profile: grammar::Profile,
    materialized_imports: Option<&Schema>,
) -> SourceValidation<'_> {
    SourceValidation {
        materialized_imports,
        infer_generic_imports: profile == grammar::Profile::NativeV82,
        contextual_first_rule: profile.has_contextual_first_rule(),
        scoped_terminal_returns: profile.has_terminal_cardinality_decisions(),
        local_metamodel_aliases: profile == grammar::Profile::NativeV82,
        scoped_hidden_tokens: profile.has_scoped_hidden_tokens(),
        reject_duplicate_hidden_tokens: profile == grammar::Profile::NativeV82,
        validate_rule_bodies: profile == grammar::Profile::NativeV82,
        authored_identifier_offsets: profile == grammar::Profile::NativeV82,
        durable_documents: profile.has_durable_documents(),
        imported_assignment_compatibility: profile.has_imported_assignment_compatibility(),
        imported_action_current_types: profile == grammar::Profile::NativeV82,
        coalesce_generated_features: profile == grammar::Profile::NativeV82,
        explicit_parser_calls: profile == grammar::Profile::NativeV82,
        unordered_groups: profile.has_unordered_groups(),
        ..Default::default()
    }
}
fn prepare_with_conversions(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    validation: SourceValidation<'_>,
) -> AdmissionResult<PreparedInference> {
    bundle
        .validate()
        .map_err(|e| Diagnostic::new(&entry.uri, 0, 1, e).with_context(entry))?;
    let mut active = BTreeSet::new();
    visit(bundle, entry, limits, &mut active, conversions, validation)
        .map_err(|failure| failure.report)
}
fn closure(bundle: &DefinitionBundle, entry: &SourceId) -> Result<DefinitionBundle> {
    let mut selected = BTreeSet::new();
    let mut pending = vec![entry.clone()];
    // Namespace selections are explicit constraints on this source world. Keep
    // their targets so a missing declared dependency rejects instead of silently
    // selecting another same-namespace source after projection.
    pending.extend(
        bundle
            .namespaces
            .iter()
            .map(|binding| binding.source.clone()),
    );
    while let Some(id) = pending.pop() {
        if selected.insert(id.clone()) {
            pending.extend(
                bundle
                    .source(&id)
                    .map_err(|e| Diagnostic::new(&id.uri, 0, 1, e).with_context(&id))?
                    .dependencies
                    .iter()
                    .cloned(),
            );
        }
    }
    Ok(DefinitionBundle {
        version: bundle.version,
        sources: bundle
            .sources
            .iter()
            .filter(|s| selected.contains(&s.id))
            .cloned()
            .collect(),
        namespaces: bundle
            .namespaces
            .iter()
            .filter(|n| selected.contains(&n.source))
            .cloned()
            .collect(),
    })
}
fn visit(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    active: &mut BTreeSet<SourceId>,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    validation: SourceValidation<'_>,
) -> SourceInferenceResult<PreparedInference> {
    let fail = |message: &str| Diagnostic::at_source(entry, 0, 1, message);
    if active.len() >= 64 || !active.insert(entry.clone()) {
        return Err(fail("Cyclic or over-deep inference grammar inheritance").into());
    }
    let retain_failed_declarations = validation.explicit_parser_calls && active.len() > 1;
    let source = bundle
        .source(entry)
        .map_err(|e| fail(&e).with_context(entry))?;
    let syntax::AdmissionSyntax {
        syntax,
        mut diagnostics,
        recovered_headers,
    } = if validation.explicit_parser_calls {
        syntax::parse_admission(source, limits)?
    } else {
        syntax::AdmissionSyntax {
            syntax: syntax::parse_with_identifier_offsets(
                source,
                limits,
                validation.authored_identifier_offsets,
            )?,
            diagnostics: Vec::new(),
            recovered_headers: BTreeSet::new(),
        }
    };
    if validation.durable_documents
        && !validation.explicit_parser_calls
        && let Some(error) = syntax.grammar_name_diagnostics().next_back()
    {
        return Err(error.into());
    }
    syntax.validate_parent_count()?;
    let mut parent_failure = None;
    let mut missing_parent = false;
    let parent = if let Some(name) = syntax.parents.first() {
        let mut selected = None;
        for id in &source.dependencies {
            let candidate = bundle.source(id).map_err(|e| fail(&e))?;
            if candidate.kind != SourceKind::Xtext {
                continue;
            }
            let candidate_name = if validation.explicit_parser_calls {
                syntax::grammar_name(candidate, limits)?
            } else {
                syntax::parse_with_identifier_offsets(
                    candidate,
                    limits,
                    validation.authored_identifier_offsets,
                )?
                .name
            };
            if candidate_name.value == name.value && selected.replace(id.clone()).is_some() {
                return Err(fail("Ambiguous exact parent grammar dependency").into());
            }
        }
        if let Some(id) = selected {
            let selected = closure(bundle, &id)?;
            let parent = match visit(
                &selected,
                &id,
                limits,
                active,
                conversions,
                SourceValidation {
                    select_imported_entry: false,
                    ..validation
                },
            ) {
                Ok(parent) => parent,
                Err(RejectedInference {
                    report,
                    declarations: Some(parent),
                }) => {
                    parent_failure = Some(report);
                    parent
                }
                Err(failure) => return Err(failure),
            };
            if parent
                .grammars()
                .iter()
                .any(|g| g.name == syntax.name.value)
            {
                return Err(fail("Duplicate grammar identity in inference chain").into());
            }
            Some(parent)
        } else if validation.explicit_parser_calls {
            missing_parent = true;
            diagnostics.push(Diagnostic::at_source(
                entry,
                name.start,
                name.end,
                format!("Couldn't resolve reference to Grammar '{}'.", name.value),
            ));
            None
        } else {
            return Err(fail("Missing exact parent grammar dependency").into());
        }
    } else {
        None
    };
    let mut world = bundle.clone();
    if let Some(parent) = &parent {
        for grammar in parent.grammars() {
            for generated in &grammar.generated_sources {
                if let Some(existing) = world.sources.iter().find(|s| s.id.uri == generated.id.uri)
                {
                    if existing != generated {
                        return Err(fail("Inherited generated source identity collision").into());
                    }
                } else {
                    world.sources.push(generated.clone());
                }
            }
        }
        for binding in &parent.bundle().namespaces {
            if let Some(existing) = world
                .namespaces
                .iter()
                .find(|b| b.namespace == binding.namespace)
            {
                if existing != binding {
                    return Err(fail("Inherited generated namespace selection conflicts").into());
                }
            } else {
                world.namespaces.push(binding.clone());
            }
        }
    }
    let result = infer_local(
        &world,
        entry,
        limits,
        SourceAdmissionContext {
            syntax,
            diagnostics,
            recovered_headers,
            parent: parent.as_ref(),
            failure: parent_failure,
            missing_parent,
            retain_failed_declarations,
        },
        conversions,
        validation,
    );
    active.remove(entry);
    result
}
