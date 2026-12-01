use intersect_model::definitions::{
    bundle::{DefinitionBundle, DefinitionSource, SourceKind},
    ecore::ParseLimits,
};
use intersect_text::{
    EvaluationLimits, Source,
    document::{AnalysisLimits, DocumentLanguage},
    grammar::Profile,
    ordinary,
    package::BundleCompilation,
};
use serde_json::{Value, json};

pub(super) fn replay() -> Vec<Value> {
    const NS: &str = "urn:intersect:xtext:imported-unique:1";
    const GRAMMAR: &str =
        include_str!("inputs/imported_refs_default_true/audit.ImportedUnique.xtext");
    let observations: Vec<Value> =
        serde_json::from_str(include_str!("validation-addendum-v2/record.json")).unwrap();
    let mut result = Vec::new();
    for entry in observations {
        let id = entry["id"].as_str().unwrap();
        let ecore = match id {
            "imported_refs_default_true" => {
                include_str!("inputs/imported_refs_default_true/imported.ecore")
            }
            "imported_refs_explicit_true" => {
                include_str!("inputs/imported_refs_explicit_true/imported.ecore")
            }
            "imported_refs_explicit_false" => {
                include_str!("inputs/imported_refs_explicit_false/imported.ecore")
            }
            _ => panic!("Unexpected metamodel {id}"),
        };
        let model = DefinitionSource::new("memory:references.ecore", SourceKind::Ecore, ecore);
        let mut grammar =
            DefinitionSource::new("memory:ImportedUnique.xtext", SourceKind::Xtext, GRAMMAR);
        grammar.dependencies.push(model.id.clone());
        let mut behavior = DefinitionSource::new(
            "memory:references-behavior.rcore",
            SourceKind::RcoreBehavior,
            r#"rcore 1; package emptyRules version "1";"#,
        );
        behavior.dependencies.push(model.id.clone());
        let compilation = BundleCompilation {
            ecore: model.id.clone(),
            namespace: NS.into(),
            xtext: Some(grammar.id.clone()),
            rcore_behavior: behavior.id.clone(),
            materialized_types: vec![],
            bundle: DefinitionBundle {
                version: 1,
                sources: vec![model.clone(), grammar, behavior],
                namespaces: vec![],
            },
        };
        let migration = intersect_model::migration::migrate_ecore_bundle_with_limits(
            compilation.bundle.clone(),
            &[(model.id, "memory:references.rcore".into())].into(),
            ParseLimits::default(),
        )
        .unwrap();
        let compilation =
            intersect_text::migration::remap_compilation(&migration, &compilation).unwrap();
        let package = ordinary::compile(compilation, Profile::NativeV82).unwrap();
        let language =
            DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench())
                .unwrap();
        let unique = package
            .schema
            .effective_feature("Model", "refs")
            .unwrap()
            .feature
            .unique;
        for case in entry["runtime"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let sources = [Source {
                uri: "memory:references.model".into(),
                text: text.into(),
            }];
            let direct = intersect_text::evaluate_with_limits(
                &package,
                &sources,
                EvaluationLimits::workbench(),
            );
            let analysis = language
                .analyze_sources(&sources, None, EvaluationLimits::workbench())
                .unwrap();
            let valid = analysis.valid_model.is_some();
            let model = if let Some(valid) = analysis.valid_model {
                assert!(direct.diagnostics.is_empty());
                assert_eq!(valid.model, direct.model);
                json!(valid.model.elements)
            } else {
                json!(analysis.recovered.unwrap().objects.iter().map(|object|
                    json!({"id":object.id(),"class":object.class(),"values":object.values()})
                ).collect::<Vec<_>>())
            };
            result.push(json!({
                "id": id, "text": text, "valid": valid, "unique": unique, "model":model,
                "diagnostics":analysis.diagnostics,
                "generic_model_error":direct.model.validate(&package.schema).err(),
                "occurrences":analysis.snapshots[0].parse_stage().references,
            }));
        }
    }
    result
}
