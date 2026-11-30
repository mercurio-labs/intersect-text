//! Frozen construction replay of the pinned Xtext reference occurrence corpus.
use intersect_load::{FrozenOccurrence, FrozenOccurrenceLinker, LoadPhase};
use intersect_model::{
    core::{
        frozen::{
            ByName, Diagnostics, FeatureId, FrozenError, FrozenStore, LinkOccurrence, LinkView,
            LinkedModel, Metamodel, ModelBuilder, ObjId, Resolver,
        },
        query::QueryBudget,
    },
    definitions::bundle::{DefinitionBundle, DefinitionSource, SourceKind},
    frozen_scopes::RcoreScopes,
};
use intersect_text::{
    EvaluationLimits, Source, UnresolvedReference,
    document::AnalysisLimits,
    draft::{DraftLanguage, GrammarPolicy, OpenDraftCapability},
    grammar::Profile,
    package::{BundleCompilation, CompilationSourcePolicy},
};
use serde_json::Value;
use std::sync::Arc;

struct NamePolicy(ByName);

struct Positioned<'a>(&'a dyn Fn(FrozenOccurrence<'_, '_>) -> Result<Option<ObjId>, FrozenError>);

impl Resolver for Positioned<'_> {
    fn resolve(
        &self,
        _: &LinkView<'_>,
        _: ObjId,
        _: FeatureId,
        _: &str,
    ) -> Result<Option<ObjId>, FrozenError> {
        Err(FrozenError::Scope("Expected a positioned proxy".into()))
    }

    fn resolve_occurrence(
        &self,
        occurrence: LinkOccurrence<'_, '_>,
    ) -> Result<Option<ObjId>, FrozenError> {
        (self.0)(FrozenOccurrence {
            view: occurrence.view(),
            owner: occurrence.owner,
            feature: occurrence.feature,
            spelling: occurrence.spelling,
            index: occurrence.index()?,
        })
    }
}

impl FrozenOccurrenceLinker for NamePolicy {
    fn link(
        &self,
        builder: ModelBuilder,
        resolve: &dyn Fn(FrozenOccurrence<'_, '_>) -> Result<Option<ObjId>, FrozenError>,
    ) -> Result<LinkedModel, Diagnostics> {
        builder.link(&Positioned(resolve))
    }

    fn candidates(
        &self,
        occurrence: &FrozenOccurrence<'_, '_>,
        reference: Option<&UnresolvedReference>,
    ) -> Result<Vec<ObjId>, FrozenError> {
        let reference =
            reference.ok_or_else(|| FrozenError::Scope("Missing source occurrence".into()))?;
        assert_eq!(reference.index, occurrence.index);
        self.0
            .resolve(
                occurrence.view,
                occurrence.owner,
                occurrence.feature,
                occurrence.spelling,
            )
            .map(|target| target.into_iter().collect())
    }
}

pub fn verify() {
    const NS: &str = "urn:intersect:xtext:imported-unique:1";
    const GRAMMAR: &str =
        include_str!("inputs/imported_refs_default_true/audit.ImportedUnique.xtext");
    let cohorts: Vec<Value> =
        serde_json::from_str(include_str!("validation-addendum-v2/record.json")).unwrap();
    for cohort in cohorts {
        let structure = match cohort["id"].as_str().unwrap() {
            "imported_refs_default_true" => {
                include_str!("inputs/imported_refs_default_true/imported.ecore")
            }
            "imported_refs_explicit_true" => {
                include_str!("inputs/imported_refs_explicit_true/imported.ecore")
            }
            "imported_refs_explicit_false" => {
                include_str!("inputs/imported_refs_explicit_false/imported.ecore")
            }
            other => panic!("Unexpected reference cohort {other}"),
        };
        let ecore = DefinitionSource::new("memory:imported.ecore", SourceKind::Ecore, structure);
        let mut grammar =
            DefinitionSource::new("memory:ImportedUnique.xtext", SourceKind::Xtext, GRAMMAR);
        grammar.dependencies.push(ecore.id.clone());
        let mut behavior = DefinitionSource::new(
            "memory:behavior.rcore",
            SourceKind::RcoreBehavior,
            r#"rcore 1; package emptyRules version "1";"#,
        );
        behavior.dependencies.push(ecore.id.clone());
        let input = BundleCompilation {
            ecore: ecore.id.clone(),
            namespace: NS.into(),
            xtext: Some(grammar.id.clone()),
            rcore_behavior: behavior.id.clone(),
            materialized_types: vec![],
            bundle: DefinitionBundle {
                version: 1,
                sources: vec![ecore.clone(), grammar, behavior],
                namespaces: vec![],
            },
        };
        let migration = intersect_model::migration::migrate_ecore_bundle(
            input.bundle.clone(),
            &[(ecore.id, "memory:imported.rcore".into())].into(),
        )
        .unwrap();
        let input = intersect_text::migration::remap_compilation(&migration, &input).unwrap();
        let policy = CompilationSourcePolicy::default();
        let definition = intersect_text::ordinary::prepare_with_context(
            &input,
            &migration,
            Profile::NativeV82,
            &[],
            None,
            policy,
            policy,
        )
        .unwrap();
        let scope = GrammarPolicy::new(&definition);
        let capability = OpenDraftCapability::new(&definition, &scope).unwrap();
        let language =
            DraftLanguage::bind(&definition, &capability, AnalysisLimits::workbench()).unwrap();
        let metamodel = Arc::new(Metamodel::freeze(definition.schema()).unwrap());
        let name = metamodel
            .feature(metamodel.class("Node").unwrap(), "name")
            .unwrap();
        let scopes = RcoreScopes::new(&metamodel, &input.bundle, &[]).unwrap();
        for case in cohort["runtime"].as_array().unwrap() {
            let source = Source {
                uri: "memory:references".into(),
                text: case["text"].as_str().unwrap().into(),
            };
            let result = intersect_load::load_frozen_with_occurrences(
                FrozenStore::new(metamodel.clone()),
                std::slice::from_ref(&source),
                |source, store| {
                    language.parse_runtime_into(
                        source,
                        EvaluationLimits::workbench(),
                        store,
                        &mut QueryBudget::new(50_000),
                    )
                },
                &scopes,
                &|_| {},
                &NamePolicy(ByName::new(name)),
            )
            .unwrap();
            let observation = &case["observation"];
            let issues = observation["xtext_validation"]["issues"]
                .as_array()
                .unwrap();
            if let [issue] = issues.as_slice() {
                assert!(!result.is_clean(), "{case}");
                let start = issue["offset"].as_u64().unwrap() as usize;
                let end = start + issue["length"].as_u64().unwrap() as usize;
                let phase = match issue["code"].as_str().unwrap() {
                    "org.eclipse.xtext.diagnostics.Diagnostic.Linking" => LoadPhase::Link,
                    "org.eclipse.xtext.diagnostics.Diagnostic.Syntax" => LoadPhase::Parse,
                    other => panic!("Unexpected diagnostic {other}"),
                };
                assert!(
                    result
                        .diagnostics
                        .iter()
                        .any(|diagnostic| diagnostic.phase == phase
                            && [diagnostic.start, diagnostic.end] == [Some(start), Some(end)]),
                    "{case}: {:?}",
                    result.diagnostics
                );
                continue;
            }
            assert!(issues.is_empty());
            assert!(result.is_clean(), "{case}: {:?}", result.diagnostics);
            let expected = observation["resource"]["model_after_resolving_observation"]
                .as_array()
                .unwrap();
            let expected_names = |field: &str| {
                expected[0]["values"][field]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|target| {
                        expected[target["object"].as_u64().unwrap() as usize]["values"]["name"]
                            .as_str()
                            .unwrap()
                    })
                    .collect::<Vec<_>>()
            };
            let model = result.model.unwrap();
            let root = model
                .objects()
                .find(|owner| owner.class_key() == "Model")
                .unwrap();
            for feature in ["nodes", "refs"] {
                let targets = root
                    .refs(root.feature(feature).unwrap())
                    .map(|target| target.str(name).unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(targets, expected_names(feature), "{case}");
            }
            let names = expected_names("refs");
            assert_eq!(result.resolved, names.len(), "{case}");
            assert_eq!(result.navigation.len(), names.len(), "{case}");
            for (reference, expected) in result.navigation.iter().zip(names) {
                assert_eq!(&source.text[reference.start..reference.end], expected);
                assert_eq!(
                    model.lookup(&reference.target).unwrap().str(name),
                    Some(expected)
                );
            }
        }
    }
}
