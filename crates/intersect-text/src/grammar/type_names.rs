//! Handwritten grammar type-name policy over shared model metadata.
//! Lookup and inspection do not grant source-bound compilation or execution.
use intersect_model::definitions::{
    bundle::DefinitionBundle,
    compiler::standard_datatype_source,
    ecore::{ECORE, XSI},
    generic_types::Type,
    resources::{DeclarationId, ResourceSet},
    schema::{EOBJECT_REFERENCE_TOP, Schema, eobject_reference_top_declaration},
};

fn pinned_ecore_class(name: &str) -> Result<DeclarationId, String> {
    static RESOURCES: std::sync::OnceLock<Result<ResourceSet, String>> = std::sync::OnceLock::new();
    let resources = RESOURCES
        .get_or_init(|| {
            ResourceSet::new_diagnostic(&DefinitionBundle {
                version: 1,
                sources: vec![standard_datatype_source()],
                namespaces: vec![],
            })
            .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let source = intersect_model::definitions::compiler::standard_datatype_source_id();
    let declaration = resources.resolve(source, &format!("#//{name}"))?;
    let node = resources.node(&declaration)?;
    if !node.attributes.iter().any(|attribute| {
        attribute.name.namespace.as_deref() == Some(XSI)
            && attribute.name.local == "type"
            && attribute.type_name.as_ref().is_some_and(|name| {
                name.namespace.as_deref() == Some(ECORE) && name.local == "EClass"
            })
    }) {
        return Err(format!(
            "Imported reference target {ECORE}::{name} is not a class"
        ));
    }
    Ok(declaration)
}

/// A source classifier name can denote several applied runtime classes.
/// Retain the raw view only if every candidate denotes the same declaration.
pub(super) fn raw_class_key<'schema>(
    schema: &'schema Schema,
    namespace: &str,
    name: &str,
) -> Option<&'schema str> {
    let mut candidates = schema.declarations.iter().filter(|(key, declaration)| {
        schema.classes.contains_key(*key)
            && declaration.namespace == namespace
            && declaration.name == name
    });
    let (first, declaration) = candidates.next()?;
    let mut raw = None;
    for (key, candidate) in std::iter::once((first, declaration)).chain(candidates) {
        if candidate.source != declaration.source || candidate.path != declaration.path {
            return None;
        }
        if let Some(runtime) = schema.instantiations.get(key)
            && let Type::Classifier {
                declaration: id,
                raw: true,
                ..
            } = runtime.expression()
            && id.source == declaration.source
            && id.path == declaration.path
        {
            raw = Some((key, runtime));
        }
    }
    let (key, runtime) = raw?;
    schema
        .class_key_for_type(runtime)
        .ok()
        .filter(|checked| checked == key)
}

/// Resolve an explicitly imported namespace for a reference, independently
/// from rule construction. The internal top key is never a source spelling.
pub fn reference_key<'schema>(
    schema: &'schema Schema,
    namespace: &str,
    name: &str,
) -> Result<&'schema str, String> {
    if name == EOBJECT_REFERENCE_TOP {
        return Err("Internal reference-domain keys are not grammar type names".into());
    }
    if namespace == ECORE {
        if name != "EObject" {
            let declaration = pinned_ecore_class(name)?;
            let key = schema.class_key(&declaration.source, namespace, name)?;
            if !schema.classes.contains_key(key)
                || !schema
                    .declarations
                    .get(key)
                    .is_some_and(|candidate| candidate.path == declaration.path)
            {
                return Err(format!(
                    "Missing exact runtime class for {namespace}::{name}"
                ));
            }
            return Ok(key);
        }
        schema.validate_reference_top()?;
        if schema.reference_top.as_ref() != Some(&eobject_reference_top_declaration()?) {
            return Err("Pinned EObject reference context is not installed".into());
        }
        return Ok(EOBJECT_REFERENCE_TOP);
    }
    if namespace != schema.uri {
        return Err("Grammar reference namespace is not the selected metamodel".into());
    }
    let key = schema
        .language_class_key(name)
        .or_else(|error| raw_class_key(schema, namespace, name).ok_or(error))?;
    if schema
        .declarations
        .get(key)
        .is_some_and(|declaration| declaration.namespace != namespace)
    {
        return Err(
            "Grammar reference classifier belongs to a different imported namespace".into(),
        );
    }
    Ok(key)
}

/// Resolve a constructible rule class while retaining its explicit namespace.
pub(crate) fn rule_class_key<'schema>(
    schema: &'schema Schema,
    namespace: &str,
    name: &str,
) -> Result<&'schema str, String> {
    if namespace == intersect_model::definitions::ecore::ECORE {
        if name != "EObject" {
            return Err("Only explicitly materialized pinned EObject is supported as an imported rule class".into());
        }
        let receiver = intersect_model::definitions::generic_types::RuntimeType::new(
            intersect_model::definitions::generic_types::Type::Classifier {
                declaration: eobject_reference_top_declaration()?,
                arguments: vec![],
                raw: false,
            },
        )?;
        return schema.class_key_for_type(&receiver);
    }
    if namespace != schema.uri {
        return Err("Rule classifier namespace is not the selected metamodel".into());
    }
    let key = schema
        .language_class_key(name)
        .or_else(|error| raw_class_key(schema, namespace, name).ok_or(error))?;
    if schema
        .declarations
        .get(key)
        .is_some_and(|declaration| declaration.namespace != namespace)
    {
        return Err("Rule classifier belongs to a different imported namespace".into());
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use intersect_model::definitions::compiler::standard_datatype_source_id;

    #[test]
    fn standard_reference_lookup_requires_a_pinned_class() {
        let package = intersect_model::compile_rcore(
            r#"rcore 1; package local version "1";
            metamodel "urn:local" prefix local {
                class EPackage {}
                class EString {}
            }"#,
        )
        .unwrap();
        let mut schema = package.schema().clone();
        let key = schema.language_class_key("EPackage").unwrap().to_owned();
        let namespace = intersect_model::definitions::ecore::ECORE;
        assert!(reference_key(&schema, namespace, "EPackage").is_err());

        let declaration = schema.declarations.get_mut(&key).unwrap();
        declaration.namespace = namespace.into();
        declaration.source.uri = namespace.into();
        assert!(reference_key(&schema, namespace, "EPackage").is_err());

        schema.declarations.get_mut(&key).unwrap().source = standard_datatype_source_id().clone();
        assert!(reference_key(&schema, namespace, "EPackage").is_err());
        schema.declarations.get_mut(&key).unwrap().path =
            pinned_ecore_class("EPackage").unwrap().path;
        assert_eq!(
            reference_key(&schema, namespace, "EPackage"),
            Ok(key.as_str())
        );
        assert!(reference_key(&schema, namespace, "EString").is_err());
        assert!(reference_key(&schema, namespace, "EObject").is_err());
        schema.prepare_eobject_reference_context().unwrap();
        assert_eq!(
            reference_key(&schema, namespace, "EObject"),
            Ok(EOBJECT_REFERENCE_TOP)
        );
    }
}
