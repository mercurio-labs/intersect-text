use intersect_model::{
    api::{BasicModel, ModelEdit},
    core::{
        query::{DerivedValues, QueryBudget},
        storage::ModelRead,
    },
    definitions::schema::Schema,
};
use serde_json::json;
use std::{cell::RefCell, collections::BTreeMap};

#[path = "xbase_feature_call_flags.rs"]
mod xbase_feature_call_flags;
use xbase_feature_call_flags::{Candidate, FeatureCallFlags, FeatureCandidates};

pub fn check(schema: &Schema) -> usize {
    check_with(schema, |provider, model, id, _class, flag, work| {
        provider.read(model, id, flag, work)
    })
}

pub fn check_with(
    schema: &Schema,
    read: impl Fn(
        &dyn DerivedValues,
        &dyn ModelRead,
        &str,
        &str,
        &str,
        &mut QueryBudget,
    ) -> Result<serde_json::Value, String>,
) -> usize {
    let namespace = "http://www.eclipse.org/xtext/xbase/Xbase";
    #[derive(Default)]
    struct LinkState(RefCell<BTreeMap<String, Candidate>>);
    impl FeatureCandidates for LinkState {
        fn candidate(
            &self,
            _store: &dyn ModelRead,
            owner: &str,
            work: &mut QueryBudget,
        ) -> Result<Option<Candidate>, String> {
            work.charge()?;
            Ok(self.0.borrow().get(owner).cloned())
        }
    }

    let class = |name| {
        schema
            .declarations
            .iter()
            .find(|(_, decl)| decl.namespace == namespace && decl.name == name)
            .unwrap()
            .0
    };
    let state = LinkState::default();
    let provider = FeatureCallFlags::new(schema, &state).unwrap();
    assert_eq!(provider.schema_revision(), Some(schema.revision.as_str()));
    let observations: serde_json::Value =
        serde_json::from_str(include_str!("XbaseFeatureCallFlags.observations.json")).unwrap();
    let cases = observations["cases"].as_array().unwrap();
    // Model IDs are the authored name segments, with linked type origins supplied
    // independently of the observed flags.
    type Selection<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [&'a str]);
    let selections: &[Selection<'_>] = &[
        ("doesNotExist", &[], &[]),
        (
            "java.lang.String",
            &[("java", "String"), ("lang", "String"), ("String", "String")],
            &[],
        ),
        (
            "java.lang.String.valueOf(42)",
            &[("java", "String"), ("lang", "String"), ("String", "String")],
            &["valueOf"],
        ),
        ("String.valueOf(42)", &[("String", "String")], &["valueOf"]),
        (
            "java.lang.System.out.println(\"hi\")",
            &[("java", "System"), ("lang", "System"), ("System", "System")],
            &["out"],
        ),
        ("\"abc\".length", &[], &[]),
        (
            "Integer::MAX_VALUE",
            &[("Integer", "Integer")],
            &["MAX_VALUE"],
        ),
        ("{ var x = 1; x = 2 }", &[], &[]),
        ("java.doesNotExist.Foo", &[], &[]),
        (
            "java.util.Map.Entry",
            &[
                ("java", "Map"),
                ("util", "Map"),
                ("Map", "Map"),
                ("Entry", "Entry"),
            ],
            &[],
        ),
        ("System::out = null", &[("System", "System")], &["out"]),
    ];
    assert_eq!(cases.len(), selections.len());
    for (case, &(text, types, static_members)) in cases.iter().zip(selections) {
        assert_eq!(case["text"], text);
        let mut model = BasicModel::new(schema.clone()).unwrap();
        let nodes = case["initial"].as_array().unwrap();
        for row in nodes {
            let id = row["name"].as_str().unwrap();
            model
                .create(
                    id,
                    class(row["kind"].as_str().unwrap()),
                    "memory:/flags.model",
                )
                .unwrap();
        }
        for pair in nodes.windows(2) {
            let field = match pair[0]["kind"].as_str().unwrap() {
                "XMemberFeatureCall" => "memberCallTarget",
                "XAssignment" => "assignable",
                other => panic!("Unexpected receiver on {other}"),
            };
            model
                .set(
                    pair[0]["name"].as_str().unwrap(),
                    field,
                    pair[1]["name"].clone(),
                )
                .unwrap();
        }
        if text == "\"abc\".length" {
            model
                .create("literal", class("XStringLiteral"), "memory:/flags.model")
                .unwrap();
            model
                .set("length", "memberCallTarget", json!("literal"))
                .unwrap();
        }
        let check = |phase: &str| {
            for row in case[phase].as_array().unwrap() {
                let id = row["name"].as_str().unwrap();
                for flag in ["packageFragment", "typeLiteral", "staticWithDeclaringType"] {
                    if row[flag].is_null() {
                        assert!(!provider.supports(class(row["kind"].as_str().unwrap()), flag));
                    } else {
                        assert_eq!(
                            read(
                                &provider,
                                &model,
                                id,
                                class(row["kind"].as_str().unwrap()),
                                flag,
                                &mut QueryBudget::new(25),
                            )
                            .unwrap(),
                            row[flag],
                            "{text} {phase} {id}.{flag}"
                        );
                    }
                }
            }
        };
        let mut linked = BTreeMap::new();
        linked.extend(types.iter().map(|&(id, origin)| {
            (
                id.to_owned(),
                Candidate::TypeLiteral {
                    origin: origin.to_owned(),
                },
            )
        }));
        linked.extend(
            static_members
                .iter()
                .map(|&id| (id.to_owned(), Candidate::StaticMember { extension: false })),
        );
        check("initial");
        state.0.replace(linked.clone());
        check("linked");
        state.0.replace(BTreeMap::new());
        check("initial");
        state.0.replace(linked);
        check("linked");
        state.0.replace(BTreeMap::new());
    }

    let mut model = BasicModel::new(schema.clone()).unwrap();
    model
        .create("member", class("XMemberFeatureCall"), "memory:/flags.model")
        .unwrap();
    model
        .create("literal", class("XFeatureCall"), "memory:/flags.model")
        .unwrap();
    model
        .set("member", "memberCallTarget", json!("literal"))
        .unwrap();
    state.0.replace(BTreeMap::from([
        ("member".into(), Candidate::StaticMember { extension: true }),
        (
            "literal".into(),
            Candidate::TypeLiteral {
                origin: "literal".into(),
            },
        ),
    ]));
    let static_flag = || {
        provider
            .read(
                &model,
                "member",
                "staticWithDeclaringType",
                &mut QueryBudget::new(20),
            )
            .unwrap()
    };
    assert_eq!(static_flag(), false);
    state
        .0
        .borrow_mut()
        .insert("member".into(), Candidate::QualifiedThisOrSuper);
    assert_eq!(static_flag(), true);
    cases
        .iter()
        .map(|case| case["linked"].as_array().unwrap().len())
        .sum()
}
