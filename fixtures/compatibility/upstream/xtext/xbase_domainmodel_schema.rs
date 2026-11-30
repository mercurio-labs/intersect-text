use intersect_model::{
    conversion::build_catalog_policies,
    definitions::{
        bundle::{DefinitionBundle, DefinitionSource, NamespaceBinding, SourceKind},
        compiler::{standard_datatype, standard_datatype_source},
        conversion::{ConversionContract, ProviderId},
        declarations::DeclarationCollection,
        ecore::ParseLimits,
        model_definition::{
            CompiledStructure, ModelPreparationMode, PhysicalInputCapture, StructureSelection,
        },
    },
    migration::migrate_ecore_bundle_with_limits,
    rcore_getters::ExternalGetter,
};
use intersect_text::{
    grammar::Profile,
    inference::{InferenceRequest, infer_metamodels_with_profile},
};
mod xbase_domainmodel_construction;
mod xbase_feature_call_flags_checks;
mod xbase_implicit_calls;
mod xbase_library;

const XBASE: &str = "http://www.eclipse.org/xtext/xbase/Xbase";
const XTYPE: &str = "http://www.eclipse.org/xtext/xbase/Xtype";
const JVM: &str = "http://www.eclipse.org/xtext/common/JavaVMTypes";
const ECORE: &str = "http://www.eclipse.org/emf/2002/Ecore";

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    check();
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[unsafe(no_mangle)]
pub extern "C" fn check() -> u32 {
    let standard = standard_datatype_source();
    let mut jvm = DefinitionSource::new(
        "platform:/resource/org.eclipse.xtext.common.types/model/JavaVMTypes.ecore",
        SourceKind::Ecore,
        include_str!("JavaVMTypes.ecore"),
    );
    jvm.dependencies.push(standard.id.clone());
    let mut xbase = DefinitionSource::new(
        "platform:/resource/org.eclipse.xtext.xbase/model/Xbase.ecore",
        SourceKind::Ecore,
        include_str!("Xbase.ecore"),
    );
    xbase.dependencies = vec![jvm.id.clone(), standard.id.clone()];
    let mut xtype = DefinitionSource::new(
        "platform:/resource/org.eclipse.xtext.xbase/model/Xtype.ecore",
        SourceKind::Ecore,
        include_str!("Xtype.ecore"),
    );
    xtype.dependencies = vec![jvm.id.clone(), standard.id.clone()];
    let mut xtype_grammar = DefinitionSource::new(
        "memory:/Xtype.xtext",
        SourceKind::Xtext,
        include_str!("Xtype.xtext"),
    );
    xtype_grammar.dependencies = vec![jvm.id.clone(), xtype.id.clone(), standard.id.clone()];
    let mut xbase_grammar = DefinitionSource::new(
        "memory:/Xbase.xtext",
        SourceKind::Xtext,
        include_str!("Xbase.xtext"),
    );
    xbase_grammar.dependencies = vec![
        xtype_grammar.id.clone(),
        xbase.id.clone(),
        jvm.id.clone(),
        standard.id.clone(),
    ];
    let mut domain = DefinitionSource::new(
        "memory:/Domainmodel.xtext",
        SourceKind::Xtext,
        include_str!("Domainmodel.xtext"),
    );
    domain.dependencies = vec![xbase_grammar.id.clone()];
    let namespaces = [
        (JVM, &jvm),
        (XBASE, &xbase),
        (XTYPE, &xtype),
        (ECORE, &standard),
    ]
    .into_iter()
    .map(|(namespace, source)| NamespaceBinding {
        namespace: namespace.into(),
        source: source.id.clone(),
    })
    .collect();
    let targets = [
        (jvm.id.clone(), "memory:/JavaVMTypes.rcore".into()),
        (xtype.id.clone(), "memory:/Xtype.rcore".into()),
        (xbase.id.clone(), "memory:/Xbase.rcore".into()),
    ]
    .into();
    let report = migrate_ecore_bundle_with_limits(
        DefinitionBundle {
            version: 1,
            namespaces,
            sources: vec![
                jvm,
                xtype,
                xbase,
                standard,
                xtype_grammar,
                xbase_grammar,
                domain.clone(),
            ],
        },
        &targets,
        ParseLimits::default(),
    )
    .expect("migrate unchanged packages");
    let bundle = report.converted.expect("converted bundle");
    let datatype = standard_datatype("EJavaObject").unwrap();
    let conversions = build_catalog_policies(
        &bundle,
        &[ConversionContract {
            declarations: vec![],
            members: vec![],
            datatype: datatype.declaration().clone(),
            provider: ProviderId {
                name: "ecore.java-object-scalar".into(),
                version: "1".into(),
            },
            serializable: datatype.serializable(),
        }],
        &[],
        &[],
    )
    .expect("EJavaObject conversion selection");
    let mut request = InferenceRequest {
        version: 1,
        grammar: domain.id,
        bundle,
    };
    let definitions = infer_metamodels_with_profile(
        &request.bundle,
        &request.grammar,
        Default::default(),
        Profile::NativeV82,
        Some(&conversions),
    )
    .expect("unchanged Domainmodel structural inference");
    let matched = xbase_feature_call_flags_checks::check(&definitions.schema);
    println!("{matched} feature-call projections matched unchanged Xbase schema");
    let mut flags = DefinitionSource::new(
        "memory:/XbaseFeatureCallFlags.rcore",
        SourceKind::RcoreBehavior,
        include_str!("XbaseFeatureCallFlags.rcore"),
    );
    flags.dependencies.push(
        request
            .bundle
            .sources
            .iter()
            .find(|source| source.id.uri == "memory:/Xbase.rcore")
            .expect("migrated Xbase")
            .id
            .clone(),
    );
    let flags_id = flags.id.clone();
    let mut sources = definitions.bundle.clone();
    sources.sources.push(flags);
    let limits = ParseLimits::default();
    let checked = CompiledStructure::prepare(
        StructureSelection {
            bundle: &sources,
            entry: &definitions.entry_source,
            namespace: &definitions.namespace,
            materialized_types: &definitions.materialized_types,
        },
        DeclarationCollection::None,
        PhysicalInputCapture::None,
        Some(&conversions),
        limits,
    )
    .expect("compile original model declarations")
    .check_behavior(&flags_id, Some(&conversions), limits)
    .and_then(|checked| checked.finish(limits, true, ModelPreparationMode::Inspection, &[]))
    .expect("check the external Xbase flag declarations");
    let schema = checked.schema();
    let bound = xbase_feature_call_flags_checks::check_with(
        schema,
        |provider, model, id, class, feature, work| {
            let implementation = match (schema.declarations[class].name.as_str(), feature) {
                ("XFeatureCall", "packageFragment") => "featurePackage",
                ("XFeatureCall", "typeLiteral") => "featureType",
                ("XMemberFeatureCall", "packageFragment") => "memberPackage",
                ("XMemberFeatureCall", "typeLiteral") => "memberType",
                ("XMemberFeatureCall", "staticWithDeclaringType") => "memberStatic",
                ("XAssignment", "staticWithDeclaringType") => "assignmentStatic",
                _ => return Err("Missing checked Xbase flag selector".into()),
            };
            let read =
                |store: &dyn intersect_model::core::storage::ModelRead,
                 object: &str,
                 work: &mut intersect_model::core::query::QueryBudget| {
                    provider.read(store, object, feature, work)
                };
            let bound = ExternalGetter::bind(
                &checked,
                class,
                feature,
                implementation,
                Some(&conversions),
                read,
            )?;
            intersect_model::core::query::DerivedValues::read(&bound, model, id, feature, work)
        },
    );
    assert_eq!(bound, matched);
    println!("{bound} feature-call projections matched through checked external getters");
    let implicit =
        xbase_implicit_calls::check(schema).expect("checked Xbase implicit argument ownership");
    println!("{implicit} implicit call projections matched through derived containment");
    request
        .validate_grammar(Default::default(), &[], Some(&conversions))
        .expect("grammar admission");
    println!("Unchanged Domainmodel admitted");
    match request.compile_with_selected_profile(
        Default::default(),
        Some(Profile::NativeV82),
        &[],
        Some(&conversions),
        None,
    ) {
        Ok(_) => panic!("Executable admission changed. Update the recorded limitation."),
        Err(errors) => {
            assert!(
                errors
                    .iter()
                    .any(|error| error.message.contains("implicitFirstArgument")),
                "{errors:?}"
            );
            println!("Strict Domainmodel: {errors:?}");
        }
    }
    let construction = check_strict_domainmodel(&mut request, &conversions);
    u32::try_from(matched + implicit + construction).expect("bounded fixture count")
}

fn check_strict_domainmodel(
    request: &mut InferenceRequest,
    conversions: &intersect_model::definitions::conversion::ConversionRegistry<'_>,
) -> usize {
    let imports = r#"
rcore 1;
package xtext.domainmodelBehavior version "1";
import model "http://www.eclipse.org/xtext/xbase/Xbase" as xbase;
import model "http://www.eclipse.org/xtext/xbase/Xtype" as xtype;
import model "http://www.eclipse.org/xtext/common/JavaVMTypes" as jvm;
"#;
    let host_readers = r#"
extern fn implicitArgument(call: xbase.XAbstractFeatureCall) -> Option<xbase.XExpression>;
extern fn implicitReceiver(call: xbase.XAbstractFeatureCall) -> Option<xbase.XExpression>;
extern fn implicitParameters(closure: xbase.XClosure) -> jvm.JvmFormalParameter[0,*];
extern fn functionType(reference: xtype.XFunctionTypeRef) -> Option<jvm.JvmType>;
derive xbase.XAbstractFeatureCall.implicitFirstArgument(self) -> Option<xbase.XExpression> =
    implicitArgument(self);
derive xbase.XAbstractFeatureCall.implicitReceiver(self) -> Option<xbase.XExpression> =
    implicitReceiver(self);
derive xbase.XClosure.implicitFormalParameters(self) -> jvm.JvmFormalParameter[0,*] =
    implicitParameters(self);
derive xtype.XFunctionTypeRef.type(self) -> Option<jvm.JvmType> = functionType(self);
"#;
    let body = |source: &'static str, first| &source[source.find(first).expect("behavior entry")..];
    let text = [
        imports,
        body(include_str!("XbaseFeatureCallFlags.rcore"), "extern fn"),
        body(include_str!("XbaseValidFeature.rcore"), "derive"),
        body(include_str!("JvmEnumerationLiterals.rcore"), "derive"),
        host_readers,
    ]
    .concat();
    let mut behavior = DefinitionSource::new(
        "memory:/DomainmodelBehavior.rcore",
        SourceKind::RcoreBehavior,
        text,
    );
    behavior.dependencies = request
        .bundle
        .sources
        .iter()
        .filter(|source| {
            matches!(
                source.id.uri.as_str(),
                "memory:/Xbase.rcore" | "memory:/Xtype.rcore" | "memory:/JavaVMTypes.rcore"
            )
        })
        .map(|source| source.id.clone())
        .collect();
    assert_eq!(behavior.dependencies.len(), 3);
    let behavior_id = behavior.id.clone();
    request
        .bundle
        .sources
        .iter_mut()
        .find(|source| source.id == request.grammar)
        .expect("original Domainmodel grammar")
        .dependencies
        .push(behavior_id.clone());
    request.bundle.sources.push(behavior);
    let language = request
        .compile_with_selected_profile(
            Default::default(),
            Some(Profile::NativeV82),
            &[],
            Some(conversions),
            Some(&behavior_id),
        )
        .expect("strict Domainmodel with explicit provider declarations");
    println!(
        "Strict Domainmodel admitted with {} provider declarations",
        language.package().semantics.derived.len()
    );
    assert_eq!(language.package().semantics.derived.len(), 13);
    let definitions = language.definitions();
    let limits = ParseLimits::default();
    let mut getter_structure = CompiledStructure::prepare(
        StructureSelection {
            bundle: &definitions.bundle,
            entry: &definitions.entry_source,
            namespace: &definitions.namespace,
            materialized_types: &definitions.materialized_types,
        },
        DeclarationCollection::None,
        PhysicalInputCapture::None,
        Some(conversions),
        limits,
    )
    .expect("compile Domainmodel getter structure")
    .into_checked();
    if language.package().schema.reference_top.is_some() {
        getter_structure.enable_eobject_references().unwrap();
    }
    let getters =
        intersect_model::rcore_getters::RcoreGetters::from_checked_structure_with_conversions(
            language.package().model_definition(),
            getter_structure,
            &behavior_id,
            Some(conversions),
            &Default::default(),
            Default::default(),
            limits,
        )
        .expect("install the source-authored Domainmodel getters");
    xbase_domainmodel_construction::check(language.package(), conversions, &getters)
}
