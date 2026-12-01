//! Replay a host-selected zone policy through the parser and document services.
use intersect_model::definitions::{
    bundle::{DefinitionBundle, DefinitionSource, SourceKind},
    conversion::ConversionRegistry,
    ecore::ParseLimits,
    scalars::date::{Calendar, DateFields, ECORE_POLICY, ZoneResolver},
};
use intersect_text::{
    EvaluationLimits, Source,
    document::{AnalysisLimits, DocumentLanguage},
    grammar::Profile,
    package::{BundleCompilation, Package},
};
use serde_json::{Value, json};

struct FixtureZones {
    cst: i32,
}

impl ZoneResolver for FixtureZones {
    fn resolve(
        &self,
        suffix: &str,
        _: DateFields,
        _: Calendar,
    ) -> Result<Option<(i32, usize)>, String> {
        let minutes = match suffix {
            "CET" => 60,
            "CEST" => 120,
            "CST" => self.cst,
            _ => return Ok(None),
        };
        Ok(Some((minutes, suffix.len())))
    }
}

struct NewYork2024;

impl ZoneResolver for NewYork2024 {
    fn resolve(
        &self,
        suffix: &str,
        _: DateFields,
        _: Calendar,
    ) -> Result<Option<(i32, usize)>, String> {
        let minutes = match suffix {
            "UTC" => 0,
            "EST" => -300,
            "EDT" => -240,
            _ => return Ok(None),
        };
        Ok(Some((minutes, suffix.len())))
    }

    fn resolve_unzoned(&self, local: DateFields, _: Calendar) -> Result<Option<i32>, String> {
        assert_eq!(local.year, 2024);
        let civil_time = (local.month, local.day, local.hour);
        // The reference uses the standard offset for the spring gap and autumn overlap.
        let daylight = ((3, 10, 3)..(11, 3, 1)).contains(&civil_time);
        Ok(Some(if daylight { -240 } else { -300 }))
    }
}

fn compile(grammar: &Value) -> Package {
    let model = DefinitionSource::new(
        "memory:date-policy.ecore",
        SourceKind::Ecore,
        include_str!("date-policy.ecore"),
    );
    let mut text = DefinitionSource::new(
        "memory:date-policy.xtext",
        SourceKind::Xtext,
        grammar["source"].as_str().unwrap(),
    );
    text.dependencies.push(model.id.clone());
    let mut behavior = DefinitionSource::new(
        "memory:date-behavior.rcore",
        SourceKind::RcoreBehavior,
        r#"rcore 1; package emptyRules version "1";"#,
    );
    behavior.dependencies.push(model.id.clone());
    let original = BundleCompilation {
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![model.clone(), text.clone(), behavior.clone()],
            namespaces: vec![],
        },
        namespace: "urn:intersect:xtext:mini-kerml:terminal-spellings:1".into(),
        ecore: model.id.clone(),
        xtext: Some(text.id),
        rcore_behavior: behavior.id,
        materialized_types: vec![],
    };
    let migration = intersect_model::migration::migrate_ecore_bundle_with_limits(
        original.bundle.clone(),
        &[(model.id, "memory:date-policy.rcore".into())].into(),
        ParseLimits::default(),
    )
    .unwrap();
    let compilation = intersect_text::migration::remap_compilation(&migration, &original).unwrap();
    intersect_text::ordinary::compile(compilation, Profile::NativeV82).unwrap()
}

fn check_cases(
    package: &Package,
    document: &DocumentLanguage,
    registry: &ConversionRegistry<'_>,
    cases: &[Value],
) {
    let limits = EvaluationLimits::workbench();
    let alias = package
        .schema
        .datatypes
        .values()
        .find(|datatype| datatype.name() == "DateAlias")
        .unwrap();
    for case in cases {
        assert_eq!(case["accepted"], true);
        assert_eq!(case["syntax_diagnostics"], json!([]));
        let source = Source {
            uri: "memory:date-policy.model".into(),
            text: case["text"].as_str().unwrap().into(),
        };
        let strict = intersect_text::evaluate_with_conversions(
            package,
            std::slice::from_ref(&source),
            limits,
            registry,
        );
        assert!(
            strict.diagnostics.is_empty(),
            "{}: {:?}",
            source.text,
            strict.diagnostics
        );
        let analysis = document
            .analyze_with_context(
                &source,
                None,
                limits,
                Some(registry),
                None,
                &intersect_model::query::PackageDerived(document.package()),
            )
            .unwrap();
        assert!(
            analysis.diagnostics.is_empty(),
            "{}: {:?}",
            source.text,
            analysis.diagnostics
        );
        let valid = analysis.valid_model.unwrap();
        for model in [&strict.model, &valid.model] {
            assert_eq!(model.elements.len(), 1, "{}", source.text);
            let object = &model.elements[0];
            assert_eq!(object.class, "Model");
            let mut values = json!(object.values);
            if !values["alias"].is_null() {
                let nominal = serde_json::from_value(values["alias"].clone()).unwrap();
                values["alias"] = alias.validate_value(&nominal).unwrap().clone();
            }
            assert_eq!(values, case["model"][0]["values"], "{}", source.text);
        }
    }
}

pub fn verify() -> u32 {
    let [grammar]: [Value; 1] =
        serde_json::from_str(include_str!("date-policy-observations.json")).unwrap();
    let [regional]: [Value; 1] =
        serde_json::from_str(include_str!("date-policy-regional-observations.json")).unwrap();
    assert_eq!(regional["source"], grammar["source"]);
    assert_eq!(regional["date_oracle_zone"], "America/New_York");
    let package = compile(&grammar);
    let document =
        DocumentLanguage::prepare(&package, Default::default(), AnalysisLimits::workbench())
            .unwrap();
    let zones = FixtureZones { cst: -360 };
    let registry = ConversionRegistry::default().with_date_policy(ECORE_POLICY, &zones);
    let regional_registry =
        ConversionRegistry::default().with_date_policy(ECORE_POLICY, &NewYork2024);
    let cases = grammar["cases"].as_array().unwrap();
    let regional_cases = regional["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
    assert_eq!(regional_cases.len(), 12);
    check_cases(&package, &document, &registry, cases);
    check_cases(&package, &document, &regional_registry, regional_cases);

    // Policy belongs to the invocation. The same grammar and input support
    // an independently selected meaning for an ambiguous abbreviation.
    let source = Source {
        uri: "memory:date-policy.model".into(),
        text: "parser|1970-01-01T00:00:00.123CST".into(),
    };
    let default = intersect_text::evaluate(&package, std::slice::from_ref(&source));
    assert_eq!(
        default.model.elements[0].values["date"]["milliseconds"],
        "123"
    );
    let other_zones = FixtureZones { cst: 480 };
    let other = ConversionRegistry::default().with_date_policy(ECORE_POLICY, &other_zones);
    let shifted = intersect_text::evaluate_with_conversions(
        &package,
        &[source],
        EvaluationLimits::workbench(),
        &other,
    );
    assert_eq!(
        shifted.model.elements[0].values["date"]["milliseconds"],
        "-28799877"
    );
    (cases.len() + regional_cases.len()) as u32
}
