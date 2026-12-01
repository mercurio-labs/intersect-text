#[path = "../imported-assignment-v66/reference_occurrences.rs"]
mod reference_occurrences;

use std::sync::Arc;

use intersect_model::core::{frozen::FrozenStore, query::QueryBudget};
use intersect_model::definitions::{
    bundle::{DefinitionBundle, DefinitionSource, SourceKind},
    compiler::{standard_datatype, standard_datatype_source},
    conversion::{
        ConversionContract, ConversionProvider, ConversionRegistry, InvocationContext, ProviderId,
    },
    ecore::ParseLimits,
    pack::{
        LanguagePack, PackBuilder, PackHeader, PackHook, PackPart, PackRecipe, PackSectionFlags,
        canonical_digest,
    },
    scalars::Builtin,
};
use intersect_text::document::{AnalysisLimits, DocumentLanguage, DocumentServices};
use intersect_text::{
    EvaluationLimits, Source, grammar::Profile, ordinary, package::BundleCompilation,
};
use intersect_text::{
    draft::{DraftLanguage, GrammarPolicy, OpenDraftCapability},
    grammar::{RuntimeAdmissionLoadMode, RuntimeGuardedPolicy},
    ordinary::{OrdinaryPackExpectation, SourceBoundDraftRuntimeDefinition},
    package::CompilationSourcePolicy,
    preparation::SharedDraftRuntimeLanguageDefinition,
};
use serde_json::{Value, json};

pub fn replay() -> Vec<Value> {
    let mut result = Vec::new();
    let standard = standard_datatype_source();
    let datatype = standard_datatype("EJavaObject").unwrap();
    let contract = ConversionContract {
        declarations: vec![],
        members: vec![],
        datatype: datatype.declaration().clone(),
        serializable: datatype.serializable(),
        provider: ProviderId {
            name: "ecore.java-object-scalar".into(),
            version: "1".into(),
        },
    };
    let model_file = |filename: &str| match filename {
        "combined-observations.json" => include_str!("combined-observations.json"),
        "combined.ecore" => include_str!("combined.ecore"),
        "int.ecore" => include_str!("int.ecore"),
        "mixed-branches-observations.json" => include_str!("mixed-branches-observations.json"),
        "object.ecore" => include_str!("object.ecore"),
        "observations.json" => include_str!("observations.json"),
        _ => panic!("Unknown input {filename}"),
    };
    for filename in [
        "observations.json",
        "mixed-branches-observations.json",
        "combined-observations.json",
    ] {
        let rows: Vec<Value> = serde_json::from_str(&model_file(filename)).unwrap();
        for row in rows {
            let namespace = "urn:intersect:xtext:mini-kerml:terminal-spellings:1";
            let model = DefinitionSource::new(
                "memory:model.ecore",
                SourceKind::Ecore,
                model_file(row["metamodel"].as_str().unwrap_or(
                    if filename.starts_with("combined") {
                        "combined.ecore"
                    } else {
                        "object.ecore"
                    },
                )),
            );
            let mut common = DefinitionSource::new(
                "classpath:/org/eclipse/xtext/common/Terminals.xtext",
                SourceKind::Xtext,
                include_str!(
                    "../../definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext"
                ),
            );
            common.dependencies.push(model.id.clone());
            let mut grammar = DefinitionSource::new(
                format!("memory:{}", row["grammar"].as_str().unwrap()),
                SourceKind::Xtext,
                row["source"].as_str().unwrap(),
            );
            grammar
                .dependencies
                .extend([model.id.clone(), common.id.clone()]);
            let mut behavior = DefinitionSource::new(
                "memory:behavior.rcore",
                SourceKind::RcoreBehavior,
                "rcore 1; package emptyRules version \"1\";",
            );
            behavior.dependencies.push(model.id.clone());
            let compilation = BundleCompilation {
                bundle: DefinitionBundle {
                    version: 1,
                    sources: vec![model.clone(), common, grammar.clone(), behavior.clone()],
                    namespaces: vec![],
                },
                namespace: namespace.into(),
                ecore: model.id.clone(),
                xtext: Some(grammar.id),
                rcore_behavior: behavior.id,
                materialized_types: vec![],
            };
            let migration = intersect_model::migration::migrate_ecore_bundle_completed_with_limits(
                compilation.bundle.clone(),
                &[(model.id, "memory:model.rcore".into())].into(),
                ParseLimits::default(),
            )
            .unwrap();
            let mapped =
                intersect_text::migration::remap_compilation(migration.report(), &compilation)
                    .unwrap();
            let registry = intersect_model::conversion::build_catalog_policies(
                &DefinitionBundle {
                    version: 1,
                    sources: vec![standard.clone()],
                    namespaces: vec![],
                },
                std::slice::from_ref(&contract),
                &[],
                &[],
            )
            .unwrap();
            let provider_claims = [
                Builtin::EString,
                Builtin::EInt,
                Builtin::ELong,
                Builtin::EBoolean,
            ]
            .map(|codec| registry.supports_scalar_conversion(&datatype, codec));
            let mut provider_pairs = Vec::new();
            for node in row["cases"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|case| case["model"].as_array().into_iter().flatten())
            {
                let observed = &node["values"]["data"];
                let Some(class) = observed["instance_class"].as_str() else {
                    continue;
                };
                let codec = match class {
                    "java.lang.String" => Builtin::EString,
                    "java.lang.Integer" => Builtin::EInt,
                    "java.lang.Long" => Builtin::ELong,
                    "java.lang.Boolean" => Builtin::EBoolean,
                    _ => panic!("Unrecognized oracle scalar {class}"),
                };
                let raw = &observed["value"];
                let input = if codec == Builtin::ELong {
                    codec.parse(&raw.to_string()).unwrap()
                } else {
                    raw.clone()
                };
                let converted = registry.convert_scalar(&datatype, codec, &input).unwrap();
                provider_pairs.push(json!({"oracle": observed["lexical"], "converted": converted}));
            }
            let absent = ordinary::compile(mapped.clone(), Profile::NativeV82)
                .err()
                .map(|errors| {
                    errors
                        .into_iter()
                        .map(|error| error.message)
                        .collect::<Vec<_>>()
                });
            match ordinary::compile_with_context(mapped, Profile::NativeV82, &[], Some(&registry), Default::default(), Default::default()) {
                Ok(package) => {
                    let saved = serde_json::to_vec(&package).unwrap();
                    let package = serde_json::from_slice(&saved).unwrap();
                    if row["java_object_projection"] == true {
                        assert!(DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench()).is_err());
                    }
                    let document = DocumentLanguage::prepare_with_context(&package, &[], Some(&registry), Default::default(), AnalysisLimits::workbench())
                        .unwrap_or_else(|errors| panic!("{} {errors:?}", row["grammar"]));
                    let cases = row["cases"].as_array().unwrap().iter().map(|case| {
                        let input = [Source { uri: "memory:model".into(), text: case["text"].as_str().unwrap().into() }];
                        let result = intersect_text::evaluate_with_conversions(&package, &input, EvaluationLimits::workbench(), &registry);
                        let strict_unique_reference = result.model.validate_with_conversions(&package.schema, &registry)
                            .err().is_some_and(|error| error == "Duplicate value: Model.refs");
                        let analysis = document.analyze_sources_with_services(
                            &input, EvaluationLimits::workbench(),
                            &mut DocumentServices { conversions: Some(&registry), ..Default::default() },
                        );
                        let document = match analysis {
                            Ok(analysis) => {
                                let snapshot = &analysis.snapshots[0];
                                let syntax: Vec<_> = snapshot.syntax_diagnostics().map(|diagnostic| {
                                    let issue = diagnostic.unwrap().issue;
                                    json!({"message": issue.message, "start": issue.range.start, "end": issue.range.end})
                                }).collect();
                                let recovered = analysis.recovered.as_ref().map(|graph| graph.objects.iter().map(|object|
                                    json!({"id":object.id(),"class":object.class(),"values":object.values()})
                                ).collect::<Vec<_>>());
                                let stage = snapshot.parse_stage();
                                let raw_accepted = matches!(stage.returned, Some(intersect_text::entry::EntryValue::Object(_)))
                                    && syntax.is_empty() && snapshot.lexical_issues().is_empty();
                                json!({"valid":analysis.valid_model.is_some(),"syntax":syntax,"recovered":recovered,
                                       "raw_accepted":raw_accepted,"occurrences":stage.references})
                            }
                            Err(error) => json!({"error":error}),
                        };
                        json!({"text":case["text"],"accepted":result.diagnostics.is_empty(),"errors":result.diagnostics,"model":result.model,"document":document,"strict_unique_reference":strict_unique_reference})
                    }).collect::<Vec<_>>();
                    result.push(json!({"grammar":row["grammar"],"unsupported_without_provider":absent,"provider_scalar_support":provider_claims,"provider_pairs":provider_pairs,"cases":cases}));
                }
                Err(errors) => result.push(json!({"grammar":row["grammar"],"unsupported_without_provider":absent,"provider_scalar_support":provider_claims,"provider_pairs":provider_pairs,"errors":errors.into_iter().map(|error|error.message).collect::<Vec<_>>()})),
            }
        }
    }
    result.push(
        json!({"grammar":"guarded cache control","guarded":guarded_control(&standard, &contract)}),
    );
    result.push(
        json!({"grammar":"reference occurrence control","cases":reference_occurrences::replay()}),
    );
    result
}

fn guarded_control(standard: &DefinitionSource, contract: &ConversionContract) -> Value {
    let model = DefinitionSource::new(
        "memory:guarded.ecore",
        SourceKind::Ecore,
        include_str!("guarded.ecore"),
    );
    let mut grammar = DefinitionSource::new(
        "memory:GuardedAssignment.xtext",
        SourceKind::Xtext,
        include_str!("GuardedAssignment.xtext"),
    );
    grammar.dependencies.push(model.id.clone());
    let mut behavior = DefinitionSource::new(
        "memory:guarded-behavior.rcore",
        SourceKind::RcoreBehavior,
        r#"rcore 1; package emptyRules version "1";"#,
    );
    behavior.dependencies.push(model.id.clone());
    let original = BundleCompilation {
        ecore: model.id.clone(),
        namespace: "urn:intersect:oracle:WholeIterationGate".into(),
        xtext: Some(grammar.id.clone()),
        rcore_behavior: behavior.id.clone(),
        materialized_types: vec![],
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![model.clone(), grammar, behavior],
            namespaces: vec![],
        },
    };
    let migration = intersect_model::migration::migrate_ecore_bundle_completed_with_limits(
        original.bundle.clone(),
        &[(model.id, "memory:guarded.rcore".into())].into(),
        ParseLimits::default(),
    )
    .unwrap();
    let mapped =
        intersect_text::migration::remap_compilation(migration.report(), &original).unwrap();
    let registry = intersect_model::conversion::build_catalog_policies(
        &DefinitionBundle {
            version: 1,
            sources: vec![standard.clone()],
            namespaces: vec![],
        },
        std::slice::from_ref(contract),
        &[],
        &[],
    )
    .unwrap();
    let rows: Vec<Value> = serde_json::from_str(include_str!("guarded-observations.json")).unwrap();
    let row = &rows[0];
    assert_eq!(row["source"], include_str!("GuardedAssignment.xtext"));
    guarded_replay(mapped, migration, &registry, contract, row)
}

fn guarded_replay(
    mapped: BundleCompilation,
    migration: intersect_model::migration::CompletedBundleMigration,
    registry: &intersect_model::definitions::conversion::ConversionRegistry<'_>,
    contract: &ConversionContract,
    row: &Value,
) -> Value {
    let requested = CompilationSourcePolicy::default();
    let policy = RuntimeGuardedPolicy::InputCheckedCompletionScopes;
    let grammar = row["grammar"].as_str().unwrap();
    let owner = match ordinary::prepare_with_runtime_guarded_policy(
        mapped.clone(),
        Profile::NativeV82,
        &[],
        Some(registry),
        requested,
        requested,
        policy,
        None,
    ) {
        Ok(owner) => owner,
        Err(errors) => return json!({"admission_errors": errors}),
    };
    let fresh = SharedDraftRuntimeLanguageDefinition::new(Arc::new(owner))
        .bind_completed_origin(migration, requested)
        .unwrap_or_else(|errors| panic!("{grammar}: {errors:?}"));
    let saved = fresh.save().unwrap();
    let section = "program";
    let output_digest = canonical_digest(&saved).unwrap().sha256;
    let input = mapped.xtext.unwrap();
    let input_digest = input.sha256.clone();
    let compiler = intersect_text::compiler_identity();
    let bytes = PackBuilder::new(PackHeader {
        language: grammar.into(),
        recipe: PackRecipe {
            name: "intersect.fixture.typed-assignments".into(),
            version: "1".into(),
        },
        compiler: [("text".into(), compiler.into())].into(),
        recipe_constants: Default::default(),
        inputs: [("xtext".into(), input)].into(),
        parts: vec![PackPart {
            name: section.into(),
            components: vec!["text".into()],
            inputs: vec!["xtext".into()],
            depends: vec![],
            input_digest: input_digest.clone(),
            output_digest: output_digest.clone(),
        }],
        requires_hooks: if row["java_object_projection"] == true {
            vec![PackHook {
                provider: contract.provider.clone(),
                provenance: "fixture conversion".into(),
            }]
        } else {
            vec![]
        },
        depends_on: vec![],
    })
    .json_section(
        section,
        "intersect.fixture.guarded-program",
        PackSectionFlags::REQUIRED,
        &saved,
        input_digest,
        output_digest,
    )
    .build()
    .unwrap();
    let pack = LanguagePack::read(bytes).unwrap();
    assert_eq!(pack.manifest().compiler["text"], compiler);
    let recipe = OrdinaryPackExpectation {
        requested,
        policy,
        call_depth: intersect_text::grammar::DEFAULT_CALL_DEPTH,
    };
    let cases = row["cases"].as_array().unwrap();
    let expected = guarded_cases(&fresh, Some(registry), cases);
    for mode in [
        RuntimeAdmissionLoadMode::HostCache,
        RuntimeAdmissionLoadMode::Revalidate,
    ] {
        let loaded = ordinary::load_from_pack_with_profile(
            pack.section_json(section).unwrap(),
            requested,
            mode,
            recipe,
            Profile::NativeV82,
        )
        .unwrap_or_else(|errors| panic!("{grammar} {mode:?}: {errors:?}"));
        assert_eq!(
            guarded_cases(&loaded, Some(registry), cases),
            expected,
            "{grammar} {mode:?}"
        );
        let typed_case = cases
            .iter()
            .find(|case| case["model"][0]["values"]["data"]["lexical"].is_string())
            .unwrap();
        let mut different = contract.clone();
        different.provider.name = "fixture.different-scalar-converter".into();
        let different = DifferentConverter(different);
        let mut wrong_registry = ConversionRegistry::default();
        let datatype = standard_datatype("EJavaObject").unwrap();
        wrong_registry.register(&datatype, &different).unwrap();
        assert!(
            wrong_registry
                .supports_scalar_conversion(&datatype, Builtin::EInt)
                .unwrap()
        );
        for (available, message) in [
            (None, "requires the selected conversion registry"),
            (
                Some(&wrong_registry),
                "conversion differs from the admitted contract",
            ),
        ] {
            let rejected = guarded_cases(&loaded, available, std::slice::from_ref(typed_case));
            assert!(
                rejected[0].to_string().contains(message),
                "{grammar}: {rejected:?}"
            );
            assert!(
                rejected[0]["model"]["elements"]
                    .as_array()
                    .is_some_and(Vec::is_empty)
            );
        }
    }
    json!({"cases": expected})
}

struct DifferentConverter(ConversionContract);

impl ConversionProvider for DifferentConverter {
    fn contract(&self) -> &ConversionContract {
        &self.0
    }
    fn parse(&self, _: &str) -> Result<Value, String> {
        panic!("Unexpected lexical conversion")
    }
    fn format(&self, _: &Value) -> Result<String, String> {
        panic!("Unexpected formatting")
    }
    fn validate(&self, _: &Value) -> Result<(), String> {
        panic!("Unexpected validation")
    }
    fn default_value(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn supports_scalar_conversion(&self, source: Builtin) -> bool {
        source == Builtin::EInt
    }
    fn convert_scalar_observed(
        &self,
        _: Builtin,
        _: &Value,
        _: &InvocationContext<'_>,
    ) -> Result<Value, String> {
        panic!("The substituted converter must never receive the input")
    }
}

fn guarded_cases(
    bound: &SourceBoundDraftRuntimeDefinition,
    registry: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    cases: &[Value],
) -> Vec<Value> {
    let definition = bound.prepare(Default::default()).unwrap();
    let policy = GrammarPolicy::new(&definition);
    let capability = OpenDraftCapability::new(&definition, &policy).unwrap();
    let language =
        DraftLanguage::bind(&definition, &capability, AnalysisLimits::workbench()).unwrap();
    cases.iter().map(|case| {
        let source = Source { uri: "memory:model".into(), text: case["text"].as_str().unwrap().into() };
        let mut store = FrozenStore::for_schema(definition.schema()).unwrap();
        let result = language.parse_runtime_into_with_context(
            &source, EvaluationLimits::native(), None, registry, &mut store, &mut QueryBudget::new(usize::MAX),
        );
        let model = store.into_model().unwrap();
        match result {
            Ok((evaluation, pending, consumed)) => json!({"text":case["text"],"evaluation":evaluation,"pending":pending,"consumed":consumed,"model":model}),
            Err(failure) => json!({"failure":failure,"model":model}),
        }
    }).collect()
}
