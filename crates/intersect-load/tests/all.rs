use intersect_load as loader;
mod loading;

#[test]
fn exact_frozen_linker_receives_the_authored_key_and_location() {
    use intersect_model::{
        core::{
            frozen::{
                Diagnostics, FrozenError, FrozenStore, LinkError, LinkView, LinkedModel, Metamodel,
                ModelBuilder, ObjId,
            },
            storage::{self, ModelStore},
        },
        definitions::bundle::DefinitionBundle,
        frozen_scopes::RcoreScopes,
    };
    use intersect_text::{Source, StoredEvaluation, UnresolvedReference};
    use serde_json::json;
    use std::sync::Arc;

    #[derive(Clone, Copy)]
    enum SingleProxyPolicy {
        Resolved,
        Missing,
        Failure,
        Cycle,
    }
    impl loader::FrozenOccurrenceLinker for SingleProxyPolicy {
        fn link(
            &self,
            builder: ModelBuilder,
            resolve: &dyn Fn(
                loader::FrozenOccurrence<'_, '_>,
            ) -> Result<Option<ObjId>, FrozenError>,
        ) -> Result<LinkedModel, Diagnostics> {
            builder.link(&|view: &LinkView<'_>, owner, feature, spelling: &str| {
                resolve(loader::FrozenOccurrence {
                    view,
                    owner,
                    feature,
                    spelling,
                    index: None,
                })
            })
        }

        fn candidates(
            &self,
            occurrence: &loader::FrozenOccurrence<'_, '_>,
            reference: Option<&UnresolvedReference>,
        ) -> Result<Vec<ObjId>, FrozenError> {
            assert_eq!(occurrence.spelling, "😀");
            let reference = reference.unwrap();
            assert_eq!(
                reference.exact_spelling,
                Some(json!({"kind":"utf16_string","units":[55357]}))
            );
            assert_eq!((reference.start, reference.end), (4, 8));
            match self {
                Self::Resolved => Ok(vec![occurrence.view.lookup("candidate").unwrap()]),
                Self::Missing => Ok(vec![]),
                Self::Failure => Err(FrozenError::Scope("resolver failed".into())),
                Self::Cycle => {
                    assert!(matches!(
                        occurrence.view.value(occurrence.owner, occurrence.feature),
                        Err(LinkError::Cycle),
                    ));
                    Ok(vec![])
                }
            }
        }
    }

    let package = intersect_model::compile_rcore_at(
        "memory:/exact-loader.rcore",
        r#"rcore 1; package exactLoader version "1";
           metamodel "urn:exact-loader" prefix exact { class Node { ref target: Node [0,1]; } }"#,
    )
    .unwrap();
    let schema = package.schema();
    let class = schema.classes.keys().next().unwrap();
    let metamodel = Arc::new(Metamodel::freeze(schema).unwrap());
    let bundle = DefinitionBundle {
        version: 1,
        sources: vec![],
        namespaces: vec![],
    };
    let scopes = RcoreScopes::new(&metamodel, &bundle, &[]).unwrap();
    let source = Source {
        uri: "memory:/exact".into(),
        text: "use 😀".into(),
    };
    use SingleProxyPolicy::*;
    for policy in [Resolved, Missing, Failure, Cycle] {
        let resolved = matches!(policy, Resolved);
        let output = loader::load_frozen_with_occurrences(
            FrozenStore::new(metamodel.clone()),
            std::slice::from_ref(&source),
            |source, store| {
                storage::atomic(store, |store| {
                    store.create_element(schema, "owner", class, &source.uri, 0, 8)?;
                    store.create_element(schema, "candidate", class, &source.uri, 0, 3)?;
                    store.set_unresolved_reference("owner", "target", "😀", false)
                })?;
                let reference = UnresolvedReference {
                    owner: "owner".into(),
                    feature: "target".into(),
                    spelling: "😀".into(),
                    exact_spelling: Some(json!({"kind":"utf16_string","units":[55357]})),
                    target_class: class.clone(),
                    uri: source.uri.clone(),
                    start: 4,
                    end: 8,
                    index: None,
                    computed: None,
                    conversion_error: None,
                };
                Ok((
                    StoredEvaluation {
                        unresolved_references: vec![reference],
                        ..Default::default()
                    },
                    1,
                    8,
                ))
            },
            &scopes,
            &|_| {},
            &policy,
        )
        .unwrap();
        assert_eq!(output.references, 1);
        assert_eq!(output.is_clean(), resolved);
        if resolved {
            assert_eq!(output.navigation.len(), 1);
            let link = &output.navigation[0];
            assert_eq!(
                (link.start, link.end, link.target.as_str()),
                (4, 8, "candidate")
            );
        } else {
            let issue = &output.diagnostics[0];
            assert_eq!(issue.phase, loader::LoadPhase::Link);
            assert_eq!((issue.start, issue.end), (Some(4), Some(8)));
            assert_eq!(issue.code.as_deref(), Some("Unresolved"));
            assert_eq!(issue.feature.as_deref(), Some("target"));
            // What the problem is about is in fields, not only in the message.
            assert_eq!(issue.name.as_deref(), Some("😀"));
            assert_eq!(
                issue.candidates,
                (!matches!(policy, Failure)).then_some(0),
                "a lookup that failed has no count"
            );
            if matches!(policy, Cycle) {
                assert_eq!(output.diagnostics.len(), 2);
                assert_eq!(
                    output.diagnostics[1].code.as_deref(),
                    Some("ReferenceCycle")
                );
                assert_eq!(output.diagnostics[1].name.as_deref(), Some("😀"));
                assert_eq!(output.diagnostics[1].feature.as_deref(), Some("target"));
            } else {
                assert_eq!(output.diagnostics.len(), 1);
            }
            if matches!(policy, Failure) {
                assert!(issue.message.contains("resolver failed"));
            }
        }
    }
}

#[test]
fn frozen_loading_requires_a_linker_for_computed_and_exact_occurrences() {
    use intersect_model::{
        core::frozen::{FrozenStore, Metamodel},
        definitions::{bundle::DefinitionBundle, dynamic::SchemaBuilder},
        frozen_scopes::RcoreScopes,
    };
    use intersect_text::{
        Source, StoredEvaluation, UnresolvedReference, setting::ReferenceAssignment,
    };
    use std::sync::Arc;

    let mut builder = SchemaBuilder::new("computed-loader", "urn:computed-loader");
    builder.class("Doc").unwrap();
    let schema = builder.build().unwrap();
    let model = Arc::new(Metamodel::freeze(schema.as_schema()).unwrap());
    let bundle = DefinitionBundle {
        version: 1,
        sources: vec![],
        namespaces: vec![],
    };
    let scopes = RcoreScopes::new(&model, &bundle, &[]).unwrap();
    let source = Source {
        uri: "memory:computed".into(),
        text: "a".into(),
    };
    for (computed, exact_spelling, linker) in [
        (
            Some(ReferenceAssignment::Set),
            None,
            "a computed reference linker",
        ),
        (
            None,
            Some(serde_json::json!({"kind":"utf16_string", "units":[55357]})),
            "an exact-spelling reference linker",
        ),
    ] {
        let result = loader::load_frozen(
            FrozenStore::new(model.clone()),
            std::slice::from_ref(&source),
            |source, _| {
                let evaluation = StoredEvaluation {
                    unresolved_references: vec![UnresolvedReference {
                        owner: "memory:computed#0".into(),
                        feature: "computed".into(),
                        spelling: source.text.clone(),
                        exact_spelling: exact_spelling.clone(),
                        target_class: "Doc".into(),
                        uri: source.uri.clone(),
                        start: 0,
                        end: 1,
                        index: None,
                        computed,
                        conversion_error: None,
                    }],
                    ..Default::default()
                };
                Ok((evaluation, 0, 0))
            },
            &scopes,
            &|_| {},
        );
        assert_eq!(
        result.err().as_deref(),
        Some(format!("Frozen loading requires {linker} for memory:computed#0.computed at memory:computed:0..1").as_str())
    );
    }
}

#[test]
fn the_parser_s_own_problems_have_codes() {
    use intersect_load::parse_code;
    assert_eq!(
        parse_code("No viable predicted alternative"),
        Some("Syntax")
    );
    assert_eq!(
        parse_code("Unexpected trailing input"),
        Some("TrailingInput")
    );
    assert_eq!(parse_code("No viable lexical alternative"), Some("Lexical"));
    assert_eq!(parse_code("Invalid integer literal"), None);
}
