use intersect_model::{
    core::{
        query::{DerivedValues, QueryBudget},
        storage::ModelRead,
    },
    definitions::bundle::{DefinitionSource, SourceId, SourceKind},
    definitions::{conversion::ConversionRegistry, schema::Schema},
    rcore_getters::RcoreGetters,
};
use intersect_text::{
    EvaluationLimits, Source,
    document::{AnalysisLimits, DocumentLanguage, DocumentServices},
    draft::StringRuleConversion,
    grammar::Grammar,
    linking::LinkingContext,
    package::{CompilationSourcePolicy, Package},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct XbaseIdentifier(SourceId);

impl StringRuleConversion for XbaseIdentifier {
    fn supports(&self, grammar: &Grammar, rule: &str) -> bool {
        matches!(rule, "ValidID" | "QualifiedNameInStaticImport")
            && grammar
                .declaration_sources
                .get(rule)
                .is_some_and(|span| span.source == self.0)
    }

    fn convert(
        &self,
        grammar: &Grammar,
        rule: &str,
        spelling: &str,
        budget: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        if !self.supports(grammar, rule) {
            return Ok(None);
        }
        budget.charge_many(spelling.len().div_ceil(256).max(1))?;
        let converted = if rule == "QualifiedNameInStaticImport" {
            spelling.strip_suffix('.')
        } else {
            spelling.strip_prefix('^')
        };
        Ok(converted.map(str::to_owned))
    }
}

// The construction corpus supplies an empty expected-type environment.
// Implicit parameters are empty until the language host selects a type.
struct ConstructionProviders<'a> {
    package: &'a Package,
    getters: &'a RcoreGetters<'a>,
    library: &'a super::xbase_library::Library<'a>,
}

impl DerivedValues for ConstructionProviders<'_> {
    fn schema_revision(&self) -> Option<&str> {
        Some(&self.package.schema.revision)
    }

    fn supports(&self, class: &str, feature: &str) -> bool {
        intersect_model::query::PackageDerived(self.package).supports(class, feature)
    }

    fn read(
        &self,
        store: &dyn ModelRead,
        id: &str,
        feature: &str,
        budget: &mut QueryBudget,
    ) -> Result<Value, String> {
        if feature == "implicitFormalParameters" {
            budget.charge()?;
            let class = store.class(id)?.ok_or("Missing closure")?;
            let member = self.package.schema.effective_feature(&class, feature)?;
            let declaration = &self.package.schema.declarations[member.owner];
            if declaration.namespace == "http://www.eclipse.org/xtext/xbase/Xbase"
                && declaration.name == "XClosure"
            {
                return Ok(json!([]));
            }
        }
        if feature == "validFeature" {
            return self.getters.read_model(store, id, feature, budget);
        }
        if matches!(
            feature,
            "implicitFirstArgument" | "implicitReceiver" | "packageFragment" | "typeLiteral"
        ) {
            budget.charge()?;
            if let Some(target) = store.value(id, "feature")?.as_ref().and_then(Value::as_str) {
                budget.charge()?;
                let local_parameter = store
                    .class(target)?
                    .as_ref()
                    .and_then(|class| self.package.schema.declarations.get(class))
                    .is_some_and(|decl| {
                        decl.name == "JvmFormalParameter"
                            && decl.namespace == "http://www.eclipse.org/xtext/common/JavaVMTypes"
                    });
                if self.library.owns(target) || local_parameter {
                    // Static calls, explicit operands, and lexical parameters
                    // do not introduce an implicit receiver or argument.
                    return Ok(match feature {
                        "packageFragment" | "typeLiteral" => json!(false),
                        _ => Value::Null,
                    });
                }
            }
        }
        intersect_model::query::PackageDerived(self.package).read(store, id, feature, budget)
    }
}

type Objects<'a> = BTreeMap<&'a str, (&'a str, &'a BTreeMap<String, Value>)>;

fn project(id: &str, schema: &Schema, objects: &Objects<'_>) -> Value {
    let (class, values) = objects[id];
    let declaration = &schema.declarations[class];
    let fields = schema.effective_features(class).unwrap();
    let values = fields
        .into_iter()
        .map(|effective| effective.feature)
        .filter(|field| {
            !field.derived && !field.transient && (!field.reference || field.containment)
        })
        .map(|field| {
            let value = &values[&field.name];
            let projected = if field.name == "wildcard"
                && declaration.namespace == "http://www.eclipse.org/xtext/xbase/Xtype"
                && declaration.name == "XImportDeclaration"
                && values["static"] == false
            {
                // XImportDeclarationImplCustom overrides the getter for this stored
                // feature. Check the grammar's stored default and replay the host read.
                assert_eq!(*value, false);
                json!(
                    values["importedNamespace"]
                        .as_str()
                        .is_some_and(|name| name.ends_with('*'))
                )
            } else if !field.reference || value.is_null() {
                value.clone()
            } else if let Some(children) = value.as_array() {
                Value::Array(
                    children
                        .iter()
                        .map(|child| project(child.as_str().unwrap(), schema, objects))
                        .collect(),
                )
            } else {
                project(value.as_str().unwrap(), schema, objects)
            };
            (field.name.clone(), projected)
        })
        .collect::<serde_json::Map<_, _>>();
    json!({"class": format!("{}#//{}", declaration.namespace, declaration.name), "values": values})
}

pub fn check(
    package: &Package,
    conversions: &ConversionRegistry<'_>,
    getters: &RcoreGetters<'_>,
) -> usize {
    let mut cases: Vec<Value> =
        serde_json::from_str(include_str!("Domainmodel.observations.json")).unwrap();
    let control_flow: Vec<Value> =
        serde_json::from_str(include_str!("Domainmodel.control-flow.json")).unwrap();
    cases.extend(control_flow);
    let links: Vec<Value> =
        serde_json::from_str(include_str!("DomainmodelLibraryLinks.observations.json")).unwrap();
    let type_links: Vec<Value> =
        serde_json::from_str(include_str!("Domainmodel.type-links.json")).unwrap();
    let language = DocumentLanguage::prepare_with_context(
        package,
        &[],
        Some(conversions),
        CompilationSourcePolicy::default(),
        AnalysisLimits::workbench(),
    )
    .expect("strict Domainmodel document preparation");
    let library = super::xbase_library::Library::new(language.package());
    let providers = ConstructionProviders {
        package: language.package(),
        getters,
        library: &library,
    };
    let identifiers = XbaseIdentifier(
        DefinitionSource::new(
            "memory:/Xtype.xtext",
            SourceKind::Xtext,
            include_str!("Xtype.xtext"),
        )
        .id,
    );
    let direct_source = Source {
        uri: "memory:/direct-arguments.dmodel".into(),
        text: r#"entity Example { op value() { newArrayList("a" + 1, 2 + "b") } }"#.into(),
    };
    let direct = intersect_text::evaluate_with_context(
        language.package(),
        &[direct_source],
        EvaluationLimits::workbench(),
        Some(conversions),
        None,
        &providers,
    );
    let missing_links: Vec<_> = direct
        .diagnostics
        .iter()
        .map(|issue| {
            assert!(
                issue.message.starts_with("Unresolved reference"),
                "{issue:?}"
            );
            (issue.start, issue.end)
        })
        .collect();
    assert_eq!(missing_links, [(30, 42), (47, 48), (54, 55)]);
    let mut published = 0usize;
    for case in &cases {
        let text = case["text"].as_str().unwrap();
        let input = Source {
            uri: "memory:/example.dmodel".into(),
            text: text.into(),
        };
        let mut services = DocumentServices {
            conversions: Some(conversions),
            derived: Some(&providers),
            ..Default::default()
        };
        let analysis = language
            .analyze_sources_with_string_rules(
                &[input],
                EvaluationLimits::workbench(),
                &mut services,
                &identifiers,
            )
            .unwrap_or_else(|error| panic!("{}: {error}", case["text"]));
        let snapshot = &analysis.snapshots[0];
        let syntax: Vec<_> = snapshot
            .syntax_diagnostics()
            .map(|result| {
                let issue = result.unwrap().issue;
                json!({"start": issue.range.start, "end": issue.range.end})
            })
            .collect();
        let mut external_link = links.iter().any(|row| row["text"] == text);
        if let Some(expected) = case["references"].as_array() {
            let stage = snapshot.parse_stage();
            let mut references = stage.references.iter().collect::<Vec<_>>();
            references.sort_by_key(|reference| reference.start);
            let offset = |byte| text[..byte].encode_utf16().count();
            let actual: Vec<_> = references
                .iter()
                .map(|reference| {
                    let owner = stage
                        .objects
                        .iter()
                        .find(|node| node.id == reference.owner)
                        .unwrap();
                    json!({"start": offset(reference.start), "end": offset(reference.end),
                       "class": package.schema.declarations[&owner.class].name,
                       "field": reference.field, "spelling": reference.spelling})
                })
                .collect();
            assert_eq!(&actual, expected, "{text}");
            external_link |= !expected.is_empty();
        }
        if external_link {
            assert!(
                analysis
                    .diagnostics
                    .iter()
                    .any(|issue| issue.message.starts_with("Unresolved reference")),
                "{text}: {:?}",
                analysis.diagnostics
            );
        }
        assert_eq!(
            analysis.valid_model.is_some(),
            syntax.is_empty() && !external_link,
            "{text}"
        );
        let (roots, objects): (_, BTreeMap<_, _>) = if let Some(evaluated) = &analysis.valid_model {
            published += 1;
            (
                &evaluated.model.resources["memory:/example.dmodel"].roots,
                evaluated
                    .model
                    .elements
                    .iter()
                    .map(|node| (node.id.as_str(), (node.class.as_str(), &node.values)))
                    .collect(),
            )
        } else {
            let recovered = analysis.recovered.as_ref().expect("recovered syntax graph");
            (
                &recovered.resources["memory:/example.dmodel"].roots,
                recovered
                    .objects
                    .iter()
                    .map(|node| (node.id(), (node.class(), node.values())))
                    .collect(),
            )
        };
        assert!(roots.len() <= 1, "{}", case["text"]);
        let actual = roots
            .first()
            .map_or(Value::Null, |id| project(id, &package.schema, &objects));
        assert_eq!(json!(syntax), case["syntax_ranges"], "{}", case["text"]);
        assert_eq!(actual, case["model"], "{text}");
    }
    assert_eq!(published, 28);
    println!("{published} Domainmodel documents published without an external link target");
    println!("{} Domainmodel graph projections matched", cases.len());
    1 + cases.len()
        + check_links(
            &language,
            conversions,
            &providers,
            &identifiers,
            &cases,
            &links,
            &type_links,
        )
}

fn check_links(
    language: &DocumentLanguage,
    conversions: &ConversionRegistry<'_>,
    providers: &ConstructionProviders<'_>,
    identifiers: &XbaseIdentifier,
    construction: &[Value],
    calls: &[Value],
    types: &[Value],
) -> usize {
    let mut linked_graphs = 0;
    let background = providers.library.background().unwrap();
    let cases = calls
        .iter()
        .map(|case| (case, "feature"))
        .chain(types.iter().map(|case| (case, "type")));
    for (case, field) in cases {
        let text = case["text"].as_str().unwrap();
        let source = Source {
            uri: "memory:/library-example.dmodel".into(),
            text: text.into(),
        };
        let mut work = QueryBudget::new(10_000);
        let mut linking = LinkingContext {
            resolver: providers.library,
            work: &mut work,
        };
        let analysis = language
            .analyze_sources_with_background(
                &[source],
                EvaluationLimits::workbench(),
                &mut DocumentServices {
                    conversions: Some(conversions),
                    derived: Some(providers),
                    linking: Some(&mut linking),
                    ..Default::default()
                },
                background.clone(),
                Some(identifiers),
            )
            .unwrap_or_else(|error| panic!("{text}: {error}"));
        let snapshot = &analysis.snapshots[0];
        assert!(snapshot.syntax_diagnostics().next().is_none(), "{text}");
        let range = |row: &Value| (row["start"].as_u64().unwrap(), row["end"].as_u64().unwrap());
        let mut expected = case["links"].as_array().unwrap().iter().collect::<Vec<_>>();
        expected.sort_by_key(|row| range(row));
        let mut pending = snapshot
            .parse_stage()
            .references
            .iter()
            .filter(|reference| {
                field == "feature" || matches!(reference.field.as_str(), "type" | "importedType")
            })
            .collect::<Vec<_>>();
        pending.sort_by_key(|reference| (reference.start, reference.end));
        assert_eq!(pending.len(), expected.len(), "{text}");
        for (reference, row) in pending.iter().zip(&expected) {
            let expected_field = if row["class"] == "XImportDeclaration" {
                "importedType"
            } else {
                field
            };
            assert_eq!(reference.field, expected_field, "{text}");
            let start = text[..reference.start].encode_utf16().count() as u64;
            let end = text[..reference.end].encode_utf16().count() as u64;
            assert_eq!((start, end), range(row), "{text}");
            let owner = snapshot
                .parse_stage()
                .objects
                .iter()
                .find(|node| node.id == reference.owner)
                .unwrap();
            assert_eq!(
                language.package().schema.declarations[&owner.class].name,
                row["class"]
            );
        }
        if expected.iter().all(|row| row["target"].is_string()) {
            let valid = analysis
                .valid_model
                .as_ref()
                .unwrap_or_else(|| panic!("{text}: {:?}", analysis.diagnostics));
            assert!(analysis.diagnostics.is_empty());
            if let Some(locals) = case["locals"].as_array() {
                let offset = |byte| text[..byte].encode_utf16().count();
                let mut actual = Vec::new();
                for reference in &valid.references {
                    let target = valid
                        .model
                        .elements
                        .iter()
                        .find(|element| element.id == reference.target)
                        .unwrap();
                    if language.package().schema.declarations[&target.class].name
                        == "JvmFormalParameter"
                    {
                        actual.push(
                            json!({"start":offset(reference.start), "end":offset(reference.end),
                            "name":target.values["name"], "target_start":offset(target.start),
                            "target_end":offset(target.end)}),
                        );
                    }
                }
                assert_eq!(&actual, locals, "{text}");
            }
            let mut linked = valid
                .references
                .iter()
                .filter(|link| {
                    field == "feature"
                        || pending.iter().any(|reference| {
                            reference.start == link.start && reference.end == link.end
                        })
                })
                .collect::<Vec<_>>();
            linked.sort_by_key(|reference| (reference.start, reference.end));
            assert_eq!(linked.len(), expected.len(), "{text}");
            for ((pending, link), row) in pending.iter().zip(linked).zip(&expected) {
                assert_eq!(
                    (link.start, link.end),
                    (pending.start, pending.end),
                    "{text}"
                );
                let target = row["target"].as_str().unwrap();
                assert_eq!(link.target, target, "{text}");
                let owner = valid
                    .model
                    .elements
                    .iter()
                    .find(|node| node.id == pending.owner)
                    .unwrap();
                assert_eq!(owner.values[&pending.field], target, "{text}");
            }
            if let Some(construction) = construction.iter().find(|row| row["text"] == text) {
                let roots = &valid.model.resources["memory:/library-example.dmodel"].roots;
                assert_eq!(roots.len(), 1, "{text}");
                let objects = valid
                    .model
                    .elements
                    .iter()
                    .map(|node| (node.id.as_str(), (node.class.as_str(), &node.values)))
                    .collect();
                assert_eq!(
                    project(&roots[0], &language.package().schema, &objects),
                    construction["model"],
                    "{text}"
                );
                linked_graphs += 1;
            }
        } else {
            assert!(analysis.valid_model.is_none());
            let recovered = analysis.recovered.as_ref().expect("recovered link graph");
            for (reference, row) in pending.iter().zip(&expected) {
                let object = recovered
                    .objects
                    .iter()
                    .find(|object| object.id() == reference.owner)
                    .expect("recovered call");
                let target = object
                    .values()
                    .get(&reference.field)
                    .and_then(Value::as_str);
                if let Some(expected) = row["target"].as_str() {
                    assert_eq!(target, Some(expected), "{text}");
                } else {
                    let proxy = target.and_then(|value| value.strip_prefix('?'));
                    assert_eq!(proxy, Some(reference.spelling.as_str()), "{text}");
                    let message = format!("Unresolved reference '{}'", reference.spelling);
                    assert!(
                        analysis
                            .diagnostics
                            .iter()
                            .any(|issue| issue.message.starts_with(&message)),
                        "{text}"
                    );
                }
            }
        }
    }
    assert_eq!(linked_graphs, 53);
    println!(
        "{} Domainmodel library-call cases, {} type-link cases and {linked_graphs} linked graphs matched",
        calls.len(),
        types.len()
    );
    calls.len() + types.len()
}
