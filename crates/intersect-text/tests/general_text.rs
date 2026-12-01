//! Independent languages using grammar-derived defaults, not Library adapters.
use intersect_model::definitions::bundle::{DefinitionBundle, DefinitionSource, SourceKind};
use intersect_model::{
    core::storage::{ComputedEdit, SettingEdit, SettingValues},
    definitions::{
        conversion::ProviderId,
        setting::{ComputedSettingContract, SettingOperation},
    },
    query::DerivedValues,
    setting::SourceSettingValues,
};
use intersect_text::package::{BundleCompilation, Package};
use intersect_text::setting::TextSettings;
use intersect_text::{
    EvaluationLimits, Source,
    document::{AnalysisLimits, DocumentLanguage},
    grammar::Profile,
    ordinary,
    serialization::{CanonicalSerializer, SerializationLimits},
    source_edit::SourceEditSession,
};
use serde_json::json;

fn compilation(structure: &str, grammar: &str) -> BundleCompilation {
    let model = DefinitionSource::new("memory:general.rcore", SourceKind::Rcore, structure);
    let mut text = DefinitionSource::new("memory:general.xtext", SourceKind::Xtext, grammar);
    let mut common = standard_terminals();
    common.dependencies.push(model.id.clone());
    text.dependencies = vec![model.id.clone(), common.id.clone()];
    BundleCompilation {
        materialized_types: vec![],
        ecore: model.id.clone(),
        namespace: "urn:general-text".into(),
        xtext: Some(text.id.clone()),
        rcore_behavior: model.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![model, text, common],
            namespaces: vec![],
        },
    }
}
fn standard_terminals() -> DefinitionSource {
    DefinitionSource::new(
        "classpath:/org/eclipse/xtext/common/Terminals.xtext",
        SourceKind::Xtext,
        include_str!(
            "../../../fixtures/definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext"
        ),
    )
}
fn language(structure: &str, grammar: &str) -> DocumentLanguage {
    language_with_profile(structure, grammar, Profile::NativeV80)
}
fn language_with_profile(structure: &str, grammar: &str, profile: Profile) -> DocumentLanguage {
    let package = ordinary::compile(compilation(structure, grammar), profile).unwrap();
    DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench()).unwrap()
}
const MACHINE: &str = include_str!("../../../fixtures/xtext/model-to-text/machine.rcore");
const MACHINE_TEXT: &str = include_str!("../../../fixtures/xtext/model-to-text/machine.xtext");
fn machine() -> SourceEditSession {
    SourceEditSession::new(language(MACHINE,MACHINE_TEXT), &[Source{uri:"machine.test".into(), text:"// header 😀\r\nmachine M {\r\n  state start label 'Start'; // retained\r\n  edge next start -> end;\r\n  state end final;\r\n}\r\n".into()}], EvaluationLimits::workbench()).unwrap()
}
fn named(s: &SourceEditSession, name: &str) -> String {
    s.model()
        .elements
        .iter()
        .find(|e| e.values.get("name") == Some(&json!(name)))
        .unwrap()
        .id
        .clone()
}

use intersect_model::core::{
    query::QueryBudget,
    storage::{ModelRead, Query},
};
use intersect_text::linking::{ReferenceCandidates, ReferenceRequest, UniqueNames};
struct Aliases;
impl ReferenceCandidates for Aliases {
    fn validate_definition(
        &self,
        package: intersect_text::package::TextPackageView<'_>,
    ) -> Result<(), String> {
        UniqueNames.validate_definition(package)
    }
    fn candidates(
        &self,
        store: &dyn ModelRead,
        reference: &ReferenceRequest<'_>,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        work.charge()?;
        store.query(Query::Value(
            "name",
            &json!(
                reference
                    .spelling
                    .strip_prefix("alias_")
                    .unwrap_or(reference.spelling)
            ),
        ))
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn independent_actions_references_and_alternatives_generate_without_callbacks() {
    let session = machine();
    let original = session.model().clone();
    let output = CanonicalSerializer::new(
        language(MACHINE, MACHINE_TEXT),
        EvaluationLimits::workbench(),
        Default::default(),
    )
    .serialize(&original)
    .unwrap();
    assert_eq!(output.identities.len(), original.elements.len());
    assert!(output.sources[0].text.contains("state start"));
    assert!(output.sources[0].text.contains("edge next"));
}
#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn generic_scalar_and_rename_keep_authored_order_quotes_comments_and_crlf() {
    let mut session = machine();
    let before = session.sources()[0].text.clone();
    let start = named(&session, "start");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(start.clone(), "name".into(), json!("begin"))],
        )
        .unwrap();
    let prepared = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(prepared.sources()[0].text, before.replace("start", "begin"));
    session.adopt(prepared).unwrap();
    assert_eq!(named(&session, "begin"), start);
    let p = session.plan(session.model(), Default::default()).unwrap();
    assert!(p.patches().is_empty());
}
#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn generic_subtree_creation_deletion_reordering_and_optional_fields_keep_comments() {
    let mut session = machine();
    let root = named(&session, "M");
    let start = named(&session, "start");
    let end = named(&session, "end");
    let schema = &session.package().schema;
    let mut candidate = session.model().clone();
    candidate
        .create(schema, "region", "Region", "machine.test", 0, 0)
        .unwrap();
    candidate
        .create(schema, "nested", "State", "machine.test", 0, 0)
        .unwrap();
    candidate
        .edit(
            schema,
            &[
                ("region".into(), "name".into(), json!("R")),
                ("nested".into(), "name".into(), json!("nested")),
                ("region".into(), "states".into(), json!(["nested"])),
                (root.clone(), "regions".into(), json!(["region"])),
                (root, "states".into(), json!([end, start.clone()])),
                (start.clone(), "label".into(), json!(null)),
            ],
        )
        .unwrap();
    let prepared = session.plan(&candidate, Default::default()).unwrap();
    assert!(prepared.sources()[0].text.contains("// retained"));
    assert!(prepared.sources()[0].text.contains("// header 😀"));
    session.adopt(prepared).unwrap();
    assert_eq!(named(&session, "start"), start);
    let old = session.sources()[0].text.clone();
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[("nested".into(), "label".into(), json!("Nested"))],
        )
        .unwrap();
    let prepared = session.plan(&candidate, Default::default()).unwrap();
    session.adopt(prepared).unwrap();
    assert!(session.sources()[0].text.contains("Nested"));
    assert!(old.contains("nested"));
}
#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn expression_capture_actions_and_recursive_delegation_round_trip() {
    let structure = include_str!("../../../fixtures/xtext/model-to-text/expressions.rcore");
    let grammar = include_str!("../../../fixtures/xtext/model-to-text/expressions.xtext");
    let mut session = SourceEditSession::new(
        language(structure, grammar),
        &[Source {
            uri: "calc.test".into(),
            text: "calc 01 /* left */ + (2 + 3) // end\n".into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let model = session.model().clone();
    let output = CanonicalSerializer::new(
        language(structure, grammar),
        EvaluationLimits::workbench(),
        SerializationLimits {
            steps: 1_000_000,
            output_bytes: 1_000_000,
            nesting: 128,
        },
    )
    .serialize(&model)
    .unwrap();
    assert_eq!(output.identities.len(), model.elements.len());
    let mut candidate = model.clone();
    let number = candidate
        .elements
        .iter()
        .find(|e| e.values.get("value") == Some(&json!(2)))
        .unwrap()
        .id
        .clone();
    candidate
        .edit(
            &session.package().schema,
            &[(number, "value".into(), json!(20))],
        )
        .unwrap();
    let plan = session
        .plan(
            &candidate,
            SerializationLimits {
                steps: 1_000_000,
                output_bytes: 1_000_000,
                nesting: 128,
            },
        )
        .unwrap();
    assert_eq!(
        plan.sources()[0].text,
        "calc 01 /* left */ + (20 + 3) // end\n"
    );
    session.adopt(plan).unwrap();
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn datatype_enum_and_locally_significant_fragment_round_trip() {
    let structure = include_str!("../../../fixtures/xtext/model-to-text/records.rcore");
    let grammar = include_str!("../../../fixtures/xtext/model-to-text/records.xtext");
    let session = SourceEditSession::new(
        language(structure, grammar),
        &[Source {
            uri: "records.test".into(),
            text: "doc [Sample:x]!!! path Alpha::Beta slow 2147483647".into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let serializer = CanonicalSerializer::new(
        language(structure, grammar),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let output = serializer.serialize(session.model()).unwrap();
    assert!(output.sources[0].text.contains("[Sample:"));
    assert!(output.sources[0].text.contains("2147483647"));
    let mut candidate = session.model().clone();
    let root = candidate.elements[0].id.clone();
    candidate
        .edit(
            &session.package().schema,
            &[(root, "path".into(), json!("Gamma::Delta"))],
        )
        .unwrap();
    let prepared = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(
        prepared.sources()[0].text,
        "doc [Sample:x]!!! path Gamma::Delta slow 2147483647"
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn general_plans_are_stale_checked_and_search_is_finite() {
    let mut session = machine();
    let id = named(&session, "start");
    let original = session.sources()[0].text.clone();
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(id.clone(), "name".into(), json!("begin"))],
        )
        .unwrap();
    assert!(
        session
            .plan(
                &candidate,
                SerializationLimits {
                    steps: 0,
                    ..Default::default()
                }
            )
            .is_err()
    );
    assert_eq!(session.sources()[0].text, original);
    let stale = session.plan(&candidate, Default::default()).unwrap();
    candidate
        .edit(
            &session.package().schema,
            &[(id, "label".into(), json!("Begin"))],
        )
        .unwrap();
    let current = session.plan(&candidate, Default::default()).unwrap();
    session.adopt(current).unwrap();
    assert!(session.adopt(stale).is_err());
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn duplicate_collection_values_keep_distinct_spellings_and_changed_strings_keep_quotes() {
    let mut session = SourceEditSession::new(
        language(MACHINE, MACHINE_TEXT),
        &[Source {
            uri: "values.test".into(),
            text: "machine M { state start label 'Start' tags ['one',\"one\",'two']; }\n".into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let id = named(&session, "start");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[
                (id.clone(), "label".into(), json!("It's ready")),
                (id, "final".into(), json!(true)),
            ],
        )
        .unwrap();
    let prepared = session.plan(&candidate, Default::default()).unwrap();
    assert!(prepared.sources()[0].text.contains("label 'It\\'s ready'"));
    assert!(
        prepared.sources()[0]
            .text
            .contains("tags ['one',\"one\",'two']")
    );
    session.adopt(prepared).unwrap();
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn generic_cross_resource_rename_preserves_unrelated_bytes_and_ids() {
    let sources = vec![
        Source {
            uri: "a.test".into(),
            text: "machine A { state alpha; } // A\r\n".into(),
        },
        Source {
            uri: "b.test".into(),
            text: "machine B { state beta; edge follow alpha -> beta; } // B\r\n".into(),
        },
    ];
    let mut session = SourceEditSession::new(
        language(MACHINE, MACHINE_TEXT),
        &sources,
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let alpha = named(&session, "alpha");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(alpha.clone(), "name".into(), json!("renamed"))],
        )
        .unwrap();
    let prepared = session.plan(&candidate, Default::default()).unwrap();
    for (before, after) in sources.iter().zip(prepared.sources()) {
        assert_eq!(after.text, before.text.replace("alpha", "renamed"));
    }
    session.adopt(prepared).unwrap();
    assert_eq!(named(&session, "renamed"), alpha);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn grouped_containment_and_keyword_alternatives_share_grammar_inversion() {
    let structure = MACHINE.replace(
        "class Region {",
        "class Region { attr access: String [0,1];",
    );
    let grammar = format!(
        "{}\nRegionAlias returns m::Region: 'area' name=ID ('access' access=('public'|'private'))? '{{' states+=State* '}}';",
        MACHINE_TEXT.replace("regions+=Region", "regions+=(Region | RegionAlias)")
    );
    let mut session = SourceEditSession::new(
        language(&structure, &grammar),
        &[Source {
            uri: "groups.test".into(),
            text: "machine M { area R access private { state a; } }".into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let serializer = CanonicalSerializer::new(
        language(&structure, &grammar),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let output = serializer.serialize(session.model()).unwrap();
    assert!(output.sources[0].text.contains("area R access private"));
    let id = named(&session, "a");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(id, "label".into(), json!("A"))],
        )
        .unwrap();
    let prepared = session.plan(&candidate, Default::default()).unwrap();
    session.adopt(prepared).unwrap();
    assert!(session.sources()[0].text.contains("area R access private"));
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn explicit_forward_and_inverse_scope_services_share_verification() {
    use intersect_text::{
        document::DocumentServices, linking::LinkingContext, serialization::default_spelling,
    };
    let prepared = language(MACHINE, MACHINE_TEXT);
    let sources = vec![Source {
        uri: "aliases.test".into(),
        text: "machine M { state alpha; state beta; edge next alias_alpha -> alias_beta; }".into(),
    }];
    assert!(
        !prepared
            .analyze_sources(&sources, None, EvaluationLimits::workbench())
            .unwrap()
            .diagnostics
            .is_empty()
    );
    let mut work = QueryBudget::new(10_000);
    let policy = Aliases;
    let mut linking = LinkingContext {
        resolver: &policy,
        work: &mut work,
    };
    let mut services = DocumentServices {
        linking: Some(&mut linking),
        ..Default::default()
    };
    let result = prepared
        .analyze_sources_with_services(&sources, EvaluationLimits::workbench(), &mut services)
        .unwrap();
    let model = &result.valid_model.as_ref().unwrap().model;
    let serializer = CanonicalSerializer::new(
        language(MACHINE, MACHINE_TEXT),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let output = serializer
        .serialize_with_services(model, &mut services, |value| {
            if let Some(target) = value.target {
                Ok(format!("alias_{}", target.values["name"].as_str().unwrap()))
            } else {
                default_spelling(serializer.package(), value)
            }
        })
        .unwrap();
    assert!(output.sources[0].text.contains("alias_alpha -> alias_beta"));
    assert_eq!(
        output
            .analysis
            .valid_model
            .as_ref()
            .unwrap()
            .references
            .len(),
        2
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn selected_serialization_entry_is_verified_with_the_same_parser_context() {
    use intersect_text::document::DocumentServices;
    let language = language(MACHINE, MACHINE_TEXT);
    let sources = vec![Source {
        uri: "state.test".into(),
        text: "state standalone label 'State';".into(),
    }];
    let mut services = DocumentServices {
        entry: Some("State"),
        ..Default::default()
    };
    let result = language
        .analyze_sources_with_services(&sources, EvaluationLimits::workbench(), &mut services)
        .unwrap();
    let model = &result.valid_model.as_ref().unwrap().model;
    let serializer =
        CanonicalSerializer::new(language, EvaluationLimits::workbench(), Default::default());
    assert!(serializer.serialize(model).is_err());
    let output = serializer
        .serialize_with_services(model, &mut services, |value| {
            intersect_text::serialization::default_spelling(serializer.package(), value)
        })
        .unwrap();
    assert!(output.sources[0].text.starts_with("state standalone"));
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn preserving_sessions_require_their_original_scope_context_through_history() {
    use intersect_text::{
        document::DocumentServices, linking::LinkingContext, serialization::default_spelling,
        source_edit::SourceEditContext,
    };
    use std::{cell::Cell, sync::Arc};
    let language = Arc::new(language(MACHINE, MACHINE_TEXT));
    let policy = Aliases;
    let mut work = QueryBudget::new(100_000);
    let mut linking = LinkingContext {
        resolver: &policy,
        work: &mut work,
    };
    let mut context = SourceEditContext::new(DocumentServices {
        linking: Some(&mut linking),
        ..Default::default()
    });
    let sources=vec![Source{uri:"scope.test".into(),text:"// retain\r\nmachine M { state alpha; edge step alias_alpha -> alias_beta; state beta; }\r\n".into()}];
    let mut session = SourceEditSession::new_with_context(
        Arc::clone(&language),
        &sources,
        EvaluationLimits::workbench(),
        &mut context,
    )
    .unwrap();
    let saved = session.checkpoint();
    let alpha = named(&session, "alpha");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(alpha.clone(), "name".into(), json!("renamed"))],
        )
        .unwrap();
    assert!(session.plan(&candidate, Default::default()).is_err());
    let mut foreign = SourceEditContext::new(DocumentServices::default());
    let called = Cell::new(false);
    assert!(
        session
            .plan_with_context(&candidate, Default::default(), &mut foreign, |_| {
                called.set(true);
                Err("Unexpected spelling".into())
            })
            .is_err()
    );
    assert!(!called.get());
    let plan = session
        .plan_with_context(&candidate, Default::default(), &mut context, |value| {
            if let Some(target) = value.target {
                Ok(format!("alias_{}", target.values["name"].as_str().unwrap()))
            } else {
                default_spelling(session.package(), value)
            }
        })
        .unwrap();
    assert_eq!(
        plan.sources()[0].text,
        sources[0].text.replace("alpha", "renamed")
    );
    session.adopt(plan).unwrap();
    assert_eq!(named(&session, "renamed"), alpha);
    assert!(session.plan_restore(&saved).is_err());
    context.reset_linking_budget(100_000).unwrap();
    let restore = session
        .plan_restore_with_context(&saved, &mut context)
        .unwrap();
    session.adopt(restore).unwrap();
    assert_eq!(session.sources()[0].text, sources[0].text);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn custom_nominal_conversion_is_shared_by_canonical_and_preserving_contexts() {
    use intersect_model::{
        conversion::RgbConverter,
        definitions::{
            compiler::import_datatype_bundle,
            conversion::{ConversionContract, ConversionRegistry, ProviderId},
            resources::ResourceSet,
        },
    };
    use intersect_text::{document::DocumentServices, source_edit::SourceEditContext};
    use std::{rc::Rc, sync::Arc};
    let model = DefinitionSource::new(
        "memory:paint.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package paint version "1"; metamodel "urn:paint:text" prefix p { datatype RGB instanceClass "example.RGB" {} class Paint { attr name: String [1,1]; attr color: RGB [1,1]; } }"#,
    );
    let mut text = DefinitionSource::new(
        "memory:paint.xtext",
        SourceKind::Xtext,
        r#"grammar independent.Paint with org.eclipse.xtext.common.Terminals
    import "urn:paint:text" as p
    Paint returns p::Paint: 'paint' name=ID color=ColorValue ';';
    ColorValue returns p::RGB: COLOR;
    terminal COLOR returns p::RGB: '#' ('0'..'9'|'a'..'f'|'A'..'F')+;
    "#,
    );
    let mut common = DefinitionSource::new(
        "classpath:/org/eclipse/xtext/common/Terminals.xtext",
        SourceKind::Xtext,
        include_str!(
            "../../../fixtures/definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext"
        ),
    );
    common.dependencies.push(model.id.clone());
    text.dependencies = vec![model.id.clone(), common.id.clone()];
    let bundle = DefinitionBundle {
        version: 1,
        sources: vec![model.clone(), text.clone(), common],
        namespaces: vec![],
    };
    let declaration = ResourceSet::new(&bundle)
        .unwrap()
        .resolve(&model.id, "#//RGB")
        .unwrap();
    let datatype = import_datatype_bundle(&bundle, &declaration).unwrap();
    let mut registry = ConversionRegistry::default();
    registry
        .register_shared(
            &datatype,
            Rc::new(RgbConverter::new(ConversionContract {
                declarations: vec![],
                members: vec![],
                datatype: declaration.clone(),
                provider: ProviderId {
                    name: "example.rgb".into(),
                    version: "1".into(),
                },
                serializable: true,
            })),
        )
        .unwrap();
    let inputs = BundleCompilation {
        materialized_types: vec![],
        ecore: model.id.clone(),
        namespace: "urn:paint:text".into(),
        xtext: Some(text.id),
        rcore_behavior: model.id,
        bundle,
    };
    let package = ordinary::compile_with_context(
        inputs.clone(),
        Profile::NativeV80,
        &[],
        Some(&registry),
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let current = ordinary::compile_with_context(
        inputs,
        Profile::NativeV82,
        &[],
        Some(&registry),
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let language = Arc::new(
        DocumentLanguage::prepare_with_context(
            &package,
            &[],
            Some(&registry),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap(),
    );
    let sources = vec![Source {
        uri: "paint.test".into(),
        text: "paint P #123abc; // retain spelling\r\n".into(),
    }];
    let result = intersect_text::evaluate_with_conversions(
        &current,
        &sources,
        EvaluationLimits::workbench(),
        &registry,
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.model.elements[0].values["color"]["kind"],
        "converted"
    );
    let mut context = SourceEditContext::new(DocumentServices {
        conversions: Some(&registry),
        ..Default::default()
    });
    let mut session = SourceEditSession::new_with_context(
        Arc::clone(&language),
        &sources,
        EvaluationLimits::workbench(),
        &mut context,
    )
    .unwrap();
    let serializer = CanonicalSerializer::new_shared(
        language,
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let generated = serializer
        .serialize_using_services(
            session.model(),
            &mut DocumentServices {
                conversions: Some(&registry),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(generated.sources[0].text.contains("#123ABC"));
    assert!(serializer.serialize(session.model()).is_err());
    let original = session.checkpoint();
    let mut candidate = session.model().clone();
    let paint = candidate.elements[0].id.clone();
    let value = serde_json::to_value(registry.parse(&declaration, "#abcdef").unwrap()).unwrap();
    candidate
        .edit_with_conversions(
            &session.package().schema,
            &[(paint, "color".into(), value)],
            &registry,
        )
        .unwrap();
    let plan = session
        .plan_using_context(&candidate, Default::default(), &mut context)
        .unwrap();
    assert_eq!(
        plan.sources()[0].text,
        sources[0].text.replace("#123abc", "#ABCDEF")
    );
    session.adopt(plan).unwrap();
    let restored = session
        .plan_restore_with_context(&original, &mut context)
        .unwrap();
    session.adopt(restored).unwrap();
    assert_eq!(session.sources()[0].text, sources[0].text);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn owning_native_services_retain_scope_through_edits_and_history() {
    use intersect_text::{
        serialization::{TerminalSpelling, default_spelling},
        text_services::{TextServiceProvider, TextServices},
    };
    use std::{rc::Rc, sync::Arc};
    struct Provider(Aliases);
    impl TextServiceProvider for Provider {
        fn scope(&self) -> Option<&dyn ReferenceCandidates> {
            Some(&self.0)
        }
        fn spelling(
            &self,
            package: &intersect_text::package::Package,
            _model: &intersect_model::core::model::Model,
            value: TerminalSpelling<'_>,
        ) -> Result<String, String> {
            if let Some(target) = value.target {
                Ok(format!(
                    "alias_{}",
                    target.values["name"].as_str().ok_or("Missing name")?
                ))
            } else {
                default_spelling(package, value)
            }
        }
    }
    let language = Arc::new(language(MACHINE, MACHINE_TEXT));
    let services = TextServices::new(Rc::new(Provider(Aliases)));
    let authored =
        "machine M { state alpha; edge step alpha -> alias_beta; state beta; } // retained\r\n";
    let preserved = SourceEditSession::new_with_services(
        Arc::clone(&language),
        &[Source {
            uri: "mixed.test".into(),
            text: authored.into(),
        }],
        EvaluationLimits::workbench(),
        services.clone(),
    )
    .unwrap();
    let mut candidate = preserved.model().clone();
    let beta = named(&preserved, "beta");
    candidate
        .edit(
            &preserved.package().schema,
            &[(beta, "final".into(), json!(true))],
        )
        .unwrap();
    let plan = preserved.plan(&candidate, Default::default()).unwrap();
    assert!(
        plan.sources()[0]
            .text
            .contains("edge step alpha -> alias_beta")
    );
    let original =
        "machine M { state alpha; edge step alias_alpha -> alias_beta; state beta; } // keep\r\n";
    let mut session = SourceEditSession::new_with_services(
        Arc::clone(&language),
        &[Source {
            uri: "owning.test".into(),
            text: original.into(),
        }],
        EvaluationLimits::workbench(),
        services.clone(),
    )
    .unwrap();
    let checkpoint = session.checkpoint();
    let mut candidate = session.model().clone();
    let id = named(&session, "alpha");
    candidate
        .edit(
            &session.package().schema,
            &[(id, "name".into(), json!("renamed"))],
        )
        .unwrap();
    let edit = session.plan(&candidate, Default::default()).unwrap();
    session.adopt(edit).unwrap();
    assert_eq!(
        session.sources()[0].text,
        original.replace("alpha", "renamed")
    );
    let serializer = CanonicalSerializer::new_shared(
        language,
        EvaluationLimits::workbench(),
        Default::default(),
    );
    assert!(
        serializer
            .serialize_with_native_services(session.model(), &services)
            .unwrap()
            .sources[0]
            .text
            .contains("alias_renamed")
    );
    let restored = session.plan_restore(&checkpoint).unwrap();
    session.adopt(restored).unwrap();
    assert_eq!(session.sources()[0].text, original);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn cross_resource_subtree_moves_preserve_comments_and_stable_handles() {
    let sources = vec![
        Source {
            uri: "a.test".into(),
            text: "machine A {\r\n /* moved */ region R { state nested label 'N'; } // region inline\r\n } // A\r\n".into(),
        },
        Source {
            uri: "b.test".into(),
            text: "machine B { state beta; } // B\r\n".into(),
        },
    ];
    let mut session = SourceEditSession::new(
        language(MACHINE, MACHINE_TEXT),
        &sources,
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let saved = session.checkpoint();
    let region = named(&session, "R");
    let child = named(&session, "nested");
    let a = named(&session, "A");
    let b = named(&session, "B");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[
                (a, "regions".into(), json!([])),
                (b, "regions".into(), json!([region])),
            ],
        )
        .unwrap();
    let mut store = intersect_model::core::frozen::FrozenStore::from_materialized(
        &session.package().schema,
        &candidate,
    )
    .unwrap();
    let mut relocation_work = QueryBudget::new(1_000_000);
    intersect_model::core::storage::StructuralContext {
        schema: &session.package().schema,
        conversions: None,
    }
    .relocate_subtree(&mut store, &region, "b.test", &mut relocation_work)
    .unwrap();
    let mut limited = intersect_model::core::frozen::FrozenStore::from_materialized(
        &session.package().schema,
        &candidate,
    )
    .unwrap();
    assert!(
        intersect_model::core::storage::StructuralContext {
            schema: &session.package().schema,
            conversions: None
        }
        .relocate_subtree(
            &mut limited,
            &region,
            "b.test",
            &mut QueryBudget::new(relocation_work.reads - 1)
        )
        .is_err()
    );
    assert_eq!(
        intersect_model::core::storage::export(&limited).unwrap(),
        candidate
    );
    let candidate = intersect_model::core::storage::export(&store).unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    let a = &proposal
        .sources()
        .iter()
        .find(|s| s.uri == "a.test")
        .unwrap()
        .text;
    let b = &proposal
        .sources()
        .iter()
        .find(|s| s.uri == "b.test")
        .unwrap()
        .text;
    assert!(!a.contains("/* moved */"));
    assert!(b.contains("/* moved */ region R"));
    assert!(b.contains("label 'N'"));
    assert!(b.contains("} // region inline\r\n"));
    assert!(!a.contains("region inline"));
    assert!(a.ends_with("// A\r\n"));
    assert!(b.ends_with("// B\r\n"));
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "nested"), child);
    assert_eq!(
        session
            .model()
            .elements
            .iter()
            .find(|e| e.id == child)
            .unwrap()
            .resource,
        "b.test"
    );
    let restored = session.plan_restore(&saved).unwrap();
    session.adopt(restored).unwrap();
    assert_eq!(session.sources()[0].text, sources[0].text);
    assert_eq!(session.sources()[1].text, sources[1].text);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn resource_creation_deletion_and_root_replacement_restore_exact_sources() {
    use intersect_model::core::storage::{
        self, DeleteRequest, DeleteSelection, IncomingReferences, ModelStore, StructuralContext,
    };
    let mut session = machine();
    let original = session.sources()[0].text.clone();
    let saved = session.checkpoint();
    let mut candidate = session.model().clone();
    let schema = &session.package().schema;
    candidate
        .create(schema, "new-root", "Machine", "new.test", 0, 0)
        .unwrap();
    candidate
        .edit(schema, &[("new-root".into(), "name".into(), json!("New"))])
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(proposal.sources().len(), 2);
    assert_eq!(proposal.sources()[0].text, original);
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "New"), "new-root");
    let restored = session.plan_restore(&saved).unwrap();
    session.adopt(restored).unwrap();
    assert_eq!(session.sources().len(), 1);
    assert_eq!(session.sources()[0].text, original);
    let mut store = intersect_model::core::frozen::FrozenStore::from_materialized(
        &session.package().schema,
        session.model(),
    )
    .unwrap();
    let root = named(&session, "M");
    StructuralContext {
        schema: &session.package().schema,
        conversions: None,
    }
    .delete(
        &mut store,
        DeleteRequest {
            roots: &[&root],
            selection: DeleteSelection::Subtrees,
            incoming: IncomingReferences::Reject,
        },
        &mut QueryBudget::new(10000),
    )
    .unwrap();
    storage::atomic(&mut store, |store| {
        store.remove_resource_record("machine.test")
    })
    .unwrap();
    let mut replacement = storage::export(&store).unwrap();
    replacement
        .create(
            &session.package().schema,
            "replacement",
            "Machine",
            "other.test",
            0,
            0,
        )
        .unwrap();
    replacement
        .edit(
            &session.package().schema,
            &[("replacement".into(), "name".into(), json!("Other"))],
        )
        .unwrap();
    let proposal = session.plan(&replacement, Default::default()).unwrap();
    session.adopt(proposal).unwrap();
    assert_eq!(session.sources().len(), 1);
    assert_eq!(session.sources()[0].uri, "other.test");
    let restored = session.plan_restore(&saved).unwrap();
    session.adopt(restored).unwrap();
    assert_eq!(named(&session, "M"), root);
    assert_eq!(session.sources()[0].text, original);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn custom_formatting_is_verified_and_preservation_keeps_existing_layout() {
    use intersect_text::{document::DocumentServices, serialization::TextFormatter};
    struct Layout(bool);
    impl TextFormatter for Layout {
        fn format(
            &self,
            _package: &intersect_text::package::Package,
            _model: &intersect_model::core::model::Model,
            source: &Source,
        ) -> Result<String, String> {
            Ok(if self.0 {
                source.text.replace("start", "wrong")
            } else {
                format!("// formatted\r\n{}", source.text.replace('\n', "\r\n"))
            })
        }
    }
    let session = machine();
    let serializer = CanonicalSerializer::new(
        language(MACHINE, MACHINE_TEXT),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let output = serializer
        .serialize_using_services(
            session.model(),
            &mut DocumentServices {
                formatter: Some(&Layout(false)),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(output.sources[0].text.starts_with("// formatted\r\n"));
    let rejecting = CanonicalSerializer::new(
        language(MACHINE, MACHINE_TEXT),
        EvaluationLimits::workbench(),
        SerializationLimits {
            steps: 20_000,
            output_bytes: 8_000,
            ..Default::default()
        },
    );
    assert!(
        rejecting
            .serialize_using_services(
                session.model(),
                &mut DocumentServices {
                    formatter: Some(&Layout(true)),
                    ..Default::default()
                }
            )
            .is_err()
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn grammar_assigned_computed_values_use_the_installed_inverse_getter() {
    computed_projection_round_trip(false, false);
    computed_projection_round_trip(true, false);
    computed_projection_round_trip(false, true);
    computed_projection_round_trip(true, true);
    portable_derived_assignments_match_xtext();
}

fn portable_derived_assignments_match_xtext() {
    use intersect_model::core::storage::{is_set, is_set_with_derived};
    use intersect_model::definitions::compiler::compile_structure_bundle;
    use intersect_text::setting::RcoreProjection;
    use serde_json::Value;

    let observations: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/derived-storage/observations.json"
    ))
    .unwrap();
    let projections = [
        (
            "audit.DerivedScalar.xtext",
            include_str!("../../../fixtures/xtext/derived-storage/DerivedScalar.rcore"),
        ),
        (
            "audit.DerivedTransient.xtext",
            include_str!("../../../fixtures/xtext/derived-storage/DerivedTransient.rcore"),
        ),
        (
            "audit.DerivedFlagsAndLists.xtext",
            include_str!("../../../fixtures/xtext/derived-storage/DerivedFlagsAndLists.rcore"),
        ),
        (
            "audit.DerivedLink.xtext",
            include_str!("../../../fixtures/xtext/derived-storage/DerivedLink.rcore"),
        ),
        (
            "audit.DerivedLinkList.xtext",
            include_str!("../../../fixtures/xtext/derived-storage/DerivedLinkList.rcore"),
        ),
    ];
    for (grammar, structure) in projections {
        let row = observations
            .iter()
            .find(|row| row["grammar"] == grammar)
            .unwrap();
        let mut inputs = compilation(structure, row["source"].as_str().unwrap());
        inputs.namespace = row["namespace"].as_str().unwrap().into();
        let mut schema =
            compile_structure_bundle(&inputs.bundle, &inputs.ecore, &inputs.namespace).unwrap();
        intersect_text::grammar::prepare_ecore_reference_context(&mut schema).unwrap();
        let contracts: Vec<_> = row["portable_settings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|setting| {
                let feature = setting["feature"].as_str().unwrap();
                let member = schema.effective_feature("Doc", feature).unwrap();
                ComputedSettingContract {
                    version: 1,
                    schema_revision: schema.revision.clone(),
                    class: "Doc".into(),
                    class_identity: schema.identity("Doc"),
                    feature: feature.into(),
                    member: member.identity,
                    provider: ProviderId {
                        name: "rcore.projection".into(),
                        version: "1".into(),
                    },
                    sources: inputs
                        .bundle
                        .sources
                        .iter()
                        .map(|source| source.id.clone())
                        .collect(),
                    operations: vec![serde_json::from_value(setting["operation"].clone()).unwrap()],
                }
            })
            .collect();
        let package = ordinary::compile_with_context(
            inputs.clone(),
            Profile::NativeV82,
            &contracts,
            None,
            Default::default(),
            Default::default(),
        )
        .unwrap();
        let projections = contracts
            .iter()
            .map(|contract| RcoreProjection::new(&package, &inputs.bundle, contract).unwrap())
            .collect::<Vec<_>>();
        let providers = projections
            .iter()
            .map(|provider| provider as &dyn SourceSettingValues)
            .collect::<Vec<_>>();
        let settings = TextSettings::new(&package, &inputs.bundle, &providers).unwrap();
        for case in row["cases"].as_array().unwrap() {
            let source = Source {
                uri: "memory:derived-storage".into(),
                text: case["text"].as_str().unwrap().into(),
            };
            let parsed = intersect_text::evaluate_stored_with_settings(
                &package,
                std::slice::from_ref(&source),
                EvaluationLimits::workbench(),
                &settings,
            )
            .unwrap();
            if matches!(
                grammar,
                "audit.DerivedLink.xtext" | "audit.DerivedLinkList.xtext"
            ) {
                use intersect_model::query::PackageDerived;
                use intersect_text::setting::ReferenceAssignment;
                let language = DocumentLanguage::prepare_with_context(
                    &package,
                    &contracts,
                    None,
                    Default::default(),
                    AnalysisLimits::workbench(),
                )
                .unwrap();
                let document_settings =
                    TextSettings::new(language.package(), &inputs.bundle, &providers).unwrap();
                let document = language
                    .analyze_sources_with_context(
                        std::slice::from_ref(&source),
                        None,
                        EvaluationLimits::workbench(),
                        None,
                        Some(&document_settings),
                        &PackageDerived(language.package()),
                    )
                    .unwrap();
                assert_eq!(
                    json!(document.diagnostics),
                    json!(parsed.evaluation.diagnostics)
                );
                assert_eq!(
                    document.valid_model.is_some(),
                    document.diagnostics.is_empty()
                );
                if let Some(valid) = document.valid_model {
                    assert_eq!(valid.derived, parsed.evaluation.derived);
                    assert_eq!(json!(valid.references), json!(parsed.evaluation.references));
                }
                let stage = document.snapshots[0].parse_stage();
                if source.text.contains("link missing link b") {
                    assert!(stage.references.iter().any(|row| !row.active
                        && row.spelling == "missing"
                        && row.computed == Some(ReferenceAssignment::Set)));
                }
                let mut spans = Vec::new();
                let mut ordinal = 0;
                for occurrence in stage.references.iter().filter(|row| row.active) {
                    let expected = if occurrence.field == "derivedLinks" {
                        let index = ordinal;
                        ordinal += 1;
                        (ReferenceAssignment::Append, Some(index))
                    } else {
                        assert_eq!(occurrence.field, "derivedLink");
                        (ReferenceAssignment::Set, None)
                    };
                    assert_eq!((occurrence.computed.unwrap(), occurrence.index), expected);
                    assert_eq!(
                        occurrence.spelling,
                        source.text[occurrence.start..occurrence.end]
                    );
                    spans.push((occurrence.start, occurrence.end));
                }
                let mut expected_spans = parsed
                    .evaluation
                    .references
                    .iter()
                    .map(|row| (row.start, row.end))
                    .chain(
                        parsed
                            .evaluation
                            .unresolved_references
                            .iter()
                            .map(|row| (row.start, row.end)),
                    )
                    .collect::<Vec<_>>();
                expected_spans.sort_unstable();
                assert_eq!(spans, expected_spans);
            }
            if case["text"] == "doc x node t link t" {
                use intersect_model::query::PackageDerived;
                use intersect_text::linking::LinkingContext;
                let mut work = QueryBudget::new(3);
                let mut linking = LinkingContext {
                    resolver: &UniqueNames,
                    work: &mut work,
                };
                let error = intersect_text::evaluate_stored_with_linking_context(
                    &package,
                    std::slice::from_ref(&source),
                    EvaluationLimits::workbench(),
                    None,
                    Some(&settings),
                    &PackageDerived(&package),
                    &mut linking,
                )
                .err()
                .unwrap();
                assert!(error.contains("Query work budget exhausted"), "{error}");
                assert_eq!(work.reads, 3);
            }
            assert_eq!(case["accepted"], true);
            assert_eq!(case["syntax_diagnostics"], json!([]));
            let diagnostics: Vec<_> = parsed
                .evaluation
                .diagnostics
                .iter()
                .map(|diagnostic| {
                    assert!(diagnostic.message.starts_with("Unresolved reference "));
                    assert_eq!(diagnostic.source, source.uri);
                    json!({
                        "utf16_start": source.text[..diagnostic.start].encode_utf16().count(),
                        "utf16_end": source.text[..diagnostic.end].encode_utf16().count()
                    })
                })
                .collect();
            assert_eq!(
                json!(diagnostics),
                case["link_diagnostics"],
                "{grammar}: {case}"
            );
            let unresolved = &parsed.evaluation.unresolved_references;
            assert_eq!(unresolved.len(), diagnostics.len());
            for occurrence in unresolved {
                use intersect_text::setting::ReferenceAssignment;
                assert_eq!(&source.text[occurrence.start..occurrence.end], "missing");
                assert_eq!(occurrence.spelling, "missing");
                assert_eq!(occurrence.uri, source.uri);
                assert_eq!(occurrence.target_class, "Node");
                if grammar == "audit.DerivedLinkList.xtext" {
                    assert_eq!(occurrence.computed, Some(ReferenceAssignment::Append));
                    assert_eq!(occurrence.index, Some(1));
                } else {
                    assert_eq!(occurrence.computed, Some(ReferenceAssignment::Set));
                    assert_eq!(occurrence.index, None);
                }
            }
            if grammar == "audit.DerivedLinkList.xtext" {
                check_draft_deferred_references(&inputs, &contracts, &providers, &source, &parsed);
            }
            let roots = parsed.store.query(Query::Class("Doc")).unwrap();
            assert_eq!(roots.len(), 1, "{grammar}: {case}");
            let mut objects = roots;
            if let Some(Value::Array(nodes)) = parsed.store.value(&objects[0], "nodes").unwrap() {
                objects.extend(
                    nodes
                        .into_iter()
                        .map(|node| node.as_str().unwrap().to_owned()),
                );
            }
            let model = case["model"].as_array().unwrap();
            assert_eq!(objects.len(), model.len());
            let mut budget = QueryBudget::new(100);
            for (index, (id, expected)) in objects.iter().zip(model).enumerate() {
                let class = expected["class"]
                    .as_str()
                    .unwrap()
                    .rsplit_once("#//")
                    .unwrap()
                    .1;
                assert_eq!(parsed.store.class(id).unwrap().as_deref(), Some(class));
                let mut set = Vec::new();
                for (feature, value) in expected["values"].as_object().unwrap() {
                    let (actual, assigned) = if let Some(provider) =
                        providers.iter().find(|provider| {
                            provider.contract().class == class
                                && provider.contract().feature == *feature
                        }) {
                        let actual = settings
                            .read(&parsed.store, id, class, feature, &mut budget)
                            .unwrap();
                        if diagnostics.is_empty() {
                            assert_eq!(parsed.evaluation.derived[id][feature], actual);
                        }
                        let assigned = is_set_with_derived(
                            &parsed.store,
                            &schema,
                            id,
                            feature,
                            *provider,
                            &mut budget,
                        )
                        .unwrap();
                        (actual, assigned)
                    } else {
                        (
                            parsed
                                .store
                                .value(id, feature)
                                .unwrap()
                                .unwrap_or(Value::Null),
                            is_set(&parsed.store, &schema, id, feature).unwrap(),
                        )
                    };
                    let resolved = |value: &Value| {
                        if let Some(index) = value["object"].as_u64() {
                            json!(objects[index as usize])
                        } else {
                            value.clone()
                        }
                    };
                    let expected_value = if let Some(values) = value.as_array() {
                        Value::Array(
                            values
                                .iter()
                                .filter(|item| item.get("external").is_none())
                                .map(resolved)
                                .collect(),
                        )
                    } else if value.get("external").is_some() {
                        Value::Null
                    } else {
                        resolved(value)
                    };
                    assert_eq!(actual, expected_value, "{grammar}, {feature}: {case}");
                    if assigned {
                        set.push(feature);
                    }
                }
                if diagnostics.is_empty() {
                    set.sort_unstable();
                    assert_eq!(json!(set), case["set_state"][index], "{grammar}: {case}");
                }
            }
        }
    }
    check_computed_containment(&observations);
}

fn check_computed_containment(observations: &[serde_json::Value]) {
    use intersect_model::core::storage::{ModelView, is_set, is_set_with_derived};
    use intersect_model::definitions::compiler::compile_structure_bundle;
    use intersect_text::entry::EntryValue;
    use serde_json::Value;

    fn bind_children(expected: &Value, actual: &Value, identities: &mut [Option<String>]) {
        if let Some(index) = expected["object"].as_u64() {
            let identity = actual.as_str().unwrap().to_owned();
            assert!(identities[index as usize].replace(identity).is_none());
        } else if let Some(children) = expected.as_array() {
            let actual = actual.as_array().unwrap();
            assert_eq!(actual.len(), children.len());
            for (expected, actual) in children.iter().zip(actual) {
                bind_children(expected, actual, identities);
            }
        } else {
            assert_eq!(actual, expected);
        }
    }

    for (grammar, structure, class, feature, operation) in [
        (
            "audit.DerivedChildren.xtext",
            include_str!("../../../fixtures/xtext/derived-storage/DerivedChildren.rcore"),
            "Doc",
            "derivedChild",
            SettingOperation::Set,
        ),
        (
            "audit.DerivedAction.xtext",
            include_str!("../../../fixtures/xtext/derived-storage/DerivedAction.rcore"),
            "Operator",
            "operand",
            SettingOperation::Append,
        ),
    ] {
        let row = observations
            .iter()
            .find(|row| row["grammar"] == grammar)
            .unwrap();
        let mut inputs = compilation(structure, row["source"].as_str().unwrap());
        inputs.namespace = row["namespace"].as_str().unwrap().into();
        let mut schema =
            compile_structure_bundle(&inputs.bundle, &inputs.ecore, &inputs.namespace).unwrap();
        intersect_text::grammar::prepare_ecore_reference_context(&mut schema).unwrap();
        let provider = TestProjection(ComputedSettingContract {
            version: 1,
            schema_revision: schema.revision.clone(),
            class: class.into(),
            class_identity: schema.identity(class),
            feature: feature.into(),
            member: schema.effective_feature(class, feature).unwrap().identity,
            provider: ProviderId {
                name: "test.inverse".into(),
                version: "1".into(),
            },
            sources: inputs
                .bundle
                .sources
                .iter()
                .map(|source| source.id.clone())
                .collect(),
            operations: vec![operation],
        });
        let contracts = std::slice::from_ref(provider.contract());
        let package = ordinary::compile_with_context(
            inputs.clone(),
            Profile::NativeV82,
            contracts,
            None,
            Default::default(),
            Default::default(),
        )
        .unwrap();
        let language = DocumentLanguage::prepare_with_context(
            &package,
            contracts,
            None,
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap();
        let settings = TextSettings::new(language.package(), &inputs.bundle, &[&provider]).unwrap();
        for case in row["cases"].as_array().unwrap() {
            assert_eq!(case["accepted"], true);
            assert_eq!(case["syntax_diagnostics"], json!([]));
            assert_eq!(case["link_diagnostics"], json!([]));
            let source = Source {
                uri: "memory:derived-containment".into(),
                text: case["text"].as_str().unwrap().into(),
            };
            let result = language
                .analyze_sources_with_context(
                    std::slice::from_ref(&source),
                    None,
                    EvaluationLimits::workbench(),
                    None,
                    Some(&settings),
                    &provider,
                )
                .unwrap();
            assert!(
                result.diagnostics.is_empty(),
                "{case}: {:?}",
                result.diagnostics
            );
            let Some(EntryValue::Object(root)) =
                result.snapshots[0].parse_stage().returned.as_ref()
            else {
                panic!("Missing containment root for {case}");
            };
            let model = result.valid_model.unwrap().model;
            let store = ModelView::new(&model).unwrap();
            let graph = case["model"].as_array().unwrap();
            let mut identities = vec![None; graph.len()];
            identities[0] = Some(root.clone());
            let mut budget = QueryBudget::new(100);
            for (index, object) in graph.iter().enumerate() {
                let identity = identities[index].clone().unwrap();
                let expected_class = object["class"]
                    .as_str()
                    .unwrap()
                    .rsplit_once("#//")
                    .unwrap()
                    .1;
                assert_eq!(
                    store.class(&identity).unwrap().as_deref(),
                    Some(expected_class)
                );
                let mut set = Vec::new();
                for (name, expected) in object["values"].as_object().unwrap() {
                    let (actual, assigned) = if expected_class == class && name == feature {
                        (
                            settings
                                .read(&store, &identity, class, feature, &mut budget)
                                .unwrap(),
                            is_set_with_derived(
                                &store,
                                &schema,
                                &identity,
                                feature,
                                &provider,
                                &mut budget,
                            )
                            .unwrap(),
                        )
                    } else {
                        (
                            store.value(&identity, name).unwrap().unwrap(),
                            is_set(&store, &schema, &identity, name).unwrap(),
                        )
                    };
                    bind_children(expected, &actual, &mut identities);
                    if assigned {
                        set.push(name);
                    }
                }
                set.sort_unstable();
                assert_eq!(json!(set), case["set_state"][index], "{case}");
            }
            let mut authored = identities
                .into_iter()
                .map(Option::unwrap)
                .collect::<Vec<_>>();
            let mut stored = store.query(Query::Resource(&source.uri)).unwrap();
            authored.sort_unstable();
            stored.sort_unstable();
            assert_eq!(authored, stored, "{case}");
        }
    }
}

fn check_draft_deferred_references(
    inputs: &BundleCompilation,
    contracts: &[ComputedSettingContract],
    providers: &[&dyn SourceSettingValues],
    source: &Source,
    ordinary: &intersect_text::EvaluatedStore,
) {
    use intersect_model::core::{
        frozen::{FrozenStore, Metamodel},
        storage::{DraftClassContract, DraftPhysicalDefaults},
    };
    use intersect_model::definitions::{bundle::SourceId, schema::MemberIdentity};
    use intersect_text::{
        draft::{DraftCapability, DraftLanguage, GrammarPolicy, OpenDraftCapability},
        setting::{CheckedDraftTextSettings, ReferenceAssignment},
    };

    struct Policy<'a>(GrammarPolicy, &'a [ComputedSettingContract]);
    impl DraftPhysicalDefaults for Policy<'_> {
        fn contracts(&self) -> &[DraftClassContract] {
            &[]
        }
    }
    impl DraftCapability for Policy<'_> {
        fn original_sources(&self) -> &[SourceId] {
            self.0.original_sources()
        }
        fn converted_sources(&self) -> &[SourceId] {
            self.0.converted_sources()
        }
        fn permits_assignment(&self, _: &str, _: &MemberIdentity, _: bool) -> bool {
            false
        }
        fn permits_computed_assignment(
            &self,
            class: &str,
            member: &MemberIdentity,
            append: bool,
        ) -> bool {
            let operation = if append {
                SettingOperation::Append
            } else {
                SettingOperation::Set
            };
            self.1.iter().any(|setting| {
                setting.class == class
                    && setting.member == *member
                    && setting.operations.contains(&operation)
            })
        }
    }

    let migration = intersect_model::migration::migrate_ecore_bundle(
        inputs.bundle.clone(),
        &Default::default(),
    )
    .unwrap();
    let policy = Default::default();
    let definition = ordinary::prepare_with_context(
        inputs,
        &migration,
        Profile::NativeV82,
        contracts,
        None,
        policy,
        policy,
    )
    .unwrap();
    let capability = Policy(GrammarPolicy::new(&definition), contracts);
    let capability = OpenDraftCapability::new(&definition, &capability).unwrap();
    let language =
        DraftLanguage::bind(&definition, &capability, AnalysisLimits::workbench()).unwrap();
    let settings = CheckedDraftTextSettings::bind(&definition, providers).unwrap();
    let mut store = FrozenStore::new(std::sync::Arc::new(
        Metamodel::freeze(definition.schema()).unwrap(),
    ));
    let mut budget = QueryBudget::new(100_000);
    let original = language.parse_runtime_into_with_settings(
        source,
        EvaluationLimits::workbench(),
        Some(&settings),
        &mut store,
        &mut budget,
    );
    assert!(
        original
            .err()
            .unwrap()
            .contains("Computed references require a linking context")
    );
    assert!(store.query(Query::Class("Doc")).unwrap().is_empty());
    let parsed = language
        .parse_runtime_into_with_deferred_settings(
            source,
            EvaluationLimits::workbench(),
            &settings,
            None,
            &mut store,
            &mut budget,
        )
        .unwrap();
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(
        parsed.unresolved_references.len(),
        ordinary.evaluation.references.len() + ordinary.evaluation.unresolved_references.len()
    );
    let mut linked = Vec::new();
    let mut unresolved = Vec::new();
    let mut append_index = 0;
    for occurrence in parsed.unresolved_references {
        let operation = occurrence.computed.unwrap();
        let index = if operation == ReferenceAssignment::Append {
            let index = append_index;
            append_index += 1;
            Some(index)
        } else {
            None
        };
        assert_eq!(occurrence.index, index);
        let candidates = store
            .query(Query::Value("name", &json!(occurrence.spelling)))
            .unwrap();
        if candidates.is_empty() {
            unresolved.push(occurrence);
            continue;
        }
        assert_eq!(candidates.len(), 1);
        let target = &candidates[0];
        let class = store.class(target).unwrap().unwrap();
        assert!(
            definition
                .schema()
                .reference_conforms("Doc", &occurrence.feature, &class)
                .unwrap()
        );
        settings
            .apply_plain(
                &mut store,
                &occurrence.owner,
                ("Doc", &occurrence.feature),
                operation.resolved_edit(target.clone()),
                &mut budget,
                None,
            )
            .unwrap();
        linked.push(intersect_text::Reference {
            uri: occurrence.uri,
            start: occurrence.start,
            end: occurrence.end,
            target: target.clone(),
        });
    }
    assert_eq!(unresolved, ordinary.evaluation.unresolved_references);
    assert_eq!(json!(linked), json!(ordinary.evaluation.references));
    let root = &store.query(Query::Class("Doc")).unwrap()[0];
    for field in ["slot", "slots"] {
        assert_eq!(
            store.value(root, field).unwrap(),
            ordinary.store.value(root, field).unwrap()
        );
    }
}

struct TestProjection(ComputedSettingContract);
impl DerivedValues for TestProjection {
    fn schema_revision(&self) -> Option<&str> {
        Some(&self.0.schema_revision)
    }
    fn supports(&self, class: &str, feature: &str) -> bool {
        class == self.0.class && feature == self.0.feature
    }
    fn read(
        &self,
        store: &dyn ModelRead,
        id: &str,
        _feature: &str,
        work: &mut QueryBudget,
    ) -> Result<serde_json::Value, String> {
        work.charge()?;
        store.value(id, "backing")?.ok_or("Missing backing".into())
    }
}
impl SettingValues for TestProjection {
    fn plan(
        &self,
        store: &dyn ModelRead,
        id: &str,
        _feature: &str,
        edit: &ComputedEdit,
        work: &mut QueryBudget,
    ) -> Result<Vec<SettingEdit>, String> {
        work.charge()?;
        let value = match edit {
            ComputedEdit::Set(value) => value.clone(),
            ComputedEdit::Append(value) => {
                let mut backing = store.value(id, "backing")?.unwrap_or_else(|| json!([]));
                backing
                    .as_array_mut()
                    .ok_or("Expected collection backing")?
                    .push(value.clone());
                backing
            }
            ComputedEdit::Unset => return Err("Unsupported operation".into()),
        };
        Ok(vec![SettingEdit::Set {
            id: id.into(),
            feature: "backing".into(),
            value,
        }])
    }
}
impl SourceSettingValues for TestProjection {
    fn contract(&self) -> &ComputedSettingContract {
        &self.0
    }
}

fn computed_projection_round_trip(containment: bool, transient_backing: bool) {
    use intersect_text::{document::DocumentServices, source_edit::SourceEditContext};
    use std::sync::Arc;
    let mut model = DefinitionSource::new(
        "memory:computed.rcore",
        SourceKind::Rcore,
        if containment {
            r#"rcore 1; package computed version "1"; metamodel "urn:computed:text" prefix c { class Root { ref backing: Leaf [1,1] containment; ref computed: Leaf [1,1] containment derived; } class Leaf { attr name: String [1,1]; } }"#
        } else if transient_backing {
            r#"rcore 1; package computed version "1"; metamodel "urn:computed:text" prefix c { class Root { attr backing: String [1,1] transient; attr computed: String [1,1] derived; } } behavior { import model "urn:computed:text" as c; projection c.Root.computed from backing writable; }"#
        } else {
            r#"rcore 1; package computed version "1"; metamodel "urn:computed:text" prefix c { class Root { attr backing: String [1,1]; attr computed: String [1,1] derived; } } behavior { import model "urn:computed:text" as c; projection c.Root.computed from backing writable; }"#
        },
    );
    if containment && transient_backing {
        model = DefinitionSource::new(
            model.id.uri,
            SourceKind::Rcore,
            model.text.replace(
                "ref backing: Leaf [1,1] containment;",
                "ref backing: Leaf [1,1] containment transient;",
            ),
        );
    }
    let mut text = DefinitionSource::new(
        "memory:computed.xtext",
        SourceKind::Xtext,
        r#"grammar independent.Computed hidden(WS)
    import "http://www.eclipse.org/emf/2002/Ecore" as ecore
    import "urn:computed:text" as c
    Root returns c::Root: 'root' computed=ID ';';
    terminal ID: ('a'..'z'|'A'..'Z')+;
    terminal WS: (' '|'\t'|'\r'|'\n')+;"#,
    );
    if containment {
        text = DefinitionSource::new(
            "memory:computed.xtext",
            SourceKind::Xtext,
            r#"grammar independent.Computed hidden(WS)
            import "http://www.eclipse.org/emf/2002/Ecore" as ecore
            import "urn:computed:text" as c
            Root returns c::Root: 'root' computed=Leaf ';';
            Leaf returns c::Leaf: name=ID;
            terminal ID: ('a'..'z'|'A'..'Z')+;
            terminal WS: (' '|'\t'|'\r'|'\n')+;"#,
        );
    }
    text.dependencies = vec![model.id.clone()];
    let inputs = BundleCompilation {
        materialized_types: vec![],
        ecore: model.id.clone(),
        namespace: "urn:computed:text".into(),
        xtext: None,
        rcore_behavior: model.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![model.clone(), text.clone()],
            namespaces: vec![],
        },
    };
    let mut structure = intersect_model::definitions::compiler::compile_structure_bundle(
        &inputs.bundle,
        &inputs.ecore,
        &inputs.namespace,
    )
    .unwrap();
    intersect_text::grammar::prepare_ecore_reference_context(&mut structure).unwrap();
    let schema = &structure;
    let contract = ComputedSettingContract {
        version: 1,
        schema_revision: schema.revision.clone(),
        class: "Root".into(),
        class_identity: schema.identity("Root"),
        feature: "computed".into(),
        member: schema
            .effective_feature("Root", "computed")
            .unwrap()
            .identity,
        provider: ProviderId {
            name: "test.inverse".into(),
            version: "1".into(),
        },
        sources: vec![model.id.clone(), text.id.clone()],
        operations: vec![SettingOperation::Set],
    };
    let mut selected = inputs.clone();
    selected.xtext = Some(text.id);
    if containment {
        assert!(ordinary::compile(selected.clone(), Profile::NativeV80).is_err());
    }
    let package = ordinary::compile_with_context(
        selected,
        Profile::NativeV80,
        std::slice::from_ref(&contract),
        None,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let language = Arc::new(
        DocumentLanguage::prepare_with_context(
            &package,
            std::slice::from_ref(&contract),
            None,
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap(),
    );
    let provider = TestProjection(contract);
    let settings = TextSettings::new(language.package(), &inputs.bundle, &[&provider]).unwrap();
    let mut context = SourceEditContext::new(DocumentServices {
        settings: Some(&settings),
        derived: Some(&provider),
        ..Default::default()
    });
    let source = Source {
        uri: "computed.test".into(),
        text: "root hello ;\r\n".into(),
    };
    let mut session = SourceEditSession::new_with_context(
        Arc::clone(&language),
        std::slice::from_ref(&source),
        EvaluationLimits::workbench(),
        &mut context,
    )
    .unwrap();
    let mut candidate = session.model().clone();
    let root = candidate
        .elements
        .iter()
        .find(|e| e.class == "Root")
        .unwrap();
    let (id, field) = if containment {
        (root.values["backing"].as_str().unwrap().to_owned(), "name")
    } else {
        (root.id.clone(), "backing")
    };
    candidate
        .edit(
            &session.package().schema,
            &[(id, field.into(), json!("changed"))],
        )
        .unwrap();
    let plan = session
        .plan_using_context(&candidate, Default::default(), &mut context)
        .unwrap();
    session.adopt(plan).unwrap();
    assert_eq!(
        session.sources()[0].text,
        source.text.replace("hello", "changed")
    );
    let serializer = CanonicalSerializer::new_shared(
        Arc::clone(&language),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    assert!(
        serializer
            .serialize_using_services(
                session.model(),
                &mut DocumentServices {
                    settings: Some(&settings),
                    derived: Some(&provider),
                    ..Default::default()
                }
            )
            .unwrap()
            .sources[0]
            .text
            .contains("changed")
    );
    if transient_backing {
        struct Corrupt;
        impl intersect_text::serialization::TextFormatter for Corrupt {
            fn format(
                &self,
                _package: &intersect_text::package::Package,
                _model: &intersect_model::core::model::Model,
                source: &Source,
            ) -> Result<String, String> {
                Ok(source.text.replace("changed", "wrong"))
            }
        }
        let error = serializer
            .serialize_using_services(
                session.model(),
                &mut DocumentServices {
                    settings: Some(&settings),
                    derived: Some(&provider),
                    formatter: Some(&Corrupt),
                    ..Default::default()
                },
            )
            .unwrap_err();
        assert!(error.contains("computed"), "{error}");
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unassigned_text_uses_model_values_and_retained_source_without_bypassing_verification() {
    use intersect_text::{
        document::DocumentServices,
        serialization::{UnassignedSpelling, UnassignedText},
        text_services::{TextServiceProvider, TextServices},
    };
    use std::{rc::Rc, sync::Arc};
    struct Plural;
    impl UnassignedText for Plural {
        fn spelling(
            &self,
            _package: &intersect_text::package::Package,
            _model: &intersect_model::core::model::Model,
            value: UnassignedSpelling<'_>,
        ) -> Result<Option<String>, String> {
            if value.rule.rsplit("::").next() != Some("Plural") {
                return Ok(None);
            }
            if let Some(original) = value.original
                && original != "item"
                && original != "items"
            {
                return Err(format!("Wrong retained unassigned node: {original:?}"));
            }
            Ok(Some(
                if value.owner.ok_or("Missing Count owner")?.values["count"] == json!(1) {
                    "item"
                } else {
                    "items"
                }
                .into(),
            ))
        }
    }
    impl TextServiceProvider for Plural {
        fn unassigned(&self) -> Option<&dyn UnassignedText> {
            Some(self)
        }
    }
    let structure = r#"rcore 1; package phrases version "1"; metamodel "urn:general-text" prefix p { class Count { attr count: Int32 [1,1]; } }"#;
    let grammar = r#"grammar independent.Phrases with org.eclipse.xtext.common.Terminals
    import "urn:general-text" as p
    import "http://www.eclipse.org/emf/2002/Ecore" as ecore
    Count returns p::Count: 'count' count=INT Plural ';';
    Plural returns ecore::EString: 'item' | 'items';"#;
    let language = Arc::new(language(structure, grammar));
    let services = TextServices::new(Rc::new(Plural));
    let source = Source {
        uri: "phrases.test".into(),
        text: "count 2 items; // preserve\r\n".into(),
    };
    let mut session = SourceEditSession::new_with_services(
        Arc::clone(&language),
        std::slice::from_ref(&source),
        EvaluationLimits::workbench(),
        services.clone(),
    )
    .unwrap();
    let serializer = CanonicalSerializer::new_shared(
        Arc::clone(&language),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let canonical = serializer
        .serialize_with_native_services(session.model(), &services)
        .unwrap();
    assert!(canonical.sources[0].text.contains("2 items"));
    let mut candidate = session.model().clone();
    let id = candidate.elements[0].id.clone();
    candidate
        .edit(&session.package().schema, &[(id, "count".into(), json!(1))])
        .unwrap();
    let plan = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(plan.sources()[0].text, "count 1 item; // preserve\r\n");
    session.adopt(plan).unwrap();
    let exact = session.plan(session.model(), Default::default()).unwrap();
    assert!(exact.patches().is_empty());
    struct Bad;
    impl UnassignedText for Bad {
        fn spelling(
            &self,
            _package: &intersect_text::package::Package,
            _model: &intersect_model::core::model::Model,
            _value: UnassignedSpelling<'_>,
        ) -> Result<Option<String>, String> {
            Ok(Some("items injected".into()))
        }
    }
    let rejecting = CanonicalSerializer::new_shared(
        language,
        EvaluationLimits::workbench(),
        SerializationLimits {
            steps: 20_000,
            output_bytes: 8_000,
            ..Default::default()
        },
    );
    assert!(
        rejecting
            .serialize_using_services(
                session.model(),
                &mut DocumentServices {
                    unassigned: Some(&Bad),
                    ..Default::default()
                }
            )
            .is_err()
    );
    assert_eq!(session.sources()[0].text, "count 1 item; // preserve\r\n");
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn empty_gap_preservation_uses_the_parser_to_insert_required_separators() {
    let structure = r#"rcore 1; package gaps version "1"; metamodel "urn:general-text" prefix g { class Root { attr name: String [1,1]; attr colon: Bool [0,1]; } }"#;
    let grammar = r#"grammar independent.Gaps with org.eclipse.xtext.common.Terminals
    import "urn:general-text" as g
    Root returns g::Root: 'root' colon?=':'? name=ID ';';"#;
    let source = Source {
        uri: "gaps.test".into(),
        text: "root:abc; // preserve\r\n".into(),
    };
    let mut session = SourceEditSession::new(
        language(structure, grammar),
        std::slice::from_ref(&source),
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let mut candidate = session.model().clone();
    let id = candidate.elements[0].id.clone();
    candidate
        .edit(
            &session.package().schema,
            &[(id, "colon".into(), json!(false))],
        )
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(proposal.sources()[0].text, "root abc; // preserve\r\n");
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "abc"), session.model().elements[0].id);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn transient_attributes_and_subtrees_preserve_runtime_state_through_text_and_history() {
    let structure = r#"rcore 1; package caches version "1"; metamodel "urn:general-text" prefix c {
      class Root { attr name: String [1,1]; attr cache: Int32 [0,1] transient unsettable; ref cached: Cache [0,*] containment transient; }
      class Cache { attr name: String [1,1]; }
    }"#;
    let grammar = r#"grammar independent.Caches with org.eclipse.xtext.common.Terminals
      import "urn:general-text" as c
      Root returns c::Root: 'root' name=ID ';';"#;
    let prepared = language(structure, grammar);
    let mut session = SourceEditSession::new(
        prepared,
        &[Source {
            uri: "caches.test".into(),
            text: "root Main; // source stays authored\r\n".into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let root = named(&session, "Main");
    let saved = session.checkpoint();
    let mut candidate = session.model().clone();
    let schema = &session.package().schema;
    candidate
        .create(schema, "runtime-cache", "Cache", "caches.test", 0, 0)
        .unwrap();
    candidate
        .edit(
            schema,
            &[
                (root.clone(), "name".into(), json!("Renamed")),
                (root.clone(), "cache".into(), json!(7)),
                ("runtime-cache".into(), "name".into(), json!("runtime")),
                (root.clone(), "cached".into(), json!(["runtime-cache"])),
            ],
        )
        .unwrap();
    let serializer = CanonicalSerializer::new(
        language(structure, grammar),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let canonical = serializer.serialize(&candidate).unwrap();
    assert_eq!(canonical.identities.len(), 1);
    assert_eq!(
        canonical
            .analysis
            .valid_model
            .as_ref()
            .unwrap()
            .model
            .elements
            .len(),
        1
    );
    assert!(!canonical.sources[0].text.contains("runtime"));
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(
        proposal.sources()[0].text,
        "root Renamed; // source stays authored\r\n"
    );
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "runtime"), "runtime-cache");
    assert!(
        session
            .model()
            .is_set(&session.package().schema, &root, "cache")
            .unwrap()
    );
    let before = session.sources()[0].text.clone();
    let revision = session.model().resources["caches.test"].content_revision;
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[
                (root.clone(), "cache".into(), json!(8)),
                ("runtime-cache".into(), "name".into(), json!("cached again")),
            ],
        )
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert!(proposal.patches().is_empty());
    session.adopt(proposal).unwrap();
    assert_eq!(session.sources()[0].text, before);
    assert_eq!(
        session
            .model()
            .elements
            .iter()
            .find(|element| element.id == root)
            .unwrap()
            .values["cache"],
        json!(8)
    );
    assert!(session.model().resources["caches.test"].content_revision > revision);
    let restored = session.plan_restore(&saved).unwrap();
    session.adopt(restored).unwrap();
    assert_eq!(session.model().elements.len(), 1);
    assert_eq!(named(&session, "Main"), root);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn custom_transient_members_share_persistent_graph_verification_and_stable_handles() {
    use intersect_text::{
        serialization::{TransientValue, TransientValues, default_transient},
        text_services::{TextServiceProvider, TextServices},
    };
    use std::{rc::Rc, sync::Arc};
    struct Policy;
    impl TransientValues for Policy {
        fn is_transient(
            &self,
            package: &intersect_text::package::Package,
            model: &intersect_model::core::model::Model,
            value: TransientValue<'_>,
        ) -> Result<bool, String> {
            if value.feature == "children" && value.index.is_some() {
                let id = value.value.as_str().ok_or("Expected child ID")?;
                return Ok(model
                    .elements
                    .iter()
                    .any(|element| element.id == id && element.class == "Cache"));
            }
            default_transient(package, value)
        }
    }
    impl TextServiceProvider for Policy {
        fn transient(&self) -> Option<&dyn TransientValues> {
            Some(self)
        }
    }
    let structure = r#"rcore 1; package mixed version "1"; metamodel "urn:general-text" prefix m {
      abstract class Entry { attr name: String [1,1]; }
      class Root { attr name: String [1,1]; ref children: Entry [0,*] containment; }
      class Leaf extends Entry {} class Cache extends Entry {}
    }"#;
    let grammar = r#"grammar independent.Mixed with org.eclipse.xtext.common.Terminals
      import "urn:general-text" as m
      Root returns m::Root: 'root' name=ID '{' children+=Leaf* '}';
      Leaf returns m::Leaf: 'leaf' name=ID ';';"#;
    let prepared = Arc::new(language(structure, grammar));
    let services = TextServices::new(Rc::new(Policy));
    let source = Source {
        uri: "mixed.test".into(),
        text: "root R { leaf first; /* keep */ leaf last; }\r\n".into(),
    };
    let mut session = SourceEditSession::new_with_services(
        Arc::clone(&prepared),
        std::slice::from_ref(&source),
        EvaluationLimits::workbench(),
        services.clone(),
    )
    .unwrap();
    let saved = session.checkpoint();
    let root = named(&session, "R");
    let first = named(&session, "first");
    let last = named(&session, "last");
    let mut candidate = session.model().clone();
    candidate
        .create(
            &session.package().schema,
            "cache",
            "Cache",
            "mixed.test",
            0,
            0,
        )
        .unwrap();
    candidate
        .edit(
            &session.package().schema,
            &[
                ("cache".into(), "name".into(), json!("hidden")),
                (
                    root.clone(),
                    "children".into(),
                    json!([first, "cache", last]),
                ),
            ],
        )
        .unwrap();
    let serializer = CanonicalSerializer::new_shared(
        prepared,
        EvaluationLimits::workbench(),
        Default::default(),
    );
    assert!(serializer.serialize(&candidate).is_err());
    let generated = serializer
        .serialize_with_native_services(&candidate, &services)
        .unwrap();
    assert_eq!(generated.identities.len(), 3);
    assert!(!generated.sources[0].text.contains("hidden"));
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(proposal.sources()[0].text, source.text);
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "first"), first);
    assert_eq!(named(&session, "last"), last);
    assert_eq!(named(&session, "hidden"), "cache");
    assert_eq!(
        session
            .model()
            .elements
            .iter()
            .find(|element| element.id == root)
            .unwrap()
            .values["children"],
        json!([first, "cache", last])
    );
    let restored = session.plan_restore(&saved).unwrap();
    session.adopt(restored).unwrap();
    assert_eq!(session.model().elements.len(), 3);
    assert_eq!(session.sources()[0].text, source.text);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn empty_object_entries_generate_and_retain_resources_through_root_lifecycle() {
    use intersect_model::core::storage::{
        self, DeleteRequest, DeleteSelection, IncomingReferences, StructuralContext,
    };
    let structure = r#"rcore 1; package empty version "1"; metamodel "urn:general-text" prefix e { class Root { attr name: String [1,1]; } }"#;
    let grammar = r#"grammar independent.Empty with org.eclipse.xtext.common.Terminals
      import "urn:general-text" as e
      import "http://www.eclipse.org/emf/2002/Ecore" as ecore
      Root returns e::Root: 'header' Stamp (name=ID ';')?;
      Stamp returns ecore::EString: 'v1' | 'v2';"#;
    let source = Source {
        uri: "empty.test".into(),
        text: "// header comment\r\nheader v2 /* empty */\r\n".into(),
    };
    let mut session = SourceEditSession::new(
        language(structure, grammar),
        std::slice::from_ref(&source),
        EvaluationLimits::workbench(),
    )
    .unwrap();
    assert!(session.model().elements.is_empty());
    assert!(session.model().resources["empty.test"].roots.is_empty());
    let serializer = CanonicalSerializer::new(
        language(structure, grammar),
        EvaluationLimits::workbench(),
        Default::default(),
    );
    let canonical = serializer.serialize(session.model()).unwrap();
    assert!(canonical.identities.is_empty());
    assert!(canonical.sources[0].text.contains("header"));
    struct Stamp;
    impl intersect_text::serialization::UnassignedText for Stamp {
        fn spelling(
            &self,
            _package: &intersect_text::package::Package,
            _model: &intersect_model::core::model::Model,
            value: intersect_text::serialization::UnassignedSpelling<'_>,
        ) -> Result<Option<String>, String> {
            if value.owner.is_some() || value.resource != "empty.test" {
                return Err("Wrong rootless spelling context".into());
            }
            Ok(Some("v2".into()))
        }
    }
    let selected = serializer
        .serialize_using_services(
            session.model(),
            &mut intersect_text::document::DocumentServices {
                unassigned: Some(&Stamp),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(selected.sources[0].text.contains("v2"));
    assert_eq!(
        session
            .plan(session.model(), Default::default())
            .unwrap()
            .sources()[0]
            .text,
        source.text
    );
    let original = session.checkpoint();
    let mut candidate = session.model().clone();
    candidate
        .create(&session.package().schema, "new", "Root", "empty.test", 0, 0)
        .unwrap();
    candidate
        .edit(
            &session.package().schema,
            &[("new".into(), "name".into(), json!("created"))],
        )
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert!(proposal.sources()[0].text.contains("v2"));
    assert!(
        proposal.sources()[0]
            .text
            .starts_with("// header comment\r\nheader v2")
    );
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "created"), "new");
    let mut store = intersect_model::core::frozen::FrozenStore::from_materialized(
        &session.package().schema,
        session.model(),
    )
    .unwrap();
    StructuralContext {
        schema: &session.package().schema,
        conversions: None,
    }
    .delete(
        &mut store,
        DeleteRequest {
            roots: &["new"],
            selection: DeleteSelection::Subtrees,
            incoming: IncomingReferences::Reject,
        },
        &mut QueryBudget::new(1_000_000),
    )
    .unwrap();
    let candidate = storage::export(&store).unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert!(proposal.sources()[0].text.contains("v2"));
    assert!(
        proposal.sources()[0]
            .text
            .starts_with("// header comment\r\nheader v2")
    );
    session.adopt(proposal).unwrap();
    assert!(session.model().elements.is_empty());
    assert_eq!(session.model().resources.len(), 1);
    session
        .adopt(session.plan_restore(&original).unwrap())
        .unwrap();
    assert_eq!(session.sources()[0].text, source.text);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn negated_terminal_witnesses_include_unicode_complements() {
    let structure = r#"rcore 1; package unicode version "1"; metamodel "urn:general-text" prefix u { class Root { attr name: String [1,1]; } }"#;
    let grammar = r#"grammar independent.Unicode with org.eclipse.xtext.common.Terminals
      import "urn:general-text" as u
      import "http://www.eclipse.org/emf/2002/Ecore" as ecore
      Root returns u::Root: 'root' name=ID MARK ';';
      terminal MARK: !('\u0000'..'\u007F');"#;
    // MARK consumes one UTF-16 unit; the independent input uses a BMP scalar.
    let source = Source {
        uri: "unicode.test".into(),
        text: "root original Ω;".into(),
    };
    let session = SourceEditSession::new(
        language(structure, grammar),
        &[source],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let output = CanonicalSerializer::new(
        language(structure, grammar),
        EvaluationLimits::workbench(),
        Default::default(),
    )
    .serialize(session.model())
    .unwrap();
    assert!(!output.sources[0].text.is_ascii());
    assert_eq!(output.identities.len(), 1);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn moving_syntax_into_a_different_hidden_context_retains_comments_where_legal() {
    let structure = r#"rcore 1; package hiddenMove version "1"; metamodel "urn:general-text" prefix h {
        class Root { ref loose: Item [0,*] containment; ref tight: Item [0,*] containment; }
        class Item { attr name: String [1,1]; }
    }"#;
    let grammar = r#"grammar independent.HiddenMove with org.eclipse.xtext.common.Terminals
        import "urn:general-text" as h
        Root returns h::Root: {h::Root} 'loose' loose+=Loose* 'tight' tight+=Tight*;
        Loose returns h::Item: Item;
        Tight returns h::Item hidden(): Item;
        Item returns h::Item: '[' name=ID ']' ';';"#;
    let source = Source {
        uri: "hidden.test".into(),
        text: "loose\r\n [ /* keep comment */ one ] ; // inline\r\n tight".into(),
    };
    let mut session = SourceEditSession::new(
        language(structure, grammar),
        std::slice::from_ref(&source),
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let original = session.checkpoint();
    let root = session
        .model()
        .elements
        .iter()
        .find(|object| object.class == "Root")
        .unwrap()
        .id
        .clone();
    let item = named(&session, "one");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[
                (root.clone(), "loose".into(), json!([])),
                (root, "tight".into(), json!([item])),
            ],
        )
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(
        proposal.sources()[0]
            .text
            .matches("/* keep comment */")
            .count(),
        1
    );
    assert_eq!(proposal.sources()[0].text.matches("// inline").count(), 1);
    assert!(proposal.sources()[0].text.contains("[one];"));
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "one"), item);
    session
        .adopt(session.plan_restore(&original).unwrap())
        .unwrap();
    assert_eq!(session.sources()[0].text, source.text);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn grammar_defined_hidden_separators_generate_and_preserve_without_whitespace_assumptions() {
    let structure = r#"rcore 1; package pad version "1"; metamodel "urn:general-text" prefix p { class Root { attr name: String [1,1]; } }"#;
    for (hidden, input, expected) in [
        ("terminal PAD: '#'+;", "root###Main;", "#"),
        (
            "terminal PAD: '/*' -> '*/';",
            "root/* authored */Main;",
            "/**/",
        ),
    ] {
        let grammar = format!(
            r#"grammar independent.Pad hidden(PAD)
            import "urn:general-text" as p
            import "http://www.eclipse.org/emf/2002/Ecore" as ecore
            Root returns p::Root: 'root' name=ID ';';
            terminal ID: ('a'..'z'|'A'..'Z')+;
            {hidden}"#
        );
        let source = Source {
            uri: "pad.test".into(),
            text: input.into(),
        };
        let mut session = SourceEditSession::new(
            language(structure, &grammar),
            std::slice::from_ref(&source),
            EvaluationLimits::workbench(),
        )
        .unwrap();
        let output = CanonicalSerializer::new(
            language(structure, &grammar),
            EvaluationLimits::workbench(),
            Default::default(),
        )
        .serialize(session.model())
        .unwrap();
        assert!(output.sources[0].text.contains(expected));
        let root = named(&session, "Main");
        let mut candidate = session.model().clone();
        candidate
            .edit(
                &session.package().schema,
                &[(root, "name".into(), json!("Changed"))],
            )
            .unwrap();
        let proposal = session.plan(&candidate, Default::default()).unwrap();
        assert_eq!(proposal.sources()[0].text, input.replace("Main", "Changed"));
        session.adopt(proposal).unwrap();
        assert_eq!(
            session
                .plan(session.model(), Default::default())
                .unwrap()
                .sources()[0]
                .text,
            session.sources()[0].text
        );
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v81_builtin_terminal_and_parser_returns_share_all_scalar_codecs() {
    use intersect_model::definitions::scalars::Builtin;
    let examples = [
        ("EString", "hello Ω"),
        ("EBoolean", "true"),
        ("EByte", "-128"),
        ("EShort", "32767"),
        ("EInt", "2147483647"),
        ("ELong", "9223372036854775807"),
        ("EBooleanObject", "false"),
        ("EByteObject", "127"),
        ("EShortObject", "-32768"),
        ("EIntegerObject", "-2147483648"),
        ("ELongObject", "-9223372036854775808"),
        ("EFloat", "-0.0"),
        ("EDouble", "Infinity"),
        ("EFloatObject", "NaN"),
        ("EDoubleObject", "1.23456789"),
        ("EBigInteger", "123456789012345678901234567890"),
        ("EBigDecimal", "123.4500"),
        ("EDate", "1970-01-01T00:00:00.000+0000"),
        ("EByteArray", "00ffA1"),
        ("EChar", "Ω"),
        ("ECharacterObject", "Z"),
    ];
    for (name, lexical) in examples {
        let codec = Builtin::named(name).unwrap();
        let expected = codec
            .parse(lexical)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let structure = format!(
            r#"rcore 1; package scalars version "1"; metamodel "urn:general-text" prefix s {{
            class Root {{ attr value: {name} [1,1]; }}
        }}"#
        );
        for parser_rule in [false, true] {
            let rules = if !parser_rule {
                format!(
                    "Root returns s::Root: value=VALUE; terminal VALUE returns ecore::{name}: .+;"
                )
            } else if name == "EBoolean" {
                "Root returns s::Root: value=Value; Value returns ecore::EBoolean: 'true' | 'false';".into()
            } else {
                format!(
                    "Root returns s::Root: value=Value; Value returns ecore::{name}: RAW; terminal RAW: .+;"
                )
            };
            let grammar = format!(
                r#"grammar independent.Scalars hidden()
                import "urn:general-text" as s
                import "http://www.eclipse.org/emf/2002/Ecore" as ecore
                {rules}"#
            );
            let package = ordinary::compile(compilation(&structure, &grammar), Profile::NativeV81)
                .unwrap_or_else(|error| panic!("{name} parser={parser_rule}: {error:?}"));
            let prepared = DocumentLanguage::prepare(
                &package,
                Default::default(),
                AnalysisLimits::workbench(),
            )
            .unwrap();
            let source = Source {
                uri: "scalar.test".into(),
                text: lexical.into(),
            };
            let mut session = SourceEditSession::new(
                prepared,
                std::slice::from_ref(&source),
                EvaluationLimits::workbench(),
            )
            .unwrap_or_else(|error| panic!("{name} parser={parser_rule}: {error}"));
            assert_eq!(
                session.model().elements[0].values["value"],
                expected,
                "{name}, parser={parser_rule}"
            );
            let canonical = CanonicalSerializer::new(
                language_with_profile(&structure, &grammar, Profile::NativeV81),
                EvaluationLimits::workbench(),
                Default::default(),
            )
            .serialize(session.model())
            .unwrap_or_else(|error| panic!("{name} parser={parser_rule}: {error}"));
            assert_eq!(
                canonical.analysis.valid_model.unwrap().model.elements[0].values["value"],
                expected,
                "{name}"
            );
            assert_eq!(
                session
                    .plan(session.model(), Default::default())
                    .unwrap()
                    .sources()[0]
                    .text,
                lexical
            );
            let replacement = match name {
                "EString" => "changed Ω",
                "EBoolean" => "false",
                "EBooleanObject" => "true",
                "EDate" => "2001-02-03T04:05:06.007+0000",
                "EByteArray" => "ABCD",
                "EChar" | "ECharacterObject" => "Q",
                "EBigDecimal" => "7.00",
                _ => "1",
            };
            let value = codec.parse(replacement).unwrap();
            let mut candidate = session.model().clone();
            let id = candidate.elements[0].id.clone();
            candidate
                .edit(
                    &session.package().schema,
                    &[(id.clone(), "value".into(), value.clone())],
                )
                .unwrap();
            let proposal = session
                .plan(&candidate, Default::default())
                .unwrap_or_else(|error| panic!("{name} edit parser={parser_rule}: {error}"));
            assert_eq!(
                proposal.sources()[0].text,
                codec.format(&value).unwrap().unwrap(),
                "{name} preserving edit"
            );
            session.adopt(proposal).unwrap();
            assert_eq!(session.model().elements[0].id, id);
            assert_eq!(session.model().elements[0].values["value"], value);
            if name == "ELong" {
                assert!(
                    ordinary::compile(compilation(&structure, &grammar), Profile::NativeV80)
                        .is_err()
                );
            }
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_full_predicate_declaration_order_matches_generated_xtext() {
    let nested_predicates = include_str!(
        "../../../fixtures/xtext/prediction/branching-nested-predicates-observations.json"
    );
    let called_overlapping_return = include_str!(
        "../../../fixtures/xtext/prediction/branching-called-overlapping-return-observations.json"
    );
    let overlapping_return = include_str!(
        "../../../fixtures/xtext/prediction/branching-overlapping-return-observations.json"
    );
    let shared_return = include_str!(
        "../../../fixtures/xtext/prediction/branching-shared-return-observations.json"
    );
    let unequal = include_str!(
        "../../../fixtures/xtext/prediction/branching-unequal-full-predicates-observations.json"
    );
    let full_only = include_str!(
        "../../../fixtures/xtext/prediction/branching-full-predicates-observations.json"
    );
    let branching = include_str!(
        "../../../fixtures/xtext/prediction/branching-predicate-hidden-return-observations.json"
    );
    let mixed = include_str!(
        "../../../fixtures/xtext/prediction/mixed-predicate-hidden-return-observations.json"
    );
    let nested =
        include_str!("../../../fixtures/xtext/prediction/nested-hidden-return-observations.json");
    for (observations, grammars, cases) in [
        (nested_predicates, 13, 351),
        (called_overlapping_return, 4, 108),
        (overlapping_return, 4, 108),
        (shared_return, 14, 378),
        (unequal, 10, 230),
        (full_only, 13, 260),
        (branching, 7, 140),
        (mixed, 7, 128),
        (nested, 6, 116),
    ] {
        check_generated_models_with_unbounded(observations, grammars, cases, true, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models_with_unbounded(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            cases,
            true,
            true,
        );
    }
    check_generated_models_with_unbounded(
        include_str!("../../../fixtures/xtext/guard-sequences/declaration-order-observations.json"),
        25,
        200,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!("../../../fixtures/xtext/prediction/scoped-hidden-choice-observations.json"),
        3,
        27,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/prediction/long-scoped-hidden-choice-observations.json"
        ),
        4,
        44,
        true,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_partially_overlapping_choices_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/parser-quantifiers/emitted-choice-observations.json"),
        6,
        4,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/unguarded-overlap-observations.json"),
        6,
        37,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_prefix_and_quantifier_choices_match_xtext() {
    check_generated_models_with_unbounded(
        include_str!("../../../fixtures/xtext/prediction/full-repeat-failure-observations.json"),
        8,
        104,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/prediction/full-repeat-table-cutoff-observations.json"
        ),
        4,
        40,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/prediction/fragment-repeat-predicate-observations.json"
        ),
        2,
        25,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/prediction/required-repeat-decision-observations.json"
        ),
        6,
        51,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/prediction/required-repeat-continuation-observations.json"
        ),
        3,
        18,
        true,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/nested-predicate-completion-observations.json"
        ),
        15,
        76,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/nested-predicate-choice-observations.json"
        ),
        23,
        200,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/projected-prefix-observations.json"),
        12,
        143,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/projected-compound-prefix-observations.json"
        ),
        13,
        205,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/scoped-empty-repeat-admission-observations.json"
        ),
        8,
        36,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/scoped-nullable-repeat-observations.json"),
        6,
        25,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/scoped-branch-observations.json"),
        16,
        78,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/guarded-nullable-member-observations.json"
        ),
        20,
        58,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/guarded-nested-repeat-observations.json"),
        16,
        40,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/guarded-compound-repeat-observations.json"
        ),
        10,
        31,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/guarded-terminal-repeat-observations.json"
        ),
        15,
        37,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/guarded-repeat-lookahead-observations.json"
        ),
        19,
        65,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/required-repeat-lookahead-observations.json"
        ),
        12,
        73,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/shared-choice-boundary-observations.json"),
        10,
        28,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/prefix-choice-observations.json"),
        10,
        72,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/continuation-choice-observations.json"),
        7,
        84,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/prediction/guarded-continuation-choice-observations.json"
        ),
        7,
        66,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/nullable-dispatch-observations.json"),
        10,
        33,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/prediction/composed-decisions-observations.json"),
        12,
        53,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_first_token_declaration_order_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/first-token-predicates/empty-entry-observations.json"
        ),
        18,
        12,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/first-token-predicates/decision-order-observations.json"
        ),
        14,
        130,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_predicates_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/current-object-observations.json"),
        8,
        26,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/current-replacement-observations.json"),
        8,
        15,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/singleton-empty-member-observations.json"),
        17,
        4,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/nested-empty-member-observations.json"),
        35,
        27,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/all-disabled-observations.json"),
        25,
        13,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/guarded-observations.json"),
        11,
        9,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/specialized-single-member-observations.json"
        ),
        6,
        30,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/predicate-observations.json"),
        26,
        203,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/scoped-first-observations.json"),
        2,
        30,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/transitive-scoped-predicate-observations.json"
        ),
        4,
        24,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_member_order_matches_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/recursive-token-observations.json"),
        2,
        28,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/shared-follower-open-gap-observations.json"
        ),
        6,
        216,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/overlapping-choice-nullable-member-observations.json"
        ),
        18,
        588,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/recursive-choice-nullable-member-observations.json"
        ),
        12,
        354,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/nested-call-nullable-member-observations.json"
        ),
        12,
        294,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/scoped-and-recursive-nullable-member-observations.json"
        ),
        12,
        267,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/called-and-repeated-nullable-member-observations.json"
        ),
        12,
        240,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/compound-optional-member-observations.json"
        ),
        12,
        216,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/overlapping-consuming-and-nullable-members-observations.json"
        ),
        24,
        363,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/partially-overlapping-nullable-member-observations.json"
        ),
        12,
        140,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/multiple-nullable-backtracking-member-observations.json"
        ),
        14,
        151,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/mixed-nullable-backtracking-nullable-caller-observations.json"
        ),
        14,
        146,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/mixed-nullable-backtracking-multiple-callers-observations.json"
        ),
        12,
        144,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/mixed-nullable-backtracking-disjoint-exit-observations.json"
        ),
        10,
        88,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/mixed-nullable-backtracking-exit-observations.json"
        ),
        8,
        68,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/mixed-nullable-shared-exit-observations.json"
        ),
        11,
        96,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/mixed-nullable-required-member-observations.json"
        ),
        13,
        118,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/subset-nullable-member-observations.json"),
        5,
        30,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/wide-overlapping-member-observations.json"),
        8,
        43,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/wide-shared-member-prefix-observations.json"
        ),
        4,
        32,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/nested-unordered-continuation-observations.json"
        ),
        13,
        77,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/unordered-group-recovery-observations.json"
        ),
        16,
        119,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/required-nullable-member-observations.json"
        ),
        10,
        101,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/equivalent-required-member-observations.json"
        ),
        89,
        947,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/unordered/independent-member-width-observations.json"
        ),
        30,
        173,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/first-token-exit-observations.json"),
        197,
        1321,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/declaration-reserve-observations.json"),
        12,
        148,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/unordered/exact-declaration-grant-observations.json"),
        4,
        9,
        true,
    );
    check_unchanged_sitemap();
}

fn check_unchanged_sitemap() {
    use intersect_text::{grammar::SourceLimits, inference::InferenceRequest};
    use serde_json::Value;

    let [oracle]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/compatibility/upstream/openhab-sitemap/Sitemap.observations.json"
    ))
    .unwrap();
    let source =
        include_str!("../../../fixtures/compatibility/upstream/openhab-sitemap/Sitemap.xtext");
    assert_eq!(oracle["source"], source);
    let terminals = standard_terminals();
    let mut grammar = DefinitionSource::new("memory:Sitemap.xtext", SourceKind::Xtext, source);
    grammar.dependencies.push(terminals.id.clone());
    let request = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![terminals, grammar],
            namespaces: vec![],
        },
    };
    let bounds = SourceLimits {
        declarations: 224,
        ..Default::default()
    };
    let language = request
        .compile_with_selected_profile(bounds, Some(Profile::NativeV82), &[], None, None)
        .unwrap();
    let package = language.package();
    let document = DocumentLanguage::prepare(
        package,
        package.source_policy.unwrap(),
        AnalysisLimits::workbench(),
    )
    .unwrap();
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 272);
    for case in cases {
        let input = [Source {
            uri: "memory:sample.sitemap".into(),
            text: case["text"].as_str().unwrap().into(),
        }];
        let limits = EvaluationLimits::workbench();
        let direct = intersect_text::evaluate_with_limits(package, &input, limits);
        let parsed = document.analyze_sources(&input, None, limits).unwrap();
        let accepted = case["accepted"].as_bool().unwrap();
        assert_eq!(direct.diagnostics.is_empty(), accepted, "{case}");
        assert_eq!(parsed.valid_model.is_some(), accepted, "{case}");
        let issues = parsed.snapshots[0]
            .syntax_diagnostics()
            .map(|diagnostic| diagnostic.unwrap().issue)
            .collect::<Vec<_>>();
        let ranges = issues
            .iter()
            .map(|issue| (issue.range.start, issue.range.end))
            .collect::<Vec<_>>();
        let expected_issues = case["syntax_diagnostics"].as_array().unwrap();
        let expected_ranges = expected_issues
            .iter()
            .map(|issue| {
                (
                    issue["utf16_start"].as_u64().unwrap() as usize,
                    issue["utf16_end"].as_u64().unwrap() as usize,
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(ranges, expected_ranges, "{case}");
        let expected_messages: Vec<_> = expected_issues
            .iter()
            .map(|issue| match issue["message"].as_str().unwrap() {
                message if xtext_unordered_membership_failure(message) => {
                    "Required unordered group member is missing"
                }
                "Character   is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark." => {
                    "Invalid EBigDecimal rule literal: Invalid decimal significand"
                }
                message => message,
            })
            .collect();
        let messages: Vec<_> = issues.iter().map(|issue| issue.message.as_str()).collect();
        assert_eq!(messages, expected_messages, "{case}");
        let direct_issues: Vec<_> = direct
            .diagnostics
            .iter()
            .map(|issue| {
                let text = &input[0].text;
                let start = text[..issue.start].encode_utf16().count();
                let end = text[..issue.end].encode_utf16().count();
                ((start, end), issue.message.as_str())
            })
            .collect();
        let expected: Vec<_> = expected_ranges.into_iter().zip(expected_messages).collect();
        assert_eq!(direct_issues, expected, "{case}");
        let graph = if let Some(model) = parsed.valid_model {
            assert_eq!(direct.model, model.model, "{case}");
            project_generated_graph(
                &package.schema,
                model
                    .model
                    .elements
                    .iter()
                    .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
            )
        } else {
            let recovered = parsed.recovered.unwrap();
            project_generated_graph(
                &package.schema,
                recovered
                    .objects
                    .iter()
                    .map(|object| (object.id(), object.class(), object.values())),
            )
        };
        assert_eq!(
            sitemap_containment_tree(graph),
            sitemap_containment_tree(case["model"].as_array().unwrap().clone()),
            "{case}"
        );
    }
}

fn sitemap_containment_tree(mut graph: Vec<serde_json::Value>) -> serde_json::Value {
    fn expand(value: &mut serde_json::Value, objects: &mut [serde_json::Value]) {
        if let Some(items) = value.as_array_mut() {
            for item in items {
                expand(item, objects);
            }
        } else if let Some(index) = value["object"].as_u64() {
            let target = take_node(objects, index.try_into().unwrap());
            assert_eq!(value["class"], target["class"]);
            *value = target;
        }
    }
    fn take_node(objects: &mut [serde_json::Value], index: usize) -> serde_json::Value {
        let mut node = std::mem::take(&mut objects[index]);
        for value in node["values"].as_object_mut().unwrap().values_mut() {
            expand(value, objects);
        }
        node
    }

    // Each object belongs to exactly one containment position. Preserve the
    // order within each feature while ignoring the graph's flat enumeration.
    let root = take_node(&mut graph, 0);
    assert!(graph.iter().all(serde_json::Value::is_null));
    root
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_eclipse_gef_dot_attribute_grammars_match_xtext() {
    check_eclipse_gef_dot_grammars(
        include_str!("../../../fixtures/compatibility/upstream/eclipse-gef-dot/observations.json"),
        64,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_eclipse_gef_dot_attribute_grammars_match_case_insensitive_xtext() {
    check_eclipse_gef_dot_grammars(
        include_str!(
            "../../../fixtures/compatibility/upstream/eclipse-gef-dot/case-insensitive-keywords.observations.json"
        ),
        88,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_eclipse_gef_dot_shape_style_and_escape_match_xtext() {
    let sources = [
        (
            "DotShape",
            include_str!("../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotShape.xtext"),
        ),
        (
            "DotStyle",
            include_str!("../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotStyle.xtext"),
        ),
        (
            "DotEscString",
            include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotEscString.xtext"
            ),
        ),
    ];
    check_eclipse_gef_dot_sources(
        include_str!(
            "../../../fixtures/compatibility/upstream/eclipse-gef-dot/shape-style-escape.observations.json"
        ),
        &sources,
        40,
    );
    check_eclipse_gef_dot_sources(
        include_str!(
            "../../../fixtures/compatibility/upstream/eclipse-gef-dot/shape-style-ignore-case.observations.json"
        ),
        &sources[..2],
        27,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_eclipse_gef_dot_html_label_matches_generated_lexer() {
    let source = include_str!(
        "../../../fixtures/compatibility/upstream/eclipse-gef-dot/html-label/DotHtmlLabel.xtext"
    );
    check_eclipse_gef_dot_sources(
        include_str!(
            "../../../fixtures/compatibility/upstream/eclipse-gef-dot/html-label/observations.json"
        ),
        &[("DotHtmlLabel", source)],
        24,
    );
}

const GEF_DOT_FONT_NAME_DEFAULT: &str = include_str!(
    "../../../fixtures/compatibility/upstream/eclipse-gef-dot/font-name/observations.json"
);
const GEF_DOT_FONT_NAME_CUSTOM: &str = include_str!(
    "../../../fixtures/compatibility/upstream/eclipse-gef-dot/font-name/gef-observations.json"
);

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_eclipse_gef_dot_font_name_uses_explicit_datatype_providers() {
    check_eclipse_gef_dot_font_name(GEF_DOT_FONT_NAME_CUSTOM, true);
}

#[allow(dead_code)]
pub fn unchanged_eclipse_gef_dot_font_name_preserves_empty_family() {
    check_eclipse_gef_dot_font_name(GEF_DOT_FONT_NAME_CUSTOM, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_eclipse_gef_dot_font_name_matches_default_xtext_conversion() {
    check_eclipse_gef_dot_font_name(GEF_DOT_FONT_NAME_DEFAULT, true);
}

#[allow(dead_code)]
pub fn unchanged_eclipse_gef_dot_font_name_default_preserves_empty_family() {
    check_eclipse_gef_dot_font_name(GEF_DOT_FONT_NAME_DEFAULT, true);
}

fn check_eclipse_gef_dot_font_name(observations: &str, paired_model: bool) {
    use intersect_model::definitions::{
        bundle::NamespaceBinding,
        compiler::{import_datatype_bundle, standard_datatype_source},
        conversion::{AppliedConversionContract, AppliedConversionProvider, ConversionRegistry},
        generic_resolution::Resolver,
        generic_types::{ClosedType, Type},
        operations::TypeTarget,
        resources::ResourceSet,
    };
    use intersect_text::inference::InferenceRequest;
    use serde_json::Value;

    struct FontOptions(intersect_model::definitions::bundle::SourceId);
    impl intersect_text::draft::StringRuleConversion for FontOptions {
        fn lowercase_lexer_input(&self, grammar: &intersect_text::grammar::Grammar) -> bool {
            grammar
                .declaration_sources
                .get(&grammar.entry)
                .map(|span| &span.source)
                == Some(&self.0)
        }

        fn supports(&self, _: &intersect_text::grammar::Grammar, _: &str) -> bool {
            false
        }

        fn convert(
            &self,
            _: &intersect_text::grammar::Grammar,
            _: &str,
            _: &str,
            _: &mut intersect_model::query::QueryBudget,
        ) -> Result<Option<String>, String> {
            Ok(None)
        }

        fn convert_terminal(&self, terminal: &str, text: &str) -> Result<Option<String>, String> {
            Ok((terminal == "INT").then(|| text.to_owned()))
        }

        fn supports_enum_literal(
            &self,
            grammar: &intersect_text::grammar::Grammar,
            rule: &str,
        ) -> bool {
            matches!(rule, "Style" | "Variant" | "Weight" | "Stretch" | "Gravity")
                && grammar
                    .declaration_sources
                    .get(rule)
                    .map(|span| &span.source)
                    == Some(&self.0)
        }

        fn enum_literal(
            &self,
            grammar: &intersect_text::grammar::Grammar,
            rule: &str,
            spelling: &str,
            budget: &mut intersect_model::query::QueryBudget,
        ) -> Result<Option<String>, String> {
            if grammar
                .declaration_sources
                .get(rule)
                .map(|span| &span.source)
                != Some(&self.0)
            {
                return Ok(None);
            }
            budget.charge_many(spelling.len().div_ceil(256).max(1))?;
            let lower = spelling.to_lowercase();
            let name = match (rule, lower.as_str()) {
                ("Weight", "extra-light" | "ultra-light") => "ULTRALIGHT",
                ("Weight", "demi-light" | "semi-light") => "SEMILIGHT",
                ("Weight", "demi-bold" | "semi-bold") => "SEMIBOLD",
                ("Weight", "extra-bold" | "ultra-bold") => "ULTRABOLD",
                ("Weight", "black") => "HEAVY",
                ("Weight", "ultra-heavy" | "extra-heavy" | "ultra-black" | "extra-black") => {
                    "ULTRAHEAVY"
                }
                ("Gravity", "upside-down") => "NORTH",
                ("Gravity", "rotated-left") => "EAST",
                ("Gravity", "rotated-right") => "WEST",
                ("Style", "oblique" | "italic")
                | ("Variant", "small-caps")
                | ("Weight", "thin" | "light" | "book" | "medium" | "bold" | "heavy")
                | (
                    "Stretch",
                    "ultra-condensed" | "extra-condensed" | "condensed" | "semi-condensed"
                    | "semi-expanded" | "expanded" | "extra-expanded" | "ultra-expanded",
                )
                | ("Gravity", "north" | "east" | "west") => {
                    return Ok(Some(lower.replace('-', "_").to_ascii_uppercase()));
                }
                ("Style" | "Variant" | "Weight" | "Stretch", _) => "NORMAL",
                ("Gravity", _) => "SOUTH",
                _ => return Ok(None),
            };
            Ok(Some(name.into()))
        }
    }

    struct Alias {
        contract: ConversionContract,
        default_services: bool,
    }
    impl ConversionProvider for Alias {
        fn contract(&self) -> &ConversionContract {
            &self.contract
        }
        fn parse(&self, spelling: &str) -> Result<Value, String> {
            let variant = spelling.replace('-', "_").to_ascii_uppercase();
            // The grammar's default lexer only emits lowercase alias spellings.
            // The original datatype's default factory requires a variant name.
            if self.default_services && spelling != variant {
                return Err(format!("Invalid PostScript alias {spelling}"));
            }
            Ok(json!(variant))
        }
        fn format(&self, value: &Value) -> Result<String, String> {
            Ok(value
                .as_str()
                .ok_or("Expected a PostScript alias")?
                .replace('_', "-")
                .to_ascii_lowercase())
        }
        fn validate(&self, value: &Value) -> Result<(), String> {
            self.format(value).map(|_| ())
        }
        fn default_value(&self) -> Result<Option<Value>, String> {
            Ok(None)
        }
    }

    struct FamilyList(AppliedConversionContract);
    impl AppliedConversionProvider for FamilyList {
        fn contract(&self) -> &AppliedConversionContract {
            &self.0
        }
        fn implementation(&self) -> &dyn ConversionProvider {
            self
        }
    }
    impl ConversionProvider for FamilyList {
        fn contract(&self) -> &ConversionContract {
            &self.0.conversion
        }
        fn parse(&self, _: &str) -> Result<Value, String> {
            Err("The font-family operation has no textual input".into())
        }
        fn format(&self, _: &Value) -> Result<String, String> {
            Err("The font-family operation has no textual output".into())
        }
        fn validate(&self, value: &Value) -> Result<(), String> {
            if value
                .as_array()
                .is_some_and(|values| values.iter().all(Value::is_string))
            {
                Ok(())
            } else {
                Err("Expected a list of strings".into())
            }
        }
        fn default_value(&self) -> Result<Option<Value>, String> {
            Ok(None)
        }
    }

    let [observations]: [Value; 1] = serde_json::from_str(observations).unwrap();
    let default_services = observations["gef_font_name_mode"] == "default";
    let source = include_str!(
        "../../../fixtures/compatibility/upstream/eclipse-gef-dot/font-name/DotFontName.xtext"
    );
    assert_eq!(observations["source"], source);
    let model = DefinitionSource::new(
        "memory:DotFontName.ecore",
        SourceKind::Ecore,
        include_str!(
            "../../../fixtures/compatibility/upstream/eclipse-gef-dot/font-name/DotFontName.ecore"
        ),
    );
    let mut grammar = DefinitionSource::new(
        "memory:org.eclipse.gef.dot.internal.language.DotFontName.xtext",
        SourceKind::Xtext,
        source,
    );
    grammar.dependencies.push(model.id.clone());
    let bundle = DefinitionBundle {
        version: 1,
        sources: vec![model.clone(), grammar],
        namespaces: vec![NamespaceBinding {
            source: model.id.clone(),
            namespace: observations["namespace"].as_str().unwrap().into(),
        }],
    };
    let bundle = intersect_model::migration::migrate_ecore_bundle_with_limits(
        bundle,
        &[(model.id, "memory:DotFontName.rcore".into())].into(),
        Default::default(),
    )
    .unwrap()
    .converted
    .unwrap();
    let model = &bundle
        .sources
        .iter()
        .find(|source| source.id.uri.ends_with(".rcore"))
        .unwrap()
        .id;
    let grammar = bundle
        .sources
        .iter()
        .find(|source| source.id.uri.ends_with(".xtext"))
        .unwrap()
        .id
        .clone();
    let resources = ResourceSet::new(&bundle).unwrap();
    let alias_id = resources.resolve(model, "#//PostScriptFontAlias").unwrap();
    let contract = |datatype, name: &str, serializable| ConversionContract {
        datatype,
        provider: ProviderId {
            name: name.into(),
            version: "1".into(),
        },
        serializable,
        declarations: vec![],
        members: vec![],
    };
    let alias = Alias {
        contract: contract(
            alias_id.clone(),
            if default_services {
                "fixture.xtext.postscript-alias"
            } else {
                "fixture.gef.postscript-alias"
            },
            true,
        ),
        default_services,
    };
    let alias_type = import_datatype_bundle(&bundle, &alias_id).unwrap();
    let operation_converter = (!paired_model).then(|| {
        let list_id = resources.resolve(model, "#//List").unwrap();
        let list_type = import_datatype_bundle(&bundle, &list_id).unwrap();
        let standard = standard_datatype_source();
        let standard_id = standard.id.clone();
        let string_id = ResourceSet::new(&DefinitionBundle {
            version: 1,
            sources: vec![standard],
            namespaces: vec![],
        })
        .unwrap()
        .resolve(&standard_id, "#//EString")
        .unwrap();
        let classifier = |declaration, arguments| Type::Classifier {
            declaration,
            arguments,
            raw: false,
        };
        let application = ClosedType::new(classifier(
            list_id.clone(),
            vec![classifier(string_id, vec![])],
        ))
        .unwrap();
        let checked = Resolver::new(&bundle)
            .unwrap()
            .instantiate_datatype(&application)
            .unwrap();
        let provider = FamilyList(AppliedConversionContract {
            application,
            conversion: contract(list_id, "fixture.gef.font-family-list", false),
        });
        (list_type, checked, provider)
    });
    let mut conversions = ConversionRegistry::default();
    conversions.register(&alias_type, &alias).unwrap();
    let request = InferenceRequest {
        version: 1,
        grammar: grammar.clone(),
        bundle,
    };
    let compile = |conversions: &ConversionRegistry<'_>| {
        request.compile_with_generator_options(
            Default::default(),
            Default::default(),
            &[],
            Some(conversions),
            None,
        )
    };
    if let Some((list_type, checked, provider)) = &operation_converter {
        let without_operation_provider = compile(&conversions).unwrap().into_package();
        conversions
            .register_application(list_type, checked, provider)
            .unwrap();
        let with_operation_provider = compile(&conversions).unwrap().into_package();
        let operation_results = |package: &intersect_text::package::Package| {
            package
                .schema
                .classes
                .values()
                .flat_map(|class| &class.operations)
                .filter(|operation| operation.name == "getFontFamilies")
                .map(|operation| operation.result.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            operation_results(&without_operation_provider),
            operation_results(&with_operation_provider)
        );
    }
    let package = compile(&conversions).unwrap().into_package();
    let operation = package
        .schema
        .classes
        .values()
        .flat_map(|class| &class.operations)
        .find(|operation| operation.name == "getFontFamilies")
        .expect("Retained font-family operation");
    let Some(TypeTarget::Datatype(target)) = &operation.result.target else {
        panic!("Missing typed font-family result: {operation:?}");
    };
    let application = package.schema.datatypes[target].application().unwrap();
    assert!(
        matches!(application.expression(), Type::Classifier { arguments, raw: false, .. }
        if arguments.len() == 1)
    );
    if default_services {
        check_default_font_name_observations(&package, &conversions, &observations, paired_model);
        return;
    }
    let comparable = observations["native_model_cases"].as_array().unwrap();
    assert_eq!(comparable.len(), 13);
    let language = paired_model.then(|| {
        DocumentLanguage::prepare_with_context(
            &package,
            &[],
            Some(&conversions),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap()
    });
    let mut compared = 0;
    for case in observations["cases"].as_array().unwrap() {
        let text = &case["text"];
        if !(comparable.contains(text) || paired_model) {
            continue;
        }
        compared += 1;
        let sources = [Source {
            uri: "memory:font.dotfontname".into(),
            text: text.as_str().unwrap().into(),
        }];
        let result = if let Some(language) = &language {
            let analysis = language
                .analyze_sources_with_string_rules(
                    &sources,
                    EvaluationLimits::workbench(),
                    &mut intersect_text::document::DocumentServices {
                        conversions: Some(&conversions),
                        ..Default::default()
                    },
                    &FontOptions(grammar.clone()),
                )
                .unwrap();
            assert!(analysis.snapshots[0].lexical_issues().is_empty(), "{text}");
            assert!(analysis.snapshots[0].syntax_issues().is_empty(), "{text}");
            analysis
                .valid_model
                .unwrap_or_else(|| panic!("{text}: {:?}", analysis.diagnostics))
        } else {
            intersect_text::evaluate_with_conversions(
                &package,
                &sources,
                EvaluationLimits::workbench(),
                &conversions,
            )
        };
        assert_eq!(
            result.diagnostics.is_empty(),
            case["accepted"],
            "{text}: {:?}",
            result.diagnostics
        );
        let mut graph = project_generated_graph(
            &package.schema,
            result
                .model
                .elements
                .iter()
                .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
        );
        if let Some(value) = graph[0]["values"].as_object_mut().unwrap().get_mut("alias") {
            assert_eq!(value["provider"], json!(alias.contract.provider));
            *value = value["value"].take();
        }
        assert_eq!(json!(graph), case["model"], "{text}");
    }
    assert_eq!(compared, if paired_model { 29 } else { comparable.len() });
}

fn check_default_font_name_observations(
    package: &Package,
    conversions: &intersect_model::definitions::conversion::ConversionRegistry<'_>,
    observations: &serde_json::Value,
    paired_model: bool,
) {
    let language = DocumentLanguage::prepare_with_context(
        package,
        &[],
        Some(conversions),
        Default::default(),
        AnalysisLimits::workbench(),
    )
    .unwrap();
    let cases = observations["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 23);
    for case in cases {
        let text = case["text"].as_str().unwrap();
        let source = Source {
            uri: "memory:font.dotfontname".into(),
            text: text.into(),
        };
        let analysis = language
            .analyze_sources_with_services(
                &[source],
                EvaluationLimits::workbench(),
                &mut intersect_text::document::DocumentServices {
                    conversions: Some(conversions),
                    ..Default::default()
                },
            )
            .unwrap();
        let ranges: Vec<_> = analysis.snapshots[0]
            .syntax_issues()
            .iter()
            .map(|issue| json!([issue.range.start, issue.range.end]))
            .collect();
        let expected: Vec<_> = case["syntax_diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|issue| json!([issue["utf16_start"], issue["utf16_end"]]))
            .collect();
        assert_eq!(ranges, expected, "{text}: {:?}", analysis.diagnostics);
        assert_eq!(
            json!(analysis.valid_model.is_some()),
            case["accepted"],
            "{text}: {:?}",
            analysis.diagnostics
        );
        let rows = if let Some(result) = &analysis.valid_model {
            containment_order(
                &package.schema,
                result
                    .model
                    .resources
                    .values()
                    .flat_map(|res| res.roots.iter().map(String::as_str)),
                result
                    .model
                    .elements
                    .iter()
                    .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
            )
        } else {
            let model = analysis.recovered.as_ref().unwrap();
            containment_order(
                &package.schema,
                model
                    .resources
                    .values()
                    .flat_map(|res| res.roots.iter().map(String::as_str)),
                model
                    .objects
                    .iter()
                    .map(|object| (object.id(), object.class(), object.values())),
            )
        };
        let graph = json!(project_generated_graph(&package.schema, rows.into_iter()));
        let mut expected = case["model"].clone();
        if !paired_model && text == "monospace,,serif" {
            // The maintained Model pin drops the empty list member.
            let families = expected[0]["values"]["families"].as_array_mut().unwrap();
            assert_eq!(families.remove(1), serde_json::Value::Null);
        }
        assert_eq!(graph, expected, "{text}");
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn full_eclipse_gef_dot_matches_xtext_with_an_explicit_id_provider() {
    check_full_eclipse_gef_dot();
}

pub fn check_full_eclipse_gef_dot() {
    use intersect_model::definitions::{
        bundle::NamespaceBinding, compiler::import_datatype_bundle, conversion::ConversionRegistry,
        resources::ResourceSet,
    };
    use intersect_text::inference::InferenceRequest;

    let [observation]: [serde_json::Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/compatibility/upstream/eclipse-gef-dot/full/observations.json"
    ))
    .unwrap();
    let source =
        include_str!("../../../fixtures/compatibility/upstream/eclipse-gef-dot/full/Dot.xtext");
    assert_eq!(observation["source"], source);

    let namespace = observation["namespace"].as_str().unwrap();
    let model = DefinitionSource::new(
        "memory:dot-terminals.ecore",
        SourceKind::Ecore,
        include_str!(
            "../../../fixtures/compatibility/upstream/eclipse-gef-dot/full/DotTerminals.ecore"
        ),
    );
    let mut grammar = DefinitionSource::new(
        "memory:org.eclipse.gef.dot.internal.language.Dot.xtext",
        SourceKind::Xtext,
        source,
    );
    grammar.dependencies.push(model.id.clone());
    let bundle = DefinitionBundle {
        version: 1,
        sources: vec![model.clone(), grammar.clone()],
        namespaces: vec![NamespaceBinding {
            source: model.id.clone(),
            namespace: namespace.into(),
        }],
    };
    let migrated = intersect_model::migration::migrate_ecore_bundle_with_limits(
        bundle,
        &[(model.id.clone(), "memory:dot-terminals.rcore".into())].into(),
        Default::default(),
    )
    .unwrap();
    let bundle = migrated.converted.unwrap();
    let model = &bundle
        .sources
        .iter()
        .find(|source| source.id.uri == "memory:dot-terminals.rcore")
        .unwrap()
        .id;
    let grammar = bundle
        .sources
        .iter()
        .find(|source| source.id.uri == grammar.id.uri)
        .unwrap()
        .id
        .clone();
    let datatype = ResourceSet::new(&bundle)
        .unwrap()
        .resolve(model, "#//ID")
        .unwrap();
    let provider = DotIdProvider(ConversionContract {
        datatype: datatype.clone(),
        provider: ProviderId {
            name: "fixture.gef.dot-id".into(),
            version: "1".into(),
        },
        serializable: true,
        declarations: vec![],
        members: vec![],
    });
    let datatype = import_datatype_bundle(&bundle, &datatype).unwrap();
    let mut conversions = ConversionRegistry::default();
    conversions.register(&datatype, &provider).unwrap();
    let request = InferenceRequest {
        version: 1,
        grammar,
        bundle,
    };
    let compile = |conversions| {
        request.compile_with_generator_options(
            Default::default(),
            intersect_text::grammar::GeneratorOptions {
                case_insensitive_keywords: true,
                ..Default::default()
            },
            &[],
            conversions,
            None,
        )
    };
    let without_provider = compile(None).unwrap().into_package();
    let restored: Package = serde_json::from_value(json!(without_provider)).unwrap();
    let language =
        DocumentLanguage::prepare(&restored, Default::default(), AnalysisLimits::workbench())
            .unwrap();
    let limits = EvaluationLimits::workbench();
    let run = |text: &str| {
        let sources = [Source {
            uri: "memory:graph.dot".into(),
            text: text.into(),
        }];
        (
            intersect_text::evaluate_with_limits(&restored, &sources, limits),
            language.analyze_sources(&sources, None, limits).unwrap(),
        )
    };
    let (unnamed, document) = run("graph { }");
    assert!(unnamed.diagnostics.is_empty(), "{:?}", unnamed.diagnostics);
    assert!(
        document.diagnostics.is_empty(),
        "{:?}",
        document.diagnostics
    );
    assert_eq!(
        document.valid_model.unwrap().model.elements,
        unnamed.model.elements
    );
    let unnamed_projection = containment_order(
        &restored.schema,
        unnamed
            .model
            .resources
            .values()
            .flat_map(|res| res.roots.iter().map(String::as_str)),
        unnamed
            .model
            .elements
            .iter()
            .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
    );
    let unnamed_case = observation["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["text"] == "graph { }")
        .unwrap();
    assert_eq!(
        json!(project_generated_graph(
            &restored.schema,
            unnamed_projection.into_iter()
        )),
        unnamed_case["model"]
    );

    let (named, document) = run("graph G { }");
    let message = "Explicit conversion registry required for datatype rule";
    let [issue] = named.diagnostics.as_slice() else {
        panic!("{:?}", named.diagnostics);
    };
    assert_eq!((issue.start, issue.end), (6, 7));
    assert_eq!(issue.message, format!("Invalid ID literal: {message}"));
    assert!(document.valid_model.is_none());
    let [issue] = document.snapshots[0].syntax_issues() else {
        panic!("{:?}", document.diagnostics);
    };
    assert_eq!((issue.range.start, issue.range.end), (6, 7));
    assert_eq!(issue.message, message);
    let recovered = document.recovered.unwrap();
    let projection = containment_order(
        &restored.schema,
        recovered
            .resources
            .values()
            .flat_map(|res| res.roots.iter().map(String::as_str)),
        recovered
            .objects
            .iter()
            .map(|object| (object.id(), object.class(), object.values())),
    );
    assert_eq!(
        json!(project_generated_graph(
            &restored.schema,
            projection.into_iter()
        )),
        unnamed_case["model"]
    );
    let package = compile(Some(&conversions)).unwrap().into_package();

    let cases = observation["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 26);
    for case in cases {
        let text = case["text"].as_str().unwrap();
        let result = intersect_text::evaluate_with_conversions(
            &package,
            &[Source {
                uri: "memory:graph.dot".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
            &conversions,
        );
        let has_root = result
            .model
            .resources
            .values()
            .any(|resource| !resource.roots.is_empty());
        assert_eq!(
            result.diagnostics.is_empty() && has_root,
            case["accepted"].as_bool().unwrap(),
            "{text}: {:?}",
            result.diagnostics
        );
        let analysis;
        let rows = if result.diagnostics.is_empty() {
            let model = &result.model;
            containment_order(
                &package.schema,
                model
                    .resources
                    .values()
                    .flat_map(|resource| resource.roots.iter().map(String::as_str)),
                model
                    .elements
                    .iter()
                    .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
            )
        } else {
            let language = DocumentLanguage::prepare_with_context(
                &package,
                &[],
                Some(&conversions),
                Default::default(),
                AnalysisLimits::workbench(),
            )
            .unwrap();
            analysis = language
                .analyze_sources_with_services(
                    &[Source {
                        uri: "memory:graph.dot".into(),
                        text: text.into(),
                    }],
                    EvaluationLimits::workbench(),
                    &mut intersect_text::document::DocumentServices {
                        conversions: Some(&conversions),
                        ..Default::default()
                    },
                )
                .unwrap();
            let issues = analysis.snapshots[0].syntax_issues();
            let expected = case["syntax_diagnostics"].as_array().unwrap();
            assert_eq!(issues.len(), expected.len(), "{text}: {issues:?}");
            for (issue, expected) in issues.iter().zip(expected) {
                assert_eq!(
                    json!([issue.range.start, issue.range.end]),
                    json!([expected["utf16_start"], expected["utf16_end"]]),
                    "{text}: {issue:?}"
                );
                assert_eq!(json!(issue.message), expected["message"], "{text}");
            }
            let model = analysis.recovered.as_ref().unwrap();
            containment_order(
                &package.schema,
                model
                    .resources
                    .values()
                    .flat_map(|resource| resource.roots.iter().map(String::as_str)),
                model
                    .objects
                    .iter()
                    .map(|object| (object.id(), object.class(), object.values())),
            )
        };
        let mut graph = project_generated_graph(&package.schema, rows.into_iter());
        for object in &mut graph {
            for value in object["values"].as_object_mut().unwrap().values_mut() {
                if value["kind"] == "converted" {
                    assert_eq!(value["provider"], json!(provider.0.provider));
                    *value = value["value"].take();
                }
            }
        }
        if case["model"].is_null() {
            assert!(graph.is_empty(), "{text}: {graph:?}");
            assert!(
                result.diagnostics.is_empty(),
                "{text}: {:?}",
                result.diagnostics
            );
        } else {
            assert_eq!(json!(graph), case["model"], "{text}");
        }
    }
}

// Explicit fixture provider for values passed by the DOT lexical rules.
use intersect_model::definitions::conversion::{ConversionContract, ConversionProvider};

struct DotIdProvider(ConversionContract);

impl ConversionProvider for DotIdProvider {
    fn contract(&self) -> &ConversionContract {
        &self.0
    }

    fn parse(&self, text: &str) -> Result<serde_json::Value, String> {
        let (kind, decoded) = match text.as_bytes().first() {
            Some(b'"') => {
                let raw = text
                    .strip_prefix('"')
                    .and_then(|text| text.strip_suffix('"'))
                    .ok_or("Unclosed DOT quotation")?;
                (
                    "QUOTED_STRING",
                    raw.replace("\\\r\n", "")
                        .replace("\\\r", "")
                        .replace("\\\n", "")
                        .replace("\\\"", "\""),
                )
            }
            Some(b'<') => {
                let raw = text
                    .strip_prefix('<')
                    .and_then(|text| text.strip_suffix('>'))
                    .ok_or("Unclosed DOT HTML identifier")?;
                ("HTML_STRING", raw.to_owned())
            }
            Some(b'0'..=b'9' | b'.' | b'-') => ("NUMERAL", text.to_owned()),
            Some(_) => ("STRING", text.to_owned()),
            None => return Err("Empty DOT identifier".into()),
        };
        Ok(json!({"kind": kind, "text": text, "value": decoded}))
    }

    fn format(&self, value: &serde_json::Value) -> Result<String, String> {
        let text = value["text"]
            .as_str()
            .ok_or("Missing DOT identifier spelling")?;
        self.validate(value)?;
        Ok(text.to_owned())
    }

    fn validate(&self, value: &serde_json::Value) -> Result<(), String> {
        let text = value["text"]
            .as_str()
            .ok_or("Missing DOT identifier spelling")?;
        if self.parse(text)? != *value {
            return Err("DOT identifier kind or decoded value differs from its spelling".into());
        }
        Ok(())
    }

    fn default_value(&self) -> Result<Option<serde_json::Value>, String> {
        Ok(None)
    }
}

fn check_eclipse_gef_dot_grammars(observations: &str, cases: usize) {
    let sources = [
        (
            "DotPoint",
            include_str!("../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotPoint.xtext"),
        ),
        (
            "DotRect",
            include_str!("../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotRect.xtext"),
        ),
        (
            "DotArrowType",
            include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotArrowType.xtext"
            ),
        ),
        (
            "DotColor",
            include_str!("../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotColor.xtext"),
        ),
        (
            "DotPortPos",
            include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotPortPos.xtext"
            ),
        ),
        (
            "DotRecordLabel",
            include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotRecordLabel.xtext"
            ),
        ),
        (
            "DotSplineType",
            include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotSplineType.xtext"
            ),
        ),
        (
            "DotColorList",
            include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotColorList.xtext"
            ),
        ),
    ];
    check_eclipse_gef_dot_sources(observations, &sources, cases);
}

fn check_eclipse_gef_dot_sources(observations: &str, sources: &[(&str, &str)], cases: usize) {
    let rows: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
    let check_source = |row: &serde_json::Value| {
        let name = row["grammar"]
            .as_str()
            .unwrap()
            .strip_prefix("org.eclipse.gef.dot.internal.language.")
            .unwrap()
            .strip_suffix(".xtext")
            .unwrap();
        let (_, source) = sources
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .unwrap();
        assert_eq!(row["source"], *source, "{name}");
    };
    assert_eq!(rows.len(), sources.len());
    for row in &rows {
        check_source(row);
        for parent in row["parents"].as_array().into_iter().flatten() {
            check_source(parent);
        }
    }
    check_generated_models(observations, sources.len(), cases, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_modifiers_enforce_membership_and_preserve_authored_order() {
    let structure = r#"rcore 1; package modifiers version "1"; metamodel "urn:general-text" prefix m {
      class Modifier { attr static: Bool [0,1]; attr final: Bool [0,1]; attr visibility: String [1,1]; }
    }"#;
    let grammar = r#"grammar independent.Modifiers with org.eclipse.xtext.common.Terminals
      import "urn:general-text" as m
      Modifier returns m::Modifier: static?='static'? & final?='final'? & visibility=('public'|'private'|'protected');"#;
    for (text, has_static, has_final, visibility) in [
        ("public static final", true, true, "public"),
        ("static protected", true, false, "protected"),
        ("final private static", true, true, "private"),
        ("public", false, false, "public"),
    ] {
        let session = SourceEditSession::new(
            language_with_profile(structure, grammar, Profile::NativeV82),
            &[Source {
                uri: "modifiers.test".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
        )
        .unwrap();
        let values = &session.model().elements[0].values;
        assert_eq!(values["static"], json!(has_static));
        assert_eq!(values["final"], json!(has_final));
        assert_eq!(values["visibility"], json!(visibility));
        CanonicalSerializer::new(
            language_with_profile(structure, grammar, Profile::NativeV82),
            EvaluationLimits::workbench(),
            Default::default(),
        )
        .serialize(session.model())
        .unwrap();
    }
    for text in [
        "static final static",
        "public static final private",
        "final",
    ] {
        assert!(
            SourceEditSession::new(
                language_with_profile(structure, grammar, Profile::NativeV82),
                &[Source {
                    uri: "invalid.test".into(),
                    text: text.into()
                }],
                EvaluationLimits::workbench()
            )
            .is_err(),
            "{text}"
        );
    }
    let original = "private /* retain */ static final\r\n";
    let mut session = SourceEditSession::new(
        language_with_profile(structure, grammar, Profile::NativeV82),
        &[Source {
            uri: "modifiers.test".into(),
            text: original.into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let root = session.model().elements[0].id.clone();
    let checkpoint = session.checkpoint();
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(root.clone(), "visibility".into(), json!("public"))],
        )
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(
        proposal.sources()[0].text,
        original.replace("private", "public")
    );
    session.adopt(proposal).unwrap();
    candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(root.clone(), "static".into(), json!(false))],
        )
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(proposal.sources()[0].text.matches("retain").count(), 1);
    session.adopt(proposal).unwrap();
    assert_eq!(session.model().elements[0].id, root);
    session
        .adopt(session.plan_restore(&checkpoint).unwrap())
        .unwrap();
    assert_eq!(session.sources()[0].text, original);
    assert!(ordinary::compile(compilation(structure, grammar), Profile::NativeV81).is_err());
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_repetitions_are_contiguous_and_empty_entries_survive() {
    let structure = r#"rcore 1; package repetitions version "1"; metamodel "urn:general-text" prefix r {
      class Root { attr values: Int32 [0,*] nonunique; attr name: String [1,1]; }
    }"#;
    for cardinality in ['*', '+'] {
        let grammar = format!(
            r#"grammar independent.Repeated with org.eclipse.xtext.common.Terminals
            import "urn:general-text" as r
            Root returns r::Root: values+=INT{cardinality} & name=ID;"#
        );
        for text in ["0 8 15 x", "x 0 8 15"] {
            let session = SourceEditSession::new(
                language_with_profile(structure, &grammar, Profile::NativeV82),
                &[Source {
                    uri: "repeat.test".into(),
                    text: text.into(),
                }],
                EvaluationLimits::workbench(),
            )
            .unwrap();
            assert_eq!(
                session.model().elements[0].values["values"],
                json!([0, 8, 15])
            );
            assert_eq!(session.model().elements[0].values["name"], json!("x"));
            CanonicalSerializer::new(
                language_with_profile(structure, &grammar, Profile::NativeV82),
                EvaluationLimits::workbench(),
                Default::default(),
            )
            .serialize(session.model())
            .unwrap();
        }
        for text in ["0 x 8 15", "x y", "0 8 15"] {
            assert!(
                SourceEditSession::new(
                    language_with_profile(structure, &grammar, Profile::NativeV82),
                    &[Source {
                        uri: "repeat.test".into(),
                        text: text.into()
                    }],
                    EvaluationLimits::workbench()
                )
                .is_err(),
                "{text}"
            );
        }
        let empty = SourceEditSession::new(
            language_with_profile(structure, &grammar, Profile::NativeV82),
            &[Source {
                uri: "repeat.test".into(),
                text: "x".into(),
            }],
            EvaluationLimits::workbench(),
        );
        assert_eq!(empty.is_ok(), cardinality == '*');
    }
    let structure = r#"rcore 1; package flags version "1"; metamodel "urn:general-text" prefix f { class Flags { attr a: Bool [0,1]; attr b: Bool [0,1]; } }"#;
    let grammar = r#"grammar independent.Flags with org.eclipse.xtext.common.Terminals
        import "urn:general-text" as f
        Flags returns f::Flags: a?='a'? & b?='b'?;"#;
    let session = SourceEditSession::new(
        language_with_profile(structure, grammar, Profile::NativeV82),
        &[Source {
            uri: "empty.test".into(),
            text: "/* empty flags */\r\n".into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    assert!(session.model().elements.is_empty());
    let generated = CanonicalSerializer::new(
        language_with_profile(structure, grammar, Profile::NativeV82),
        EvaluationLimits::workbench(),
        Default::default(),
    )
    .serialize(session.model())
    .unwrap();
    assert!(generated.identities.is_empty());
    assert_eq!(generated.sources.len(), 1);
    assert_eq!(
        session
            .plan(session.model(), Default::default())
            .unwrap()
            .sources()[0]
            .text,
        "/* empty flags */\r\n"
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nested_unordered_groups_preserve_inner_members_as_a_unit() {
    let structure = r#"rcore 1; package nested version "1"; metamodel "urn:general-text" prefix n {
        class Root { attr x: Bool [0,1]; attr y: Bool [0,1]; attr name: String [1,1]; }
    }"#;
    let grammar = r#"grammar independent.Nested with org.eclipse.xtext.common.Terminals
        import "urn:general-text" as n
        Root returns n::Root: ('begin' (x?='x'? & y?='y'?) 'end') & name=ID;"#;
    for text in [
        "begin end N",
        "N begin x y end",
        "begin y x end N",
        "N begin y end",
    ] {
        let session = SourceEditSession::new(
            language_with_profile(structure, grammar, Profile::NativeV82),
            &[Source {
                uri: "nested.test".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
        )
        .unwrap();
        assert_eq!(session.model().elements[0].values["name"], json!("N"));
        CanonicalSerializer::new(
            language_with_profile(structure, grammar, Profile::NativeV82),
            EvaluationLimits::workbench(),
            Default::default(),
        )
        .serialize(session.model())
        .unwrap();
    }
    assert!(
        SourceEditSession::new(
            language_with_profile(structure, grammar, Profile::NativeV82),
            &[Source {
                uri: "nested.test".into(),
                text: "begin x N y end".into()
            }],
            EvaluationLimits::workbench()
        )
        .is_err()
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nullable_unordered_members_skip_empty_paths_without_reordering_groups() {
    let structure = r#"rcore 1; package nullable version "1"; metamodel "urn:general-text" prefix n {
      class Root { attr x: Bool [0,1]; attr y: Bool [0,1]; attr name: String [1,1]; }
    }"#;
    for member in ["(x?='x'? & y?='y'?)", "(x?='x'? y?='y'?)"] {
        let grammar = format!(
            r#"grammar independent.Nullable with org.eclipse.xtext.common.Terminals
            import "urn:general-text" as n
            Root returns n::Root: {member} & name=ID;"#
        );
        for text in ["N", "x N", "x y N"] {
            let session = SourceEditSession::new(
                language_with_profile(structure, &grammar, Profile::NativeV82),
                &[Source {
                    uri: "nullable.test".into(),
                    text: text.into(),
                }],
                EvaluationLimits::workbench(),
            )
            .unwrap();
            CanonicalSerializer::new(
                language_with_profile(structure, &grammar, Profile::NativeV82),
                EvaluationLimits::workbench(),
                Default::default(),
            )
            .serialize(session.model())
            .unwrap();
        }
        for text in ["N x", "N y", "N x y", "x N y"] {
            assert!(
                SourceEditSession::new(
                    language_with_profile(structure, &grammar, Profile::NativeV82),
                    &[Source {
                        uri: "nullable.test".into(),
                        text: text.into(),
                    }],
                    EvaluationLimits::workbench(),
                )
                .is_err(),
                "{member}: {text}",
            );
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_containment_references_and_limits_use_shared_services() {
    let structure = r#"rcore 1; package nodes version "1"; metamodel "urn:general-text" prefix n {
      class Root { ref nodes: Node [0,*] containment; ref selected: Node [1,1]; }
      class Node { attr name: String [1,1]; }
    }"#;
    let grammar = r#"grammar independent.Nodes with org.eclipse.xtext.common.Terminals
      import "urn:general-text" as n
      Root returns n::Root: ('nodes' nodes+=Node*) & ('select' selected=[n::Node]);
      Node returns n::Node: 'node' name=ID ';';"#;
    let original = "select A /* reference */ nodes node A; node B;\r\n";
    let mut session = SourceEditSession::new(
        language_with_profile(structure, grammar, Profile::NativeV82),
        &[Source {
            uri: "nodes.test".into(),
            text: original.into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    let checkpoint = session.checkpoint();
    let node = named(&session, "A");
    let mut candidate = session.model().clone();
    candidate
        .edit(
            &session.package().schema,
            &[(node.clone(), "name".into(), json!("Renamed"))],
        )
        .unwrap();
    let proposal = session.plan(&candidate, Default::default()).unwrap();
    assert_eq!(proposal.sources()[0].text, original.replace('A', "Renamed"));
    session.adopt(proposal).unwrap();
    assert_eq!(named(&session, "Renamed"), node);
    CanonicalSerializer::new(
        language_with_profile(structure, grammar, Profile::NativeV82),
        EvaluationLimits::workbench(),
        Default::default(),
    )
    .serialize(session.model())
    .unwrap();
    candidate
        .edit(
            &session.package().schema,
            &[(node.clone(), "name".into(), json!("Other"))],
        )
        .unwrap();
    assert!(
        session
            .plan(
                &candidate,
                SerializationLimits {
                    steps: 1,
                    ..Default::default()
                }
            )
            .is_err()
    );
    assert_eq!(session.sources()[0].text, original.replace('A', "Renamed"));
    session
        .adopt(session.plan_restore(&checkpoint).unwrap())
        .unwrap();
    assert_eq!(session.sources()[0].text, original);
    let large = r#"grammar independent.Large with org.eclipse.xtext.common.Terminals
      import "urn:general-text" as n
      Root returns n::Root: 'a' & 'b' & 'c' & 'd' & 'e' & 'f' & 'g' & 'h';"#;
    ordinary::compile(compilation(structure, large), Profile::NativeV82).unwrap();
    let overlapping = large.replace("& 'h'", "& ('a' 'h')");
    ordinary::compile(compilation(structure, &overlapping), Profile::NativeV82).unwrap();
    for body in ["{n::Root} & 'x'", "Node & 'x'", "=>(('a' & 'b'))"] {
        let invalid = format!(
            r#"grammar independent.Invalid with org.eclipse.xtext.common.Terminals
            import "urn:general-text" as n
            Root returns n::Root: {body}; Node returns n::Node: name=ID;"#
        );
        assert!(
            ordinary::compile(compilation(structure, &invalid), Profile::NativeV82).is_err(),
            "{body}"
        );
    }
}
#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_inferred_metamodel_replays_original_source() {
    let structure = r#"rcore 1; package anchor version "1"; metamodel "urn:general-text" prefix a { class Anchor {} }"#;
    let grammar = r#"grammar independent.Inferred with org.eclipse.xtext.common.Terminals
        generate inferred "urn:unordered:inferred"
        Root: enabled?='enabled'? & name=ID;"#;
    let inputs = compilation(structure, grammar);
    let inferred = intersect_text::inference::InferenceRequest {
        version: 1,
        grammar: inputs.xtext.clone().unwrap(),
        bundle: inputs.bundle,
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    let prepared = DocumentLanguage::prepare(
        inferred.package(),
        Default::default(),
        AnalysisLimits::workbench(),
    )
    .unwrap();
    let session = SourceEditSession::new(
        prepared,
        &[Source {
            uri: "inferred.test".into(),
            text: "Name enabled".into(),
        }],
        EvaluationLimits::workbench(),
    )
    .unwrap();
    assert_eq!(session.model().elements[0].values["name"], json!("Name"));
    CanonicalSerializer::new(
        DocumentLanguage::prepare(
            inferred.package(),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap(),
        EvaluationLimits::workbench(),
        Default::default(),
    )
    .serialize(session.model())
    .unwrap();
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_generated_subclass_reuses_inherited_feature() {
    use intersect_text::{grammar::SourceLimits, inference::InferenceRequest};

    let structure = r#"rcore 1; package anchor version "1"; metamodel "urn:general-text" prefix a { class Anchor {} }"#;
    let grammar = r#"grammar independent.InheritedFeature with org.eclipse.xtext.common.Terminals
        generate generated "urn:inherited:generated"
        Root: entries+=(Parent | Child)+;
        Parent: 'parent' name=ID;
        Child returns Parent: {Child} 'child' name=ID;"#;
    let inputs = compilation(structure, grammar);
    let request = InferenceRequest {
        version: 1,
        grammar: inputs.xtext.unwrap(),
        bundle: inputs.bundle,
    };
    let limits = SourceLimits::default();
    let language = request
        .compile_with_selected_profile(limits, Some(Profile::NativeV82), &[], None, None)
        .unwrap();
    let classes = &language.definitions().metamodels[0].classifiers;
    let parent = classes
        .iter()
        .find(|class| class.id.name == "Parent")
        .unwrap();
    let child = classes
        .iter()
        .find(|class| class.id.name == "Child")
        .unwrap();
    let [name] = parent.features.as_slice() else {
        panic!("expected one parent feature");
    };
    assert_eq!(name.name, "name");
    assert_eq!(name.origins.len(), 2);
    assert_eq!(child.parents, std::slice::from_ref(&parent.id));
    assert!(child.features.is_empty());
    let result = intersect_text::evaluate_with_limits(
        language.package(),
        &[Source {
            uri: "memory:inherited.model".into(),
            text: "parent Alpha child Beta".into(),
        }],
        EvaluationLimits::workbench(),
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.model.elements[1].values["name"], "Alpha");
    assert_eq!(result.model.elements[2].values["name"], "Beta");
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn document_background_keeps_validated_library_resources() {
    use intersect_model::core::{
        frozen::{ById, FrozenStore},
        storage::{ModelStore, atomic},
    };
    use intersect_text::document::DocumentServices;

    let structure = r#"rcore 1; package background version "1";
        metamodel "urn:general-text" prefix n {
            class Root { ref selected: Target [0,1]; }
            class Target { attr name: String [0,1]; }
        }"#;
    let syntax = r#"grammar independent.LibraryLinks with org.eclipse.xtext.common.Terminals
        import "urn:general-text" as n
        Root returns n::Root: 'choose' selected=[n::Target|ID];"#;
    let compile =
        |structure| ordinary::compile(compilation(structure, syntax), Profile::NativeV82).unwrap();
    let package = compile(structure);
    let prepare = |package: &intersect_text::package::Package| {
        DocumentLanguage::prepare(package, Default::default(), AnalysisLimits::workbench()).unwrap()
    };
    let document = prepare(&package);
    let library = || {
        let schema = &document.package().schema;
        let class = schema.language_class_key("Target").unwrap();
        let mut store = FrozenStore::for_schema(schema).unwrap();
        atomic(&mut store, |store| {
            store.create_element(schema, "library#target", class, "memory:/library", 0, 0)?;
            store.set_value("library#target", "name", Some(json!("Thing")))
        })
        .unwrap();
        store
            .into_builder()
            .unwrap()
            .link(&ById)
            .unwrap()
            .validate()
            .unwrap()
    };
    let source = |uri: &str| {
        [Source {
            uri: uri.into(),
            text: "choose Thing".into(),
        }]
    };
    let limits = EvaluationLimits::workbench();
    let analyzed = document
        .analyze_sources_with_background(
            &source("memory:/example"),
            limits,
            &mut DocumentServices::default(),
            library(),
            None,
        )
        .unwrap();
    assert_eq!(analyzed.snapshots.len(), 1);
    let valid = analyzed.valid_model.unwrap();
    assert_eq!(valid.references[0].target, "library#target");
    assert_eq!(
        valid.model.resources["memory:/library"].roots.as_slice(),
        ["library#target"]
    );
    assert_eq!(valid.model.elements.len(), 2);
    let shadow = document
        .analyze_sources_with_background(
            &source("memory:/library"),
            limits,
            &mut DocumentServices::default(),
            library(),
            None,
        )
        .unwrap_err();
    assert!(shadow.contains("shadows background resource"));

    let changed =
        compile(&structure.replace("class Target {", "class Target { attr extra: String [0,1];"));
    let foreign = prepare(&changed)
        .analyze_sources_with_background(
            &source("memory:/example"),
            limits,
            &mut DocumentServices::default(),
            library(),
            None,
        )
        .unwrap_err();
    assert!(foreign.contains("different schema"));
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn ordinary_string_rule_conversion_selects_the_exact_declaration() {
    use intersect_model::{core::query::QueryBudget, definitions::bundle::SourceSpan};
    use intersect_text::{
        document::DocumentServices, draft::StringRuleConversion, grammar::Grammar,
    };
    use std::cell::Cell;

    struct Provider {
        declaration: SourceSpan,
        calls: Cell<usize>,
    }
    impl StringRuleConversion for Provider {
        fn supports(&self, grammar: &Grammar, rule: &str) -> bool {
            grammar.declaration_sources.get(rule) == Some(&self.declaration)
        }

        fn convert(
            &self,
            grammar: &Grammar,
            rule: &str,
            spelling: &str,
            budget: &mut QueryBudget,
        ) -> Result<Option<String>, String> {
            assert!(self.supports(grammar, rule));
            budget.charge()?;
            self.calls.set(self.calls.get() + 1);
            Ok(spelling.strip_prefix('^').map(str::to_owned))
        }
    }

    let structure = r#"rcore 1; package names version "1";
        metamodel "urn:general-text" prefix n {
            class Root { attr selected: String [0,1]; attr raw: String [0,1]; }
        }"#;
    let grammar = r#"grammar independent.StringRules with org.eclipse.xtext.common.Terminals
        import "urn:general-text" as n
        Root returns n::Root: selected=Selected raw=Raw;
        Selected: ID;
        Raw: ID;"#;
    let compile =
        |grammar| ordinary::compile(compilation(structure, grammar), Profile::NativeV82).unwrap();
    let package = compile(grammar);
    let provider = Provider {
        declaration: package.grammar.as_ref().unwrap().declaration_sources["Selected"].clone(),
        calls: Cell::new(0),
    };
    let source = [Source {
        uri: "memory:/names".into(),
        text: "^left ^right".into(),
    }];
    let limits = EvaluationLimits::workbench();
    let prepare = |package: &intersect_text::package::Package| {
        DocumentLanguage::prepare(package, Default::default(), AnalysisLimits::workbench()).unwrap()
    };
    let document = prepare(&package);
    let plain = document.analyze_sources(&source, None, limits).unwrap();
    let convert = |document: &DocumentLanguage| {
        document
            .analyze_sources_with_string_rules(
                &source,
                limits,
                &mut DocumentServices::default(),
                &provider,
            )
            .unwrap()
            .valid_model
            .unwrap()
            .model
    };
    assert_eq!(
        plain.valid_model.unwrap().model.elements[0].values["selected"],
        "^left"
    );
    let model = convert(&document);
    let values = &model.elements[0].values;
    assert_eq!(values["selected"], "left");
    assert_eq!(values["raw"], "^right");
    assert_eq!(provider.calls.get(), 1);

    let changed = compile(&format!("// independent source\n{grammar}"));
    let changed_model = convert(&prepare(&changed));
    let values = &changed_model.elements[0].values;
    assert_eq!(values["selected"], "^left");
    assert_eq!(values["raw"], "^right");
    assert_eq!(provider.calls.get(), 1);

    let serializer = CanonicalSerializer::new(document, limits, Default::default());
    let spelling = |value: intersect_text::serialization::TerminalSpelling<'_>| {
        let text = value.value.as_str().ok_or("Expected a string")?;
        Ok(if value.terminal == "Selected" {
            format!("^{text}")
        } else {
            text.to_owned()
        })
    };
    let output = serializer
        .serialize_with_string_rules(
            &model,
            &mut DocumentServices::default(),
            &provider,
            spelling,
        )
        .unwrap();
    assert_eq!(output.sources[0].text.trim_end(), source[0].text);
    assert_eq!(provider.calls.get(), 2);
    assert!(serializer.serialize_with(&model, spelling).is_err());
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_default_id_values_and_references_remove_the_escape_prefix() {
    let grammar = MACHINE_TEXT
        .replacen("name=ID", "name=super::ID", 1)
        .replace("from=[m::State|ID]", "from=[m::State]");
    let package = ordinary::compile(compilation(MACHINE, &grammar), Profile::NativeV82).unwrap();
    let sources = [Source {
        uri: "memory:escaped-id.machine".into(),
        text: "machine ^machine { state ^state; state ^_value42; edge ^edge ^state -> ^_value42; }"
            .into(),
    }];
    let evaluated =
        intersect_text::evaluate_with_limits(&package, &sources, EvaluationLimits::workbench());
    let language =
        DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench())
            .unwrap();
    let document = language
        .analyze_sources(&sources, None, EvaluationLimits::workbench())
        .unwrap();
    assert!(
        evaluated.diagnostics.is_empty(),
        "{:?}",
        evaluated.diagnostics
    );
    assert!(
        document.diagnostics.is_empty(),
        "{:?}",
        document.diagnostics
    );
    let serialized =
        CanonicalSerializer::new(language, EvaluationLimits::workbench(), Default::default())
            .serialize(&evaluated.model)
            .unwrap();
    assert!(serialized.sources[0].text.contains("machine ^machine"));
    assert!(serialized.sources[0].text.contains("state ^state"));
    for actual in [evaluated, document.valid_model.unwrap()] {
        let find = |name: &str| {
            actual
                .model
                .elements
                .iter()
                .find(|element| element.values.get("name") == Some(&json!(name)))
                .unwrap()
        };
        assert_eq!(find("machine").class, "Machine");
        assert_eq!(find("edge").values["from"], json!(find("state").id));
        assert_eq!(find("edge").values["to"], json!(find("_value42").id));
        for (name, source_token) in [("state", "^state"), ("_value42", "^_value42")] {
            let target = &find(name).id;
            let reference = actual
                .references
                .iter()
                .find(|reference| &reference.target == target)
                .unwrap();
            assert_eq!(
                &sources[0].text[reference.start..reference.end],
                source_token
            );
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn selected_generic_imports_construct_the_same_graph_as_java_xtext() {
    use intersect_model::definitions::{
        ecore::ParseLimits,
        generic_types::{RuntimeType, Type},
        resources::ResourceSet,
    };
    let metamodel = DefinitionSource::new(
        "memory:/generic.ecore",
        SourceKind::Ecore,
        include_str!("../../../fixtures/xtext/imported-generic-model/imported.ecore"),
    );
    let mut terms = standard_terminals();
    terms.dependencies.push(metamodel.id.clone());
    let mut grammar = DefinitionSource::new(
        "memory:/GenericClosure.xtext",
        SourceKind::Xtext,
        include_str!("../../../fixtures/xtext/imported-generic-model/GenericClosure.xtext"),
    );
    grammar.dependencies = vec![metamodel.id.clone(), terms.id.clone()];
    let mut behavior = DefinitionSource::new(
        "memory:/behavior.rcore",
        SourceKind::RcoreBehavior,
        r#"rcore 1; package emptyRules version "1";"#,
    );
    behavior.dependencies.push(metamodel.id.clone());
    let original = BundleCompilation {
        bundle: DefinitionBundle {
            version: 1,
            namespaces: vec![],
            sources: vec![metamodel.clone(), terms, grammar.clone(), behavior.clone()],
        },
        ecore: metamodel.id.clone(),
        namespace: "urn:generic-closure".into(),
        xtext: Some(grammar.id),
        rcore_behavior: behavior.id,
        materialized_types: vec![],
    };
    let migration = intersect_model::migration::migrate_ecore_bundle_with_limits(
        original.bundle.clone(),
        &[(metamodel.id, "memory:/generic.rcore".into())].into(),
        ParseLimits::default(),
    )
    .unwrap();
    let mut input = intersect_text::migration::remap_compilation(&migration, &original).unwrap();
    let resources = ResourceSet::new(&input.bundle).unwrap();
    let ty = |name: &str, arguments| {
        RuntimeType::new(Type::Classifier {
            declaration: resources
                .resolve(&input.ecore, &format!("#//{name}"))
                .unwrap(),
            arguments,
            raw: false,
        })
        .unwrap()
    };
    let named = ty("Named", vec![]);
    let mut inferred = input.bundle.clone();
    inferred
        .namespaces
        .push(intersect_model::definitions::bundle::NamespaceBinding {
            namespace: "urn:generic-closure".into(),
            source: input.ecore.clone(),
        });
    let mut authored = DefinitionSource::new(
        "memory:/GenericInference.xtext",
        SourceKind::Xtext,
        include_str!("../../../fixtures/xtext/imported-generic-model/GenericInference.xtext"),
    );
    authored.dependencies = input.xtext.iter().cloned().collect();
    let inference_entry = authored.id.clone();
    inferred.sources.push(authored);
    input.materialized_types = vec![
        ty("Root", vec![]),
        ty("Box", vec![named.expression().clone()]),
        named,
    ];
    let package = ordinary::compile(input, Profile::NativeV82).unwrap();
    for (text, name) in [("root box example", "example"), ("root box ^root", "root")] {
        let result = intersect_text::evaluate_with_limits(
            &package,
            &[Source {
                uri: "memory:/object.model".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
        );
        assert!(
            result.diagnostics.is_empty(),
            "{text}: {:?}",
            result.diagnostics
        );
        let [root, boxed, item] = result.model.elements.as_slice() else {
            panic!("{text}: {:?}", result.model.elements);
        };
        for (object, name) in [(root, "Root"), (boxed, "Box"), (item, "Named")] {
            assert_eq!(package.schema.declarations[&object.class].name, name);
        }
        assert_eq!(json!(root.values), json!({"boxed": boxed.id}));
        assert_eq!(json!(boxed.values), json!({"item": item.id}));
        assert_eq!(json!(item.values), json!({"name": name}));
    }
    let incomplete = intersect_text::evaluate_with_limits(
        &package,
        &[Source {
            uri: "memory:/object.model".into(),
            text: "root box".into(),
        }],
        EvaluationLimits::workbench(),
    );
    assert!(!incomplete.diagnostics.is_empty());

    let inferred = intersect_text::inference::InferenceRequest {
        version: 1,
        bundle: inferred,
        grammar: inference_entry,
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    for (text, name) in [
        ("document root box example", "example"),
        ("document root box ^root", "root"),
    ] {
        let result = intersect_text::evaluate_with_limits(
            inferred.package(),
            &[Source {
                uri: "memory:/inferred.model".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
        );
        assert!(
            result.diagnostics.is_empty(),
            "{text}: {:?}",
            result.diagnostics
        );
        let [document, root, boxed, item] = result.model.elements.as_slice() else {
            panic!("{text}: {:?}", result.model.elements);
        };
        for (object, name) in [
            (document, "Document"),
            (root, "Root"),
            (boxed, "Box"),
            (item, "Named"),
        ] {
            assert_eq!(
                inferred.package().schema.declarations[&object.class].name,
                name
            );
        }
        assert_eq!(json!(document.values), json!({"contents": root.id}));
        assert_eq!(json!(root.values), json!({"boxed": boxed.id}));
        assert_eq!(json!(boxed.values), json!({"item": item.id}));
        assert_eq!(json!(item.values), json!({"name": name}));
    }
    let incomplete = intersect_text::evaluate_with_limits(
        inferred.package(),
        &[Source {
            uri: "memory:/inferred.model".into(),
            text: "document root box".into(),
        }],
        EvaluationLimits::workbench(),
    );
    assert!(!incomplete.diagnostics.is_empty());
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_inference_inspection_preserves_imported_provider_requirements() {
    use intersect_model::definitions::{bundle::NamespaceBinding, schema::MemberIdentity};
    use intersect_text::inference::{InferenceRequest, infer_metamodels_with_profile};

    let imported = DefinitionSource::new(
        "memory:/catalog.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package catalog version "1";
        metamodel "urn:catalog" prefix catalog {
            class Item { attr name: String [0,1]; attr label: String [0,1] derived; }
        }
        behavior {
            import model "urn:catalog" as catalog;
            projection catalog.Item.label from name;
        }"#,
    );
    let terms = standard_terminals();
    let mut grammar = DefinitionSource::new(
        "memory:/CatalogEntry.xtext",
        SourceKind::Xtext,
        r#"grammar audit.CatalogEntry with org.eclipse.xtext.common.Terminals
        generate entry "urn:catalog-entry"
        import "urn:catalog" as catalog
        Root: item=Item;
        Item returns catalog::Item: name=ID;"#,
    );
    grammar
        .dependencies
        .extend([imported.id.clone(), terms.id.clone()]);
    let request = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            namespaces: vec![NamespaceBinding {
                namespace: "urn:catalog".into(),
                source: imported.id.clone(),
            }],
            sources: vec![imported.clone(), terms, grammar],
        },
    };
    let profile = Profile::NativeV82;
    let definitions = infer_metamodels_with_profile(
        &request.bundle,
        &request.grammar,
        Default::default(),
        profile,
        None,
    )
    .unwrap();
    let (class, _) = definitions
        .schema
        .declarations
        .iter()
        .find(|(_, declaration)| {
            declaration.namespace == "urn:catalog" && declaration.name == "Item"
        })
        .unwrap();
    let label = definitions
        .schema
        .effective_feature(class, "label")
        .unwrap();
    assert!(label.feature.derived);
    let MemberIdentity::Source { declaration } = label.identity else {
        panic!("Imported feature identity must retain its source");
    };
    assert_eq!(declaration.source, imported.id);

    request
        .validate_grammar(Default::default(), &[], None)
        .unwrap();

    let Err(errors) =
        request.compile_with_selected_profile(Default::default(), Some(profile), &[], None, None)
    else {
        panic!("Strict compilation must require the language-owned provider");
    };
    assert!(
        errors.iter().any(|error| error.message.contains(".label")),
        "{errors:?}"
    );

    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(profile),
            &[],
            None,
            Some(&imported.id),
        )
        .unwrap();
    let installed = language
        .package()
        .schema
        .effective_feature(class, "label")
        .unwrap();
    assert_eq!(installed.identity, MemberIdentity::Source { declaration });
    assert!(
        language
            .package()
            .semantics
            .derived
            .iter()
            .any(|provider| provider.class == *class && provider.feature == "label")
    );
    let result = intersect_text::evaluate(
        language.package(),
        &[Source {
            uri: "memory:/catalog.model".into(),
            text: "book".into(),
        }],
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let [root, item] = result.model.elements.as_slice() else {
        panic!("Expected root and imported item");
    };
    assert_eq!(root.values["item"], json!(item.id));
    assert_eq!(item.values["name"], json!("book"));
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn inferred_enum_literal_getter_matches_java_xtext() {
    use intersect_model::{
        api::{BasicModel, ModelEdit},
        core::query::QueryBudget,
        definitions::bundle::NamespaceBinding,
    };
    use intersect_text::{extensions::RcoreGetters, inference::InferenceRequest};

    let namespace = "http://www.eclipse.org/xtext/common/JavaVMTypes";
    let structure = DefinitionSource::new(
        "memory:/enum-fixture.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package types version "1";
        metamodel "http://www.eclipse.org/xtext/common/JavaVMTypes" prefix jvm {
            abstract class JvmMember {}
            class JvmField extends JvmMember {}
            class JvmEnumerationLiteral extends JvmField {}
            abstract class JvmDeclaredType { ref members: JvmMember [0,*] containment; }
            class JvmEnumerationType extends JvmDeclaredType {
                ref literals: JvmEnumerationLiteral [0,*] readonly transient derived;
            }
        }"#,
    );
    let mut behavior = DefinitionSource::new(
        "memory:/JvmEnumerationLiterals.rcore",
        SourceKind::RcoreBehavior,
        include_str!("../../../fixtures/compatibility/upstream/xtext/JvmEnumerationLiterals.rcore"),
    );
    behavior.dependencies.push(structure.id.clone());
    let mut syntax = DefinitionSource::new(
        "memory:/Enums.xtext",
        SourceKind::Xtext,
        r#"grammar audit.Enums
        generate enums "urn:audit-enums"
        import "http://www.eclipse.org/xtext/common/JavaVMTypes" as jvm
        Root: item=Enumeration;
        Enumeration returns jvm::JvmEnumerationType: {jvm::JvmEnumerationType} 'enum';"#,
    );
    syntax
        .dependencies
        .extend([structure.id.clone(), behavior.id.clone()]);
    let request = InferenceRequest {
        version: 1,
        grammar: syntax.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            namespaces: vec![NamespaceBinding {
                source: structure.id.clone(),
                namespace: namespace.into(),
            }],
            sources: vec![structure, behavior.clone(), syntax],
        },
    };
    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            Some(&behavior.id),
        )
        .unwrap();
    let package = language.package();
    let getters = RcoreGetters::from_inferred(
        &language,
        &Default::default(),
        Default::default(),
        Default::default(),
    )
    .unwrap();
    assert!(std::ptr::eq(getters.schema(), &package.schema));
    assert_eq!(getters.entry(), &behavior.id);
    let mut model = BasicModel::new(package.schema.clone()).unwrap();
    for (id, name) in [
        ("enumeration", "JvmEnumerationType"),
        ("metadata", "JvmField"),
        ("first", "JvmEnumerationLiteral"),
        ("second", "JvmEnumerationLiteral"),
    ] {
        let (class, _) = package
            .schema
            .declarations
            .iter()
            .find(|(_, declaration)| declaration.namespace == namespace && declaration.name == name)
            .unwrap();
        model.create(id, class, "memory:/enum.model").unwrap();
    }
    let observations: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/compatibility/upstream/xtext/JvmEnumerationLiterals.observations.json"
    ))
    .unwrap();
    for case in observations["cases"].as_array().unwrap() {
        model
            .set("enumeration", "members", case["members"].clone())
            .unwrap();
        assert_eq!(
            getters
                .read_model(
                    &model,
                    "enumeration",
                    "literals",
                    &mut QueryBudget::new(10_000)
                )
                .unwrap(),
            case["literals"]
        );
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn inferred_xbase_valid_feature_reads_the_link_issue_code() {
    use intersect_model::{
        api::{BasicModel, ModelEdit},
        core::query::QueryBudget,
        definitions::bundle::NamespaceBinding,
    };
    use intersect_text::{extensions::RcoreGetters, inference::InferenceRequest};

    let namespace = "http://www.eclipse.org/xtext/xbase/Xbase";
    let structure = DefinitionSource::new(
        "memory:/valid-feature-structure.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package calls version "1";
        metamodel "http://www.eclipse.org/xtext/xbase/Xbase" prefix xbase {
            abstract class XExpression {}
            abstract class XAbstractFeatureCall extends XExpression {
                attr invalidFeatureIssueCode: String [0,1] transient;
                attr validFeature: Bool [0,1] readonly transient derived;
            }
            class XFeatureCall extends XAbstractFeatureCall {}
            class XConstructorCall extends XExpression {
                attr invalidFeatureIssueCode: String [0,1] transient;
                attr validFeature: Bool [0,1] readonly transient derived;
            }
        }"#,
    );
    let mut behavior = DefinitionSource::new(
        "memory:/XbaseValidFeature.rcore",
        SourceKind::RcoreBehavior,
        include_str!("../../../fixtures/compatibility/upstream/xtext/XbaseValidFeature.rcore"),
    );
    behavior.dependencies.push(structure.id.clone());
    let mut syntax = DefinitionSource::new(
        "memory:/Calls.xtext",
        SourceKind::Xtext,
        r#"grammar audit.Calls
        generate calls "urn:audit-calls"
        import "http://www.eclipse.org/xtext/xbase/Xbase" as xbase
        Root: (feature=Feature | constructor=Constructor);
        Feature returns xbase::XFeatureCall: {xbase::XFeatureCall} 'feature';
        Constructor returns xbase::XConstructorCall: {xbase::XConstructorCall} 'constructor';"#,
    );
    syntax
        .dependencies
        .extend([structure.id.clone(), behavior.id.clone()]);
    let request = InferenceRequest {
        version: 1,
        grammar: syntax.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            namespaces: vec![NamespaceBinding {
                source: structure.id.clone(),
                namespace: namespace.into(),
            }],
            sources: vec![structure, behavior.clone(), syntax],
        },
    };
    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            Some(&behavior.id),
        )
        .unwrap();
    let schema = &language.package().schema;
    let getters = RcoreGetters::from_inferred(
        &language,
        &Default::default(),
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let mut model = BasicModel::new(schema.clone()).unwrap();
    for (id, name) in [
        ("feature", "XFeatureCall"),
        ("constructor", "XConstructorCall"),
    ] {
        let (class, _) = schema
            .declarations
            .iter()
            .find(|(_, declaration)| declaration.namespace == namespace && declaration.name == name)
            .unwrap();
        model.create(id, class, "memory:/calls.model").unwrap();
    }
    let observations: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/compatibility/upstream/xtext/XbaseValidFeature.observations.json"
    ))
    .unwrap();
    for case in observations["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["source"].is_null())
    {
        let call = case["call"].as_str().unwrap();
        model
            .set(call, "invalidFeatureIssueCode", case["issue"].clone())
            .unwrap();
        assert_eq!(
            getters
                .read_model(&model, call, "validFeature", &mut QueryBudget::new(10_000))
                .unwrap(),
            case["valid"]
        );
    }
}

#[path = "../../../fixtures/compatibility/upstream/xtext/xtype_function_types.rs"]
mod xtype_function_types;

#[path = "../../../fixtures/compatibility/upstream/xtext/xbase_feature_call_flags_checks.rs"]
mod xbase_feature_call_flags_checks;

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn xbase_feature_call_flags_follow_link_candidates() {
    use intersect_model::definitions::bundle::NamespaceBinding;
    use intersect_text::inference::infer_metamodels_with_profile;

    let namespace = "http://www.eclipse.org/xtext/xbase/Xbase";
    let structure = DefinitionSource::new(
        "memory:/xbase-flags.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package xbase version "1";
        metamodel "http://www.eclipse.org/xtext/xbase/Xbase" prefix xbase {
            abstract class XExpression {}
            class XFeatureCall extends XExpression {
                attr packageFragment: Bool [0,1] transient derived;
                attr typeLiteral: Bool [0,1] transient derived;
            }
            class XMemberFeatureCall extends XExpression {
                ref memberCallTarget: XExpression [0,1] containment;
                attr packageFragment: Bool [0,1] transient derived;
                attr typeLiteral: Bool [0,1] transient derived;
                attr staticWithDeclaringType: Bool [0,1] transient derived;
            }
            class XAssignment extends XExpression {
                ref assignable: XExpression [0,1] containment;
                attr staticWithDeclaringType: Bool [0,1] transient derived;
            }
            class XStringLiteral extends XExpression {}
        }"#,
    );
    let mut syntax = DefinitionSource::new(
        "memory:/Flags.xtext",
        SourceKind::Xtext,
        r#"grammar audit.Flags
        generate flags "urn:audit-flags"
        import "http://www.eclipse.org/xtext/xbase/Xbase" as xbase
        Root: expression=Expression;
        Expression returns xbase::XExpression:
            {xbase::XFeatureCall} 'feature' | {xbase::XMemberFeatureCall} 'member' |
            {xbase::XAssignment} 'assignment' | {xbase::XStringLiteral} 'string';"#,
    );
    syntax.dependencies.push(structure.id.clone());
    let entry = syntax.id.clone();
    let definitions = infer_metamodels_with_profile(
        &DefinitionBundle {
            version: 1,
            namespaces: vec![NamespaceBinding {
                source: structure.id.clone(),
                namespace: namespace.into(),
            }],
            sources: vec![structure, syntax],
        },
        &entry,
        Default::default(),
        Profile::NativeV82,
        None,
    )
    .unwrap();
    assert_eq!(
        xbase_feature_call_flags_checks::check(&definitions.schema),
        28
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn inferred_grammar_requires_an_exact_host_setting() {
    use intersect_model::definitions::bundle::NamespaceBinding;
    use intersect_text::inference::{InferenceRequest, infer_metamodels_with_profile};

    let model = DefinitionSource::new(
        "memory:computed-item.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package item version "1";
            metamodel "urn:computed-item" prefix m {
                class Item {
                    attr backing: String [0,1];
                    attr computed: String [1,1] derived;
                }
            }"#,
    );
    let terminals = standard_terminals();
    let mut grammar = DefinitionSource::new(
        "memory:computed-envelope.xtext",
        SourceKind::Xtext,
        r#"grammar independent.Envelope with org.eclipse.xtext.common.Terminals
           generate envelope "urn:computed-envelope"
           import "urn:computed-item" as m
           Root: object=Item<true>;
           Item<Enabled> returns m::Item: <Enabled> 'item' computed=ID;"#,
    );
    grammar.dependencies = vec![model.id.clone(), terminals.id.clone()];
    let request = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            namespaces: vec![NamespaceBinding {
                source: model.id.clone(),
                namespace: "urn:computed-item".into(),
            }],
            sources: vec![model.clone(), terminals.clone(), grammar.clone()],
        },
    };
    let limits = Default::default();
    let profile = Profile::NativeV82;
    let mut schema =
        infer_metamodels_with_profile(&request.bundle, &request.grammar, limits, profile, None)
            .unwrap()
            .schema;
    intersect_text::grammar::prepare_ecore_reference_context(&mut schema).unwrap();
    let class = schema
        .class_key(&model.id, "urn:computed-item", "Item")
        .unwrap();
    let contract = ComputedSettingContract {
        version: 1,
        schema_revision: schema.revision.clone(),
        class: class.into(),
        class_identity: schema.identity(class),
        feature: "computed".into(),
        member: schema
            .effective_feature(class, "computed")
            .unwrap()
            .identity,
        provider: ProviderId {
            name: "test.inferred.inverse".into(),
            version: "1".into(),
        },
        sources: vec![model.id.clone(), terminals.id, grammar.id.clone()],
        operations: vec![SettingOperation::Set],
    };
    let compile = |contracts| {
        request.compile_with_selected_profile(limits, Some(profile), contracts, None, None)
    };
    let missing = compile(&[]).err().unwrap();
    assert!(
        missing[0].message.contains("semantic provider"),
        "{missing:?}"
    );
    let mut wrong_source = contract.clone();
    wrong_source.sources.retain(|source| source != &grammar.id);
    let rejected = compile(std::slice::from_ref(&wrong_source)).err().unwrap();
    assert!(
        rejected[0].message.contains("omits the Xtext source"),
        "{rejected:?}"
    );

    let contracts = std::slice::from_ref(&contract);
    request.validate_grammar(limits, contracts, None).unwrap();
    let rejected = request
        .validate_grammar(limits, std::slice::from_ref(&wrong_source), None)
        .unwrap_err();
    assert!(
        rejected[0].message.contains("omits the Xtext source"),
        "{rejected:?}"
    );
    assert!(request.validate_grammar(limits, &[], None).is_err());

    let language = compile(contracts).unwrap();
    let replayed = language
        .recompile_with_context(limits, contracts, None)
        .unwrap();
    let package = replayed.package();
    let provider = TestProjection(contract.clone());
    let settings = TextSettings::new(package, &request.bundle, &[&provider]).unwrap();
    let source = [Source {
        uri: "memory:instance.envelope".into(),
        text: "item hello".into(),
    }];
    let missing_provider =
        intersect_text::evaluate_stored(package, &source, EvaluationLimits::workbench())
            .err()
            .unwrap();
    assert!(
        missing_provider.contains("providers are not installed"),
        "{missing_provider}"
    );
    let parsed = intersect_text::evaluate_stored_with_settings(
        package,
        &source,
        EvaluationLimits::workbench(),
        &settings,
    )
    .unwrap();
    assert!(
        parsed.evaluation.diagnostics.is_empty(),
        "{:?}",
        parsed.evaluation.diagnostics
    );
    let item = parsed.store.query(Query::Class(class)).unwrap();
    assert_eq!(item.len(), 1);
    assert_eq!(
        settings
            .read(
                &parsed.store,
                &item[0],
                class,
                "computed",
                &mut QueryBudget::new(100)
            )
            .unwrap(),
        json!("hello")
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn transitive_metamodel_targets_match_java_xtext() {
    use intersect_model::definitions::{bundle::NamespaceBinding, ecore::ParseLimits};
    use intersect_text::inference::InferenceRequest;

    let model = DefinitionSource::new(
        "memory:/Frames.ecore",
        SourceKind::Ecore,
        include_str!("../../../fixtures/xtext/transitive-import/Frames.ecore"),
    );
    let terms = standard_terminals();
    let mut grammar = DefinitionSource::new(
        "memory:/TransitiveImport.xtext",
        SourceKind::Xtext,
        include_str!("../../../fixtures/xtext/transitive-import/TransitiveImport.xtext"),
    );
    grammar
        .dependencies
        .extend([model.id.clone(), terms.id.clone()]);
    let bundle = DefinitionBundle {
        version: 1,
        sources: vec![model.clone(), terms, grammar],
        namespaces: ["urn:transitive:frames", "urn:transitive:shared"]
            .into_iter()
            .map(|namespace| NamespaceBinding {
                namespace: namespace.into(),
                source: model.id.clone(),
            })
            .collect(),
    };
    let bundle = intersect_model::migration::migrate_ecore_bundle_with_limits(
        bundle,
        &[(model.id, "memory:/Frames.rcore".into())].into(),
        ParseLimits::default(),
    )
    .unwrap()
    .converted
    .unwrap();
    let grammar = bundle
        .sources
        .iter()
        .find(|source| source.id.uri == "memory:/TransitiveImport.xtext")
        .unwrap()
        .id
        .clone();
    let request = InferenceRequest {
        version: 1,
        bundle,
        grammar,
    };
    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            None,
        )
        .unwrap();
    let schema = &language.package().schema;
    let (frame, _) = schema
        .declarations
        .iter()
        .find(|(_, declaration)| {
            declaration.namespace == "urn:transitive:frames" && declaration.name == "Frame"
        })
        .unwrap();
    let endpoint = &schema
        .effective_feature(frame, "endpoint")
        .unwrap()
        .feature
        .target;
    let declaration = &schema.declarations[endpoint];
    assert_eq!(declaration.namespace, "urn:transitive:shared");
    assert_eq!(declaration.name, "Endpoint");
    assert!(
        schema
            .declarations
            .values()
            .all(|declaration| declaration.name != "Unrelated")
    );
    let replay = language.recompile(Default::default()).unwrap();
    assert_eq!(replay.package().schema, *schema);
    assert_prediction_fixture(
        language.package(),
        include_str!(
            "../../../fixtures/xtext/transitive-import/TransitiveImport.observations.json"
        ),
        false,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn xtype_function_targets_match_java_xtext() {
    use intersect_model::{
        api::{BasicModel, ModelEdit},
        core::{
            query::{DerivedValues, QueryBudget},
            storage::ModelRead,
        },
        definitions::bundle::NamespaceBinding,
    };
    use intersect_text::inference::infer_metamodels_with_profile;
    use xtype_function_types::{FunctionTypes, TypeEnvironment};

    struct Library {
        available: bool,
    }
    impl TypeEnvironment for Library {
        fn resolve_reference(
            &self,
            store: &dyn ModelRead,
            reference: &str,
            work: &mut QueryBudget,
        ) -> Result<Option<String>, String> {
            work.charge()?;
            Ok(store
                .value(reference, "type")?
                .and_then(|value| value.as_str().map(str::to_owned)))
        }
        fn library_type(
            &self,
            store: &dyn ModelRead,
            binary_name: &str,
            work: &mut QueryBudget,
        ) -> Result<Option<String>, String> {
            work.charge()?;
            if !self.available {
                return Ok(None);
            }
            Ok(store.class(binary_name)?.map(|_| binary_name.to_owned()))
        }
    }

    let jvm_namespace = "http://www.eclipse.org/xtext/common/JavaVMTypes";
    let xtype_namespace = "http://www.eclipse.org/xtext/xbase/Xtype";
    let jvm = DefinitionSource::new(
        "memory:/jvm.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package jvm version "1";
        metamodel "http://www.eclipse.org/xtext/common/JavaVMTypes" prefix jvm {
            abstract class JvmType {}
            class JvmVoid extends JvmType {}
            class JvmGenericType extends JvmType {}
            class JvmPrimitiveType extends JvmType {}
            abstract class JvmTypeReference {}
            class JvmParameterizedTypeReference extends JvmTypeReference { ref type: JvmType [0,1]; }
        }"#,
    );
    let mut xtype = DefinitionSource::new(
        "memory:/xtype.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package xtype version "1";
        metamodel "http://www.eclipse.org/xtext/xbase/Xtype" prefix xtype {
            class XFunctionTypeRef extends external "memory:/jvm.rcore#//JvmTypeReference" {
                ref paramTypes: external "memory:/jvm.rcore#//JvmTypeReference" [0,*] containment;
                ref returnType: external "memory:/jvm.rcore#//JvmTypeReference" [0,1] containment;
                ref type: external "memory:/jvm.rcore#//JvmType" [0,1] transient derived;
            }
        }"#,
    );
    xtype.dependencies.push(jvm.id.clone());
    let mut syntax = DefinitionSource::new(
        "memory:/FunctionTypes.xtext",
        SourceKind::Xtext,
        r#"grammar audit.FunctionTypes
        generate examples "urn:function-type-examples"
        import "http://www.eclipse.org/xtext/xbase/Xtype" as xtype
        import "http://www.eclipse.org/xtext/common/JavaVMTypes" as jvm
        Root: value=Signature;
        Signature returns xtype::XFunctionTypeRef: {xtype::XFunctionTypeRef} 'function';"#,
    );
    syntax
        .dependencies
        .extend([xtype.id.clone(), jvm.id.clone()]);
    let entry = syntax.id.clone();
    let bundle = DefinitionBundle {
        version: 1,
        namespaces: vec![
            NamespaceBinding {
                source: jvm.id.clone(),
                namespace: jvm_namespace.into(),
            },
            NamespaceBinding {
                source: xtype.id.clone(),
                namespace: xtype_namespace.into(),
            },
        ],
        sources: vec![jvm, xtype, syntax],
    };
    let mut indirect = bundle.clone();
    let syntax = indirect.sources.last_mut().unwrap();
    let mut without_jvm_import = DefinitionSource::new(
        &syntax.id.uri,
        SourceKind::Xtext,
        syntax.text.replace(
            r#"import "http://www.eclipse.org/xtext/common/JavaVMTypes" as jvm"#,
            "",
        ),
    );
    without_jvm_import
        .dependencies
        .push(syntax.dependencies[0].clone());
    let indirect_entry = without_jvm_import.id.clone();
    *syntax = without_jvm_import;
    let indirect = infer_metamodels_with_profile(
        &indirect,
        &indirect_entry,
        Default::default(),
        Profile::NativeV82,
        None,
    )
    .unwrap();
    assert!(indirect.schema.declarations.values().any(|declaration| {
        declaration.namespace == jvm_namespace && declaration.name == "JvmTypeReference"
    }));
    let definitions = infer_metamodels_with_profile(
        &bundle,
        &entry,
        Default::default(),
        Profile::NativeV82,
        None,
    )
    .unwrap();
    let schema = &definitions.schema;
    let provider = FunctionTypes::new(schema, &Library { available: true }).unwrap();
    let class = |name| {
        schema
            .declarations
            .iter()
            .find(|(_, d)| d.name == name)
            .unwrap()
            .0
    };
    let mut model = BasicModel::new(schema.clone()).unwrap();
    let uri = "memory:/function-type.model";
    model
        .create("function", class("XFunctionTypeRef"), uri)
        .unwrap();
    for (id, kind) in [
        ("void", "JvmVoid"),
        ("boxed-void", "JvmGenericType"),
        ("primitive", "JvmPrimitiveType"),
    ] {
        model.create(id, class(kind), uri).unwrap();
    }
    let reference = class("JvmParameterizedTypeReference");
    for state in ["void", "boxed-void", "primitive", "unbound", "unresolved"] {
        let id = format!("return-{state}");
        model.create(&id, reference, uri).unwrap();
        if !matches!(state, "unbound" | "unresolved") {
            model.set(&id, "type", json!(state)).unwrap();
        }
    }
    for family in ["Function", "Procedure"] {
        for arity in 0..=6 {
            let id = format!("org.eclipse.xtext.xbase.lib.{family}s${family}{arity}");
            model.create(&id, class("JvmGenericType"), uri).unwrap();
        }
    }
    let parameters: Vec<_> = (0..9).map(|index| format!("parameter-{index}")).collect();
    for parameter in &parameters {
        model.create(parameter, reference, uri).unwrap();
    }
    let observations: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/compatibility/upstream/xtext/XtypeFunctionTypes.observations.json"
    ))
    .unwrap();
    for case in observations["cases"].as_array().unwrap() {
        let state = case["return_type"].as_str().unwrap();
        let arity = case["arity"].as_u64().unwrap() as usize;
        model
            .set("function", "paramTypes", json!(parameters[..arity]))
            .unwrap();
        let returns = if state == "absent" {
            serde_json::Value::Null
        } else {
            json!(format!("return-{state}"))
        };
        model.set("function", "returnType", returns).unwrap();
        assert_eq!(
            provider
                .read(&model, "function", "type", &mut QueryBudget::new(1_000))
                .unwrap(),
            case["type"],
            "{state} at arity {arity}",
        );
    }
    assert!(
        provider
            .read(&model, "function", "type", &mut QueryBudget::new(2))
            .is_err()
    );
    let missing = FunctionTypes::new(schema, &Library { available: false }).unwrap();
    assert!(
        missing
            .read(&model, "function", "type", &mut QueryBudget::new(1_000))
            .unwrap()
            .is_null()
    );
}

fn compile_prediction_fixture(
    uri: &str,
    text: &str,
) -> Result<
    intersect_text::inference::InferredLanguage,
    Vec<intersect_model::definitions::schema::Diagnostic>,
> {
    use intersect_text::inference::InferenceRequest;
    let terms = standard_terminals();
    let mut grammar = DefinitionSource::new(uri, SourceKind::Xtext, text);
    grammar.dependencies.push(terms.id.clone());
    InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![terms, grammar],
            namespaces: vec![],
        },
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
}
fn assert_prediction_fixture(
    package: &intersect_text::package::Package,
    observations: &str,
    check_syntax_offsets: bool,
) {
    assert_prediction_fixture_with_limits(
        package,
        observations,
        check_syntax_offsets,
        EvaluationLimits::native(),
    );
}

fn assert_prediction_fixture_with_limits(
    package: &intersect_text::package::Package,
    observations: &str,
    check_syntax_offsets: bool,
    limits: EvaluationLimits,
) {
    use serde_json::Value;
    use std::collections::BTreeMap;

    let oracle: Value = serde_json::from_str(observations).unwrap();
    for expected in oracle["cases"].as_array().unwrap() {
        let text = expected["text"].as_str().unwrap();
        let result = intersect_text::evaluate_with_limits(
            package,
            &[Source {
                uri: "memory:/constructor.family".into(),
                text: text.into(),
            }],
            limits,
        );
        let accepted = result.diagnostics.is_empty();
        assert_eq!(
            Value::Bool(accepted),
            expected["accepted"],
            "{text}: {:?}",
            result.diagnostics
        );
        if check_syntax_offsets {
            let offsets: Vec<_> = result.diagnostics.iter().map(|error| error.start).collect();
            assert_eq!(json!(offsets), expected["syntax_offsets"], "{text}");
        }
        if !accepted {
            continue;
        }
        let ordered = containment_order(
            &package.schema,
            result
                .model
                .resources
                .values()
                .flat_map(|resource| resource.roots.iter().map(String::as_str)),
            result
                .model
                .elements
                .iter()
                .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
        );
        let indexes: BTreeMap<_, _> = ordered
            .iter()
            .enumerate()
            .map(|(index, (id, _, _))| (*id, index))
            .collect();
        let graph: Vec<_> = ordered
            .into_iter()
            .map(|(_, class, values)| {
                let fields = package.schema.features(class).unwrap();
                let mut values = values.clone();
                for (name, value) in &mut values {
                    if fields[name].reference {
                        if let Some(id) = value.as_str() {
                            *value = json!(indexes[id]);
                        } else if let Some(items) = value.as_array_mut() {
                            for item in items {
                                *item = json!(indexes[item.as_str().unwrap()]);
                            }
                        }
                    }
                }
                json!([package.schema.declarations[class].name, values])
            })
            .collect();
        assert_eq!(json!(graph), expected["model"], "{text}");
    }
}
type PredictionGraphRow<'a> = (
    &'a str,
    &'a str,
    &'a std::collections::BTreeMap<String, serde_json::Value>,
);

fn check_prepared_ordinary_grammar(
    compilation: &BundleCompilation,
    migration: &intersect_model::definitions::ecore_migration::BundleMigrationReport,
    fixture: &serde_json::Value,
    options: intersect_text::grammar::GeneratorOptions,
    executable: &Result<Package, Vec<intersect_model::definitions::schema::Diagnostic>>,
) {
    use intersect_model::core::frozen::FrozenStore;
    use intersect_text::draft::{DraftLanguage, GrammarPolicy, OpenDraftCapability};
    use intersect_text::preparation::{PreparedLanguageDefinition, SavedOrdinaryDefinition};

    let profile = Profile::NativeV82;
    let policy = Default::default();
    let prepared = if options == Default::default() {
        ordinary::prepare_with_context(compilation, migration, profile, &[], None, policy, policy)
    } else {
        ordinary::prepare_with_generator_options(
            compilation,
            migration,
            options,
            &[],
            None,
            policy,
            policy,
        )
    };
    let (package, prepared) = match (executable, prepared) {
        (Ok(package), Ok(prepared)) => (package, prepared),
        (Err(expected), Err(actual)) => {
            assert_eq!(&actual, expected, "{}", fixture["grammar"]);
            return;
        }
        (Ok(_), Err(errors)) => panic!("{}: inspection rejected {errors:?}", fixture["grammar"]),
        (Err(errors), Ok(_)) => panic!("{}: executable rejected {errors:?}", fixture["grammar"]),
    };

    let inspect = |definition: &PreparedLanguageDefinition<'_>| {
        assert!(definition.sources() == &compilation.bundle);
        assert!(definition.selection().bundle == &compilation.bundle);
        assert_eq!(
            definition.selection().materialized_types,
            compilation.materialized_types,
        );
        assert_eq!(json!(definition.schema()), json!(package.schema));
        assert_eq!(json!(definition.grammar()), json!(package.grammar));
        let generated = definition.generated_grammar_sources();
        let expected_generated = package
            .sources
            .keys()
            .filter(|name| name.starts_with("generated:xtext:"))
            .count();
        assert_eq!(
            generated.len(),
            expected_generated,
            "{}",
            fixture["grammar"]
        );
        for source in generated {
            source.validate().unwrap();
            assert!(compilation.bundle.source(&source.id).is_err());
            assert_eq!(
                package.sources[&format!("generated:xtext:{}", source.id.uri)],
                source.text,
            );
        }
        assert!(definition.runtime_admission().is_none());
        let grammar = GrammarPolicy::new(definition);
        let capability = OpenDraftCapability::new(definition, &grammar).unwrap();
        let language =
            DraftLanguage::bind(definition, &capability, AnalysisLimits::workbench()).unwrap();
        let mut reports = Vec::new();
        for case in fixture["cases"].as_array().unwrap() {
            let source = Source {
                uri: "memory:ordinary-draft.model".into(),
                text: case["text"].as_str().unwrap().into(),
            };
            let mut store = FrozenStore::for_schema(definition.schema()).unwrap();
            let parsed = language.parse_runtime_into(
                &source,
                EvaluationLimits::workbench(),
                &mut store,
                &mut QueryBudget::new(200_000),
            );
            reports.push(json!(&parsed));
            let accepted = parsed
                .as_ref()
                .is_ok_and(|(evaluation, _, _)| evaluation.diagnostics.is_empty());
            assert_eq!(
                json!(accepted),
                case["accepted"],
                "{}: {case}",
                fixture["grammar"]
            );
            if accepted {
                let (evaluation, proxies, _) = parsed.unwrap();
                assert_eq!(proxies, 0, "{case}");
                assert!(evaluation.unresolved_references.is_empty(), "{case}");
                let model = store.into_model().unwrap();
                let expected = intersect_text::evaluate_with_limits(
                    package,
                    std::slice::from_ref(&source),
                    EvaluationLimits::workbench(),
                );
                assert!(expected.diagnostics.is_empty(), "{case}");
                assert_eq!(
                    json!(model.elements),
                    json!(expected.model.elements),
                    "{case}"
                );
                assert_eq!(
                    model.resources[&source.uri].roots, expected.model.resources[&source.uri].roots,
                    "{case}",
                );
            }
        }
        reports
    };
    let fresh_reports = inspect(&prepared);

    let saved = json!(prepared.save_ordinary_host_cache().unwrap());
    let mut decoded: SavedOrdinaryDefinition = serde_json::from_value(saved.clone()).unwrap();
    let restored = decoded.prepare_host_cache(profile, policy).unwrap();
    assert_eq!(
        restored.generated_grammar_sources(),
        prepared.generated_grammar_sources()
    );
    assert_eq!(inspect(&restored), fresh_reports, "{}", fixture["grammar"]);

    if fixture["grammar"] == "audit.DistinctCaseParameter.xtext" {
        let mut tampered = saved.clone();
        tampered["generated_grammar_sources"][0]["text"] = json!("changed grammar");
        let mut decoded: SavedOrdinaryDefinition = serde_json::from_value(tampered).unwrap();
        assert!(decoded.prepare_host_cache(profile, policy).is_err());
        let mut omitted = saved;
        omitted
            .as_object_mut()
            .unwrap()
            .remove("generated_grammar_sources");
        let mut decoded: SavedOrdinaryDefinition = serde_json::from_value(omitted).unwrap();
        assert!(decoded.prepare_host_cache(profile, policy).is_err());
    }
}

fn containment_order<'a>(
    schema: &intersect_model::definitions::schema::Schema,
    roots: impl DoubleEndedIterator<Item = &'a str>,
    objects: impl Iterator<Item = PredictionGraphRow<'a>>,
) -> Vec<PredictionGraphRow<'a>> {
    let objects: std::collections::BTreeMap<_, _> = objects.map(|row| (row.0, row)).collect();
    let mut pending: Vec<_> = roots.rev().collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut ordered = Vec::with_capacity(objects.len());
    while let Some(id) = pending.pop() {
        assert!(seen.insert(id));
        let row @ (_, class, values) = objects[id];
        ordered.push(row);
        let fields = schema.prepared_features(class).unwrap();
        for name in fields.order().iter().rev() {
            if fields.fields()[name].containment {
                if let Some(child) = values[name].as_str() {
                    pending.push(child);
                } else if let Some(children) = values[name].as_array() {
                    pending.extend(children.iter().rev().map(|child| child.as_str().unwrap()));
                }
            }
        }
    }
    assert_eq!(ordered.len(), objects.len());
    ordered
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn eof_recovery_in_predicated_grammars_matches_java_xtext() {
    use serde_json::Value;

    let fixtures: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/prediction/eof-recovery-observations.json"
    ))
    .unwrap();
    let mut compared = 0;
    for fixture in fixtures {
        let grammar = fixture["grammar"].as_str().unwrap();
        let language = compile_prediction_fixture(
            &format!("memory:/{grammar}"),
            fixture["source"].as_str().unwrap(),
        )
        .unwrap();
        let package = language.package();
        let document =
            DocumentLanguage::prepare(package, Default::default(), AnalysisLimits::workbench())
                .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let source = Source {
                uri: "memory:/prediction.model".into(),
                text: text.into(),
            };
            let analysis = document
                .analyze(&source, None, EvaluationLimits::workbench())
                .unwrap_or_else(|error| panic!("{grammar} {text}: {error}"));
            assert_eq!(
                analysis.valid_model.is_some(),
                case["accepted"].as_bool().unwrap(),
                "{grammar} {text}"
            );
            let diagnostics: Vec<_> = analysis.snapshot.syntax_issues().iter().map(|issue| json!({
                "message": issue.message, "utf16_start": issue.range.start, "utf16_end": issue.range.end,
            })).collect();
            assert_eq!(
                json!(diagnostics),
                case["syntax_diagnostics"],
                "{grammar} {text}"
            );
            if let [issue] = analysis.snapshot.syntax_issues()
                && issue.message.contains("'<EOF>'")
            {
                let direct = intersect_text::evaluate_with_limits(
                    package,
                    std::slice::from_ref(&source),
                    EvaluationLimits::workbench(),
                );
                let [diagnostic] = direct.diagnostics.as_slice() else {
                    panic!("{grammar} {text}: {:?}", direct.diagnostics);
                };
                assert_eq!(
                    (
                        text[..diagnostic.start].encode_utf16().count(),
                        text[..diagnostic.end].encode_utf16().count()
                    ),
                    (issue.range.start, issue.range.end),
                    "{grammar} {text}"
                );
            }
            let ordered =
                if let Some(result) = &analysis.valid_model {
                    containment_order(
                        &package.schema,
                        result
                            .model
                            .resources
                            .values()
                            .flat_map(|resource| resource.roots.iter().map(String::as_str)),
                        result.model.elements.iter().map(|object| {
                            (object.id.as_str(), object.class.as_str(), &object.values)
                        }),
                    )
                } else {
                    let recovered = analysis.recovered.as_ref().unwrap();
                    containment_order(
                        &package.schema,
                        recovered
                            .resources
                            .values()
                            .flat_map(|resource| resource.roots.iter().map(String::as_str)),
                        recovered
                            .objects
                            .iter()
                            .map(|object| (object.id(), object.class(), object.values())),
                    )
                };
            let graph = project_generated_graph(&package.schema, ordered.into_iter());
            assert_eq!(json!(graph), case["model"], "{grammar} {text}");
            compared += 1;
        }
    }
    assert_eq!(compared, 32);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn recursive_constructor_argument_choice_matches_java_xtext() {
    let uri = "memory:/ChoiceFamily.xtext";
    let grammar_text = include_str!("../../../fixtures/xtext/prediction/ChoiceFamily.xtext");
    let language = compile_prediction_fixture(uri, grammar_text).unwrap();
    assert_prediction_fixture(
        language.package(),
        include_str!("../../../fixtures/xtext/prediction/ChoiceFamily.observations.json"),
        true,
    );
    let unguarded = grammar_text.replace("=>({Short}", "({Short}");
    let Err(errors) = compile_prediction_fixture(uri, &unguarded) else {
        panic!("Expected the unguarded choice to remain unqualified");
    };
    assert!(
        errors
            .iter()
            .any(|error| error.message == "Grammar prediction budget exceeded")
    );
}
#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn trailing_closure_keyword_commit_matches_java_xtext() {
    let language = compile_prediction_fixture(
        "memory:/TrailingClosure.xtext",
        include_str!("../../../fixtures/xtext/prediction/TrailingClosure.xtext"),
    )
    .unwrap();
    assert_prediction_fixture(
        language.package(),
        include_str!("../../../fixtures/xtext/prediction/TrailingClosure.observations.json"),
        false,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn primary_choice_with_a_guarded_loop_pair_matches_java_xtext() {
    let grammar = include_str!("../../../fixtures/xtext/prediction/PrimaryChoice.xtext");
    let language = compile_prediction_fixture("memory:/PrimaryChoice.xtext", grammar).unwrap();
    assert_prediction_fixture(
        language.package(),
        include_str!("../../../fixtures/xtext/prediction/PrimaryChoice.observations.json"),
        true,
    );

    let unguarded = grammar.replace("=>({EnhancedFor}", "({EnhancedFor}");
    assert!(compile_prediction_fixture("memory:/PrimaryChoice.xtext", &unguarded).is_err());
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn full_operator_probe_with_keyword_fallbacks_matches_java_xtext() {
    let uri = "memory:/OperatorCompletion.xtext";
    let grammar = include_str!("../../../fixtures/xtext/prediction/OperatorCompletion.xtext");
    let language = compile_prediction_fixture(uri, grammar).unwrap();
    assert_prediction_fixture_with_limits(
        language.package(),
        include_str!("../../../fixtures/xtext/prediction/OperatorCompletion.observations.json"),
        false,
        EvaluationLimits::workbench(),
    );
    assert_prediction_fixture(
        language.package(),
        include_str!("../../../fixtures/xtext/prediction/OperatorCompletion.observations.json"),
        false,
    );

    let keywords = grammar.replace("name=ID", "name='item'");
    let language = compile_prediction_fixture(uri, &keywords).unwrap();
    let count = 128;
    let text = format!("{{{}}}", vec!["item"; count].join(" "));
    let result = intersect_text::evaluate_with_limits(
        language.package(),
        &[Source {
            uri: "memory:/keyword-operators.model".into(),
            text,
        }],
        EvaluationLimits::workbench(),
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.model.elements.len(), count + 1);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn nested_catch_and_finally_match_java_xtext() {
    let uri = "memory:/CatchSuffix.xtext";
    let grammar = include_str!("../../../fixtures/xtext/prediction/CatchSuffix.xtext");
    let observations =
        include_str!("../../../fixtures/xtext/prediction/CatchSuffix.observations.json");
    let language = compile_prediction_fixture(uri, grammar).unwrap();
    assert_prediction_fixture(language.package(), observations, false);

    let renamed_grammar = grammar
        .replace("'try'", "'run'")
        .replace("'catch'", "'rescue'")
        .replace("'finally'", "'cleanup'");
    let renamed_observations = observations
        .replace("\"try ", "\"run ")
        .replace(" try ", " run ")
        .replace("(try ", "(run ")
        .replace(" catch ", " rescue ")
        .replace(" catch\"", " rescue\"")
        .replace(" finally ", " cleanup ")
        .replace(" finally\"", " cleanup\"");
    let renamed = compile_prediction_fixture(uri, &renamed_grammar).unwrap();
    assert_prediction_fixture(renamed.package(), &renamed_observations, false);

    let unguarded = grammar.replace("=>'catch'", "'catch'");
    let Err(errors) = compile_prediction_fixture(uri, &unguarded) else {
        panic!("Expected the ambiguous repetition to require its authored predicate");
    };
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("Ambiguous"))
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn repeated_relational_suffix_predicates_match_java_xtext() {
    let language = compile_prediction_fixture(
        "memory:/RelationalSuffix.xtext",
        include_str!("../../../fixtures/xtext/prediction/RelationalSuffix.xtext"),
    )
    .unwrap();
    assert_prediction_fixture(
        language.package(),
        include_str!("../../../fixtures/xtext/prediction/RelationalSuffix.observations.json"),
        false,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn repeated_member_suffix_predicates_match_java_xtext() {
    let language = compile_prediction_fixture(
        "memory:/MemberSuffix.xtext",
        include_str!("../../../fixtures/xtext/prediction/MemberSuffix.xtext"),
    )
    .unwrap();
    assert_prediction_fixture(
        language.package(),
        include_str!("../../../fixtures/xtext/prediction/MemberSuffix.observations.json"),
        false,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn callerless_parser_rule_has_an_end_of_input_continuation() {
    use intersect_text::inference::InferenceRequest;

    let terminals = standard_terminals();
    let mut grammar = DefinitionSource::new(
        "memory:/NamedEntries.xtext",
        SourceKind::Xtext,
        r#"grammar audit.NamedEntries with org.eclipse.xtext.common.Terminals
generate entries "urn:named-entries"
Model: 'import' name=Qualified '.' '*';
Orphan: 'name' value=Qualified;
Qualified: ID ('.' ID)*;"#,
    );
    grammar.dependencies.push(terminals.id.clone());
    let language = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![terminals, grammar],
            namespaces: vec![],
        },
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    // The pinned generated parser leaves the final dot and star for Model.
    for (text, expected) in [
        ("import a.b.*", Some("a.b")),
        ("import a.*", Some("a")),
        ("import a.b.", None),
    ] {
        let result = intersect_text::evaluate(
            language.package(),
            &[Source {
                uri: "memory:/import.entries".into(),
                text: text.into(),
            }],
        );
        if let Some(name) = expected {
            assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
            assert_eq!(result.model.elements[0].values["name"], name);
        } else {
            assert!(!result.diagnostics.is_empty(), "{text}");
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn implicit_return_selects_a_classifier_in_one_of_two_unaliased_imports() {
    use intersect_model::definitions::bundle::NamespaceBinding;
    use intersect_text::inference::InferenceRequest;

    let terms = standard_terminals();
    let first = DefinitionSource::new(
        "memory:/first.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package first version "1";
           metamodel "urn:first" prefix f { class First { attr name: EString [0,1]; } }"#,
    );
    let second = DefinitionSource::new(
        "memory:/second.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package second version "1";
           metamodel "urn:second" prefix s { class Second { attr name: EString [0,1]; } }"#,
    );
    let mut library = DefinitionSource::new(
        "memory:/ImportedRules.xtext",
        SourceKind::Xtext,
        r#"grammar audit.ImportedRules with org.eclipse.xtext.common.Terminals
import "urn:first"
import "urn:second"
First: 'first' name=ID;
Second: 'second' name=ID;"#,
    );
    library.dependencies = vec![terms.id.clone(), first.id.clone(), second.id.clone()];
    let mut grammar = DefinitionSource::new(
        "memory:/ImportedPair.xtext",
        SourceKind::Xtext,
        r#"grammar audit.ImportedPair with audit.ImportedRules
generate pair "urn:pair"
Pair: left=First right=Second;"#,
    );
    grammar.dependencies = vec![library.id.clone(), first.id.clone(), second.id.clone()];
    let language = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            namespaces: vec![
                NamespaceBinding {
                    namespace: "urn:first".into(),
                    source: first.id.clone(),
                },
                NamespaceBinding {
                    namespace: "urn:second".into(),
                    source: second.id.clone(),
                },
            ],
            sources: vec![terms, first, second, library, grammar],
        },
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    let package = language.package();
    let result = intersect_text::evaluate(
        package,
        &[Source {
            uri: "memory:/example.pair".into(),
            text: "first one second two".into(),
        }],
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let [pair, first, second] = result.model.elements.as_slice() else {
        panic!("{:?}", result.model.elements);
    };
    assert_eq!(
        package.schema.declarations[&first.class].namespace,
        "urn:first"
    );
    assert_eq!(
        package.schema.declarations[&second.class].namespace,
        "urn:second"
    );
    assert_eq!(json!(first.values), json!({"name":"one"}));
    assert_eq!(json!(second.values), json!({"name":"two"}));
    assert_eq!(
        json!(pair.values),
        json!({"left":first.id,"right":second.id})
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn full_predicate_after_rule_call_matches_java_xtext() {
    use intersect_text::grammar::{SourceLimits, syntax};
    use intersect_text::inference::InferenceRequest;

    // Generated Xtext 2.38.0 accepts the two complete inputs and reports
    // extraneous input at offset 11 for both of the incomplete inputs.
    let terminals = standard_terminals();
    let mut grammar = DefinitionSource::new(
        "memory:PredicateAfterCall.xtext",
        SourceKind::Xtext,
        r#"grammar audit.PredicateAfterCall with org.eclipse.xtext.common.Terminals
generate model "urn:predicate-after-call"
Model: Start =>('tail' next=ID)? | {Model} 'list' items+=Item+ =>('done' next=ID)?;
Start returns Model: 'start' value=ID;
Item: name=ID;"#,
    );
    grammar.dependencies.push(terminals.id.clone());
    let syntax = syntax::parse(&grammar, SourceLimits::default()).unwrap();
    let syntax::ElementKind::Alternatives(alternatives) = &syntax.rules[0].value.body.value else {
        panic!("expected the two branches");
    };
    let syntax::ElementKind::Sequence(items) = &alternatives[0].value else {
        panic!("expected the call and predicate as separate elements");
    };
    assert!(matches!(items[0].value, syntax::ElementKind::Call { .. }));
    let syntax::ElementKind::Cardinality {
        element,
        operator: '?',
    } = &items[1].value
    else {
        panic!("expected the optional predicate");
    };
    assert!(matches!(
        element.value,
        syntax::ElementKind::Predicate {
            first_token: false,
            ..
        }
    ));

    let language = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![terminals, grammar],
            namespaces: vec![],
        },
    }
    .compile_with_selected_profile(
        SourceLimits::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    let package = language.package();
    for (text, next) in [
        ("start head", serde_json::Value::Null),
        ("start head tail child", json!("child")),
    ] {
        let result = intersect_text::evaluate_with_limits(
            package,
            &[Source {
                uri: "memory:predicate.model".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
        );
        assert!(
            result.diagnostics.is_empty(),
            "{text}: {:?}",
            result.diagnostics
        );
        let [model] = result.model.elements.as_slice() else {
            panic!("{text}: {:?}", result.model.elements);
        };
        assert_eq!(package.schema.declarations[&model.class].name, "Model");
        assert_eq!(
            json!(model.values),
            json!({"items": [], "next": next, "value": "head"})
        );
    }
    for text in ["start head tail", "start head child"] {
        let result = intersect_text::evaluate_with_limits(
            package,
            &[Source {
                uri: "memory:predicate.model".into(),
                text: text.into(),
            }],
            EvaluationLimits::workbench(),
        );
        assert!(!result.diagnostics.is_empty(), "{text}");
        assert_eq!(
            result.diagnostics[0].start, 11,
            "{text}: {:?}",
            result.diagnostics
        );
    }
    let result = intersect_text::evaluate_with_limits(
        package,
        &[Source {
            uri: "memory:list.model".into(),
            text: "list a b done z".into(),
        }],
        EvaluationLimits::workbench(),
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let [root, first, second] = result.model.elements.as_slice() else {
        panic!("{:?}", result.model.elements);
    };
    assert_eq!(
        json!(root.values),
        json!({"items": [first.id, second.id], "next": "z", "value": null})
    );
    assert_eq!(json!(first.values), json!({"name": "a"}));
    assert_eq!(json!(second.values), json!({"name": "b"}));
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_xtext_statemachine_matches_java_admission_and_models() {
    assert_inferred_java_models(
        include_str!("../../../fixtures/compatibility/upstream/xtext/Statemachine.xtext"),
        include_str!(
            "../../../fixtures/compatibility/upstream/xtext/Statemachine.observations.json"
        ),
        "http://www.eclipse.org/xtext/example/fowlerdsl/Statemachine",
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_xtext_arithmetics_matches_java_admission_and_models() {
    check_generated_models(
        include_str!(
            "../../../fixtures/compatibility/upstream/xtext/Arithmetics.observations.json"
        ),
        1,
        45,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/compatibility/upstream/xtext/Arithmetics.resource-links.json"
        ),
        1,
        8,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_protobuf_matches_xtext_resource_links() {
    use intersect_text::{
        grammar::SourceLimits, inference::InferenceRequest, package::CompilationSourcePolicy,
    };

    let source =
        include_str!("../../../fixtures/compatibility/upstream/google-protobuf-dt/Protobuf.xtext");
    let grammar = DefinitionSource::new("memory:Protobuf.xtext", SourceKind::Xtext, source);
    let request = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![grammar],
            namespaces: vec![],
        },
    };
    let policy = CompilationSourcePolicy::default();
    let limits = SourceLimits {
        declarations: policy.xtext_declarations,
        ..Default::default()
    };
    let inferred = request
        .compile_with_selected_profile(limits, Some(Profile::NativeV82), &[], None, None)
        .unwrap();
    let package: Package =
        serde_json::from_slice(&serde_json::to_vec(inferred.package()).unwrap()).unwrap();
    let document =
        DocumentLanguage::prepare(&package, policy, AnalysisLimits::workbench()).unwrap();

    for (observations, count) in [
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/complex-type.resource-links.json"
            ),
            16,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/message-type.resource-links.json"
            ),
            11,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/extension-type.resource-links.json"
            ),
            8,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/option-source.resource-links.json"
            ),
            16,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/literal-link.resource-links.json"
            ),
            12,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/normal-field.resource-links.json"
            ),
            8,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/extension-field.resource-links.json"
            ),
            9,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/message-option-field.resource-links.json"
            ),
            9,
        ),
        (
            include_str!(
                "../../../fixtures/compatibility/upstream/google-protobuf-dt/extension-option-field.resource-links.json"
            ),
            8,
        ),
    ] {
        let [row]: [serde_json::Value; 1] = serde_json::from_str(observations).unwrap();
        assert_eq!(row["source"].as_str(), Some(source));
        let cases = row["resource_sets"].as_array().unwrap();
        assert_eq!(cases.len(), count);
        for case in cases {
            check_resource_links(&document, &row["resource_link_projection"], case);
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn unchanged_smalljava_matches_xtext_admission_and_models() {
    check_generated_models(
        include_str!(
            "../../../fixtures/compatibility/upstream/bettini-smalljava/SmallJava.observations.json"
        ),
        1,
        14,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/compatibility/upstream/bettini-smalljava/SmallJava.resource-links.json"
        ),
        1,
        12,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn catalog_matches_xtext_models_and_reference_targets() {
    const GRAMMAR: &str = include_str!("../../../fixtures/frozen-text-catalog/catalog.xtext");
    for (observations, cases) in [
        (
            include_str!("../../../fixtures/frozen-text-catalog/Catalog.observations.json"),
            12,
        ),
        (
            include_str!("../../../fixtures/frozen-text-catalog/Catalog.feature-links.json"),
            8,
        ),
        (
            include_str!("../../../fixtures/frozen-text-catalog/Catalog.supertype-links.json"),
            4,
        ),
    ] {
        let oracle: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        assert_eq!(oracle[0]["source"], GRAMMAR);
        check_generated_models(observations, 1, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn terminal_reference_spellings_match_java_xtext() {
    let grammar_text =
        include_str!("../../../fixtures/xtext/terminal-references/TerminalReferences.xtext");
    let language = assert_inferred_java_models(
        grammar_text,
        include_str!(
            "../../../fixtures/xtext/terminal-references/TerminalReferences.observations.json"
        ),
        "urn:audit:terminal-references",
    );
    let document = std::sync::Arc::new(
        DocumentLanguage::prepare(
            language.package(),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap(),
    );
    let serializer = CanonicalSerializer::new_shared(
        std::sync::Arc::clone(&document),
        EvaluationLimits::workbench(),
        SerializationLimits::default(),
    );
    for (text, suffix) in [
        (
            r##"item "target"; item "#other"; use "target" and #other"##,
            r#"use "target" and #other"#,
        ),
        (
            r#"item "default"; use "default" fixed default"#,
            r#"use "default" fixed default"#,
        ),
        (
            r#"item "00012"; use "00012" digits 00012"#,
            r#"use "00012" digits 00012"#,
        ),
    ] {
        let source = Source {
            uri: "memory:terminal-reference.model".into(),
            text: text.into(),
        };
        let analysis = document
            .analyze_sources(&[source], None, EvaluationLimits::workbench())
            .unwrap();
        assert!(
            analysis.diagnostics.is_empty(),
            "{:?}",
            analysis.diagnostics
        );
        let canonical = serializer
            .serialize(&analysis.valid_model.unwrap().model)
            .unwrap();
        assert!(canonical.sources[0].text.contains(suffix));
    }

    let terms = standard_terminals();
    let mut invalid = DefinitionSource::new(
        "memory:InvalidTerminalReference.xtext",
        SourceKind::Xtext,
        grammar_text.replace("[Item|Digits]", "[Item|INT]"),
    );
    invalid.dependencies.push(terms.id.clone());
    let errors = intersect_text::inference::InferenceRequest {
        version: 1,
        grammar: invalid.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![terms, invalid],
            namespaces: vec![],
        },
    }
    .validate_grammar(Default::default(), &[], None)
    .unwrap_err();
    assert!(
        errors[0].message.contains("requires an EString"),
        "{errors:?}"
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn imported_model_entry_matches_java_xtext_without_generation() {
    use intersect_model::definitions::bundle::NamespaceBinding;
    use intersect_text::inference::InferenceRequest;

    let namespace = "urn:intersect:xtext:mini-kerml:terminal-spellings:1";
    let model = DefinitionSource::new(
        "memory:imported.ecore",
        SourceKind::Ecore,
        include_str!(
            "../../../fixtures/xtext/full-generated-lexical/inputs/multichar/imported.ecore"
        ),
    );
    let terminals = standard_terminals();
    let mut grammar = DefinitionSource::new(
        "memory:ImportedModel.xtext",
        SourceKind::Xtext,
        include_str!("../../../fixtures/xtext/imported-model/ImportedModel.xtext"),
    );
    grammar.dependencies = vec![model.id.clone(), terminals.id.clone()];
    let sources = DefinitionBundle {
        version: 1,
        sources: vec![model.clone(), terminals, grammar.clone()],
        namespaces: vec![NamespaceBinding {
            source: model.id.clone(),
            namespace: namespace.into(),
        }],
    };
    let migration = intersect_model::migration::migrate_ecore_bundle(
        sources,
        &[(model.id, "memory:imported.rcore".into())].into(),
    )
    .unwrap();
    let bundle = migration.converted.unwrap();
    let request = InferenceRequest {
        version: 1,
        bundle,
        grammar: grammar.id,
    };
    request
        .validate_grammar(Default::default(), &[], None)
        .unwrap();
    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        language.definitions().entry_source.uri,
        "memory:imported.rcore"
    );
    assert_eq!(language.definitions().namespace, namespace);
    assert!(language.definitions().generated_sources.is_empty());
    let replayed = language.recompile(Default::default()).unwrap();
    assert_eq!(language.package().schema, replayed.package().schema);
    let observations =
        include_str!("../../../fixtures/xtext/imported-model/ImportedModel.observations.json");
    assert_java_model_observations(replayed.package(), observations, namespace);

    let mut request = request;
    let independent = DefinitionSource::new(
        "memory:independent.rcore",
        SourceKind::Rcore,
        r#"rcore 1; package independent version "1";
           metamodel "urn:independent" prefix independent {
               class Model { attr name: String [0,1]; }
           }"#,
    );
    let original = request
        .bundle
        .sources
        .iter_mut()
        .find(|source| source.id == request.grammar)
        .unwrap();
    let text = original.text.replacen(
        "import ",
        "import \"urn:independent\" as independent\nimport ",
        1,
    ) + "\nOther returns independent::Model: 'other' name=ID;";
    let mut variant = DefinitionSource::new(&original.id.uri, SourceKind::Xtext, text);
    variant.dependencies = original.dependencies.clone();
    variant.dependencies.push(independent.id.clone());
    request.grammar = variant.id.clone();
    *original = variant;
    request
        .bundle
        .sources
        .iter_mut()
        .find(|source| source.id == language.definitions().entry_source)
        .unwrap()
        .dependencies
        .push(independent.id.clone());
    request.bundle.sources.push(independent.clone());
    request.bundle.namespaces.push(NamespaceBinding {
        source: independent.id.clone(),
        namespace: "urn:independent".into(),
    });
    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            None,
        )
        .unwrap();
    assert_eq!(
        language.definitions().entry_source.uri,
        "memory:imported.rcore"
    );
    assert!(
        language
            .package()
            .schema
            .class_key(&independent.id, "urn:independent", "Model")
            .is_ok()
    );
    assert_java_model_observations(language.package(), observations, namespace);
}

fn assert_inferred_java_models(
    grammar_text: &str,
    oracle: &str,
    namespace: &str,
) -> intersect_text::inference::InferredLanguage {
    use intersect_text::inference::InferenceRequest;

    let terminals = standard_terminals();
    let mut grammar =
        DefinitionSource::new("memory:Conformance.xtext", SourceKind::Xtext, grammar_text);
    grammar.dependencies.push(terminals.id.clone());
    let language = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![terminals, grammar],
            namespaces: vec![],
        },
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    assert_java_model_observations(language.package(), oracle, namespace);
    language
}

fn assert_java_model_observations(
    package: &intersect_text::package::Package,
    oracle: &str,
    namespace: &str,
) {
    use serde_json::Value;

    let observations: Value = serde_json::from_str(oracle).unwrap();
    for case in observations["cases"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let result = intersect_text::evaluate(
            package,
            &[Source {
                uri: "memory:sample.model".into(),
                text: text.into(),
            }],
        );
        assert_eq!(
            result.diagnostics.is_empty(),
            case["accepted"].as_bool().unwrap(),
            "{text}: {:?}",
            result.diagnostics
        );
        let expected_diagnostics = case["diagnostics"].as_array().unwrap();
        assert_eq!(
            result.diagnostics.len(),
            expected_diagnostics.len(),
            "{text}"
        );
        for (actual, expected) in result.diagnostics.iter().zip(expected_diagnostics) {
            assert_eq!(
                (actual.start as u64, actual.end as u64),
                (
                    expected["start"].as_u64().unwrap(),
                    expected["end"].as_u64().unwrap()
                ),
                "{text}: {actual:?}"
            );
            assert_eq!(
                actual.message.starts_with("Unresolved reference"),
                expected["kind"] == "link",
                "{text}: {actual:?}"
            );
        }
        // The strict evaluator returns a graph for syntax-valid input,
        // including unresolved links, which the Java oracle emits as proxies.
        if expected_diagnostics
            .iter()
            .any(|row| row["kind"] == "syntax")
        {
            continue;
        }
        let elements = &result.model.elements;
        let reference = |value: &Value| {
            let id = value.as_str().unwrap();
            if id.starts_with('?') {
                Value::Null
            } else {
                json!(
                    elements
                        .iter()
                        .position(|element| element.id == id)
                        .unwrap()
                )
            }
        };
        let model: Vec<_> = elements
            .iter()
            .map(|element| {
                let declaration = &package.schema.declarations[&element.class];
                assert_eq!(declaration.namespace, namespace);
                let values: serde_json::Map<String, Value> = element
                    .values
                    .iter()
                    .map(|(name, value)| {
                        let feature = package
                            .schema
                            .effective_feature(&element.class, name)
                            .unwrap()
                            .feature;
                        let value = if !feature.reference || value.is_null() {
                            value.clone()
                        } else if let Some(items) = value.as_array() {
                            Value::Array(items.iter().map(reference).collect())
                        } else {
                            reference(value)
                        };
                        (name.clone(), value)
                    })
                    .collect();
                json!([declaration.name, values])
            })
            .collect();
        assert_eq!(json!(model), case["model"], "{text}");
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_datatype_fragments_match_generated_xtext_models() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/erased-datatype-specialization-observations.json"
        ),
        18,
        19,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-fragments/observations.json"),
        5,
        18,
        false,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_implicit_fragments_match_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-fragments/implicit-observations.json"),
        6,
        13,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-fragments/current-object-observations.json"),
        8,
        18,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_abstract_construction_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/abstract-construction-observations.json"
        ),
        8,
        16,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_wildcard_fragments_match_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-fragments/wildcard-observations.json"),
        4,
        7,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_predicated_datatype_repeat_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-fragments/shared-delimiter-observations.json"
        ),
        1,
        67,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_datatype_rules_match_generated_xtext_models() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/named-prefix-scalar-model-observations.json"
        ),
        36,
        60,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/named-distinct-scalar-model-observations.json"
        ),
        6,
        6,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/named-long-scalar-model-observations.json"
        ),
        8,
        8,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/named-scalar-cutoff-model-observations.json"
        ),
        4,
        4,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/named-guarded-scalar-model-observations.json"
        ),
        1,
        1,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/raw-entry-units-model-observations.json"
        ),
        1,
        3,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/scalar-entry-recovery-model-observations.json"
        ),
        1,
        7,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/observations.json"),
        9,
        28,
        false,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/composed-scalar-observations.json"),
        7,
        45,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/recursive-observations.json"),
        108,
        642,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/scoped-recursive-predicate-observations.json"
        ),
        4,
        36,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/mixed-recursive-predicate-observations.json"
        ),
        4,
        35,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/competing-recursive-predicate-scopes.json"
        ),
        1,
        8,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/prefixed-scoped-predicate-observations.json"
        ),
        4,
        32,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/later-scoped-predicate-observations.json"
        ),
        4,
        46,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/scoped-nullable-overlap-observations.json"
        ),
        7,
        62,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/scoped-nested-guard-observations.json"
        ),
        6,
        61,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/scoped-suffix-guard-observations.json"
        ),
        14,
        126,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/scoped-nullable-suffix-guard-observations.json"
        ),
        10,
        106,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/scoped-outer-quantifier-observations.json"
        ),
        11,
        109,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/recursive-refusal.json"),
        63,
        0,
        false,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/recursive-predicate-observations.json"
        ),
        16,
        64,
        true,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_empty_formal_declarations_match_xtext() {
    const OBSERVATIONS: &str = include_str!(
        "../../../fixtures/xtext/inference-parameters/empty-formal-declarations-observations.json"
    );
    check_generated_models(OBSERVATIONS, 4, 20, true);

    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/inference-parameters/qualified-empty-formals-observations.json"
        ),
        2,
        24,
        true,
    );

    let observations: Vec<serde_json::Value> = serde_json::from_str(OBSERVATIONS).unwrap();
    let mut grammar = DefinitionSource::new(
        "memory:EmptyMixedFormals.xtext",
        SourceKind::Xtext,
        observations[3]["source"].as_str().unwrap(),
    );
    let parent = DefinitionSource::new(
        "classpath:/org/eclipse/xtext/common/Terminals.xtext",
        SourceKind::Xtext,
        include_str!(
            "../../../fixtures/definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext"
        ),
    );
    grammar.dependencies.push(parent.id.clone());
    let language = intersect_text::inference::InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![parent, grammar],
            namespaces: vec![],
        },
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    let grammar = language.package().grammar.as_ref().unwrap();
    assert!(!grammar.parameterized_rules.contains("Item"));
    assert!(grammar.parameterized_rules.contains("Toggle"));
    let entries =
        intersect_text::entry::EntryLanguage::prepare(language.package(), Default::default())
            .unwrap();
    let result = entries
        .evaluate(
            "Item",
            &[Source {
                uri: "memory:item.model".into(),
                text: "item named".into(),
            }],
            EvaluationLimits::workbench(),
        )
        .unwrap();
    assert!(
        result.evaluation.diagnostics.is_empty(),
        "{:?}",
        result.evaluation.diagnostics
    );
    assert_eq!(result.evaluation.model.elements[0].values["name"], "named");
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_parameter_specializations_keep_the_authored_converters() {
    const OBSERVATIONS: &str = include_str!(
        "../../../fixtures/xtext/datatype-rules/parameterized-converter-observations.json"
    );
    check_generated_models(OBSERVATIONS, 2, 6, true);

    let observations: Vec<serde_json::Value> = serde_json::from_str(OBSERVATIONS).unwrap();
    let grammar = observations[0]["source"]
        .as_str()
        .unwrap()
        .replace(
            r#"import "urn:intersect:xtext:mini-kerml:terminal-spellings:1" as k"#,
            r#"generate k "urn:intersect:xtext:mini-kerml:terminal-spellings:1""#,
        )
        .replace("Model returns k::Model:", "Model:");
    let grammar = DefinitionSource::new(
        "memory:ParameterizedConverters.xtext",
        SourceKind::Xtext,
        grammar,
    );
    let inferred = intersect_text::inference::InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![grammar],
            namespaces: vec![],
        },
    }
    .compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        None,
        None,
    )
    .unwrap();
    let mut legacy = serde_json::to_value(inferred.package()).unwrap();
    let removed = legacy["grammar"]["rules"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .filter_map(|rule| {
            rule.as_object_mut()
                .unwrap()
                .remove("specialized_converter")
        })
        .count();
    assert_eq!(removed, 2);
    let legacy = serde_json::from_value(legacy).unwrap();
    let language =
        DocumentLanguage::prepare(&legacy, Default::default(), AnalysisLimits::workbench())
            .unwrap();
    for case in observations[0]["cases"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let sources = [Source {
            uri: "memory:parameterized.model".into(),
            text: text.into(),
        }];
        let evaluated = intersect_text::evaluate_with_limits(
            inferred.package(),
            &sources,
            EvaluationLimits::workbench(),
        );
        assert!(
            evaluated.diagnostics.is_empty(),
            "{text}: {:?}",
            evaluated.diagnostics
        );
        let replayed = language
            .analyze_sources(&sources, None, EvaluationLimits::workbench())
            .unwrap();
        assert!(
            replayed.diagnostics.is_empty(),
            "{text}: {:?}",
            replayed.diagnostics
        );
        for model in [evaluated.model, replayed.valid_model.unwrap().model] {
            assert_eq!(
                model.elements[0].values["name"], case["model"][0]["values"]["name"],
                "{text}"
            );
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_common_terminal_names_follow_the_declared_parser_rules() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/terminal-fragment-declaration-observations.json"
        ),
        6,
        3,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/guarded-terminal-fragment-observations.json"
        ),
        10,
        4,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/guarded-terminal-observations.json"
        ),
        8,
        35,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/unselected-guard-context-observations.json"
        ),
        3,
        12,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/active-keyword-observations.json"
        ),
        7,
        28,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/argument-binding-observations.json"
        ),
        12,
        27,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/implicit-return-name-observations.json"
        ),
        9,
        28,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/escaped-rule-binding-observations.json"
        ),
        32,
        39,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/escaped-inferred-rule-observations.json"
        ),
        2,
        2,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/local-rule-names/observations.json"),
        7,
        25,
        false,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_rule_naming_warnings_match_generated_xtext() {
    let observations = include_str!(
        "../../../fixtures/xtext/inferred-feature-types/rule-naming-observations.json"
    );
    check_generated_models(observations, 8, 11, true);
    let mut inherited: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
    inherited.retain(|grammar| grammar.get("parents").is_some());
    for grammar in &mut inherited {
        grammar["inference"] = true.into();
    }
    check_generated_models(&json!(inherited).to_string(), 1, 1, true);
    let mut generated: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/grammar-admission/metamodel-naming-observations.json"
    ))
    .unwrap();
    for grammar in &mut generated {
        let grammar = grammar.as_object_mut().unwrap();
        if grammar.remove("generator_failure").is_some() {
            let cases = grammar.remove("intersect_cases").unwrap();
            grammar.insert("cases".into(), cases);
        }
    }
    check_generated_models(&json!(generated).to_string(), 7, 7, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_local_enum_names_match_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/local-rule-names/enum-observations.json"),
        5,
        15,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/enum-rules/conversion-recovery-observations.json"),
        1,
        13,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/enum-rules/conversion-utf16-observations.json"),
        1,
        8,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_grammar_identities_are_independent_of_java_generation() {
    let mut observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/grammar-admission/grammar-identity-observations.json"
    ))
    .unwrap();
    let advisories: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/grammar-admission/namespace-advisory-observations.json"
    ))
    .unwrap();
    observations.extend(advisories);
    let cases = observations
        .iter()
        .find(|grammar| grammar["grammar"] == "escaped.Valid.xtext")
        .unwrap()["cases"]
        .clone();
    // These grammars pass Xtext's language validation. Their parser bodies
    // match the control, whose generated Java can be compiled and executed.
    for grammar in &mut observations {
        let grammar = grammar.as_object_mut().unwrap();
        if grammar.remove("generator_failure").is_some()
            || grammar.remove("javac_failure").is_some()
        {
            grammar.insert("cases".into(), cases.clone());
        }
    }
    check_generated_models(&json!(observations).to_string(), 13, 9, true);
    let naming_errors = include_str!(
        "../../../fixtures/xtext/grammar-admission/grammar-name-validation-observations.json"
    );
    check_generated_models(naming_errors, 6, 0, true);
    let mut naming_errors: Vec<serde_json::Value> = serde_json::from_str(naming_errors).unwrap();
    for grammar in &mut naming_errors {
        grammar["inference"] = true.into();
    }
    check_generated_models(&json!(naming_errors).to_string(), 6, 0, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_annotation_admission_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/local-rule-names/annotation-admission-observations.json"
        ),
        9,
        5,
        true,
    );
    let observations = include_str!(
        "../../../fixtures/xtext/local-rule-names/override-annotation-observations.json"
    );
    let final_override_phases = include_str!(
        "../../../fixtures/xtext/local-rule-names/final-override-phase-observations.json"
    );
    for (observations, grammars, cases) in [(observations, 12, 11), (final_override_phases, 9, 0)] {
        check_generated_models(observations, grammars, cases, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            cases,
            true,
        );
    }
    let unmarked_returns = include_str!(
        "../../../fixtures/xtext/grammar-admission/unmarked-return-recovery-observations.json"
    );
    let unmarked_return_tails = include_str!(
        "../../../fixtures/xtext/grammar-admission/unmarked-return-tail-observations.json"
    );
    let unmarked_return_edges = include_str!(
        "../../../fixtures/xtext/grammar-admission/unmarked-return-edge-observations.json"
    );
    let unmarked_continuations = include_str!(
        "../../../fixtures/xtext/grammar-admission/unmarked-boundary-continuation-observations.json"
    );
    let unmarked_boundaries = include_str!(
        "../../../fixtures/xtext/grammar-admission/unmarked-rule-boundary-observations.json"
    );
    let mixed = include_str!(
        "../../../fixtures/xtext/grammar-admission/mixed-annotation-linking-observations.json"
    );
    let inherited = include_str!(
        "../../../fixtures/xtext/grammar-admission/inherited-admission-linking-observations.json"
    );
    let dependencies = include_str!(
        "../../../fixtures/xtext/grammar-admission/dependency-admission-linking-observations.json"
    );
    let recovery = include_str!(
        "../../../fixtures/xtext/grammar-admission/dependency-recovery-gap-observations.json"
    );
    let inherited_returns = include_str!(
        "../../../fixtures/xtext/grammar-admission/inherited-return-recovery-observations.json"
    );
    let boundaries = include_str!(
        "../../../fixtures/xtext/grammar-admission/rule-boundary-and-datatype-admission-observations.json"
    );
    let boundary_recovery = include_str!(
        "../../../fixtures/xtext/grammar-admission/rule-boundary-recovery-observations.json"
    );
    let standalone_boundaries = include_str!(
        "../../../fixtures/xtext/grammar-admission/standalone-rule-boundary-observations.json"
    );
    let rule_arguments = include_str!(
        "../../../fixtures/xtext/grammar-admission/malformed-rule-argument-observations.json"
    );
    let argument_validation = include_str!(
        "../../../fixtures/xtext/grammar-admission/rule-argument-validation-observations.json"
    );
    let unresolved_argument_targets = include_str!(
        "../../../fixtures/xtext/grammar-admission/unresolved-argument-target-observations.json"
    );
    for (observations, grammars, models) in [
        (unmarked_returns, 7, 0),
        (unmarked_return_tails, 11, 0),
        (unmarked_return_edges, 10, 0),
        (unmarked_continuations, 4, 2),
        (unmarked_boundaries, 2, 0),
        (mixed, 4, 0),
        (inherited, 4, 0),
        (dependencies, 4, 0),
        (recovery, 4, 0),
        (inherited_returns, 9, 3),
        (boundaries, 3, 1),
        (boundary_recovery, 19, 0),
        (standalone_boundaries, 3, 0),
        (rule_arguments, 9, 0),
        (argument_validation, 7, 0),
        (unresolved_argument_targets, 6, 0),
    ] {
        check_generated_models(observations, grammars, models, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            models,
            true,
        );
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_rule_annotations_match_generated_xtext_models() {
    let deprecation = include_str!(
        "../../../fixtures/xtext/local-rule-names/deprecation-chain-observations.json"
    );
    check_generated_models(deprecation, 7, 25, true);
    let mut inferred: Vec<serde_json::Value> = serde_json::from_str(deprecation).unwrap();
    for grammar in &mut inferred {
        grammar["inference"] = true.into();
    }
    check_generated_models(&serde_json::to_string(&inferred).unwrap(), 7, 25, true);
    check_generated_models(
        include_str!("../../../fixtures/xtext/local-rule-names/annotation-observations.json"),
        14,
        26,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/enum-rules/annotation-overrides-observations.json"),
        3,
        15,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/enum-rules/rule-name-case-observations.json"),
        5,
        3,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grammar-admission/duplicate-rule-names-observations.json"
        ),
        5,
        1,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/enum-rules/syntax-identifier-observations.json"),
        5,
        4,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_sequences_match_xtext_models() {
    use intersect_model::definitions::ecore::ParseLimits;
    use intersect_text::inference::InferenceRequest;
    use serde_json::Value;

    let cases: Value = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/guard-sequences/cases.json"
    ))
    .unwrap();
    let observed: Value = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/guard-sequences/observations.json"
    ))
    .unwrap();
    let mut count = 0;
    for kind in ["ordinary", "inferred"] {
        let generation = observed[kind]["generation"].as_array().unwrap();
        let runs = observed[kind]["runs"].as_array().unwrap();
        for case in cases[kind].as_array().unwrap() {
            let id = case["id"].as_str().unwrap();
            let outcome = generation.iter().find(|row| row["id"] == id).unwrap();
            if outcome["stage"] != "compiled" {
                continue;
            }
            let [authored] = case["sources"].as_array().unwrap().as_slice() else {
                panic!("Expected one grammar source for {id}");
            };
            let uri = authored["uri"].as_str().unwrap_or(id);
            let mut source =
                DefinitionSource::new(uri, SourceKind::Xtext, authored["source"].as_str().unwrap());
            let package = if kind == "ordinary" {
                let model = &case["metamodels"][0];
                let ecore = DefinitionSource::new(
                    "memory:guard-model.ecore",
                    SourceKind::Ecore,
                    model["source"].as_str().unwrap(),
                );
                source.dependencies.push(ecore.id.clone());
                let original = BundleCompilation {
                    bundle: DefinitionBundle {
                        version: 1,
                        sources: vec![ecore.clone(), source.clone()],
                        namespaces: vec![],
                    },
                    namespace: model["namespace"].as_str().unwrap().into(),
                    ecore: ecore.id.clone(),
                    xtext: Some(source.id),
                    rcore_behavior: ecore.id.clone(),
                    materialized_types: vec![],
                };
                let migrated = intersect_model::migration::migrate_ecore_bundle_with_limits(
                    original.bundle.clone(),
                    &[(ecore.id, "memory:guard-model.rcore".into())].into(),
                    ParseLimits::default(),
                )
                .unwrap();
                ordinary::compile(
                    intersect_text::migration::remap_compilation(&migrated, &original).unwrap(),
                    Profile::NativeV82,
                )
            } else {
                InferenceRequest {
                    version: 1,
                    grammar: source.id.clone(),
                    bundle: DefinitionBundle {
                        version: 1,
                        sources: vec![source],
                        namespaces: vec![],
                    },
                }
                .compile_with_selected_profile(
                    Default::default(),
                    Some(Profile::NativeV82),
                    &[],
                    None,
                    None,
                )
                .map(intersect_text::inference::InferredLanguage::into_package)
            }
            .unwrap_or_else(|errors| panic!("{id}: {errors:?}"));
            let language = DocumentLanguage::prepare(
                &package,
                Default::default(),
                AnalysisLimits::workbench(),
            )
            .unwrap();
            if id == "mandatory_false" {
                // The node oracle includes trailing trivia in the EOF
                // attachment. Errors on an actual token keep its range.
                for (text, range) in [
                    ("pre", (0, 3)),
                    ("pre ", (3, 4)),
                    ("\tpre\r\n", (4, 6)),
                    ("  ", (0, 2)),
                    ("pre post tail ", (9, 13)),
                    ("", (0, 0)),
                ] {
                    let input = [Source {
                        uri: "memory:guard.model".into(),
                        text: text.into(),
                    }];
                    let analysis = language
                        .analyze_sources(&input, None, EvaluationLimits::workbench())
                        .unwrap();
                    let [issue] = analysis.snapshots[0].syntax_issues() else {
                        panic!("{text:?}: {:?}", analysis.diagnostics);
                    };
                    assert_eq!((issue.range.start, issue.range.end), range, "{text:?}");
                }
            }
            for run in runs.iter().filter(|row| row["case"] == id) {
                count += 1;
                let input = [Source {
                    uri: "memory:guard.model".into(),
                    text: run["text"].as_str().unwrap().into(),
                }];
                let limits = EvaluationLimits::workbench();
                let analysis = language.analyze_sources(&input, None, limits).unwrap();
                let accepted = run["accepted"].as_bool().unwrap();
                assert_eq!(
                    analysis.valid_model.is_some(),
                    accepted,
                    "{id} {run}: {:?}",
                    analysis.diagnostics
                );
                let evaluation = intersect_text::evaluate_with_limits(&package, &input, limits);
                assert_eq!(
                    evaluation.diagnostics.is_empty(),
                    accepted,
                    "{id} {run}: {:?}",
                    evaluation.diagnostics
                );
                if accepted {
                    let graph = project_generated_graph(
                        &package.schema,
                        evaluation
                            .model
                            .elements
                            .iter()
                            .map(|e| (e.id.as_str(), e.class.as_str(), &e.values)),
                    );
                    assert_eq!(json!(graph), run["model"], "{id} {run}");
                } else {
                    let graph = project_generated_graph(
                        &package.schema,
                        analysis
                            .recovered
                            .iter()
                            .flat_map(|graph| &graph.objects)
                            .map(|object| (object.id(), object.class(), object.values())),
                    );
                    assert_eq!(json!(graph), run["model"], "{id} {run}");
                    let expected: Vec<_> = run["errors"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|error| {
                            let line = error["line"].as_u64().unwrap() as usize;
                            let column = error["column"].as_u64().unwrap() as usize;
                            input[0]
                                .text
                                .split_inclusive('\n')
                                .take(line - 1)
                                .map(|line| line.encode_utf16().count())
                                .sum::<usize>()
                                + column
                                - 1
                        })
                        .collect();
                    let actual: Vec<_> = analysis.snapshots[0]
                        .syntax_issues()
                        .iter()
                        .map(|issue| issue.range.start)
                        .collect();
                    assert_eq!(actual, expected, "{id} {run}");
                }
            }
        }
    }
    assert_eq!(count, 135);
    let parameter_scope = include_str!(
        "../../../fixtures/xtext/inference-parameters/parameter-scope-observations.json"
    );
    let rows: Vec<serde_json::Value> = serde_json::from_str(parameter_scope).unwrap();
    assert_eq!(
        rows[0]["source"],
        include_str!("../../../fixtures/xtext/inference-parameters/ParameterScope.xtext")
    );
    check_generated_models(parameter_scope, 1, 6, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_rejects_multiple_grammar_parents_at_the_second_name() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grammar-admission/multiple-parents-observations.json"
        ),
        4,
        0,
        false,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_resource_index_matches_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/observations.json"),
        2,
        10,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_resource_links_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/link-observations.json"),
        3,
        34,
        true,
    );
    check_cross_resource_reference_lists(false);
}

pub(crate) fn check_cross_resource_reference_lists(include_unique: bool) {
    let mut observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/resource-index/reference-list-links-observations.json"
    ))
    .unwrap();
    if !include_unique {
        observations.retain(|grammar| grammar["metamodel"] == "resource-list-nonunique.ecore");
    }
    let (grammars, resource_sets) = if include_unique { (2, 12) } else { (1, 6) };
    check_generated_models(
        &serde_json::to_string(&observations).unwrap(),
        grammars,
        resource_sets,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_reference_scope_edges_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/scope-edge-observations.json"),
        2,
        7,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/reference-type-precedence-observations.json"
        ),
        1,
        16,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nominal_text_names_match_generated_xtext() {
    for (observations, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/resource-index/nominal-name-index-observations.json"
            ),
            2,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/resource-index/nominal-name-links-observations.json"
            ),
            4,
        ),
    ] {
        check_generated_models(observations, 1, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_generated_enum_return_order_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/generated-enum-return-order-observations.json"
        ),
        18,
        17,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/enum-only-import-observations.json"),
        5,
        15,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/scalar-resource-entry-observations.json"
        ),
        5,
        0,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/generated-enum-library-observations.json"
        ),
        3,
        12,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/transitive-datatype-library-observations.json"
        ),
        6,
        17,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/enum-keyword-spellings-observations.json"
        ),
        11,
        31,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/inherited-enum-keyword-observations.json"
        ),
        8,
        15,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/enum-override-kind-observations.json"),
        6,
        12,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/qualified-enum-kind-observations.json"
        ),
        7,
        28,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/enum-wrapper-admission-observations.json"
        ),
        12,
        3,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/object-enum-call-observations.json"),
        12,
        29,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/terminal-call-kind-observations.json"),
        9,
        5,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/parser-fragment-assignment-observations.json"
        ),
        13,
        19,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_local_metamodel_scope_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grammar-admission/package-less-library-observations.json"
        ),
        5,
        15,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grammar-admission/inherited-ecore-scope-observations.json"
        ),
        26,
        16,
        true,
    );
    let alias_failures = include_str!(
        "../../../fixtures/xtext/grammar-admission/mixed-metamodel-alias-linking-observations.json"
    );
    check_generated_models(alias_failures, 8, 0, true);
    let mut inferred: Vec<serde_json::Value> = serde_json::from_str(alias_failures).unwrap();
    for grammar in &mut inferred {
        grammar["inference"] = true.into();
    }
    check_generated_models(&serde_json::to_string(&inferred).unwrap(), 8, 0, true);
    let feature_recovery = include_str!(
        "../../../fixtures/xtext/grammar-admission/metamodel-alias-recovery-feature-observations.json"
    );
    check_generated_models(feature_recovery, 9, 0, true);
    let mut inferred: Vec<serde_json::Value> = serde_json::from_str(feature_recovery).unwrap();
    for grammar in &mut inferred {
        grammar["inference"] = true.into();
    }
    check_generated_models(&serde_json::to_string(&inferred).unwrap(), 9, 0, true);
    let containment_recovery = include_str!(
        "../../../fixtures/xtext/grammar-admission/recovered-containment-admission-observations.json"
    );
    check_generated_models(containment_recovery, 4, 0, true);
    let mut inferred: Vec<serde_json::Value> = serde_json::from_str(containment_recovery).unwrap();
    for grammar in &mut inferred {
        grammar["inference"] = true.into();
    }
    check_generated_models(&serde_json::to_string(&inferred).unwrap(), 4, 0, true);
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/local-metamodel-type-observations.json"
        ),
        31,
        37,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nominal_reference_spellings_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/nominal-reference-observations.json"),
        6,
        4,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/fragment-reference-link-observations.json"
        ),
        7,
        38,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/fragment-reference-recovery-observations.json"
        ),
        4,
        12,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/fragment-spelling-parameter-observations.json"
        ),
        10,
        20,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_capture_matches_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/guarded-capture-observations.json"),
        14,
        13,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_authored_delegation_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/authored-delegation-observations.json"
        ),
        14,
        12,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_enum_and_action_admission_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/parser-operator-boundary-observations.json"
        ),
        17,
        16,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/enum-presence-recovery-observations.json"
        ),
        4,
        44,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/enum-value-recovery-observations.json"
        ),
        2,
        22,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/enum-admission-observations.json"),
        4,
        3,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/nullable-enum-observations.json"),
        3,
        33,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/action-admission-observations.json"),
        11,
        7,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grammar-admission/current-replacement-observations.json"
        ),
        4,
        0,
        true,
    );
    let type_changes =
        include_str!("../../../fixtures/xtext/grammar-admission/type-change-observations.json");
    let multiple_rules = include_str!(
        "../../../fixtures/xtext/grammar-admission/multiple-rule-diagnostics-observations.json"
    );
    let unordered_usage =
        include_str!("../../../fixtures/xtext/unordered/member-usage-observations.json");
    let predicate_actions = include_str!(
        "../../../fixtures/xtext/grammar-admission/predicate-action-observations.json"
    );
    let repeated_predicates = include_str!(
        "../../../fixtures/xtext/grammar-admission/repeated-predicate-observations.json"
    );
    let incomplete_assignments = include_str!(
        "../../../fixtures/xtext/grammar-admission/incomplete-assignment-observations.json"
    );
    let split_operator_boundaries = include_str!(
        "../../../fixtures/xtext/grammar-admission/split-operator-boundary-observations.json"
    );
    let opening_operators = include_str!(
        "../../../fixtures/xtext/grammar-admission/opening-operator-observations.json"
    );
    let recovered_current = include_str!(
        "../../../fixtures/xtext/grammar-admission/recovered-current-observations.json"
    );
    let first_rule_fragments = include_str!(
        "../../../fixtures/xtext/grammar-admission/first-rule-fragment-span-observations.json"
    );
    let inherited_first_rules = include_str!(
        "../../../fixtures/xtext/grammar-admission/inherited-first-rule-observations.json"
    );
    let unresolved_first_rules = include_str!(
        "../../../fixtures/xtext/grammar-admission/unresolved-return-first-rule-observations.json"
    );
    let first_rule_body_linking = include_str!(
        "../../../fixtures/xtext/grammar-admission/first-rule-body-linking-observations.json"
    );
    let first_rule_return_recovery = include_str!(
        "../../../fixtures/xtext/grammar-admission/first-rule-return-recovery-observations.json"
    );
    let return_clause_body_recovery = include_str!(
        "../../../fixtures/xtext/grammar-admission/return-clause-body-recovery-observations.json"
    );
    let return_clause_inference_recovery = include_str!(
        "../../../fixtures/xtext/grammar-admission/return-clause-inference-recovery-observations.json"
    );
    let duplicate_metamodel_imports = include_str!(
        "../../../fixtures/xtext/grammar-admission/duplicate-metamodel-import-observations.json"
    );
    let generated_package_collisions = include_str!(
        "../../../fixtures/xtext/grammar-admission/duplicate-generated-metamodel-observations.json"
    );
    let empty_generated_packages = include_str!(
        "../../../fixtures/xtext/grammar-admission/empty-generated-metamodel-observations.json"
    );
    for (observations, grammars, cases) in [
        (type_changes, 9, 7),
        (multiple_rules, 4, 3),
        (unordered_usage, 8, 10),
        (predicate_actions, 8, 0),
        (repeated_predicates, 12, 0),
        (incomplete_assignments, 10, 0),
        (split_operator_boundaries, 15, 0),
        (opening_operators, 17, 0),
        (recovered_current, 25, 0),
        (first_rule_fragments, 11, 8),
        (inherited_first_rules, 6, 0),
        (unresolved_first_rules, 6, 0),
        (first_rule_body_linking, 3, 0),
        (first_rule_return_recovery, 22, 0),
        (return_clause_body_recovery, 22, 0),
        (return_clause_inference_recovery, 24, 0),
        (duplicate_metamodel_imports, 21, 0),
        (generated_package_collisions, 31, 0),
        (empty_generated_packages, 13, 0),
    ] {
        check_generated_models_with_unbounded(observations, grammars, cases, true, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models_with_unbounded(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            cases,
            true,
            true,
        );
    }
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/grammar-admission/populated-generated-metamodel-observations.json"
        ),
        2,
        4,
        true,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/empty-current-observations.json"),
        5,
        5,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/rootless-capture-observations.json"),
        4,
        25,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/rootless-assignment-observations.json"
        ),
        4,
        45,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_default_parser_matches_lookahead_controls() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/parser-lookahead/default-observations.json"),
        7,
        34,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_recursive_parser_lookahead_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-one-backtrack-observations.json"
        ),
        10,
        76,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-two-backtrack-observations.json"
        ),
        10,
        76,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_scoped_recursive_choice_matches_xtext() {
    let original = include_str!(
        "../../../fixtures/xtext/parser-lookahead/scoped-recursive-arm-gap-observations.json"
    );
    let repeated = include_str!(
        "../../../fixtures/xtext/parser-lookahead/scoped-recursive-repeated-branch-observations.json"
    );
    let continuations = include_str!(
        "../../../fixtures/xtext/parser-lookahead/scoped-recursive-continuation-observations.json"
    );
    let case_insensitive = include_str!(
        "../../../fixtures/xtext/parser-lookahead/case-insensitive-recursive-continuation-observations.json"
    );
    let scoped_options = include_str!(
        "../../../fixtures/xtext/parser-lookahead/scoped-recursive-option-observations.json"
    );
    let generation_refusals = include_str!(
        "../../../fixtures/xtext/parser-lookahead/scoped-recursive-option-generation-observations.json"
    );
    let factored_options = include_str!(
        "../../../fixtures/xtext/parser-lookahead/factored-recursive-option-observations.json"
    );
    let scoped_comment_recovery = include_str!(
        "../../../fixtures/xtext/parser-lookahead/scoped-comment-recovery-observations.json"
    );
    for (observations, grammars, cases) in [
        (original, 4, 80),
        (repeated, 4, 128),
        (continuations, 11, 153),
        (case_insensitive, 9, 117),
        (scoped_options, 3, 45),
        (generation_refusals, 3, 0),
        (factored_options, 3, 63),
        (scoped_comment_recovery, 4, 108),
    ] {
        check_generated_models_with_unbounded(observations, grammars, cases, true, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models_with_unbounded(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            cases,
            true,
            true,
        );
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nullable_caller_lookahead_matches_xtext() {
    let nullable_returns = include_str!(
        "../../../fixtures/xtext/parser-lookahead/nullable-call-return-observations.json"
    );
    let configured_nullable_returns = include_str!(
        "../../../fixtures/xtext/parser-lookahead/configured-nullable-call-return-observations.json"
    );
    let three_arm_nullable_returns = include_str!(
        "../../../fixtures/xtext/parser-lookahead/three-arm-nullable-call-return-observations.json"
    );
    let multiple_returning_calls = include_str!(
        "../../../fixtures/xtext/parser-lookahead/multiple-returning-call-observations.json"
    );
    let scoped_final_arm =
        include_str!("../../../fixtures/xtext/parser-lookahead/scoped-final-arm-observations.json");
    for (observations, grammars, cases) in [
        (nullable_returns, 11, 154),
        (configured_nullable_returns, 14, 196),
        (three_arm_nullable_returns, 9, 153),
        (multiple_returning_calls, 10, 202),
        (scoped_final_arm, 9, 162),
    ] {
        check_generated_models_with_unbounded(observations, grammars, cases, true, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models_with_unbounded(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            cases,
            true,
            true,
        );
    }
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/nullable-one-backtrack-observations.json"
        ),
        8,
        40,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/parser-lookahead/nullable-one-observations.json"),
        5,
        20,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn shared_prefix_choice_recovery_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/choice-diagnostic-observations.json"
        ),
        4,
        16,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/choice-state-diagnostic-observations.json"
        ),
        4,
        24,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/called-choice-diagnostic-observations.json"
        ),
        6,
        36,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/configured-choice-diagnostic-observations.json"
        ),
        12,
        59,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-called-choice-diagnostic-observations.json"
        ),
        4,
        36,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/configured-hidden-choice-diagnostic-observations.json"
        ),
        6,
        70,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn guarded_port_extension_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-port-extension-observations.json"
        ),
        1,
        6,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-port-reentry-observations.json"
        ),
        1,
        13,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nested_predicates_after_actions_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/action-prefix-predicates-observations.json"
        ),
        4,
        28,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/branching-predicate-operand-observations.json"
        ),
        4,
        36,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/nested-predicate-call-observations.json"
        ),
        2,
        22,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-nested-predicate-call-observations.json"
        ),
        3,
        32,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/caller-scoped-choice-observations.json"
        ),
        4,
        48,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-predicate-group-observations.json"
        ),
        4,
        56,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/branching-scoped-predicate-observations.json"
        ),
        2,
        18,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-predicate-end-observations.json"
        ),
        2,
        20,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-predicate-callee-observations.json"
        ),
        3,
        33,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-recursive-prefix-observations.json"
        ),
        2,
        18,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-caller-exit-observations.json"
        ),
        4,
        41,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-visible-terminal-observations.json"
        ),
        2,
        24,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-predicate-action-observations.json"
        ),
        3,
        33,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-nested-option-observations.json"
        ),
        4,
        46,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_choice_lookahead_matches_xtext() {
    for (observations, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/predicate-default-observations.json"
            ),
            41,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/predicate-one-observations.json"
            ),
            26,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/predicate-two-observations.json"
            ),
            41,
        ),
    ] {
        check_generated_models(observations, 8, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_automatic_backtracking_checks_whole_guarded_alternatives() {
    for (observations, grammars, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/predicate-one-backtrack-observations.json"
            ),
            9,
            46,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/predicate-deep-two-observations.json"
            ),
            3,
            11,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/predicate-deep-two-backtrack-observations.json"
            ),
            3,
            29,
        ),
    ] {
        check_generated_models(observations, grammars, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_repetitions_respect_longer_lookahead() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/predicate-repeat-two-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/predicate-repeat-three-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/predicate-repeat-two-backtrack-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/predicate-repeat-three-backtrack-observations.json"
        ),
    ] {
        check_generated_models(observations, 6, 36, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_repeat_lookahead_recognizes_specialized_predicates() {
    for (observations, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/parser-backtracking/specialized-lookahead-repeat-one-observations.json"
            ),
            7,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-backtracking/specialized-lookahead-repeat-one-backtrack-observations.json"
            ),
            21,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-backtracking/specialized-lookahead-repeat-three-observations.json"
            ),
            21,
        ),
    ] {
        check_generated_models(observations, 3, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_lookahead_matches_xtext_across_callers() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-callers-default-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-callers-one-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-callers-two-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-callers-one-backtrack-observations.json"
        ),
    ] {
        check_generated_models(observations, 3, 22, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nullable_unordered_members_respect_fixed_lookahead() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-nullable-one-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-nullable-two-observations.json"
        ),
    ] {
        check_generated_models(observations, 4, 47, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_required_unordered_members_match_xtext_across_callers() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-required-callers-default-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-required-callers-one-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-required-callers-two-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-required-callers-one-backtrack-observations.json"
        ),
    ] {
        check_generated_models(observations, 5, 44, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_wide_unordered_exit_recovery_matches_xtext() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-wide-exit-default-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-wide-exit-one-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-wide-exit-two-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-wide-exit-one-backtrack-observations.json"
        ),
    ] {
        check_generated_models(observations, 4, 33, true);
    }
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-wide-exit-boundary-observations.json"
        ),
        6,
        6,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-wide-exit-deep-observations.json"
        ),
        3,
        3,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_cyclic_exit_recovery_matches_xtext() {
    for (observations, grammars, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-cyclic-exit-default-observations.json"
            ),
            2,
            10,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-cyclic-exit-k2-observations.json"
            ),
            1,
            5,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-cyclic-exit-k6-observations.json"
            ),
            1,
            5,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-cyclic-exit-k3-observations.json"
            ),
            1,
            5,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-cyclic-exit-k4-observations.json"
            ),
            1,
            5,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-cyclic-exit-k5-observations.json"
            ),
            1,
            5,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-cyclic-exit-k7-observations.json"
            ),
            1,
            5,
        ),
    ] {
        check_generated_models(observations, grammars, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_subset_exit_recovery_matches_xtext() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-exit-deep-k2-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-exit-deep-k4-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-exit-deep-k9-observations.json"
        ),
    ] {
        check_generated_models(observations, 3, 9, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_exit_lookahead_matches_xtext() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-exit-default-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-exit-one-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-exit-two-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-exit-one-backtrack-observations.json"
        ),
    ] {
        check_generated_models(observations, 5, 28, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_groups_respect_lookahead() {
    for (observations, grammars, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-default-observations.json"
            ),
            8,
            47,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-one-observations.json"
            ),
            7,
            40,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-two-observations.json"
            ),
            6,
            36,
        ),
    ] {
        check_generated_models(observations, grammars, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_backtracking_checks_whole_members() {
    for (observations, grammars, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-one-backtrack-observations.json"
            ),
            8,
            47,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/unordered-two-backtrack-observations.json"
            ),
            1,
            7,
        ),
    ] {
        check_generated_models(observations, grammars, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_lookahead_uses_selected_parameter_specializations() {
    for (observations, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/parser-backtracking/specialized-lookahead-default-observations.json"
            ),
            39,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-backtracking/specialized-lookahead-one-observations.json"
            ),
            23,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-backtracking/specialized-lookahead-two-observations.json"
            ),
            39,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-backtracking/specialized-lookahead-one-backtrack-observations.json"
            ),
            39,
        ),
    ] {
        check_generated_models(observations, 7, cases, true);
    }
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-parameter-observations.json"
        ),
        7,
        42,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_recursive_guarded_choices_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-guarded-choice-observations.json"
        ),
        7,
        89,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_shared_suffix_recursive_full_predicates_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/shared-suffix-recursive-full-predicate-observations.json"
        ),
        33,
        485,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_recursive_multiway_backtracking_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/multiway-recursive-backtracking-observations.json"
        ),
        4,
        62,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_distinct_recursive_terminal_openings_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-terminal-opening-observations.json"
        ),
        9,
        126,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-hidden-opening-observations.json"
        ),
        3,
        54,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-branching-hidden-opening-observations.json"
        ),
        3,
        66,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-earlier-hidden-opening-observations.json"
        ),
        3,
        54,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-hidden-opening-controls.json"
        ),
        5,
        96,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-nested-hidden-opening-observations.json"
        ),
        3,
        54,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-nested-override-opening-observations.json"
        ),
        3,
        66,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-child-hidden-starter-observations.json"
        ),
        3,
        54,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-child-hidden-starter-controls.json"
        ),
        6,
        108,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-overridden-grammar-starter-observations.json"
        ),
        3,
        54,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-overridden-caller-starter-observations.json"
        ),
        3,
        108,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-inherited-caller-starter-observations.json"
        ),
        3,
        108,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-inherited-caller-starter-controls.json"
        ),
        9,
        324,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-split-starter-visibility-observations.json"
        ),
        3,
        108,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-split-starter-visibility-controls.json"
        ),
        6,
        294,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-owner-partial-starter-visibility-observations.json"
        ),
        3,
        132,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-owner-partial-starter-visibility-controls.json"
        ),
        6,
        270,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-callee-partial-starter-visibility-observations.json"
        ),
        3,
        132,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-nested-masked-starter-observations.json"
        ),
        3,
        132,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-starter-exposed-by-nested-scope-observations.json"
        ),
        3,
        132,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-starter-exposed-by-two-scopes-observations.json"
        ),
        3,
        156,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-later-starter-exposed-by-scope-observations.json"
        ),
        3,
        204,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-later-starter-exposed-by-two-scopes-observations.json"
        ),
        3,
        276,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-later-scope-lookahead-five-observations.json"
        ),
        1,
        92,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-later-prefix-matches-earlier-starter-observations.json"
        ),
        3,
        204,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-later-overlap-two-scopes-observations.json"
        ),
        4,
        112,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_distinct_recursive_called_openings_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-called-opening-observations.json"
        ),
        3,
        42,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-mixed-opening-observations.json"
        ),
        6,
        84,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_distinct_recursive_predicated_suffixes_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-predicated-suffix-observations.json"
        ),
        9,
        102,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_distinct_recursive_called_suffixes_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-called-suffix-observations.json"
        ),
        6,
        78,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_distinct_recursive_branching_suffixes_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-branching-suffix-observations.json"
        ),
        6,
        90,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_distinct_recursive_token_sequences_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-word-suffix-observations.json"
        ),
        6,
        111,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_distinct_recursive_suffixes_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/recursive-distinct-guarded-suffix-observations.json"
        ),
        3,
        57,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_all_guarded_recursive_backtracking_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/all-guarded-recursive-backtracking-observations.json"
        ),
        5,
        80,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_predicated_calls_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-predicated-call-observations.json"
        ),
        6,
        68,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/leading-called-keyword-observations.json"
        ),
        4,
        36,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/leading-called-recursive-tail-observations.json"
        ),
        4,
        40,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/whole-call-local-choice-observations.json"
        ),
        2,
        30,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/optional-modifier-local-join-observations.json"
        ),
        2,
        32,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-name-extension-observations.json"
        ),
        4,
        47,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_called_keyword_repeat_matches_xtext() {
    check_generated_models_with_unbounded(
        include_str!("../../../fixtures/xtext/prediction/called-keyword-repeat-observations.json"),
        3,
        16,
        true,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_called_suffix_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-called-suffix-observations.json"
        ),
        6,
        106,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_choice_and_repeat_suffixes_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-choice-repeat-suffix-observations.json"
        ),
        4,
        60,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_optional_sequence_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-optional-sequence-observations.json"
        ),
        3,
        78,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_shared_suffix_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/guarded-shared-suffix-observations.json"
        ),
        2,
        38,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_independent_final_backtracking_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/independent-final-backtracking-observations.json"
        ),
        6,
        108,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_trailing_predicate_respects_rule_local_hidden_tokens() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-trailing-backtracking-observations.json"
        ),
        2,
        28,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_backtracking_respects_rule_local_hidden_tokens() {
    for observations in [
        include_str!("../../../fixtures/xtext/parser-lookahead/hidden-default-observations.json"),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/hidden-one-backtrack-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/hidden-two-backtrack-observations.json"
        ),
    ] {
        check_generated_models(observations, 6, 45, true);
    }
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/scoped-object-choice-observations.json"
        ),
        14,
        174,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_repeat_lookahead_matches_xtext() {
    for observations in [
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/predicate-repeat-one-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/predicate-repeat-one-backtrack-observations.json"
        ),
    ] {
        check_generated_models(observations, 6, 34, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_parser_lookahead_preserves_lexer_decisions() {
    use serde_json::Value;

    let default =
        include_str!("../../../fixtures/xtext/parser-lookahead/lexer-default-observations.json");
    let baseline: Vec<Value> = serde_json::from_str(default).unwrap();
    check_generated_models(default, 6, 25, true);
    for (observations, lookahead, backtracking) in [
        (
            include_str!("../../../fixtures/xtext/parser-lookahead/lexer-one-observations.json"),
            1,
            false,
        ),
        (
            include_str!("../../../fixtures/xtext/parser-lookahead/lexer-two-observations.json"),
            2,
            false,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/lexer-one-backtrack-observations.json"
            ),
            1,
            true,
        ),
    ] {
        let mut configured: Vec<Value> = serde_json::from_str(observations).unwrap();
        for row in &mut configured {
            let row = row.as_object_mut().unwrap();
            assert_eq!(row.remove("parser_lookahead"), Some(lookahead.into()));
            assert_eq!(
                row.remove("parser_backtracking"),
                backtracking.then(|| true.into())
            );
        }
        assert_eq!(configured, baseline);
        check_generated_models(observations, 6, 25, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_explicit_parser_lookahead_matches_xtext() {
    for (observations, grammars, cases) in [
        (
            include_str!("../../../fixtures/xtext/parser-lookahead/zero-observations.json"),
            2,
            9,
        ),
        (
            include_str!("../../../fixtures/xtext/parser-lookahead/one-observations.json"),
            7,
            11,
        ),
        (
            include_str!("../../../fixtures/xtext/parser-lookahead/two-observations.json"),
            6,
            20,
        ),
        (
            include_str!("../../../fixtures/xtext/parser-lookahead/three-observations.json"),
            2,
            8,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/one-backtrack-observations.json"
            ),
            7,
            34,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/two-backtrack-observations.json"
            ),
            6,
            28,
        ),
        (
            include_str!("../../../fixtures/xtext/parser-lookahead/ordinary-observations.json"),
            1,
            4,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/configured-scoped-guard-observations.json"
            ),
            8,
            94,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/scoped-guard-shared-prefix-observations.json"
            ),
            4,
            60,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/parser-lookahead/scoped-guard-cutoff-observations.json"
            ),
            14,
            174,
        ),
    ] {
        check_generated_models(observations, grammars, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_member_repetitions_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-repeat-observations.json"
        ),
        8,
        144,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-overlapping-repeat-observations.json"
        ),
        6,
        90,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-observations.json"
        ),
        8,
        114,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-eof-observations.json"
        ),
        4,
        40,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-overlap-observations.json"
        ),
        7,
        98,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_competing_completions_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-siblings-observations.json"
        ),
        5,
        110,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_completion_starters_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-starter-observations.json"
        ),
        4,
        72,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_multitoken_siblings_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-multitoken-observations.json"
        ),
        6,
        80,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_branching_sibling_completions_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-optional-observations.json"
        ),
        7,
        114,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_completion_recovery_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-member-completion-recovery-observations.json"
        ),
        9,
        179,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-default-completion-exit-observations.json"
        ),
        11,
        88,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_eligible_member_recovery_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-eligible-member-recovery-observations.json"
        ),
        6,
        82,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unordered_independent_member_recovery_matches_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-independent-member-recovery-observations.json"
        ),
        10,
        108,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/unordered-fragment-caller-recovery-observations.json"
        ),
        7,
        116,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_backtracking_follows_callers() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-guard-caller-follow-observations.json"
        ),
        6,
        120,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_guarded_backtracking_respects_caller_boundaries() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-lookahead/scoped-guard-caller-boundaries-observations.json"
        ),
        8,
        116,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_default_parser_matches_backtracking_controls() {
    use serde_json::Value;

    let default =
        include_str!("../../../fixtures/xtext/parser-backtracking/default-observations.json");
    let configured =
        include_str!("../../../fixtures/xtext/parser-backtracking/backtracking-observations.json");
    let default_rows: Vec<Value> = serde_json::from_str(default).unwrap();
    let configured_rows: Vec<Value> = serde_json::from_str(configured).unwrap();
    assert_eq!(default_rows.len(), 11);
    assert_eq!(default_rows.len(), configured_rows.len());
    let mut configured_only_count = 0;
    let mut configured_case_count = 0;
    for (before, after) in default_rows.iter().zip(&configured_rows) {
        for key in ["grammar", "source", "case_insensitive_keywords"] {
            assert_eq!(before[key], after[key], "{key}");
        }
        assert!(before.get("parser_backtracking").is_none());
        assert_eq!(after["parser_backtracking"], true);
        let cases = after["cases"].as_array().unwrap();
        configured_case_count += cases.len();
        if before["antlr_refusal"].is_object() {
            configured_only_count += 1;
            assert!(after["antlr_refusal"].is_null());
            assert!(cases.iter().any(|case| case["accepted"] == true));
        } else {
            assert_eq!(before["cases"], after["cases"], "{}", before["grammar"]);
        }
    }
    assert_eq!(configured_only_count, 5);
    assert_eq!(configured_case_count, 48);
    check_generated_models(default, 11, 23, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_parser_backtracking_matches_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/parser-backtracking/backtracking-observations.json"),
        11,
        48,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/recursive-followup-observations.json"
        ),
        2,
        9,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/quantifiers-default-observations.json"
        ),
        3,
        0,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/quantifiers-configured-observations.json"
        ),
        3,
        21,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/nullable-default-observations.json"
        ),
        4,
        0,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/nullable-configured-observations.json"
        ),
        4,
        36,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/nullable-followup-observations.json"
        ),
        3,
        20,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-backtracking/nullable-nested-observations.json"
        ),
        2,
        18,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_ordinary_parser_backtracking_matches_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/parser-backtracking/ordinary-observations.json"),
        4,
        17,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_case_insensitive_keywords_match_generated_xtext_models() {
    let mut observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/whole-keywords/case-insensitive-observations.json"
    ))
    .unwrap();
    for row in &mut observations {
        row["replay_retained_sources"] = true.into();
    }
    check_generated_models(&serde_json::to_string(&observations).unwrap(), 19, 63, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_ordinary_case_insensitive_keywords_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/ordinary-case-insensitive-observations.json"
        ),
        8,
        18,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_whole_keywords_match_generated_xtext_models() {
    check_generated_models_with_unbounded(
        include_str!("../../../fixtures/xtext/whole-keywords/keyword-recovery-observations.json"),
        3,
        27,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/optional-call-choice-observations.json"
        ),
        6,
        44,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/opening-table-choice-observations.json"
        ),
        1,
        6,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/three-way-assigned-choice-observations.json"
        ),
        76,
        886,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/assigned-choice-datatype-reference-observations.json"
        ),
        3,
        18,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/assigned-choice-unit-observations.json"
        ),
        1,
        10,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/assigned-choice-reference-observations.json"
        ),
        2,
        14,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/assigned-choice-terminal-observations.json"
        ),
        2,
        14,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/assigned-choice-caller-observations.json"
        ),
        2,
        12,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/overlapping-assigned-choice-observations.json"
        ),
        7,
        74,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!("../../../fixtures/xtext/whole-keywords/assigned-choice-observations.json"),
        9,
        57,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!("../../../fixtures/xtext/whole-keywords/required-choice-observations.json"),
        1,
        6,
        true,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/whole-keywords/observations.json"),
        9,
        52,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/whole-keywords/layout-keyword-observations.json"),
        4,
        25,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/whole-keywords/escaped-observations.json"),
        11,
        30,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/whole-keywords/unit-reference-presence-observations.json"
        ),
        1,
        3,
        true,
    );
    use intersect_model::definitions::scalars::Builtin;
    let stores_isolated_units = Builtin::EString
        .validate(&json!({"kind":"utf16_string", "units":[55357]}))
        .is_ok();
    let mut observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/whole-keywords/isolated-literal-observations.json"
    ))
    .unwrap();
    if !stores_isolated_units {
        observations.retain(|row| row["grammar"] != "audit.IsolatedHighKeyword.xtext");
    }
    check_generated_models(
        &json!(observations).to_string(),
        if stores_isolated_units { 3 } else { 2 },
        if stores_isolated_units { 10 } else { 7 },
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/whole-keywords/unit-presence-observations.json"),
        2,
        8,
        true,
    );
    for (fixture, grammars, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/whole-keywords/unit-composition-observations.json"
            ),
            2,
            7,
        ),
        (
            include_str!("../../../fixtures/xtext/whole-keywords/unit-parameter-observations.json"),
            3,
            10,
        ),
    ] {
        let mut observations: Vec<serde_json::Value> = serde_json::from_str(fixture).unwrap();
        if !stores_isolated_units {
            for grammar in &mut observations {
                grammar["cases"].as_array_mut().unwrap().retain(|case| {
                    case["model"][0]["values"]["name"]
                        .get("utf16_units")
                        .is_none()
                });
            }
        }
        check_generated_models(
            &json!(observations).to_string(),
            grammars,
            cases - usize::from(!stores_isolated_units),
            true,
        );
    }
    let mut references: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/whole-keywords/unit-reference-observations.json"
    ))
    .unwrap();
    if !stores_isolated_units {
        for grammar in &mut references {
            let cases = grammar["cases"].as_array_mut().unwrap();
            cases.retain(|case| {
                case["model"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|row| row["values"]["name"].get("utf16_units").is_none())
            });
        }
    }
    check_generated_models(
        &json!(references).to_string(),
        5,
        if stores_isolated_units { 12 } else { 8 },
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/whole-keywords/unit-enum-observations.json"),
        5,
        18,
        true,
    );
    let mut scoped: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/resource-index/exact-keyword-links-observations.json"
    ))
    .unwrap();
    if !stores_isolated_units {
        scoped[0]["resource_sets"]
            .as_array_mut()
            .unwrap()
            .retain(|case| case["requires_exact_model"] != true);
    }
    check_generated_models(
        &json!(scoped).to_string(),
        1,
        if stores_isolated_units { 7 } else { 2 },
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/enum-rules/keyword-overlap-observations.json"),
        4,
        6,
        true,
    );
    let enum_scope = include_str!(
        "../../../fixtures/xtext/enum-composition/implicit-spelling-observations.json"
    );
    let rows: Vec<serde_json::Value> = serde_json::from_str(enum_scope).unwrap();
    assert_eq!(
        rows[0]["source"],
        include_str!("../../../fixtures/xtext/enum-composition/EnumScope.xtext")
    );
    check_generated_models(enum_scope, 1, 6, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_unassigned_calls_match_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/unassigned-calls/observations.json"),
        6,
        18,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_adjacent_terminal_wildcards_match_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/adjacent-wildcard-observations.json"
        ),
        4,
        21,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_chained_terminal_scans_match_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/chained-scan-observations.json"),
        18,
        236,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_terminal_scan_suffixes_match_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/scan-suffix-observations.json"),
        12,
        264,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-eof-observations.json"
        ),
        6,
        54,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-fragment-observations.json"
        ),
        8,
        51,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-prefix-observations.json"
        ),
        8,
        40,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-nested-fragment-observations.json"
        ),
        8,
        40,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-quantified-call-observations.json"
        ),
        8,
        44,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-consecutive-call-observations.json"
        ),
        6,
        52,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-branch-fallthrough-observations.json"
        ),
        15,
        129,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-eof-branch-observations.json"
        ),
        8,
        90,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-nested-quantifier-observations.json"
        ),
        13,
        155,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-nested-nullable-observations.json"
        ),
        23,
        216,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/scan-suffix-inherited-observations.json"
        ),
        13,
        144,
        true,
    );
    for (observations, grammars, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/terminal-delimiters/scan-suffix-nullable-call-observations.json"
            ),
            8,
            6,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/terminal-delimiters/scan-suffix-nested-delimiter-observations.json"
            ),
            11,
            116,
        ),
    ] {
        let mut rows: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut rows {
            // The oracle checks generator refusals separately from Rust admission.
            grammar.as_object_mut().unwrap().remove("antlr_refusal");
        }
        check_generated_models(&json!(rows).to_string(), grammars, cases, true);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_wildcard_quantifiers_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/wildcard-quantifier-observations.json"
        ),
        19,
        217,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_wildcard_fragment_continuations_match_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/wildcard-fragment-observations.json"
        ),
        11,
        200,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/wildcard-repeat-prefix-observations.json"
        ),
        6,
        114,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_terminal_delimiters_match_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/noncharacter-observations.json"),
        4,
        44,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/eof-max-unit-observations.json"),
        6,
        36,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/eof-inline-token-observations.json"
        ),
        7,
        38,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/lexical-lookahead-recovery-observations.json"
        ),
        8,
        69,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/until-recovered-range-and-fragment-observations.json"
        ),
        18,
        107,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/until-and-quantified-eof-observations.json"
        ),
        20,
        76,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/until-required-operand-observations.json"
        ),
        20,
        121,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/resource-index/until-group-suffix-observations.json"),
        17,
        150,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/nullable-until-suffix-observations.json"
        ),
        14,
        63,
        true,
    );
    let mut negated_domains: Vec<serde_json::Value> =
        serde_json::from_str(NEGATED_TERMINAL_DOMAIN_OBSERVATIONS).unwrap();
    for grammar in &mut negated_domains {
        if grammar["preserve_isolated_string_units"] == true {
            // The locked Model revision lacks the isolated UTF-16 EString wire.
            grammar["cases"]
                .as_array_mut()
                .unwrap()
                .retain(|case| !case["model"][0]["values"]["name"]["utf16_units"].is_array());
        }
    }
    check_generated_models(&json!(negated_domains).to_string(), 15, 36, true);
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/terminal-operator-boundary-observations.json"
        ),
        14,
        17,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grouped-terminal-negation/callee-sequence-admission-observations.json"
        ),
        11,
        0,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/shared-continuation-observations.json"
        ),
        38,
        328,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/repeated-choice-entry-observations.json"
        ),
        22,
        270,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/branch-admission-observations.json"
        ),
        37,
        88,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/multi-unit-range-observations.json"
        ),
        41,
        171,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/descending-range-observations.json"
        ),
        11,
        27,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grouped-terminal-negation/inherited-call-recovery-observations.json"
        ),
        9,
        90,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grouped-terminal-negation/transitive-call-recovery-observations.json"
        ),
        17,
        152,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grouped-terminal-negation/inline-sequence-recovery-observations.json"
        ),
        27,
        114,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grouped-terminal-negation/helper-call-observations.json"
        ),
        3,
        21,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grouped-terminal-negation/visible-call-recovery-observations.json"
        ),
        5,
        45,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/until-eof-fragment-observations.json"
        ),
        15,
        134,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/until-eof-observations.json"),
        21,
        130,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/until-quantifier-observations.json"
        ),
        13,
        75,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/observations.json"),
        9,
        35,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/utf16-observations.json"),
        3,
        9,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/split-char-observations.json"),
        2,
        7,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-delimiters/nominal-char-observations.json"),
        5,
        15,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/split-char-rule-observations.json"
        ),
        4,
        12,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_terminal_token_visibility_matches_generated_xtext_models() {
    let admission = include_str!(
        "../../../fixtures/xtext/terminal-token-visibility/ancestor-keyword-shadow-observations.json"
    );
    let prefixes = include_str!(
        "../../../fixtures/xtext/terminal-token-visibility/shadowed-keyword-prefix-observations.json"
    );
    let independent_linking = include_str!(
        "../../../fixtures/xtext/grammar-admission/independent-linking-diagnostics-observations.json"
    );
    for (observations, grammars, cases) in [
        (admission, 6, 2),
        (prefixes, 4, 66),
        (independent_linking, 4, 0),
    ] {
        check_generated_models_with_unbounded(observations, grammars, cases, true, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models_with_unbounded(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            cases,
            true,
            true,
        );
    }
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/terminal-token-visibility/keyword-terminal-recovery-observations.json"
        ),
        4,
        39,
        true,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/lexical-insertion-order-observations.json"
        ),
        2,
        12,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/lexical-deletion-order-observations.json"
        ),
        2,
        18,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/grammar-admission/classifier-range-observations.json"
        ),
        9,
        4,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/grammar-admission/disabled-guard-observations.json"),
        7,
        3,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/grammar-admission/empty-keyword-observations.json"),
        10,
        4,
        true,
    );
    let hidden_bindings =
        include_str!("../../../fixtures/xtext/terminal-overrides/hidden-binding-observations.json");
    let duplicate_hidden = include_str!(
        "../../../fixtures/xtext/terminal-overrides/duplicate-hidden-observations.json"
    );
    let mixed_hidden = include_str!(
        "../../../fixtures/xtext/terminal-overrides/mixed-hidden-diagnostics-observations.json"
    );
    for (observations, grammars, cases) in [
        (hidden_bindings, 12, 28),
        (duplicate_hidden, 6, 0),
        (mixed_hidden, 15, 0),
    ] {
        check_generated_models(observations, grammars, cases, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            cases,
            true,
        );
    }
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-token-visibility/keyword-token-alias-observations.json"
        ),
        23,
        148,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-token-visibility/shadowed-token-observations.json"
        ),
        19,
        130,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-token-visibility/observations.json"),
        9,
        34,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_eof_terminals_match_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/eof-terminals/decision-observations.json"),
        14,
        141,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/eof-terminals/observations.json"),
        10,
        39,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_direct_hidden_calls_match_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-overrides/direct-hidden-call-observations.json"
        ),
        8,
        28,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_terminal_quantifiers_match_generated_xtext_models() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-quantifiers/branching-lookahead-observations.json"
        ),
        7,
        119,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-quantifiers/full-lookahead-observations.json"
        ),
        16,
        268,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-quantifiers/shared-loop-observations.json"),
        12,
        240,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-quantifiers/sequence-exit-observations.json"
        ),
        20,
        300,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-quantifiers/nested-boundary-observations.json"
        ),
        12,
        154,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-quantifiers/observations.json"),
        9,
        57,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_recursive_terminals_match_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/recursive-terminals/scoped-parser-recursion-observations.json"
        ),
        2,
        22,
        true,
    );
    let scoped_returns =
        include_str!("../../../fixtures/xtext/recursive-terminals/scoped-return-observations.json");
    check_generated_models_with_unbounded(scoped_returns, 4, 120, true, true);
    let mut inferred: Vec<serde_json::Value> = serde_json::from_str(scoped_returns).unwrap();
    for grammar in &mut inferred {
        grammar["inference"] = true.into();
    }
    check_generated_models_with_unbounded(
        &serde_json::to_string(&inferred).unwrap(),
        4,
        120,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/recursive-terminals/parser-continuation-observations.json"
        ),
        8,
        128,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/recursive-terminals/commit-boundary-observations.json"
        ),
        2,
        20,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/recursive-terminals/balanced-return-observations.json"
        ),
        13,
        194,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/terminal-overrides/recursive-overrides-observations.json"
        ),
        4,
        33,
        true,
        true,
    );
    let finite_tail = include_str!(
        "../../../fixtures/xtext/recursive-terminals/finite-tail-prefix-observations.json"
    );
    check_generated_models_with_unbounded(finite_tail, 6, 78, true, true);
    check_recursive_terminal_generation_boundaries(finite_tail);
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/recursive-terminals/lexer-then-parser-recovery-observations.json"
        ),
        3,
        32,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/recursive-terminals/supplementary-failure-observations.json"
        ),
        2,
        11,
        true,
        true,
    );
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/recursive-terminals/finite-composition-observations.json"
        ),
        8,
        65,
        true,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/recursive-terminals/case-keyword-observations.json"),
        6,
        75,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/recursive-terminal-lookahead-observations.json"
        ),
        20,
        123,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/recursive-terminals/observations.json"),
        25,
        100,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/recursive-scan-suffix-observations.json"
        ),
        9,
        25,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/composed-recursive-scan-observations.json"
        ),
        12,
        55,
        true,
    );
    let mut competing: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/terminal-delimiters/competing-recursive-scan-observations.json"
    ))
    .unwrap();
    let long_keyword = competing
        .iter()
        .position(|row| row["grammar"] == "audit.BranchScanLongKeywordCompetitor.xtext")
        .unwrap();
    let mut portable = competing.remove(long_keyword);
    let control = competing
        .iter()
        .find(|row| row["grammar"] == "audit.BranchScanLongKeywordLoop.xtext")
        .unwrap();
    // The generated lexer stops during unrolling of the recursive source.
    // The loop form supplies the same finite token decisions for these inputs.
    portable.as_object_mut().unwrap().remove("antlr_refusal");
    portable["compare_syntax_messages"] = true.into();
    portable["replay_retained_sources"] = true.into();
    portable["cases"] = serde_json::Value::Array(
        control["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| {
                matches!(
                    case["text"].as_str(),
                    Some("@zaaaaaa" | "@zaaaaaab" | "@zaaaaa" | "@z")
                )
            })
            .cloned()
            .collect(),
    );
    check_generated_models(&serde_json::to_string(&competing).unwrap(), 11, 48, true);
    check_generated_models(&serde_json::to_string(&[portable]).unwrap(), 1, 4, true);
}

fn check_recursive_terminal_generation_boundaries(finite_tail: &str) {
    let controls = include_str!(
        "../../../fixtures/xtext/recursive-terminals/tail-prefix-loop-observations.json"
    );
    check_generated_models_with_unbounded(controls, 2, 18, true, true);
    let controls: Vec<serde_json::Value> = serde_json::from_str(controls).unwrap();
    let diagnostic_controls: Vec<serde_json::Value> = serde_json::from_str(finite_tail).unwrap();
    let refusals: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/recursive-terminals/tail-prefix-generation-observations.json"
    ))
    .unwrap();
    let (mut recursive, shared_refusals): (Vec<_>, Vec<_>) = refusals
        .into_iter()
        .partition(|row| row["loop_control"].is_string());
    check_generated_models(
        &serde_json::to_string(&shared_refusals).unwrap(),
        4,
        0,
        true,
    );
    for row in &mut recursive {
        let control = controls
            .iter()
            .find(|control| control["grammar"] == row["loop_control"])
            .unwrap();
        let diagnostic_control = &row["diagnostic_control"];
        let observation = diagnostic_controls
            .iter()
            .find(|grammar| grammar["grammar"] == diagnostic_control["grammar"])
            .unwrap()["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["text"] == diagnostic_control["text"])
            .unwrap();
        let mut cases = control["cases"].as_array().unwrap().clone();
        let case = cases
            .iter_mut()
            .find(|case| case["text"] == diagnostic_control["text"])
            .unwrap();
        assert_eq!(case["accepted"], observation["accepted"]);
        assert_eq!(case["model"], observation["model"]);
        // Once committed, the recursive body and the loop reject differently.
        assert_ne!(
            case["syntax_diagnostics"],
            observation["syntax_diagnostics"]
        );
        case["syntax_diagnostics"] = observation["syntax_diagnostics"].clone();
        let row = row.as_object_mut().unwrap();
        row.remove("antlr_refusal");
        row.insert("cases".into(), cases.into());
    }
    check_generated_models_with_unbounded(
        &serde_json::to_string(&recursive).unwrap(),
        2,
        18,
        true,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_boxed_presence_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/presence-token-recovery-observations.json"
        ),
        6,
        60,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/presence-assignment/observations.json"),
        8,
        22,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/feature-set-state/observations.json"),
        1,
        13,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/nullable-primitive-observations.json"
        ),
        1,
        11,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/grouped-nullable-observations.json"
        ),
        2,
        16,
        true,
    );
    let mut nullable: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/feature-set-state/nullable-observations.json"
    ))
    .unwrap();
    for grammar in &mut nullable {
        // Model's collection validation rejects null members.
        grammar["cases"].as_array_mut().unwrap().retain(|case| {
            case["model"][0]["values"]["tags"]
                .as_array()
                .is_none_or(|values| !values.iter().any(serde_json::Value::is_null))
        });
    }
    check_generated_models(&serde_json::to_string(&nullable).unwrap(), 5, 30, true);
}

#[allow(dead_code)]
pub fn native_v82_nullable_assignments_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/feature-set-state/nullable-observations.json"),
        5,
        43,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_scalar_pairs_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/scalar-assignment/observations.json"),
        13,
        21,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/scalar-assignment/numeric-spellings-observations.json"
        ),
        2,
        99,
        true,
    );
    check_exact_scalar_forms();
    let mut observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/object-scalar-assignment/mixed-branches-observations.json"
    ))
    .unwrap();
    // Provider-backed observations are qualified with the paired local Model.
    observations.retain(|grammar| grammar["metamodel"] == "int.ecore");
    check_generated_models(&serde_json::to_string(&observations).unwrap(), 3, 4, true);
}

pub(crate) fn check_exact_scalar_forms() {
    use intersect_model::definitions::scalars::Builtin;
    use serde_json::Value;

    let mut observations: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/scalar-assignment/exact-scalars-observations.json"
    ))
    .unwrap();
    let legacy_scale_limit = Builtin::EBigDecimal.parse("1E+2147483648").is_err();
    let legacy_date_padding = Builtin::EDate
        .parse("1970-01-01T00:00:00.123 +0100")
        .unwrap()["milliseconds"]
        == "123";
    for case in observations[0]["cases"].as_array_mut().unwrap() {
        let text = case["text"].as_str().unwrap();
        match text {
            "decimal|123e+2147483648"
            | "decimal|1.0e2147483648"
            | "decimal|1.0e2147483649"
            | "decimal|123e0000000000002147483648"
            | "decimal|123456789012345678901e+2147483648"
                if legacy_scale_limit =>
            {
                let end = text.len();
                assert_eq!(case["accepted"], true);
                case["accepted"] = json!(false);
                case["model"][0]["values"]["decimal"] = Value::Null;
                case["syntax_diagnostics"] =
                    json!([{"utf16_start": "decimal|".len(), "utf16_end": end}]);
            }
            "date|1970-01-01T00:00:00.123CET" => {
                // The default native date policy has no host zone-name resolver.
                let milliseconds = &mut case["model"][0]["values"]["date"]["milliseconds"];
                assert_eq!(*milliseconds, "-3599877");
                *milliseconds = json!("123");
            }
            "date|1970-01-01T00:00:00.123 +0100"
            | "date|1970-01-01T00:00:00.123\t-0130"
            | "date|1970-01-01T00:00:00.123 \t+0530"
            | "date|1970-01-01T00:00:00.123\t+0100tail"
                if legacy_date_padding =>
            {
                case["model"][0]["values"]["date"]["milliseconds"] = json!("123");
            }
            _ => {}
        }
    }
    check_generated_models(&serde_json::to_string(&observations).unwrap(), 1, 74, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_inferred_reference_types_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/inferred-feature-types/observations.json"),
        33,
        77,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/inferred-feature-types/sealed-feature-observations.json"
        ),
        13,
        30,
        true,
    );
    let eobject = include_str!(
        "../../../fixtures/xtext/inferred-feature-types/eobject-rule-observations.json"
    );
    check_generated_models(eobject, 6, 22, true);
    let mut ordinary: Vec<serde_json::Value> = serde_json::from_str(eobject).unwrap();
    ordinary.retain(|group| group.get("metamodel").is_some());
    for group in &mut ordinary {
        group["inference"] = json!(false);
        group["replay_retained_sources"] = json!(true);
    }
    check_generated_models(&serde_json::to_string(&ordinary).unwrap(), 5, 17, true);
    let entries = include_str!(
        "../../../fixtures/xtext/inferred-feature-types/eobject-entry-observations.json"
    );
    check_generated_models(entries, 5, 14, true);
    let mut ordinary_entries: Vec<serde_json::Value> = serde_json::from_str(entries).unwrap();
    ordinary_entries.retain(|group| group.get("metamodel").is_some());
    for group in &mut ordinary_entries {
        group["inference"] = json!(false);
        group["prepare_materialized_types"] = json!(true);
    }
    check_generated_models(&json!(ordinary_entries).to_string(), 3, 9, true);
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/inferred-feature-types/eobject-parameter-entry-observations.json"
        ),
        1,
        5,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/inferred-feature-types/entry-instantiation-observations.json"
        ),
        10,
        18,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_rule_instantiation_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/inferred-feature-types/rule-instantiation-observations.json"
        ),
        8,
        17,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/inferred-feature-types/instantiation-type-observations.json"
        ),
        8,
        15,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/inferred-feature-types/shadowed-instantiation-observations.json"
        ),
        4,
        8,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nominal_assignments_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/nominal-assignment/observations.json"),
        9,
        12,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/nominal-assignment/override-observations.json"),
        9,
        9,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/nominal-assignment/generated-feature-observations.json"
        ),
        10,
        18,
        true,
    );
    let mut observations: Vec<serde_json::Value> =
        serde_json::from_str(NULLABLE_NOMINAL_OBSERVATIONS).unwrap();
    for grammar in &mut observations {
        // The locked Model revision rejects null members of nominal collections.
        grammar["cases"].as_array_mut().unwrap().retain(|case| {
            case["model"][0]["values"]["members"]
                .as_array()
                .is_none_or(|values| !values.iter().any(serde_json::Value::is_null))
        });
    }
    check_generated_models(&json!(observations).to_string(), 7, 44, true);
}

const NULLABLE_NOMINAL_OBSERVATIONS: &str =
    include_str!("../../../fixtures/xtext/nominal-assignment/nullable-nominal-observations.json");

#[allow(dead_code)]
pub fn native_v82_nullable_nominals_match_generated_xtext() {
    check_generated_models(NULLABLE_NOMINAL_OBSERVATIONS, 7, 60, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nominal_literals_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/nominal-literals/observations.json"),
        5,
        10,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_nonserializable_scalars_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/nonserializable-scalars/observations.json"),
        14,
        37,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_opaque_datatype_text_provider_gap() {
    native_v82_opaque_datatype_text_match_generated_xtext();
}

// Also called by the paired-source replay while the locked Model lacks opaque
// declaration retention.
#[allow(dead_code)]
pub fn native_v82_opaque_datatype_text_match_generated_xtext() {
    check_opaque_datatype_text(true);
    for (observations, grammars, cases) in [
        (
            include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/stored-list-observations.json"
            ),
            3,
            27,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/empty-opaque-observations.json"
            ),
            2,
            12,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/required-opaque-observations.json"
            ),
            2,
            12,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/grouped-nullable-observations.json"
            ),
            2,
            16,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/inferred-opaque-observations.json"
            ),
            3,
            18,
        ),
        (
            include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/serializable-opaque-observations.json"
            ),
            5,
            28,
        ),
    ] {
        check_generated_models(observations, grammars, cases, true);
    }
    let generic = include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/generic-opaque-observations.json"
    );
    check_generated_models(generic, 2, 16, true);
    let mut entries: Vec<serde_json::Value> = serde_json::from_str(generic).unwrap();
    let mut explicit = entries.remove(0);
    explicit["explicit_materialization"] = true.into();
    check_generated_models(&json!([explicit]).to_string(), 1, 8, true);

    let mut named_terminals: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/named-terminal-observations.json"
    ))
    .unwrap();
    named_terminals.retain(|row| row["default_converter"].is_null());
    check_generated_models(&json!(named_terminals).to_string(), 6, 12, true);
}

fn check_opaque_datatype_text(require_admission: bool) {
    let mut observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/observations.json"
    ))
    .unwrap();
    let nested: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/nested-context-observations.json"
    ))
    .unwrap();
    observations.extend(nested);
    let stored: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/stored-observations.json"
    ))
    .unwrap();
    observations.extend(stored);
    if require_admission {
        for grammar in &mut observations {
            grammar
                .as_object_mut()
                .unwrap()
                .remove("pinned_intersect_admission_error");
        }
    }
    check_generated_models(&serde_json::to_string(&observations).unwrap(), 8, 73, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_transient_reference_units_match_generated_xtext() {
    check_transient_reference_units();
}

fn check_transient_reference_units() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/default-converters/transient-reference-unit-observations.json"
        ),
        5,
        8,
        true,
    );
}

#[allow(dead_code)]
pub fn native_v82_isolated_string_assignment_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-delimiters/wildcard-quantifier-isolated-units-observations.json"
        ),
        2,
        2,
        true,
    );
    check_transient_reference_units();
    check_generated_models(NEGATED_TERMINAL_DOMAIN_OBSERVATIONS, 15, 38, true);
    check_generated_models(
        include_str!("../../../fixtures/xtext/feature-set-state/split-wildcard-observations.json"),
        1,
        1,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/default-converters/assigned-surrogate-observations.json"
        ),
        1,
        5,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/nonserializable-scalars/assigned-surrogate-alias-observations.json"
        ),
        1,
        5,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/nonserializable-scalars/split-estring-observations.json"
        ),
        4,
        13,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/default-converters/isolated-quoted-reference-observations.json"
        ),
        1,
        6,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/default-converters/isolated-raw-reference-observations.json"
        ),
        3,
        9,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/default-converters/split-named-string-observations.json"
        ),
        2,
        18,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/exact-qualified-names-observations.json"
        ),
        1,
        6,
        true,
    );
}

const NEGATED_TERMINAL_DOMAIN_OBSERVATIONS: &str = include_str!(
    "../../../fixtures/xtext/resource-index/negated-terminal-domain-observations.json"
);

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn inferred_keyword_assignment_uses_the_supplied_scalar_converter() {
    use intersect_model::definitions::{
        bundle::NamespaceBinding,
        compiler::{standard_datatype, standard_datatype_source},
        conversion::ConversionContract,
    };
    let mut inputs = compilation(
        r#"rcore 1; package sample version "1";
        metamodel "urn:general-text" prefix m {
          class Model { attr data: external "http://www.eclipse.org/emf/2002/Ecore#//EJavaObject" [0,1]; }
        }"#,
        r#"grammar sample.Keywords with org.eclipse.xtext.common.Terminals
        import "urn:general-text" as m
        Model returns m::Model: {m::Model} data='green';"#,
    );
    inputs.bundle.namespaces.push(NamespaceBinding {
        namespace: inputs.namespace,
        source: inputs.ecore,
    });
    let request = intersect_text::inference::InferenceRequest {
        version: 1,
        bundle: inputs.bundle,
        grammar: inputs.xtext.unwrap(),
    };
    let registry = intersect_model::conversion::build_catalog_policies(
        &DefinitionBundle {
            version: 1,
            sources: vec![standard_datatype_source()],
            namespaces: vec![],
        },
        &[ConversionContract {
            datatype: standard_datatype("EJavaObject")
                .unwrap()
                .declaration()
                .clone(),
            provider: ProviderId {
                name: "ecore.java-object-scalar".into(),
                version: "1".into(),
            },
            serializable: true,
            declarations: vec![],
            members: vec![],
        }],
        &[],
        &[],
    )
    .unwrap();
    let compile = |registry| {
        request.compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            registry,
            None,
        )
    };
    assert!(compile(None).is_err());
    let package = compile(Some(&registry)).unwrap().into_package();
    DocumentLanguage::prepare_with_context(
        &package,
        &[],
        Some(&registry),
        Default::default(),
        AnalysisLimits::workbench(),
    )
    .unwrap();
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_object_scalar_assignment_provider_gap() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/object-scalar-assignment/observations.json"),
        6,
        15,
        false,
    );
    let mut mixed: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/object-scalar-assignment/mixed-branches-observations.json"
    ))
    .unwrap();
    let incompatible = mixed
        .iter_mut()
        .find(|grammar| grammar["grammar"] == "audit.MixedObjectScalar.xtext")
        .unwrap();
    incompatible["pinned_intersect_admission_error"] =
        "Assignment alternatives have incompatible scalar/model types".into();
    check_generated_models(&serde_json::to_string(&mixed).unwrap(), 6, 15, true);
    check_generated_models(
        include_str!("../../../fixtures/xtext/object-scalar-assignment/combined-observations.json"),
        1,
        14,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_inherited_rule_kind_diagnostics_match_xtext() {
    let inherited = include_str!(
        "../../../fixtures/xtext/terminal-overrides/inherited-kind-diagnostic-observations.json"
    );
    let mixed = include_str!(
        "../../../fixtures/xtext/terminal-overrides/mixed-inherited-kind-observations.json"
    );
    let fragments = include_str!(
        "../../../fixtures/xtext/terminal-overrides/parser-fragment-override-observations.json"
    );
    let validator_failure = include_str!(
        "../../../fixtures/xtext/terminal-overrides/parser-fragment-validator-failure.json"
    );
    for (observations, grammars, cases) in [
        (inherited, 7, 0),
        (mixed, 9, 0),
        (fragments, 14, 12),
        (validator_failure, 1, 0),
    ] {
        check_generated_models(observations, grammars, cases, true);
        let mut fixtures: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for fixture in &mut fixtures {
            fixture["inference"] = true.into();
        }
        check_generated_models(
            &serde_json::to_string(&fixtures).unwrap(),
            grammars,
            cases,
            true,
        );
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_explicit_and_implicit_string_terminals_override_each_other() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-overrides/fragment-observations.json"),
        4,
        12,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-overrides/string-returns-observations.json"),
        1,
        2,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-overrides/nominal-terminal-override-observations.json"
        ),
        2,
        1,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_default_converters_follow_the_effective_rule() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-overrides/converter-observations.json"),
        5,
        11,
        true,
    );
    check_opaque_terminals_with_explicit_providers();
    check_rule_scoped_opaque_conversion(true);
}

fn check_rule_scoped_opaque_conversion(applied_null_members: bool) {
    use intersect_model::{
        core::query::QueryBudget,
        definitions::{
            bundle::{NamespaceBinding, SourceSpan},
            compiler::import_datatype_bundle,
            conversion::ConversionRegistry,
            resources::{DeclarationId, ResourceSet},
            scalars::Builtin,
        },
    };
    use intersect_text::{
        document::DocumentServices,
        draft::StringRuleConversion,
        grammar::{Grammar, StandardDatatypeConverter},
        rule_conversion::XtextOpaqueDefaults,
        serialization::{CanonicalSerializer, SerializationLimits, TerminalSpelling},
    };
    use serde_json::Value;
    use std::{cell::Cell, collections::BTreeMap, sync::Arc};

    struct Provider(ConversionContract);
    impl ConversionProvider for Provider {
        fn contract(&self) -> &ConversionContract {
            &self.0
        }
        fn parse(&self, text: &str) -> Result<Value, String> {
            serde_json::from_str(text).map_err(|error| error.to_string())
        }
        fn format(&self, value: &Value) -> Result<String, String> {
            self.validate(value)?;
            Ok(value.to_string())
        }
        fn validate(&self, value: &Value) -> Result<(), String> {
            if value.is_string() {
                Builtin::EString.validate(value)
            } else {
                Builtin::EInt.validate(value)
            }
        }
        fn default_value(&self) -> Result<Option<Value>, String> {
            Ok(None)
        }
    }

    fn check_compact_evaluation(
        package: &Package,
        source: &Source,
        conversions: &ConversionRegistry<'_>,
        rules: &dyn StringRuleConversion,
        valid: Option<&intersect_text::Evaluation>,
        expected_diagnostics: Option<&Value>,
    ) {
        let stored = intersect_text::evaluate_stored_with_string_rules(
            package,
            std::slice::from_ref(source),
            EvaluationLimits::workbench(),
            Some(conversions),
            rules,
        )
        .unwrap();
        assert_eq!(
            stored.evaluation.diagnostics.is_empty(),
            valid.is_some(),
            "{}: {:?}",
            source.text,
            stored.evaluation.diagnostics
        );
        if let Some(expected) = expected_diagnostics {
            let diagnostics: Vec<_> = stored
                .evaluation
                .diagnostics
                .iter()
                .map(|issue| {
                    json!({
                        "message": issue.message,
                        "utf16_start": source.text[..issue.start].encode_utf16().count(),
                        "utf16_end": source.text[..issue.end].encode_utf16().count(),
                    })
                })
                .collect();
            assert_eq!(json!(diagnostics), *expected, "{}", source.text);
            if !diagnostics.is_empty() {
                assert!(
                    stored.store.into_model().unwrap().elements.is_empty(),
                    "{}",
                    source.text
                );
                return;
            }
        }
        if let Some(valid) = valid {
            let model = stored.store.into_model().unwrap();
            assert_eq!(model.elements, valid.model.elements, "{}", source.text);
        }
    }

    fn check_canonical_output(
        serializer: &CanonicalSerializer,
        registry: &ConversionRegistry<'_>,
        adapter: &XtextOpaqueDefaults<'_, '_>,
        model: &intersect_model::core::model::Model,
        text: &str,
        expected: &Value,
    ) {
        let package = serializer.package();
        let grammar = package.grammar.as_ref().unwrap();
        let requires_caret =
            grammar.name.contains("Terminal") || grammar.name.contains("Parameterized");
        let spelling = |spelling: TerminalSpelling<'_>| {
            let payload = match spelling.value["kind"].as_str() {
                Some("converted") => &spelling.value["value"],
                Some("converted_application_v1") => &spelling.value["converted"]["value"],
                _ => return intersect_text::serialization::default_spelling(package, spelling),
            };
            let rule = grammar.rules.get(spelling.terminal);
            let standard =
                rule.and_then(|rule| rule.specialized_converter)
                    .or(match spelling.terminal {
                        "ID" => Some(StandardDatatypeConverter::Identifier),
                        "STRING" => Some(StandardDatatypeConverter::QuotedString),
                        "INT" => Some(StandardDatatypeConverter::Integer),
                        _ => None,
                    });
            match standard {
                Some(StandardDatatypeConverter::Identifier) => {
                    if text.starts_with("root quote-") {
                        return Err("The fixture requests a quoted spelling".into());
                    }
                    let name = payload.as_str().ok_or("Expected an identifier value")?;
                    Ok(if requires_caret {
                        format!("^{name}")
                    } else {
                        name.to_owned()
                    })
                }
                Some(StandardDatatypeConverter::QuotedString) => {
                    let value = payload.as_str().ok_or("Expected a string value")?;
                    serde_json::to_string(value).map_err(|error| error.to_string())
                }
                Some(StandardDatatypeConverter::Integer) if payload.is_i64() => {
                    Ok(payload.to_string())
                }
                _ => Err("Unexpected opaque fixture spelling".into()),
            }
        };
        let mut services = DocumentServices {
            conversions: Some(registry),
            ..Default::default()
        };
        let output = serializer
            .serialize_with_string_rules(model, &mut services, adapter, spelling)
            .unwrap_or_else(|error| panic!("{text}: {error}"));
        assert_eq!(output.sources.len(), 1, "{text}");
        assert_eq!(json!(output.sources[0].text), *expected, "{text}");
        assert_eq!(output.identities.len(), model.elements.len(), "{text}");
        if grammar.name.ends_with("RuleScopedOpaqueParser") && text == "root id 42" {
            let error = serializer
                .serialize_with_services(model, &mut services, spelling)
                .unwrap_err();
            assert!(error.contains("does not reproduce stored state"), "{error}");
        }
    }

    fn check_applied_defaults(
        request: intersect_text::inference::InferenceRequest,
        datatype: &intersect_model::definitions::datatypes::Datatype,
        observations: &Value,
    ) {
        use intersect_model::definitions::{
            compiler::standard_datatype_source,
            conversion::{AppliedConversionContract, AppliedConversionProvider},
            generic_resolution::Resolver,
            generic_types::{ClosedType, Type},
        };
        use intersect_text::entry::{EntryLanguage, EntryValue};

        struct Applied(AppliedConversionContract, Provider);
        impl AppliedConversionProvider for Applied {
            fn contract(&self) -> &AppliedConversionContract {
                &self.0
            }
            fn implementation(&self) -> &dyn ConversionProvider {
                &self.1
            }
        }

        let standard = standard_datatype_source();
        let standard_id = standard.id.clone();
        let standard = DefinitionBundle {
            version: 1,
            sources: vec![standard],
            namespaces: vec![],
        };
        let resources = ResourceSet::new(&standard).unwrap();
        let resolver = Resolver::new(&request.bundle).unwrap();
        let applied = |name: &str| {
            let argument = Type::Classifier {
                declaration: resources
                    .resolve(&standard_id, &format!("#//{name}"))
                    .unwrap(),
                arguments: vec![],
                raw: false,
            };
            let argument = if observations["nested_application"] == true {
                Type::Classifier {
                    declaration: datatype.declaration().clone(),
                    arguments: vec![argument],
                    raw: false,
                }
            } else {
                argument
            };
            let application = ClosedType::new(Type::Classifier {
                declaration: datatype.declaration().clone(),
                arguments: vec![argument],
                raw: false,
            })
            .unwrap();
            let checked = resolver.instantiate_datatype(&application).unwrap();
            let contract = ConversionContract {
                datatype: datatype.declaration().clone(),
                provider: ProviderId {
                    name: format!("fixture.applied-opaque-{name}"),
                    version: "1".into(),
                },
                serializable: true,
                declarations: vec![],
                members: vec![],
            };
            (
                checked,
                Applied(
                    AppliedConversionContract {
                        application,
                        conversion: contract.clone(),
                    },
                    Provider(contract),
                ),
            )
        };
        let (checked_string, string) = applied("EString");
        let (checked_integer, integer) = applied("EIntegerObject");
        let mut registry = ConversionRegistry::default();
        let compile = |registry: &ConversionRegistry<'_>| {
            request.compile_with_selected_profile(
                Default::default(),
                Some(Profile::NativeV82),
                &[],
                Some(registry),
                None,
            )
        };
        registry
            .register_application(datatype, &checked_string, &string)
            .unwrap();
        let missing = compile(&registry).err().unwrap();
        assert!(
            missing.iter().any(|issue| issue
                .message
                .contains("No provider for this exact datatype application")),
            "{missing:?}"
        );
        registry
            .register_application(datatype, &checked_integer, &integer)
            .unwrap();
        let compiled = compile(&registry);
        if observations["generator_failure"].is_string() {
            let errors = compiled.err().unwrap();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0].source, request.grammar.uri);
            assert_eq!(
                errors[0].message,
                "Selected grammar is a declaration library; a generated model context is required"
            );
            return;
        }
        if let Some(span) = observations.get("generation_error_span") {
            let errors = compiled.err().unwrap();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0].source, request.grammar.uri);
            assert_eq!(
                errors[0].message,
                "Cross-reference spelling requires an EString rule"
            );
            assert_eq!(json!([errors[0].start, errors[0].end]), *span);
            return;
        }
        let package = compiled.unwrap().into_package();
        let restored: Package = serde_json::from_value(json!(package)).unwrap();
        let document = DocumentLanguage::prepare_with_context(
            &restored,
            &[],
            Some(&registry),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap();
        let document = Arc::new(document);
        let adapter = XtextOpaqueDefaults::new(document.package(), &registry).unwrap();
        if observations["metamodel"] == "crossed-links.ecore" {
            use intersect_text::linking::{LinkingContext, UniqueNames, XtextResourceScope};
            let scope = XtextResourceScope::new(&document);
            for case in observations["cases"].as_array().unwrap() {
                let source = Source {
                    uri: "memory:/generic-links.model".into(),
                    text: case["text"].as_str().unwrap().into(),
                };
                let sources = std::slice::from_ref(&source);
                let limits = EvaluationLimits::workbench();
                let builtin = document
                    .analyze_sources_with_string_rules(
                        sources,
                        limits,
                        &mut DocumentServices {
                            conversions: Some(&registry),
                            ..Default::default()
                        },
                        &adapter,
                    )
                    .unwrap();
                assert!(
                    builtin.diagnostics.is_empty(),
                    "{}: {:?}",
                    source.text,
                    builtin.diagnostics
                );
                assert!(
                    builtin.snapshots[0].syntax_issues().is_empty(),
                    "{}",
                    source.text
                );
                let valid = builtin.valid_model.as_ref().unwrap();
                check_compact_evaluation(
                    document.package(),
                    &source,
                    &registry,
                    &adapter,
                    Some(valid),
                    None,
                );
                let mut budget = QueryBudget::new(100_000);
                let scoped = document
                    .analyze_sources_with_string_rules(
                        sources,
                        limits,
                        &mut DocumentServices {
                            conversions: Some(&registry),
                            linking: Some(&mut LinkingContext {
                                resolver: &scope,
                                work: &mut budget,
                            }),
                            ..Default::default()
                        },
                        &adapter,
                    )
                    .unwrap();
                assert!(
                    scoped.diagnostics.is_empty(),
                    "{}: {:?}",
                    source.text,
                    scoped.diagnostics
                );
                assert_eq!(
                    scoped.valid_model.unwrap().model.elements,
                    valid.model.elements
                );
                let mut graph =
                    project_generated_graph(
                        &document.package().schema,
                        valid.model.elements.iter().map(|object| {
                            (object.id.as_str(), object.class.as_str(), &object.values)
                        }),
                    );
                for child in graph.iter_mut().skip(1) {
                    let value = &mut child["values"]["value"];
                    assert_eq!(value["kind"], "converted_application_v1");
                    *value = value["converted"]["value"].take();
                }
                assert_eq!(json!(graph), case["model"], "{}", source.text);
                let has_crossed_edge = graph[0]["values"]["strings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|target| target["class"].as_str().unwrap().ends_with("#//IntBox"))
                    || graph[0]["values"]["integers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|target| target["class"].as_str().unwrap().ends_with("#//StringBox"));
                let store = intersect_model::core::storage::ModelView::new(&valid.model).unwrap();
                let detached = intersect_model::core::storage::validate_with_conversions(
                    &store,
                    &document.package().schema,
                    &registry,
                );
                if has_crossed_edge {
                    assert!(
                        detached
                            .unwrap_err()
                            .starts_with("Reference type mismatch ")
                    );

                    let mut budget = QueryBudget::new(100_000);
                    let strict = document
                        .analyze_sources_with_string_rules(
                            sources,
                            limits,
                            &mut DocumentServices {
                                conversions: Some(&registry),
                                linking: Some(&mut LinkingContext {
                                    resolver: &UniqueNames,
                                    work: &mut budget,
                                }),
                                ..Default::default()
                            },
                            &adapter,
                        )
                        .unwrap();
                    assert_eq!(strict.diagnostics.len(), 2, "{:?}", strict.diagnostics);
                    assert!(
                        strict
                            .diagnostics
                            .iter()
                            .all(|issue| issue.message.starts_with("Unresolved reference"))
                    );
                } else {
                    detached.unwrap();
                }
            }
            return;
        }

        let entry_cases: Value = serde_json::from_str(include_str!(
            "../../../fixtures/xtext/opaque-datatype-text/applied-entry-observations.json"
        ))
        .unwrap();
        if observations["grammar"]
            .as_str()
            .and_then(|name| name.strip_suffix(".xtext"))
            == entry_cases["grammar"].as_str()
        {
            let named = EntryLanguage::prepare_with_context(
                &restored,
                &[],
                Some(&registry),
                Default::default(),
            )
            .unwrap();
            let cases = entry_cases["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 13);
            for case in cases {
                let entry = case["entry"].as_str().unwrap();
                assert!(named.entries()[entry].datatype);
                let source = Source {
                    uri: "memory:applied-opaque.entry".into(),
                    text: case["text"].as_str().unwrap().into(),
                };
                let limits = EvaluationLimits::workbench();
                let sources = std::slice::from_ref(&source);
                let result = named
                    .evaluate_with_context(
                        entry,
                        sources,
                        limits,
                        Some(&registry),
                        None,
                        &intersect_model::query::PackageDerived(named.package()),
                    )
                    .unwrap();
                let analysis = document
                    .analyze_sources_with_string_rules(
                        sources,
                        limits,
                        &mut DocumentServices {
                            entry: Some(entry),
                            conversions: Some(&registry),
                            ..Default::default()
                        },
                        &adapter,
                    )
                    .unwrap();
                let snapshot = &analysis.snapshots[0];
                let value = case["value"]
                    .as_str()
                    .map_or(EntryValue::Empty, |text| EntryValue::Datatype(text.into()));
                let accepted = case["accepted"] == true;
                assert_eq!(result.evaluation.diagnostics.is_empty(), accepted, "{case}");
                assert!(result.evaluation.model.elements.is_empty(), "{case}");
                assert_eq!(
                    result.values.get(&source.uri),
                    accepted.then_some(&value),
                    "{case}"
                );
                assert_eq!(
                    snapshot.parse_stage().returned.as_ref(),
                    Some(&value),
                    "{case}"
                );
                let spans: Vec<_> = snapshot
                    .syntax_issues()
                    .iter()
                    .map(|issue| [issue.range.start, issue.range.end])
                    .collect();
                assert_eq!(json!(spans), case["syntax_spans"], "{case}");
            }
        }
        let inherited = matches!(
            observations["metamodel"].as_str(),
            Some(
                "inherited-applied.ecore"
                    | "closed-parents.ecore"
                    | "crossed-scalar.ecore"
                    | "crossed-scalar-opposites.ecore"
            )
        );
        if inherited {
            let schema = &document.package().schema;
            let projections: Vec<_> = schema
                .declarations
                .iter()
                .filter(|(_, declaration)| declaration.name == "Box")
                .map(|(key, _)| schema.instantiations[key].expression())
                .collect();
            assert_eq!(projections.len(), 3);
            assert_eq!(
                projections
                    .iter()
                    .filter(|ty| matches!(ty, Type::Classifier { raw: true, .. }))
                    .count(),
                1
            );
        }
        if observations["metamodel"] == "closed-parents.ecore" {
            let schema = &document.package().schema;
            let root = schema.language_class_key("Model").unwrap();
            let string_box = schema.language_class_key("StringBox").unwrap();
            let integer_box = schema.language_class_key("IntBox").unwrap();
            assert!(
                schema
                    .reference_conforms(root, "strings", string_box)
                    .unwrap()
            );
            assert!(
                schema
                    .reference_conforms(root, "integers", integer_box)
                    .unwrap()
            );
            assert!(
                !schema
                    .reference_conforms(root, "strings", integer_box)
                    .unwrap()
            );
            assert!(
                !schema
                    .reference_conforms(root, "integers", string_box)
                    .unwrap()
            );
        }
        let serializer = CanonicalSerializer::new_shared(
            document.clone(),
            EvaluationLimits::workbench(),
            SerializationLimits::default(),
        );
        for case in observations["cases"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let sources = [Source {
                uri: "memory:applied-opaque.model".into(),
                text: text.into(),
            }];
            let limits = EvaluationLimits::workbench();
            let analysis = document
                .analyze_sources_with_string_rules(
                    &sources,
                    limits,
                    &mut DocumentServices {
                        conversions: Some(&registry),
                        ..Default::default()
                    },
                    &adapter,
                )
                .unwrap();
            let issues: Vec<_> = analysis.snapshots[0]
                .syntax_issues()
                .iter()
                .map(|issue| {
                    json!({
                        "message": issue.message,
                        "utf16_start": issue.range.start,
                        "utf16_end": issue.range.end,
                    })
                })
                .collect();
            assert_eq!(json!(issues), case["syntax_diagnostics"], "{text}");
            let linking = case["link_diagnostics"].as_array();
            let mut expected_model = case["model"].clone();
            let mut unresolved_spelling = None;
            if let Some(linking) = linking {
                let spans: Vec<_> = analysis
                    .diagnostics
                    .iter()
                    .map(|issue| {
                        assert!(
                            issue.message.starts_with("Unresolved reference "),
                            "{issue:?}"
                        );
                        json!({
                            "utf16_start": text[..issue.start].encode_utf16().count(),
                            "utf16_end": text[..issue.end].encode_utf16().count(),
                        })
                    })
                    .collect();
                assert_eq!(&spans, linking, "{text}");
                let target = &mut expected_model[0]["values"]["target"];
                let references = &analysis.snapshots[0].parse_stage().references;
                assert_eq!(references.len(), usize::from(!target.is_null()), "{text}");
                if let Some(reference) = references.first() {
                    assert!(reference.active);
                    assert_eq!(reference.field, "target");
                    assert_eq!(reference.spelling, text[reference.start..reference.end]);
                    if target["external"].is_string() {
                        unresolved_spelling = Some(format!("?{}", reference.spelling));
                        *target = Value::Null;
                    }
                }
            }
            assert_eq!(
                analysis.valid_model.is_some(),
                case["accepted"] == true && linking.is_none_or(Vec::is_empty),
                "{text}"
            );
            if (observations["grammar"] == "audit.CrossedGenericParents.xtext"
                || (observations["family"] == "crossed-scalar"
                    && observations["grammar"] != "audit.ClosedScalarOpposites.xtext"))
                && case["model"].as_array().unwrap().len() > 1
            {
                let model = &analysis.valid_model.as_ref().unwrap().model;
                let store = intersect_model::core::storage::ModelView::new(model).unwrap();
                let detached = intersect_model::core::storage::validate_with_conversions(
                    &store,
                    &document.package().schema,
                    &registry,
                );
                assert!(
                    detached
                        .unwrap_err()
                        .starts_with("Reference type mismatch ")
                );
            }
            if observations["grammar"] == "audit.ClosedScalarOpposites.xtext" {
                let model = &analysis.valid_model.as_ref().unwrap().model;
                let store = intersect_model::core::storage::ModelView::new(model).unwrap();
                intersect_model::core::storage::validate_with_conversions(
                    &store,
                    &document.package().schema,
                    &registry,
                )
                .unwrap();
            }
            if let Some(result) = &analysis.valid_model
                && expected_model[0]["values"]["label"]
                    .as_array()
                    .is_some_and(|values| values.contains(&Value::Null))
            {
                let mut edited = result.model.clone();
                let object = &result.model.elements[0];
                assert!(
                    edited
                        .edit_with_conversions(
                            &document.package().schema,
                            &[(
                                object.id.clone(),
                                "label".into(),
                                object.values["label"].clone()
                            )],
                            &registry,
                        )
                        .is_err(),
                    "{text}"
                );
                assert_eq!(edited, result.model, "{text}");
            }
            check_compact_evaluation(
                document.package(),
                &sources[0],
                &registry,
                &adapter,
                analysis.valid_model.as_ref(),
                (observations["metamodel"] == "applied-list.ecore"
                    || observations["nested_application"] == true)
                    .then_some(&case["syntax_diagnostics"]),
            );
            if linking.is_none()
                && observations["metamodel"] != "applied-list.ecore"
                && let Some(valid) = &analysis.valid_model
                && (observations["nested_application"] != true
                    || !observations["canonical_outputs"][text].is_null())
            {
                check_canonical_output(
                    &serializer,
                    &registry,
                    &adapter,
                    &valid.model,
                    text,
                    &observations["canonical_outputs"][text],
                );
            }
            let schema = &document.package().schema;
            let mut graph =
                if let Some(result) = analysis.valid_model {
                    project_generated_graph(
                        schema,
                        result.model.elements.iter().map(|object| {
                            (object.id.as_str(), object.class.as_str(), &object.values)
                        }),
                    )
                } else {
                    let result = analysis.recovered.unwrap();
                    let values: Vec<_> = result
                        .objects
                        .iter()
                        .map(|object| {
                            let mut values = object.values().clone();
                            if let Some(spelling) = &unresolved_spelling {
                                assert_eq!(values["target"], *spelling, "{text}");
                                values.insert("target".into(), Value::Null);
                            }
                            values
                        })
                        .collect();
                    project_generated_graph(
                        schema,
                        result
                            .objects
                            .iter()
                            .zip(&values)
                            .map(|(object, values)| (object.id(), object.class(), values)),
                    )
                };
            let direct = [("label", &string.0), ("count", &integer.0)];
            let string_box = [("value", &string.0)];
            let integer_box = [("value", &integer.0)];
            if !inherited {
                assert_eq!(graph.len(), 1, "{text}");
            }
            for object in &mut graph {
                let fields = if inherited {
                    match object["class"]
                        .as_str()
                        .unwrap()
                        .rsplit_once("#//")
                        .unwrap()
                        .1
                    {
                        "Model" => continue,
                        "StringBox" => string_box.as_slice(),
                        "IntBox" => integer_box.as_slice(),
                        class => panic!("Unexpected class {class}"),
                    }
                } else {
                    direct.as_slice()
                };
                for &(feature, provider) in fields {
                    let values = match &mut object["values"][feature] {
                        Value::Array(values) => values.as_mut_slice(),
                        value => std::slice::from_mut(value),
                    };
                    for value in values.iter_mut().filter(|value| !value.is_null()) {
                        assert_eq!(value["kind"], "converted_application_v1", "{text}");
                        assert_eq!(value["application"], json!(provider.application), "{text}");
                        assert_eq!(
                            value["converted"]["provider"],
                            json!(provider.conversion.provider),
                            "{text}"
                        );
                        *value = value["converted"]["value"].take();
                    }
                }
            }
            assert_eq!(json!(graph), expected_model, "{text}");
        }
    }

    struct Rules<'a, 'providers> {
        datatype: &'a DeclarationId,
        declarations: BTreeMap<String, SourceSpan>,
        calls: Cell<usize>,
        adapter: XtextOpaqueDefaults<'a, 'providers>,
        empty_identifier: Option<&'static str>,
    }
    impl StringRuleConversion for Rules<'_, '_> {
        fn convert(
            &self,
            _: &Grammar,
            _: &str,
            _: &str,
            _: &mut QueryBudget,
        ) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn nominal_rule_spelling(
            &self,
            grammar: &Grammar,
            rule: &str,
            datatype: &DeclarationId,
            spelling: &str,
            budget: &mut QueryBudget,
        ) -> Result<Option<String>, String> {
            if datatype != self.datatype
                || self.declarations.get(rule) != grammar.declaration_sources.get(rule)
            {
                return Err("Unexpected rule or datatype declaration".into());
            }
            self.calls.set(self.calls.get() + 1);
            if rule == "ID"
                && spelling.is_empty()
                && let Some(value) = self.empty_identifier
            {
                budget.charge()?;
                return Ok(Some(json!(value).to_string()));
            }
            self.adapter
                .nominal_rule_spelling(grammar, rule, datatype, spelling, budget)
        }
    }

    let mut rows: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/rule-scoped-observations.json"
    ))
    .unwrap();
    assert_eq!(rows.len(), 2);
    let [nullable]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/nullable-rule-scoped-observations.json"
    ))
    .unwrap();
    rows.push(nullable);
    let [parameterized]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/parameterized-default-observations.json"
    ))
    .unwrap();
    rows.push(parameterized);
    let applied: [Value; 3] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/applied-default-observations.json"
    ))
    .unwrap();
    rows.extend(applied);
    let [list]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/applied-list-observations.json"
    ))
    .unwrap();
    rows.push(list);
    let nested: [Value; 7] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/nested-applied-observations.json"
    ))
    .unwrap();
    assert_eq!(
        nested
            .iter()
            .map(|row| row["cases"].as_array().unwrap().len())
            .sum::<usize>(),
        66
    );
    rows.extend(nested);
    let forwarded: [Value; 4] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/nested-applied-forwarded-observations.json"
    ))
    .unwrap();
    assert_eq!(
        forwarded
            .iter()
            .map(|row| row["cases"].as_array().unwrap().len())
            .sum::<usize>(),
        64
    );
    rows.extend(forwarded);
    let inherited: [Value; 2] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/inherited-applied-observations.json"
    ))
    .unwrap();
    assert_eq!(
        inherited
            .iter()
            .map(|row| row["cases"].as_array().unwrap().len())
            .sum::<usize>(),
        16
    );
    rows.extend(inherited);
    let [explicit_box]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/explicit-box-observations.json"
    ))
    .unwrap();
    assert_eq!(explicit_box["cases"].as_array().unwrap().len(), 8);
    rows.push(explicit_box);

    let [closed]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/closed-parent-observations.json"
    ))
    .unwrap();
    assert_eq!(closed["cases"].as_array().unwrap().len(), 3);
    rows.push(closed);
    let [crossed]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/crossed-parent-observations.json"
    ))
    .unwrap();
    rows.push(crossed);
    let [scalar]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/crossed-scalar-observations.json"
    ))
    .unwrap();
    assert_eq!(scalar["cases"].as_array().unwrap().len(), 5);
    rows.push(scalar);
    for fixture in [
        include_str!("../../../fixtures/xtext/opaque-datatype-text/crossed-link-observations.json"),
        include_str!("../../../fixtures/xtext/opaque-datatype-text/closed-links-observations.json"),
    ] {
        let [row]: [Value; 1] = serde_json::from_str(fixture).unwrap();
        assert_eq!(row["cases"].as_array().unwrap().len(), 4);
        rows.push(row);
    }

    for fixture in [
        include_str!(
            "../../../fixtures/xtext/opaque-datatype-text/closed-scalar-opposite-observations.json"
        ),
        include_str!(
            "../../../fixtures/xtext/opaque-datatype-text/crossed-scalar-opposite-observations.json"
        ),
    ] {
        let [row]: [Value; 1] = serde_json::from_str(fixture).unwrap();
        rows.push(row);
    }

    if applied_null_members {
        let [fragment]: [Value; 1] = serde_json::from_str(include_str!(
            "../../../fixtures/xtext/opaque-datatype-text/applied-fragment-observations.json"
        ))
        .unwrap();
        rows.push(fragment);
    }
    let references: [Value; 2] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/applied-reference-observations.json"
    ))
    .unwrap();
    rows.extend(references);
    let [root]: [Value; 1] = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/applied-root-observations.json"
    ))
    .unwrap();
    rows.push(root);
    for row in rows {
        let metamodel = row["metamodel"].as_str().unwrap();
        let applied = matches!(
            metamodel,
            "applied-opaque.ecore"
                | "applied-reference.ecore"
                | "applied-list.ecore"
                | "nested-applied-opaque.ecore"
                | "nested-applied-list.ecore"
                | "inherited-applied.ecore"
                | "closed-parents.ecore"
                | "crossed-links.ecore"
                | "crossed-scalar.ecore"
                | "crossed-scalar-opposites.ecore"
        );
        let model = DefinitionSource::new(
            "memory:rule-scoped-opaque.ecore",
            SourceKind::Ecore,
            match metamodel {
                "applied-opaque.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/applied-opaque.ecore"
                ),
                "applied-list.ecore" => {
                    include_str!("../../../fixtures/xtext/opaque-datatype-text/applied-list.ecore")
                }
                "nested-applied-opaque.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/nested-applied-opaque.ecore"
                ),
                "nested-applied-list.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/nested-applied-list.ecore"
                ),
                "crossed-scalar.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/crossed-scalar.ecore"
                ),
                "crossed-scalar-opposites.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/crossed-scalar-opposites.ecore"
                ),
                "crossed-links.ecore" => {
                    include_str!("../../../fixtures/xtext/opaque-datatype-text/crossed-links.ecore")
                }
                "closed-parents.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/closed-parents.ecore"
                ),
                "inherited-applied.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/inherited-applied.ecore"
                ),
                "applied-reference.ecore" => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/applied-reference.ecore"
                ),
                _ => include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/rule-scoped-opaque.ecore"
                ),
            },
        );
        let uri = format!("memory:{}", row["grammar"].as_str().unwrap());
        let specialized = uri.ends_with("ParameterizedOpaqueDefaults.xtext");
        let mut source =
            DefinitionSource::new(&uri, SourceKind::Xtext, row["source"].as_str().unwrap());
        source.dependencies.push(model.id.clone());
        let migrated = intersect_model::migration::migrate_ecore_bundle_with_limits(
            DefinitionBundle {
                version: 1,
                sources: vec![model.clone(), source],
                namespaces: vec![NamespaceBinding {
                    source: model.id.clone(),
                    namespace: "urn:intersect:xtext:mini-kerml:terminal-spellings:1".into(),
                }],
            },
            &[(model.id, "memory:rule-scoped-opaque.rcore".into())].into(),
            Default::default(),
        )
        .unwrap()
        .converted
        .unwrap();
        let source_id = |uri: &str| {
            migrated
                .sources
                .iter()
                .find(|source| source.id.uri == uri)
                .unwrap()
                .id
                .clone()
        };
        let datatype = ResourceSet::new(&migrated)
            .unwrap()
            .resolve(&source_id("memory:rule-scoped-opaque.rcore"), "#//Opaque")
            .unwrap();
        let declaration = import_datatype_bundle(&migrated, &datatype).unwrap();
        let request = intersect_text::inference::InferenceRequest {
            version: 1,
            grammar: source_id(&uri),
            bundle: migrated,
        };
        if applied {
            let cases = row["cases"].as_array().unwrap();
            if row["nested_application"] != true {
                assert_eq!(
                    cases.len(),
                    match metamodel {
                        _ if row["generator_failure"].is_string() => 0,
                        "applied-opaque.ecore" => 6,
                        "applied-list.ecore" if uri.ends_with("AppliedOpaqueFragment.xtext") => 14,
                        "applied-list.ecore" => 63,
                        _ if row["generation_error"].is_string() => 0,
                        _ => 9,
                    }
                );
            }
            check_applied_defaults(request, &declaration, &row);
            continue;
        }
        let provider = Provider(ConversionContract {
            datatype,
            provider: ProviderId {
                name: "fixture.opaque-json".into(),
                version: "1".into(),
            },
            serializable: true,
            declarations: vec![],
            members: vec![],
        });
        let mut registry = ConversionRegistry::default();
        registry.register(&declaration, &provider).unwrap();
        let package = request
            .compile_with_selected_profile(
                Default::default(),
                Some(Profile::NativeV82),
                &[],
                Some(&registry),
                None,
            )
            .unwrap()
            .into_package();
        let mut serialized = json!(package);
        if specialized {
            let mut removed = 0;
            for rule in serialized["grammar"]["rules"]
                .as_object_mut()
                .unwrap()
                .values_mut()
            {
                if rule
                    .as_object_mut()
                    .unwrap()
                    .remove("specialized_converter")
                    .is_some()
                {
                    removed += 1;
                }
            }
            assert_eq!(removed, 3);
        }
        let restored: Package = serde_json::from_value(serialized).unwrap();
        let document = DocumentLanguage::prepare_with_context(
            &restored,
            &[],
            Some(&registry),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap();
        let document = Arc::new(document);
        let grammar = document.package().grammar.as_ref().unwrap();
        let serializer = CanonicalSerializer::new_shared(
            document.clone(),
            EvaluationLimits::workbench(),
            SerializationLimits::default(),
        );
        let mut rules = Rules {
            datatype: &provider.0.datatype,
            declarations: grammar.declaration_sources.clone(),
            calls: Cell::new(0),
            adapter: XtextOpaqueDefaults::new(document.package(), &registry).unwrap(),
            empty_identifier: None,
        };
        let mut changed_grammar = grammar.clone();
        let identifier = if specialized {
            use intersect_text::grammar::StandardDatatypeConverter;
            changed_grammar
                .rules
                .iter()
                .find(|(_, rule)| {
                    rule.specialized_converter == Some(StandardDatatypeConverter::Identifier)
                })
                .unwrap()
                .0
                .clone()
        } else {
            "ID".into()
        };
        changed_grammar
            .declaration_sources
            .get_mut(&identifier)
            .unwrap()
            .start += 1;
        let mut budget = QueryBudget::new(1);
        assert_eq!(
            rules.adapter.nominal_rule_spelling(
                &changed_grammar,
                &identifier,
                rules.datatype,
                "42",
                &mut budget,
            ),
            Ok(None)
        );
        assert_eq!(budget.reads, 0);
        if uri.ends_with("Parser.xtext") {
            let plain = document
                .analyze_sources_with_services(
                    &[Source {
                        uri: "memory:rule-scoped-opaque.model".into(),
                        text: "root id 42 number 42".into(),
                    }],
                    EvaluationLimits::workbench(),
                    &mut DocumentServices {
                        conversions: Some(&registry),
                        ..Default::default()
                    },
                )
                .unwrap();
            assert_eq!(
                plain.valid_model.unwrap().model.elements[0].values["label"]["value"],
                42
            );

            use intersect_text::source_edit::SourceEditContext;
            let limits = EvaluationLimits::workbench();
            let [edit_observation]: [Value; 1] = serde_json::from_str(include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/preserving-edit-observations.json"
            ))
            .unwrap();
            assert_eq!(edit_observation["source"], row["source"]);
            let before = &edit_observation["cases"][0];
            let after = &edit_observation["cases"][1];
            let baseline = Source {
                uri: "memory:rule-scoped-edit.model".into(),
                text: before["text"].as_str().unwrap().into(),
            };
            let mut context = SourceEditContext::new_with_string_rules(
                DocumentServices {
                    conversions: Some(&registry),
                    ..Default::default()
                },
                &rules,
            );
            let mut session = SourceEditSession::new_with_context(
                Arc::clone(&document),
                std::slice::from_ref(&baseline),
                limits,
                &mut context,
            )
            .unwrap();
            let checkpoint = session.checkpoint();
            let modeled = |model: &intersect_model::core::model::Model| {
                let fields = &model.elements[0].values;
                json!({"label": fields["label"]["value"], "count": fields["count"]["value"], "text": fields["text"]})
            };
            assert_eq!(modeled(session.model()), before["model"][0]["values"]);
            let mut candidate = session.model().clone();
            candidate.elements[0].values.get_mut("label").unwrap()["value"] =
                after["model"][0]["values"]["label"].clone();
            let spelling = |value: TerminalSpelling<'_>| match value.terminal {
                "ID" => Ok(value.value["value"].as_str().unwrap().into()),
                "INT" => Ok(value.value["value"].to_string()),
                _ => intersect_text::serialization::default_spelling(document.package(), value),
            };
            assert!(
                session
                    .plan_with_context(
                        &candidate,
                        SerializationLimits::default(),
                        &mut context,
                        |value| if value.terminal == "ID" {
                            Ok("42".into())
                        } else {
                            spelling(value)
                        },
                    )
                    .is_err(),
            );
            let proposal = session
                .plan_with_context(
                    &candidate,
                    SerializationLimits::default(),
                    &mut context,
                    spelling,
                )
                .unwrap();
            let patches = session.adopt(proposal).unwrap();
            assert_eq!(patches.len(), 1);
            assert_eq!(patches[0].original, "42");
            assert_eq!(patches[0].replacement, "٤２");
            assert_eq!(session.sources()[0].text, after["text"].as_str().unwrap());
            assert_eq!(modeled(session.model()), after["model"][0]["values"]);
            assert_eq!(
                session.model().elements[0].values,
                candidate.elements[0].values
            );
            let restore = session
                .plan_restore_with_context(&checkpoint, &mut context)
                .unwrap();
            session.adopt(restore).unwrap();
            let [restored_source] = session.sources() else {
                panic!("Expected one restored source");
            };
            assert_eq!(restored_source.uri, baseline.uri);
            assert_eq!(restored_source.text, baseline.text);
            assert_eq!(modeled(session.model()), before["model"][0]["values"]);
        }
        let cases = row["cases"].as_array().unwrap();
        let empty_calls = if uri.ends_with("NullableRuleScopedOpaque.xtext") {
            assert_eq!(cases.len(), 6);
            &[0, 1, 1, 2, 0, 1][..]
        } else {
            assert_eq!(cases.len(), if specialized { 9 } else { 17 });
            &[][..]
        };
        for (index, case) in cases.iter().enumerate() {
            let text = case["text"].as_str().unwrap();
            let sources = [Source {
                uri: "memory:rule-scoped-opaque.model".into(),
                text: text.into(),
            }];
            rules.calls.set(0);
            let outcome = document
                .analyze_sources_with_string_rules(
                    &sources,
                    EvaluationLimits::workbench(),
                    &mut DocumentServices {
                        conversions: Some(&registry),
                        ..Default::default()
                    },
                    &rules,
                )
                .unwrap();
            let issues = outcome.snapshots[0].syntax_issues();
            let expected = case["syntax_diagnostics"].as_array().unwrap();
            assert_eq!(issues.len(), expected.len(), "{uri}: {text}: {issues:?}");
            for (issue, expected) in issues.iter().zip(expected) {
                assert_eq!(json!(issue.message), expected["message"]);
                assert_eq!(
                    json!([issue.range.start, issue.range.end]),
                    json!([expected["utf16_start"], expected["utf16_end"]]),
                );
            }
            assert_eq!(json!(outcome.valid_model.is_some()), case["accepted"]);
            check_compact_evaluation(
                document.package(),
                &sources[0],
                &registry,
                &rules.adapter,
                outcome.valid_model.as_ref(),
                None,
            );
            if let Some(valid) = &outcome.valid_model {
                check_canonical_output(
                    &serializer,
                    &registry,
                    &rules.adapter,
                    &valid.model,
                    text,
                    &row["canonical_outputs"][text],
                );
            }
            let mut graph =
                if let Some(result) = outcome.valid_model {
                    project_generated_graph(
                        &restored.schema,
                        result.model.elements.iter().map(|object| {
                            (object.id.as_str(), object.class.as_str(), &object.values)
                        }),
                    )
                } else {
                    let result = outcome.recovered.unwrap();
                    project_generated_graph(
                        &restored.schema,
                        result
                            .objects
                            .iter()
                            .map(|object| (object.id(), object.class(), object.values())),
                    )
                };
            let mut committed = empty_calls.get(index).copied().unwrap_or(0)
                + expected
                    .iter()
                    .filter(|issue| issue["utf16_start"] != issue["utf16_end"])
                    .count();
            for name in ["label", "count"] {
                let attribute = &mut graph[0]["values"][name];
                if !attribute.is_null() {
                    assert_eq!(attribute["kind"], "converted");
                    assert_eq!(attribute["provider"], json!(provider.0.provider));
                    *attribute = attribute["value"].take();
                    committed += 1;
                }
            }
            assert_eq!(rules.calls.get(), committed, "{uri}: {text}");
            assert_eq!(json!(graph), case["model"], "{uri}: {text}");
        }
        if !empty_calls.is_empty() {
            rules.empty_identifier = Some("provided");
            let outcome = document
                .analyze_sources_with_string_rules(
                    &[Source {
                        uri: "memory:rule-scoped-opaque.model".into(),
                        text: "root id".into(),
                    }],
                    EvaluationLimits::workbench(),
                    &mut DocumentServices {
                        conversions: Some(&registry),
                        ..Default::default()
                    },
                    &rules,
                )
                .unwrap();
            let stored = outcome.valid_model.unwrap();
            let label = &stored.model.elements[0].values["label"];
            assert_eq!(label["provider"], json!(provider.0.provider));
            assert_eq!(label["value"], "provided");
        }
    }
}

fn check_opaque_terminals_with_explicit_providers() {
    use intersect_model::definitions::{
        bundle::NamespaceBinding, compiler::import_datatype_bundle, conversion::ConversionRegistry,
        resources::ResourceSet, scalars::Builtin,
    };
    use intersect_text::{document::DocumentServices, rule_conversion::XtextOpaqueDefaults};
    use serde_json::Value;

    struct TerminalProvider<'a> {
        contract: ConversionContract,
        rule: &'a str,
    }
    impl ConversionProvider for TerminalProvider<'_> {
        fn contract(&self) -> &ConversionContract {
            &self.contract
        }

        fn parse(&self, text: &str) -> Result<Value, String> {
            match self.rule {
                "ID" => Ok(json!(text.strip_prefix('^').unwrap_or(text))),
                "STRING" => text
                    .strip_prefix('"')
                    .and_then(|text| text.strip_suffix('"'))
                    .map(|text| json!(text))
                    .ok_or_else(|| "Expected a quoted word".into()),
                "INT" => Builtin::EInt.parse(text),
                _ => unreachable!(),
            }
        }

        fn format(&self, value: &Value) -> Result<String, String> {
            self.validate(value)?;
            Ok(match self.rule {
                "ID" => format!("^{}", value.as_str().unwrap()),
                "STRING" => format!("\"{}\"", value.as_str().unwrap()),
                "INT" => value.to_string(),
                _ => unreachable!(),
            })
        }

        fn validate(&self, value: &Value) -> Result<(), String> {
            if self.rule == "INT" {
                Builtin::EInt.validate(value)
            } else {
                Builtin::EString.validate(value)
            }
        }

        fn default_value(&self) -> Result<Option<Value>, String> {
            Ok(None)
        }
    }

    let rows: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/opaque-datatype-text/named-terminal-observations.json"
    ))
    .unwrap();
    let mut compared = 0;
    for (row, rule) in rows
        .iter()
        .filter_map(|row| Some((row, row["default_converter"].as_str()?)))
    {
        let model = DefinitionSource::new(
            "memory:named-terminal.ecore",
            SourceKind::Ecore,
            include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/serializable-opaque-stored.ecore"
            ),
        );
        let mut source = DefinitionSource::new(
            format!("memory:{}", row["grammar"].as_str().unwrap()),
            SourceKind::Xtext,
            row["source"].as_str().unwrap(),
        );
        source.dependencies.push(model.id.clone());
        let bundle = DefinitionBundle {
            version: 1,
            sources: vec![model.clone(), source.clone()],
            namespaces: vec![NamespaceBinding {
                source: model.id.clone(),
                namespace: "urn:intersect:xtext:mini-kerml:terminal-spellings:1".into(),
            }],
        };
        let bundle = intersect_model::migration::migrate_ecore_bundle_with_limits(
            bundle,
            &[(model.id, "memory:named-terminal.rcore".into())].into(),
            Default::default(),
        )
        .unwrap()
        .converted
        .unwrap();
        let model = &bundle
            .sources
            .iter()
            .find(|item| item.id.uri == "memory:named-terminal.rcore")
            .unwrap()
            .id;
        let grammar = bundle
            .sources
            .iter()
            .find(|item| item.id.uri == source.id.uri)
            .unwrap()
            .id
            .clone();
        let datatype = ResourceSet::new(&bundle)
            .unwrap()
            .resolve(model, "#//Opaque")
            .unwrap();
        let declaration = import_datatype_bundle(&bundle, &datatype).unwrap();
        let provider = TerminalProvider {
            contract: ConversionContract {
                datatype,
                provider: ProviderId {
                    name: format!("fixture.xtext.opaque-{rule}"),
                    version: "1".into(),
                },
                serializable: true,
                declarations: vec![],
                members: vec![],
            },
            rule,
        };
        let mut conversions = ConversionRegistry::default();
        conversions.register(&declaration, &provider).unwrap();
        let package = intersect_text::inference::InferenceRequest {
            version: 1,
            grammar,
            bundle,
        }
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            Some(&conversions),
            None,
        )
        .unwrap()
        .into_package();
        let adapter = XtextOpaqueDefaults::new(&package, &conversions).unwrap();
        let document = DocumentLanguage::prepare_with_context(
            &package,
            &[],
            Some(&conversions),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap();
        for case in row["cases"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let sources = [Source {
                uri: "memory:named-terminal.model".into(),
                text: text.into(),
            }];
            let result = intersect_text::evaluate_with_conversions(
                &package,
                &sources,
                EvaluationLimits::workbench(),
                &conversions,
            );
            assert_eq!(case["accepted"], true);
            assert!(
                result.diagnostics.is_empty(),
                "{rule} {text}: {:?}",
                result.diagnostics
            );
            let mut graph = project_generated_graph(
                &package.schema,
                result
                    .model
                    .elements
                    .iter()
                    .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
            );
            let adapted = document
                .analyze_sources_with_string_rules(
                    &sources,
                    EvaluationLimits::workbench(),
                    &mut DocumentServices {
                        conversions: Some(&conversions),
                        ..Default::default()
                    },
                    &adapter,
                )
                .unwrap();
            let adapted = adapted.valid_model.unwrap_or_else(|| {
                panic!("{rule} {text}: {:?}", adapted.snapshots[0].syntax_issues())
            });
            assert_eq!(
                project_generated_graph(
                    &package.schema,
                    adapted.model.elements.iter().map(|object| (
                        object.id.as_str(),
                        object.class.as_str(),
                        &object.values
                    )),
                ),
                graph,
                "{rule} {text}",
            );
            assert_eq!(graph.len(), 1, "{rule} {text}");
            let payload = &mut graph[0]["values"]["payload"];
            if !payload.is_null() {
                assert_eq!(payload["kind"], "converted");
                assert_eq!(payload["provider"], json!(provider.contract.provider));
                *payload = payload["value"].take();
            }
            assert_eq!(json!(graph), case["model"], "{rule} {text}");
            compared += 1;
        }
    }
    assert_eq!(compared, 12);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_qualified_names_distinguish_same_named_ancestors() {
    let mut observations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/terminal-overrides/qualified-name-collision-observations.json"
    ))
    .unwrap();
    for grammar in &mut observations {
        let Some(keyword) = grammar["generated_binding"]["keyword"].as_str() else {
            continue;
        };
        // The emitted call names an exact declaration whose only token is the
        // recorded keyword. The Java helper classes share a simple name.
        let cases = json!([{
            "text": format!("root {keyword}"), "accepted": true,
            "model": [{
                "class": "urn:intersect:xtext:mini-kerml:terminal-spellings:1#//Model",
                "values": {"name": keyword, "members": []},
            }],
            "syntax_diagnostics": [],
        }]);
        grammar.as_object_mut().unwrap().remove("javac_failure");
        grammar["cases"] = cases;
        grammar["replay_retained_sources"] = true.into();
    }
    check_generated_models(&serde_json::to_string(&observations).unwrap(), 10, 8, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_qualified_parser_calls_follow_the_declared_ancestor() {
    let escaped = include_str!(
        "../../../fixtures/xtext/grammar-admission/escaped-composition-observations.json"
    );
    let shadowed = include_str!(
        "../../../fixtures/xtext/terminal-overrides/shadowed-terminal-diagnostic-observations.json"
    );
    for (observations, grammars, inputs) in [(escaped, 6, 34), (shadowed, 5, 26)] {
        check_generated_models_with_unbounded(observations, grammars, inputs, true, true);
        let mut inferred: Vec<serde_json::Value> = serde_json::from_str(observations).unwrap();
        for grammar in &mut inferred {
            grammar["inference"] = true.into();
        }
        check_generated_models_with_unbounded(
            &serde_json::to_string(&inferred).unwrap(),
            grammars,
            inputs,
            true,
            true,
        );
    }
    check_generated_models_with_unbounded(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/inherited-argument-observations.json"
        ),
        17,
        104,
        true,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-overrides/qualified-parser-observations.json"
        ),
        2,
        10,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-overrides/transitive-qualified-observations.json"
        ),
        6,
        20,
        true,
    );
    let shorthand = include_str!(
        "../../../fixtures/xtext/terminal-overrides/shorthand-super-observations.json"
    );
    let rows: Vec<serde_json::Value> = serde_json::from_str(shorthand).unwrap();
    assert_eq!(
        rows[2]["source"],
        include_str!("../../../fixtures/xtext/terminal-overrides/ShorthandSuperScope.xtext")
    );
    check_generated_models(shorthand, 3, 12, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_grouped_cross_references_match_generated_xtext_models() {
    let mixed = include_str!(
        "../../../fixtures/xtext/grammar-admission/grouped-cross-reference-linking-observations.json"
    );
    check_generated_models(mixed, 4, 0, true);
    let mut inferred: Vec<serde_json::Value> = serde_json::from_str(mixed).unwrap();
    for grammar in &mut inferred {
        grammar["inference"] = true.into();
    }
    check_generated_models(&serde_json::to_string(&inferred).unwrap(), 4, 0, true);
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-references/alternative-admission-observations.json"
        ),
        5,
        3,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-references/grouped-observations.json"),
        5,
        14,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/reference-recovery-observations.json"
        ),
        8,
        102,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_implicit_cross_references_use_an_authored_id() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-references/implicit-observations.json"),
        8,
        4,
        true,
    );
    let local = include_str!(
        "../../../fixtures/xtext/terminal-references/local-reference-scope-observations.json"
    );
    let rows: Vec<serde_json::Value> = serde_json::from_str(local).unwrap();
    assert_eq!(
        rows[0]["source"],
        include_str!("../../../fixtures/xtext/terminal-references/LocalReferenceScope.xtext")
    );
    check_generated_models(local, 1, 6, true);
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_explicit_cross_references_validate_the_selected_spelling_rule() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/terminal-references/explicit-observations.json"),
        8,
        4,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_scalar_lists_honor_authored_uniqueness() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/scalar-collections/observations.json"),
        3,
        12,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/scalar-collections/conversion-recovery-observations.json"
        ),
        3,
        12,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_repeated_reference_occurrences_match_the_resolved_xtext_graph() {
    use serde_json::Value;

    const GRAMMAR: &str = include_str!(
        "../../../fixtures/xtext/imported-assignment-v66/inputs/imported_refs_default_true/audit.ImportedUnique.xtext"
    );
    let observations: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/imported-assignment-v66/validation-addendum-v2/record.json"
    ))
    .unwrap();
    let mut compared = 0;
    let mut invalid = 0;
    let mut published_repetitions = 0;
    for observed in observations {
        let ecore = match observed["id"].as_str().unwrap() {
            "imported_refs_default_true" => include_str!(
                "../../../fixtures/xtext/imported-assignment-v66/inputs/imported_refs_default_true/imported.ecore"
            ),
            "imported_refs_explicit_true" => include_str!(
                "../../../fixtures/xtext/imported-assignment-v66/inputs/imported_refs_explicit_true/imported.ecore"
            ),
            "imported_refs_explicit_false" => include_str!(
                "../../../fixtures/xtext/imported-assignment-v66/inputs/imported_refs_explicit_false/imported.ecore"
            ),
            id => panic!("Unexpected reference metamodel: {id}"),
        };
        let migrated = intersect_model::migration::migrate_ecore(
            DefinitionSource::new("memory:references.ecore", SourceKind::Ecore, ecore),
            "memory:references.rcore",
        )
        .unwrap()
        .converted
        .unwrap();
        let mut request = compilation(&migrated.text, GRAMMAR);
        request.namespace = "urn:intersect:xtext:imported-unique:1".into();
        let package = ordinary::compile(request, Profile::NativeV82).unwrap();
        let document =
            DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench())
                .unwrap();
        for case in observed["runtime"].as_array().unwrap() {
            let observation = &case["observation"];
            let source = Source {
                uri: "memory:references.model".into(),
                text: case["text"].as_str().unwrap().into(),
            };
            let analysis = document
                .analyze_sources(
                    std::slice::from_ref(&source),
                    None,
                    EvaluationLimits::workbench(),
                )
                .unwrap();
            let snapshot = &analysis.snapshots[0];
            let expected = &observation["resource"]["model_after_resolving_observation"];
            let targets = expected[0]["values"]["refs"].as_array().unwrap();
            let issues = observation["xtext_validation"]["issues"]
                .as_array()
                .unwrap();
            if let [issue] = issues.as_slice() {
                assert!(analysis.valid_model.is_none(), "{case}");
                let [diagnostic] = analysis.diagnostics.as_slice() else {
                    panic!("{case}: {:?}", analysis.diagnostics);
                };
                let start = issue["offset"].as_u64().unwrap() as usize;
                let length = issue["length"].as_u64().unwrap() as usize;
                assert_eq!(
                    (diagnostic.start, diagnostic.end),
                    (start, start + length),
                    "{case}"
                );
                let recovered = analysis.recovered.as_ref().unwrap();
                match issue["code"].as_str().unwrap() {
                    "org.eclipse.xtext.diagnostics.Diagnostic.Syntax" => {
                        let [syntax] = snapshot.syntax_issues() else {
                            panic!("{case}: {:?}", snapshot.syntax_issues());
                        };
                        assert_eq!(json!(syntax.message), issue["message"], "{case}");
                        let graph = project_generated_graph(
                            &package.schema,
                            recovered
                                .objects
                                .iter()
                                .map(|object| (object.id(), object.class(), object.values())),
                        );
                        assert_eq!(json!(graph), *expected, "{case}");
                    }
                    "org.eclipse.xtext.diagnostics.Diagnostic.Linking" => {
                        assert!(snapshot.syntax_issues().is_empty(), "{case}");
                        assert!(
                            diagnostic.message.starts_with("Unresolved reference"),
                            "{case}"
                        );
                        let [reference] = snapshot.parse_stage().references.as_slice() else {
                            panic!("{case}: {:?}", snapshot.parse_stage().references);
                        };
                        assert!(reference.active);
                        assert_eq!(reference.index, Some(0));
                        assert_eq!(reference.spelling, source.text[start..start + length]);
                        assert_eq!(targets.len(), 1);
                        assert!(targets[0]["external"].is_string());
                        let actual = recovered.objects[0].values()["refs"].as_array().unwrap();
                        assert_eq!(actual.len(), 1);
                        assert!(actual[0].as_str().unwrap().starts_with('?'));
                    }
                    code => panic!("Unexpected validation issue {code}: {case}"),
                }
                invalid += 1;
                continue;
            }
            assert!(issues.is_empty(), "{case}");
            assert_eq!(observation["emf_validation"]["severity"], 0);
            assert!(snapshot.syntax_issues().is_empty(), "{case}");
            let feature = package
                .schema
                .effective_feature("Model", "refs")
                .unwrap()
                .feature;
            assert_eq!(json!(feature.unique), observation["feature"]["unique"]);
            let repeated = targets
                .iter()
                .enumerate()
                .any(|(index, target)| targets[..index].contains(target));
            if feature.unique && repeated {
                published_repetitions += 1;
            }
            assert!(analysis.diagnostics.is_empty(), "{case}");
            let graph = project_generated_graph(
                &package.schema,
                analysis
                    .valid_model
                    .as_ref()
                    .unwrap()
                    .model
                    .elements
                    .iter()
                    .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
            );
            assert_eq!(json!(graph), *expected, "{case}");
            let direct = intersect_text::evaluate_with_limits(
                &package,
                std::slice::from_ref(&source),
                EvaluationLimits::workbench(),
            );
            assert!(direct.diagnostics.is_empty(), "{case}");
            let graph = project_generated_graph(
                &package.schema,
                direct
                    .model
                    .elements
                    .iter()
                    .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
            );
            assert_eq!(json!(graph), *expected, "{case}");
            let references = &snapshot.parse_stage().references;
            assert_eq!(references.len(), targets.len(), "{case}");
            for (index, (reference, target)) in references.iter().zip(targets).enumerate() {
                assert!(reference.active);
                assert_eq!(reference.index, Some(index));
                assert_eq!(
                    reference.spelling,
                    source.text[reference.start..reference.end]
                );
                let ordinal = target["object"].as_u64().unwrap() as usize;
                assert_eq!(
                    json!(reference.spelling),
                    expected[ordinal]["values"]["name"]
                );
            }
            compared += 1;
        }
    }
    assert_eq!((compared, invalid, published_repetitions), (12, 6, 4));
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_reports_independent_structural_and_link_issues() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/opposite-references/mixed-structure-observations.json"
        ),
        2,
        12,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_scalar_containment_replacement_matches_generated_xtext() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/opposite-references/scalar-containment-observations.json"
        ),
        1,
        6,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_opposite_references_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/opposite-references/observations.json"),
        1,
        13,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_bounded_collections_match_generated_xtext() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/scalar-collections/bounded-list-observations.json"),
        1,
        12,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_required_reference_is_a_model_validation_obligation() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/required-reference/observations.json"),
        1,
        4,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_boolean_conversions_match_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/boolean-observations.json"),
        2,
        9,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_scalar_conversion_recovery_matches_generated_xtext_models() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/scalar-recovery-observations.json"),
        6,
        25,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/keyword-recovery-observations.json"
        ),
        4,
        74,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/required-eof-recovery-observations.json"
        ),
        11,
        150,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_string_cross_references_link_with_the_partial_spelling() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/terminal-references/string-recovery-observations.json"
        ),
        2,
        10,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_custom_string_tokens_match_the_default_converter() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/custom-string-observations.json"),
        3,
        19,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/feature-set-state/quoted-string-recovery-observations.json"
        ),
        5,
        99,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/feature-set-state/unclosed-token-observations.json"),
        7,
        65,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_integer_forms_match_the_generated_converters() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/integer-forms-observations.json"),
        12,
        56,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_reference_conversion_failures_remain_linking_issues() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/link-conversion-observations.json"),
        2,
        10,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_standard_converters_preserve_nominal_values() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/nominal-standard-observations.json"),
        4,
        10,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_datatype_references_use_the_retained_spelling() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/resource-index/unordered-reference-continuation-observations.json"
        ),
        51,
        773,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/reference-node-text-observations.json"
        ),
        7,
        28,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/datatype-rules/nullable-reference-write-observations.json"
        ),
        3,
        34,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_default_linking_leaves_empty_reference_names_unresolved() {
    check_generated_models(
        include_str!("../../../fixtures/xtext/datatype-rules/empty-reference-observations.json"),
        2,
        10,
        true,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_parser_quantifiers_match_generated_xtext_models() {
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/required-nullable-call-observations.json"
        ),
        8,
        22,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/productive-first-repeat-observations.json"
        ),
        20,
        62,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/nullable-choice-first-repeat-observations.json"
        ),
        15,
        41,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/predicated-branch-first-repeat-observations.json"
        ),
        8,
        35,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/nullable-full-head-first-repeat-observations.json"
        ),
        11,
        51,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/empty-head-first-repeat-observations.json"
        ),
        16,
        49,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/empty-first-branch-and-group-observations.json"
        ),
        7,
        18,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/mixed-erased-branch-first-repeat-observations.json"
        ),
        11,
        31,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/mixed-nullable-full-branch-first-repeat-observations.json"
        ),
        7,
        30,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/nullable-full-choice-first-repeat-observations.json"
        ),
        13,
        49,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/scoped-inline-full-choice-first-repeat-observations.json"
        ),
        14,
        68,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/called-nullable-choice-shared-starter-observations.json"
        ),
        12,
        39,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/called-nullable-choice-full-predicate-observations.json"
        ),
        14,
        57,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/called-nullable-predicated-fallback-observations.json"
        ),
        10,
        42,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/called-nullable-choice-delegation-observations.json"
        ),
        12,
        39,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/called-nullable-choice-delegation-members-observations.json"
        ),
        15,
        57,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/inline-nullable-choice-repetition-observations.json"
        ),
        10,
        43,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/inline-nested-nullable-choice-repetition-observations.json"
        ),
        8,
        35,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/inline-trailing-nullable-choice-observations.json"
        ),
        7,
        30,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/explicit-trailing-nullable-choice-observations.json"
        ),
        8,
        41,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/quantified-and-prefix-trailing-first-observations.json"
        ),
        11,
        50,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/trailing-first-nullable-star-observations.json"
        ),
        8,
        31,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/trailing-first-nullable-plus-observations.json"
        ),
        8,
        31,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/earlier-nullable-first-arms-observations.json"
        ),
        14,
        39,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/earlier-quantified-first-choice-observations.json"
        ),
        8,
        27,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-earlier-quantified-first-choice-observations.json"
        ),
        7,
        27,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-quantified-follow-overlap-observations.json"
        ),
        12,
        47,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-quantified-competing-full-tie-observations.json"
        ),
        3,
        15,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-quantified-competing-prefix-tie-observations.json"
        ),
        6,
        26,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-quantified-later-unguarded-observations.json"
        ),
        9,
        24,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-quantified-guarded-follow-shadow-observations.json"
        ),
        19,
        23,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-quantified-caller-follow-shadow-observations.json"
        ),
        16,
        25,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/ordinary-quantified-predicate-placement-observations.json"
        ),
        26,
        116,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/full-repeat-called-choice-observations.json"
        ),
        20,
        128,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/full-repeat-object-choice-observations.json"
        ),
        10,
        60,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/full-repeat-forwarding-wrapper-observations.json"
        ),
        4,
        26,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/full-repeat-forwarding-suffix-observations.json"
        ),
        16,
        96,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/forwarding-suffix-chain-observations.json"
        ),
        14,
        106,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/forwarding-suffix-call-observations.json"
        ),
        35,
        151,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/nullable-optional-observations.json"
        ),
        22,
        10,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/imported-parameters/disabled-specialization-observations.json"
        ),
        5,
        3,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/emitted-parameter-observations.json"
        ),
        8,
        5,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/parser-quantifiers/emitted-rule-observations.json"),
        8,
        7,
        true,
    );
    check_generated_models(
        include_str!(
            "../../../fixtures/xtext/parser-quantifiers/repeated-rule-recovery-observations.json"
        ),
        5,
        40,
        true,
    );
    check_generated_models(
        include_str!("../../../fixtures/xtext/parser-quantifiers/observations.json"),
        14,
        79,
        true,
    );
}

fn replay_configured_archive(
    package: &Package,
    options: intersect_text::grammar::GeneratorOptions,
    check_cached_policy: bool,
) -> Package {
    use intersect_text::distribution::{self, FileDigest, PackageMetadata};

    let metadata = PackageMetadata {
        package_id: "audit.generator-options".into(),
        release: "1".into(),
        display_name: "Configured parser archive".into(),
        description: String::new(),
    };
    let requested = package.source_policy.unwrap();
    let host = Default::default();
    let mut archive = if let Some(inputs) = &package.xtext_inference {
        distribution::build_inferred_with_context(
            inputs.clone(),
            metadata.clone(),
            &[],
            None,
            requested,
            host,
        )
    } else {
        distribution::build_bundle_with_generator_options(
            package.compilation.clone().unwrap(),
            metadata.clone(),
            options,
            &[],
            None,
            requested,
            host,
        )
    }
    .unwrap();
    assert_eq!(json!(&archive.package), json!(package));
    let mut files = archive.files.clone();
    files.insert(
        "manifest.json".into(),
        serde_json::to_string(&archive.manifest).unwrap(),
    );
    let rebuilt = distribution::import_files(files).unwrap();
    assert_eq!(json!(&rebuilt.package), json!(package));
    assert_eq!(rebuilt.manifest.revision, archive.manifest.revision);

    if check_cached_policy {
        let ordinary = package.compilation.as_ref().unwrap();
        let default = distribution::build_bundle_with_source_policy(
            ordinary.clone(),
            metadata,
            Profile::NativeV82,
            requested,
            host,
        )
        .unwrap();
        assert_ne!(default.manifest.revision, archive.manifest.revision);
    }

    if package.compilation.is_some() {
        let recipe_path = &archive.manifest.definitions["configured_bundle"];
        let recipe: serde_json::Value = serde_json::from_str(&archive.files[recipe_path]).unwrap();
        assert_eq!(
            recipe["case_insensitive_keywords"],
            options.case_insensitive_keywords
        );
        assert_eq!(
            recipe
                .get("parser_backtracking")
                .and_then(serde_json::Value::as_bool),
            options.parser_backtracking.then_some(true)
        );
        assert_eq!(
            recipe
                .get("parser_lookahead")
                .and_then(serde_json::Value::as_u64),
            options.parser_lookahead.map(u64::from)
        );
    }
    if check_cached_policy
        || (package.compilation.is_some()
            && (options.parser_backtracking || options.parser_lookahead.is_some()))
    {
        let path = &archive.manifest.compiled_package;
        let mut cached: serde_json::Value = serde_json::from_str(&archive.files[path]).unwrap();
        let (option, value) = if let Some(lookahead) = options.parser_lookahead {
            ("parser_lookahead", json!(lookahead))
        } else if options.parser_backtracking {
            ("parser_backtracking", json!(true))
        } else {
            ("case_insensitive_keywords", json!(true))
        };
        assert_eq!(cached["grammar"][option], value);
        cached["grammar"].as_object_mut().unwrap().remove(option);
        let forged = serde_json::to_string(&cached).unwrap();
        *archive.manifest.files.get_mut(path).unwrap() = FileDigest::of(forged.as_bytes());
        archive.files.insert(path.clone(), forged);
        archive.files.insert(
            "manifest.json".into(),
            serde_json::to_string(&archive.manifest).unwrap(),
        );
        let error = distribution::import_files(archive.files).unwrap_err();
        assert!(
            error.contains("Archived compiled package differs"),
            "{error}"
        );
    }
    rebuilt.package
}

fn xtext_unordered_membership_failure(message: &str) -> bool {
    let Some((rule, predicate)) = message.split_once(" failed predicate: ") else {
        return false;
    };
    let Some(access) = predicate
        .strip_prefix("{getUnorderedGroupHelper().canLeave(grammarAccess.get")
        .and_then(|predicate| predicate.strip_suffix("())}?"))
    else {
        return false;
    };
    let Some((name, path)) = access.split_once("Access().getUnorderedGroup") else {
        return false;
    };
    rule.strip_prefix("rule rule")
        .is_some_and(|rule| !rule.is_empty() && !rule.contains(char::is_whitespace))
        && !name.is_empty()
        && (path.is_empty()
            || path.strip_prefix('_').is_some_and(|path| {
                path.split('_').all(|index| {
                    !index.is_empty() && index.bytes().all(|digit| digit.is_ascii_digit())
                })
            }))
}

fn check_generated_models(
    observations: &str,
    grammars: usize,
    cases: usize,
    compare_recovery: bool,
) {
    check_generated_models_with_unbounded(observations, grammars, cases, compare_recovery, false);
}

fn check_generated_models_with_unbounded(
    observations: &str,
    grammars: usize,
    cases: usize,
    compare_recovery: bool,
    compare_unbounded: bool,
) {
    use intersect_model::definitions::ecore::ParseLimits;
    use intersect_text::{
        Evaluation,
        document::DocumentServices,
        evaluate_stored_with_linking_context,
        grammar::SourceLimits,
        linking::{LinkingContext, XtextResourceScope},
    };
    use serde_json::Value;

    const NS: &str = "urn:intersect:xtext:mini-kerml:terminal-spellings:1";
    const ECORE: &str = include_str!(
        "../../../fixtures/xtext/full-generated-lexical/inputs/multichar/imported.ecore"
    );
    let observations: Vec<Value> = serde_json::from_str(observations).unwrap();
    assert_eq!(observations.len(), grammars);
    let mut case_count = 0;

    for grammar in observations {
        let source = grammar["source"].as_str().unwrap();
        let namespace = grammar["namespace"].as_str().unwrap_or(NS);
        let ecore = match grammar["metamodel"].as_str() {
            Some("DotStyle.ecore") => include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/DotStyle.ecore"
            ),
            Some("DotTerminals.ecore") => include_str!(
                "../../../fixtures/compatibility/upstream/eclipse-gef-dot/full/DotTerminals.ecore"
            ),
            None => ECORE,
            Some("ordinary-lookahead.ecore") => {
                include_str!("../../../fixtures/xtext/parser-lookahead/ordinary-lookahead.ecore")
            }
            Some("catalog.ecore") => {
                include_str!("../../../fixtures/frozen-text-catalog/catalog.ecore")
            }
            Some("ordinary-backtrack.ecore") => {
                include_str!("../../../fixtures/xtext/parser-backtracking/ordinary-backtrack.ecore")
            }
            Some("keywords.ecore") => {
                include_str!("../../../fixtures/xtext/whole-keywords/keywords.ecore")
            }
            Some("keywords-presence.ecore") => {
                include_str!("../../../fixtures/xtext/whole-keywords/keywords-presence.ecore")
            }
            Some("keyword-reference.ecore") => {
                include_str!("../../../fixtures/xtext/whole-keywords/keyword-reference.ecore")
            }
            Some("keyword-reference-many.ecore") => {
                include_str!("../../../fixtures/xtext/whole-keywords/keyword-reference-many.ecore")
            }
            Some("keyword-reference-nominal.ecore") => {
                include_str!(
                    "../../../fixtures/xtext/whole-keywords/keyword-reference-nominal.ecore"
                )
            }
            Some("unit-enum.ecore") => {
                include_str!("../../../fixtures/xtext/whole-keywords/unit-enum.ecore")
            }
            Some("alias-enum.ecore") => {
                include_str!("../../../fixtures/xtext/enum-rules/alias-enum.ecore")
            }
            Some("model.ecore") if namespace == "urn:intersect:xtext:enum-composition:1" => {
                include_str!("../../../fixtures/xtext/enum-composition/model.ecore")
            }
            Some("abstract-construction.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/abstract-construction.ecore")
            }
            Some("SharedDelimiter.ecore") => {
                include_str!("../../../fixtures/xtext/datatype-fragments/SharedDelimiter.ecore")
            }
            Some("chars.ecore") => {
                include_str!("../../../fixtures/xtext/terminal-delimiters/chars.ecore")
            }
            Some("char-and-string.ecore") => {
                include_str!("../../../fixtures/xtext/terminal-delimiters/char-and-string.ecore")
            }
            Some("nominal-chars.ecore") => {
                include_str!("../../../fixtures/xtext/terminal-delimiters/nominal-chars.ecore")
            }
            Some("nominal-chars-builtin.ecore") => include_str!(
                "../../../fixtures/xtext/terminal-delimiters/nominal-chars-builtin.ecore"
            ),
            Some("nominal-chars-nonserial.ecore") => include_str!(
                "../../../fixtures/xtext/terminal-delimiters/nominal-chars-nonserial.ecore"
            ),
            Some("paired.ecore") => {
                include_str!("../../../fixtures/xtext/scalar-assignment/paired.ecore")
            }
            Some("paired-wide.ecore") => {
                include_str!("../../../fixtures/xtext/scalar-assignment/paired-wide.ecore")
            }
            Some("exact-scalars.ecore") => {
                include_str!("../../../fixtures/xtext/scalar-assignment/exact-scalars.ecore")
            }
            Some("object.ecore") => {
                include_str!("../../../fixtures/xtext/object-scalar-assignment/object.ecore")
            }
            Some("int.ecore") => {
                include_str!("../../../fixtures/xtext/object-scalar-assignment/int.ecore")
            }
            Some("combined.ecore") => {
                include_str!("../../../fixtures/xtext/object-scalar-assignment/combined.ecore")
            }
            Some("opaque.ecore") => {
                include_str!("../../../fixtures/xtext/opaque-datatype-text/opaque.ecore")
            }
            Some("opaque-stored.ecore") => {
                include_str!("../../../fixtures/xtext/opaque-datatype-text/opaque-stored.ecore")
            }
            Some("opaque-list.ecore") => {
                include_str!("../../../fixtures/xtext/opaque-datatype-text/opaque-list.ecore")
            }
            Some("opaque-list-bounded.ecore") => {
                include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/opaque-list-bounded.ecore"
                )
            }
            Some("opaque-required-scalar.ecore") => {
                include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/opaque-required-scalar.ecore"
                )
            }
            Some("opaque-required-list.ecore") => {
                include_str!(
                    "../../../fixtures/xtext/opaque-datatype-text/opaque-required-list.ecore"
                )
            }
            Some("opaque-generics.ecore") => {
                include_str!("../../../fixtures/xtext/opaque-datatype-text/opaque-generics.ecore")
            }
            Some("serializable-opaque.ecore") => include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/serializable-opaque.ecore"
            ),
            Some("nominal-terminal-override.ecore") => include_str!(
                "../../../fixtures/xtext/terminal-overrides/nominal-terminal-override.ecore"
            ),
            Some("serializable-opaque-stored.ecore") => include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/serializable-opaque-stored.ecore"
            ),
            Some("serializable-opaque-list.ecore") => include_str!(
                "../../../fixtures/xtext/opaque-datatype-text/serializable-opaque-list.ecore"
            ),
            Some("nonserial.ecore") => {
                include_str!("../../../fixtures/xtext/nonserializable-scalars/nonserial.ecore")
            }
            Some("nominal-literals.ecore") => {
                include_str!("../../../fixtures/xtext/nominal-literals/nominal-literals.ecore")
            }
            Some("aliases.ecore") => {
                include_str!("../../../fixtures/xtext/nominal-assignment/aliases.ecore")
            }
            Some("nullable-text.ecore") => {
                include_str!("../../../fixtures/xtext/nominal-assignment/nullable-text.ecore")
            }
            Some("nullable-number.ecore") => {
                include_str!("../../../fixtures/xtext/nominal-assignment/nullable-number.ecore")
            }
            Some("primitive-number.ecore") => {
                include_str!("../../../fixtures/xtext/nominal-assignment/primitive-number.ecore")
            }
            Some("nonserializable-text.ecore") => include_str!(
                "../../../fixtures/xtext/nominal-assignment/nonserializable-text.ecore"
            ),
            Some("presence.ecore") => {
                include_str!("../../../fixtures/xtext/presence-assignment/presence.ecore")
            }
            Some("set-state.ecore") => {
                include_str!("../../../fixtures/xtext/feature-set-state/set-state.ecore")
            }
            Some("implicit-return-names.ecore") => {
                include_str!(
                    "../../../fixtures/xtext/imported-parameters/implicit-return-names.ecore"
                )
            }
            Some("nullable-Int.ecore") => {
                include_str!("../../../fixtures/xtext/feature-set-state/nullable-Int.ecore")
            }
            Some("nullable-IntegerObject.ecore") => {
                include_str!(
                    "../../../fixtures/xtext/feature-set-state/nullable-IntegerObject.ecore"
                )
            }
            Some("enum.ecore") => include_str!("../../../fixtures/xtext/datatype-rules/enum.ecore"),
            Some("empty-current.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/empty-current.ecore")
            }
            Some("rootless-capture.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/rootless-capture.ecore")
            }
            Some("rootless-capture-opposite.ecore") => include_str!(
                "../../../fixtures/xtext/resource-index/rootless-capture-opposite.ecore"
            ),
            Some("nullable-enum.ecore") => {
                include_str!("../../../fixtures/xtext/datatype-rules/nullable-enum.ecore")
            }
            Some("nullable-reference-writes.ecore") => include_str!(
                "../../../fixtures/xtext/datatype-rules/nullable-reference-writes.ecore"
            ),
            Some("local-int.ecore") => {
                include_str!("../../../fixtures/xtext/local-rule-names/local-int.ecore")
            }
            Some("local-enum.ecore") => {
                include_str!("../../../fixtures/xtext/local-rule-names/local-enum.ecore")
            }
            Some("palette.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/palette.ecore")
            }
            Some("external-palette.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/external-palette.ecore")
            }
            Some("index.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/index.ecore")
            }
            Some("narrow-scope.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/narrow-scope.ecore")
            }
            Some("resource-list.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/resource-list.ecore")
            }
            Some("resource-list-nonunique.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/resource-list-nonunique.ecore")
            }
            Some("namespace.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/namespace.ecore")
            }
            Some("nominal-names.ecore") => {
                include_str!("../../../fixtures/xtext/resource-index/nominal-names.ecore")
            }
            Some("nominal-standard.ecore") => {
                include_str!("../../../fixtures/xtext/datatype-rules/nominal-standard.ecore")
            }
            Some("collections.ecore") => {
                include_str!("../../../fixtures/xtext/scalar-collections/collections.ecore")
            }
            Some("conversion-recovery.ecore") => {
                include_str!("../../../fixtures/xtext/scalar-collections/conversion-recovery.ecore")
            }
            Some("bounded-lists.ecore") => {
                include_str!("../../../fixtures/xtext/scalar-collections/bounded-lists.ecore")
            }
            Some("opposites.ecore") => {
                include_str!("../../../fixtures/xtext/opposite-references/opposites.ecore")
            }
            Some("scalar-containment.ecore") => {
                include_str!("../../../fixtures/xtext/opposite-references/scalar-containment.ecore")
            }
            Some("mixed-structure.ecore") => {
                include_str!("../../../fixtures/xtext/opposite-references/mixed-structure.ecore")
            }
            Some("required.ecore") => {
                include_str!("../../../fixtures/xtext/required-reference/required.ecore")
            }
            Some("authored-eobject.ecore") => {
                include_str!(
                    "../../../fixtures/xtext/inferred-feature-types/authored-eobject.ecore"
                )
            }
            Some("entry-classes.ecore") => {
                include_str!("../../../fixtures/xtext/inferred-feature-types/entry-classes.ecore")
            }
            Some("scalar-recovery.ecore") => {
                include_str!("../../../fixtures/xtext/datatype-rules/scalar-recovery.ecore")
            }
            Some(name) => panic!("Missing pinned metamodel: {name}"),
        };
        let model = DefinitionSource::new("memory:datatype-model.ecore", SourceKind::Ecore, ecore);
        let mut common = standard_terminals();
        common.dependencies.push(model.id.clone());
        let mut text = DefinitionSource::new(
            format!("memory:{}", grammar["grammar"].as_str().unwrap()),
            SourceKind::Xtext,
            source,
        );
        text.dependencies = vec![model.id.clone(), common.id.clone()];
        let mut parents = Vec::new();
        if let Some(authored) = grammar["parents"].as_array() {
            let mut parent_id = common.id.clone();
            for parent in authored {
                let mut parent = DefinitionSource::new(
                    format!("memory:{}", parent["grammar"].as_str().unwrap()),
                    SourceKind::Xtext,
                    parent["source"].as_str().unwrap(),
                );
                let inherited = if grammar["independent_parents"] == true {
                    common.id.clone()
                } else {
                    parent_id
                };
                parent.dependencies = vec![model.id.clone(), inherited];
                parent_id = parent.id.clone();
                parents.push(parent);
            }
            if grammar["independent_parents"] == true {
                text.dependencies.truncate(1);
                text.dependencies
                    .extend(parents.iter().map(|parent| parent.id.clone()));
            } else {
                text.dependencies[1] = parent_id;
            }
        }
        let mut behavior = DefinitionSource::new(
            "memory:datatype-behavior.rcore",
            SourceKind::RcoreBehavior,
            r#"rcore 1; package emptyRules version "1";"#,
        );
        behavior.dependencies.push(model.id.clone());
        let inference = grammar["inference"] == true;
        let original = BundleCompilation {
            bundle: DefinitionBundle {
                version: 1,
                sources: [
                    vec![model.clone(), text.clone(), common, behavior.clone()],
                    parents,
                ]
                .concat(),
                namespaces: inference
                    .then(|| intersect_model::definitions::bundle::NamespaceBinding {
                        source: model.id.clone(),
                        namespace: namespace.into(),
                    })
                    .into_iter()
                    .collect(),
            },
            namespace: namespace.into(),
            ecore: model.id.clone(),
            xtext: Some(text.id),
            rcore_behavior: behavior.id,
            materialized_types: vec![],
        };
        let migration = intersect_model::migration::migrate_ecore_bundle_with_limits(
            original.bundle.clone(),
            &[(model.id, "memory:datatype-model.rcore".into())].into(),
            ParseLimits::default(),
        )
        .unwrap();
        let migrated = intersect_text::migration::remap_compilation(&migration, &original).unwrap();
        let options = intersect_text::grammar::GeneratorOptions {
            case_insensitive_keywords: grammar["case_insensitive_keywords"] == true,
            parser_backtracking: grammar["parser_backtracking"] == true,
            parser_lookahead: grammar["parser_lookahead"]
                .as_u64()
                .map(|value| u32::try_from(value).unwrap()),
        };
        let mut source_limits = SourceLimits::default();
        if let Some(limit) = grammar["declaration_limit"].as_u64() {
            assert!(inference);
            source_limits.declarations = usize::try_from(limit).unwrap();
        }
        let compile = |compilation: BundleCompilation, profile| {
            if inference {
                let explicit =
                    (grammar["explicit_materialization"] == true).then(|| compilation.clone());
                let request = intersect_text::inference::InferenceRequest {
                    version: 1,
                    grammar: compilation.xtext.unwrap(),
                    bundle: compilation.bundle,
                };
                let inferred = if options != Default::default() {
                    assert_eq!(profile, Profile::NativeV82);
                    request.compile_with_generator_options(
                        source_limits,
                        options,
                        &[],
                        None,
                        None,
                    )?
                } else {
                    request.compile_with_selected_profile(
                        source_limits,
                        Some(profile),
                        &[],
                        None,
                        None,
                    )?
                };
                if let Some(mut explicit) = explicit {
                    explicit
                        .materialized_types
                        .clone_from(&inferred.definitions().materialized_types);
                    if options != Default::default() {
                        ordinary::compile_with_generator_options(
                            explicit,
                            options,
                            &[],
                            None,
                            Default::default(),
                            Default::default(),
                        )
                    } else {
                        ordinary::compile(explicit, profile)
                    }
                } else {
                    Ok(inferred.into_package())
                }
            } else if options != Default::default() {
                assert_eq!(profile, Profile::NativeV82);
                let executable = ordinary::compile_with_generator_options(
                    compilation.clone(),
                    options,
                    &[],
                    None,
                    Default::default(),
                    Default::default(),
                );
                check_prepared_ordinary_grammar(
                    &compilation,
                    &migration,
                    &grammar,
                    options,
                    &executable,
                );
                executable
            } else if grammar["analysis_work_budget"] == true && profile == Profile::NativeV82 {
                use intersect_model::definitions::schema::DiagnosticOrigin;
                use intersect_text::grammar::GrammarAnalysisWorkBudget;

                let with_budget = |budget| {
                    ordinary::compile_with_context_and_budget(
                        compilation.clone(),
                        profile,
                        &[],
                        None,
                        Default::default(),
                        Default::default(),
                        budget,
                    )
                };
                let explicit = with_budget(GrammarAnalysisWorkBudget::default());
                let implicit = ordinary::compile(compilation.clone(), profile);
                assert_eq!(json!(explicit), json!(implicit), "{}", grammar["grammar"]);
                check_prepared_ordinary_grammar(
                    &compilation,
                    &migration,
                    &grammar,
                    options,
                    &explicit,
                );
                if explicit.is_ok() {
                    let Err(errors) = with_budget(GrammarAnalysisWorkBudget::new(0)) else {
                        panic!("zero analysis grant must reject");
                    };
                    assert!(errors[0].message.contains("budget exceeded"), "{errors:?}");
                    let is_authored = |id| {
                        compilation
                            .bundle
                            .source(id)
                            .is_ok_and(|source| source.kind == SourceKind::Xtext)
                    };
                    match errors[0].origin.as_deref() {
                        Some(
                            DiagnosticOrigin::Source { source, .. }
                            | DiagnosticOrigin::Context { source },
                        ) => assert!(is_authored(source), "{source:?}"),
                        Some(DiagnosticOrigin::Generated { originals, .. }) => {
                            assert!(!originals.is_empty());
                            assert!(originals.iter().all(|span| is_authored(&span.source)));
                        }
                        origin => {
                            panic!("Expected authored provenance for {errors:?}, got {origin:?}")
                        }
                    }
                }
                explicit
            } else if grammar["prepare_materialized_types"] == true && profile == Profile::NativeV82
            {
                let executable = ordinary::compile(compilation.clone(), profile).unwrap();
                assert!(compilation.materialized_types.is_empty());
                let mut selected = compilation;
                let policy = Default::default();
                let resolved =
                    ordinary::resolve_materialized_types(&selected, profile, None, policy, policy)
                        .unwrap();
                assert!(!resolved.is_empty());
                assert_eq!(
                    json!(resolved),
                    json!(executable.compilation.as_ref().unwrap().materialized_types),
                );
                selected.materialized_types = resolved;
                assert_eq!(
                    json!(
                        ordinary::resolve_materialized_types(
                            &selected, profile, None, policy, policy,
                        )
                        .unwrap()
                    ),
                    json!(selected.materialized_types),
                );
                let executable = Ok(executable);
                check_prepared_ordinary_grammar(
                    &selected,
                    &migration,
                    &grammar,
                    options,
                    &executable,
                );
                executable
            } else {
                ordinary::compile(compilation, profile)
            }
        };
        let old_error = match grammar["grammar"].as_str().unwrap() {
            "audit.FragmentText.xtext" => Some("Datatype parser fragments are unsupported"),
            "audit.RecursiveScalar.xtext" => Some("Recursive datatype parser rule"),
            "audit.RecursiveTerminal.xtext" => Some("Cyclic terminal call"),
            "audit.NullableScalar.xtext" => Some("Nullable datatype parser rules are unsupported"),
            "audit.WholeKeywords.xtext" => Some("Keywords must be a single identifier"),
            "audit.GroupedPresence.xtext" => {
                Some("Boolean assignments currently require a keyword RHS")
            }
            "audit.LocalId.xtext" => {
                Some("Datatype rules shadowing common terminals are unsupported")
            }
            "audit.ImplicitFragmentRepeat.xtext" => {
                Some("Parser fragments currently require explicit returns")
            }
            "audit.WildcardFragmentShared.xtext" => {
                Some("Wildcard fragments require source-bound native inference")
            }
            "audit.EnumLocalID.xtext" => {
                Some("Enum rules shadowing common terminals are unsupported")
            }
            "audit.AnnotationsCustom.xtext" => Some("Unsupported rule annotation DomainMarker"),
            "audit.OpaqueContextStoredParser.xtext" | "audit.OpaqueContextStoredTerminal.xtext" => {
                Some("Unsupported datatype Opaque")
            }
            _ => None,
        };
        if let Some(expected) = old_error {
            let errors = compile(migrated.clone(), Profile::NativeV81).unwrap_err();
            assert!(
                errors.iter().any(|error| {
                    error.message.contains(expected)
                        || (expected == "Unsupported datatype Opaque"
                            && error
                                .message
                                .contains("Explicit conversion registry required"))
                }),
                "{errors:?}"
            );
        }
        let compiled_on_paired_model =
            if let Some(expected) = grammar["pinned_intersect_admission_error"].as_str() {
                match compile(migrated.clone(), Profile::NativeV82) {
                    Ok(package) if grammar["replay_if_admitted"] == true => Some(package),
                    outcome => {
                        let errors = outcome.unwrap_err();
                        let error = errors
                            .iter()
                            .find(|error| error.message.contains(expected))
                            .unwrap_or_else(|| panic!("{}: {errors:?}", grammar["grammar"]));
                        if let Some(span) = grammar.get("pinned_intersect_admission_span") {
                            let source = grammar["pinned_intersect_admission_source"]
                                .as_str()
                                .unwrap_or_else(|| grammar["grammar"].as_str().unwrap());
                            assert_eq!(error.source, format!("memory:{source}"));
                            assert_eq!(json!([error.start, error.end]), *span, "{error:?}");
                        }
                        case_count += grammar["cases"].as_array().unwrap().len();
                        continue;
                    }
                }
            } else {
                None
            };
        if grammar["generation_error"].is_string()
            || grammar["validation_error"].is_string()
            || grammar["antlr_refusal"].is_object()
            || grammar["generator_failure"].is_string()
        {
            let expected = match grammar["grammar"].as_str().unwrap() {
                "audit.FoldedShadowAlias.xtext"
                | "audit.ExactShadowAlias.xtext"
                | "audit.LiteralAncestorRetained.xtext"
                | "audit.LiteralAncestorHelper.xtext"
                | "audit.LiteralAncestorGuard.xtext"
                | "audit.IndependentMissingClassifiers.xtext"
                | "audit.IndependentMissingCalls.xtext"
                | "audit.MissingActions.xtext"
                | "audit.MissingUnassignedCalls.xtext"
                | "audit.MissingAlternativeCrossRefs.xtext"
                | "audit.EmptyKeywordAndLinkFailures.xtext"
                | "audit.TwoGroupedReferenceAssignments.xtext"
                | "audit.GroupedReturnAndCallFailures.xtext"
                | "audit.UnknownAliasesAndRule.xtext"
                | "audit.UnknownActionAliasAndClassifier.xtext"
                | "audit.MissingAliasKnownReturn.xtext"
                | "audit.MissingAliasAbsentAction.xtext"
                | "audit.MissingAliasUnaliasedImport.xtext"
                | "audit.MissingAliasNamedControl.xtext"
                | "audit.MissingAliasUnaliasedAbsent.xtext"
                | "audit.MissingAliasCrossReferenceAbsent.xtext"
                | "audit.MissingAliasAssignedReference.xtext"
                | "audit.MissingAliasGeneratedFallback.xtext"
                | "audit.RecoveredAssignableReference.xtext"
                | "audit.MultipleRecoveredReferences.xtext"
                | "audit.RecoveredGeneratedEntry.xtext"
                | "audit.RecoveredScalarReferenceConflict.xtext"
                | "audit.RecoveredReferenceAfterUnknownAssignment.xtext"
                | "audit.RecoveredReferenceWrongCardinality.xtext"
                | "audit.RecoveredCallIntoNoncontainment.xtext"
                | "audit.RecoveredReferenceIntoContainment.xtext"
                | "audit.RecoveredContainmentCardinality.xtext"
                | "audit.RecoveredContainmentTargetType.xtext"
                | "audit.MissingFeatureAfterAliasFallback.xtext"
                | "audit.TerminalAnnotationsAndLinking.xtext"
                | "audit.MissingOverrideAndLinking.xtext"
                | "audit.FinalOverrideAndLinking.xtext"
                | "audit.BothTerminalAnnotationsAndLinking.xtext"
                | "audit.InheritedClassifierFailures.xtext"
                | "audit.InheritedAnnotationAndLinking.xtext"
                | "audit.RejectedLeaf.xtext"
                | "audit.CleanChildOfRejectedParent.xtext"
                | "audit.MissingGrammarDependencyAndLinking.xtext"
                | "audit.MalformedParentAndLinking.xtext"
                | "audit.MalformedParentPrefixAndLinking.xtext"
                | "audit.CleanChildWithMissingGrammar.xtext"
                | "audit.LaterParentRuleAfterError.xtext"
                | "audit.MissingParentAndUnresolvedImplicitDatatype.xtext"
                | "audit.TwoParentRuleErrors.xtext"
                | "audit.RecoveredImplicitKeywordTypes.xtext"
                | "audit.MissingParentRuleTerminator.xtext"
                | "audit.ImplicitDatatypeWithoutParent.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.EmptyLiteral.xtext" => "A keyword cannot be empty.",
                "audit.KeywordCaseSyntaxConflict.xtext"
                | "audit.KeywordCaseDistinctEnumConflict.xtext"
                | "audit.OrdinaryCaseChoiceShadow.xtext"
                | "audit.OrdinaryCaseCallShadow.xtext"
                | "audit.OrdinaryUnitCaseChoiceShadow.xtext"
                | "audit.BacktrackChoiceShadow.xtext"
                | "audit.BacktrackCallShadow.xtext"
                | "audit.BacktrackCaseInsensitiveShadow.xtext" => "Ambiguous parser prediction",
                "audit.BacktrackRecursiveBranches.xtext"
                | "audit.BacktrackRecursiveSuffix.xtext"
                | "audit.BacktrackRecursiveOptional.xtext"
                | "audit.BacktrackRecursiveStar.xtext"
                | "audit.BacktrackRecursivePlus.xtext"
                | "audit.BacktrackNullableLast.xtext"
                | "audit.BacktrackNullableFirst.xtext"
                | "audit.BacktrackNullableWithToken.xtext"
                | "audit.BacktrackNullableCallee.xtext" => "prediction",
                "audit.LookaheadTwo.xtext"
                | "audit.TooShortChoiceTable.xtext"
                | "audit.LookaheadThree.xtext"
                | "audit.LookaheadTokenChoice.xtext"
                | "audit.LookaheadOptional.xtext"
                | "audit.LookaheadLateCommit.xtext"
                | "audit.NullableThroughOverlappingCall.xtext" => {
                    "unreachable with parser lookahead"
                }
                "audit.GeneratedUnitEnum.xtext" => {
                    "Generated enum literal spelling contains an isolated UTF-16 unit"
                }
                "audit.EnumAliasExternalSpelling.xtext"
                | "audit.EnumAliasGeneratedExplicitFirst.xtext" => "Duplicate enum keyword",
                "audit.FoldedLocalParser.xtext"
                | "audit.FoldedLocalGroups.xtext"
                | "audit.FoldedCommonId.xtext"
                | "audit.FoldedChild.xtext" => {
                    "Grammar rule names must be distinct ignoring ASCII case"
                }
                "audit.DuplicateParser.xtext"
                | "audit.DuplicateTerminal.xtext"
                | "audit.DuplicateMixed.xtext"
                | "audit.DuplicateEscaped.xtext" => "A rule's name has to be unique.",
                "audit.IdentifierSuffix.xtext" => "Expected ':'",
                "audit.IdentifierPrefix.xtext" => "Expected syntax identifier",
                "audit.IdentifierParameter.xtext" => "Expected '>'",
                "audit.WildcardContiguous.xtext" => "Unexpected terminal range operator '..'",
                "name.lowercase.xtext" | "demo._Valid.xtext" | "demo.xtext" => {
                    "The last element should start with an upper case letter."
                }
                "Standalone.xtext" => "You must use a namespace.",
                "audit.EarlierNullableFirstStar.xtext"
                | "audit.EarlierNullableFirstPlus.xtext"
                | "audit.EarlierNullableFirstStarCall.xtext"
                | "audit.EarlierQuantifiedNullableThenOptional.xtext"
                | "audit.OrdinaryPlusBeforeUnguardedArmWithIdenticalFollow.xtext"
                | "audit.UnguardedQuantifiedLongerShadow.xtext"
                | "audit.UnguardedQuantifiedTerminalShadow.xtext"
                | "audit.UnguardedShadowThroughFollowRule.xtext"
                | "audit.UnguardedShadowThroughFirstFollow.xtext"
                | "audit.UnguardedShadowThroughFullFollow.xtext"
                | "audit.UnguardedShadowThroughFullTokenSequence.xtext"
                | "audit.UnguardedShadowThroughFirstTokenSequence.xtext"
                | "audit.UnguardedShadowThroughTransitiveFollowCall.xtext"
                | "audit.UnguardedShadowThroughScopedFollowCall.xtext"
                | "audit.UnguardedShadowThroughFirstCall.xtext"
                | "audit.UnguardedShadowThroughFullCall.xtext"
                | "audit.UnguardedShadowThroughBranchingFirstFollow.xtext"
                | "audit.UnguardedShadowThroughBranchingFullFollow.xtext"
                | "audit.UnguardedShadowNestedFirstSibling.xtext"
                | "audit.UnguardedShadowNestedFullSibling.xtext"
                | "audit.UnguardedShadowNestedFirstOnPath.xtext"
                | "audit.UnguardedCallerFollowSingleCaller.xtext"
                | "audit.UnguardedCallerFollowSameFollowers.xtext"
                | "audit.UnguardedCallerFollowDifferentFollowers.xtext"
                | "audit.UnguardedCallerFollowSplitCoverage.xtext"
                | "audit.UnguardedCallerFollowTransitive.xtext"
                | "audit.UnguardedFollowRepetitionLocalStar.xtext"
                | "audit.UnguardedFollowRepetitionLocalPlus.xtext"
                | "audit.UnguardedFollowRepetitionCallerStar.xtext"
                | "audit.UnguardedFollowRepetitionCallerPlus.xtext"
                | "audit.UnguardedFollowRepetitionCallerPlusWithTwoTokens.xtext"
                | "audit.UnguardedFollowRepetitionCallerPlusPredicated.xtext"
                | "audit.QuantifiedShadowLateFirst.xtext"
                | "audit.QuantifiedShadowLateFull.xtext"
                | "audit.QuantifiedShadowLateFirstBody.xtext"
                | "audit.QuantifiedShadowLateFullBody.xtext"
                | "audit.QuantifiedShadowCalledFirst.xtext"
                | "audit.QuantifiedShadowCalledFull.xtext"
                | "audit.QuantifiedCompetingNullableTwoPlusesWithShadow.xtext" => {
                    "A nullable quantified arm shadows a later unguarded alternative"
                }
                "audit.ExplicitTerminalFragment.xtext"
                | "audit.DisabledUnassignedTerminalFragment.xtext"
                | "audit.ParameterUnassignedTerminalFragment.xtext"
                | "audit.PredicatedTerminalFragment.xtext"
                | "audit.LiveUnassignedTerminalFragment.xtext"
                | "audit.DisabledQualifiedTerminalFragment.xtext"
                | "audit.ObjectDisabledAssignedTerminalFragment.xtext"
                | "audit.ObjectDisabledPresenceTerminalFragment.xtext"
                | "audit.ObjectDisabledGroupTerminalFragment.xtext"
                | "audit.ObjectDisabledOptionalTerminalFragment.xtext"
                | "audit.DatatypeDisabledTerminalFragment.xtext"
                | "audit.DisabledReferenceTerminalFragment.xtext"
                | "audit.DisabledQualifiedReferenceFragment.xtext"
                | "audit.ImplicitFragmentIdLive.xtext"
                | "audit.ImplicitFragmentIdDisabled.xtext" => {
                    "Only terminal rules may use terminal fragments."
                }
                "audit.TerminalCallsDatatype.xtext" | "audit.UnusedTerminalCallsDatatype.xtext" => {
                    "Cannot call parser rule from terminal rule."
                }
                "audit.TerminalFragmentCallsEnum.xtext" => {
                    "Cannot call enum rule from terminal rule."
                }
                "audit.FragmentReturnDeclaration.xtext"
                | "audit.FragmentParameterDeclaration.xtext"
                | "audit.FragmentHiddenDeclaration.xtext"
                | "audit.FragmentWildcardDeclaration.xtext" => "Expected ':'",
                "audit.FragmentOrderDeclaration.xtext" => "Reserved syntax identifier",
                "audit.DemotedTerminalOverride.xtext" => {
                    "Terminal fragment cannot inherit from terminal rule 'PART'"
                }
                "audit.MixedArgumentsReordered.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.RepeatedNamedArgument.xtext" => "Duplicate value for parameter A",
                "audit.UnresolvedNamedArgument.xtext" => {
                    "Couldn't resolve reference to Parameter 'Absent'."
                }
                "audit.DeadReferenceType.xtext"
                | "audit.MissingReferenceEscaped.xtext"
                | "audit.MissingParserReturn.xtext"
                | "audit.MissingActionClassifier.xtext"
                | "audit.MissingTerminalReturn.xtext"
                | "audit.LocalAliasUsesOtherType.xtext" => {
                    "Couldn't resolve reference to EClassifier"
                }
                "audit.DeadUnknownCall.xtext"
                | "audit.DeadUnknownInParameter.xtext"
                | "audit.DeadUnknownAssignment.xtext"
                | "audit.DeadUnknownQualifiedCall.xtext"
                | "audit.DeadUnknownCallWithArguments.xtext" => "cannot be resolved to a rule",
                "audit.DeadWrongArity.xtext" => grammar["generation_error"].as_str().unwrap(),
                "audit.EmptyGuardedKeyword.xtext"
                | "audit.EmptySpecializedKeyword.xtext"
                | "audit.EmptyTerminalPrefix.xtext"
                | "audit.EmptyTerminalBranch.xtext"
                | "audit.EmptyParserKeyword.xtext"
                | "audit.EmptyAssignedKeyword.xtext"
                | "audit.EmptyTerminalFragment.xtext"
                | "audit.EmptyNegativeKeyword.xtext"
                | "audit.EmptyUntilKeyword.xtext" => "A keyword cannot be empty.",
                "audit.DatatypeBeforeEnum.xtext"
                | "audit.ForwardAliasedEnum.xtext"
                | "audit.ImplicitEnumOrder2.xtext"
                | "audit.ImplicitEnumOrder3.xtext"
                | "audit.ImplicitEnumOrder5.xtext" => "Incompatible classifier category",
                "audit.ImplicitEnumOrder1.xtext"
                | "audit.ImplicitEnumOrder4.xtext"
                | "audit.ImplicitForwardWrapperWithLiteral.xtext"
                | "audit.TransitiveForwardConsumer.xtext" => {
                    "Datatype rules may only use other datatype rules"
                }
                "audit.EnumTerminalBefore.xtext" => {
                    "Pinned Xtext cannot create a new terminal datatype"
                }
                "audit.EnumDatatypeEntry.xtext" | "audit.StringOnlyEntry.xtext" => {
                    "Scalar parser entry execution is unsupported"
                }
                "audit.LocalEnumOnly.xtext" => "Selected grammar is a declaration library",
                "audit.InheritedDatatypeSameName.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.GeneratedEnumExplicitThenBare.xtext"
                | "audit.ImportedEnumCollisionWithCanonical.xtext" => "Duplicate enum keyword",
                "audit.GeneratedEnumBareConflictsTerminal.xtext"
                | "audit.ImportedEnumBareConflictsTerminal.xtext" => "hides the terminal rule T.",
                "audit.ChildBareHidesParentTerminal.xtext"
                | "audit.ChildBareHidesGroupedTerminal.xtext"
                | "audit.ChildBareInheritedAmbiguousTerminal.xtext" => {
                    "hides the terminal rule COLOR."
                }
                "audit.EnumValueOverrideTerminalByEnum.xtext"
                | "audit.EnumValueOverrideTerminalByParser.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.OverrideChildTerminalParser.xtext"
                | "audit.OverrideChildTerminalObject.xtext"
                | "audit.OverrideChildTerminalEnum.xtext"
                | "audit.OverrideChildTerminalParserFragment.xtext"
                | "audit.OverrideChildFragmentParser.xtext"
                | "audit.OverrideChildObjectTerminal.xtext"
                | "audit.OverrideChildParserFragment.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.NominalOverrideParserByParserTextToOtherText.xtext"
                | "audit.NominalOverrideParserByParserNumberToCount.xtext"
                | "audit.NominalOverrideTerminalByTerminalTextToOtherText.xtext"
                | "audit.NominalOverrideTerminalByTerminalNumberToCount.xtext"
                | "audit.NominalOverrideParserByTerminalTextToOtherText.xtext"
                | "audit.NominalOverrideParserByTerminalNumberToCount.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.EnumFirst.xtext" => "The first rule must be a parser rule.",
                "audit.ObjectUnused.xtext" => {
                    "The first rule must be a parser rule, but is a data type rule."
                }
                "audit.InheritedAliasReturn.xtext"
                | "audit.EscapedQualifierOnPlainAlias.xtext"
                | "audit.EscapedQualifierOnEscapedAlias.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.AliasOnlyExplicit.xtext" => {
                    "Imported implicit returns require one unaliased metamodel"
                }
                "audit.GeneratedAliasedReference.xtext" => "Unknown classifier",
                "audit.AliasOnly.xtext" => "No imported classifier for the implicit return",
                "audit.UnaliasedAndDefault.xtext" => "Generated package 'model' may not be empty.",
                "audit.GenerateOnlyAliased.xtext" => {
                    "Inference requires one unaliased generated package"
                }
                "audit.OverrideImported.xtext" => "Cannot add a feature to an imported class",
                "audit.ImplicitEnumImported.xtext" => "Incompatible classifier category",
                "audit.ImportedImplicitReturnAliasOnly.xtext" => {
                    "No imported classifier for the implicit return"
                }
                "audit.ScopedBooleanRules.xtext"
                | "audit.ScopedEscapedDeclarationRawCall.xtext" => ". cannot be resolved to a rule",
                "audit.ScopedFalseTerminalCall.xtext" => "terminal call .",
                "audit.ScopedFalseHidden.xtext" => grammar["generation_error"].as_str().unwrap(),
                "audit.ScopedEscapedAlias.xtext"
                | "audit.AliasEscapeRawEscaped.xtext"
                | "audit.AliasEscapeBoth.xtext"
                | "audit.AliasEscapeReservedAliasEscaped.xtext"
                | "audit.AliasEscapeBooleanAlias.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.ScopedEscapeSeparated.xtext" => "Escaped identifier requires",
                "audit.ScopedReservedBare.xtext" | "audit.AliasEscapeReservedAliasRaw.xtext" => {
                    "Reserved syntax identifier"
                }
                "audit.ScopedUnicodeRule.xtext" => "Expected syntax identifier",
                "audit.ScopedQualifiedSplit.xtext" => "Unexpected parser operator",
                "audit.ParserOperatorListTrailingEquals.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.ParserOperatorListSplit.xtext"
                | "audit.ParserOperatorPresenceSplit.xtext"
                | "audit.ParserOperatorFullSplit.xtext"
                | "audit.ParserOperatorFirstSplit.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.ParserOperatorTypeSplit.xtext" => "Unexpected parser operator",
                "audit.ParserOperatorFullRepeated.xtext"
                | "audit.ParserOperatorFirstRepeated.xtext"
                | "audit.ParserOperatorFullThenFirst.xtext"
                | "audit.ParserOperatorFirstThenFull.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.ParserOperatorActionTypeSplit.xtext" => "Expected '}'",
                "audit.TerminalOperatorLeadingDoubleDot.xtext"
                | "audit.TerminalOperatorLeadingTripleDot.xtext"
                | "audit.TerminalOperatorGroupedDoubleDot.xtext"
                | "audit.TerminalOperatorAfterCall.xtext"
                | "audit.TerminalOperatorNegatedDoubleDot.xtext" => {
                    "Unexpected terminal range operator '..'"
                }
                "audit.TerminalOperatorUntilSeparated.xtext"
                | "audit.TerminalOperatorUntilComment.xtext" => {
                    "Terminal Until requires contiguous '->'"
                }
                "audit.TerminalOperatorRangeNoRight.xtext" => {
                    "Terminal range requires a quoted upper endpoint"
                }
                "audit.ThroughMiddle.xtext" => "audit.AMiddle.Pick cannot be resolved to a rule",
                "audit.QualifiedRelativeSuffix.xtext" | "audit.QualifiedFullInherited.xtext" => {
                    "cannot be resolved to a rule"
                }
                "audit.NullableChoiceDirectSharedPrefix.xtext"
                | "audit.NullableChoiceDirectSharedPrefixSuffix.xtext"
                | "audit.OrderedConvergenceCallBranch.xtext"
                | "audit.OrderedConvergenceMultiToken.xtext"
                | "audit.OrderedConvergenceThreeBranches.xtext"
                | "audit.NullableDispatchBothShadowed.xtext"
                | "audit.NullableDispatchSharedPrefix.xtext"
                | "audit.ShadowedUnguardedBranch.xtext"
                | "audit.PrefixWithOptionalSuffix.xtext"
                | "audit.PrefixAtRuleReturn.xtext"
                | "audit.ShadowedWithSharedGuard.xtext" => "Ambiguous parser prediction",
                "audit.EnumBody.xtext" | "audit.EnumPredicate.xtext" => {
                    "Datatype parser bodies cannot call enum declarations"
                }
                "audit.EnumInExplicitStringWrapper.xtext"
                | "audit.EnumInExplicitEnumWrapper.xtext"
                | "audit.EnumInIgnoredGuardWrapper.xtext"
                | "audit.EnumInStringWrapperAfterPrefix.xtext"
                | "audit.LocalEnumInExplicitStringWrapper.xtext"
                | "audit.EnumInDisabledConstantWrapper.xtext"
                | "audit.EnumInUnusedGuardWrapper.xtext"
                | "audit.EnumInQualifiedGuardWrapper.xtext"
                | "audit.EnumInSuperGuardWrapper.xtext" => {
                    "Datatype parser bodies cannot call enum declarations"
                }
                "audit.EnumInInferredWrapper.xtext"
                | "audit.EnumInInferredGuardWrapper.xtext"
                | "audit.ObjectUnassignedEnum.xtext"
                | "audit.ObjectDisabledUnassignedEnum.xtext"
                | "audit.ObjectDisabledPredicateEnum.xtext"
                | "audit.ObjectDisabledQualifiedEnum.xtext"
                | "audit.ObjectDisabledNamedEnum.xtext"
                | "audit.ObjectDisabledInheritedEnum.xtext" => {
                    "Cannot call enum rule without assignment."
                }
                "audit.DuplicateEnumSame.xtext" | "audit.DuplicateEnumDifferent.xtext" => {
                    "Duplicate enum keyword"
                }
                "audit.EnumEmptySpelling.xtext" => "Empty enum keywords",
                "audit.ReplaceBySimpleAction.xtext"
                | "audit.ActionAfterOptionalAssignment.xtext"
                | "audit.FragmentCurrentThenAction.xtext"
                | "audit.UnorderedReplaceTrackedAfterGroup.xtext"
                | "audit.UnorderedReplaceTrackedBeforeGroup.xtext"
                | "audit.CurrentReplacementAction.xtext"
                | "audit.CurrentReplacementActionBranch.xtext"
                | "audit.ReplaceByDelegate.xtext"
                | "audit.FragmentCurrentThenDelegation.xtext"
                | "audit.CurrentReplacementDelegation.xtext"
                | "audit.CurrentReplacementTwoDelegates.xtext"
                | "audit.TypeChangeAfterCall.xtext"
                | "audit.TypeChangeAfterAssignment.xtext"
                | "audit.TypeChangeAfterSimpleAction.xtext"
                | "audit.TypeChangeAfterOptionalCall.xtext"
                | "audit.TypeChangeAfterAlternativeCall.xtext"
                | "audit.TypeChangeAfterCallAndAssignment.xtext"
                | "audit.TypeChangeAfterRepeatedCall.xtext"
                | "audit.IndependentCurrentRules.xtext"
                | "audit.InheritedInvalidCurrent.xtext"
                | "audit.InheritedInvalidCurrentWithLocal.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.DeadDelegateAfterAssignment.xtext"
                | "audit.DeadAssignmentBeforeDelegate.xtext"
                | "audit.DeadRepeatedDelegate.xtext"
                | "audit.DeadDelegationWithArgument.xtext"
                | "audit.DeadDelegationBySuper.xtext"
                | "audit.DeadDelegationByQualifiedCall.xtext"
                | "audit.DeadDelegationInParameterRule.xtext" => {
                    "An unassigned rule call is not allowed"
                }
                "audit.FalseActionAfterAssignment.xtext"
                | "audit.FalseAssignmentBeforeAction.xtext" => {
                    "An unassigned action is not allowed"
                }
                "audit.OmittedValueGroup.xtext"
                | "audit.GuardedValueChoice.xtext"
                | "audit.GuardedPresence.xtext" => {
                    "Parameter guards are not allowed in assignment values"
                }
                "audit.ActionInFragment.xtext" => "Actions are not allowed in parser fragments",
                "audit.EmptyCurrentLeading.xtext"
                | "audit.EmptyCurrentOptional.xtext"
                | "audit.EmptyCurrentAppend.xtext"
                | "audit.EmptyCurrentRepeated.xtext"
                | "audit.DeadCaptureLeading.xtext"
                | "audit.DeadCaptureAfterKeyword.xtext"
                | "audit.DeadCaptureAfterOptional.xtext"
                | "audit.DeadCaptureAfterAlternative.xtext"
                | "audit.DeadCaptureAfterOptionalUnordered.xtext"
                | "audit.DeadCaptureAfterSyntaxUnordered.xtext"
                | "audit.DeadCaptureAfterFragment.xtext"
                | "audit.DeadCaptureAfterNullableRepeat.xtext" => {
                    "Capture requires a current object"
                }
                "audit.DeadCaptureInsideFragment.xtext" => {
                    "Actions are not allowed in parser fragments"
                }
                "audit.NullableGroupRepetition.xtext"
                | "audit.NullableAltRepetition.xtext"
                | "audit.NullableCallQuantifier.xtext" => {
                    "Nullable terminal repetitions are unsupported"
                }
                "audit.ParserCompoundNullableRepeat.xtext"
                | "audit.NullablePredicateCallTwoNullable.xtext"
                | "audit.NullablePredicateCallRequiredBetweenNullable.xtext"
                | "audit.NullablePredicateCallEarlierShared.xtext"
                | "audit.NullablePredicateCallFullConsumingArm.xtext"
                | "audit.NullablePredicateCallOrdinaryThenFull.xtext"
                | "audit.NullableEarlierNullableChoice.xtext"
                | "audit.NullableEarlierScopedNullableChoiceEarly.xtext"
                | "audit.GuardNullableGroupOptionalCompoundGroup.xtext"
                | "audit.GuardNullableGroupRequiredChoice.xtext"
                | "audit.GuardNestedNestedOptional.xtext"
                | "audit.GuardNestedNullableAlternative.xtext"
                | "audit.QuantifiedNullableFullAlternativeFullScope.xtext"
                | "audit.NullableFullRepeatObjectCallStarDelegatedFullFullThenTokenDirectOverlapFullSuffixEarlierNullable.xtext"
                | "audit.NullableFullRepeatObjectCallStarDelegatedFullFullThenTokenDirectOverlapFullSuffixMiddleNullable.xtext" => {
                    "Nullable repetitions are unsupported"
                }
                "audit.NullableEarlierNestedChoice.xtext" => {
                    "A predicate choice branch has no reachable starting token"
                }
                "audit.GuardNullableGroupFullyShadowed.xtext"
                | "audit.EmptyFirstNextErasedSuffixOnly.xtext"
                | "audit.EmptyFirstSuffixRepeatedStarters.xtext"
                | "audit.FirstNullableBoundaryFullySharedSuffix.xtext"
                | "audit.GuardNestedInlineSingleFull.xtext"
                | "audit.GuardCompoundDuplicateFirst.xtext"
                | "audit.GuardCompoundSingleFirst.xtext"
                | "audit.GuardTerminalDuplicateFull.xtext"
                | "audit.GuardTerminalDuplicateKeywordFull.xtext"
                | "audit.GuardTerminalFragmentFull.xtext"
                | "audit.GuardTerminalSingletonFull.xtext"
                | "audit.GuardNullableInlineAssigned.xtext"
                | "audit.GuardNullableInlinePlain.xtext"
                | "audit.GuardNullableSingletonFragment.xtext"
                | "audit.GuardNullableSingletonPlainFragment.xtext"
                | "audit.ParserPredicatedContinuation.xtext"
                | "audit.ParserPredicatedCalledOverlap.xtext"
                | "audit.ParserPredicatedLongerOverlap.xtext" => {
                    "Ambiguous continuation of a guarded optional repetition"
                }
                "audit.BoxedManyPresence.xtext"
                | "audit.IntToLong.xtext"
                | "audit.IncompatibleNominals.xtext"
                | "audit.NominalNumericKeyword.xtext" => {
                    "Grammar assignment conflicts with the imported feature"
                }
                "audit.BoxedInheritedInferencePresence.xtext" => {
                    "Assignment conflicts with the sealed inherited feature"
                }
                "audit.NominalMixedKeywordChoice.xtext"
                | "audit.PrimitiveAndWrapperChoice.xtext"
                | "audit.WrapperAndPrimitiveChoice.xtext"
                | "audit.BooleanPairChoice.xtext"
                | "audit.InferredPrimitiveAndWrapperChoice.xtext"
                | "audit.InferredWrapperAndPrimitiveChoice.xtext"
                | "audit.NominalAliasChoice.xtext"
                | "audit.IncompatibleNumericChoice.xtext"
                | "audit.MixedEquivalentScalar.xtext"
                | "audit.MixedIncompatibleScalar.xtext" => {
                    "Assignment alternatives have incompatible scalar/model types"
                }
                "audit.InvalidScalarCycles.xtext" => "Left recursion",
                "audit.RecursiveSuffix.xtext"
                | "audit.RecursiveSeveralTokens.xtext"
                | "audit.RecursiveSameSuffix.xtext"
                | "audit.RecursiveObjects.xtext"
                | "audit.RecursiveGuardInSuffix.xtext"
                | "audit.TerminalOpenUnfactored.xtext"
                | "audit.UnguardedOptionalCall.xtext"
                | "audit.UnguardedOptionalGroup.xtext"
                | "audit.UnguardedRepeatedGroup.xtext"
                | "audit.UnguardedHelper.xtext"
                | "audit.UnguardedOtherRecursive.xtext"
                | "audit.UnguardedAfterFinite.xtext"
                | "audit.UnguardedLeadingFinite.xtext"
                | "audit.UnguardedLeadingRecursive.xtext"
                | "audit.UnguardedNestedRecursive.xtext"
                | "audit.AsymmetricOptionalCall.xtext"
                | "audit.AsymmetricRepeatedCall.xtext"
                | "audit.AsymmetricOptionalGroup.xtext"
                | "audit.DifferentSizedChoice.xtext"
                | "audit.LeadingOptionalPrefix.xtext"
                | "audit.InlineOrHelper.xtext"
                | "audit.HelperAtStart.xtext"
                | "audit.DifferentEqualHelpers.xtext"
                | "audit.NestedEquivalentHelper.xtext"
                | "audit.HelperWithAlternatives.xtext"
                | "audit.LateFullRecursive.xtext"
                | "audit.LateFirstRecursive.xtext"
                | "audit.LateFullWholeTail.xtext"
                | "audit.LateFullBoth.xtext"
                | "audit.LateGuardInHelper.xtext"
                | "audit.LateRepeatFull.xtext"
                | "audit.ActionBeforeSharedCall.xtext"
                | "audit.ActionAfterSharedToken.xtext"
                | "audit.DifferentActionsSharedCall.xtext"
                | "audit.ActionBeforeFullGuard.xtext"
                | "audit.SharedRecursiveWrappers.xtext"
                | "audit.LeadingRecursiveWrappers.xtext"
                | "audit.WrapperOrDirect.xtext"
                | "audit.SharedRecursiveWrapperChain.xtext"
                | "audit.SameTokensSeparateRecursions.xtext"
                | "audit.SeparateRecursionsDistinctLeaves.xtext"
                | "audit.LeadingSeparateRecursions.xtext"
                | "audit.SeparateRecursionsDifferentSuffix.xtext"
                | "audit.SeparateRecursionsShiftedCycles.xtext"
                | "audit.MatchingMutualCycles.xtext"
                | "audit.DirectAndMutualCycles.xtext"
                | "audit.LeadingMutualCycles.xtext"
                | "audit.AlignedMutualCycles.xtext"
                | "audit.RecursiveOptionalPartition.xtext"
                | "audit.RecursiveRepeatPartition.xtext"
                | "audit.RecursiveOptionalSuffix.xtext"
                | "audit.RecursiveRepeatSuffix.xtext"
                | "audit.RecursivePlusSuffix.xtext"
                | "audit.RecursiveOptionalFromCaller.xtext"
                | "audit.RecursiveRepeatFromCaller.xtext"
                | "audit.RecursiveOptionalWithMixedCallers.xtext"
                | "audit.RecursiveChoiceNullableCaller.xtext"
                | "audit.RecursiveChoiceNullableLocal.xtext"
                | "audit.RecursiveChoiceCommonPrefixCaller.xtext"
                | "audit.RecursiveChoiceCommonPrefixLocal.xtext"
                | "audit.UnguardedGroupAgainstCall.xtext"
                | "audit.RecursiveTailChoice.xtext" => {
                    "Parser prediction cannot distinguish recursive alternatives"
                }
                "audit.FullOnOpeningWithSharedSiblingPrefix.xtext" => {
                    "Parser prediction cannot select a fully shadowed alternative"
                }
                "audit.LeftRecursiveTerminal.xtext"
                | "audit.NullablePrefixLeftRecursiveTerminal.xtext" => {
                    "Left-recursive terminal call"
                }
                "audit.RecursiveTerminalSharedCall.xtext"
                | "audit.LocalSharedRecursiveChoice.xtext"
                | "audit.CompetingUnboundedRecursiveTokens.xtext" => {
                    "Lexical decision depends on a recursive terminal call"
                }
                "audit.RecursiveUntil.xtext" | "audit.RecursiveUntilBranch.xtext" => {
                    "Unsupported Terminal Until delimiter expression"
                }
                "audit.RecursiveUntilSuffix.xtext" => {
                    "Lexical decision depends on a recursive terminal call"
                }
                "audit.UntilEof.xtext"
                | "audit.UntilEitherEof.xtext"
                | "audit.UntilAnyOrEof.xtext"
                | "audit.UntilEofOptionalSuffix.xtext"
                | "audit.UntilEofSuffixOptionalGroup.xtext"
                | "audit.UntilEitherEofOptionalSuffix.xtext"
                | "audit.UntilNullableFollowedByEof.xtext" => {
                    "Terminal Until delimiter makes the scan loop unreachable"
                }
                "audit.UntilOptionalOuterEof.xtext"
                | "audit.OptionalBareEof.xtext"
                | "audit.OptionalEofThenLiteral.xtext"
                | "audit.OptionalCalledEof.xtext"
                | "audit.OptionalEofChoice.xtext" => {
                    "Optional terminal EOF path shadows the skip alternative"
                }
                "audit.EofRepeatStar.xtext" | "audit.EofRepeatPlus.xtext" => {
                    "Nullable terminal repetitions are unsupported"
                }
                "audit.UntilFragmentEof.xtext"
                | "audit.UntilFragmentEofSuffix.xtext"
                | "audit.UntilFragmentEofInternalSuffixOwnSuffix.xtext"
                | "audit.NullableUntilFragment.xtext"
                | "audit.NullableUntilFragmentInlineSuffix.xtext"
                | "audit.NullableUntilNullableAltCall.xtext"
                | "audit.NullableUntilNullableSequenceCall.xtext"
                | "audit.NullableUntilOptionalSuffix.xtext"
                | "audit.UntilNullableWithConsumingAltCall.xtext"
                | "audit.UntilSuffixAcrossFragment.xtext" => {
                    "Terminal Until requires a nonnullable operand"
                }
                "audit.ScanGeometrySharedAlternatives.xtext" => {
                    "Terminal alternative 2 can never be selected"
                }
                "audit.RecursiveDelimiterTail.xtext"
                | "audit.RecursiveDelimiterBalanced.xtext"
                | "audit.RecursiveDelimiterMutual.xtext"
                | "audit.RecursiveDelimiterCallThenEof.xtext"
                | "audit.RecursiveDelimiterSuffixAfter.xtext" => {
                    "Unsupported Terminal Until delimiter expression"
                }
                "audit.WildcardQuantifierEofSuffix.xtext"
                | "audit.WildcardQuantifierNullableSuffix.xtext"
                | "audit.WildcardQuantifierBareStarEnd.xtext"
                | "audit.WildcardQuantifierBarePlusEnd.xtext"
                | "audit.WildcardQuantifierPlusEof.xtext"
                | "audit.WildcardQuantifierGroupedStarEof.xtext"
                | "audit.WildcardQuantifierPlusNullable.xtext"
                | "audit.WildcardQuantifierAlternateEof.xtext"
                | "audit.WildcardFragmentFragmentWithoutLocalSuffix.xtext" => {
                    "Wildcard repetition is shadowed by a nullable continuation"
                }
                "audit.RecursiveRegularUnboundedDecision.xtext" => {
                    "Recursive terminal lookahead nesting budget exceeded"
                }
                "audit.AnnotationsDeprecatedTerminal.xtext"
                | "audit.DeprecatedTerminalAnnotation.xtext" => "Rule cannot be deprecated!",
                "audit.AnnotationsExportedEnum.xtext"
                | "audit.ExportedTerminalAnnotation.xtext" => "Rule cannot be exported!",
                "audit.TerminalOverrideAnnotation.xtext"
                | "audit.ParserOverrideAnnotation.xtext" => "does not override a rule",
                "audit.FinalParserChild.xtext"
                | "audit.FinalTerminalChild.xtext"
                | "audit.TransitiveFinalParserChild.xtext"
                | "audit.ParamFinalEnabledChild.xtext"
                | "audit.ParamFinalDisabledChild.xtext"
                | "audit.ParamFinalUnusedChild.xtext"
                | "audit.ParamFinalTransitiveChild.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.ExportedDatatype.xtext" | "audit.ExportedWildcardFragment.xtext" => {
                    "@Exported requires a parser rule with an object return type"
                }
                "audit.EnumInheritedName.xtext" => grammar["generation_error"].as_str().unwrap(),
                "audit.ImplicitFragmentMissingClass.xtext" => {
                    "No imported classifier for the implicit return"
                }
                "audit.ImplicitFragmentAssignment.xtext"
                | "audit.WildcardFragmentAssignment.xtext"
                | "audit.DisabledFragmentPresence.xtext"
                | "audit.DisabledFragmentAssignment.xtext"
                | "audit.DisabledFragmentGrouped.xtext"
                | "audit.DisabledFragmentWildcardPresence.xtext"
                | "audit.DisabledFragmentObjectPresence.xtext"
                | "audit.EnabledFragmentParserPresence.xtext"
                | "audit.DisabledFragmentNamedPresence.xtext"
                | "audit.DisabledFragmentSuperPresence.xtext"
                | "audit.DisabledFragmentInheritedPresence.xtext" => {
                    "Fragments cannot supply assigned parser values"
                }
                "audit.WildcardFragmentMissingFeature.xtext" => {
                    "Cannot add a feature to an imported class"
                }
                "audit.NestedEnumToken.xtext" => {
                    "Datatype parser bodies cannot call enum declarations"
                }
                "audit.InvalidGroupedPresence.xtext"
                | "audit.DisabledReferenceAlternatives.xtext"
                | "audit.ParameterReferenceAlternatives.xtext"
                | "audit.UnusedReferenceAlternatives.xtext"
                | "audit.ActiveReferenceAlternativesSpan.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.ImplicitReferenceWithoutId.xtext"
                | "audit.ImplicitReferenceChildId.xtext" => {
                    "Implicit cross-reference requires an ID rule in the grammar scope"
                }
                "audit.ImplicitReferenceIntId.xtext" | "audit.NominalImplicitLink.xtext" => {
                    "Implicit cross-reference requires ID to return EString"
                }
                "audit.ImplicitReferenceParameterizedId.xtext"
                | "audit.ImplicitParameterizedParserSpelling.xtext"
                | "audit.ImplicitParameterizedFragmentSpelling.xtext" => {
                    "Implicit cross-reference cannot supply arguments to ID"
                }
                "audit.ExplicitIntId.xtext"
                | "audit.ExplicitIntSpelling.xtext"
                | "audit.ExplicitDeadIntId.xtext"
                | "audit.ExplicitNonStringFragmentSpelling.xtext"
                | "audit.ExplicitObjectFragmentSpelling.xtext"
                | "audit.WildcardFragmentSpelling.xtext"
                | "audit.NominalParserLink.xtext"
                | "audit.NominalTerminalLink.xtext"
                | "audit.NominalExplicitIdLink.xtext" => {
                    "Cross-reference spelling requires an EString rule"
                }
                "audit.ExplicitMissingId.xtext" => "ID cannot be resolved to a rule",
                "audit.ExplicitMissingIdArgument.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.GuardBeforeUnordered.xtext" => "Expected ')'",
                "audit.NestedGuardTrueAndRequiredRepeat.xtext"
                | "audit.OptionalNestedGuardedEmptyUnordered.xtext"
                | "audit.StarNestedGuardedEmptyUnordered.xtext"
                | "audit.RepeatPureEmptyUnordered.xtext"
                | "audit.RepeatNullableUnorderedFragment.xtext"
                | "audit.RepeatAllOptionalUnordered.xtext"
                | "audit.OptionalAllOptionalUnordered.xtext"
                | "audit.OptionalNullableUnorderedFragment.xtext"
                | "audit.OptionalTransitiveNullableUnordered.xtext"
                | "audit.QuantifierRepeatedCalledGroup.xtext"
                | "audit.QuantifierRepeatedMultiHop.xtext"
                | "audit.QuantifierNestedOptionalGroupBranch.xtext"
                | "audit.QuantifierNestedEmptyUsedFalse.xtext"
                | "audit.QuantifierInheritedFalse.xtext"
                | "audit.NestedPureEmptySingletonOptional.xtext"
                | "audit.NestedPureEmptySingletonRepeat.xtext"
                | "audit.QuantifierDisabledNullableSingletonCall.xtext"
                | "audit.SingletonUnorderedNullableCallStar.xtext"
                | "audit.SingletonUnorderedOptionalMemberNullableCall.xtext"
                | "audit.SingletonUnorderedOptionalMemberWithSequence.xtext"
                | "audit.SingletonUnorderedOptionalLiteralThroughCall.xtext"
                | "audit.SingletonUnorderedGuardEmptyThroughCall.xtext"
                | "audit.SingletonUnorderedOptionalInheritedFalse.xtext"
                | "audit.SingletonUnorderedInheritedFalse.xtext"
                | "audit.NullableUnorderedCalledFromUnused.xtext" => {
                    "A quantified unordered group has an empty prediction path"
                }
                "audit.ZeroWidthFirstNullableAlternativeLeadingEmptyStar.xtext"
                | "audit.MixedErasedMoreOrdinaryEarlier.xtext"
                | "audit.FirstNullableNullableFirst.xtext"
                | "audit.FirstNullableExpandedCompetingConsumed.xtext"
                | "audit.FirstNullableBoundaryConsumedSharedStart.xtext"
                | "audit.NullableReferenced.xtext"
                | "audit.NullableUnusedIncomingCall.xtext"
                | "audit.NullableEmissionNonDefaultSelected.xtext"
                | "audit.NullableEmissionDefaultFromNonDefault.xtext"
                | "audit.NullableEmissionParameterArgument.xtext"
                | "audit.NullableEmissionQualifiedNonDefault.xtext" => {
                    "Nullable repetitions are unsupported"
                }
                "audit.DisabledInstantiationTrueAmbiguous.xtext"
                | "audit.DisabledInstantiationOtherLiveCaller.xtext"
                | "audit.DormantAmbiguityReferenced.xtext"
                | "audit.DormantAmbiguityAllFalseSelected.xtext"
                | "audit.DormantAmbiguityViaUnselectedCaller.xtext" => {
                    "Ambiguous parser prediction"
                }
                "audit.DisabledInstantiationFalseLeftRecursion.xtext" => "Left recursion",
                "audit.PlainNullableOptionalSequence.xtext"
                | "audit.PlainNullableOptionalFragment.xtext"
                | "audit.PlainNullableNestedEmptyGuard.xtext"
                | "audit.PlainNullableNullableChoice.xtext"
                | "audit.PlainNullableOptionalZeroWidthAction.xtext"
                | "audit.NullableOptionalOptionalFirstGuard.xtext"
                | "audit.NullableOptionalCalleeFirstGuard.xtext"
                | "audit.NullableOptionalLaterRequiredFirstGuard.xtext"
                | "audit.NullableOptionalLaterRequiredFullGuard.xtext"
                | "audit.NullableOptionalGuardAndUnguardedEmptyBranch.xtext"
                | "audit.NullableOptionalActionBefore.xtext"
                | "audit.NullableOptionalEmptyGroupBefore.xtext"
                | "audit.NullableOptionalNullableAlternativeFirst.xtext" => {
                    "An optional parser body has an unguarded empty prediction path"
                }
                "audit.EmptyFirstRequiredAction.xtext" | "audit.EmptyFirstChoice.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.EmptyFirstCallsFragmentAction.xtext" => {
                    "Actions are not allowed in parser fragments"
                }
                "audit.EmptyFirstOptionalEmptyFragment.xtext"
                | "audit.EmptyFirstRequiresEmptyFragment.xtext"
                | "audit.EmptyFirstGroupedEmptyFragment.xtext"
                | "audit.ErasedBodyFragment.xtext"
                | "audit.NullablePredicateEmptyErasedRuleFallback.xtext"
                | "audit.ErasedBodyParser.xtext" => {
                    "A called parser rule has an empty body after guard specialization"
                }
                "audit.AllDisabledUnorderedMembers.xtext"
                | "audit.AllDisabledOptionalUnordered.xtext"
                | "audit.AllDisabledParameterInvokedFalse.xtext"
                | "audit.AllDisabledParameterInvokedBoth.xtext"
                | "audit.AllDisabledInheritedFalse.xtext"
                | "audit.AllDisabledShadowedCaller.xtext"
                | "audit.AllDisabledQualifiedShadowedCaller.xtext"
                | "audit.AllDisabledShadowedEntry.xtext"
                | "audit.AllDisabledUsedReplacement.xtext"
                | "audit.AllDisabledQualifiedReplacement.xtext"
                | "audit.AllDisabledUnderCalledUnusedRule.xtext"
                | "audit.AllDisabledUnderUnexportedUnusedRule.xtext"
                | "audit.DisabledCallUnreferencedParameterized.xtext"
                | "audit.DisabledCallUnreferencedConstantParam.xtext"
                | "audit.DisabledCallNeverSelectedParam.xtext"
                | "audit.DisabledCallFalseOnlyContext.xtext" => {
                    "All members of the selected unordered group are disabled"
                }
                "audit.GuardAfterUnorderedSeparator.xtext" => "Unexpected guard",
                "audit.DisabledUnorderedAction.xtext" | "audit.DisabledUnorderedCall.xtext" => {
                    grammar["generation_error"].as_str().unwrap()
                }
                "audit.UnorderedFullFragment.xtext"
                | "audit.UnorderedFullInline.xtext"
                | "audit.DisabledUnorderedPredicate.xtext"
                | "audit.DisabledCalledUnorderedPredicate.xtext"
                | "audit.DisabledInheritedUnorderedPredicate.xtext"
                | "audit.DisabledRecursiveUnorderedPredicate.xtext"
                | "audit.PredicateThroughDisabledUnorderedCallee.xtext" => {
                    "Unordered groups cannot occur within syntax predicates"
                }
                "audit.UnorderedChoicePlain.xtext"
                | "audit.UnorderedGuardUnrelated.xtext"
                | "audit.UnorderedGuardAfterLiteral.xtext"
                | "audit.UnorderedGuardAfterAssignment.xtext"
                | "audit.UnorderedGuardInCallee.xtext"
                | "audit.OrderOneGuardTwoPlain.xtext"
                | "audit.FullOrderTwoPlain.xtext"
                | "audit.FullOrderHiddenAfterToken.xtext" => "Ambiguous",
                "audit.ParentsDisjoint.xtext"
                | "audit.ParentsCollide.xtext"
                | "audit.ParentsResolved.xtext"
                | "audit.ParentsDispatch.xtext" => "You may not use more than one other grammar.",
                "audit.SeparateCardinality.xtext"
                | "audit.SeparateContainment.xtext"
                | "audit.SeparateScalarTypes.xtext"
                | "audit.SeparatePrimitiveBoxed.xtext" => {
                    "Conflicting inferred feature type/cardinality/containment"
                }
                "audit.GroupedNominalStrings.xtext" => {
                    "Assignment alternatives have incompatible scalar/model types"
                }
                "audit.SealedEObjectReference.xtext"
                | "audit.SealedUnrelatedReference.xtext"
                | "audit.SealedReferenceCardinality.xtext" => {
                    "Assignment conflicts with the sealed inherited feature"
                }
                _ if grammar["validation_errors"].is_array() => grammar["validation_error"]
                    .as_str()
                    .or_else(|| grammar["generation_error"].as_str())
                    .unwrap(),
                name => panic!("Missing expected admission error: {name}"),
            };
            let errors = compile(migrated, Profile::NativeV82)
                .err()
                .unwrap_or_else(|| {
                    panic!("Expected a grammar rejection for {}", grammar["grammar"])
                });
            let exact_current_error = matches!(
                expected,
                "An unassigned action is not allowed, when the 'current' was already created."
                    | "An unassigned rule call is not allowed, when the 'current' was already created."
            );
            assert!(
                errors.iter().any(|error| {
                    if exact_current_error {
                        error.message == expected
                    } else {
                        error.message.contains(expected)
                    }
                }),
                "{errors:?}"
            );
            if let Some(oracle) = grammar["validation_errors"].as_array() {
                let sources: std::collections::BTreeMap<_, _> = std::iter::once(&grammar)
                    .chain(grammar["parents"].as_array().into_iter().flatten())
                    .map(|input| {
                        (
                            format!("memory:{}", input["grammar"].as_str().unwrap()),
                            input["source"].as_str().unwrap(),
                        )
                    })
                    .collect();
                let mut observed = Vec::new();
                for error in &errors {
                    let source = sources[&error.source];
                    observed.push((
                        error.source.clone(),
                        source[..error.start].encode_utf16().count(),
                        source[error.start..error.end].encode_utf16().count(),
                        error.message.as_str(),
                    ));
                }
                let mut ordered: Vec<_> = oracle.iter().collect();
                if grammar["ordered_validation_errors"] == true {
                    if let Some(order) = grammar["raw_validation_error_order"].as_array() {
                        let order: Vec<_> = order
                            .iter()
                            .map(|index| usize::try_from(index.as_u64().unwrap()).unwrap())
                            .collect();
                        let mut indices = order.clone();
                        indices.sort_unstable();
                        assert!(indices.into_iter().eq(0..oracle.len()));
                        ordered = order.into_iter().map(|index| &oracle[index]).collect();
                    } else {
                        // Historical captures sort by serialized diagnostic.
                        // Compare the known parse and dependency phases first
                        // while retaining the rest of the historical sequence.
                        for resource in ordered.chunk_by_mut(|a, b| a["source"] == b["source"]) {
                            resource.sort_by_key(|issue| {
                                if issue["code"]
                                    == "org.eclipse.xtext.diagnostics.Diagnostic.Syntax"
                                {
                                    0
                                } else if issue["message"].as_str().is_some_and(|message| {
                                    message.starts_with("Couldn't resolve reference to Grammar ")
                                }) {
                                    1
                                } else {
                                    2
                                }
                            });
                        }
                    }
                }
                let mut expected: Vec<_> = ordered
                    .into_iter()
                    .map(|issue| {
                        (
                            format!(
                                "memory:{}",
                                issue["source"]
                                    .as_str()
                                    .unwrap_or_else(|| grammar["grammar"].as_str().unwrap())
                            ),
                            issue["start"].as_u64().unwrap() as usize,
                            issue["length"].as_u64().unwrap() as usize,
                            issue["message"].as_str().unwrap(),
                        )
                    })
                    .collect();
                if grammar["ordered_validation_errors"] != true {
                    observed.sort_unstable();
                    expected.sort_unstable();
                } else if grammar["unordered_validation_ties"] == true {
                    for diagnostics in [&mut observed, &mut expected] {
                        for tied in
                            diagnostics.chunk_by_mut(|a, b| a.0 == b.0 && a.1 == b.1 && a.2 == b.2)
                        {
                            tied.sort_unstable();
                        }
                    }
                }
                assert_eq!(observed, expected, "{}", grammar["grammar"]);
            }
            if expected.starts_with("Implicit cross-reference") {
                let error = errors
                    .iter()
                    .find(|error| error.message.contains(expected))
                    .unwrap();
                let declaration = grammar["parents"]
                    .as_array()
                    .and_then(|parents| parents.first())
                    .unwrap_or(&grammar);
                let authored = declaration["source"].as_str().unwrap();
                assert_eq!(
                    error.source,
                    format!("memory:{}", declaration["grammar"].as_str().unwrap())
                );
                let expected_span = if expected.contains("cannot supply arguments") {
                    "["
                } else {
                    "[k::Type]"
                };
                assert_eq!(&authored[error.start..error.end], expected_span);
            }
            if let Some(span) = grammar
                .get("validation_error_span")
                .or_else(|| grammar.get("generation_error_span"))
                .or_else(|| grammar["generation_error_spans"].as_array()?.last())
                .filter(|span| span.is_array())
            {
                let error = errors
                    .iter()
                    .find(|error| error.message.contains(expected))
                    .unwrap();
                if matches!(
                    expected,
                    "Duplicate hidden terminal"
                        | "A keyword cannot be empty."
                        | "Unknown classifier"
                        | "Couldn't resolve reference to EClassifier"
                ) || expected.starts_with("This rule illegally overrides ")
                {
                    assert_eq!(
                        error.source,
                        format!("memory:{}", grammar["grammar"].as_str().unwrap())
                    );
                }
                let authored = std::iter::once(&grammar)
                    .chain(grammar["parents"].as_array().into_iter().flatten())
                    .find(|input| {
                        error.source == format!("memory:{}", input["grammar"].as_str().unwrap())
                    })
                    .unwrap_or_else(|| panic!("Unknown diagnostic source: {error:?}"))["source"]
                    .as_str()
                    .unwrap();
                assert_eq!(
                    json!([
                        authored[..error.start].encode_utf16().count(),
                        authored[..error.end].encode_utf16().count()
                    ]),
                    *span,
                    "{error:?}"
                );
            }
            continue;
        }

        if grammar["grammar"] == "audit.ScalarContainment.xtext"
            || grammar["draft_exact_references"] == true
        {
            let policy = intersect_text::package::CompilationSourcePolicy::default();
            let definition =
                intersect_text::compiler::prepare_bundle_with_borrowed_authored_validation(
                    &migrated,
                    &migration,
                    Profile::NativeV82,
                    &[],
                    None,
                    policy,
                    policy,
                    &|_, _, _| Ok(()),
                )
                .unwrap();
            let cases = grammar["cases"].as_array().unwrap();
            if grammar["draft_exact_references"] == true {
                check_open_draft_exact_references(
                    &definition,
                    cases,
                    &grammar["exact_reference_units"],
                );
            } else {
                check_open_draft_scalar_containment(&definition, cases);
            }
        }
        let package = compiled_on_paired_model.unwrap_or_else(|| {
            compile(migrated, Profile::NativeV82)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", grammar["grammar"]))
        });
        if let Some(expected) = grammar.get("generated_feature_order") {
            let schema = &package.schema;
            let namespace = grammar["generated_namespace"].as_str().unwrap();
            let actual: std::collections::BTreeMap<_, _> = schema
                .declarations
                .iter()
                .filter(|(_, declaration)| declaration.namespace == namespace)
                .filter_map(|(class, declaration)| {
                    let info = schema.classes.get(class)?;
                    Some((&declaration.name, &info.feature_order))
                })
                .collect();
            assert_eq!(json!(actual), *expected, "{}", grammar["grammar"]);
        }
        if let Some(features) = grammar["generated_features"].as_array() {
            let schema = &package.schema;
            for expected in features {
                let owner = expected["owner"].as_str().unwrap();
                let name = expected["name"].as_str().unwrap();
                let namespace = expected["namespace"]
                    .as_str()
                    .or_else(|| grammar["generated_namespace"].as_str())
                    .unwrap();
                let (class, _) = schema
                    .declarations
                    .iter()
                    .find(|(_, declaration)| {
                        declaration.namespace == namespace && declaration.name == owner
                    })
                    .unwrap();
                let feature = &schema.classes[class].features[name];
                let target = if let Some(declaration) = schema.declarations.get(&feature.target) {
                    format!("{}#//{}", declaration.namespace, declaration.name)
                } else {
                    let name = if feature.target
                        == intersect_model::definitions::schema::EOBJECT_REFERENCE_TOP
                    {
                        "EObject"
                    } else {
                        assert!(!feature.reference);
                        assert!(
                            intersect_model::definitions::scalars::Builtin::named(&feature.target)
                                .is_some()
                        );
                        feature.target.as_str()
                    };
                    format!("http://www.eclipse.org/emf/2002/Ecore#//{name}")
                };
                let mut actual = json!({
                    "owner": owner, "name": name, "type": target, "reference": feature.reference,
                    "containment": feature.containment, "lower": feature.lower, "upper": feature.upper,
                    "unique": feature.unique,
                });
                if expected.get("namespace").is_some() {
                    actual["namespace"] = json!(namespace);
                }
                assert_eq!(actual, *expected, "{}", grammar["grammar"]);
            }
        }
        if let Some(name) = grammar["compiled_name"].as_str() {
            assert_eq!(package.grammar.as_ref().unwrap().name, name);
        }
        if grammar["grammar"] == "audit.RecursiveTerminal.xtext" {
            let terminal = &package.grammar.as_ref().unwrap().terminals["NESTED"];
            let nested = |depth: usize| format!("{}x{}", "(".repeat(depth), ")".repeat(depth));
            let sample = nested(24);
            assert_eq!(terminal.match_len(&sample).unwrap(), sample.len());
            assert!(
                terminal
                    .match_len_with_work(&sample, &mut Some(8))
                    .unwrap_err()
                    .contains("budget exceeded")
            );
            let deep = nested(4096);
            assert_eq!(terminal.match_len(&deep).unwrap(), deep.len());
        }
        if grammar["grammar"] == "audit.AnnotationsExported.xtext" {
            assert!(package.grammar.as_ref().unwrap().rules["Model"].exported);
        }
        if grammar["grammar"] == "audit.AnnotationsStacked.xtext" {
            let compilation = package.compilation.as_ref().unwrap();
            let retained = compilation
                .bundle
                .source(compilation.xtext.as_ref().unwrap())
                .unwrap();
            assert_eq!(retained.text, source);
            let syntax =
                intersect_text::grammar::syntax::parse(retained, Default::default()).unwrap();
            let annotations: Vec<_> = syntax.rules[0]
                .value
                .annotations
                .iter()
                .map(|annotation| &source[annotation.start..annotation.end])
                .collect();
            assert_eq!(annotations, ["@Extra", "@Final", "@Deprecated"]);
            assert!(
                package
                    .grammar
                    .as_ref()
                    .unwrap()
                    .final_rules
                    .contains("Model")
            );
        }
        let retained_package = (grammar["replay_retained_sources"] == true)
            .then(|| serde_json::from_value(json!(package)).unwrap());
        let archive_package = (options != Default::default()).then(|| {
            replay_configured_archive(
                &package,
                options,
                grammar["grammar"] == "audit.OrdinaryCaseDirect.xtext",
            )
        });
        let document = DocumentLanguage::prepare(
            archive_package
                .as_ref()
                .or(retained_package.as_ref())
                .unwrap_or(&package),
            Default::default(),
            AnalysisLimits::workbench(),
        )
        .unwrap();
        if let Some(name) = grammar["compiled_name"].as_str() {
            assert_eq!(document.package().grammar.as_ref().unwrap().name, name);
        }
        let resource_scope =
            (grammar["xtext_resource_scope"] == true).then(|| XtextResourceScope::new(&document));
        if let Some(expected) = grammar["grammar_warnings"].as_array() {
            let bundle = if let Some(inputs) = &package.xtext_inference {
                &inputs.bundle
            } else {
                &package.compilation.as_ref().unwrap().bundle
            };
            let key = |warning: &Value| {
                (
                    warning["source"].as_str().unwrap().to_owned(),
                    warning["start"].as_u64().unwrap(),
                )
            };
            let codes: Vec<_> = grammar["grammar_warning_codes"]
                .as_array()
                .map(|codes| codes.iter().map(Value::as_str).collect())
                .unwrap_or_else(|| vec![Some("org.eclipse.xtext.grammar.UsageOfDeprecatedRule")]);
            let mut actual = Vec::new();
            for warning in document.grammar_warnings() {
                if !codes.contains(&warning.issue_code()) {
                    continue;
                }
                let source = bundle.source(&warning.span.source).unwrap();
                let start = source.text[..warning.span.start].encode_utf16().count();
                let length = warning.span.text(bundle).unwrap().encode_utf16().count();
                let grammar =
                    intersect_text::grammar::syntax::grammar_name(source, Default::default())
                        .unwrap();
                let serialized = json!(warning);
                actual.push(json!({
                    "source": grammar.value, "severity": "WARNING", "code": serialized["code"],
                    "start": start, "length": length, "message": warning.message
                }));
            }
            actual.sort_by_key(key);
            let mut expected = expected.clone();
            expected.sort_by_key(key);
            assert_eq!(actual, expected);
        }
        if let Some(sets) = grammar["resource_sets"].as_array() {
            for case in sets {
                check_resource_links(&document, &grammar["resource_link_projection"], case);
                case_count += 1;
            }
        }

        if grammar["grammar"] == "audit.OrdinaryNullable.xtext" {
            let input = [Source {
                uri: "memory:nullable-terminal.model".into(),
                text: "b".into(),
            }];
            let limits = EvaluationLimits::workbench();
            let evaluation = intersect_text::evaluate_with_limits(&package, &input, limits);
            assert!(evaluation.diagnostics.iter().any(|diagnostic| {
                diagnostic
                    .message
                    .contains("Terminal matched without consuming input")
            }));
            let analysis = document.analyze_sources(&input, None, limits).unwrap();
            assert!(analysis.valid_model.is_none());
            let issues = analysis.snapshots[0].lexical_issues();
            assert_eq!(issues.len(), 1);
            assert_eq!((issues[0].utf16_start, issues[0].utf16_end), (0, 1));
        }

        if grammar["grammar"] == "audit.NullableScalar.xtext" {
            check_nullable_datatype_entry(&package, &document);
        }
        if grammar["grammar"] == "audit.RawEntryUnits.xtext" {
            check_raw_datatype_entry_units(
                &package,
                &document,
                include_str!(
                    "../../../fixtures/xtext/datatype-rules/raw-entry-units-observations.json"
                ),
                14,
            );
        }
        if grammar["grammar"] == "audit.NamedGuardedScalar.xtext" {
            check_raw_datatype_entry_units(
                &package,
                &document,
                include_str!(
                    "../../../fixtures/xtext/datatype-rules/named-guarded-scalar-observations.json"
                ),
                65,
            );
        }
        if let Some(name) = grammar["grammar"]
            .as_str()
            .and_then(|name| name.strip_suffix(".xtext"))
            && let Some((_, observations, cases)) = [
                (
                    "audit.NamedScalarK",
                    include_str!("../../../fixtures/xtext/datatype-rules/named-scalar-cutoff-observations.json"),
                    22,
                ),
                (
                    "audit.NamedLongScalarK",
                    include_str!("../../../fixtures/xtext/datatype-rules/named-long-scalar-observations.json"),
                    22,
                ),
                (
                    "audit.NamedDistinctScalarK",
                    include_str!("../../../fixtures/xtext/datatype-rules/named-distinct-scalar-observations.json"),
                    26,
                ),
                (
                    "audit.NamedPrefixScalar",
                    include_str!("../../../fixtures/xtext/datatype-rules/named-prefix-scalar-observations.json"),
                    24,
                ),
            ]
            .into_iter()
            .find(|(prefix, _, _)| name.starts_with(*prefix))
        {
            let rows: Vec<Value> = serde_json::from_str(observations).unwrap();
            let row = rows.iter().find(|row| row["grammar"] == name).unwrap();
            check_raw_datatype_entry_cases(&package, &document, row["cases"].as_array().unwrap(), cases);
        }
        if grammar["grammar"] == "audit.ScalarEntryRecovery.xtext" {
            check_raw_datatype_entry_units(
                &package,
                &document,
                include_str!(
                    "../../../fixtures/xtext/datatype-rules/scalar-entry-recovery-observations.json"
                ),
                48,
            );
        }
        if grammar["grammar"] == "audit.RecursiveScalar.xtext" {
            let result = intersect_text::evaluate_with_limits(
                &package,
                &[Source {
                    uri: "memory:datatype-depth.model".into(),
                    text: "root ((A))".into(),
                }],
                EvaluationLimits {
                    nesting: 2,
                    ..EvaluationLimits::workbench()
                },
            );
            assert!(
                result
                    .diagnostics
                    .iter()
                    .any(|d| d.message.contains("Model nesting budget exceeded")),
                "{:?}",
                result.diagnostics
            );
        }

        let limits = EvaluationLimits::workbench();
        for case in grammar["cases"].as_array().unwrap() {
            let input = [Source {
                uri: "memory:datatype.model".into(),
                text: case["text"].as_str().unwrap().into(),
            }];
            if let Some(nonterminating) = case.get("nonterminating") {
                const NO_PROGRESS: &str = "Non-consuming grammar repetition";
                let strict_error = nonterminating["intersect_strict_error"]
                    .as_str()
                    .unwrap_or(NO_PROGRESS);
                let bounded = intersect_text::evaluate_with_limits(&package, &input, limits);
                let unbounded = intersect_text::evaluate(&package, &input);
                for evaluation in [bounded, unbounded] {
                    assert!(evaluation.model.elements.is_empty(), "{case}");
                    assert_eq!(evaluation.diagnostics.len(), 1, "{case}");
                    assert_eq!(evaluation.diagnostics[0].message, strict_error, "{case}");
                }
                assert_eq!(
                    document
                        .analyze_sources(&input, None, limits)
                        .err()
                        .as_deref(),
                    Some(NO_PROGRESS),
                    "{case}"
                );
                case_count += 1;
                continue;
            }
            if let Some(class) = case["abstract_class"].as_str() {
                let expected = format!("Cannot instantiate abstract class {class}");
                let evaluation = intersect_text::evaluate_with_limits(&package, &input, limits);
                assert!(evaluation.model.elements.is_empty(), "{case}");
                assert_eq!(evaluation.diagnostics.len(), 1, "{case}");
                assert_eq!(evaluation.diagnostics[0].message, expected, "{case}");
                assert_eq!(evaluation.diagnostics[0].source, input[0].uri, "{case}");
                let error = document.analyze_sources(&input, None, limits).err();
                assert_eq!(error.as_deref(), Some(expected.as_str()), "{case}");
                if let Some(good) = grammar["cases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|case| case["accepted"] == true)
                {
                    let good_source = |uri: &str| Source {
                        uri: uri.into(),
                        text: good["text"].as_str().unwrap().into(),
                    };
                    let sources = [
                        good_source("memory:valid-before.model"),
                        input[0].clone(),
                        good_source("memory:valid-after.model"),
                    ];
                    let batch = intersect_text::evaluate_with_limits(&package, &sources, limits);
                    assert_eq!(batch.diagnostics, evaluation.diagnostics, "{case}");
                    let resources: std::collections::BTreeSet<_> = batch
                        .model
                        .elements
                        .iter()
                        .map(|element| element.resource.as_str())
                        .collect();
                    assert_eq!(
                        resources,
                        [sources[0].uri.as_str(), sources[2].uri.as_str()].into(),
                        "{case}"
                    );
                }
                case_count += 1;
                continue;
            }
            // The Java harness counts an input as accepted only when it has
            // an EObject root. A clean parser run can also return no object.
            let rootless = case["model"].is_null()
                && case["syntax_diagnostics"]
                    .as_array()
                    .is_some_and(Vec::is_empty);
            let syntax_accepted = case["accepted"].as_bool().unwrap() || rootless;
            let validation = case["structural_validation"].as_array();
            let linking = case["link_diagnostics"].as_array();
            let expected = syntax_accepted
                && validation.is_none_or(Vec::is_empty)
                && linking.is_none_or(Vec::is_empty);
            let evaluation = if let Some(scope) = &resource_scope {
                let package = document.package();
                let stored = evaluate_stored_with_linking_context(
                    package,
                    &input,
                    limits,
                    None,
                    None,
                    &intersect_model::query::PackageDerived(package),
                    &mut LinkingContext {
                        resolver: scope,
                        work: &mut QueryBudget::new(100_000),
                    },
                )
                .unwrap();
                Evaluation {
                    model: stored.store.into_model().unwrap(),
                    diagnostics: stored.evaluation.diagnostics,
                    references: stored.evaluation.references,
                    derived: stored.evaluation.derived,
                }
            } else {
                intersect_text::evaluate_with_limits(&package, &input, limits)
            };
            if resource_scope.is_none() && (retained_package.is_some() || archive_package.is_some())
            {
                let reopened =
                    intersect_text::evaluate_with_limits(document.package(), &input, limits);
                assert_eq!(
                    json!(reopened),
                    json!(evaluation),
                    "reopened compact evaluation of {}: {case}",
                    grammar["grammar"]
                );
            }
            if compare_unbounded {
                let unbounded = intersect_text::evaluate(&package, &input);
                assert_eq!(
                    json!(unbounded),
                    json!(evaluation),
                    "{}: {case}",
                    grammar["grammar"]
                );
            }
            let compare_unordered_membership = case["compare_unordered_membership"] == true;
            let is_unordered_membership_failure = |message: &str| {
                compare_unordered_membership && xtext_unordered_membership_failure(message)
            };
            let compare_first_lexical_message =
                case["compare_compact_first_lexical_message"] == true;
            if grammar["compare_compact_syntax_messages"] == true
                || case["compare_compact_syntax_messages"] == true
                || compare_first_lexical_message
            {
                let messages: Vec<_> = evaluation
                    .diagnostics
                    .iter()
                    .map(|d| d.message.as_str())
                    .collect();
                let oracle = case["syntax_diagnostics"].as_array().unwrap();
                let oracle = if compare_first_lexical_message {
                    &oracle[..1]
                } else {
                    oracle.as_slice()
                };
                let oracle_messages: Vec<String> = oracle
                    .iter()
                    .map(|issue| {
                        let message = &issue["message"];
                        if let Some(units) = message["utf16_units"].as_array() {
                            // Compact diagnostics expose a UTF-8 display string.
                            // Document diagnostics are checked against the exact units below.
                            char::decode_utf16(
                                units
                                    .iter()
                                    .map(|unit| u16::try_from(unit.as_u64().unwrap()).unwrap()),
                            )
                            .map(|unit| match unit {
                                Ok(character) => character.to_string(),
                                Err(error) => format!("\\u{:04X}", error.unpaired_surrogate()),
                            })
                            .collect()
                        } else {
                            let message = message.as_str().unwrap();
                            if is_unordered_membership_failure(message) {
                                "Required unordered group member is missing".to_owned()
                            } else {
                                message.to_owned()
                            }
                        }
                    })
                    .collect();
                assert_eq!(messages, oracle_messages, "{case}");
                if !syntax_accepted && case["model"].is_array() {
                    // Compact evaluation rolls back objects and references
                    // even when the recovered token stream constructs a root.
                    assert!(evaluation.model.elements.is_empty(), "{case}");
                    assert!(evaluation.references.is_empty(), "{case}");
                }
                if compare_first_lexical_message
                    || grammar["compare_compact_syntax_ranges"] == true
                    || case["compare_compact_syntax_ranges"] == true
                {
                    let positions: Vec<_> = evaluation
                        .diagnostics
                        .iter()
                        .map(|issue| {
                            let text = input[0].text.as_str();
                            (
                                text[..issue.start].encode_utf16().count(),
                                text[..issue.end].encode_utf16().count(),
                            )
                        })
                        .collect();
                    let oracle_positions: Vec<_> = oracle
                        .iter()
                        .map(|issue| {
                            (
                                issue["utf16_start"].as_u64().unwrap() as usize,
                                issue["utf16_end"].as_u64().unwrap() as usize,
                            )
                        })
                        .collect();
                    assert_eq!(positions, oracle_positions, "{case}");
                }
                if let Some(limit) = case["compact_token_limit"].as_u64() {
                    let limit = usize::try_from(limit).unwrap();
                    let bounded_messages = |token_limit| {
                        intersect_text::evaluate_with_limits(
                            &package,
                            &input,
                            EvaluationLimits {
                                tokens_per_resource: Some(token_limit),
                                ..limits
                            },
                        )
                        .diagnostics
                        .into_iter()
                        .map(|d| d.message)
                        .collect::<Vec<_>>()
                    };
                    assert_eq!(bounded_messages(limit), oracle_messages[..1], "{case}");
                    assert_eq!(bounded_messages(limit + 1), oracle_messages, "{case}");
                    assert_eq!(
                        bounded_messages(limit.checked_sub(1).unwrap()),
                        ["Token budget exceeded"],
                        "{case}"
                    );
                }
            }
            let analysis = if let Some(scope) = &resource_scope {
                document.analyze_sources_with_services(
                    &input,
                    limits,
                    &mut DocumentServices {
                        linking: Some(&mut LinkingContext {
                            resolver: scope,
                            work: &mut QueryBudget::new(100_000),
                        }),
                        ..Default::default()
                    },
                )
            } else {
                document.analyze_sources(&input, None, limits)
            }
            .unwrap_or_else(|error| panic!("{case}: {error}"));
            let recovered_rows = analysis.recovered.as_ref().map_or_else(Vec::new, |graph| {
                containment_order(
                    &package.schema,
                    graph
                        .resources
                        .values()
                        .flat_map(|resource| resource.roots.iter().map(String::as_str)),
                    graph
                        .objects
                        .iter()
                        .map(|object| (object.id(), object.class(), object.values())),
                )
            });
            let snapshot = &analysis.snapshots[0];
            if let Some(units) = grammar["exact_reference_units"].as_array() {
                let exact = json!({"kind": "utf16_string", "units": units});
                let references = &snapshot.parse_stage().references;
                let reference_count = grammar["reference_count"].as_u64().unwrap_or(1) as usize;
                assert_eq!(references.len(), reference_count, "{case}");
                let mut exact_references = references
                    .iter()
                    .filter_map(|reference| reference.exact_spelling.as_deref());
                assert_eq!(exact_references.next(), Some(&exact), "{case}");
                assert_eq!(exact_references.next(), None, "{case}");
                if reference_count > 1 {
                    assert_eq!(references[0].spelling, references[1].spelling, "{case}");
                    for (index, reference) in references.iter().enumerate() {
                        assert_eq!(reference.index, Some(index), "{case}");
                    }
                }
                if syntax_accepted && linking.is_some_and(|issues| !issues.is_empty()) {
                    let evaluated =
                        intersect_text::evaluate_stored(&package, &input, limits).unwrap();
                    let unresolved = &evaluated.evaluation.unresolved_references;
                    assert_eq!(unresolved.len(), 1, "{case}");
                    assert_eq!(
                        unresolved[0].exact_spelling.as_ref(),
                        Some(&exact),
                        "{case}"
                    );
                }
            }
            let compare_syntax_messages = case["compare_syntax_messages"]
                .as_bool()
                .unwrap_or(grammar["compare_syntax_messages"] == true);
            assert!(
                !compare_unordered_membership || compare_syntax_messages,
                "{case}"
            );
            // Compare the rejected membership decision without matching
            // generated Java rule and accessor names in Rust diagnostics.
            let xtext_syntax_message = |message: &Value| {
                if message
                    .as_str()
                    .is_some_and(is_unordered_membership_failure)
                {
                    json!("Required unordered group member is missing")
                } else {
                    message.clone()
                }
            };
            let syntax_message = |issue: &intersect_text::document::SyntaxIssue| {
                issue.message_utf16.as_ref().map_or_else(
                    || json!(issue.message),
                    |units| json!({"utf16_units": units}),
                )
            };
            if compare_syntax_messages {
                let messages: Vec<_> = snapshot
                    .syntax_diagnostics()
                    .map(|diagnostic| syntax_message(diagnostic.unwrap().issue))
                    .collect();
                let oracle = case["syntax_diagnostics"].as_array().unwrap();
                let expected: Vec<_> = oracle
                    .iter()
                    .map(|issue| xtext_syntax_message(&issue["message"]))
                    .collect();
                if compare_unordered_membership {
                    assert!(
                        oracle
                            .iter()
                            .zip(&expected)
                            .any(|(issue, expected)| &issue["message"] != expected),
                        "{case}"
                    );
                }
                assert_eq!(messages, expected, "{case}");
                assert_eq!(snapshot.syntax_issues().len(), expected.len(), "{case}");
            }
            if grammar["grammar"] == "audit.ParserCardinalityMatrix.xtext" && case_count == 0 {
                let spellings: std::collections::BTreeSet<_> = analysis.snapshots[0]
                    .origins()
                    .iter()
                    .filter_map(|origin| origin.expression.as_ref())
                    .filter(|span| span.source.uri == "memory:audit.ParserCardinalityMatrix.xtext")
                    .map(|span| &source[span.start..span.end])
                    .collect();
                for operand in ["'tag'?", "'tag'*", "'tag'+"] {
                    assert!(
                        spellings.contains(operand),
                        "Missing grammar origin: {operand}"
                    );
                }
            }
            assert_eq!(
                evaluation.diagnostics.is_empty(),
                expected,
                "{case}: {:?}",
                evaluation.diagnostics
            );
            assert_eq!(
                analysis.valid_model.is_some(),
                expected,
                "{case}: {:?}",
                analysis.diagnostics
            );
            if let Some(linking) = linking {
                let snapshot = &analysis.snapshots[0];
                if grammar["grammar"] == "audit.ScalarContainment.xtext" {
                    assert_eq!(snapshot.document().text(), input[0].text);
                    assert_eq!(
                        snapshot.parse_stage().objects.len(),
                        case["model"].as_array().unwrap().len(),
                        "{case}"
                    );
                }
                let java_span = |issue: &Value| {
                    (
                        issue["utf16_start"].as_u64().unwrap() as usize,
                        issue["utf16_end"].as_u64().unwrap() as usize,
                    )
                };
                let syntax: Vec<_> = case["syntax_diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(java_span)
                    .collect();
                let observed_syntax: Vec<_> = snapshot
                    .syntax_issues()
                    .iter()
                    .map(|issue| (issue.range.start, issue.range.end))
                    .collect();
                assert_eq!(observed_syntax, syntax, "{case}");
                let normalized_spans =
                    |diagnostics: &[intersect_model::definitions::schema::Diagnostic]| {
                        let mut spans: Vec<_> = diagnostics
                            .iter()
                            .filter(|issue| {
                                validation.is_none()
                                    || generated_structural_issue(&issue.message).is_none()
                            })
                            .map(|issue| {
                                let start = input[0].text[..issue.start].encode_utf16().count();
                                let end = input[0].text[..issue.end].encode_utf16().count();
                                (start, end)
                            })
                            .collect();
                        spans.sort_unstable();
                        spans
                    };
                use intersect_model::core::text_document::TextRange;
                let document = snapshot.document();
                let byte_cover_in_units = |(start, end)| {
                    let is_scalar_boundary = |offset| {
                        document
                            .utf8_range(TextRange {
                                start: offset,
                                end: offset,
                            })
                            .unwrap()
                            .is_some()
                    };
                    (
                        start - usize::from(!is_scalar_boundary(start)),
                        end + usize::from(!is_scalar_boundary(end)),
                    )
                };
                let mut combined: Vec<_> = linking
                    .iter()
                    .map(java_span)
                    .map(|(start, end)| {
                        let range = TextRange { start, end };
                        let cover = byte_cover_in_units((start, end));
                        if cover == (start, end) {
                            return cover;
                        }
                        // The public diagnostic reports a UTF-8 byte cover.
                        // The retained feature node still marks the exact units.
                        assert!(
                            snapshot.feature_nodes().iter().any(|feature| {
                                snapshot.parse_stage().references.iter().any(|reference| {
                                    reference.active
                                        && reference.owner == feature.owner
                                        && reference.field == feature.feature
                                }) && document
                                    .node(&document.handle(feature.node).unwrap())
                                    .unwrap()
                                    .range
                                    == range
                            }),
                            "{case}"
                        );
                        cover
                    })
                    .collect();
                combined.sort_unstable();
                if syntax_accepted {
                    assert_eq!(
                        normalized_spans(&evaluation.diagnostics),
                        combined,
                        "{case}"
                    );
                }
                combined.extend(syntax.into_iter().map(byte_cover_in_units));
                combined.sort_unstable();
                assert_eq!(normalized_spans(&analysis.diagnostics), combined, "{case}");
                if !expected {
                    let mut expected_graph = case["model"].as_array().unwrap().clone();
                    assert_eq!(recovered_rows.len(), expected_graph.len(), "{case}");
                    let values: Vec<_> = recovered_rows
                        .iter()
                        .zip(&mut expected_graph)
                        .map(|((id, _, fields), expected)| {
                            let mut values = (*fields).clone();
                            for (feature, value) in expected["values"].as_object_mut().unwrap() {
                                let normalize =
                                    |actual: &mut Value, expected: &mut Value, index| {
                                        let reference = snapshot
                                            .parse_stage()
                                            .references
                                            .iter()
                                            .find(|reference| {
                                                reference.active
                                                    && reference.owner == *id
                                                    && reference.field == *feature
                                                    && reference.index == index
                                            })
                                            .unwrap();
                                        assert_eq!(
                                            *actual,
                                            json!(format!("?{}", reference.spelling)),
                                            "{case}"
                                        );
                                        *actual = Value::Null;
                                        *expected = Value::Null;
                                    };
                                if value["external"].is_string() {
                                    normalize(values.get_mut(feature).unwrap(), value, None);
                                } else if let Some(expected) = value.as_array_mut()
                                    && expected.iter().any(|item| item["external"].is_string())
                                {
                                    let actual =
                                        values.get_mut(feature).unwrap().as_array_mut().unwrap();
                                    assert_eq!(actual.len(), expected.len(), "{case}");
                                    for (index, (actual, expected)) in
                                        actual.iter_mut().zip(expected).enumerate()
                                    {
                                        if expected["external"].is_string() {
                                            normalize(actual, expected, Some(index));
                                        }
                                    }
                                }
                            }
                            values
                        })
                        .collect();
                    let recovered = project_generated_graph(
                        &package.schema,
                        recovered_rows
                            .iter()
                            .zip(&values)
                            .map(|((id, class, _), values)| (*id, *class, values)),
                    );
                    assert_eq!(recovered, expected_graph, "{case}");
                }
            }
            if case["resource_index"].is_array() {
                use intersect_model::core::query::QueryBudget;

                let model = &analysis.valid_model.as_ref().unwrap().model;
                let index = document
                    .resource_index(model, &input[0].uri, &mut QueryBudget::new(10_000))
                    .unwrap();
                let projected: Vec<_> = index
                    .iter()
                    .map(|entry| {
                        let object = model
                            .elements
                            .iter()
                            .find(|object| object.id == entry.object)
                            .unwrap();
                        assert_eq!(object.class, entry.class);
                        json!({"name": entry.name, "class": entry.class})
                    })
                    .collect();
                assert_eq!(json!(projected), case["resource_index"], "{case}");
                if case_count == 0 {
                    assert!(
                        document
                            .resource_index(model, &input[0].uri, &mut QueryBudget::new(1))
                            .unwrap_err()
                            .contains("budget")
                    );
                    let other = Source {
                        uri: "memory:other.model".into(),
                        text: input[0].text.clone(),
                    };
                    let combined = document
                        .analyze_sources(&[input[0].clone(), other], None, limits)
                        .unwrap()
                        .valid_model
                        .unwrap()
                        .model;
                    assert_eq!(
                        document
                            .resource_index(&combined, &input[0].uri, &mut QueryBudget::new(10_000))
                            .unwrap(),
                        index
                    );
                }
            }
            if let Some(expected_leaves) = case["leaves"].as_array() {
                use intersect_model::core::text_document::NodeKind;

                let document = snapshot.document();
                let units: Vec<_> = document.text().encode_utf16().collect();
                let leaves: Vec<_> = document
                    .nodes()
                    .iter()
                    .filter(|node| node.kind == NodeKind::Leaf)
                    .enumerate()
                    .map(|(index, node)| {
                        // Xtext stores the message on the leaf. Intersect
                        // stores its diagnostic index. Compare attachment here
                        // and check the diagnostic ranges separately.
                        let syntax_error = if compare_syntax_messages {
                            node.data
                                .syntax_error
                                .map(|index| syntax_message(&snapshot.syntax_issues()[index]))
                        } else if let Some(message) = expected_leaves
                            .get(index)
                            .and_then(|leaf| leaf["syntax_error"].as_str())
                        {
                            node.data.syntax_error.map(|_| json!(message))
                        } else {
                            node.data.syntax_error.map(|index| json!(index))
                        };
                        let leaf_units = &units[node.range.start..node.range.end];
                        let text = String::from_utf16(leaf_units).map_or_else(
                            |_| json!({"utf16_units": leaf_units}),
                            |text| json!(text),
                        );
                        json!({
                            "text": text,
                            "hidden": node.data.hidden,
                            "utf16_start": node.range.start,
                            "utf16_end": node.range.end,
                            "syntax_error": syntax_error,
                        })
                    })
                    .collect();
                if compare_unordered_membership {
                    let mut expected = expected_leaves.clone();
                    for leaf in &mut expected {
                        leaf["syntax_error"] = xtext_syntax_message(&leaf["syntax_error"]);
                    }
                    assert_eq!(leaves, expected, "{case}");
                } else {
                    assert_eq!(&leaves, expected_leaves, "{case}");
                }
            }
            if linking.is_none()
                && !syntax_accepted
                && (compare_recovery
                    || matches!(
                        grammar["grammar"].as_str(),
                        Some("audit.GroupedLocalScalars.xtext" | "audit.GroupedMixedScalars.xtext")
                    ))
            {
                let ranges: Vec<_> = if grammar["preserve_isolated_string_units"] == true {
                    snapshot
                        .syntax_diagnostics()
                        .map(|diagnostic| {
                            let range = diagnostic.unwrap().utf16;
                            json!([range.start, range.end])
                        })
                        .collect()
                } else {
                    analysis
                        .diagnostics
                        .iter()
                        .map(|diagnostic| {
                            let start = input[0].text[..diagnostic.start].encode_utf16().count();
                            let end = input[0].text[..diagnostic.end].encode_utf16().count();
                            json!([start, end])
                        })
                        .collect()
                };
                let expected_ranges: Vec<_> = case["syntax_diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|issue| json!([issue["utf16_start"], issue["utf16_end"]]))
                    .collect();
                assert_eq!(ranges, expected_ranges, "{case}");
                let recovered =
                    project_generated_graph(&package.schema, recovered_rows.iter().copied());
                if case["model"].is_null() {
                    assert!(recovered.is_empty(), "{case}: {recovered:?}");
                } else {
                    assert_eq!(json!(recovered), case["model"], "{case}");
                }
            }
            if let Some(problems) = validation {
                assert_eq!(
                    analysis.snapshots[0].syntax_issues().is_empty(),
                    syntax_accepted
                );
                if syntax_accepted {
                    let mut expected: Vec<_> = problems
                        .iter()
                        .map(|problem| {
                            assert_eq!(problem["severity"], 4);
                            let features = problem["features"].as_array().unwrap();
                            let code = problem["code"].as_u64().unwrap();
                            match code {
                                1 => assert_eq!(features.len(), 1),
                                16 => assert_eq!(features.len(), 2),
                                _ => panic!("Unexpected structural issue: {problem}"),
                            }
                            (code, features.last().unwrap().as_str().unwrap())
                        })
                        .collect();
                    expected.sort_unstable();
                    for diagnostics in [&analysis.diagnostics, &evaluation.diagnostics] {
                        let mut actual: Vec<_> = diagnostics
                            .iter()
                            .filter_map(|diagnostic| {
                                let issue = generated_structural_issue(&diagnostic.message);
                                assert!(
                                    issue.is_some() || linking.is_some(),
                                    "{case}: {diagnostic:?}"
                                );
                                issue
                            })
                            .collect();
                        actual.sort_unstable();
                        assert_eq!(actual, expected, "{case}: {diagnostics:?}");
                    }
                }
                if syntax_accepted && !problems.is_empty() && linking.is_none() {
                    let recovered =
                        project_generated_graph(&package.schema, recovered_rows.iter().copied());
                    assert_eq!(json!(recovered), case["model"], "{case}");
                }
            }
            if grammar["grammar"] == "audit.LocalId.xtext" && !expected {
                let issues = analysis.snapshots[0].lexical_issues();
                let spans: Vec<_> = issues
                    .iter()
                    .map(|issue| json!([issue.utf16_start, issue.utf16_end]))
                    .collect();
                let expected_spans: Vec<_> = case["syntax_diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|issue| json!([issue["utf16_start"], issue["utf16_end"]]))
                    .collect();
                assert_eq!(spans, expected_spans, "{case}");
                assert_eq!(issues[0].expected, Some(u16::from(b'w')));
            }
            if !expected {
                if let Some(expected) = case["set_state"].as_array() {
                    let mut model = intersect_model::model::Model {
                        schema_revision: package.schema.revision.clone(),
                        ..Default::default()
                    };
                    if let Some(graph) = &analysis.recovered {
                        model.elements = serde_json::from_value(json!(graph.objects)).unwrap();
                        model.resources = graph.resources.clone();
                    }
                    check_generated_set_state(
                        &package.schema,
                        &model,
                        &recovered_rows,
                        expected,
                        case,
                    );
                }
                println!(
                    "RECOVERY {}",
                    json!({
                        "grammar":grammar["grammar"], "text":case["text"],
                        "java":case["model"], "rust":analysis.recovered,
                        "diagnostics":analysis.diagnostics,
                        "syntax":analysis.snapshots[0].syntax_issues(),
                    })
                );
            }
            if expected {
                if let Some(text) = case["text"]
                    .as_str()
                    .and_then(|text| grammar["canonical_outputs"].get(text))
                    .and_then(Value::as_str)
                {
                    let language = DocumentLanguage::prepare(
                        retained_package.as_ref().unwrap_or(&package),
                        Default::default(),
                        AnalysisLimits::workbench(),
                    )
                    .unwrap();
                    let output = CanonicalSerializer::new(language, limits, Default::default())
                        .serialize(&analysis.valid_model.as_ref().unwrap().model)
                        .unwrap_or_else(|error| panic!("{case}: {error}"));
                    assert_eq!(output.sources[0].text, text, "{case}");
                }
                for result in [evaluation, analysis.valid_model.unwrap()] {
                    let rows = containment_order(
                        &package.schema,
                        result
                            .model
                            .resources
                            .values()
                            .flat_map(|resource| resource.roots.iter().map(String::as_str)),
                        result.model.elements.iter().map(|element| {
                            assert_eq!(
                                element.type_identity,
                                package.schema.identity(&element.class),
                                "{case}"
                            );
                            (element.id.as_str(), element.class.as_str(), &element.values)
                        }),
                    );
                    if let Some(expected) = case["set_state"].as_array() {
                        check_generated_set_state(
                            &package.schema,
                            &result.model,
                            &rows,
                            expected,
                            case,
                        );
                    }
                    let model = project_generated_graph(&package.schema, rows.into_iter());
                    if rootless {
                        assert!(model.is_empty(), "{case}: {model:?}");
                    } else {
                        assert_eq!(json!(model), case["model"], "{case}");
                    }
                }
            }
            case_count += 1;
        }
    }
    assert_eq!(case_count, cases);
}

fn check_generated_set_state(
    schema: &intersect_model::definitions::schema::Schema,
    model: &intersect_model::model::Model,
    rows: &[PredictionGraphRow<'_>],
    expected: &[serde_json::Value],
    case: &serde_json::Value,
) {
    let actual: Vec<Vec<&str>> = rows
        .iter()
        .map(|(id, _, values)| {
            values
                .keys()
                .filter(|name| model.is_set(schema, id, name).unwrap())
                .map(String::as_str)
                .collect()
        })
        .collect();
    assert_eq!(json!(actual).as_array().unwrap(), expected, "{case}");
}

fn check_open_draft_exact_references(
    definition: &intersect_text::preparation::PreparedLanguageDefinition<'_>,
    cases: &[serde_json::Value],
    units: &serde_json::Value,
) {
    use intersect_model::core::frozen::{FrozenStore, Metamodel};
    use intersect_text::draft::{
        DraftLanguage, GrammarPolicy, OpenDraftCapability, StringRuleConversion,
    };
    use std::sync::Arc;

    let grammar = GrammarPolicy::new(definition);
    let capability = OpenDraftCapability::new(definition, &grammar).unwrap();
    let language =
        DraftLanguage::bind(definition, &capability, AnalysisLimits::workbench()).unwrap();
    let metamodel = Arc::new(Metamodel::freeze(definition.schema()).unwrap());
    let expected = json!({"kind": "utf16_string", "units": units});
    for case in cases {
        let source = Source {
            uri: "memory:exact-reference.model".into(),
            text: case["text"].as_str().unwrap().into(),
        };
        let mut store = FrozenStore::new(metamodel.clone());
        let (parsed, proxies, _) = language
            .parse_runtime_into(
                &source,
                EvaluationLimits::workbench(),
                &mut store,
                &mut QueryBudget::new(200_000),
            )
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert!(
            parsed.diagnostics.is_empty(),
            "{case}: {:?}",
            parsed.diagnostics
        );
        assert_eq!(proxies, 1, "{case}");
        let [reference] = parsed.unresolved_references.as_slice() else {
            panic!("{case}: {:?}", parsed.unresolved_references);
        };
        assert_eq!(reference.exact_spelling.as_ref(), Some(&expected), "{case}");
        assert_eq!(reference.conversion_error, None, "{case}");
        assert_eq!(reference.feature, "target", "{case}");
    }

    if definition.grammar().unwrap().rules.contains_key("Lower") {
        struct Utf8Names;
        impl StringRuleConversion for Utf8Names {
            fn supports(&self, _: &intersect_text::grammar::Grammar, rule: &str) -> bool {
                rule == "Lower"
            }

            fn convert(
                &self,
                _: &intersect_text::grammar::Grammar,
                _: &str,
                spelling: &str,
                _: &mut QueryBudget,
            ) -> Result<Option<String>, String> {
                Ok(Some(spelling.to_owned()))
            }
        }

        let capability = capability.with_string_rules(&Utf8Names);
        let language =
            DraftLanguage::bind(definition, &capability, AnalysisLimits::workbench()).unwrap();
        let mut store = FrozenStore::new(metamodel);
        let source = Source {
            uri: "memory:exact-reference.model".into(),
            text: cases[0]["text"].as_str().unwrap().into(),
        };
        let (parsed, proxies, _) = language
            .parse_runtime_into(
                &source,
                EvaluationLimits::workbench(),
                &mut store,
                &mut QueryBudget::new(200_000),
            )
            .unwrap();
        assert_eq!(proxies, 1);
        let reference = &parsed.unresolved_references[0];
        assert!(reference.exact_spelling.is_none());
        assert_eq!(
            reference.conversion_error.as_deref(),
            Some("Datatype spelling contains an isolated UTF-16 unit")
        );
    }
}

fn check_open_draft_scalar_containment(
    definition: &intersect_text::preparation::PreparedLanguageDefinition<'_>,
    cases: &[serde_json::Value],
) {
    use intersect_model::core::{
        frozen::{FrozenStore, Metamodel},
        query::QueryBudget,
        storage,
    };
    use intersect_text::draft::{DraftLanguage, GrammarPolicy, OpenDraftCapability};
    use serde_json::Value;
    use std::sync::Arc;

    let policy = GrammarPolicy::new(definition);
    let capability = OpenDraftCapability::new(definition, &policy).unwrap();
    let language =
        DraftLanguage::bind(definition, &capability, AnalysisLimits::workbench()).unwrap();
    let metamodel = Arc::new(Metamodel::freeze(definition.schema()).unwrap());
    for case in cases {
        let source = Source {
            uri: "memory:draft-scalar-containment.model".into(),
            text: case["text"].as_str().unwrap().into(),
        };
        let mut store = FrozenStore::new(metamodel.clone());
        if source.text == "node a owns { node b } owns { node c }" {
            let attempt = storage::ModelStore::begin(&mut store).unwrap();
            let incomplete = Source {
                uri: source.uri.clone(),
                text: source.text.strip_suffix('}').unwrap().into(),
            };
            let (rejected, pending, _) = language
                .parse_runtime_into(
                    &incomplete,
                    EvaluationLimits::workbench(),
                    &mut store,
                    &mut QueryBudget::new(200_000),
                )
                .unwrap();
            assert!(!rejected.diagnostics.is_empty());
            assert_eq!(pending, 0);
            assert!(storage::export(&store).unwrap().elements.is_empty());
            storage::ModelStore::rollback(&mut store, &attempt).unwrap();
        }
        let (evaluation, pending, _) = language
            .parse_runtime_into(
                &source,
                EvaluationLimits::workbench(),
                &mut store,
                &mut QueryBudget::new(200_000),
            )
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert!(
            evaluation.diagnostics.is_empty(),
            "{case}: {:?}",
            evaluation.diagnostics
        );
        let mut expected = case["model"].as_array().unwrap().clone();
        // Cross-references are still pending at the draft construction boundary.
        let mut expected_pending = 0;
        for object in &mut expected {
            for name in ["next", "previous"] {
                if let Some(slot) = object["values"].get_mut(name) {
                    expected_pending += usize::from(!slot.is_null());
                    *slot = Value::Null;
                }
            }
        }
        assert_eq!(pending, expected_pending, "{case}");
        assert_eq!(
            evaluation.unresolved_references.len(),
            expected_pending,
            "{case}"
        );
        let mut model = storage::export(&store).unwrap();
        for reference in evaluation.unresolved_references {
            let object = model
                .elements
                .iter_mut()
                .find(|object| object.id == reference.owner)
                .unwrap();
            assert_eq!(
                &source.text[reference.start..reference.end],
                reference.spelling
            );
            let field = object.values.get_mut(&reference.feature).unwrap();
            assert_eq!(*field, json!(format!("?{}", reference.spelling)));
            *field = Value::Null;
        }
        let graph = project_generated_graph(
            definition.schema(),
            model
                .elements
                .iter()
                .map(|object| (object.id.as_str(), object.class.as_str(), &object.values)),
        );
        assert_eq!(graph, expected, "{case}");
    }
}

fn generated_structural_issue(message: &str) -> Option<(u64, &str)> {
    if let Some(name) = message.strip_prefix("Multiplicity violation: ") {
        name.rsplit_once('.').map(|(_, feature)| (1, feature))
    } else if let Some(name) = message.strip_prefix("Missing reciprocal opposite ") {
        name.rsplit_once('/').map(|(_, feature)| (16, feature))
    } else {
        None
    }
}

fn check_resource_links(
    document: &DocumentLanguage,
    projection: &serde_json::Value,
    case: &serde_json::Value,
) {
    use intersect_model::core::query::QueryBudget;
    use intersect_text::{
        evaluate_stored_with_linking_context,
        linking::{LinkingContext, XtextResourceScope},
    };

    let sources: Vec<_> = case["sources"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(index, source)| Source {
            uri: format!("memory:/{index}.lexicaltest"),
            text: source.as_str().unwrap().into(),
        })
        .collect();
    let package = document.package();
    let scope = XtextResourceScope::new(document);
    let visibility = case["visible_resources"].as_array().map(|rows| {
        sources
            .iter()
            .zip(rows)
            .map(|(origin, row)| {
                let visible = row
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|index| sources[index.as_u64().unwrap() as usize].uri.clone())
                    .collect();
                (origin.uri.clone(), visible)
            })
            .collect()
    });
    let scope = match &visibility {
        Some(visibility) => scope.with_visible_resources(visibility),
        None => scope,
    };
    let mut budget = QueryBudget::new(100_000);
    let evaluated = evaluate_stored_with_linking_context(
        package,
        &sources,
        EvaluationLimits::workbench(),
        None,
        None,
        &intersect_model::query::PackageDerived(package),
        &mut LinkingContext {
            resolver: &scope,
            work: &mut budget,
        },
    )
    .unwrap();
    if case["unqualified_lookup"] == true {
        let default =
            intersect_text::evaluate_stored(package, &sources, EvaluationLimits::workbench())
                .unwrap();
        assert_eq!(json!(default.evaluation), json!(evaluated.evaluation));
    }
    let model = evaluated.store.into_model().unwrap();
    let owner_class = projection["owner_class"].as_str().unwrap_or("Feature");
    let reference = projection["feature"].as_str().unwrap_or("target");
    if let Some(unique) = case["reference_unique"].as_bool() {
        let feature = package
            .schema
            .effective_feature(owner_class, reference)
            .unwrap()
            .feature;
        assert!(feature.reference && feature.upper != 1, "{case}");
        assert_eq!(feature.unique, unique, "{case}");
    }
    let class_name = |object: &intersect_model::core::model::Element| {
        package.schema.declarations.get(&object.class).map_or_else(
            || object.class.clone(),
            |declaration| declaration.name.clone(),
        )
    };
    let name = |object: &intersect_model::core::model::Element| {
        let Some(value) = object.values.get("name") else {
            return serde_json::Value::Null;
        };
        let feature = package
            .schema
            .effective_feature(&object.class, "name")
            .unwrap()
            .feature;
        project_generated_attribute(&package.schema, feature, value)
    };
    let mut unresolved = 0;
    let mut target_identity = |value: &serde_json::Value| {
        let target = value
            .as_str()
            .and_then(|id| model.elements.iter().find(|candidate| candidate.id == id));
        unresolved += usize::from(target.is_none());
        target.map(|target| {
            let ordinal = model.elements.iter().filter(|object| object.resource == target.resource)
                .position(|object| object.id == target.id).unwrap();
            json!({"resource": target.resource, "name": name(target), "class":class_name(target), "ordinal": ordinal})
        })
    };
    let mut links = Vec::new();
    for object in model
        .elements
        .iter()
        .filter(|object| class_name(object) == owner_class)
    {
        let value = &object.values[reference];
        let mut link = json!({"resource":object.resource, "owner":name(object)});
        if projection["many"] == true {
            let targets: Vec<_> = value
                .as_array()
                .unwrap()
                .iter()
                .map(&mut target_identity)
                .collect();
            link["targets"] = json!(targets);
        } else {
            link["target"] = json!(target_identity(value));
        }
        links.push(link);
    }
    assert_eq!(json!(links), case["links"], "{case}");
    let unresolved = if let Some(expected) = case["link_diagnostics"].as_array() {
        let diagnostics: Vec<_> = evaluated
            .evaluation
            .diagnostics
            .iter()
            .map(|diagnostic| {
                let source = sources
                    .iter()
                    .find(|source| source.uri == diagnostic.source)
                    .unwrap();
                let offset = |byte| source.text[..byte].encode_utf16().count();
                let start = offset(diagnostic.start);
                let mut end = offset(diagnostic.end);
                if projection["exact_keyword"] == true {
                    let occurrence = evaluated
                        .evaluation
                        .unresolved_references
                        .iter()
                        .find(|reference| {
                            reference.uri == source.uri
                                && reference.start == diagnostic.start
                                && reference.end == diagnostic.end
                        })
                        .unwrap();
                    let exact = occurrence.exact_spelling.as_ref().unwrap();
                    assert_eq!(exact["kind"], "utf16_string", "{case}");
                    let units = exact["units"].as_array().unwrap();
                    let cover: Vec<u16> = source.text[diagnostic.start..diagnostic.end]
                        .encode_utf16()
                        .collect();
                    assert_eq!(json!(&cover[..units.len()]), exact["units"], "{case}");
                    // These cases end inside a character, one unit before the
                    // end of the compatibility byte cover.
                    assert_eq!(end - start, units.len() + 1, "{case}");
                    end = start + units.len();
                }
                json!({"resource": diagnostic.source,
                   "start": start, "end": end})
            })
            .collect();
        assert_eq!(&diagnostics, expected, "{case}");
        expected.len()
    } else {
        unresolved
    };
    assert_eq!(
        evaluated.evaluation.diagnostics.len(),
        unresolved,
        "{case}: {:?}",
        evaluated.evaluation.diagnostics
    );
    assert!(
        evaluated
            .evaluation
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.message.starts_with("Unresolved reference"))
    );
}

fn project_generated_attribute(
    schema: &intersect_model::definitions::schema::Schema,
    feature: &intersect_model::definitions::schema::Feature,
    value: &serde_json::Value,
) -> serde_json::Value {
    use intersect_model::definitions::scalars::Builtin;
    let payload = if !value.is_null()
        && let Some(datatype) = schema.datatypes.get(&feature.target)
        && feature.datatype.as_ref() == Some(datatype.declaration())
        && matches!(
            datatype.codec(),
            Ok(Builtin::EString
                | Builtin::EInt
                | Builtin::EIntegerObject
                | Builtin::EBoolean
                | Builtin::EBooleanObject
                | Builtin::EChar
                | Builtin::ECharacterObject)
        ) {
        let nominal = serde_json::from_value(value.clone()).unwrap();
        datatype.validate_value(&nominal).unwrap().clone()
    } else {
        value.clone()
    };
    let value = &payload;
    match value["kind"].as_str() {
        Some("utf16_string") => json!({"utf16_units": value["units"]}),
        Some("int64") => json!(value["value"].as_str().unwrap().parse::<i64>().unwrap()),
        Some("char16") => {
            let unit = value["unit"].as_u64().unwrap() as u32;
            char::from_u32(unit).map_or_else(
                || json!({"utf16_units": [unit]}),
                |character| json!(character),
            )
        }
        Some("float32") => {
            let bits = u32::from_str_radix(value["bits"].as_str().unwrap(), 16).unwrap();
            json!(f64::from(f32::from_bits(bits)))
        }
        Some("float64") => {
            let bits = u64::from_str_radix(value["bits"].as_str().unwrap(), 16).unwrap();
            json!(f64::from_bits(bits))
        }
        _ => payload,
    }
}

fn project_generated_graph<'a>(
    schema: &intersect_model::definitions::schema::Schema,
    elements: impl Iterator<
        Item = (
            &'a str,
            &'a str,
            &'a std::collections::BTreeMap<String, serde_json::Value>,
        ),
    >,
) -> Vec<serde_json::Value> {
    use serde_json::Value;

    let elements: Vec<_> = elements.collect();
    let class_uri = |class: &str| {
        schema.declarations.get(class).map_or_else(
            || format!("{}#//{}", schema.uri, class),
            |declaration| format!("{}#//{}", declaration.namespace, declaration.name),
        )
    };
    let reference = |value: &Value| {
        if value.is_null() {
            return Value::Null;
        }
        let id = value.as_str().unwrap();
        let index = elements
            .iter()
            .position(|(candidate, _, _)| *candidate == id)
            .unwrap();
        json!({"object": index, "class": class_uri(elements[index].1)})
    };
    elements
        .iter()
        .map(|(_, class, values)| {
            let values: serde_json::Map<String, Value> = values
                .iter()
                .map(|(name, value)| {
                    let feature = schema.effective_feature(class, name).unwrap().feature;
                    let value = if value.is_null() {
                        value.clone()
                    } else if let Some(enumeration) = schema.enumerations.get(&feature.target) {
                        let project = |value: &Value| {
                            let value = serde_json::from_value(value.clone()).unwrap();
                            let literal = enumeration.validate_value(&value).unwrap();
                            json!({"name": literal.name, "literal": literal.spelling(), "value": literal.value})
                        };
                        if let Some(values) = value.as_array() {
                            Value::Array(values.iter().map(project).collect())
                        } else {
                            project(value)
                        }
                    } else if !feature.reference {
                        if let Some(values) = value.as_array().filter(|_| feature.upper != 1) {
                            Value::Array(values.iter().map(|atom| {
                                project_generated_attribute(schema, feature, atom)
                            }).collect())
                        } else {
                            project_generated_attribute(schema, feature, value)
                        }
                    } else if let Some(values) = value.as_array() {
                        Value::Array(values.iter().map(reference).collect())
                    } else {
                        reference(value)
                    };
                    (name.clone(), value)
                })
                .collect();
            json!({"class":class_uri(class),"values":values})
        })
        .collect()
}

fn check_raw_datatype_entry_units(
    package: &intersect_text::package::Package,
    document: &DocumentLanguage,
    observations: &str,
    count: usize,
) {
    use serde_json::Value;

    let observations: Value = serde_json::from_str(observations).unwrap();
    check_raw_datatype_entry_cases(
        package,
        document,
        observations["cases"].as_array().unwrap(),
        count,
    );
}

fn check_raw_datatype_entry_cases(
    package: &intersect_text::package::Package,
    document: &DocumentLanguage,
    cases: &[serde_json::Value],
    count: usize,
) {
    use intersect_text::entry::EntryLanguage;
    let entries = EntryLanguage::prepare(package, Default::default()).unwrap();
    assert_eq!(cases.len(), count);
    for case in cases {
        let entry = case["entry"].as_str().unwrap();
        let sources = [Source {
            uri: "memory:/raw-entry.txt".into(),
            text: case["text"].as_str().unwrap().into(),
        }];
        let limits = EvaluationLimits::workbench();
        let evaluation = entries.evaluate(entry, &sources, limits).unwrap();
        let analysis = document
            .analyze_sources(&sources, Some(entry), limits)
            .unwrap();
        let accepted = case["accepted"].as_bool().unwrap();
        assert_eq!(
            evaluation.evaluation.diagnostics.is_empty(),
            accepted,
            "{case}"
        );
        assert_eq!(analysis.diagnostics.is_empty(), accepted, "{case}");
        assert!(evaluation.evaluation.model.elements.is_empty(), "{case}");
        let expected = if case["value"].is_null() {
            json!({"kind": "empty"})
        } else {
            let units: Vec<u16> = serde_json::from_value(case["value"].clone()).unwrap();
            match String::from_utf16(&units) {
                Ok(text) => json!({"kind": "datatype", "value": text}),
                Err(_) => json!({"kind": "datatype_utf16", "value": units}),
            }
        };
        let snapshot = &analysis.snapshots[0];
        assert_eq!(json!(snapshot.parse_stage().returned), expected, "{case}");
        let spans: Vec<_> = snapshot
            .syntax_issues()
            .iter()
            .map(|issue| [issue.range.start, issue.range.end])
            .collect();
        assert_eq!(json!(spans), case["syntax_spans"], "{case}");
        if let Some(expected_messages) = case.get("syntax_messages") {
            let messages: Vec<_> = snapshot
                .syntax_diagnostics()
                .map(|diagnostic| &diagnostic.unwrap().issue.message)
                .collect();
            assert_eq!(json!(messages), *expected_messages, "{case}");
        }
        if accepted {
            assert_eq!(
                json!(evaluation.values[&sources[0].uri]),
                expected,
                "{case}"
            );
        } else {
            assert!(evaluation.values.is_empty(), "{case}");
        }
    }
}

fn check_nullable_datatype_entry(
    package: &intersect_text::package::Package,
    document: &DocumentLanguage,
) {
    use intersect_text::entry::{EntryLanguage, EntryValue};
    use serde_json::Value;

    let named = EntryLanguage::prepare(package, Default::default()).unwrap();
    assert!(named.entries()["Text"].datatype);
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/datatype-rules/nullable-entry.observations.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), 6);
    for case in cases {
        let source = Source {
            uri: "memory:/nullable-entry.txt".into(),
            text: case["text"].as_str().unwrap().into(),
        };
        let limits = EvaluationLimits::workbench();
        let evaluation = named
            .evaluate("Text", std::slice::from_ref(&source), limits)
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        let analysis = document
            .analyze_sources(std::slice::from_ref(&source), Some("Text"), limits)
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        let accepted = case["accepted"].as_bool().unwrap();
        assert_eq!(
            evaluation.evaluation.diagnostics.is_empty(),
            accepted,
            "{case}"
        );
        assert_eq!(analysis.diagnostics.is_empty(), accepted, "{case}");
        assert!(evaluation.evaluation.model.elements.is_empty(), "{case}");
        let resource = &evaluation.evaluation.model.resources[&source.uri];
        assert!(resource.roots.is_empty(), "{case}");
        assert_eq!(resource.source.is_some(), accepted, "{case}");
        assert_eq!(resource.diagnostics.is_empty(), accepted, "{case}");
        let value = case["value"]
            .as_str()
            .map_or(EntryValue::Empty, |text| EntryValue::Datatype(text.into()));
        assert_eq!(
            analysis.snapshots[0].parse_stage().returned.as_ref(),
            Some(&value),
            "{case}"
        );
        let spans: Vec<_> = analysis.snapshots[0]
            .syntax_issues()
            .iter()
            .map(|issue| [issue.range.start, issue.range.end])
            .collect();
        assert_eq!(json!(spans), case["syntax_spans"], "{case}");
        if accepted {
            assert_eq!(evaluation.values.get(&source.uri), Some(&value), "{case}");
        } else {
            assert!(evaluation.values.is_empty(), "{case}");
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn retained_parent_and_effective_rule_entries_match_java_xtext() {
    use intersect_text::entry::{EntryLanguage, EntryValue};

    const NS: &str = "urn:intersect:xtext:mini-kerml:terminal-spellings:1";
    let model = DefinitionSource::new(
        "memory:/entry-model.ecore",
        SourceKind::Ecore,
        include_str!(
            "../../../fixtures/xtext/full-generated-lexical/inputs/multichar/imported.ecore"
        ),
    );
    let mut common = standard_terminals();
    common.dependencies.push(model.id.clone());
    let mut parent = DefinitionSource::new(
        "memory:/Base.xtext",
        SourceKind::Xtext,
        include_str!("../../../fixtures/xtext/named-retained-entries/Base.xtext"),
    );
    parent
        .dependencies
        .extend([model.id.clone(), common.id.clone()]);
    let mut child = DefinitionSource::new(
        "memory:/Child.xtext",
        SourceKind::Xtext,
        include_str!("../../../fixtures/xtext/named-retained-entries/Child.xtext"),
    );
    child
        .dependencies
        .extend([model.id.clone(), parent.id.clone()]);
    let mut behavior = DefinitionSource::new(
        "memory:/entry-behavior.rcore",
        SourceKind::RcoreBehavior,
        r#"rcore 1; package emptyRules version "1";"#,
    );
    behavior.dependencies.push(model.id.clone());
    let original = BundleCompilation {
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![
                model.clone(),
                common,
                parent.clone(),
                child.clone(),
                behavior.clone(),
            ],
            namespaces: vec![],
        },
        namespace: NS.into(),
        ecore: model.id.clone(),
        xtext: Some(child.id.clone()),
        rcore_behavior: behavior.id,
        materialized_types: vec![],
    };
    let compile = |original: &BundleCompilation| {
        let migration = intersect_model::migration::migrate_ecore_bundle(
            original.bundle.clone(),
            &[(model.id.clone(), "memory:/entry-model.rcore".into())].into(),
        )
        .unwrap();
        let input = intersect_text::migration::remap_compilation(&migration, original).unwrap();
        ordinary::compile(input, Profile::NativeV82).unwrap()
    };
    let package = compile(&original);
    let named = EntryLanguage::prepare(&package, Default::default()).unwrap();
    let document =
        DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench())
            .unwrap();
    assert_eq!(
        named
            .entries()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["Pick", "Root", "audit::Base::Pick"],
    );
    assert_eq!(named.entries()["Pick"].declaration.source, child.id);
    let retained = &named.entries()["audit::Base::Pick"].declaration;
    assert_eq!(retained.source, parent.id);
    assert_eq!(
        &parent.text[retained.start..retained.end],
        "Pick returns ecore::EString: 'parent';"
    );

    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/named-retained-entries/observations.json"
    ))
    .unwrap();
    assert_eq!(cases.len(), 6);
    for case in cases {
        let entry = case["entry"].as_str().unwrap();
        let source = Source {
            uri: "memory:/entry.txt".into(),
            text: case["text"].as_str().unwrap().into(),
        };
        let input = std::slice::from_ref(&source);
        let limits = EvaluationLimits::workbench();
        let evaluation = named.evaluate(entry, input, limits).unwrap();
        let analysis = document
            .analyze_sources(input, Some(entry), limits)
            .unwrap();
        let spans = case["syntax_spans"].as_array().unwrap();
        assert_eq!(
            evaluation.evaluation.diagnostics.is_empty(),
            spans.is_empty(),
            "{case}"
        );
        let snapshot = &analysis.snapshots[0];
        let document_spans: Vec<_> = snapshot
            .syntax_issues()
            .iter()
            .map(|issue| [issue.range.start, issue.range.end])
            .collect();
        assert_eq!(json!(document_spans), case["syntax_spans"], "{case}");
        if spans.is_empty() {
            let value = &evaluation.values[&source.uri];
            assert_eq!(
                snapshot.parse_stage().returned.as_ref(),
                Some(value),
                "{case}"
            );
            if let Some(expected) = case["value"].as_str() {
                assert_eq!(value, &EntryValue::Datatype(expected.into()), "{case}");
                assert!(evaluation.evaluation.model.elements.is_empty(), "{case}");
            } else {
                let [model] = evaluation.evaluation.model.elements.as_slice() else {
                    panic!("Missing root for {case}");
                };
                assert_eq!(value, &EntryValue::Object(model.id.clone()), "{case}");
                assert_eq!(
                    model.values,
                    serde_json::from_value(case["value"][0]["values"].clone()).unwrap(),
                    "{case}"
                );
            }
        } else {
            assert!(evaluation.values.is_empty());
            assert!(evaluation.evaluation.model.elements.is_empty());
        }
    }

    let compile_variant = |base_text: &str, child_text: &str| {
        let mut variant = original.clone();
        let mut base_source =
            DefinitionSource::new(parent.id.uri.clone(), SourceKind::Xtext, base_text);
        base_source.dependencies.clone_from(&parent.dependencies);
        let mut child_source =
            DefinitionSource::new(child.id.uri.clone(), SourceKind::Xtext, child_text);
        child_source.dependencies = vec![model.id.clone(), base_source.id.clone()];
        variant.xtext = Some(child_source.id.clone());
        for source in &mut variant.bundle.sources {
            if source.id == parent.id {
                *source = base_source.clone();
            } else if source.id == child.id {
                *source = child_source.clone();
            }
        }
        (compile(&variant), base_source.id)
    };
    let (package, base_id) = compile_variant(
        include_str!("../../../fixtures/xtext/named-retained-entries/RetainedOnlyBase.xtext"),
        &child.text,
    );
    let named = EntryLanguage::prepare(&package, Default::default()).unwrap();
    assert_eq!(
        named
            .entries()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["Root", "audit::Base::Pick"],
    );
    assert_eq!(
        named.entries()["audit::Base::Pick"].declaration.source,
        base_id
    );

    let specializations: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/named-retained-entries/qualified-specializations.json"
    ))
    .unwrap();
    assert_eq!(specializations.len(), 6);
    let implicit_references: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../fixtures/xtext/named-retained-entries/implicit-reference-specializations.json"
    ))
    .unwrap();
    assert_eq!(implicit_references.len(), 3);
    for case in specializations.into_iter().chain(implicit_references) {
        let (package, base_id) = compile_variant(
            case["base"].as_str().unwrap(),
            case["child"].as_str().unwrap(),
        );
        let named = EntryLanguage::prepare(&package, Default::default()).unwrap();
        let document =
            DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench())
                .unwrap();
        assert_eq!(
            json!(named.entries().keys().collect::<Vec<_>>()),
            case["entries"],
            "{}",
            case["id"]
        );
        for run in case["runs"].as_array().unwrap() {
            let entry = run["entry"].as_str().unwrap();
            let source_id = if entry == "ID" {
                package
                    .compilation
                    .as_ref()
                    .unwrap()
                    .xtext
                    .as_ref()
                    .unwrap()
            } else {
                &base_id
            };
            assert_eq!(&named.entries()[entry].declaration.source, source_id);
            let source = Source {
                uri: "memory:/specialized-entry.txt".into(),
                text: run["text"].as_str().unwrap().into(),
            };
            let result = named
                .evaluate(
                    entry,
                    std::slice::from_ref(&source),
                    EvaluationLimits::workbench(),
                )
                .unwrap();
            assert!(
                result.evaluation.diagnostics.is_empty(),
                "{:?}",
                result.evaluation.diagnostics
            );
            let value = EntryValue::Datatype(run["value"].as_str().unwrap().into());
            assert_eq!(result.values[&source.uri], value);
            let analysis = document
                .analyze_sources(
                    std::slice::from_ref(&source),
                    Some(entry),
                    EvaluationLimits::workbench(),
                )
                .unwrap();
            let snapshot = &analysis.snapshots[0];
            assert_eq!(snapshot.parse_stage().returned.as_ref(), Some(&value));
            let spans: Vec<_> = snapshot
                .syntax_issues()
                .iter()
                .map(|issue| [issue.range.start, issue.range.end])
                .collect();
            assert_eq!(json!(spans), run["syntax_spans"]);
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn native_v82_infers_datatype_fragment_callers_and_refuses_direct_assignments() {
    const STRUCTURE: &str = r#"rcore 1; package anchor version "1"; metamodel "urn:general-text" prefix a { class Anchor {} }"#;
    const GRAMMAR: &str = r#"grammar independent.Fragment with org.eclipse.xtext.common.Terminals
        generate generated "urn:fragment:inferred"
        import "http://www.eclipse.org/emf/2002/Ecore" as ecore

        Root: 'root' name=Path;
        Path returns ecore::EString: Piece '!';
        fragment Piece returns ecore::EString: ID '.' ID;
    "#;
    let compile = |grammar| {
        let inputs = compilation(STRUCTURE, grammar);
        intersect_text::inference::InferenceRequest {
            version: 1,
            grammar: inputs.xtext.unwrap(),
            bundle: inputs.bundle,
        }
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            None,
        )
    };
    let language = compile(GRAMMAR).unwrap();
    let result = intersect_text::evaluate(
        language.package(),
        &[Source {
            uri: "memory:fragment.inferred".into(),
            text: "root A /* gap */ . B!".into(),
        }],
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.model.elements.len(), 1);
    assert_eq!(result.model.elements[0].values["name"], json!("A . B !"));

    let invalid = GRAMMAR.replace("name=Path", "name=Piece");
    let errors = compile(&invalid).err().unwrap();
    assert!(
        errors
            .iter()
            .any(|error| error.message == "Fragments cannot supply assigned parser values"),
        "{errors:?}"
    );
}

#[cfg_attr(not(target_arch = "wasm32"), test)]
pub fn compact_assignment_ranges_follow_an_independent_grammar() {
    use intersect_model::core::frozen::{FrozenStore, Metamodel};
    use intersect_text::draft::{DraftLanguage, GrammarPolicy, OpenDraftCapability};

    let grammar = MACHINE_TEXT.replace("label=STRING", "label=LabelText")
        + "\nLabelText: 'tag' ':' STRING;\n";
    let inputs = compilation(MACHINE, &grammar);
    let migration = intersect_model::migration::migrate_ecore_bundle(
        inputs.bundle.clone(),
        &Default::default(),
    )
    .unwrap();
    let policy = Default::default();
    let definition = ordinary::prepare_with_context(
        &inputs,
        &migration,
        Profile::NativeV82,
        &[],
        None,
        policy,
        policy,
    )
    .unwrap();
    let policy = GrammarPolicy::new(&definition);
    let capability = OpenDraftCapability::new(&definition, &policy).unwrap();
    let language =
        DraftLanguage::bind(&definition, &capability, AnalysisLimits::workbench()).unwrap();
    let mut store = FrozenStore::new(std::sync::Arc::new(
        Metamodel::freeze(definition.schema()).unwrap(),
    ));
    let source = Source {
        uri: "memory:machine.test".into(),
        text: "// 😀\r\nmachine Demo { state ready label tag /* gap */ : 'go 😀'; }".into(),
    };
    let ((evaluation, unresolved, _), ranges) = language
        .parse_runtime_into_with_assignment_ranges(
            &source,
            EvaluationLimits::workbench(),
            None,
            &["name", "label"],
            &mut store,
            &mut QueryBudget::new(200_000),
        )
        .unwrap();
    assert!(
        evaluation.diagnostics.is_empty(),
        "{:?}",
        evaluation.diagnostics
    );
    assert_eq!(unresolved, 0);
    let ranges: Vec<_> = ranges
        .iter()
        .map(|range| {
            (
                range.owner.as_str(),
                range.feature.as_str(),
                &source.text[range.start..range.end],
            )
        })
        .collect();
    assert_eq!(
        ranges,
        [
            ("memory:machine.test#0", "name", "Demo"),
            ("memory:machine.test#1", "name", "ready"),
            ("memory:machine.test#1", "label", "tag /* gap */ : 'go 😀'"),
        ]
    );
}
