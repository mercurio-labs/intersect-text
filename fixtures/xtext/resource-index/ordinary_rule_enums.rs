use intersect_model::definitions::{
    bundle::{DefinitionBundle, DefinitionSource, NamespaceBinding, SourceKind},
    generic_types::{RuntimeType, Type},
    resources::ResourceSet,
};
use intersect_text::{
    EvaluationLimits, Source,
    document::{AnalysisLimits, DocumentLanguage},
    grammar::Profile,
    ordinary,
    package::BundleCompilation,
};
use serde_json::{Value, json};

const NAMESPACE: &str = "urn:intersect:palette-oracle";

fn compile(grammar: &Value, selected: bool) -> intersect_text::package::Package {
    let model = DefinitionSource::new(
        "memory:palette.ecore",
        SourceKind::Ecore,
        include_str!("palette.ecore"),
    );
    let mut terms = DefinitionSource::new(
        "classpath:/org/eclipse/xtext/common/Terminals.xtext",
        SourceKind::Xtext,
        include_str!("Terminals.xtext"),
    );
    terms.dependencies.push(model.id.clone());
    let mut source = DefinitionSource::new(
        format!("memory:{}", grammar["grammar"].as_str().unwrap()),
        SourceKind::Xtext,
        grammar["source"].as_str().unwrap(),
    );
    source.dependencies = vec![model.id.clone(), terms.id.clone()];
    let mut behavior = DefinitionSource::new(
        "memory:palette-behavior.rcore",
        SourceKind::RcoreBehavior,
        "rcore 1; package paletteBehavior version \"1\";",
    );
    behavior.dependencies.push(model.id.clone());
    let compilation = BundleCompilation {
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![model.clone(), terms, source.clone(), behavior.clone()],
            namespaces: vec![NamespaceBinding {
                source: model.id.clone(),
                namespace: NAMESPACE.into(),
            }],
        },
        namespace: NAMESPACE.into(),
        ecore: model.id.clone(),
        xtext: Some(source.id),
        rcore_behavior: behavior.id,
        materialized_types: vec![],
    };
    let conversion = intersect_model::migration::migrate_ecore_bundle(
        compilation.bundle.clone(),
        &[(model.id, "memory:palette.rcore".into())].into(),
    )
    .unwrap();
    let mut compilation =
        intersect_text::migration::remap_compilation(&conversion, &compilation).unwrap();
    if selected {
        let resources = ResourceSet::new(&compilation.bundle).unwrap();
        compilation.materialized_types = ["Doc", "Tone"]
            .map(|name| {
                RuntimeType::new(Type::Classifier {
                    declaration: resources
                        .resolve(&compilation.ecore, &format!("{NAMESPACE}#//{name}"))
                        .unwrap(),
                    arguments: vec![],
                    raw: false,
                })
                .unwrap()
            })
            .into();
    }
    ordinary::compile(compilation, Profile::NativeV82).unwrap_or_else(|errors| {
        panic!(
            "{} (materialized={selected}): {errors:?}",
            grammar["grammar"]
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn check() -> u32 {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("ordinary-rule-enum-observations.json")).unwrap();
    let mut matched = 0;
    for grammar in cases {
        for selected in [false, true] {
            let package = compile(&grammar, selected);
            let names = package
                .schema
                .enumerations
                .values()
                .map(|e| e.name())
                .collect::<Vec<_>>();
            assert!(names.contains(&"Tone"));
            assert_eq!(names.contains(&"Unused"), !selected);
            let retained = serde_json::from_value(json!(package)).unwrap();
            let language = DocumentLanguage::prepare(
                &retained,
                Default::default(),
                AnalysisLimits::workbench(),
            )
            .unwrap();
            for case in grammar["cases"].as_array().unwrap() {
                let text = case["text"].as_str().unwrap();
                let analysis = language
                    .analyze_sources(
                        &[Source {
                            uri: "memory:input.palette".into(),
                            text: text.into(),
                        }],
                        None,
                        EvaluationLimits::workbench(),
                    )
                    .unwrap();
                assert_eq!(analysis.valid_model.is_some(), case["accepted"], "{text}");
                let project = |class: &str, values: &std::collections::BTreeMap<String, Value>| {
                    let declaration = &language.package().schema.declarations[class];
                    json!({"class": format!("{}#//{}", declaration.namespace, declaration.name), "values": values})
                };
                let observed: Vec<Value> = match analysis.valid_model {
                    Some(valid) => valid
                        .model
                        .elements
                        .iter()
                        .map(|object| project(&object.class, &object.values))
                        .collect(),
                    None => analysis
                        .recovered
                        .as_ref()
                        .unwrap()
                        .objects
                        .iter()
                        .map(|object| project(object.class(), object.values()))
                        .collect(),
                };
                assert_eq!(json!(observed), case["model"], "{text}");
                let ranges = analysis.snapshots[0]
                    .syntax_diagnostics()
                    .map(|entry| {
                        let issue = entry.unwrap().issue;
                        json!([issue.range.start, issue.range.end])
                    })
                    .collect::<Vec<_>>();
                let expected = case["syntax_diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|issue| json!([issue["utf16_start"], issue["utf16_end"]]))
                    .collect::<Vec<_>>();
                assert_eq!(ranges, expected, "{text}");
                matched += 1;
            }
        }
    }
    matched
}

fn main() {
    println!("{} ordinary rule-enum comparisons passed", check());
}
