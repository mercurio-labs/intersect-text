//! Host-owned Xbase conformance catalog for types, collection literals and operators.
use std::collections::{BTreeMap, BTreeSet};

use intersect_model::{
    core::{
        frozen::{ById, FrozenStore, Model},
        query::QueryBudget,
        storage::{ModelRead, ModelStore, atomic},
    },
    definitions::schema::Schema,
};
use intersect_text::{
    linking::{AuthoredReferences, ReferenceCandidates, ReferenceRequest},
    package::{Package, TextPackageView},
};
use serde_json::json;

pub const URI: &str = "memory:/xbase-library";
const XBASE: &str = "http://www.eclipse.org/xtext/xbase/Xbase";
const XTYPE: &str = "http://www.eclipse.org/xtext/xbase/Xtype";
const JVM: &str = "http://www.eclipse.org/xtext/common/JavaVMTypes";
const TYPES: [(&str, &str); 8] = [
    ("int", "JvmPrimitiveType"),
    ("java.lang.Exception", "JvmGenericType"),
    ("java.lang.String", "JvmGenericType"),
    ("java.util.List", "JvmGenericType"),
    ("java.util.Collections", "JvmGenericType"),
    ("java.awt.List", "JvmGenericType"),
    ("java.sql.Date", "JvmGenericType"),
    ("java.util.Date", "JvmGenericType"),
];

struct Operation {
    name: &'static str,
    signature: &'static str,
    varargs: bool,
}

const EMPTY_LIST: Operation = Operation {
    name: "newArrayList",
    signature: "org.eclipse.xtext.xbase.lib.CollectionLiterals.newArrayList()",
    varargs: false,
};
const VARARGS_LIST: Operation = Operation {
    name: "newArrayList",
    signature: "org.eclipse.xtext.xbase.lib.CollectionLiterals.newArrayList(T[])",
    varargs: true,
};
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Numeric {
    Int,
    Long,
    Float,
    Double,
}

impl Numeric {
    const ALL: [Self; 4] = [Self::Int, Self::Long, Self::Float, Self::Double];

    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Int => ("IntegerExtensions", "int"),
            Self::Long => ("LongExtensions", "long"),
            Self::Float => ("FloatExtensions", "float"),
            Self::Double => ("DoubleExtensions", "double"),
        }
    }

    fn literal(text: &str) -> Option<Self> {
        if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            return match hex.split_once('#') {
                None => Some(Self::Int),
                Some((_, "l" | "L")) => Some(Self::Long),
                _ => None,
            };
        }
        // The grammar has already admitted the literal. Use the explicit
        // suffix and lexical shape, independently of value range validation.
        let bytes = text.as_bytes();
        let suffix = *bytes.last()?;
        if bytes
            .iter()
            .rev()
            .nth(1)
            .is_some_and(|unit| matches!(unit, b'b' | b'B'))
        {
            return None;
        }
        match suffix {
            b'l' | b'L' => Some(Self::Long),
            b'f' | b'F' => Some(Self::Float),
            b'd' | b'D' => Some(Self::Double),
            b'0'..=b'9' | b'_' => {
                if text.contains(['.', 'e', 'E']) {
                    Some(Self::Double)
                } else {
                    Some(Self::Int)
                }
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum ExpressionType {
    Number(Numeric),
    Boolean,
    String,
    Null,
    Object,
}

impl ExpressionType {
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Number(kind) => kind.names(),
            Self::Boolean => ("BooleanExtensions", "boolean"),
            Self::String => ("StringExtensions", "java.lang.String"),
            Self::Null | Self::Object => ("ObjectExtensions", "java.lang.Object"),
        }
    }
}

#[derive(Clone, Copy)]
enum OperatorKind {
    Addition,
    Arithmetic,
    Relational,
    Logical,
    ValueEquality,
    IdentityEquality,
}

#[derive(Clone, Copy)]
struct Operator {
    spelling: &'static str,
    method: &'static str,
    kind: OperatorKind,
}

impl Operator {
    const fn new(spelling: &'static str, method: &'static str, kind: OperatorKind) -> Self {
        Self {
            spelling,
            method,
            kind,
        }
    }

    fn result(self, lhs: ExpressionType, rhs: Option<ExpressionType>) -> Option<ExpressionType> {
        use ExpressionType::{Boolean, Number, String};

        match (self.kind, lhs, rhs) {
            (Addition, String, Some(_)) | (Addition, _, Some(String)) => Some(String),
            (Arithmetic, Number(kind), None) => Some(Number(kind)),
            (Addition | Arithmetic, Number(lhs), Some(Number(rhs))) => Some(Number(lhs.max(rhs))),
            (Relational, Number(_), Some(Number(_)))
            | (Relational | Logical, Boolean, Some(Boolean))
            | (Logical, Boolean, None)
            | (ValueEquality | IdentityEquality, _, Some(_)) => Some(Boolean),
            _ => None,
        }
    }

    fn signature(self, lhs: ExpressionType, rhs: Option<ExpressionType>) -> Option<String> {
        use ExpressionType::{Boolean, Null, Number, Object, String};

        self.result(lhs, rhs)?;
        let (lhs, rhs) = match (self.kind, lhs, rhs) {
            (Addition, String, Some(String | Null)) | (Addition, Null, Some(String)) => {
                (String, Some(String))
            }
            (Addition, String, Some(_)) => (String, Some(Object)),
            (Addition, _, Some(String)) => (Object, Some(String)),
            (ValueEquality | IdentityEquality, Number(_), Some(Number(_)))
            | (ValueEquality, Boolean, Some(Boolean)) => (lhs, rhs),
            (ValueEquality | IdentityEquality, _, _) => (Object, Some(Object)),
            _ => (lhs, rhs),
        };
        let (owner, lhs) = lhs.names();
        let right = rhs.map_or_else(std::string::String::new, |kind| {
            format!(",{}", kind.names().1)
        });
        Some(format!(
            "org.eclipse.xtext.xbase.lib.{owner}.{}({lhs}{right})",
            self.method
        ))
    }
}

use OperatorKind::{Addition, Arithmetic, IdentityEquality, Logical, Relational, ValueEquality};

const UNARY: [Operator; 2] = [
    Operator::new("-", "operator_minus", Arithmetic),
    Operator::new("!", "operator_not", Logical),
];

const BINARY: [Operator; 15] = [
    Operator::new("+", "operator_plus", Addition),
    Operator::new("-", "operator_minus", Arithmetic),
    Operator::new("*", "operator_multiply", Arithmetic),
    Operator::new("/", "operator_divide", Arithmetic),
    Operator::new("%", "operator_modulo", Arithmetic),
    Operator::new("<", "operator_lessThan", Relational),
    Operator::new("<=", "operator_lessEqualsThan", Relational),
    Operator::new(">", "operator_greaterThan", Relational),
    Operator::new(">=", "operator_greaterEqualsThan", Relational),
    Operator::new("&&", "operator_and", Logical),
    Operator::new("||", "operator_or", Logical),
    Operator::new("==", "operator_equals", ValueEquality),
    Operator::new("!=", "operator_notEquals", ValueEquality),
    Operator::new("===", "operator_tripleEquals", IdentityEquality),
    Operator::new("!==", "operator_tripleNotEquals", IdentityEquality),
];

fn operator(class: &str, spelling: &str) -> Option<Operator> {
    let operations: &[Operator] = match class {
        "XUnaryOperation" => &UNARY,
        "XBinaryOperation" => &BINARY,
        _ => return None,
    };
    operations
        .iter()
        .copied()
        .find(|op| op.spelling == spelling)
}

pub struct Library<'a> {
    package: &'a Package,
    operators: BTreeMap<String, &'static str>,
}

impl<'a> Library<'a> {
    pub fn new(package: &'a Package) -> Self {
        let kinds = Numeric::ALL.map(ExpressionType::Number);
        let kinds = kinds.into_iter().chain([
            ExpressionType::Boolean,
            ExpressionType::String,
            ExpressionType::Null,
            ExpressionType::Object,
        ]);
        let mut operators = BTreeMap::new();
        for lhs in kinds.clone() {
            for op in UNARY {
                if let Some(signature) = op.signature(lhs, None) {
                    operators.insert(signature, op.method);
                }
            }
            for op in BINARY {
                for rhs in kinds.clone() {
                    if let Some(signature) = op.signature(lhs, Some(rhs)) {
                        operators.insert(signature, op.method);
                    }
                }
            }
        }
        Self { package, operators }
    }

    pub fn background(&self) -> Result<Model, String> {
        let schema = &self.package.schema;
        let operation = class_key(schema, JVM, "JvmOperation")?;
        let mut store = FrozenStore::for_schema(schema).map_err(|error| error.to_string())?;
        atomic(&mut store, |store| {
            let collection = [&EMPTY_LIST, &VARARGS_LIST]
                .map(|entry| (entry.signature, entry.name, entry.varargs));
            let operators = self
                .operators
                .iter()
                .map(|(signature, name)| (signature.as_str(), *name, false));
            for (signature, name, varargs) in collection.into_iter().chain(operators) {
                store.create_element(schema, signature, operation, URI, 0, 0)?;
                store.set_value(signature, "simpleName", Some(json!(name)))?;
                store.set_value(signature, "varArgs", Some(json!(varargs)))?;
                store.set_value(signature, "static", Some(json!(true)))?;
            }
            for (identifier, class) in TYPES {
                let class = class_key(schema, JVM, class)?;
                store.create_element(schema, identifier, class, URI, 0, 0)?;
                let (package, name) = identifier.rsplit_once('.').unwrap_or(("", identifier));
                store.set_value(identifier, "simpleName", Some(json!(name)))?;
                if !package.is_empty() {
                    store.set_value(identifier, "packageName", Some(json!(package)))?;
                }
            }
            Ok(())
        })?;
        store
            .into_builder()
            .map_err(|error| error.to_string())?
            .link(&ById)
            .and_then(|linked| linked.validate())
            .map_err(|error| error.to_string())
    }

    pub fn owns(&self, signature: &str) -> bool {
        signature == EMPTY_LIST.signature
            || signature == VARARGS_LIST.signature
            || self.operators.contains_key(signature)
    }

    fn closure_parameter(
        &self,
        store: &dyn ModelRead,
        request: &ReferenceRequest<'_>,
        work: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        work.charge()?;
        let resource = store
            .resource_record(request.uri)?
            .ok_or("Missing Xbase source resource")?;
        let schema = &self.package.schema;
        let closure_class = class_key(schema, XBASE, "XClosure")?;
        let mut stack = resource
            .roots
            .iter()
            .cloned()
            .map(|root| (root, None))
            .collect::<Vec<_>>();
        while let Some((id, mut parameter)) = stack.pop() {
            work.charge()?;
            if id == request.owner {
                return Ok(parameter);
            }
            let node = store.get(&id)?.ok_or("Missing contained Xbase object")?;
            if node.class == closure_class
                && let Some(parameters) = node
                    .values
                    .get("declaredFormalParameters")
                    .and_then(serde_json::Value::as_array)
            {
                for candidate in parameters {
                    work.charge()?;
                    let id = candidate
                        .as_str()
                        .ok_or("Expected stored formal parameter")?;
                    if store
                        .value(id, "name")?
                        .as_ref()
                        .and_then(serde_json::Value::as_str)
                        == Some(request.spelling)
                    {
                        parameter = Some(id.to_owned());
                        break;
                    }
                }
            }
            for member in schema.effective_features(&node.class)? {
                work.charge()?;
                let feature = member.feature;
                if feature.containment
                    && !feature.derived
                    && let Some(value) = node.values.get(&feature.name)
                {
                    for child in value
                        .as_array()
                        .into_iter()
                        .flatten()
                        .chain([value])
                        .filter_map(serde_json::Value::as_str)
                    {
                        work.charge()?;
                        stack.push((child.to_owned(), parameter.clone()));
                    }
                }
            }
        }
        Ok(None)
    }

    fn imported_type(
        store: &dyn ModelRead,
        request: &ReferenceRequest<'_>,
        authored: Option<&AuthoredReferences<'_>>,
        work: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        let mut candidates = BTreeSet::new();
        work.charge()?;
        if let Some(resource) = store.resource_record(request.uri)? {
            for root in resource.roots.iter() {
                work.charge()?;
                let section = store.value(root, "importSection")?;
                let Some(section) = section.as_ref().and_then(serde_json::Value::as_str) else {
                    continue;
                };
                let imports = store.value(section, "importDeclarations")?;
                for import in imports
                    .as_ref()
                    .and_then(serde_json::Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    work.charge()?;
                    let id = import
                        .as_str()
                        .ok_or("Expected an import declaration identity")?;
                    if store
                        .value(id, "static")?
                        .as_ref()
                        .and_then(serde_json::Value::as_bool)
                        == Some(true)
                    {
                        continue;
                    }
                    let namespace = store.value(id, "importedNamespace")?;
                    let wildcard = namespace
                        .as_ref()
                        .and_then(serde_json::Value::as_str)
                        .and_then(|value| value.strip_suffix(".*"));
                    let imported = if let Some(authored) = authored {
                        authored
                            .for_feature(id, "importedType", work)?
                            .next()
                            .map(|(reference, _)| reference.spelling)
                    } else {
                        None
                    };
                    for (identifier, _) in TYPES {
                        work.charge()?;
                        if let Some((package, name)) = identifier.rsplit_once('.')
                            && name == request.spelling
                            && (wildcard == Some(package) || imported == Some(identifier))
                        {
                            candidates.insert(identifier);
                        }
                    }
                }
            }
        }
        match candidates.len() {
            0 => Ok(TYPES.iter().find_map(|(identifier, _)| {
                (identifier.strip_prefix("java.lang.") == Some(request.spelling))
                    .then(|| (*identifier).into())
            })),
            1 => Ok(candidates.first().map(|name| (*name).into())),
            _ => Ok(None),
        }
    }

    fn select(
        &self,
        store: &dyn ModelRead,
        request: &ReferenceRequest<'_>,
        authored: Option<&AuthoredReferences<'_>>,
        work: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        let schema = &self.package.schema;
        work.charge_many(2)?;
        let class = store
            .class(request.owner)?
            .ok_or("Missing reference owner")?;
        let declaration = schema
            .declarations
            .get(&class)
            .ok_or("Missing Xbase call declaration")?;
        let type_use = declaration.namespace == JVM
            && declaration.name == "JvmParameterizedTypeReference"
            && request.feature == "type";
        let import = declaration.namespace == XTYPE
            && declaration.name == "XImportDeclaration"
            && request.feature == "importedType";
        if type_use || import {
            for (identifier, _) in TYPES {
                work.charge()?;
                if identifier == request.spelling {
                    return Ok(Some(identifier.into()));
                }
            }
            if type_use && !request.spelling.contains('.') {
                return Self::imported_type(store, request, authored, work);
            }
            return Ok(None);
        }
        if declaration.namespace != XBASE || request.feature != "feature" {
            return Ok(None);
        }
        if declaration.name == "XFeatureCall"
            && store
                .value(request.owner, "explicitOperationCall")?
                .as_ref()
                .and_then(serde_json::Value::as_bool)
                == Some(false)
            && store
                .value(request.owner, "featureCallArguments")?
                .as_ref()
                .and_then(serde_json::Value::as_array)
                .is_some_and(Vec::is_empty)
            && let Some(parameter) = self.closure_parameter(store, request, work)?
        {
            return Ok(Some(parameter));
        }
        match (declaration.name.as_str(), request.spelling) {
            ("XFeatureCall", "newArrayList") => {
                work.charge()?;
                let args = store
                    .value(request.owner, "featureCallArguments")?
                    .ok_or("Missing feature-call arguments")?;
                let args = args.as_array().ok_or("Expected feature-call arguments")?;
                let entry = if args.is_empty() {
                    &EMPTY_LIST
                } else {
                    &VARARGS_LIST
                };
                Ok(Some(entry.signature.into()))
            }
            ("XUnaryOperation", spelling) => {
                let Some(op) = operator(&declaration.name, spelling) else {
                    return Ok(None);
                };
                let id = operand(store, request.owner, "operand", work)?;
                let kind = self.expression_type(store, id, authored, work)?;
                Ok(kind.and_then(|kind| op.signature(kind, None)))
            }
            ("XBinaryOperation", spelling) => {
                let Some(op) = operator(&declaration.name, spelling) else {
                    return Ok(None);
                };
                let lhs = operand(store, request.owner, "leftOperand", work)?;
                let rhs = operand(store, request.owner, "rightOperand", work)?;
                let lhs = self.expression_type(store, lhs, authored, work)?;
                let rhs = self.expression_type(store, rhs, authored, work)?;
                Ok(lhs
                    .zip(rhs)
                    .and_then(|(lhs, rhs)| op.signature(lhs, Some(rhs))))
            }
            _ => Ok(None),
        }
    }

    fn expression_type(
        &self,
        store: &dyn ModelRead,
        object: String,
        authored: Option<&AuthoredReferences<'_>>,
        work: &mut QueryBudget,
    ) -> Result<Option<ExpressionType>, String> {
        enum Step {
            Read(String),
            Apply(Operator, bool),
        }

        let mut steps = vec![Step::Read(object)];
        let mut values = Vec::new();
        while let Some(step) = steps.pop() {
            work.charge()?;
            let id = match step {
                Step::Read(id) => id,
                Step::Apply(op, binary) => {
                    let rhs = if binary {
                        Some(values.pop().ok_or("Missing right operand type")?)
                    } else {
                        None
                    };
                    let lhs = values.pop().ok_or("Missing left operand type")?;
                    let Some(kind) = op.result(lhs, rhs) else {
                        return Ok(None);
                    };
                    values.push(kind);
                    continue;
                }
            };
            work.charge()?;
            let class = store.class(&id)?.ok_or("Missing operand expression")?;
            let declaration = self
                .package
                .schema
                .declarations
                .get(&class)
                .ok_or("Missing operand expression declaration")?;
            if declaration.namespace != XBASE {
                return Ok(None);
            }
            match declaration.name.as_str() {
                "XBooleanLiteral" => values.push(ExpressionType::Boolean),
                "XStringLiteral" => values.push(ExpressionType::String),
                "XNullLiteral" => values.push(ExpressionType::Null),
                "XNumberLiteral" => {
                    work.charge()?;
                    let value = store
                        .value(&id, "value")?
                        .ok_or("Missing number spelling")?;
                    let text = value.as_str().ok_or("Expected number spelling")?;
                    work.charge_many(text.len())?;
                    let Some(kind) = Numeric::literal(text) else {
                        return Ok(None);
                    };
                    values.push(ExpressionType::Number(kind));
                }
                "XFeatureCall" | "XUnaryOperation" | "XBinaryOperation" => {
                    let Some(authored) = authored else {
                        return Ok(None);
                    };
                    let mut references = authored.for_feature(&id, "feature", work)?;
                    let Some((reference, None)) = references.next() else {
                        return Ok(None);
                    };
                    if references.next().is_some() {
                        return Err("Expected one authored feature reference".into());
                    }
                    if declaration.name == "XFeatureCall" && reference.spelling == EMPTY_LIST.name {
                        values.push(ExpressionType::Object);
                        continue;
                    }
                    let Some(op) = operator(&declaration.name, reference.spelling) else {
                        return Ok(None);
                    };
                    let binary = declaration.name == "XBinaryOperation";
                    steps.push(Step::Apply(op, binary));
                    if binary {
                        steps.push(Step::Read(operand(store, &id, "rightOperand", work)?));
                        steps.push(Step::Read(operand(store, &id, "leftOperand", work)?));
                    } else {
                        steps.push(Step::Read(operand(store, &id, "operand", work)?));
                    }
                }
                _ => return Ok(None),
            }
        }
        Ok(values.pop())
    }
}

impl ReferenceCandidates for Library<'_> {
    fn validate_definition(&self, definition: TextPackageView<'_>) -> Result<(), String> {
        if !std::ptr::eq(definition.schema, &self.package.schema)
            || !definition
                .grammar
                .zip(self.package.grammar.as_ref())
                .is_some_and(|(actual, retained)| std::ptr::eq(actual, retained))
        {
            return Err("Library scope belongs to another Domainmodel definition".into());
        }
        Ok(())
    }

    fn candidates(
        &self,
        store: &dyn ModelRead,
        request: &ReferenceRequest<'_>,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        Ok(self
            .select(store, request, None, work)?
            .into_iter()
            .collect())
    }

    fn candidates_with_authored_references(
        &self,
        store: &dyn ModelRead,
        request: &ReferenceRequest<'_>,
        exact_name: Option<&serde_json::Value>,
        authored: &AuthoredReferences<'_>,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        if let Some(name) = exact_name {
            return self.candidates_for_exact_name(store, request, name, work);
        }
        Ok(self
            .select(store, request, Some(authored), work)?
            .into_iter()
            .collect())
    }
}

fn operand(
    store: &dyn ModelRead,
    id: &str,
    feature: &str,
    work: &mut QueryBudget,
) -> Result<String, String> {
    work.charge()?;
    store
        .value(id, feature)?
        .and_then(|value| match value {
            serde_json::Value::String(id) => Some(id),
            _ => None,
        })
        .ok_or_else(|| format!("Missing operator operand {feature}"))
}

fn class_key<'a>(schema: &'a Schema, namespace: &str, name: &str) -> Result<&'a str, String> {
    let mut classes = schema.declarations.iter().filter(|(key, declaration)| {
        schema.classes.contains_key(*key)
            && declaration.namespace == namespace
            && declaration.name == name
    });
    let (key, _) = classes.next().ok_or_else(|| format!("Missing {name}"))?;
    if classes.next().is_some() {
        return Err(format!("Ambiguous {name}"));
    }
    Ok(key)
}
