use intersect_model::definitions::bundle::{DefinitionBundle, DefinitionSource, SourceKind};
use intersect_text::{
    EvaluationLimits, Source,
    document::{AnalysisLimits, DocumentLanguage, DocumentServices},
    grammar::{Profile, SourceLimits},
    inference::InferenceRequest,
    linking::{LinkingContext, XtextResourceScope},
    package::{CompilationSourcePolicy, Package},
};
use serde_json::{Value, json};

pub fn probe() -> Value {
    if cfg!(feature = "protobuf-only") {
        return json!({
            "Protobuf": observe("Protobuf", include_str!("../google-protobuf-dt/Protobuf.xtext"), 0),
        });
    }
    if cfg!(feature = "persistence-only") {
        return json!({
            "Persistence": observe("Persistence", include_str!("Persistence.xtext"), 0),
        });
    }
    json!({
        "Thing": observe("Thing", include_str!("Thing.xtext"), 0),
        "Items": observe("Items", include_str!("Items.xtext"), 1),
        "Persistence": observe("Persistence", include_str!("Persistence.xtext"), 0),
    })
}

fn observe(name: &str, code: &str, row: usize) -> Value {
    use intersect_model::definitions::{
        compiler::{standard_datatype, standard_datatype_source, standard_datatype_source_id},
        conversion::{ConversionContract, ProviderId},
    };
    let standard = standard_datatype_source();
    let persistence = name == "Persistence";
    let registry = matches!(name, "Thing" | "Items").then(|| {
        let datatype = standard_datatype("EJavaObject").unwrap();
        let contract = ConversionContract {
            declarations: vec![],
            members: vec![],
            datatype: datatype.declaration().clone(),
            provider: ProviderId {
                name: "ecore.java-object-scalar".into(),
                version: "1".into(),
            },
            serializable: datatype.serializable(),
        };
        intersect_model::conversion::build_catalog_policies(
            &DefinitionBundle {
                version: 1,
                sources: vec![standard.clone()],
                namespaces: vec![],
            },
            &[contract],
            &[],
            &[],
        )
        .unwrap()
    });
    let mut grammar =
        DefinitionSource::new(format!("memory:{name}.xtext"), SourceKind::Xtext, code);
    let standard = if registry.is_some() || cfg!(feature = "explicit-ecore-source") {
        grammar.dependencies.push(standard.id.clone());
        Some(standard)
    } else {
        None
    };
    let terminals = persistence.then(|| {
        DefinitionSource::new(
            "classpath:/org/eclipse/xtext/common/Terminals.xtext",
            SourceKind::Xtext,
            include_str!("../../../definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext"),
        )
    });
    if let Some(terminals) = &terminals {
        grammar.dependencies.push(terminals.id.clone());
    }
    let request = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: standard
                .into_iter()
                .chain([grammar])
                .chain(terminals)
                .collect(),
            namespaces: vec![],
        },
    };
    let limits = SourceLimits {
        declarations: 128,
        ..Default::default()
    };
    let selected = Some(Profile::NativeV82);
    let conversions = registry.as_ref();
    let language =
        match request.compile_with_selected_profile(limits, selected, &[], conversions, None) {
            Ok(language) => language,
            Err(errors) => return json!({"admission": errors}),
        };
    let saved = serde_json::to_vec(language.package()).unwrap();
    let package: Package = serde_json::from_slice(&saved).unwrap();
    let retained = package.xtext_inference.as_ref().unwrap();
    if retained.grammar != request.grammar || json!(retained.bundle) != json!(request.bundle) {
        return json!({"archive": "Saved package changed the submitted grammar or its source bundle"});
    }
    let policy = CompilationSourcePolicy {
        xtext_declarations: limits.declarations,
        ..Default::default()
    };
    if let Some(index) = retained
        .bundle
        .sources
        .iter()
        .position(|source| &source.id == standard_datatype_source_id())
    {
        let mut changed = package.clone();
        changed.xtext_inference.as_mut().unwrap().bundle.sources[index]
            .text
            .push('\n');
        match DocumentLanguage::prepare_with_context(
            &changed,
            &[],
            conversions,
            policy,
            AnalysisLimits::workbench(),
        ) {
            Err(errors)
                if errors
                    .iter()
                    .any(|error| error.message.contains("digest mismatch")) => {}
            Err(errors) => return json!({"archive": errors}),
            Ok(_) => {
                return json!({"archive": "Saved package accepted edited Ecore bytes under the original digest"});
            }
        }
    }
    let document = match DocumentLanguage::prepare_with_context(
        &package,
        &[],
        conversions,
        policy,
        AnalysisLimits::workbench(),
    ) {
        Ok(document) => document,
        Err(errors) => return json!({"document_preparation":errors}),
    };
    let rows: Vec<Value> = serde_json::from_str(match name {
        "Persistence" => include_str!("Persistence.observations.json"),
        "Protobuf" => include_str!("../google-protobuf-dt/observations.json"),
        _ => include_str!("observations.json"),
    })
    .unwrap();
    let scope = XtextResourceScope::new(&document);
    let mut cases = Vec::new();
    for case in rows[row]["cases"].as_array().unwrap() {
        let input = [Source {
            uri: format!("memory:sample.{}", name.to_lowercase()),
            text: case["text"].as_str().unwrap().into(),
        }];
        let limits = EvaluationLimits::workbench();
        let model = conversions.map(|registry| {
            intersect_text::evaluate_with_conversions(&package, &input, limits, registry)
        });
        let mut work = intersect_model::core::query::QueryBudget::new(100_000);
        let mut linking = LinkingContext {
            resolver: &scope,
            work: &mut work,
        };
        let mut services = DocumentServices {
            conversions,
            linking: persistence.then_some(&mut linking),
            ..Default::default()
        };
        let analysis = document.analyze_sources_with_services(&input, limits, &mut services);
        let parsed = match analysis {
            Ok(analysis) => {
                let syntax: Vec<_> = analysis.snapshots[0]
                    .syntax_diagnostics()
                    .map(|d| {
                        let issue = d.unwrap().issue;
                        json!({"message": issue.message, "start": issue.range.start, "end": issue.range.end})
                    })
                    .collect();
                let objects = analysis.recovered.map(|graph| {
                    graph.objects.iter().map(|object| {
                        json!({"id": object.id(), "class": object.class(), "values": object.values()})
                    }).collect::<Vec<_>>()
                });
                json!({
                    "valid": analysis.valid_model.is_some(),
                    "model": analysis.valid_model,
                    "syntax": syntax,
                    "recovered": objects,
                    "diagnostics": analysis.diagnostics,
                })
            }
            Err(error) => json!({"error": error}),
        };
        cases.push(json!({"text": case["text"], "strict": model, "document": parsed}));
    }
    let classes = package
        .schema
        .declarations
        .iter()
        .map(|(class, d)| (class.clone(), format!("{}#//{}", d.namespace, d.name)))
        .collect::<std::collections::BTreeMap<_, _>>();
    let literals = package.schema.enumerations.values().flat_map(|enumeration| {
        enumeration.literals().iter().map(|literal| {
            let value = intersect_model::definitions::enums::EnumValue::Enum {
                enumeration: enumeration.declaration().clone(),
                literal: literal.declaration.clone(),
            };
            (value, json!({"name": literal.name, "literal": literal.spelling(), "value": literal.value}))
        })
    }).collect::<Vec<_>>();
    json!({"cases": cases, "declarations": limits.declarations, "classes": classes, "literals": literals})
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn projection() -> u64 {
    static BYTES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let bytes = BYTES.get_or_init(|| serde_json::to_vec(&probe()).unwrap());
    ((bytes.len() as u64) << 32) | bytes.as_ptr() as u64
}
