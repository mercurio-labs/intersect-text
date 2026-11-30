use intersect_model::definitions::bundle::{
    DefinitionBundle, DefinitionSource, NamespaceBinding, SourceKind,
};
use intersect_text::inference::InferenceRequest;
use intersect_text::{EvaluationLimits, Source, evaluate_with_limits, grammar::Profile};
use serde_json::json;

fn request(body: &str, target: &str) -> InferenceRequest {
    let model = DefinitionSource::new(
        "memory:/tree.rcore",
        SourceKind::Rcore,
        format!(
            r#"rcore 1;
            package tree version "1";
            metamodel "urn:assigned-action" prefix t {{
                class Expr {{}}
                class Word extends Expr {{}}
                class Number extends Expr {{}}
                class Wrap extends Expr {{ ref left: {target} [0,1] containment; }}
            }}"#,
        ),
    );
    let mut grammar = DefinitionSource::new(
        "memory:/example/Choice.xtext",
        SourceKind::Xtext,
        format!(
            r#"grammar example.Choice
            import "urn:assigned-action" as t
            Entry returns t::Expr: {body};
            Word returns t::Word: {{t::Word}} 'word';
            Number returns t::Number: {{t::Number}} 'number';
            "#,
        ),
    );
    grammar.dependencies.push(model.id.clone());
    InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            namespaces: vec![NamespaceBinding {
                namespace: "urn:assigned-action".into(),
                source: model.id.clone(),
            }],
            sources: vec![grammar, model],
        },
    }
}

pub fn probe() {
    for (body, narrow_admitted) in [
        ("Word ({t::Wrap.left=current} '+')?", true),
        ("(Word | Number) {t::Wrap.left=current} '+'", false),
        ("Word ({t::Wrap.left=current} '+')*", false),
    ] {
        for (target, admitted) in [("Word", narrow_admitted), ("Expr", true)] {
            let request = request(body, target);
            let result = request.validate_grammar(Default::default(), &[], None);
            if admitted {
                assert!(result.is_ok(), "{body} -> {target}: {result:?}");
            } else {
                let diagnostics = result.unwrap_err();
                assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
                let diagnostic = &diagnostics[0];
                assert_eq!(
                    diagnostic.message,
                    "Grammar assignment conflicts with the imported feature"
                );
                let grammar = request.bundle.source(&request.grammar).unwrap();
                assert_eq!(
                    &grammar.text[diagnostic.start..diagnostic.end],
                    "{t::Wrap.left=current}"
                );
            }
        }
    }

    let language = request("Word ({t::Wrap.left=current} '+')?", "Word")
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            None,
        )
        .map_err(|errors| format!("{errors:?}"))
        .unwrap();
    for (text, class) in [("word", "Word"), ("word+", "Wrap")] {
        let schema = &language.package().schema;
        let key = schema.language_class_key(class).unwrap();
        let word_key = schema.language_class_key("Word").unwrap();
        let response = serde_json::to_value(evaluate_with_limits(
            language.package(),
            &[Source {
                uri: "memory:/tree".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
        ))
        .unwrap();
        assert_eq!(response["diagnostics"], json!([]), "{response}");
        let elements = response["model"]["elements"].as_array().unwrap();
        assert_eq!(elements.len(), if class == "Wrap" { 2 } else { 1 });
        let owner = elements.iter().find(|row| row["class"] == key).unwrap();
        if class == "Wrap" {
            let word = elements
                .iter()
                .find(|row| row["class"] == word_key)
                .unwrap();
            assert!(word["id"].is_string());
            assert_eq!(owner["values"]["left"].as_str(), word["id"].as_str());
        } else {
            assert!(owner["values"].get("left").is_none());
        }
    }
}

#[test]
fn imported_assigned_action_uses_the_current_object_types() {
    probe();
}
