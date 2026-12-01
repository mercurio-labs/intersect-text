//! Candidate-driven implicit Xbase call projection on the checked model.
use intersect_model::{
    core::{
        frozen::FrozenStore,
        model::Element,
        query::{DerivedValues, QueryBudget},
        storage::{ContainmentNavigation, ModelRead, ModelStore, PendingContainmentIndex, atomic},
    },
    definitions::{
        conversion::InvocationContext,
        generic_types::{RuntimeType, Type},
        resources::DeclarationId,
        schema::Schema,
    },
};
use serde_json::{Value, json};

const FIRST: &str = "implicitFirstArgument";
const RECEIVER: &str = "implicitReceiver";
const OWNER: &str = "call";
const RESOURCE: &str = "memory:/xbase-lifecycle";

struct ImplicitCall<'a> {
    schema: &'a Schema,
    base: &'a str,
    feature_call: &'a str,
    child: Option<(&'static str, String)>,
    generation: usize,
}

impl ImplicitCall<'_> {
    fn relink(
        &mut self,
        store: &mut FrozenStore,
        spelling: &str,
        selected: Option<(&str, Option<&'static str>)>,
    ) -> Result<(), String> {
        let generation = self
            .generation
            .checked_add(1)
            .ok_or("Link generation overflow")?;
        let child = selected
            .and_then(|(_, slot)| slot)
            .map(|slot| (slot, format!("{OWNER}/implicit/{slot}/{generation}")));
        atomic(store, |store| {
            if let Some((_, old)) = &self.child {
                store.remove(old)?;
            }
            if let Some((target, _)) = selected {
                store.resolve_reference(OWNER, "feature", None, target)?;
            } else {
                store.set_unresolved_reference(OWNER, "feature", spelling, false)?;
            }
            if let Some((_, id)) = &child {
                let mut object = Element::new(self.schema, id, self.feature_call, RESOURCE, 0, 0)?;
                object.implicit = true;
                store.put(object)?;
                store.resolve_reference(id, "feature", None, "parameter")?;
            }
            Ok(())
        })?;
        self.generation = generation;
        self.child = child;
        Ok(())
    }
}

impl DerivedValues for ImplicitCall<'_> {
    fn schema_revision(&self) -> Option<&str> {
        Some(&self.schema.revision)
    }

    fn supports(&self, class: &str, name: &str) -> bool {
        matches!(name, FIRST | RECEIVER) && self.schema.conforms(class, self.base)
    }

    fn read(
        &self,
        _: &dyn ModelRead,
        id: &str,
        name: &str,
        budget: &mut QueryBudget,
    ) -> Result<Value, String> {
        budget.charge()?;
        Ok(self.child.as_ref().map_or(Value::Null, |(slot, child)| {
            if id == OWNER && name == *slot {
                json!(child)
            } else {
                Value::Null
            }
        }))
    }
}

pub fn check(schema: &Schema) -> Result<usize, String> {
    let class = |namespace, name| {
        let mut candidates = schema.declarations.iter().filter(|(key, decl)| {
            schema.classes.contains_key(*key) && decl.namespace == namespace && decl.name == name
        });
        let key = candidates
            .next()
            .ok_or_else(|| format!("Missing {name}"))?
            .0;
        if candidates.next().is_some() {
            return Err(format!("Ambiguous {name}"));
        }
        Ok(key.as_str())
    };
    let xbase = "http://www.eclipse.org/xtext/xbase/Xbase";
    let jvm = "http://www.eclipse.org/xtext/common/JavaVMTypes";
    let base = class(xbase, "XAbstractFeatureCall")?;
    let feature_call = class(xbase, "XFeatureCall")?;
    let expression = class(xbase, "XExpression")?;
    let expression_decl = &schema.declarations[expression];
    let expression_type = RuntimeType::new(Type::Classifier {
        declaration: DeclarationId {
            source: expression_decl.source.clone(),
            path: expression_decl.path.clone(),
        },
        arguments: vec![],
        raw: false,
    })?;
    for name in [FIRST, RECEIVER] {
        let member = schema.effective_feature(base, name)?;
        let field = member.feature;
        assert_eq!(member.owner, base);
        assert_eq!(field.target, expression);
        assert!(field.derived && field.transient && field.containment && field.reference);
        assert_eq!((field.lower, field.upper), (0, 1));
    }
    let cases: Value = serde_json::from_str(include_str!("XbaseImplicitCall.observations.json"))
        .map_err(|error| error.to_string())?;
    let cases = cases["cases"]
        .as_array()
        .ok_or("Expected implicit call cases")?;
    for case in cases {
        let spelling = case["feature"]
            .as_str()
            .ok_or("Expected authored call spelling")?;
        let kind = case["kind"]
            .as_str()
            .ok_or("Expected authored call class")?;
        // These selections enter from the language linker. The resolver itself
        // is outside this projection. A member call already has an authored receiver.
        let slot = match (kind, spelling) {
            ("XFeatureCall", "length" | "split") => Some(RECEIVER),
            ("XFeatureCall", "isNullOrEmpty" | "operator_plus") => Some(FIRST),
            _ => None,
        };
        let selected = (spelling != "doesNotExist").then_some(("target", slot));
        let mut model = FrozenStore::for_schema(schema).map_err(|error| error.to_string())?;
        atomic(&mut model, |model| {
            model.create_element(schema, OWNER, class(xbase, kind)?, RESOURCE, 0, 0)?;
            if selected.is_some() {
                model.create_element(
                    schema,
                    "target",
                    class(jvm, "JvmOperation")?,
                    RESOURCE,
                    0,
                    0,
                )?;
            }
            if slot.is_some() {
                model.create_element(
                    schema,
                    "parameter",
                    class(jvm, "JvmFormalParameter")?,
                    RESOURCE,
                    0,
                    0,
                )?;
                model.set_value("parameter", "name", Some(json!("it")))?;
            }
            Ok(())
        })?;
        let mut provider = ImplicitCall {
            schema,
            base,
            feature_call,
            child: None,
            generation: 0,
        };
        let project = |store: &FrozenStore,
                       provider: &ImplicitCall<'_>,
                       slots: [&str; 2]|
         -> Result<(), String> {
            let mut budget = QueryBudget::new(200_000);
            let index = PendingContainmentIndex::prepare_with_derived(
                store,
                schema,
                provider,
                &mut budget,
            )?;
            for name in slots {
                let value = provider.read(store, OWNER, name, &mut budget)?;
                let projected = if let Some(id) = value.as_str() {
                    assert_eq!(
                        index
                            .page(
                                id,
                                ContainmentNavigation::Container,
                                &expression_type,
                                0,
                                &InvocationContext::default()
                            )?
                            .as_deref(),
                        Some(OWNER)
                    );
                    let child = store.get(id)?.ok_or("Missing implicit call")?;
                    assert!(child.implicit);
                    let target = store
                        .value(id, "feature")?
                        .ok_or("Missing closure parameter target")?;
                    let parameter = target
                        .as_str()
                        .ok_or("Expected closure parameter identity")?;
                    assert_eq!(
                        store.class(parameter)?.as_deref(),
                        Some(class(jvm, "JvmFormalParameter")?)
                    );
                    let label = store
                        .value(parameter, "name")?
                        .ok_or("Missing parameter name")?;
                    json!(format!(
                        "{}:{}",
                        schema.declarations[&child.class].name,
                        label.as_str().ok_or("Invalid parameter name")?
                    ))
                } else {
                    Value::Null
                };
                assert_eq!(projected, case[name], "{case}");
            }
            Ok(())
        };
        for slots in [[FIRST, RECEIVER], [RECEIVER, FIRST]] {
            let old = provider.child.as_ref().map(|(_, id)| id.clone());
            provider.relink(&mut model, spelling, None)?;
            assert_eq!(
                model.value(OWNER, "feature")?,
                Some(json!(format!("?{spelling}")))
            );
            if let Some(old) = &old {
                assert!(model.get(old)?.is_none());
            }
            for name in slots {
                assert!(
                    provider
                        .read(&model, OWNER, name, &mut QueryBudget::new(1))?
                        .is_null()
                );
            }
            provider.relink(&mut model, spelling, selected)?;
            if let Some(old) = old {
                assert_ne!(provider.child.as_ref().map(|(_, id)| id), Some(&old));
            }
            project(&model, &provider, slots)?;
        }
    }
    Ok(cases.len())
}
