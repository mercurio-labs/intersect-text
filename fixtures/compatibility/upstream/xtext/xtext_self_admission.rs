//! Paired-source control. The locked Text dependency predates the Model changes
//! needed to materialize the unchanged Xtext and standard Ecore definitions.
use intersect_model::{
    conversion::build_catalog_policies,
    core::{
        frozen::{FeatureId, FrozenStore, LinkView, Metamodel, ObjId},
        query::QueryBudget,
        storage::ModelRead,
    },
    definitions::{
        bundle::{DefinitionBundle, DefinitionSource, NamespaceBinding, SourceId, SourceKind},
        compiler::{standard_datatype, standard_datatype_source},
        conversion::{ConversionContract, ConversionRegistry, ProviderId},
        ecore::{Document, ECORE, ParseLimits},
        ecore_migration::BundleMigrationReport,
    },
    migration::migrate_ecore_bundle_with_limits,
};
#[cfg(feature = "live-getter-controls")]
use intersect_model::{
    core::{query::DerivedValues, storage::ModelStore},
    definitions::{
        declarations::DeclarationCollection,
        generic_resolution::Resolver,
        model_definition::{
            CompiledModelDefinition, CompiledStructure, ModelPreparationMode, PhysicalInputCapture,
            StructureSelection,
        },
        preparation::{BuiltinRuleCoverage, SemanticRequirement},
        resources::ResourceSet,
    },
    rcore_getters::ExternalGetter,
};
use intersect_text::{
    EvaluationLimits, Source,
    document::AnalysisLimits,
    draft::{DraftLanguage, GrammarPolicy, OpenDraftCapability, StringRuleConversion},
    grammar::{Profile, SourceLimits},
    inference::{
        ClassifierKind, GrammarInference, InferenceRequest, infer_metamodels_with_profile,
    },
    package::{BundleCompilation, CompilationSourcePolicy},
};
use std::sync::Arc;

#[path = "xtext_self_links.rs"]
mod self_links;

const XTEXT: &str = "http://www.eclipse.org/2008/Xtext";
const STRUCTURE_URI: &str = "memory:/org/eclipse/xtext/Xtext.rcore";
const DEFAULT_GETTER_URI: &str = "memory:/xtext-default-getter.rcore";

/// The Xtext language's own string conversion service for the fixture. Select
/// it explicitly for the original grammar's declarations.
struct XtextStringRules<'a>(&'a SourceId);

impl StringRuleConversion for XtextStringRules<'_> {
    fn convert(
        &self,
        grammar: &intersect_text::grammar::Grammar,
        rule: &str,
        spelling: &str,
        budget: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        budget.charge()?;
        if grammar
            .declaration_sources
            .get(rule)
            .is_none_or(|span| &span.source != self.0)
        {
            return Ok(None);
        }
        let delimiter = match rule {
            "ValidID" => {
                return Ok(spelling.strip_prefix('^').map(str::to_owned));
            }
            "GrammarID" => ".",
            "RuleID" => "::",
            _ => return Ok(None),
        };
        budget.charge_many(spelling.len().div_ceil(256))?;
        let mut value = String::with_capacity(spelling.len());
        for (index, segment) in spelling.split(delimiter).enumerate() {
            if index > 0 {
                value.push('.');
            }
            let segment = segment.trim();
            value.push_str(segment.strip_prefix('^').unwrap_or(segment));
        }
        Ok(Some(value))
    }
}

fn inputs() -> Result<
    (
        BundleMigrationReport,
        InferenceRequest,
        ConversionRegistry<'static>,
    ),
    String,
> {
    let standard = standard_datatype_source();
    let mut model = DefinitionSource::new(
        "memory:/org/eclipse/xtext/Xtext.ecore",
        SourceKind::Ecore,
        include_str!(
            "../../../definition-conformance/upstream/xtext/org/eclipse/xtext/Xtext.ecore"
        ),
    );
    model.dependencies.push(standard.id.clone());
    let mut terminals = DefinitionSource::new(
        "classpath:/org/eclipse/xtext/common/Terminals.xtext",
        SourceKind::Xtext,
        include_str!(
            "../../../definition-conformance/upstream/xtext/org/eclipse/xtext/common/Terminals.xtext"
        ),
    );
    terminals.dependencies.push(model.id.clone());
    let mut grammar = DefinitionSource::new(
        "memory:/org/eclipse/xtext/Xtext.xtext",
        SourceKind::Xtext,
        include_str!(
            "../../../definition-conformance/upstream/xtext/org/eclipse/xtext/Xtext.xtext"
        ),
    );
    grammar.dependencies = vec![model.id.clone(), terminals.id.clone()];
    let grammar_uri = grammar.id.uri.clone();
    let mut getter = DefinitionSource::new(
        DEFAULT_GETTER_URI,
        SourceKind::RcoreBehavior,
        if cfg!(feature = "live-getter-controls") {
            r#"rcore 1; package xtextStructure version "1";
            import model "http://www.eclipse.org/emf/2002/Ecore" as emf;
            extern fn default_value(self: emf.EStructuralFeature) -> Option<emf.EJavaObject>;
            derive emf.EStructuralFeature.defaultValue(self) -> Option<emf.EJavaObject> = default_value(self);
            extern fn classifier_default(self: emf.EClassifier) -> Option<emf.EJavaObject>;
            derive emf.EClassifier.defaultValue(self) -> Option<emf.EJavaObject> = classifier_default(self);
            extern fn attribute_type(self: emf.EAttribute) -> emf.EDataType;
            derive emf.EAttribute.eAttributeType(self) -> emf.EDataType = attribute_type(self);
            extern fn reference_type(self: emf.EReference) -> emf.EClass;
            derive emf.EReference.eReferenceType(self) -> emf.EClass = reference_type(self);
            extern fn is_container(self: emf.EReference) -> Option<Bool>;
            derive emf.EReference.container(self) -> Option<Bool> = is_container(self);
            extern fn is_many(self: emf.ETypedElement) -> Option<Bool>;
            derive emf.ETypedElement.many(self) -> Option<Bool> = is_many(self);
            extern fn is_required(self: emf.ETypedElement) -> Option<Bool>;
            derive emf.ETypedElement.required(self) -> Option<Bool> = is_required(self);
            extern fn eAllAttributes(self: emf.EClass) -> emf.EAttribute[0,*];
            derive emf.EClass.eAllAttributes(self) -> emf.EAttribute[0,*] = eAllAttributes(self);
            extern fn eAllReferences(self: emf.EClass) -> emf.EReference[0,*];
            derive emf.EClass.eAllReferences(self) -> emf.EReference[0,*] = eAllReferences(self);
            extern fn eAttributes(self: emf.EClass) -> emf.EAttribute[0,*];
            derive emf.EClass.eAttributes(self) -> emf.EAttribute[0,*] = eAttributes(self);
            extern fn eReferences(self: emf.EClass) -> emf.EReference[0,*];
            derive emf.EClass.eReferences(self) -> emf.EReference[0,*] = eReferences(self);
            extern fn eAllContainments(self: emf.EClass) -> emf.EReference[0,*];
            derive emf.EClass.eAllContainments(self) -> emf.EReference[0,*] = eAllContainments(self);
            extern fn eAllOperations(self: emf.EClass) -> emf.EOperation[0,*];
            derive emf.EClass.eAllOperations(self) -> emf.EOperation[0,*] = eAllOperations(self);
            extern fn eAllStructuralFeatures(self: emf.EClass) -> emf.EStructuralFeature[0,*];
            derive emf.EClass.eAllStructuralFeatures(self) -> emf.EStructuralFeature[0,*] = eAllStructuralFeatures(self);
            extern fn eAllSuperTypes(self: emf.EClass) -> emf.EClass[0,*];
            derive emf.EClass.eAllSuperTypes(self) -> emf.EClass[0,*] = eAllSuperTypes(self);
            extern fn eAllGenericSuperTypes(self: emf.EClass) -> emf.EGenericType[0,*];
            derive emf.EClass.eAllGenericSuperTypes(self) -> emf.EGenericType[0,*] = eAllGenericSuperTypes(self);
            extern fn eIDAttribute(self: emf.EClass) -> Option<emf.EAttribute>;
            derive emf.EClass.eIDAttribute(self) -> Option<emf.EAttribute> = eIDAttribute(self);
            extern fn instance_class(self: emf.EClassifier) -> Option<emf.EJavaClass>;
            derive emf.EClassifier.instanceClass(self) -> Option<emf.EJavaClass> = instance_class(self);
            extern fn raw_type(self: emf.EGenericType) -> emf.EClassifier;
            derive emf.EGenericType.eRawType(self) -> emf.EClassifier = raw_type(self);"#
        } else {
            r#"rcore 1; package xtextStructure version "1";"#
        },
    );
    getter
        .dependencies
        .extend([model.id.clone(), standard.id.clone()]);
    grammar.dependencies.push(getter.id.clone());
    let bundle = DefinitionBundle {
        version: 1,
        namespaces: vec![NamespaceBinding {
            namespace: XTEXT.into(),
            source: model.id.clone(),
        }],
        sources: vec![standard, model.clone(), terminals, grammar, getter],
    };
    let migration = migrate_ecore_bundle_with_limits(
        bundle,
        &[(model.id, STRUCTURE_URI.into())].into(),
        ParseLimits::default(),
    )
    .map_err(|error| error.to_string())?;
    let bundle = migration.converted.clone().ok_or_else(|| {
        let issues = migration
            .reports
            .iter()
            .flat_map(|report| &report.issues)
            .collect::<Vec<_>>();
        format!("{issues:?}")
    })?;
    let grammar = bundle
        .sources
        .iter()
        .find(|source| source.id.uri == grammar_uri)
        .ok_or("Missing migrated grammar dependency")?
        .id
        .clone();
    let contracts = [
        ("EJavaObject", "ecore.java-object-scalar"),
        ("EJavaClass", "ecore.class"),
    ]
    .into_iter()
    .map(|(name, provider)| {
        let datatype = standard_datatype(name)?;
        Ok(ConversionContract {
            declarations: vec![],
            members: vec![],
            datatype: datatype.declaration().clone(),
            provider: ProviderId {
                name: provider.into(),
                version: "1".into(),
            },
            serializable: datatype.serializable(),
        })
    })
    .collect::<Result<Vec<_>, String>>()?;
    let registry = build_catalog_policies(&bundle, &contracts, &[], &[])?;
    let request = InferenceRequest {
        version: 1,
        bundle,
        grammar,
    };
    Ok((migration, request, registry))
}

pub fn replay() -> Result<Vec<String>, String> {
    probe()?;
    generated_model_probe()?;
    construction_probe()
}

fn probe() -> Result<(), String> {
    let (_, request, registry) = inputs()?;
    request
        .validate_grammar(Default::default(), &[], Some(&registry))
        .map_err(|diagnostics| format!("{diagnostics:?}"))?;
    if !cfg!(feature = "live-getter-controls") {
        return Ok(());
    }
    let behavior = request
        .bundle
        .sources
        .iter()
        .find(|source| source.id.uri == DEFAULT_GETTER_URI)
        .ok_or("Missing selected default getter source")?;
    request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            Some(&registry),
            Some(&behavior.id),
        )
        .map(|_| ())
        .map_err(|errors| format!("Strict self-hosting errors: {errors:?}"))
}

/// Compare authored nodes and their links under an explicit fixture scope.
fn construction_probe() -> Result<Vec<String>, String> {
    let (migration, request, registry) = inputs()?;
    let definitions = infer_metamodels_with_profile(
        &request.bundle,
        &request.grammar,
        Default::default(),
        Profile::NativeV82,
        Some(&registry),
    )
    .map_err(|diagnostic| format!("{diagnostic:?}"))?;
    let behavior = definitions
        .bundle
        .sources
        .iter()
        .find(|source| source.id.uri == DEFAULT_GETTER_URI)
        .ok_or("Missing construction behavior source")?
        .id
        .clone();
    let input = BundleCompilation {
        bundle: definitions.bundle,
        ecore: definitions.entry_source,
        materialized_types: definitions.materialized_types,
        namespace: definitions.namespace,
        xtext: Some(request.grammar),
        rcore_behavior: behavior,
    };
    let policy = CompilationSourcePolicy::default();
    let definition = intersect_text::ordinary::prepare_with_context(
        &input,
        &migration,
        Profile::NativeV82,
        &[],
        Some(&registry),
        policy,
        policy,
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))?;
    let grammar = GrammarPolicy::new(&definition);
    let grammar_id = input.xtext.as_ref().ok_or("Missing grammar")?;
    let string_rules = XtextStringRules(grammar_id);
    let capability =
        OpenDraftCapability::new(&definition, &grammar)?.with_string_rules(&string_rules);
    let language = DraftLanguage::bind(&definition, &capability, AnalysisLimits::workbench())?;
    let schema = definition.schema();
    let metamodel = Arc::new(Metamodel::freeze(schema).map_err(|error| error.to_string())?);
    #[cfg(feature = "live-getter-controls")]
    {
        let generic = schema.class_key(
            intersect_model::definitions::compiler::standard_datatype_source_id(),
            ECORE,
            "EGenericType",
        )?;
        let mut raw_type = None;
        for requirement in definition.requirements() {
            if let SemanticRequirement::MemberBehaviorUnverified {
                receiver,
                feature,
                rule_coverage,
                ..
            } = requirement?
                && receiver == generic
                && feature.name == "eRawType"
            {
                assert!(raw_type.replace(rule_coverage).is_none());
            }
        }
        assert_eq!(
            raw_type,
            Some(BuiltinRuleCoverage::ExternalDeclarationUninstalled)
        );
        let mut structure = CompiledStructure::prepare(
            StructureSelection {
                bundle: &input.bundle,
                entry: &input.ecore,
                namespace: &input.namespace,
                materialized_types: &input.materialized_types,
            },
            DeclarationCollection::None,
            PhysicalInputCapture::None,
            Some(&registry),
            ParseLimits::default(),
        )
        .map_err(|error| error.to_string())?;
        if schema.reference_top.is_some() {
            structure.enable_eobject_references()?;
        }
        let compiled = structure
            .check_behavior(
                definition.behavior_source(),
                Some(&registry),
                ParseLimits::default(),
            )
            .and_then(|checked| {
                checked.finish(
                    ParseLimits::default(),
                    true,
                    ModelPreparationMode::Inspection,
                    &[],
                )
            })
            .map_err(|errors| format!("{errors:?}"))?;
        if compiled.schema() != schema {
            return Err(
                "External getter model schema differs from the self-hosted grammar schema".into(),
            );
        }
        live_feature_defaults(&compiled, &metamodel, &registry)?;
        live_feature_types(&compiled, &metamodel)?;
        live_instance_class(&compiled, &metamodel, &registry)?;
        live_raw_types(&compiled, &metamodel)?;
        live_class_members(&compiled, &metamodel)?;
        live_generic_ancestry(&compiled, &metamodel)?;
    }
    let sample = include_str!("SelfHostTiny.xtext");
    let mut projections = Vec::new();
    for (label, text) in [
        ("range", sample.to_owned()),
        ("keyword", sample.replace("'0'..'9'", "'0'")),
        ("missing-end", sample.replace("'0'..'9'", "'0'..")),
    ] {
        let source = Source {
            uri: "memory:/demo/Tiny.xtext".into(),
            text,
        };
        let mut store = FrozenStore::new(metamodel.clone());
        let (evaluation, pending, _) = language.parse_runtime_into(
            &source,
            EvaluationLimits::workbench(),
            &mut store,
            &mut QueryBudget::new(50_000),
        )?;
        if label == "missing-end" {
            assert!(!evaluation.diagnostics.is_empty());
            projections.push(format!("{label}\trejected"));
            continue;
        }
        assert!(evaluation.diagnostics.is_empty(), "{evaluation:?}");
        assert_eq!(pending, 3);
        let lexical_sites = evaluation
            .unresolved_references
            .iter()
            .map(|r| {
                let classifier = schema.declarations.get(&r.target_class).unwrap();
                assert_eq!(
                    classifier.source,
                    *intersect_model::definitions::compiler::standard_datatype_source_id()
                );
                (
                    r.feature.as_str(),
                    r.spelling.as_str(),
                    classifier.name.as_str(),
                    &source.text[r.start..r.end],
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            lexical_sites,
            [
                ("ePackage", "urn:tiny", "EPackage", "\"urn:tiny\""),
                (
                    "ePackage",
                    "http://www.eclipse.org/emf/2002/Ecore",
                    "EPackage",
                    "\"http://www.eclipse.org/emf/2002/Ecore\"",
                ),
                ("classifier", "Root", "EClassifier", "Root"),
            ]
        );
        let rows = store.page(None, 32)?;
        let node = |id: &str| &rows.iter().find(|(_, row)| row.id == id).unwrap().1;
        let class = |key: &str| schema.declarations.get(key).unwrap().name.as_str();
        let root = rows
            .iter()
            .find(|(_, row)| class(&row.class) == "Grammar")
            .unwrap();
        let metamodels = root.1.values["metamodelDeclarations"].as_array().unwrap();
        let [model, imported] = metamodels.as_slice() else {
            return Err("Unexpected metamodel containment".into());
        };
        let model = node(model.as_str().unwrap());
        assert_eq!(class(&model.class), "GeneratedMetamodel");
        assert_eq!(model.values["name"], "tiny");
        assert_eq!(model.values["ePackage"], "?urn:tiny");
        let imported = node(imported.as_str().unwrap());
        assert_eq!(class(&imported.class), "ReferencedMetamodel");
        assert_eq!(imported.values["alias"], "ecore");
        assert_eq!(
            imported.values["ePackage"],
            "?http://www.eclipse.org/emf/2002/Ecore"
        );
        let rules = root.1.values["rules"].as_array().unwrap();
        let [parser, terminal] = rules.as_slice() else {
            return Err("Unexpected rule containment".into());
        };
        let parser = node(parser.as_str().unwrap());
        let terminal = node(terminal.as_str().unwrap());
        assert_eq!(class(&parser.class), "ParserRule");
        assert_eq!(class(&terminal.class), "TerminalRule");
        let group = node(parser.values["alternatives"].as_str().unwrap());
        assert_eq!(class(&group.class), "Group");
        let [action, keyword] = group.values["elements"].as_array().unwrap().as_slice() else {
            return Err("Unexpected parser alternatives".into());
        };
        let action = node(action.as_str().unwrap());
        let keyword = node(keyword.as_str().unwrap());
        assert_eq!(class(&action.class), "Action");
        assert_eq!(class(&keyword.class), "Keyword");
        assert_eq!(keyword.values["value"], "root");
        let reference = node(action.values["type"].as_str().unwrap());
        assert_eq!(class(&reference.class), "TypeRef");
        assert_eq!(reference.values["classifier"], "?Root");
        let body = node(terminal.values["alternatives"].as_str().unwrap());
        let spelling = if class(&body.class) == "CharacterRange" {
            let left = node(body.values["left"].as_str().unwrap());
            let right = node(body.values["right"].as_str().unwrap());
            assert_eq!(class(&left.class), "Keyword");
            assert_eq!(class(&right.class), "Keyword");
            format!(
                "{}..{}",
                left.values["value"].as_str().unwrap(),
                right.values["value"].as_str().unwrap()
            )
        } else {
            assert_eq!(class(&body.class), "Keyword");
            body.values["value"].as_str().unwrap().to_owned()
        };
        projections.push(format!(
            "{label}\t{}\t{}\t{}\t{}\t{spelling}",
            root.1.values["name"].as_str().unwrap(),
            parser.values["name"].as_str().unwrap(),
            terminal.values["name"].as_str().unwrap(),
            class(&body.class),
        ));
        projections.push(link_sample(store, &metamodel, &source, &registry)?);
    }
    let grammar_source = migration.original.source(grammar_id)?;
    let mut store = FrozenStore::new(metamodel.clone());
    let self_limits = EvaluationLimits {
        elements_per_resource: Some(4_096),
        steps_per_resource: Some(10_000_000),
        ..EvaluationLimits::workbench()
    };
    let (self_parse, _, _) = language.parse_runtime_into(
        &Source {
            uri: grammar_source.id.uri.clone(),
            text: grammar_source.text.clone(),
        },
        self_limits,
        &mut store,
        &mut QueryBudget::new(5_000_000),
    )?;
    if !self_parse.diagnostics.is_empty() {
        return Err(format!("Self parse: {:?}", self_parse.diagnostics));
    }
    use std::collections::BTreeMap;
    let elements: BTreeMap<_, _> = store
        .page(None, 4_097)?
        .into_iter()
        .map(|(_, element)| (element.id.clone(), element))
        .collect();
    let root = elements
        .values()
        .find(|element| schema.declarations[&element.class].name == "Grammar")
        .ok_or("Missing constructed Xtext grammar")?;
    let mut paths = BTreeMap::new();
    project_containment(
        schema,
        &elements,
        &mut paths,
        &root.id,
        "/",
        &mut projections,
    )?;
    assert_eq!(paths.len(), elements.len(), "Uncontained grammar objects");
    let terminals = grammar_source
        .dependencies
        .iter()
        .filter_map(|id| migration.original.source(id).ok())
        .find(|source| source.kind == SourceKind::Xtext)
        .ok_or("Missing selected terminal grammar")?;
    let (companion, _, _) = language.parse_runtime_into(
        &Source {
            uri: terminals.id.uri.clone(),
            text: terminals.text.clone(),
        },
        self_limits,
        &mut store,
        &mut QueryBudget::new(5_000_000),
    )?;
    if !companion.diagnostics.is_empty() {
        return Err(format!(
            "Terminal grammar parse: {:?}",
            companion.diagnostics
        ));
    }
    let companion_resource = store
        .resource_record(&terminals.id.uri)?
        .ok_or("Missing constructed Common Terminals grammar")?;
    let [companion_root] = companion_resource.roots.as_slice() else {
        return Err("Common Terminals must have one root".into());
    };
    let mut inference = definitions.grammars;
    let enum_package = DefinitionSource::new(
        "memory:/enum-composition.ecore",
        SourceKind::Ecore,
        include_str!("../../../xtext/enum-composition/model.ecore"),
    );
    let mut additional = Vec::new();
    for (prefix, uri, text, imported) in [
        (
            "statemachine-",
            "memory:/Statemachine.xtext",
            include_str!("Statemachine.xtext"),
            None,
        ),
        (
            "sitemap-",
            "memory:/Sitemap.xtext",
            include_str!("../openhab-sitemap/Sitemap.xtext"),
            None,
        ),
        (
            "thing-",
            "memory:/Thing.xtext",
            include_str!("../openhab-models/Thing.xtext"),
            None,
        ),
        (
            "items-",
            "memory:/Items.xtext",
            include_str!("../openhab-models/Items.xtext"),
            None,
        ),
        (
            "persistence-",
            "memory:/Persistence.xtext",
            include_str!("../openhab-models/Persistence.xtext"),
            None,
        ),
        (
            "enum-scope-",
            "memory:/EnumScope.xtext",
            include_str!("../../../xtext/enum-composition/EnumScope.xtext"),
            Some((&enum_package, "urn:intersect:xtext:enum-composition:1")),
        ),
        (
            "local-reference-",
            "memory:/LocalReferenceScope.xtext",
            include_str!("../../../xtext/terminal-references/LocalReferenceScope.xtext"),
            None,
        ),
        (
            "shorthand-super-",
            "memory:/ShorthandSuperScope.xtext",
            include_str!("../../../xtext/terminal-overrides/ShorthandSuperScope.xtext"),
            None,
        ),
        (
            "parameter-scope-",
            "memory:/ParameterScope.xtext",
            include_str!("../../../xtext/inference-parameters/ParameterScope.xtext"),
            None,
        ),
    ] {
        let source = Source {
            uri: uri.into(),
            text: text.into(),
        };
        inference.push(infer_additional_grammar(
            &source, terminals, imported, &registry,
        )?);
        let (evaluation, _, _) = language.parse_runtime_into(
            &source,
            self_limits,
            &mut store,
            &mut QueryBudget::new(5_000_000),
        )?;
        if !evaluation.diagnostics.is_empty() {
            return Err(format!("{uri}: {:?}", evaluation.diagnostics));
        }
        let record = store
            .resource_record(uri)?
            .ok_or("Missing additional grammar resource")?;
        let [root] = record.roots.as_slice() else {
            return Err(format!("{uri} must have one root"));
        };
        additional.push((prefix, root.clone(), evaluation.unresolved_references));
    }
    let mut linked = vec![
        self_links::Projection {
            prefix: "",
            root: &root.id,
            authored: &self_parse.unresolved_references,
        },
        self_links::Projection {
            prefix: "terminal-",
            root: companion_root,
            authored: &companion.unresolved_references,
        },
    ];
    linked.extend(
        additional
            .iter()
            .map(|(prefix, root, authored)| self_links::Projection {
                prefix,
                root,
                authored,
            }),
    );
    let mut originals = migration.original.clone();
    originals.sources.push(enum_package);
    projections.extend(self_links::link_self(
        store, &originals, &inference, &linked,
    )?);
    Ok(projections)
}

fn infer_additional_grammar(
    source: &Source,
    terminals: &DefinitionSource,
    imported: Option<(&DefinitionSource, &str)>,
    registry: &ConversionRegistry<'_>,
) -> Result<GrammarInference, String> {
    let standard = standard_datatype_source();
    let mut terminals = terminals.clone();
    terminals.dependencies = vec![standard.id.clone()];
    let mut input = DefinitionSource::new(&source.uri, SourceKind::Xtext, &source.text);
    input.dependencies = vec![standard.id.clone(), terminals.id.clone()];
    input
        .dependencies
        .extend(imported.map(|(source, _)| source.id.clone()));
    let id = input.id.clone();
    let mut sources = vec![input, standard, terminals];
    sources.extend(imported.map(|(source, _)| source.clone()));
    let mut bundle = DefinitionBundle {
        version: 1,
        namespaces: imported
            .map(|(source, namespace)| NamespaceBinding {
                namespace: namespace.into(),
                source: source.id.clone(),
            })
            .into_iter()
            .collect(),
        sources,
    };
    if let Some((imported, _)) = imported {
        let targets = [(imported.id.clone(), format!("{}.rcore", imported.id.uri))].into();
        let migration = migrate_ecore_bundle_with_limits(bundle, &targets, ParseLimits::default())
            .map_err(|error| error.to_string())?;
        bundle = migration.converted.ok_or_else(|| {
            let issues = migration
                .reports
                .iter()
                .flat_map(|report| &report.issues)
                .collect::<Vec<_>>();
            format!("{}: {issues:?}", imported.id.uri)
        })?;
    }
    let definitions = infer_metamodels_with_profile(
        &bundle,
        &id,
        SourceLimits {
            declarations: 512,
            ..SourceLimits::default()
        },
        Profile::NativeV82,
        Some(registry),
    )
    .map_err(|error| format!("{}: {error:?}", source.uri))?;
    definitions
        .grammars
        .into_iter()
        .find(|grammar| grammar.source == id)
        .ok_or_else(|| format!("Missing inference report for {}", source.uri))
}

fn project_containment<'a>(
    schema: &intersect_model::definitions::schema::Schema,
    elements: &'a std::collections::BTreeMap<String, intersect_model::core::model::Element>,
    paths: &mut std::collections::BTreeMap<&'a str, String>,
    id: &str,
    path: &str,
    rows: &mut Vec<String>,
) -> Result<(), String> {
    use serde_json::Value;
    use std::fmt::Write;

    let element = elements.get(id).ok_or("Missing contained grammar object")?;
    if paths.insert(&element.id, path.to_owned()).is_some() {
        return Err("Repeated containment in constructed grammar".into());
    }
    rows.push(format!(
        "object\t{path}\t{}",
        schema.declarations[&element.class].name
    ));
    for (name, field) in schema.features(&element.class)? {
        let Some(value) = element.values.get(&name) else {
            continue;
        };
        if field.derived || field.transient || value.is_null() || value == &field.default {
            continue;
        }
        let values = value
            .as_array()
            .map_or(std::slice::from_ref(value), Vec::as_slice);
        for (index, value) in values.iter().enumerate() {
            if field.containment {
                let child = value.as_str().ok_or("Invalid contained grammar object")?;
                let separator = if path == "/" { "" } else { "/" };
                project_containment(
                    schema,
                    elements,
                    paths,
                    child,
                    &format!("{path}{separator}{name}/{index}"),
                    rows,
                )?;
            } else if !field.reference {
                let text = match value {
                    Value::String(text) => std::borrow::Cow::Borrowed(text.as_str()),
                    Value::Bool(_) | Value::Number(_) => std::borrow::Cow::Owned(value.to_string()),
                    _ => {
                        return Err(format!(
                            "Unexpected grammar attribute representation for {name}"
                        ));
                    }
                };
                let mut row = format!("value\t{path}\t{name}\t{index}\t");
                for byte in text.bytes() {
                    write!(&mut row, "{byte:02x}").map_err(|error| error.to_string())?;
                }
                rows.push(row);
            }
        }
    }
    Ok(())
}

#[cfg(feature = "live-getter-controls")]
fn live_feature_defaults(
    compiled: &CompiledModelDefinition<'_>,
    metamodel: &Arc<Metamodel>,
    registry: &ConversionRegistry<'_>,
) -> Result<(), String> {
    use serde_json::{Value, json};
    const INTEGER: &str = "ACED0005737200116A6176612E6C616E672E496E746567657212E2A0A4F781873802000149000576616C7565787200106A6176612E6C616E672E4E756D62657286AC951D0B94E08B02000078700000002A";
    const STRING: &str = "ACED00057400023432";

    let schema = metamodel.schema();
    let standard = intersect_model::definitions::compiler::standard_datatype_source_id();
    let sample = DefinitionSource::new(
        "memory:/live-default-types.ecore",
        SourceKind::Ecore,
        r#"<ecore:EPackage xmlns:ecore="http://www.eclipse.org/emf/2002/Ecore"
              xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" name="sample" nsURI="urn:default-types">
            <eClassifiers xsi:type="ecore:EDataType" name="EInt" instanceClassName="long"/>
            <eClassifiers xsi:type="ecore:EEnum" name="Mode">
              <eLiterals name="FIRST" literal="first" value="7"/>
              <eLiterals name="SECOND" literal="second" value="8"/>
            </eClassifiers>
          </ecore:EPackage>"#,
    );
    let mut bundle = compiled.sources().clone();
    bundle.sources.push(sample.clone());
    let sources = Resolver::new_with_limits(&bundle, ParseLimits::default())
        .map_err(|error| error.to_string())?;
    let resources = ResourceSet::new(&bundle)?;
    let alias = resources.resolve(&sample.id, "#//EInt")?;
    let mode = resources.resolve(&sample.id, "#//Mode")?;
    let classifiers = [
        ("EInt".to_owned(), resources.resolve(standard, "#//EInt")?),
        (
            "EString".to_owned(),
            resources.resolve(standard, "#//EString")?,
        ),
        (
            "EJavaObject".to_owned(),
            resources.resolve(standard, "#//EJavaObject")?,
        ),
        (
            "EIntegerObject".to_owned(),
            resources.resolve(standard, "#//EIntegerObject")?,
        ),
        ("alias".to_owned(), alias.clone()),
        ("Mode".to_owned(), mode.clone()),
        (
            "first".to_owned(),
            resources.resolve(&sample.id, "#//Mode/FIRST")?,
        ),
        (
            "second".to_owned(),
            resources.resolve(&sample.id, "#//Mode/SECOND")?,
        ),
    ]
    .into();
    let mut store = FrozenStore::new(metamodel.clone());
    let transaction = store.begin()?;
    for (id, name) in [
        ("field", "EAttribute"),
        ("generic", "EGenericType"),
        ("EInt", "EDataType"),
        ("EString", "EDataType"),
        ("EJavaObject", "EDataType"),
        ("EIntegerObject", "EDataType"),
        ("alias", "EDataType"),
        ("Mode", "EEnum"),
        ("first", "EEnumLiteral"),
        ("second", "EEnumLiteral"),
        ("Owner", "EClass"),
    ] {
        store.create_element(
            schema,
            id,
            schema.class_key(standard, ECORE, name)?,
            "memory:/defaults",
            0,
            0,
        )?;
    }
    let read = |store: &FrozenStore| {
        intersect_model::ecore_defaults::read_feature_default(
            schema,
            &sources,
            store,
            "field",
            &classifiers,
            Some(registry),
            &mut QueryBudget::new(50_000),
        )
    };
    let read_boxed = |store: &FrozenStore, conversions: &ConversionRegistry<'_>| {
        intersect_model::ecore_defaults::read_boxed_feature_default(
            schema,
            &sources,
            store,
            "field",
            &classifiers,
            conversions,
            &mut QueryBudget::new(50_000),
        )
    };
    let object_datatype = standard_datatype("EJavaObject")?;
    let attribute = schema.class_key(standard, ECORE, "EAttribute")?;
    let structural = schema.class_key(standard, ECORE, "EStructuralFeature")?;
    let output = schema.effective_feature(attribute, "defaultValue")?.feature;
    let bound = ExternalGetter::bind(
        compiled,
        structural,
        "defaultValue",
        "default_value",
        Some(registry),
        |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
            intersect_model::ecore_defaults::read_boxed_feature_default(
                schema,
                &sources,
                store,
                id,
                &classifiers,
                registry,
                budget,
            )
        },
    )?;
    assert!(bound.supports(attribute, "defaultValue"));
    assert!(!bound.supports(attribute, "defaultValueLiteral"));
    let wrong_result = |_: &dyn ModelRead, _: &str, _: &mut QueryBudget| Ok(json!(42));
    assert!(
        ExternalGetter::bind(
            compiled,
            structural,
            "defaultValue",
            "other",
            Some(registry),
            wrong_result
        )
        .is_err()
    );
    let bad = ExternalGetter::bind(
        compiled,
        structural,
        "defaultValue",
        "default_value",
        Some(registry),
        wrong_result,
    )?;
    assert!(
        bad.read(
            &store,
            "field",
            "defaultValue",
            &mut QueryBudget::new(50_000)
        )
        .is_err()
    );
    let format_boxed = |store: &FrozenStore| {
        let value = bound.read(
            store,
            "field",
            "defaultValue",
            &mut QueryBudget::new(50_000),
        )?;
        schema.validate_attribute_with_conversions(output, &value, registry)?;
        registry.format_datatype(&object_datatype, &value)
    };
    assert_eq!(read(&store)?, Value::Null);
    assert_eq!(read_boxed(&store, registry)?, Value::Null);
    store.set_value("field", "eType", Some(json!("?unlinked")))?;
    assert!(read(&store).unwrap_err().contains("Unresolved"));
    store.set_resolved_value("field", "eType", Some(json!("EInt")))?;
    assert_eq!(read(&store)?, json!(0));
    store.set_value("field", "upperBound", Some(json!(-1)))?;
    assert_eq!(read(&store)?, Value::Null);
    store.set_value("field", "defaultValueLiteral", Some(json!("42")))?;
    assert_eq!(read(&store)?, json!(42));
    assert_eq!(format_boxed(&store)?, INTEGER);
    assert!(read_boxed(&store, &ConversionRegistry::default()).is_err());
    store.set_resolved_value("field", "eGenericType", Some(json!("generic")))?;
    store.set_resolved_value("generic", "eClassifier", Some(json!("EString")))?;
    assert!(read(&store).unwrap_err().contains("disagrees"));
    store.set_resolved_value("field", "eType", None)?;
    assert_eq!(read(&store)?, json!("42"));
    assert_eq!(format_boxed(&store)?, STRING);

    store.set_resolved_value("generic", "eClassifier", Some(json!("alias")))?;
    let nominal = intersect_model::definitions::compiler::import_datatype_bundle(&bundle, &alias)
        .map_err(|error| error.to_string())?;
    assert_eq!(read(&store)?, json!(nominal.parse("42")?));
    let long = intersect_model::conversion::box_ecore_scalar(
        intersect_model::definitions::scalars::Builtin::ELong,
        &json!({"kind": "int64", "value": "42"}),
        registry,
    )?;
    assert_eq!(read_boxed(&store, registry)?, long);

    store.set_resolved_value("generic", "eClassifier", Some(json!("EJavaObject")))?;
    store.set_value("field", "defaultValueLiteral", Some(json!(INTEGER)))?;
    assert_eq!(format_boxed(&store)?, INTEGER);

    store.set_resolved_value("generic", "eClassifier", Some(json!("Mode")))?;
    store.set_value("field", "defaultValueLiteral", Some(json!("second")))?;
    let enumeration = intersect_model::definitions::compiler::import_enum_bundle(&bundle, &mode)
        .map_err(|error| error.to_string())?;
    assert_eq!(read(&store)?, json!(enumeration.parse("second")?));
    assert!(
        read_boxed(&store, registry)
            .unwrap_err()
            .contains("Enum default")
    );

    let classifier_class = schema.class_key(standard, ECORE, "EClassifier")?;
    let classifier_default = ExternalGetter::bind(
        compiled,
        classifier_class,
        "defaultValue",
        "classifier_default",
        Some(registry),
        |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
            intersect_model::ecore_defaults::read_boxed_classifier_default(
                schema,
                &sources,
                store,
                id,
                &classifiers,
                registry,
                budget,
            )
        },
    )?;
    let read_classifier = |store: &FrozenStore, id| {
        intersect_model::ecore_defaults::read_classifier_default(
            schema,
            &sources,
            store,
            id,
            &classifiers,
            &mut QueryBudget::new(50_000),
        )
    };
    for id in ["Owner", "EIntegerObject", "EString", "EJavaObject", "Mode"] {
        assert_eq!(read_classifier(&store, id)?, Value::Null);
        assert_eq!(
            classifier_default.read(&store, id, "defaultValue", &mut QueryBudget::new(50_000))?,
            Value::Null
        );
    }
    assert_eq!(read_classifier(&store, "EInt")?, json!(0));
    assert_eq!(
        read_classifier(&store, "alias")?,
        json!(nominal.parse("0")?)
    );
    let boxed_zero = classifier_default.read(
        &store,
        "EInt",
        "defaultValue",
        &mut QueryBudget::new(50_000),
    )?;
    assert_eq!(
        registry.format_datatype(&object_datatype, &boxed_zero)?,
        format!("{}00", &INTEGER[..INTEGER.len() - 2])
    );
    for (first, second) in [("first", "second"), ("second", "first")] {
        store.set_resolved_value("Mode", "eLiterals", Some(json!([first, second])))?;
        assert_eq!(
            read_classifier(&store, "Mode")?,
            json!(enumeration.value_by_id(&classifiers[first])?)
        );
        assert!(
            classifier_default
                .read(
                    &store,
                    "Mode",
                    "defaultValue",
                    &mut QueryBudget::new(50_000)
                )
                .unwrap_err()
                .contains("Enum default")
        );
    }
    store.rollback(&transaction)?;
    assert!(read(&store).is_err());
    Ok(())
}

#[cfg(feature = "live-getter-controls")]
fn live_raw_types(
    compiled: &CompiledModelDefinition,
    metamodel: &Arc<Metamodel>,
) -> Result<(), String> {
    use intersect_model::ecore_raw_types::{RawTypeDefaults, read_raw_type};
    use serde_json::json;

    let schema = metamodel.schema();
    let standard = intersect_model::definitions::compiler::standard_datatype_source_id();
    let class = |name| schema.class_key(standard, ECORE, name);
    let defaults = RawTypeDefaults {
        object: "ecore:object",
        java_object: "ecore:java-object",
    };
    let bound = ExternalGetter::bind(
        compiled,
        class("EGenericType")?,
        "eRawType",
        "raw_type",
        None,
        |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
            read_raw_type(schema, store, id, defaults, budget).map(serde_json::Value::String)
        },
    )?;
    let mut store = FrozenStore::new(metamodel.clone());
    let transaction = store.begin()?;
    for (id, kind) in [
        (defaults.object, "EClass"),
        (defaults.java_object, "EDataType"),
        ("impostor", "EDataType"),
        ("node", "EClass"),
        ("string", "EDataType"),
        ("parameter", "ETypeParameter"),
        ("alias", "ETypeParameter"),
        ("reference", "EReference"),
        ("attribute", "EAttribute"),
        ("subclass", "EClass"),
        ("application", "EGenericType"),
        ("argument", "EGenericType"),
        ("wildcard", "EGenericType"),
        ("wildcard-bound", "EGenericType"),
        ("string-bound", "EGenericType"),
        ("node-bound", "EGenericType"),
        ("standalone-use", "EGenericType"),
        ("reference-use", "EGenericType"),
        ("attribute-use", "EGenericType"),
        ("supertype-use", "EGenericType"),
        ("alias-bound", "EGenericType"),
        ("alias-use", "EGenericType"),
    ] {
        store.create_element(schema, id, class(kind)?, "memory:/raw-types", 0, 0)?;
    }
    store.set_value(defaults.java_object, "name", Some(json!("EJavaObject")))?;
    store.set_value("impostor", "name", Some(json!("EJavaObject")))?;
    for (id, classifier) in [
        ("application", "node"),
        ("argument", "string"),
        ("wildcard-bound", "node"),
        ("string-bound", "string"),
        ("node-bound", "node"),
    ] {
        store.set_resolved_value(id, "eClassifier", Some(json!(classifier)))?;
    }
    store.set_resolved_value("application", "eTypeArguments", Some(json!(["argument"])))?;
    store.set_resolved_value("wildcard", "eUpperBound", Some(json!("wildcard-bound")))?;
    store.set_resolved_value(
        "parameter",
        "eBounds",
        Some(json!(["string-bound", "node-bound"])),
    )?;
    for id in [
        "standalone-use",
        "reference-use",
        "attribute-use",
        "supertype-use",
    ] {
        store.set_resolved_value(id, "eTypeParameter", Some(json!("parameter")))?;
    }
    store.set_resolved_value("reference", "eGenericType", Some(json!("reference-use")))?;
    store.set_resolved_value("attribute", "eGenericType", Some(json!("attribute-use")))?;
    store.set_resolved_value(
        "subclass",
        "eGenericSuperTypes",
        Some(json!(["supertype-use"])),
    )?;
    let read =
        |store: &FrozenStore, id| bound.read(store, id, "eRawType", &mut QueryBudget::new(50_000));
    for (id, expected) in [
        ("application", "node"),
        ("wildcard", defaults.java_object),
        ("standalone-use", "string"),
        ("reference-use", "node"),
        ("attribute-use", "string"),
        ("supertype-use", "node"),
    ] {
        assert_eq!(read(&store, id)?, json!(expected));
    }
    store.set_resolved_value("wildcard", "eUpperBound", None)?;
    store.set_resolved_value("wildcard", "eLowerBound", Some(json!("wildcard-bound")))?;
    assert_eq!(read(&store, "wildcard")?, json!(defaults.java_object));
    store.set_resolved_value(
        "parameter",
        "eBounds",
        Some(json!(["node-bound", "string-bound"])),
    )?;
    for (id, expected) in [
        ("standalone-use", "node"),
        ("reference-use", "node"),
        ("attribute-use", "string"),
        ("supertype-use", "node"),
    ] {
        assert_eq!(read(&store, id)?, json!(expected));
    }
    store.set_resolved_value("alias-bound", "eTypeParameter", Some(json!("parameter")))?;
    store.set_resolved_value("alias", "eBounds", Some(json!(["alias-bound"])))?;
    store.set_resolved_value("alias-use", "eTypeParameter", Some(json!("alias")))?;
    assert_eq!(read(&store, "alias-use")?, json!("node"));
    store.set_resolved_value("attribute", "eGenericType", Some(json!("alias-use")))?;
    assert_eq!(read(&store, "alias-use")?, json!(defaults.java_object));
    store.set_resolved_value("attribute", "eGenericType", Some(json!("attribute-use")))?;
    store.set_resolved_value("parameter", "eBounds", Some(json!([])))?;
    assert_eq!(read(&store, "reference-use")?, json!(defaults.object));
    assert_eq!(read(&store, "standalone-use")?, json!(defaults.java_object));
    assert_eq!(read(&store, "attribute-use")?, json!(defaults.java_object));
    assert_eq!(read(&store, "supertype-use")?, json!(defaults.object));
    store.set_value("application", "eClassifier", Some(json!("?unlinked")))?;
    assert!(
        read(&store, "application")
            .unwrap_err()
            .contains("Unresolved")
    );
    store.set_resolved_value("parameter", "eBounds", Some(json!(["string-bound"])))?;
    store.set_resolved_value("string-bound", "eClassifier", None)?;
    store.set_resolved_value("string-bound", "eTypeParameter", Some(json!("parameter")))?;
    assert!(
        read(&store, "standalone-use")
            .unwrap_err()
            .contains("Cyclic")
    );
    assert!(
        bound
            .read(
                &store,
                "reference-use",
                "eRawType",
                &mut QueryBudget::new(1)
            )
            .is_err()
    );
    store.rollback(&transaction)?;
    Ok(())
}

#[cfg(feature = "live-getter-controls")]
fn live_instance_class(
    compiled: &CompiledModelDefinition<'_>,
    metamodel: &Arc<Metamodel>,
    registry: &ConversionRegistry<'_>,
) -> Result<(), String> {
    use intersect_model::{
        class_conversion::read_instance_class, definitions::generic_types::Type,
    };
    use serde_json::{Value, json};

    let schema = metamodel.schema();
    let standard = intersect_model::definitions::compiler::standard_datatype_source_id();
    let datatype = standard_datatype("EJavaClass")?;
    let classifier = schema.class_key(standard, ECORE, "EClassifier")?;
    let effective = schema.effective_feature(classifier, "instanceClass")?;
    assert_eq!(
        effective.feature.datatype.as_ref(),
        Some(datatype.declaration())
    );
    let domains = schema.feature_domains(classifier, "instanceClass");
    let [domain] = domains.as_slice() else {
        return Err("Missing exact instanceClass source domain".into());
    };
    assert!(
        matches!(&domain.source.expression, Type::Classifier { declaration, arguments, raw: false }
        if declaration == datatype.declaration() && matches!(arguments.as_slice(), [Type::Wildcard { upper: None, lower: None }]))
    );
    assert_eq!(
        domain.lexical_target.as_deref(),
        Some(effective.feature.target.as_str())
    );
    assert_eq!(
        domain.alternatives.as_slice(),
        [effective.feature.target.as_str()]
    );
    assert!(domain.unresolved.is_empty());
    let getter = ExternalGetter::bind(
        compiled,
        classifier,
        "instanceClass",
        "instance_class",
        Some(registry),
        |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
            read_instance_class(schema, store, id, registry, budget)
        },
    )?;
    let mut store = FrozenStore::new(metamodel.clone());
    let transaction = store.begin()?;
    store.create_element(
        schema,
        "type",
        schema.class_key(standard, ECORE, "EClass")?,
        "memory:/instance-class",
        0,
        0,
    )?;
    let read = |store: &FrozenStore| {
        getter.read(
            store,
            "type",
            "instanceClass",
            &mut QueryBudget::new(50_000),
        )
    };
    assert_eq!(read(&store)?, Value::Null);
    assert!(
        read_instance_class(
            schema,
            &store,
            "type",
            &ConversionRegistry::default(),
            &mut QueryBudget::new(50_000)
        )
        .is_err()
    );
    for (name, descriptor) in [
        ("int", "int"),
        ("java.lang.String", "java.lang.String"),
        ("int[][]", "[[I"),
        ("[[I", "[[I"),
        ("java.lang.String[]", "[Ljava.lang.String;"),
    ] {
        store.set_value("type", "instanceClassName", Some(json!(name)))?;
        assert_eq!(
            registry.format_datatype(&datatype, &read(&store)?)?,
            descriptor
        );
    }
    for name in ["void", "example.missing.Class", "example.missing.Class[]"] {
        store.set_value("type", "instanceClassName", Some(json!(name)))?;
        assert_eq!(read(&store)?, Value::Null);
    }
    store.set_value("type", "instanceClassName", None)?;
    for (name, descriptor) in [
        ("java.lang.Class<java.lang.String>[]", "[Ljava.lang.Class;"),
        ("T[]", "[Ljava.lang.Object;"),
    ] {
        store.set_value("type", "instanceTypeName", Some(json!(name)))?;
        assert_eq!(
            registry.format_datatype(&datatype, &read(&store)?)?,
            descriptor
        );
    }
    store.rollback(&transaction)
}

#[cfg(feature = "live-getter-controls")]
fn live_generic_ancestry(
    compiled: &CompiledModelDefinition<'_>,
    metamodel: &Arc<Metamodel>,
) -> Result<(), String> {
    use intersect_model::ecore_generic_ancestry::read_all_generic_super_types;
    use serde_json::{Value, json};
    let schema = metamodel.schema();
    let standard = intersect_model::definitions::compiler::standard_datatype_source_id();
    let class = |name| schema.class_key(standard, ECORE, name);
    let mut store = FrozenStore::new(metamodel.clone());
    let transaction = store.begin()?;
    for (kind, ids) in [
        (
            "EClass",
            &["root", "left", "right", "leaf", "text", "other"][..],
        ),
        ("ETypeParameter", &["T", "L", "R"]),
        (
            "EGenericType",
            &[
                "left-root",
                "left-parameter",
                "right-root",
                "right-parameter",
                "leaf-left",
                "left-text",
                "leaf-right",
                "right-text",
                "leaf-raw",
            ],
        ),
    ] {
        for id in ids {
            store.create_element(schema, id, class(kind)?, "memory:/generic-ancestry", 0, 0)?;
        }
    }
    for (owner, parameter) in [("root", "T"), ("left", "L"), ("right", "R")] {
        store.set_resolved_value(owner, "eTypeParameters", Some(json!([parameter])))?;
    }
    for (owner, edge, target, argument) in [
        ("left", "left-root", "root", "left-parameter"),
        ("right", "right-root", "root", "right-parameter"),
        ("leaf", "leaf-left", "left", "left-text"),
        ("leaf", "leaf-right", "right", "right-text"),
    ] {
        store.append_value(owner, "eGenericSuperTypes", json!(edge))?;
        store.set_resolved_value(edge, "eClassifier", Some(json!(target)))?;
        store.set_resolved_value(edge, "eTypeArguments", Some(json!([argument])))?;
    }
    for (edge, parameter) in [("left-parameter", "L"), ("right-parameter", "R")] {
        store.set_resolved_value(edge, "eTypeParameter", Some(json!(parameter)))?;
    }
    for edge in ["left-text", "right-text"] {
        store.set_resolved_value(edge, "eClassifier", Some(json!("text")))?;
    }
    let getter = ExternalGetter::bind(
        compiled,
        class("EClass")?,
        "eAllGenericSuperTypes",
        "eAllGenericSuperTypes",
        None,
        |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
            Ok(Value::Array(
                read_all_generic_super_types(schema, store, id, budget)?
                    .into_iter()
                    .map(Value::String)
                    .collect(),
            ))
        },
    )?;
    let read = |store: &FrozenStore| {
        getter.read(
            store,
            "leaf",
            "eAllGenericSuperTypes",
            &mut QueryBudget::new(50_000),
        )
    };
    assert_eq!(
        read(&store)?,
        json!(["left-root", "leaf-left", "leaf-right"])
    );
    assert_eq!(
        store.value("left-parameter", "eTypeParameter")?,
        Some(json!("L"))
    );
    store.set_resolved_value("right-text", "eClassifier", Some(json!("other")))?;
    assert_eq!(
        read(&store)?,
        json!(["left-root", "leaf-left", "right-root", "leaf-right"])
    );
    store.set_resolved_value("leaf-raw", "eClassifier", Some(json!("root")))?;
    store.set_resolved_value(
        "leaf",
        "eGenericSuperTypes",
        Some(json!(["leaf-left", "leaf-raw", "leaf-right"])),
    )?;
    assert_eq!(
        read(&store)?,
        json!(["left-root", "leaf-left", "leaf-right"])
    );
    store.set_resolved_value(
        "leaf",
        "eGenericSuperTypes",
        Some(json!(["leaf-raw", "leaf-left"])),
    )?;
    assert_eq!(read(&store)?, json!(["leaf-raw", "leaf-left"]));
    store.set_resolved_value("leaf", "eGenericSuperTypes", Some(json!([])))?;
    store.set_resolved_value("leaf", "eSuperTypes", Some(json!(["root"])))?;
    assert!(read(&store).unwrap_err().contains("linked EGenericType"));
    store.rollback(&transaction)
}

#[cfg(feature = "live-getter-controls")]
fn live_class_members(
    compiled: &CompiledModelDefinition<'_>,
    metamodel: &Arc<Metamodel>,
) -> Result<(), String> {
    use intersect_model::ecore_classes::{ClassProperty::*, read_class_property};
    use serde_json::{Value, json};
    let schema = metamodel.schema();
    let standard = intersect_model::definitions::compiler::standard_datatype_source_id();
    let class = |name| schema.class_key(standard, ECORE, name);
    let eclass = class("EClass")?;
    let mut store = FrozenStore::new(metamodel.clone());
    let transaction = store.begin()?;
    for (id, kind) in [
        ("base", "EClass"),
        ("left", "EClass"),
        ("right", "EClass"),
        ("leaf", "EClass"),
        ("generic", "EGenericType"),
        ("base-id", "EAttribute"),
        ("left-name", "EAttribute"),
        ("leaf-id", "EAttribute"),
        ("base-link", "EReference"),
        ("right-child", "EReference"),
        ("leaf-link", "EReference"),
        ("base-operation", "EOperation"),
        ("leaf-operation", "EOperation"),
    ] {
        store.create_element(schema, id, class(kind)?, "memory:/class-members", 0, 0)?;
    }
    for (id, field, value) in [
        ("left", "eSuperTypes", json!(["base"])),
        ("right", "eGenericSuperTypes", json!(["generic"])),
        ("generic", "eClassifier", json!("base")),
        ("leaf", "eSuperTypes", json!(["left", "right"])),
        (
            "base",
            "eStructuralFeatures",
            json!(["base-id", "base-link"]),
        ),
        ("left", "eStructuralFeatures", json!(["left-name"])),
        ("right", "eStructuralFeatures", json!(["right-child"])),
        (
            "leaf",
            "eStructuralFeatures",
            json!(["leaf-link", "leaf-id"]),
        ),
        ("base", "eOperations", json!(["base-operation"])),
        ("leaf", "eOperations", json!(["leaf-operation"])),
    ] {
        store.set_resolved_value(id, field, Some(value))?;
    }
    for id in ["base-id", "leaf-id"] {
        store.set_value(id, "iD", Some(json!(true)))?;
        store.set_value(id, "name", Some(json!("same-name")))?;
    }
    store.set_value("right-child", "containment", Some(json!(true)))?;
    store.set_value("right-child", "derived", Some(json!(true)))?;
    for (name, property, expected) in [
        (
            "eAllAttributes",
            AllAttributes,
            json!(["base-id", "left-name", "leaf-id"]),
        ),
        (
            "eAllReferences",
            AllReferences,
            json!(["base-link", "right-child", "leaf-link"]),
        ),
        ("eAttributes", Attributes, json!(["leaf-id"])),
        ("eReferences", References, json!(["leaf-link"])),
        ("eAllContainments", AllContainments, json!(["right-child"])),
        (
            "eAllOperations",
            AllOperations,
            json!(["base-operation", "leaf-operation"]),
        ),
        (
            "eAllStructuralFeatures",
            AllStructuralFeatures,
            json!([
                "base-id",
                "base-link",
                "left-name",
                "right-child",
                "leaf-link",
                "leaf-id"
            ]),
        ),
        (
            "eAllSuperTypes",
            AllSuperTypes,
            json!(["base", "left", "right"]),
        ),
        ("eIDAttribute", IdAttribute, json!("base-id")),
    ] {
        let getter = ExternalGetter::bind(
            compiled,
            eclass,
            name,
            name,
            None,
            |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
                read_class_property(schema, store, id, property, budget)
            },
        )?;
        assert_eq!(
            getter.read(&store, "leaf", name, &mut QueryBudget::new(50_000))?,
            expected,
            "{name}"
        );
    }
    let read = |store: &FrozenStore, property| {
        read_class_property(
            schema,
            store,
            "leaf",
            property,
            &mut QueryBudget::new(50_000),
        )
    };
    store.set_value("base-id", "iD", Some(json!(false)))?;
    assert_eq!(read(&store, IdAttribute)?, json!("leaf-id"));
    store.set_value("leaf-id", "iD", Some(json!(false)))?;
    assert_eq!(read(&store, IdAttribute)?, Value::Null);
    store.set_resolved_value("leaf", "eSuperTypes", Some(json!(["right", "left"])))?;
    assert_eq!(
        read(&store, AllSuperTypes)?,
        json!(["base", "right", "left"])
    );
    assert_eq!(
        read(&store, AllStructuralFeatures)?,
        json!([
            "base-id",
            "base-link",
            "right-child",
            "left-name",
            "leaf-link",
            "leaf-id"
        ])
    );
    assert!(
        read_class_property(
            schema,
            &store,
            "leaf",
            AllAttributes,
            &mut QueryBudget::new(1)
        )
        .is_err()
    );
    store.set_resolved_value("base", "eSuperTypes", Some(json!(["leaf"])))?;
    assert!(read(&store, AllAttributes).unwrap_err().contains("Cyclic"));
    store.set_value("base", "eSuperTypes", Some(json!(["?unlinked"])))?;
    assert!(
        read(&store, AllAttributes)
            .unwrap_err()
            .contains("Unresolved")
    );
    store.rollback(&transaction)
}

#[cfg(feature = "live-getter-controls")]
fn live_feature_types(
    compiled: &CompiledModelDefinition<'_>,
    metamodel: &Arc<Metamodel>,
) -> Result<(), String> {
    use intersect_model::{definitions::schema::Schema, ecore_features};
    use serde_json::{Value, json};

    let schema = metamodel.schema();
    let standard = intersect_model::definitions::compiler::standard_datatype_source_id();
    let class = |name| schema.class_key(standard, ECORE, name);
    let mut store = FrozenStore::new(metamodel.clone());
    let transaction = store.begin()?;
    for (id, kind) in [
        ("attribute", "EAttribute"),
        ("reference", "EReference"),
        ("opposite", "EReference"),
        ("generic", "EGenericType"),
        ("EInt", "EDataType"),
        ("Mode", "EEnum"),
        ("Owner", "EClass"),
        ("Other", "EClass"),
    ] {
        store.create_element(schema, id, class(kind)?, "memory:/feature-types", 0, 0)?;
    }
    type ReadType =
        fn(&Schema, &dyn ModelRead, &str, &mut QueryBudget) -> Result<Option<String>, String>;
    let bind_type = |kind, feature, function, read: ReadType| {
        ExternalGetter::bind(
            compiled,
            class(kind)?,
            feature,
            function,
            None,
            move |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
                Ok(read(schema, store, id, budget)?.map_or(Value::Null, Value::String))
            },
        )
    };
    let attribute = bind_type(
        "EAttribute",
        "eAttributeType",
        "attribute_type",
        ecore_features::read_attribute_type,
    )?;
    let reference = bind_type(
        "EReference",
        "eReferenceType",
        "reference_type",
        ecore_features::read_reference_type,
    )?;
    let mut budget = QueryBudget::new(50_000);
    assert_eq!(
        ecore_features::read_attribute_type(schema, &store, "attribute", &mut budget)?,
        None
    );
    assert!(
        attribute
            .read(&store, "attribute", "eAttributeType", &mut budget)
            .is_err()
    );
    assert_eq!(
        ecore_features::read_reference_type(schema, &store, "reference", &mut budget)?,
        None
    );
    store.set_resolved_value("attribute", "eType", Some(json!("EInt")))?;
    assert_eq!(
        attribute.read(&store, "attribute", "eAttributeType", &mut budget)?,
        json!("EInt")
    );
    store.set_resolved_value("attribute", "eType", Some(json!("Mode")))?;
    assert_eq!(
        attribute.read(&store, "attribute", "eAttributeType", &mut budget)?,
        json!("Mode")
    );
    store.set_resolved_value("attribute", "eType", Some(json!("Owner")))?;
    assert_eq!(
        ecore_features::read_attribute_type(schema, &store, "attribute", &mut budget)?,
        None
    );
    store.set_resolved_value("reference", "eType", Some(json!("Owner")))?;
    assert_eq!(
        reference.read(&store, "reference", "eReferenceType", &mut budget)?,
        json!("Owner")
    );
    store.set_resolved_value("reference", "eType", Some(json!("EInt")))?;
    assert_eq!(
        ecore_features::read_reference_type(schema, &store, "reference", &mut budget)?,
        None
    );
    store.set_resolved_value("reference", "eType", None)?;
    store.set_resolved_value("reference", "eGenericType", Some(json!("generic")))?;
    store.set_resolved_value("generic", "eClassifier", Some(json!("Other")))?;
    assert_eq!(
        reference.read(&store, "reference", "eReferenceType", &mut budget)?,
        json!("Other")
    );
    store.set_resolved_value("reference", "eType", Some(json!("Owner")))?;
    assert!(
        reference
            .read(&store, "reference", "eReferenceType", &mut budget)
            .is_err()
    );

    type ReadBool = fn(&Schema, &dyn ModelRead, &str, &mut QueryBudget) -> Result<bool, String>;
    let bind_bool = |kind, feature, function, read: ReadBool| {
        ExternalGetter::bind(
            compiled,
            class(kind)?,
            feature,
            function,
            None,
            move |store: &dyn ModelRead, id: &str, budget: &mut QueryBudget| {
                Ok(Value::Bool(read(schema, store, id, budget)?))
            },
        )
    };
    let container = bind_bool(
        "EReference",
        "container",
        "is_container",
        ecore_features::read_reference_container,
    )?;
    assert_eq!(
        container.read(&store, "reference", "container", &mut budget)?,
        json!(false)
    );
    store.set_resolved_value("reference", "eOpposite", Some(json!("opposite")))?;
    assert_eq!(
        container.read(&store, "reference", "container", &mut budget)?,
        json!(false)
    );
    store.set_value("opposite", "containment", Some(json!(true)))?;
    assert_eq!(
        container.read(&store, "reference", "container", &mut budget)?,
        json!(true)
    );
    let many = bind_bool(
        "ETypedElement",
        "many",
        "is_many",
        ecore_features::read_many,
    )?;
    let required = bind_bool(
        "ETypedElement",
        "required",
        "is_required",
        ecore_features::read_required,
    )?;
    for (bound, expected) in [
        (None, false),
        (Some(-2), false),
        (Some(-1), true),
        (Some(0), false),
        (Some(1), false),
        (Some(2), true),
    ] {
        store.set_value("attribute", "upperBound", bound.map(|value| json!(value)))?;
        assert_eq!(
            many.read(&store, "attribute", "many", &mut budget)?,
            json!(expected)
        );
    }
    for (bound, expected) in [
        (None, false),
        (Some(-1), false),
        (Some(0), false),
        (Some(1), true),
    ] {
        store.set_value("attribute", "lowerBound", bound.map(|value| json!(value)))?;
        assert_eq!(
            required.read(&store, "attribute", "required", &mut budget)?,
            json!(expected)
        );
    }
    store.rollback(&transaction)
}

fn link_sample(
    store: FrozenStore,
    metamodel: &Metamodel,
    source: &Source,
    registry: &ConversionRegistry<'_>,
) -> Result<String, String> {
    let standard = standard_datatype_source();
    let mut input = DefinitionSource::new(&source.uri, SourceKind::Xtext, &source.text);
    input.dependencies.push(standard.id.clone());
    let definitions = infer_metamodels_with_profile(
        &DefinitionBundle {
            version: 1,
            namespaces: vec![],
            sources: vec![input.clone(), standard.clone()],
        },
        &input.id,
        Default::default(),
        Profile::NativeV82,
        Some(registry),
    )
    .map_err(|error| format!("{error:?}"))?;
    let [generated] = definitions.metamodels.as_slice() else {
        return Err("Expected one generated metamodel".into());
    };
    let imported = Document::parse(standard).map_err(|error| error.to_string())?;
    let imported_attribute = |name| {
        imported
            .root
            .attributes
            .iter()
            .find(|attribute| attribute.name.namespace.is_none() && attribute.name.local == name)
            .map(|attribute| attribute.value.as_str())
            .ok_or("Missing pinned Ecore package attribute")
    };
    let mut builder = store.into_builder().map_err(|error| error.to_string())?;
    let class = |name| {
        let key = metamodel.schema().class_key(
            intersect_model::definitions::compiler::standard_datatype_source_id(),
            ECORE,
            name,
        )?;
        metamodel
            .class(key)
            .ok_or_else(|| format!("Missing {name}"))
    };
    let package_type = class("EPackage")?;
    let factory_type = class("EFactory")?;
    let classifier_type = class("EClass")?;
    let feature = |class, name| metamodel.feature(class, name).unwrap();
    let package_name = feature(package_type, "name");
    let package_uri = feature(package_type, "nsURI");
    let package_prefix = feature(package_type, "nsPrefix");
    let package_factory = feature(package_type, "eFactoryInstance");
    let package_classes = feature(package_type, "eClassifiers");
    let class_name = feature(classifier_type, "name");
    let mut add_package = |name: &str, namespace: &str, prefix: &str| -> Result<ObjId, String> {
        let package = builder
            .create(namespace, package_type, namespace)
            .map_err(|error| error.to_string())?;
        let factory = builder
            .create(&format!("{namespace}#factory"), factory_type, namespace)
            .map_err(|error| error.to_string())?;
        builder
            .set_str(package, package_name, name)
            .map_err(|e| e.to_string())?;
        builder
            .set_str(package, package_uri, namespace)
            .map_err(|e| e.to_string())?;
        builder
            .set_str(package, package_prefix, prefix)
            .map_err(|e| e.to_string())?;
        builder
            .add_ref(package, package_factory, factory)
            .map_err(|e| e.to_string())?;
        Ok(package)
    };
    let generated_package = add_package(
        &generated.name,
        &generated.namespace,
        generated.alias.as_deref().unwrap_or(&generated.name),
    )?;
    let imported_package = add_package(
        imported_attribute("name")?,
        imported_attribute("nsURI")?,
        imported_attribute("nsPrefix")?,
    )?;
    let mut local_classifiers = std::collections::BTreeMap::new();
    for classifier in &generated.classifiers {
        assert_eq!(classifier.kind, ClassifierKind::Class);
        let name = &classifier.id.name;
        let object = builder
            .create(
                &format!("{}#//{name}", generated.namespace),
                classifier_type,
                &generated.namespace,
            )
            .map_err(|error| error.to_string())?;
        builder
            .set_str(object, class_name, name)
            .map_err(|error| error.to_string())?;
        builder
            .add_ref(generated_package, package_classes, object)
            .map_err(|error| error.to_string())?;
        local_classifiers.insert(name.as_str(), object);
    }
    let scope = |view: &LinkView<'_>, owner, feature: FeatureId, spelling: &str| {
        let owner_class = view.class(owner).and_then(|id| {
            metamodel
                .schema()
                .declarations
                .get(metamodel.class_key(id))
                .map(|d| d.name.as_str())
        });
        Ok(match (owner_class, metamodel.feature_name(feature)) {
            (Some("GeneratedMetamodel"), "ePackage") if spelling == generated.namespace => {
                Some(generated_package)
            }
            (Some("ReferencedMetamodel"), "ePackage") if spelling == ECORE => {
                Some(imported_package)
            }
            (Some("TypeRef"), "classifier") => local_classifiers.get(spelling).copied(),
            _ => None,
        })
    };
    let model = builder
        .link(&scope)
        .and_then(|linked| linked.validate())
        .map_err(|error| format!("{error:?}"))?;
    let target = |owner_class: &str, field: &str| {
        let owner = model
            .objects()
            .find(|object| metamodel.schema().declarations[object.class_key()].name == owner_class)
            .unwrap();
        owner.refs(owner.feature(field).unwrap()).next().unwrap()
    };
    let generated = target("GeneratedMetamodel", "ePackage");
    let standard = target("ReferencedMetamodel", "ePackage");
    let classifier = target("TypeRef", "classifier");
    let generated_uri = generated.str(package_uri).unwrap();
    let imported_uri = standard.str(package_uri).unwrap();
    let name = classifier.str(class_name).unwrap();
    assert!(
        generated
            .refs(package_classes)
            .any(|object| object.id() == classifier.id())
    );
    Ok(format!("links\t{generated_uri}\t{imported_uri}\t{name}"))
}

/// A generated parser can use pinned Ecore scalars without materializing its library classes.
fn generated_model_probe() -> Result<(), String> {
    let standard = standard_datatype_source();
    let mut grammar = DefinitionSource::new(
        "memory:/sample/Small.xtext",
        SourceKind::Xtext,
        r#"
grammar sample.Small
generate small "urn:small"
import "http://www.eclipse.org/emf/2002/Ecore" as ecore
Root: tag=LETTER;
terminal LETTER returns ecore::EString: 'a'..'z';
"#,
    );
    grammar.dependencies.push(standard.id.clone());
    let request = InferenceRequest {
        version: 1,
        grammar: grammar.id.clone(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![grammar, standard],
            namespaces: vec![],
        },
    };
    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            None,
            None,
        )
        .map_err(|diagnostics| format!("{diagnostics:?}"))?;
    let schema = &language.package().schema;
    let root = schema.language_class_key("Root")?;
    assert_eq!(schema.classes.len(), 1);
    assert_eq!(schema.classes[root].features["tag"].target, "EString");

    let evaluated = intersect_text::evaluate_with_limits(
        language.package(),
        &[Source {
            uri: "memory:/sample/input".into(),
            text: "c".into(),
        }],
        EvaluationLimits::workbench(),
    );
    assert!(
        evaluated.diagnostics.is_empty(),
        "{:?}",
        evaluated.diagnostics
    );
    let [object] = evaluated.model.elements.as_slice() else {
        return Err("Expected the generated root object".into());
    };
    assert_eq!(object.class, root);
    assert_eq!(object.values["tag"], "c");
    Ok(())
}
