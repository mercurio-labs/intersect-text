//! Resource descriptions over source-rebuilt grammar and stored model data.
use super::DocumentLanguage;
use crate::package::TextPackageView;
use intersect_model::{
    core::{
        model::{Element, Model},
        query::QueryBudget,
        resources::{ResourceLoadState, ResourceRecord},
    },
    definitions::{
        datatypes::{Binding, Datatype, borrowed_value_with_work},
        scalars::Builtin,
        schema::{Feature, Schema},
    },
};
use serde::Serialize;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResourceExport {
    pub name: Vec<String>,
    /// Exact segments when a displayed name contains an isolated UTF-16 unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact_name: Option<Vec<Value>>,
    pub object: String,
    pub class: String,
}

enum Visit<'a> {
    Enter(&'a str, Option<&'a str>),
    Leave(usize),
}

fn name_segments(name: &str) -> impl Iterator<Item = &str> {
    let name = name.trim_end_matches('.');
    name.split('.').filter(move |_| !name.is_empty())
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum NameSegment {
    Scalar(String),
    Isolated(Vec<u16>),
}

impl NameSegment {
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Self::Scalar(text) => text.len(),
            Self::Isolated(units) => units.len().saturating_mul(2),
        }
    }
}

pub(crate) fn qualified_name(
    value: &Value,
    work: &mut QueryBudget,
) -> Result<Vec<NameSegment>, String> {
    if let Some(text) = value.as_str() {
        return scalar_name(text, work);
    }
    let exact = value
        .as_object()
        .filter(|fields| fields.len() == 2 && value["kind"] == "utf16_string")
        .ok_or("Invalid exact name wire value")?;
    let values = exact
        .get("units")
        .and_then(Value::as_array)
        .ok_or("Invalid exact name units")?;
    work.charge_many(values.len().saturating_mul(2))?;
    // A lookup key can contain units the installed Model cannot store in a
    // feature. Validate the key's shape here without requiring storage.
    let units: Vec<_> = values
        .iter()
        .map(|value| {
            value
                .as_u64()
                .and_then(|unit| u16::try_from(unit).ok())
                .ok_or("Invalid exact name unit")
        })
        .collect::<Result<_, _>>()?;
    if !char::decode_utf16(units.iter().copied()).any(|unit| unit.is_err()) {
        return Err("Exact name wire requires an isolated UTF-16 unit".into());
    }
    let end = units.iter().rposition(|unit| *unit != u16::from(b'.'));
    Ok(end.map_or_else(Vec::new, |end| {
        units[..=end]
            .split(|unit| *unit == u16::from(b'.'))
            .map(|segment| match String::from_utf16(segment) {
                Ok(text) => NameSegment::Scalar(text),
                Err(_) => NameSegment::Isolated(segment.to_vec()),
            })
            .collect()
    }))
}

pub(crate) fn scalar_name(text: &str, work: &mut QueryBudget) -> Result<Vec<NameSegment>, String> {
    work.charge_many(text.len())?;
    Ok(name_segments(text)
        .map(|segment| NameSegment::Scalar(segment.to_owned()))
        .collect())
}

pub(crate) fn stored_attribute_name<'a>(
    schema: &Schema,
    feature: &Feature,
    value: &'a Value,
    work: &mut QueryBudget,
) -> Result<Option<&'a Value>, String> {
    if feature.reference || feature.upper != 1 || value.is_null() {
        return Ok(None);
    }
    if feature.datatype.is_none() {
        return Ok((feature.target == "EString").then_some(value));
    }
    let Some(datatype) = nominal_text_type(schema, feature) else {
        return Ok(None);
    };
    let work = RefCell::new(work);
    let value = borrowed_value_with_work(value, &|units| work.borrow_mut().charge_many(units))?;
    Ok(Some(datatype.validate_borrowed_value(&value)?))
}

pub(crate) fn nominal_text_type<'a>(schema: &'a Schema, feature: &Feature) -> Option<&'a Datatype> {
    if feature.reference || feature.upper != 1 {
        return None;
    }
    let declaration = feature.datatype.as_ref()?;
    schema.datatypes.get(&feature.target).filter(|datatype| {
        datatype.declaration() == declaration
            && matches!(
                datatype.binding(),
                Binding::Scalar {
                    codec: Builtin::EString
                }
            )
    })
}

impl DocumentLanguage {
    /// Describe a loaded resource using the NativeV82 grammar's export declarations
    /// and its stored `name` attributes. Results retain duplicate qualified names.
    pub fn resource_index(
        &self,
        model: &Model,
        resource: &str,
        work: &mut QueryBudget,
    ) -> Result<Vec<ResourceExport>, String> {
        let package = TextPackageView::from_package(self.package());
        let exports = ExportedTypes::prepare(package, work)?;
        let resources = resource_objects(package.schema, model, work)?;
        let record = model.resources.get(resource).ok_or("Unknown resource")?;
        let empty = BTreeMap::new();
        let objects = resources.get(resource).unwrap_or(&empty);
        Ok(
            describe_resource(record, resource, objects, &exports, work)?
                .names
                .into_iter()
                .filter(|entry| entry.exported)
                .map(ResourceName::into_export)
                .collect(),
        )
    }
}

pub(crate) struct ExportedTypes<'a> {
    schema: &'a Schema,
    classes: BTreeSet<&'a str>,
}

impl<'a> ExportedTypes<'a> {
    pub(crate) fn prepare(
        package: TextPackageView<'a>,
        work: &mut QueryBudget,
    ) -> Result<Self, String> {
        let grammar = package.grammar.ok_or("Missing resource index grammar")?;
        if grammar.profile != crate::grammar::Profile::NativeV82 {
            return Err("Resource indexing requires NativeV82".into());
        }
        work.charge_many(grammar.rules.len())?;
        let classes = grammar
            .rules
            .iter()
            .filter(|(symbol, rule)| rule.exported && !symbol.starts_with('@'))
            .map(|(_, rule)| rule.class.as_str())
            .collect();
        Ok(Self {
            schema: package.schema,
            classes,
        })
    }
}

pub(crate) type ResourceObjects<'a> = BTreeMap<&'a str, &'a Element>;

pub(crate) fn resource_objects<'a>(
    schema: &Schema,
    model: &'a Model,
    work: &mut QueryBudget,
) -> Result<BTreeMap<&'a str, ResourceObjects<'a>>, String> {
    if model.schema_revision != schema.revision {
        return Err("Resource index model belongs to a different schema revision".into());
    }
    let mut resources = BTreeMap::<_, ResourceObjects<'_>>::new();
    for object in &model.elements {
        work.charge()?;
        if resources
            .entry(object.resource.as_str())
            .or_default()
            .insert(object.id.as_str(), object)
            .is_some()
        {
            return Err("Duplicate resource object identity".into());
        }
    }
    Ok(resources)
}

#[derive(Clone)]
pub(crate) struct ResourceName {
    pub(crate) segments: Vec<NameSegment>,
    pub(crate) object: String,
    pub(crate) class: String,
    pub(crate) exported: bool,
}

impl ResourceName {
    fn into_export(self) -> ResourceExport {
        let exact_name = self
            .segments
            .iter()
            .any(|segment| matches!(segment, NameSegment::Isolated(_)))
            .then(|| {
                self.segments
                    .iter()
                    .map(|segment| match segment {
                        NameSegment::Scalar(text) => Value::String(text.clone()),
                        NameSegment::Isolated(units) => serde_json::json!({"utf16_units": units}),
                    })
                    .collect()
            });
        let name = self
            .segments
            .into_iter()
            .map(|segment| match segment {
                NameSegment::Scalar(text) => text,
                NameSegment::Isolated(units) => char::decode_utf16(units)
                    .map(|result| match result {
                        Ok(character) => character.to_string(),
                        Err(error) => format!("\\u{:04X}", error.unpaired_surrogate()),
                    })
                    .collect(),
            })
            .collect();
        ResourceExport {
            name,
            exact_name,
            object: self.object,
            class: self.class,
        }
    }
}

#[derive(Default)]
pub(crate) struct ResourceDescription {
    pub(crate) names: Vec<ResourceName>,
    pub(crate) parents: BTreeMap<String, String>,
}

pub(crate) fn describe_resource(
    record: &ResourceRecord,
    resource: &str,
    objects: &ResourceObjects<'_>,
    exports: &ExportedTypes<'_>,
    work: &mut QueryBudget,
) -> Result<ResourceDescription, String> {
    if record.uri != resource {
        return Err("Resource record has a different identity".into());
    }
    if record.load_state != ResourceLoadState::Loaded {
        return Err("Resource indexing requires a loaded resource".into());
    }
    let schema = exports.schema;
    work.charge_many(record.roots.len())?;
    let mut pending: Vec<_> = record
        .roots
        .iter()
        .rev()
        .map(|id| Visit::Enter(id, None))
        .collect();
    let mut seen = BTreeSet::new();
    let mut qualified = Vec::new();
    let mut description = ResourceDescription::default();
    while let Some(visit) = pending.pop() {
        work.charge()?;
        let (id, parent) = match visit {
            Visit::Enter(id, parent) => (id, parent),
            Visit::Leave(length) => {
                qualified.truncate(length);
                continue;
            }
        };
        if !seen.insert(id) {
            return Err("Resource containment is cyclic or has multiple owners".into());
        }
        let object = objects
            .get(id)
            .ok_or("Missing resource containment object")?;
        if !schema.classes.contains_key(&object.class)
            || schema.identity(&object.class) != object.type_identity
        {
            return Err("Resource object has an invalid class identity".into());
        }
        if let Some(parent) = parent {
            work.charge_many(id.len())?;
            work.charge_many(parent.len())?;
            description.parents.insert(id.to_owned(), parent.to_owned());
        }
        let features = schema.effective_features(&object.class)?;
        work.charge_many(features.len())?;
        let prior_length = qualified.len();
        if let Some(entry) = features.iter().find(|entry| entry.feature.name == "name")
            && let Some(name) = stored_attribute_name(
                schema,
                entry.feature,
                object.values.get("name").unwrap_or(&entry.feature.default),
                work,
            )?
            && name.as_str() != Some("")
        {
            qualified.extend(qualified_name(name, work)?);
            work.charge_many(exports.classes.len())?;
            let exported = exports.classes.is_empty()
                || exports
                    .classes
                    .iter()
                    .any(|class| schema.conforms(&object.class, class));
            work.charge_many(qualified.len())?;
            for segment in &qualified {
                work.charge_many(segment.bytes())?;
            }
            work.charge_many(id.len())?;
            work.charge_many(object.class.len())?;
            description.names.push(ResourceName {
                exported,
                segments: qualified.clone(),
                object: id.to_owned(),
                class: object.class.clone(),
            });
        }
        pending.push(Visit::Leave(prior_length));
        for entry in features
            .iter()
            .rev()
            .filter(|entry| entry.feature.containment)
        {
            let Some(value) = object.values.get(&entry.feature.name) else {
                continue;
            };
            if let Some(values) = value.as_array() {
                work.charge_many(values.len())?;
                for child in values.iter().rev() {
                    pending.push(Visit::Enter(
                        child.as_str().ok_or("Invalid containment reference")?,
                        Some(id),
                    ));
                }
            } else if !value.is_null() {
                pending.push(Visit::Enter(
                    value.as_str().ok_or("Invalid containment reference")?,
                    Some(id),
                ));
            }
        }
    }
    if seen.len() != objects.len() {
        return Err("Resource contains objects outside its containment tree".into());
    }
    Ok(description)
}
