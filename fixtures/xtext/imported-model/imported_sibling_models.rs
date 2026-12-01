//! Cross-target control for the paired Model and Text source checkouts.
use intersect_model::{
    definitions::bundle::{DefinitionBundle, DefinitionSource, SourceKind},
    migration::migrate_ecore_bundle,
};
use intersect_text::{Source, grammar::Profile, inference::InferenceRequest};
use serde_json::{Value, json};

pub fn probe() -> String {
    let catalog = DefinitionSource::new(
        "memory:/Catalog.ecore",
        SourceKind::Ecore,
        include_str!("Catalog.ecore"),
    );
    let mut product = DefinitionSource::new(
        "memory:/Product.ecore",
        SourceKind::Ecore,
        include_str!("Product.ecore"),
    );
    product.dependencies.push(catalog.id.clone());
    let terminals = DefinitionSource::new(
        "classpath:/org/eclipse/xtext/common/Terminals.xtext",
        SourceKind::Xtext,
        include_str!(
            "../../definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext"
        ),
    );
    let mut grammar = DefinitionSource::new(
        "memory:/ImportedSiblingModels.xtext",
        SourceKind::Xtext,
        include_str!("ImportedSiblingModels.xtext"),
    );
    grammar.dependencies = vec![product.id.clone(), catalog.id.clone(), terminals.id.clone()];
    let grammar_id = grammar.id.clone();
    let migration = migrate_ecore_bundle(
        DefinitionBundle {
            version: 1,
            sources: vec![catalog.clone(), product.clone(), terminals, grammar],
            namespaces: vec![],
        },
        &[
            (catalog.id, "memory:/Catalog.rcore".into()),
            (product.id, "memory:/Product.rcore".into()),
        ]
        .into(),
    )
    .unwrap();
    let bundle = migration.converted.unwrap();
    let inputs = InferenceRequest {
        version: 1,
        grammar: grammar_id,
        bundle,
    };
    inputs
        .validate_grammar(Default::default(), &[], None)
        .unwrap();
    let inferred = inputs
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            None,
        )
        .unwrap();
    let language = inferred.recompile(Default::default()).unwrap();
    let definitions = language.definitions();
    assert_eq!(definitions.entry_source.uri, "memory:/Catalog.rcore");
    assert!(
        inputs
            .bundle
            .source(&definitions.entry_source)
            .unwrap()
            .dependencies
            .is_empty()
    );
    assert_eq!(definitions.bundle, inputs.bundle);
    assert!(definitions.generated_sources.is_empty());

    let oracle: Value =
        serde_json::from_str(include_str!("ImportedSiblingModels.observations.json")).unwrap();
    let package = language.package();
    let mut all = Vec::new();
    for case in oracle["cases"].as_array().unwrap() {
        let result = intersect_text::evaluate(
            package,
            &[Source {
                uri: "memory:/example.catalog".into(),
                text: case["text"].as_str().unwrap().into(),
            }],
        );
        let accepted = result.diagnostics.is_empty();
        assert_eq!(
            accepted,
            case["accepted"].as_bool().unwrap(),
            "{case}: {result:?}"
        );
        let spans: Vec<_> = result
            .diagnostics
            .iter()
            .map(|diagnostic| json!({"start": diagnostic.start, "end": diagnostic.end, "kind": "syntax"}))
            .collect();
        assert_eq!(json!(spans), case["diagnostics"], "{case}");
        if accepted {
            let elements = &result.model.elements;
            let graph: Vec<_> = elements
                .iter()
                .map(|element| {
                    let declaration = &package.schema.declarations[&element.class];
                    let class = format!("{}#//{}", declaration.namespace, declaration.name);
                    let mut values = element.values.clone();
                    if let Some(entries) = values.get_mut("entries") {
                        *entries = Value::Array(
                            entries
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|entry| {
                                    json!(
                                        elements
                                            .iter()
                                            .position(|element| Some(element.id.as_str())
                                                == entry.as_str())
                                            .unwrap()
                                    )
                                })
                                .collect(),
                        );
                    }
                    json!([class, values])
                })
                .collect();
            assert_eq!(json!(graph), case["model"], "{case}");
        }
        all.push(result);
    }
    serde_json::to_string(&all).unwrap()
}
