use intersect_model::{
    core::{
        query::{DerivedValues, QueryBudget},
        storage::ModelRead,
    },
    definitions::schema::Schema,
};
use serde_json::Value;

const XTYPE: &str = "http://www.eclipse.org/xtext/xbase/Xtype";
const JVM: &str = "http://www.eclipse.org/xtext/common/JavaVMTypes";
const LIBRARY: &str = "org.eclipse.xtext.xbase.lib";

// The language host owns JVM resolution and supplies declarations from the
// selected standard library. None represents an unresolved reference.
pub trait TypeEnvironment {
    fn resolve_reference(
        &self,
        store: &dyn ModelRead,
        reference: &str,
        work: &mut QueryBudget,
    ) -> Result<Option<String>, String>;

    fn library_type(
        &self,
        store: &dyn ModelRead,
        binary_name: &str,
        work: &mut QueryBudget,
    ) -> Result<Option<String>, String>;
}

pub struct FunctionTypes<'a> {
    schema: &'a Schema,
    function: &'a str,
    jvm_type: &'a str,
    void_type: &'a str,
    environment: &'a dyn TypeEnvironment,
}

impl<'a> FunctionTypes<'a> {
    pub fn new(schema: &'a Schema, environment: &'a dyn TypeEnvironment) -> Result<Self, String> {
        let class_key = |namespace: &str, name: &str| {
            let mut candidates = schema.declarations.iter().filter(|(key, declaration)| {
                declaration.name == name
                    && declaration.namespace == namespace
                    && schema.classes.contains_key(*key)
            });
            let (key, _) = candidates.next().ok_or_else(|| format!("Missing {name}"))?;
            if candidates.next().is_some() {
                return Err(format!("Ambiguous {name}"));
            }
            Ok(key.as_str())
        };
        let function = class_key(XTYPE, "XFunctionTypeRef")?;
        let jvm_type = class_key(JVM, "JvmType")?;
        let void_type = class_key(JVM, "JvmVoid")?;
        let reference = class_key(JVM, "JvmTypeReference")?;
        let field = schema.effective_feature(function, "type")?.feature;
        if !field.derived
            || !field.reference
            || field.target != jvm_type
            || field.lower != 0
            || field.upper != 1
        {
            return Err("XFunctionTypeRef.type must be an optional derived JVM type".into());
        }
        for (name, upper) in [("paramTypes", -1), ("returnType", 1)] {
            let field = schema.effective_feature(function, name)?.feature;
            if !field.reference
                || !field.containment
                || field.target != reference
                || field.lower != 0
                || field.upper != upper
            {
                return Err(format!("Unexpected XFunctionTypeRef.{name} declaration"));
            }
        }
        Ok(Self {
            schema,
            function,
            jvm_type,
            void_type,
            environment,
        })
    }

    fn type_class(
        &self,
        store: &dyn ModelRead,
        id: &str,
        work: &mut QueryBudget,
    ) -> Result<String, String> {
        work.charge()?;
        let class = store
            .class(id)?
            .ok_or("Resolved JVM type is absent from the model")?;
        if !self.schema.conforms(&class, self.jvm_type) {
            return Err("Resolved declaration is not a JVM type".into());
        }
        Ok(class)
    }
}

impl DerivedValues for FunctionTypes<'_> {
    fn schema_revision(&self) -> Option<&str> {
        Some(&self.schema.revision)
    }

    fn supports(&self, class: &str, feature: &str) -> bool {
        feature == "type" && self.schema.conforms(class, self.function)
    }

    fn read(
        &self,
        store: &dyn ModelRead,
        owner: &str,
        feature: &str,
        work: &mut QueryBudget,
    ) -> Result<Value, String> {
        work.charge()?;
        let class = store
            .class(owner)?
            .ok_or("Missing function type reference")?;
        if !self.supports(&class, feature) {
            return Err("Expected XFunctionTypeRef.type".into());
        }
        work.charge()?;
        let arity = store.value_len(owner, "paramTypes")?.unwrap_or(0).min(6);
        work.charge()?;
        let procedure = match store.value(owner, "returnType")? {
            None | Some(Value::Null) => true,
            Some(Value::String(reference)) => {
                if let Some(target) = self
                    .environment
                    .resolve_reference(store, &reference, work)?
                {
                    self.schema
                        .conforms(&self.type_class(store, &target, work)?, self.void_type)
                } else {
                    false
                }
            }
            Some(_) => return Err("Expected an optional return type reference".into()),
        };
        let family = if procedure { "Procedure" } else { "Function" };
        let binary_name = format!("{LIBRARY}.{family}s${family}{arity}");
        let Some(target) = self.environment.library_type(store, &binary_name, work)? else {
            return Ok(Value::Null);
        };
        self.type_class(store, &target, work)?;
        Ok(Value::String(target))
    }
}
