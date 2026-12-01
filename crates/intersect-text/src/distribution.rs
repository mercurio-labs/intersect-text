//! Language-owned ordinary/inferred archive compilation over one manifest verifier.
use crate::package::{BundleCompilation, CompilationSourcePolicy, Package, XtextInferenceInputs};
#[path = "distribution_ordinary.rs"]
pub mod ordinary;
use crate::grammar::{GeneratorOptions, Profile};
use crate::inference::InferenceRequest;
pub use ordinary::*;
use std::collections::BTreeMap;
/// Identity of the installed language-owned inference frontend. This descriptor installs no executable code.
pub fn inference_compiler_identity() -> CompilerIdentity {
    Frontend.identity()
}
struct Frontend;
impl XtextInferenceFrontend for Frontend {
    fn identity(&self) -> CompilerIdentity {
        CompilerIdentity {
            name: "intersect-text".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }
    }
    fn profile(&self) -> Profile {
        Profile::NativeV56
    }
    fn supports_profile(&self, profile: Profile) -> bool {
        matches!(
            profile,
            Profile::NativeV56 | Profile::NativeV57 | Profile::NativeV82
        )
    }
    fn compile(
        &self,
        inputs: &XtextInferenceInputs,
        requested: CompilationSourcePolicy,
        host: CompilationSourcePolicy,
    ) -> Result<Package, String> {
        crate::replay::compile_inputs_with_source_policy(inputs, requested, host).map_err(
            |diagnostics| format!("Cannot compile inferred archive sources: {diagnostics:?}"),
        )
    }
}
struct InferenceContextFrontend<'a> {
    settings: &'a [intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&'a intersect_model::definitions::conversion::ConversionRegistry<'a>>,
}
impl XtextInferenceFrontend for InferenceContextFrontend<'_> {
    fn identity(&self) -> CompilerIdentity {
        Frontend.identity()
    }
    fn profile(&self) -> Profile {
        Frontend.profile()
    }
    fn supports_profile(&self, profile: Profile) -> bool {
        Frontend.supports_profile(profile)
    }
    fn compile(
        &self,
        inputs: &XtextInferenceInputs,
        requested: CompilationSourcePolicy,
        host: CompilationSourcePolicy,
    ) -> Result<Package, String> {
        crate::replay::compile_inputs_with_context(
            inputs,
            requested,
            host,
            self.settings,
            self.conversions,
        )
        .map_err(|diagnostics| format!("Cannot compile inferred archive sources: {diagnostics:?}"))
    }
}
/// Package original inference sources using explicitly installed provider context.
/// Archives retain contracts and exact behavior selections, never executable providers.
pub fn build_inferred_with_context(
    inputs: XtextInferenceInputs,
    metadata: PackageMetadata,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    build_inferred_with_frontend(
        inputs,
        metadata,
        requested,
        host,
        &InferenceContextFrontend {
            settings,
            conversions,
        },
    )
}
/// Rebuild an inferred source request and package the original inputs.
pub fn build_inferred(
    inputs: InferenceRequest,
    metadata: PackageMetadata,
) -> Result<Distribution, String> {
    build_inferred_with_source_policy(
        inputs,
        metadata,
        CompilationSourcePolicy::default(),
        CompilationSourcePolicy::default(),
    )
}
pub fn build_inferred_with_source_policy(
    inputs: InferenceRequest,
    metadata: PackageMetadata,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    build_inferred_with_frontend(
        XtextInferenceInputs {
            profile: None,
            case_insensitive_keywords: false,
            parser_backtracking: false,
            parser_lookahead: None,
            version: inputs.version,
            bundle: inputs.bundle,
            grammar: inputs.grammar,
            behavior: None,
        },
        metadata,
        requested,
        host,
        &Frontend,
    )
}
/// Both source producers select explicitly installed frontends. Legacy ordinary
/// archives retain their exact model compiler identity and payload bytes.
pub fn import_files(files: BTreeMap<String, String>) -> Result<Distribution, String> {
    import_files_with_source_policy(files, CompilationSourcePolicy::default())
}
pub fn import_files_with_source_policy(
    files: BTreeMap<String, String>,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    import_files_with_settings_and_source_policy(files, &[], host)
}
pub fn import_files_with_settings_and_source_policy(
    files: BTreeMap<String, String>,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    import_files_with_context(files, settings, None, host)
}

struct OrdinaryFrontend<'a> {
    conversions: Option<&'a intersect_model::definitions::conversion::ConversionRegistry<'a>>,
}
impl BundleCompilationFrontend for OrdinaryFrontend<'_> {
    fn compile(
        &self,
        inputs: &BundleCompilation,
        profile: Profile,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        requested: Option<CompilationSourcePolicy>,
        host: CompilationSourcePolicy,
    ) -> Result<CompiledBundle, String> {
        let package = crate::ordinary::compile_with_optional_source_policy(
            inputs.clone(),
            profile,
            settings,
            self.conversions,
            requested,
            host,
        )
        .map_err(|errors| format!("Cannot compile ordinary archive sources: {errors:?}"))?;
        // Only fresh compilation output determines the compiler identity. Never
        // inspect an archived Package to select authority or executable code.
        let specialized = package
            .sources
            .keys()
            .any(|k| k.starts_with("generated:xtext:"));
        Ok(CompiledBundle {
            package,
            compiler: if specialized {
                Frontend.identity()
            } else {
                model_compiler_identity()
            },
        })
    }
    fn compile_with_case_insensitive_keywords(
        &self,
        inputs: &BundleCompilation,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        requested: Option<CompilationSourcePolicy>,
        host: CompilationSourcePolicy,
    ) -> Result<CompiledBundle, String> {
        compile_case_insensitive_bundle(inputs, settings, self.conversions, requested, host)
    }

    fn compile_with_generator_options(
        &self,
        inputs: &BundleCompilation,
        options: GeneratorOptions,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        requested: Option<CompilationSourcePolicy>,
        host: CompilationSourcePolicy,
    ) -> Result<CompiledBundle, String> {
        compile_configured_bundle(inputs, options, settings, self.conversions, requested, host)
    }
}
/// Compile a NativeV82 archive recipe with case-insensitive parser keywords.
pub fn compile_case_insensitive_bundle(
    inputs: &BundleCompilation,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: Option<CompilationSourcePolicy>,
    host: CompilationSourcePolicy,
) -> Result<CompiledBundle, String> {
    compile_configured_bundle(
        inputs,
        GeneratorOptions {
            case_insensitive_keywords: true,
            ..Default::default()
        },
        settings,
        conversions,
        requested,
        host,
    )
}

/// Compile a NativeV82 archive recipe with the selected generator options.
pub fn compile_configured_bundle(
    inputs: &BundleCompilation,
    options: GeneratorOptions,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: Option<CompilationSourcePolicy>,
    host: CompilationSourcePolicy,
) -> Result<CompiledBundle, String> {
    if options == GeneratorOptions::default() {
        return compile_bundle_with_context(
            inputs,
            Profile::NativeV82,
            settings,
            conversions,
            requested,
            host,
        );
    }
    let mut package = crate::ordinary::compile_with_generator_options(
        inputs.clone(),
        options,
        settings,
        conversions,
        requested.unwrap_or_default(),
        host,
    )
    .map_err(|errors| format!("Cannot compile ordinary archive sources: {errors:?}"))?;
    package.source_policy = requested;
    Ok(CompiledBundle {
        package,
        compiler: Frontend.identity(),
    })
}

/// Archive exact ordinary sources and the NativeV82 keyword case option.
pub fn build_bundle_with_case_insensitive_keywords(
    inputs: BundleCompilation,
    metadata: PackageMetadata,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    build_bundle_with_generator_options(
        inputs,
        metadata,
        GeneratorOptions {
            case_insensitive_keywords: true,
            ..Default::default()
        },
        settings,
        conversions,
        requested,
        host,
    )
}

/// Archive ordinary NativeV82 sources and the selected generator options.
pub fn build_bundle_with_generator_options(
    inputs: BundleCompilation,
    metadata: PackageMetadata,
    options: GeneratorOptions,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    ordinary::build_bundle_with_options(
        inputs,
        metadata,
        Profile::NativeV82,
        settings,
        Some(requested),
        host,
        &OrdinaryFrontend { conversions },
        options,
    )
}
pub fn build_bundle_with_profile(
    inputs: BundleCompilation,
    metadata: PackageMetadata,
    profile: Profile,
) -> Result<Distribution, String> {
    build_bundle_with_context(
        inputs,
        metadata,
        profile,
        &[],
        None,
        None,
        CompilationSourcePolicy::default(),
    )
}
pub fn build_bundle_with_source_policy(
    inputs: BundleCompilation,
    metadata: PackageMetadata,
    profile: Profile,
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    build_bundle_with_context(inputs, metadata, profile, &[], None, Some(requested), host)
}
pub fn build_bundle_with_settings_and_source_policy(
    inputs: BundleCompilation,
    metadata: PackageMetadata,
    profile: Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    requested: CompilationSourcePolicy,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    build_bundle_with_context(
        inputs,
        metadata,
        profile,
        settings,
        None,
        Some(requested),
        host,
    )
}
pub fn build_bundle_with_conversions_and_profile(
    inputs: BundleCompilation,
    metadata: PackageMetadata,
    conversions: &intersect_model::definitions::conversion::ConversionRegistry<'_>,
    profile: Profile,
) -> Result<Distribution, String> {
    build_bundle_with_context(
        inputs,
        metadata,
        profile,
        &[],
        Some(conversions),
        None,
        CompilationSourcePolicy::default(),
    )
}
/// Compile source inputs through the installed ordinary frontend with caller-owned context.
/// This shares fresh compiler identity selection with archive export/import.
pub fn compile_bundle_with_context(
    inputs: &BundleCompilation,
    profile: Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: Option<CompilationSourcePolicy>,
    host: CompilationSourcePolicy,
) -> Result<CompiledBundle, String> {
    OrdinaryFrontend { conversions }.compile(inputs, profile, settings, requested, host)
}
/// Provider registries are caller-selected; archives retain only their contracts.
pub fn build_bundle_with_context(
    inputs: BundleCompilation,
    metadata: PackageMetadata,
    profile: Profile,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    requested: Option<CompilationSourcePolicy>,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    build_bundle_with_frontend(
        inputs,
        metadata,
        profile,
        settings,
        requested,
        host,
        &OrdinaryFrontend { conversions },
    )
}
/// Rebuild ordinary sources with explicit contracts/providers through the same
/// inventory, identity, runtime and full cached-IR verifier as inferred sources.
pub fn import_files_with_context(
    files: BTreeMap<String, String>,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    host: CompilationSourcePolicy,
) -> Result<Distribution, String> {
    import_files_with_frontends(
        files,
        settings,
        host,
        Some(&InferenceContextFrontend {
            settings,
            conversions,
        }),
        Some(&OrdinaryFrontend { conversions }),
    )
}

/// Verify an archive and retain its execution files and declarations, if present.
/// Callers select and prepare engines separately from archive verification.
pub fn import_archive(files: BTreeMap<String, String>) -> Result<LanguageArchive, String> {
    import_archive_with_context(files, &[], None, CompilationSourcePolicy::default())
}

/// Verify an archive with independently installed contracts and providers while
/// retaining format-3 execution metadata for an execution-aware consumer.
pub fn import_archive_with_context(
    files: BTreeMap<String, String>,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    host: CompilationSourcePolicy,
) -> Result<LanguageArchive, String> {
    ordinary::import_archive_with_frontends(
        files,
        settings,
        host,
        Some(&InferenceContextFrontend {
            settings,
            conversions,
        }),
        Some(&OrdinaryFrontend { conversions }),
    )
}
