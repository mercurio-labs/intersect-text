//! Handwritten ordinary-source frontend. The original compilation is authority;
//! generated parameter programs only feed the existing shared compiler.
use super::*;
use crate::package::{BundleCompilation, CompilationSourcePolicy, Package};
use intersect_model::definitions::generic_types::RuntimeType;
use std::cell::RefCell;

// The public authored validator returns its primary diagnostic. Keep any
// related diagnostics in this compilation until the package returns its report.
fn save_admission_diagnostics<T>(
    result: AdmissionResult<T>,
    related: &RefCell<Vec<Diagnostic>>,
) -> Result<()> {
    result.map(|_| ()).map_err(|failure| {
        let (primary, diagnostics) = failure.into_parts();
        related.replace(diagnostics);
        primary
    })
}

fn append_admission_diagnostics(
    mut errors: Vec<Diagnostic>,
    related: &RefCell<Vec<Diagnostic>>,
) -> Vec<Diagnostic> {
    errors.extend(related.take());
    errors
}

/// Compile exact ordinary inputs with the shared model compiler and the installed
/// Xtext parameter frontend. Earlier profiles retain their original contracts.
pub fn compile(
    compilation: BundleCompilation,
    profile: grammar::Profile,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_source_policy(
        compilation,
        profile,
        CompilationSourcePolicy::default(),
        CompilationSourcePolicy::default(),
    )
}

/// Source admission remains bounded by an independent host ceiling. Imported
/// definitions stay sealed and ordinary inputs never become an inference recipe.
pub fn compile_with_source_policy(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_context(compilation, profile, &[], None, requested, host)
}

/// Explicit host contracts and datatype conversions are passed to the existing
/// model/behavior compiler; source metadata cannot install executable providers.
pub fn compile_with_context(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_context_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        None,
    )
}

/// Compile an imported metamodel and authored Xtext with NativeV82's
/// case-insensitive keyword policy. The same option applies to inherited rules
/// and any generated parameter specializations.
pub fn compile_with_case_insensitive_keywords(
    compilation: BundleCompilation,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_generator_options(
        compilation,
        grammar::GeneratorOptions {
            case_insensitive_keywords: true,
            ..Default::default()
        },
        settings,
        conversions,
        requested,
        host,
    )
}

/// Compile an imported metamodel and ordinary Xtext with explicit NativeV82
/// generator options. The retained package carries the selected options for replay.
pub fn compile_with_generator_options(
    compilation: BundleCompilation,
    options: grammar::GeneratorOptions,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        grammar::Profile::NativeV82,
        settings,
        conversions,
        requested,
        host,
        None,
        None,
        grammar::RecursiveFrontierOrder::Historical,
        None,
        None,
        options,
    )
}

/// Explicit compiler search only. All authored validation, source/provider
/// admission, graph, per-context fees and original limits remain shared. A
/// finite search may reach a different real witness/error; success is unproven.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_context_frontier_selected(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: Option<grammar::admission_observation::AnalysisWorkObservers<'_>>,
    order: grammar::RecursiveFrontierOrder,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    if profile != grammar::Profile::NativeV80 {
        return Err(vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Recursive frontier selection requires NativeV80",
        )]);
    }
    if order != grammar::RecursiveFrontierOrder::Historical && compilation.xtext.is_none() {
        return Err(vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Recursive frontier selection requires an authoritative ordinary Xtext source",
        )]);
    }
    compile_with_context_prefix_impl_frontier_selected(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        observation,
        None,
        order,
    )
}

/// Explicit single-pass diagnostic for a real source occurrence. Diagnostic
/// retention consumes that occurrence's original FIRST pool, so this opt-in may
/// deny earlier; it never resets the FOLLOW/recursive pools or grants admission.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_context_prefix_inspected(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: Option<grammar::admission_observation::AnalysisWorkObservers<'_>>,
    prefix: &grammar::SourcePrefixDiagnostic<'_>,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    if !matches!(
        profile,
        grammar::Profile::NativeV77
            | grammar::Profile::NativeV78
            | grammar::Profile::NativeV79
            | grammar::Profile::NativeV80
            | grammar::Profile::NativeV81
            | grammar::Profile::NativeV82
    ) {
        return Err(vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Source prefix diagnostics require an explicit source-retaining profile",
        )]);
    }
    compile_with_context_prefix_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        observation,
        Some(prefix),
    )
}
/// Resolve the runtime types ordinary compilation would select for these
/// authored sources. A host can retain the result in the compilation recipe
/// before borrowing it for inspection. Explicit type selections take priority.
pub fn resolve_materialized_types(
    compilation: &BundleCompilation,
    profile: grammar::Profile,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<Vec<RuntimeType>, Vec<Diagnostic>> {
    let entry = compilation.xtext.as_ref().ok_or_else(|| {
        vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Ordinary type resolution requires an authoritative Xtext entry",
        )]
    })?;
    let inputs = inspect_ordinary_inputs(compilation, entry, profile, requested, host)?;
    let automatic = automatic_materialized_types(
        compilation,
        profile,
        &inputs,
        conversions,
        requested.structure_bytes,
    )?;
    Ok(automatic.unwrap_or_else(|| compilation.materialized_types.clone()))
}

/// Inspect complete ordinary definitions and unmet language behavior without
/// constructing an executable Package. Parameter specialization uses the same
/// authored source validation and checked model as ordinary compilation.
#[allow(clippy::too_many_arguments)] // Existing explicit source/provider context plus borrowed original migration provenance.
pub fn prepare_with_context<'inputs>(
    compilation: &'inputs BundleCompilation,
    origin: &'inputs intersect_model::definitions::ecore_migration::BundleMigrationReport,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<crate::preparation::PreparedLanguageDefinition<'inputs>, Vec<Diagnostic>> {
    prepare_with_options(
        compilation,
        origin,
        profile,
        Default::default(),
        settings,
        conversions,
        requested,
        host,
    )
}

/// Inspect ordinary Xtext with explicit NativeV82 generator options. The same
/// settings apply to authored, inherited and specialized declarations.
#[allow(clippy::too_many_arguments)] // Match the ordinary compilation context and borrow migration provenance.
pub fn prepare_with_generator_options<'inputs>(
    compilation: &'inputs BundleCompilation,
    origin: &'inputs intersect_model::definitions::ecore_migration::BundleMigrationReport,
    options: grammar::GeneratorOptions,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<crate::preparation::PreparedLanguageDefinition<'inputs>, Vec<Diagnostic>> {
    prepare_with_options(
        compilation,
        origin,
        grammar::Profile::NativeV82,
        options,
        settings,
        conversions,
        requested,
        host,
    )
}

#[allow(clippy::too_many_arguments)]
fn prepare_with_options<'inputs>(
    compilation: &'inputs BundleCompilation,
    origin: &'inputs intersect_model::definitions::ecore_migration::BundleMigrationReport,
    profile: grammar::Profile,
    options: grammar::GeneratorOptions,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<crate::preparation::PreparedLanguageDefinition<'inputs>, Vec<Diagnostic>> {
    let entry = compilation.xtext.as_ref().ok_or_else(|| {
        vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Inspection preparation requires an authoritative Xtext entry",
        )]
    })?;
    if !profile.has_durable_documents() {
        return Err(vec![Diagnostic::at_source(
            entry,
            0,
            1,
            "Inspection preparation requires an explicit durable ordinary profile",
        )]);
    }
    let inputs = inspect_ordinary_inputs(compilation, entry, profile, requested, host)?;
    let materialized_imports = ordinary_materialized_imports(
        compilation,
        profile,
        conversions,
        requested.structure_bytes,
    )?;
    let related = RefCell::default();
    let validate = |bundle: &DefinitionBundle, entry: &SourceId, limits: SourceLimits| {
        save_admission_diagnostics(
            sources::prepare_with_materialized_imports_report(
                bundle,
                entry,
                limits,
                profile,
                conversions,
                materialized_imports.as_ref(),
            ),
            &related,
        )
    };
    let program = if inputs.requires_program {
        let prepared = sources::prepare_with_materialized_imports_report(
            &compilation.bundle,
            entry,
            inputs.limits,
            profile,
            conversions,
            materialized_imports.as_ref(),
        )
        .map_err(grammar::SourceAdmissionFailure::into_diagnostics)?;
        imported_parameter_program(&compilation.bundle, entry, inputs.limits, prepared)
            .map_err(|error| vec![error])?
    } else {
        None
    };
    compiler::prepare_bundle_with_options(
        compilation,
        origin,
        profile,
        settings,
        conversions,
        requested,
        host,
        &validate,
        program,
        options,
    )
    .map_err(|errors| append_admission_diagnostics(errors, &related))
}

#[derive(Debug)]
struct OrdinaryInputs {
    limits: SourceLimits,
    requires_program: bool,
    eobject_rule_class: bool,
}

fn inspect_ordinary_inputs<'a>(
    compilation: impl Into<crate::package::TextCompilationView<'a>>,
    entry: &SourceId,
    profile: grammar::Profile,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<OrdinaryInputs, Vec<Diagnostic>> {
    let compilation = compilation.into();
    let failure = |message: &str| vec![Diagnostic::at_source(entry, 0, 1, message)];
    if !host.admits(requested) {
        return Err(failure(
            "Requested source policy exceeds host admission limits",
        ));
    }
    compilation
        .bundle
        .validate()
        .map_err(|error| failure(&error))?;
    for source in &compilation.bundle.sources {
        let limit = match source.kind {
            SourceKind::Rcore => requested.structure_bytes,
            SourceKind::Xtext => requested.xtext_bytes,
            SourceKind::Ecore
                if profile == grammar::Profile::NativeV82
                    && compiler::is_pinned_standard_ecore(source) =>
            {
                requested.structure_bytes
            }
            SourceKind::Ecore => {
                return Err(vec![Diagnostic::at_source(
                    &source.id,
                    0,
                    source.text.len(),
                    "Migrate Ecore explicitly before ordinary compilation",
                )]);
            }
            _ => 256_000,
        };
        if source.text.len() > limit {
            return Err(vec![Diagnostic::at_source(
                &source.id,
                0,
                source.text.len(),
                "Definition size budget exceeded",
            )]);
        }
    }
    let limits = SourceLimits {
        source_bytes: if profile.has_terminal_cardinality_decisions() {
            // Per-kind checks above precede any source-world preparation. Side
            // sources have their own preexisting 256k bound, not the Xtext cap.
            requested
                .structure_bytes
                .max(requested.xtext_bytes)
                .max(256_000)
        } else {
            requested.structure_bytes.max(requested.xtext_bytes)
        },
        declarations: requested.xtext_declarations,
    };
    // Preserve the ordinary compiler path when no consumed source needs a
    // parameter program; declaration libraries need no inferred-model context.
    let mut pending = vec![entry.clone()];
    let mut visited = BTreeSet::new();
    let mut requires_program = false;
    let mut eobject_rule_class = false;
    while let Some(id) = pending.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        let source = compilation
            .bundle
            .source(&id)
            .map_err(|error| failure(&error))?;
        if source.kind != SourceKind::Xtext {
            continue;
        }
        let syntax = match syntax::parse(source, limits) {
            Ok(syntax) => syntax,
            Err(error) => {
                if profile == grammar::Profile::NativeV82
                    && let Err(report) = sources::prepare_with_materialized_imports_report(
                        compilation.bundle,
                        entry,
                        limits,
                        profile,
                        None,
                        None,
                    )
                {
                    let diagnostics = report.into_diagnostics();
                    // Recovery can select a different span than strict parsing
                    // for the same authored source.
                    if diagnostics.iter().any(|issue| {
                        matches!(
                            issue.origin.as_deref(),
                            Some(intersect_model::definitions::schema::DiagnosticOrigin::Source {
                                source: authored, ..
                            }) if authored == &id
                        )
                    }) {
                        return Err(diagnostics);
                    }
                }
                return Err(vec![error]);
            }
        };
        requires_program |= parameter_program::requires(&syntax);
        if profile == grammar::Profile::NativeV82 && !eobject_rule_class {
            eobject_rule_class = syntax.rules.iter().any(|rule| {
                matches!(rule.value.kind, RuleKind::Parser | RuleKind::Fragment)
                    && rule.value.return_type.as_ref().is_some_and(|target| {
                        let (alias, name) =
                            target.value.split_once("::").unwrap_or(("", &target.value));
                        name == "EObject"
                            && syntax.metamodels.iter().any(|model| {
                                model.value.generated_name.is_none()
                                    && model.value.alias.as_ref().map_or("", |a| a.value.as_str())
                                        == alias
                                    && model
                                        .value
                                        .uri
                                        .value
                                        .to_scalar_string()
                                        .is_ok_and(|uri| uri == ECORE)
                            })
                    })
            });
        }
        pending.extend(source.dependencies.iter().cloned());
    }
    Ok(OrdinaryInputs {
        limits,
        requires_program,
        eobject_rule_class,
    })
}

fn imported_parameter_program(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    prepared: PreparedInference,
) -> std::result::Result<Option<parameter_program::Program>, Diagnostic> {
    let PreparedInference::Library(library) = prepared else {
        return Err(Diagnostic::at_source(
            entry,
            0,
            1,
            "Ordinary compilation requires imported metamodels; use the inference frontend for generate declarations",
        ));
    };
    parameter_program::prepare_imported(bundle, entry, &library.grammars, limits)
}

fn ordinary_materialized_imports(
    compilation: &BundleCompilation,
    profile: grammar::Profile,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    structure_bytes: usize,
) -> std::result::Result<Option<intersect_model::definitions::schema::Schema>, Vec<Diagnostic>> {
    Ok(
        if profile == grammar::Profile::NativeV82 && !compilation.materialized_types.is_empty() {
            Some(
                crate::inference::prepare_deferred_opaque_schema(
                    intersect_model::definitions::model_definition::StructureSelection {
                        bundle: &compilation.bundle,
                        entry: &compilation.ecore,
                        namespace: &compilation.namespace,
                        materialized_types: &compilation.materialized_types,
                    },
                    conversions,
                    intersect_model::definitions::ecore::ParseLimits {
                        source_bytes: structure_bytes,
                    },
                )
                .map_err(|error| {
                    vec![Diagnostic::from_span(error.span.clone(), error.to_string())]
                })?,
            )
        } else {
            None
        },
    )
}

fn automatic_materialized_types(
    compilation: &BundleCompilation,
    profile: grammar::Profile,
    inputs: &OrdinaryInputs,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    structure_bytes: usize,
) -> std::result::Result<Option<Vec<RuntimeType>>, Vec<Diagnostic>> {
    // An authored Rcore cross-package type uses the external keyword. Only
    // resolved signatures in the selected model can authorize materialization.
    if profile != grammar::Profile::NativeV82
        || !compilation.materialized_types.is_empty()
        || (!inputs.eobject_rule_class
            && !compilation
                .bundle
                .sources
                .iter()
                .any(|source| source.kind == SourceKind::Rcore && source.text.contains("external")))
    {
        return Ok(None);
    }
    generic_imports::ordinary_eobject_types(
        &compilation.bundle,
        &compilation.ecore,
        &compilation.namespace,
        conversions,
        intersect_model::definitions::ecore::ParseLimits {
            source_bytes: structure_bytes,
        },
        inputs.eobject_rule_class,
    )
    .map_err(|error| vec![Diagnostic::at_source(&compilation.ecore, 0, 1, error)])
}

#[cfg(test)]
mod source_admission_tests {
    use super::*;

    #[test]
    fn ordinary_admission_checks_the_pinned_ecore_revision_and_size() {
        let model = DefinitionSource::new("memory:/fixture.rcore", SourceKind::Rcore, "");
        let syntax = DefinitionSource::new(
            "memory:/Fixture.xtext",
            SourceKind::Xtext,
            "grammar Fixture\nRoot: 'root';",
        );
        let standard = intersect_model::definitions::compiler::standard_datatype_source();
        let input = |library| BundleCompilation {
            bundle: DefinitionBundle {
                version: 1,
                sources: vec![model.clone(), syntax.clone(), library],
                namespaces: vec![],
            },
            materialized_types: vec![],
            ecore: model.id.clone(),
            namespace: "urn:fixture".into(),
            xtext: Some(syntax.id.clone()),
            rcore_behavior: model.id.clone(),
        };
        let host = CompilationSourcePolicy::default();
        let check = |library, profile, requested| {
            inspect_ordinary_inputs(&input(library), &syntax.id, profile, requested, host)
        };
        assert!(check(standard.clone(), grammar::Profile::NativeV82, host).is_ok());
        let legacy = check(standard.clone(), grammar::Profile::NativeV81, host).unwrap_err();
        assert_eq!(
            legacy[0].message,
            "Migrate Ecore explicitly before ordinary compilation"
        );
        let modified = DefinitionSource::new(
            &standard.id.uri,
            SourceKind::Ecore,
            format!("{}\n", standard.text),
        );
        let invalid = check(modified, grammar::Profile::NativeV82, host).unwrap_err();
        assert_eq!(invalid[0].message, legacy[0].message);
        let limited = check(
            standard.clone(),
            grammar::Profile::NativeV82,
            CompilationSourcePolicy {
                structure_bytes: standard.text.len() - 1,
                ..host
            },
        )
        .unwrap_err();
        assert_eq!(limited[0].message, "Definition size budget exceeded");
        assert_eq!(limited[0].source, standard.id.uri);
    }
}

/// Observe the first returned grammar-analysis phase without changing admission.
/// The initial observation scope covers ordinary, unparameterized durable profiles.
/// Other frontends preserve their result and report explicit missing coverage.
#[allow(clippy::too_many_arguments)] // Existing provider/source contract plus a separate in-process observation adapter.
pub fn compile_with_context_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: &grammar::admission_observation::PredictionObservation,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    observation.reset();
    compile_with_context_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(grammar::admission_observation::AnalysisObservers::phases(observation).into()),
    )
}

/// Measure actual recursive-analysis work with separate caller-owned counters.
/// Source admission, semantic ceilings and old observer output stay unchanged.
pub fn compile_with_context_measured(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observers: grammar::admission_observation::AnalysisObservers<'_>,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    observers.reset();
    compile_with_context_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(observers.into()),
    )
}

/// Observe every charged unit of the existing V76 parser-analysis pool.
/// Earlier phase/FOLLOW pools and runtime parsing are outside this sidecar.
pub fn compile_with_context_work_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observers: grammar::admission_observation::AnalysisWorkObservers<'_>,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    observers.reset();
    compile_with_context_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(observers),
    )
}

#[allow(clippy::too_many_arguments)] // Keep the existing compilation body shared with the opt-in observer.
fn compile_with_context_impl(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: Option<grammar::admission_observation::AnalysisWorkObservers<'_>>,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_context_prefix_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        observation,
        None,
    )
}

#[allow(clippy::too_many_arguments)] // Explicit transient diagnostic; old facades pass None.
fn compile_with_context_prefix_impl(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: Option<grammar::admission_observation::AnalysisWorkObservers<'_>>,
    prefix: Option<&grammar::SourcePrefixDiagnostic<'_>>,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_context_prefix_impl_frontier_selected(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        observation,
        prefix,
        grammar::RecursiveFrontierOrder::Historical,
    )
}
#[allow(clippy::too_many_arguments)] // Same worker plus explicit transient search order.
fn compile_with_context_prefix_impl_frontier_selected(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: Option<grammar::admission_observation::AnalysisWorkObservers<'_>>,
    prefix: Option<&grammar::SourcePrefixDiagnostic<'_>>,
    order: grammar::RecursiveFrontierOrder,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        observation,
        prefix,
        order,
        None,
        None,
        Default::default(),
    )
}
#[allow(clippy::too_many_arguments)] // One transient caller-owned diagnostic; same worker.
fn compile_with_context_prefix_impl_frontier_selected_pool(
    mut compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: Option<grammar::admission_observation::AnalysisWorkObservers<'_>>,
    prefix: Option<&grammar::SourcePrefixDiagnostic<'_>>,
    order: grammar::RecursiveFrontierOrder,
    pool: Option<&grammar::admission_observation::pool_blocks::CompilerPoolDiagnostic>,
    // Explicit analysis grant; `None` keeps every existing route unchanged.
    // Only the `*_and_budget` facades pass `Some`, always with no prefix/pool
    // and the historical order.
    work_budget: Option<grammar::GrammarAnalysisWorkBudget>,
    options: grammar::GeneratorOptions,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    let configured = options != grammar::GeneratorOptions::default();
    let plain = |compilation| match work_budget {
        Some(work_budget) => compiler::compile_bundle_with_context_and_budget(
            compilation,
            profile,
            settings,
            conversions,
            requested,
            host,
            None,
            None,
            work_budget,
        ),
        None => compiler::compile_bundle_with_context(
            compilation,
            profile,
            settings,
            conversions,
            requested,
            host,
        ),
    };
    let Some(entry) = compilation.xtext.clone() else {
        if configured {
            return Err(vec![Diagnostic::new(
                "bundle",
                0,
                1,
                "Generator options require an authoritative Xtext entry",
            )]);
        }
        if let Some(observation) = observation {
            observation.not_instrumented(grammar::admission_observation::Coverage::NoXtext);
        }
        return plain(compilation);
    };
    if !profile.has_constant_guards() {
        if let Some(observation) = observation {
            observation.not_instrumented(grammar::admission_observation::Coverage::LegacyFrontend);
        }
        return plain(compilation);
    }
    let failure = |message: &str| vec![Diagnostic::at_source(&entry, 0, 1, message)];
    let inputs = inspect_ordinary_inputs(&compilation, &entry, profile, requested, host)?;
    let OrdinaryInputs {
        limits,
        requires_program,
        ..
    } = inputs;
    if order != grammar::RecursiveFrontierOrder::Historical && requires_program {
        return Err(failure(
            "Recursive frontier selection requires unchanged ordinary sources",
        ));
    }
    if pool.is_some() && requires_program {
        return Err(failure(
            "Compiler pool diagnostics require an unchanged ordinary imported grammar",
        ));
    }
    if prefix.is_some() && requires_program {
        return Err(failure(
            "Source prefix diagnostics require an unchanged ordinary imported grammar",
        ));
    }
    if let Some(types) = automatic_materialized_types(
        &compilation,
        profile,
        &inputs,
        conversions,
        requested.structure_bytes,
    )? {
        compilation.materialized_types = types;
    }
    // Authoring validation uses the same selected generic receivers as the
    // runtime grammar compiler. Resolve them from the original bundle.
    let materialized_imports = ordinary_materialized_imports(
        &compilation,
        profile,
        conversions,
        requested.structure_bytes,
    )?;
    let related = RefCell::default();
    let validate = |bundle: &DefinitionBundle, entry: &SourceId, limits: SourceLimits| {
        save_admission_diagnostics(
            sources::prepare_with_materialized_imports_report(
                bundle,
                entry,
                limits,
                profile,
                conversions,
                materialized_imports.as_ref(),
            ),
            &related,
        )
    };
    if !requires_program && profile.has_durable_documents() {
        return if configured {
            compiler::compile_bundle_with_generator_options(
                compilation,
                options,
                settings,
                conversions,
                requested,
                host,
                &validate,
                None,
            )
        } else if let Some(work_budget) = work_budget {
            compiler::compile_bundle_with_context_and_budget(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                Some(&validate),
                observation,
                work_budget,
            )
        } else if let Some(pool) = pool {
            compiler::compile_bundle_with_borrowed_authored_validation_pool_observed(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                &validate,
                observation,
                order,
                pool,
            )
        } else if order != grammar::RecursiveFrontierOrder::Historical {
            compiler::compile_bundle_with_borrowed_authored_validation_frontier_selected(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                &validate,
                observation,
                order,
            )
        } else if let Some(prefix) = prefix {
            compiler::compile_bundle_with_borrowed_authored_validation_prefix_inspected(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                &validate,
                observation,
                prefix,
            )
        } else if let Some(observation) = observation {
            compiler::compile_bundle_with_borrowed_authored_validation_work_observed(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                &validate,
                observation,
            )
        } else {
            compiler::compile_bundle_with_borrowed_authored_validation(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                &validate,
            )
        }
        .map_err(|errors| append_admission_diagnostics(errors, &related));
    }
    if let Some(observation) = observation {
        observation.not_instrumented(if requires_program {
            grammar::admission_observation::Coverage::SourceProgramFrontend
        } else {
            grammar::admission_observation::Coverage::LegacyFrontend
        });
    }
    if !requires_program && profile.has_terminal_cardinality_decisions() {
        let validate: grammar::AuthoredSourceValidation = if profile.has_durable_documents() {
            validate_document_authored_program
        } else if profile.has_scoped_hidden_tokens() {
            validate_hidden_authored_program
        } else {
            validate_cardinality_authored_program
        };
        return match work_budget {
            Some(work_budget) => compiler::compile_bundle_with_context_and_budget(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                Some(&validate),
                None,
                work_budget,
            ),
            None => compiler::compile_bundle_with_authored_source_validation(
                compilation,
                profile,
                settings,
                conversions,
                requested,
                host,
                validate,
            ),
        };
    }
    if !requires_program {
        return plain(compilation);
    }
    // Authored classification must be checked before specialization can omit or
    // rename declarations. Inference v1 continues to use its legacy policy.
    let prepared = if profile.has_durable_documents() {
        sources::prepare_with_materialized_imports_report(
            &compilation.bundle,
            &entry,
            limits,
            profile,
            conversions,
            materialized_imports.as_ref(),
        )
        .map_err(grammar::SourceAdmissionFailure::into_diagnostics)
    } else if profile.has_contextual_first_rule() {
        sources::prepare_with_profile(&compilation.bundle, &entry, limits, profile)
            .map_err(|e| vec![e])
    } else {
        sources::prepare(&compilation.bundle, &entry, limits).map_err(|e| vec![e])
    }?;
    let program = imported_parameter_program(&compilation.bundle, &entry, limits, prepared)
        .map_err(|error| vec![error])?;
    let Some(mut program) = program else {
        return if configured {
            compiler::compile_bundle_with_generator_options(
                compilation,
                options,
                settings,
                conversions,
                requested,
                host,
                &validate,
                None,
            )
        } else {
            plain(compilation)
        }
        .map_err(|errors| append_admission_diagnostics(errors, &related));
    };
    let authored = compilation
        .bundle
        .source(&entry)
        .map_err(|e| failure(&e))?
        .text
        .clone();
    let mut derived = compilation.clone();
    derived.bundle = program.bundle.clone();
    derived.xtext = Some(program.entry.clone());
    let source_program = grammar::SourceProgram {
        bindings: &program.bindings,
        producers: &program.producers,
    };
    let legacy_validator: grammar::AuthoredSourceValidation = if profile.has_scoped_hidden_tokens()
    {
        validate_hidden_authored_program
    } else if profile.has_terminal_cardinality_decisions() {
        validate_cardinality_authored_program
    } else {
        validate_authored_program
    };
    let validate_authored: Option<&grammar::AuthoredSourceValidator<'_>> =
        if profile.has_durable_documents() {
            Some(&validate)
        } else if profile.has_contextual_first_rule() {
            Some(&legacy_validator)
        } else {
            None
        };
    let mut package = compiler::compile_bundle_with_source_program_context(
        derived,
        profile,
        settings,
        conversions,
        requested,
        host,
        &source_program,
        validate_authored,
        options,
        work_budget.unwrap_or_default(),
    )
    .map_err(|errors| {
        append_admission_diagnostics(errors, &related)
            .into_iter()
            .map(|error| program.project_diagnostic(error))
            .collect::<Vec<_>>()
    })?;
    if let Some(grammar) = &mut package.grammar {
        program.attach_parameter_metadata(grammar);
    }
    for source in program.generated {
        package
            .sources
            .insert(format!("generated:xtext:{}", source.id.uri), source.text);
    }
    package.sources.insert("xtext".into(), authored);
    package.compilation = Some(compilation);
    package.xtext_inference = None;
    Ok(package)
}

/// `compile_with_context` with an explicit finite grammar-analysis work grant
/// instead of `GrammarAnalysisWorkBudget::default()`. Source/depth/storage limits
/// and routes are unchanged; `LEGACY_10K` is explicit regression scope. The
/// grant covers grammar analysis of ordinary and specialized parameter programs.
pub fn compile_with_context_and_budget(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    work_budget: grammar::GrammarAnalysisWorkBudget,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        None,
        None,
        grammar::RecursiveFrontierOrder::Historical,
        None,
        Some(work_budget),
        Default::default(),
    )
}

/// `compile_with_context_work_observed` with an explicit finite grammar-analysis
/// work grant. Observers are reset once; they never supply the grant.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_context_work_observed_and_budget(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observers: grammar::admission_observation::AnalysisWorkObservers<'_>,
    work_budget: grammar::GrammarAnalysisWorkBudget,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    observers.reset();
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(observers),
        None,
        grammar::RecursiveFrontierOrder::Historical,
        None,
        Some(work_budget),
        Default::default(),
    )
}

/// Preserve an optional retained policy while rebuilding under an explicit host
/// ceiling. `None` retains the legacy default-policy wire contract.
pub fn compile_with_optional_source_policy(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: Option<CompilationSourcePolicy>,
    host: CompilationSourcePolicy,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    let mut package = compile_with_context(
        compilation,
        profile,
        settings,
        conversions,
        requested.unwrap_or_default(),
        host,
    )?;
    package.source_policy = requested;
    Ok(package)
}

// Hardwired native callback: re-resolve the exact authored graph on every call.
// No serialized approval, function name or cached classification is consulted.
/// Fresh contextual admission for an exact original ordinary source program.
/// This is a trusted native compiler adapter, not serialized approval or an
/// executable-entry guarantee. It always resolves under explicit NativeV61.
pub fn validate_authored_program(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
) -> Result<()> {
    sources::prepare_with_profile(bundle, entry, limits, grammar::Profile::NativeV61).map(|_| ())
}

/// Fresh V63 source/type admission. Old public V61 policy remains unchanged.
pub fn validate_cardinality_authored_program(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
) -> Result<()> {
    sources::prepare_with_profile(bundle, entry, limits, grammar::Profile::NativeV63).map(|_| ())
}

/// Fresh V64 hidden-scope admission. Earlier fixed public helpers stay unchanged.
pub fn validate_hidden_authored_program(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
) -> Result<()> {
    sources::prepare_with_profile(bundle, entry, limits, grammar::Profile::NativeV64).map(|_| ())
}

/// Explicit document-profile source validation; fixed V61/V63/V64 helpers stay
/// immutable and cannot acquire new admission through a serialized context.
pub fn validate_document_authored_program(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
) -> Result<()> {
    sources::prepare_with_profile(bundle, entry, limits, grammar::Profile::NativeV65).map(|_| ())
}

/// Observe the existing Native80 compiler pool; no allowance, policy or parser
/// is installed. Source preparation and authored validation remain canonical.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_context_pool_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: grammar::admission_observation::AnalysisWorkObservers<'_>,
    pool: &grammar::admission_observation::pool_blocks::CompilerPoolDiagnostic,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    if profile != grammar::Profile::NativeV80 || compilation.xtext.is_none() {
        return Err(vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Compiler pool diagnostics require NativeV80 and an authoritative ordinary Xtext source",
        )]);
    }
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(observation),
        None,
        grammar::RecursiveFrontierOrder::BreadthFirstTransparentPorts,
        Some(pool),
        None,
        Default::default(),
    )
}

/// Explicit completed-component policy over the same Native80 compiler and
/// original pool. Only graph proofs are reused; semantic effects remain canonical.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_context_composed_ports_pool_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: grammar::admission_observation::AnalysisWorkObservers<'_>,
    pool: &grammar::admission_observation::pool_blocks::CompilerPoolDiagnostic,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    if profile != grammar::Profile::NativeV80 || compilation.xtext.is_none() {
        return Err(vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Compiler pool diagnostics require NativeV80 and an authoritative ordinary Xtext source",
        )]);
    }
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(observation),
        None,
        grammar::RecursiveFrontierOrder::BreadthFirstComposedTransparentPorts,
        Some(pool),
        None,
        Default::default(),
    )
}

/// Explicit physical full-call-prefix sharing over the same Native80 compiler
/// and original pool; all predicate/return/caller checks stay canonical.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_context_shared_call_ports_pool_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: grammar::admission_observation::AnalysisWorkObservers<'_>,
    pool: &grammar::admission_observation::pool_blocks::CompilerPoolDiagnostic,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    if profile != grammar::Profile::NativeV80 || compilation.xtext.is_none() {
        return Err(vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Compiler pool diagnostics require NativeV80 and an authoritative ordinary Xtext source",
        )]);
    }
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(observation),
        None,
        grammar::RecursiveFrontierOrder::BreadthFirstSharedCallPorts,
        Some(pool),
        None,
        Default::default(),
    )
}

/// Explicit selected frontier with the existing whole-pool diagnostic. This
/// general entry avoids adding another facade for each transient policy.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_context_frontier_pool_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    observation: grammar::admission_observation::AnalysisWorkObservers<'_>,
    order: grammar::RecursiveFrontierOrder,
    pool: &grammar::admission_observation::pool_blocks::CompilerPoolDiagnostic,
) -> std::result::Result<Package, Vec<Diagnostic>> {
    if profile != grammar::Profile::NativeV80 || compilation.xtext.is_none() {
        return Err(vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Compiler pool diagnostics require NativeV80 and an authoritative ordinary Xtext source",
        )]);
    }
    compile_with_context_prefix_impl_frontier_selected_pool(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        Some(observation),
        None,
        order,
        Some(pool),
        None,
        Default::default(),
    )
}

/// Explicit native productive-linear Full-repeat runtime admission.
/// Does not catch/retry a failed ordinary compile or grant static disjointness.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_runtime_guarded_decisions(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    compile_with_runtime_guarded_policy(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        grammar::RuntimeGuardedPolicy::LinearFullRepeats,
    )
}
/// Explicit bounded proof policy; unsupported scope/budget errors propagate.
pub fn compile_with_runtime_guarded_policy(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    compile_runtime_guarded_policy_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        policy,
        None,
    )
}
/// Observe the first returned runtime candidate error without changing proof
/// policy, result or semantic limits. Reset once before any input inspection.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_runtime_guarded_policy_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    observation: &grammar::admission_observation::PredictionObservation,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    observation.reset();
    compile_runtime_guarded_policy_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        policy,
        Some(observation),
    )
}
/// Existing bounded work/phase observers on the SAME original compiler route.
/// Reset observations once; work capture grants no semantic allowance.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_runtime_guarded_policy_work_observed(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    observation: grammar::admission_observation::AnalysisObservers<'_>,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    observation.reset();
    compile_runtime_guarded_policy_work_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        policy,
        Some(observation),
        grammar::GrammarAnalysisWorkBudget::default(),
    )
}
/// Same ordinary compiler with an explicit finite grammar-analysis work grant.
/// Source/depth/storage limits and runtime commitment policy are unchanged.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_runtime_guarded_policy_and_budget(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    work_budget: grammar::GrammarAnalysisWorkBudget,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    compile_runtime_guarded_policy_work_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        policy,
        None,
        work_budget,
    )
}

/// Reset the same observers once; the explicit policy, never the observer,
/// supplies the finite grammar-analysis grant.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_runtime_guarded_policy_work_observed_and_budget(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    observation: grammar::admission_observation::AnalysisObservers<'_>,
    work_budget: grammar::GrammarAnalysisWorkBudget,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    observation.reset();
    compile_runtime_guarded_policy_work_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        policy,
        Some(observation),
        work_budget,
    )
}
#[allow(clippy::too_many_arguments)]
fn compile_runtime_guarded_policy_impl(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    observation: Option<&grammar::admission_observation::PredictionObservation>,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    compile_runtime_guarded_policy_work_impl(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        policy,
        observation.map(grammar::admission_observation::AnalysisObservers::phases),
        grammar::GrammarAnalysisWorkBudget::default(),
    )
}
#[allow(clippy::too_many_arguments)]
fn compile_runtime_guarded_policy_work_impl(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    observation: Option<grammar::admission_observation::AnalysisObservers<'_>>,
    work_budget: grammar::GrammarAnalysisWorkBudget,
) -> std::result::Result<compiler::RuntimeGuardedCompilation, Vec<Diagnostic>> {
    let entry = compilation.xtext.as_ref().ok_or_else(|| {
        vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Runtime guarded admission requires an authoritative Xtext source",
        )]
    })?;
    if !profile.supports_guarded_runtime() {
        return Err(vec![Diagnostic::at_source(
            entry,
            0,
            1,
            "Runtime guarded admission requires NativeV80 or NativeV82",
        )]);
    }
    let inputs = inspect_ordinary_inputs(&compilation, entry, profile, requested, host)?;
    if inputs.requires_program {
        return Err(vec![Diagnostic::at_source(
            entry,
            0,
            1,
            "Runtime guarded admission requires unchanged ordinary imported sources",
        )]);
    }
    let validate = |bundle: &DefinitionBundle, entry: &SourceId, limits: SourceLimits| {
        sources::prepare_with_profile_and_conversions(bundle, entry, limits, profile, conversions)
            .map(|_| ())
    };
    compiler::compile_bundle_with_borrowed_runtime_guarded_validation_policy_and_budget(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        &validate,
        policy,
        work_budget,
        observation,
    )
}

/// Explicit DRAFT runtime preparation. Missing imported semantic providers are
/// requirements, not installed behavior. This never returns an executable Package
/// or the strict RuntimeGuardedCompilation accepted by bounded_runtime::evaluate.
#[allow(clippy::too_many_arguments)]
pub fn prepare_with_runtime_guarded_policy(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    observation: Option<&grammar::admission_observation::PredictionObservation>,
) -> std::result::Result<compiler::DraftRuntimeCompilation, Vec<Diagnostic>> {
    prepare_with_runtime_guarded_policy_and_call_depth(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        policy,
        observation,
        grammar::DEFAULT_CALL_DEPTH,
    )
}
/// `prepare_with_runtime_guarded_policy` with the prediction program's
/// combined call depth (`grammar::DEFAULT_CALL_DEPTH` unless the language's
/// nesting needs more; at most `grammar::MAX_CALL_DEPTH`).
#[allow(clippy::too_many_arguments)]
pub fn prepare_with_runtime_guarded_policy_and_call_depth(
    compilation: BundleCompilation,
    profile: grammar::Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
    policy: grammar::RuntimeGuardedPolicy,
    observation: Option<&grammar::admission_observation::PredictionObservation>,
    call_depth: usize,
) -> std::result::Result<compiler::DraftRuntimeCompilation, Vec<Diagnostic>> {
    if let Some(observation) = observation {
        observation.reset();
    }
    let entry = compilation.xtext.as_ref().ok_or_else(|| {
        vec![Diagnostic::new(
            "bundle",
            0,
            1,
            "Draft runtime preparation requires an authoritative Xtext source",
        )]
    })?;
    if !profile.supports_guarded_runtime() {
        return Err(vec![Diagnostic::at_source(
            entry,
            0,
            1,
            "Draft runtime preparation requires NativeV80 or NativeV82",
        )]);
    }
    let inputs = inspect_ordinary_inputs(&compilation, entry, profile, requested, host)?;
    if inputs.requires_program {
        return Err(vec![Diagnostic::at_source(
            entry,
            0,
            1,
            "Draft runtime preparation requires unchanged ordinary imported sources",
        )]);
    }
    let validate = |bundle: &DefinitionBundle, entry: &SourceId, limits: SourceLimits| {
        sources::prepare_with_profile_and_conversions(bundle, entry, limits, profile, conversions)
            .map(|_| ())
    };
    compiler::prepare_bundle_with_borrowed_runtime_guarded_validation_policy_and_call_depth(
        compilation,
        profile,
        settings,
        conversions,
        requested,
        host,
        &validate,
        policy,
        observation,
        call_depth,
    )
}

// Handwritten language-pack facade (step 6a). Not generated.
pub use {
    crate::preparation::SavedSourceBoundDefinition,
    crate::preparation::SourceBoundDraftRuntimeDefinition,
};

/// The arguments a fresh `prepare_with_runtime_guarded_policy_and_call_depth`
/// preparation received that a pack load must reproduce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrdinaryPackExpectation {
    /// Requested source policy; the restored one must EQUAL it (admission by
    /// the host is not enough: a smaller saved policy would load tighter).
    pub requested: CompilationSourcePolicy,
    pub policy: grammar::RuntimeGuardedPolicy,
    pub call_depth: usize,
}

/// Restore a source-bound definition from a host-built `NativeV80` language
/// pack and re-establish the ordinary-input admission a fresh preparation performs.
///
/// Order: `SourceBoundDraftRuntimeDefinition::load_host_cache(saved, host,
/// mode)`; the restored requested policy EQUALS `expected.requested`; the
/// converted selection has an Xtext entry and passes the same
/// `inspect_ordinary_inputs` a fresh preparation runs (host admission, bundle
/// validation, per-kind converted sizes, no Ecore, the Xtext closure parses
/// within the declaration limit and needs no parameter program); the
/// restored runtime admission has `expected.policy` and `expected.call_depth`.
/// In `RuntimeAdmissionLoadMode::Revalidate` the bound migration origin is also
/// replayed (`SourceBoundDraftRuntimeDefinition::replay_origin`).
///
/// Trust: the `VerifiedExecutable::load_trusted` convention (the host's own
/// output; not cryptography). Compilation and choice bindings stay trusted
/// saved data in both modes; rebuilding from sources remains the oracle.
pub fn load_from_pack(
    saved: SavedSourceBoundDefinition,
    host: CompilationSourcePolicy,
    mode: grammar::RuntimeAdmissionLoadMode,
    expected: OrdinaryPackExpectation,
) -> std::result::Result<SourceBoundDraftRuntimeDefinition, Vec<Diagnostic>> {
    load_from_pack_with_profile(saved, host, mode, expected, grammar::Profile::NativeV80)
}

/// Restore a host-built pack with an exact grammar profile chosen by the
/// host recipe. The saved profile cannot select its own admission policy.
/// All other source, origin and runtime checks match [`load_from_pack`].
pub fn load_from_pack_with_profile(
    saved: SavedSourceBoundDefinition,
    host: CompilationSourcePolicy,
    mode: grammar::RuntimeAdmissionLoadMode,
    expected: OrdinaryPackExpectation,
    profile: grammar::Profile,
) -> std::result::Result<SourceBoundDraftRuntimeDefinition, Vec<Diagnostic>> {
    let failure = |message: &str| vec![Diagnostic::new("language pack", 0, 1, message)];
    if !profile.supports_guarded_runtime() {
        return Err(failure(
            "Language pack recipe requires a guarded runtime profile",
        ));
    }
    let bound = SourceBoundDraftRuntimeDefinition::load_host_cache(saved, host, mode)?;
    if bound.requested() != expected.requested {
        return Err(failure(
            "Language pack requested source policy differs from its recipe",
        ));
    }
    {
        let definition = bound.prepare(host)?;
        if definition.grammar().map(|grammar| grammar.profile) != Some(profile) {
            return Err(failure(&format!(
                "Language pack recipe requires {profile:?}"
            )));
        }
        let selection = definition.selection();
        let entry = selection
            .xtext
            .as_ref()
            .ok_or_else(|| failure("Language pack definition has no Xtext entry"))?;
        let inputs = inspect_ordinary_inputs(selection, entry, profile, expected.requested, host)?;
        if inputs.requires_program {
            return Err(vec![Diagnostic::at_source(
                entry,
                0,
                1,
                "Draft runtime preparation requires unchanged ordinary imported sources",
            )]);
        }
        let admission = definition
            .runtime_admission()
            .ok_or_else(|| failure("Language pack definition has no runtime admission"))?;
        if admission.policy() != expected.policy {
            return Err(failure(
                "Language pack runtime-guarded policy differs from its recipe",
            ));
        }
        if admission.call_depth() != expected.call_depth {
            return Err(failure(
                "Language pack prediction call depth differs from its recipe",
            ));
        }
    }
    if mode == grammar::RuntimeAdmissionLoadMode::Revalidate {
        bound.replay_origin(host)?;
    }
    Ok(bound)
}
