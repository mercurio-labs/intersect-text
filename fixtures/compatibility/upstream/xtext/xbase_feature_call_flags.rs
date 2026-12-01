use intersect_model::{
    core::{
        query::{DerivedValues, QueryBudget},
        storage::ModelRead,
    },
    definitions::schema::Schema,
};
use serde_json::Value;

const XBASE: &str = "http://www.eclipse.org/xtext/xbase/Xbase";

#[derive(Clone)]
pub enum Candidate {
    /// A type literal can supply one target to several syntactic segments.
    TypeLiteral {
        origin: String,
    },
    StaticMember {
        extension: bool,
    },
    QualifiedThisOrSuper,
}

/// The language host supplies decisions for the current link state. An
/// unresolved or ordinary instance candidate has none of the roles above.
pub trait FeatureCandidates {
    fn candidate(
        &self,
        store: &dyn ModelRead,
        owner: &str,
        work: &mut QueryBudget,
    ) -> Result<Option<Candidate>, String>;
}

pub struct FeatureCallFlags<'a> {
    schema: &'a Schema,
    feature_call: &'a str,
    member_call: &'a str,
    assignment: &'a str,
    candidates: &'a dyn FeatureCandidates,
}

impl<'a> FeatureCallFlags<'a> {
    pub fn new(schema: &'a Schema, candidates: &'a dyn FeatureCandidates) -> Result<Self, String> {
        let class_key = |name: &str| {
            let mut matches = schema.declarations.iter().filter(|(key, decl)| {
                decl.name == name && decl.namespace == XBASE && schema.classes.contains_key(*key)
            });
            let (key, _) = matches
                .next()
                .ok_or_else(|| format!("Missing Xbase {name}"))?;
            if matches.next().is_some() {
                return Err(format!("Ambiguous Xbase {name}"));
            }
            Ok(key.as_str())
        };
        let feature_call = class_key("XFeatureCall")?;
        let member_call = class_key("XMemberFeatureCall")?;
        let assignment = class_key("XAssignment")?;
        let expression = class_key("XExpression")?;
        for (class, names) in [
            (feature_call, &["packageFragment", "typeLiteral"][..]),
            (
                member_call,
                &["packageFragment", "typeLiteral", "staticWithDeclaringType"][..],
            ),
            (assignment, &["staticWithDeclaringType"][..]),
        ] {
            for name in names {
                let field = schema.effective_feature(class, name)?;
                if field.owner != class
                    || !field.feature.derived
                    || !field.feature.transient
                    || field.feature.reference
                    || field.feature.target != "EBoolean"
                    || field.feature.lower != 0
                    || field.feature.upper != 1
                {
                    return Err(format!("Unexpected Xbase declaration {class}.{name}"));
                }
            }
        }
        for (class, name) in [
            (member_call, "memberCallTarget"),
            (assignment, "assignable"),
        ] {
            let field = schema.effective_feature(class, name)?.feature;
            if !field.reference
                || !field.containment
                || field.target != expression
                || field.lower != 0
                || field.upper != 1
            {
                return Err(format!("Unexpected Xbase receiver {class}.{name}"));
            }
        }
        Ok(Self {
            schema,
            feature_call,
            member_call,
            assignment,
            candidates,
        })
    }

    fn static_with_declaring_type(
        &self,
        store: &dyn ModelRead,
        owner: &str,
        member_call: bool,
        candidate: Option<Candidate>,
        work: &mut QueryBudget,
    ) -> Result<bool, String> {
        match candidate {
            Some(Candidate::QualifiedThisOrSuper) => return Ok(member_call),
            Some(Candidate::StaticMember { extension: false }) => {}
            _ => return Ok(false),
        }
        let receiver_field = if member_call {
            "memberCallTarget"
        } else {
            "assignable"
        };
        work.charge()?;
        let receiver = match store.value(owner, receiver_field)? {
            None | Some(Value::Null) => return Ok(false),
            Some(Value::String(receiver)) => receiver,
            _ => return Err("Expected an optional Xbase receiver reference".into()),
        };
        work.charge()?;
        Ok(matches!(
            self.candidates.candidate(store, &receiver, work)?,
            Some(Candidate::TypeLiteral { origin }) if origin == receiver
        ))
    }
}

impl DerivedValues for FeatureCallFlags<'_> {
    fn schema_revision(&self) -> Option<&str> {
        Some(&self.schema.revision)
    }

    fn supports(&self, class: &str, feature: &str) -> bool {
        match feature {
            "packageFragment" | "typeLiteral" => {
                self.schema.conforms(class, self.feature_call)
                    || self.schema.conforms(class, self.member_call)
            }
            "staticWithDeclaringType" => {
                self.schema.conforms(class, self.member_call)
                    || self.schema.conforms(class, self.assignment)
            }
            _ => false,
        }
    }

    fn read(
        &self,
        store: &dyn ModelRead,
        owner: &str,
        feature: &str,
        work: &mut QueryBudget,
    ) -> Result<Value, String> {
        work.charge()?;
        let class = store.class(owner)?.ok_or("Missing Xbase feature call")?;
        if !self.supports(&class, feature) {
            return Err(format!("Unsupported Xbase flag {class}.{feature}"));
        }
        work.charge()?;
        let candidate = self.candidates.candidate(store, owner, work)?;
        let value = match feature {
            "packageFragment" => {
                matches!(candidate, Some(Candidate::TypeLiteral { origin }) if origin != owner)
            }
            "typeLiteral" => {
                matches!(candidate, Some(Candidate::TypeLiteral { origin }) if origin == owner)
            }
            _ => self.static_with_declaring_type(
                store,
                owner,
                self.schema.conforms(&class, self.member_call),
                candidate,
                work,
            )?,
        };
        Ok(Value::Bool(value))
    }
}
