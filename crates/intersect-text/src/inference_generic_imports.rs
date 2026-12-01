//! Runtime type selection for source-authored generic metamodel imports.
use intersect_model::definitions::{
    bundle::{DefinitionBundle, SourceId},
    compiler,
    conversion::ConversionRegistry,
    ecore::{ParseLimits, XSI},
    generic_resolution::Resolver,
    generic_types::{RuntimeType, Type},
    model_definition::StructureSelection,
    resources::{DeclarationId, ResourceSet},
    schema::{Schema, eobject_reference_top_declaration},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn materialize(
    bundle: &DefinitionBundle,
    resources: &ResourceSet,
    entry: &SourceId,
    namespace: &str,
    conversions: Option<&ConversionRegistry<'_>>,
    limits: ParseLimits,
) -> Result<Option<Schema>, String> {
    let Some(selection) = select_runtime_types(
        bundle,
        resources,
        entry,
        namespace,
        conversions,
        limits,
        Selection::Imported,
    )?
    else {
        return Ok(None);
    };
    super::prepare_deferred_opaque_schema(
        StructureSelection {
            bundle,
            entry,
            namespace,
            materialized_types: &selection,
        },
        conversions,
        limits,
    )
    .map(Some)
    .map_err(|error| error.to_string())
}

enum Selection {
    Imported,
    EObject { rule_class: bool },
}

pub(super) fn ordinary_eobject_types(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    namespace: &str,
    conversions: Option<&ConversionRegistry<'_>>,
    limits: ParseLimits,
    rule_class: bool,
) -> Result<Option<Vec<RuntimeType>>, String> {
    let resources =
        ResourceSet::new_with_limits(bundle, limits).map_err(|error| error.to_string())?;
    select_runtime_types(
        bundle,
        &resources,
        entry,
        namespace,
        conversions,
        limits,
        Selection::EObject { rule_class },
    )
}

fn select_runtime_types(
    bundle: &DefinitionBundle,
    resources: &ResourceSet,
    entry: &SourceId,
    namespace: &str,
    conversions: Option<&ConversionRegistry<'_>>,
    limits: ParseLimits,
    mode: Selection,
) -> Result<Option<Vec<RuntimeType>>, String> {
    let inventory = compiler::inspect_declarations_with_limits(
        bundle,
        entry,
        namespace,
        true,
        &Default::default(),
        limits,
    )
    .map_err(|error| error.to_string())?;
    let mut reachable = BTreeSet::new();
    let mut pending = vec![entry];
    while let Some(id) = pending.pop() {
        if reachable.insert(id) {
            pending.extend(bundle.source(id)?.dependencies.iter());
        }
    }
    let selected = DefinitionBundle {
        version: bundle.version,
        sources: bundle
            .sources
            .iter()
            .filter(|source| reachable.contains(&source.id))
            .cloned()
            .collect(),
        namespaces: bundle
            .namespaces
            .iter()
            .filter(|binding| reachable.contains(&binding.source))
            .cloned()
            .collect(),
    };
    let resolver =
        Resolver::new_with_limits(&selected, limits).map_err(|error| error.to_string())?;
    let signatures = resolver.resolve_all().map_err(|error| error.to_string())?;
    let belongs_to_import = |id: &DeclarationId| {
        inventory
            .packages()
            .values()
            .any(|package| package.source == id.source && id.path.starts_with(&package.path))
    };
    let standard = compiler::standard_datatype_source_id();
    let top = eobject_reference_top_declaration()?;
    let has_reference_top = signatures.raw_signatures.iter().any(|signature| {
        signature.feature == "eType"
            && signature.raw_types.contains(&top)
            && belongs_to_import(&signature.owner)
    });
    let needed = match mode {
        Selection::Imported => {
            has_reference_top
                || reachable.contains(standard)
                || signatures
                    .parameters
                    .iter()
                    .any(|item| belongs_to_import(&item.syntax.declaration))
                || signatures
                    .types
                    .iter()
                    .any(|item| belongs_to_import(&item.syntax.declaration))
        }
        Selection::EObject { rule_class } => has_reference_top || rule_class,
    };
    if !needed {
        return Ok(None);
    }
    let mut concrete = Vec::new();
    let mut generic = Vec::new();
    for declaration in inventory
        .classifiers()
        .values()
        .flat_map(|items| items.values())
        // The pinned Ecore source supplies identities on demand. Merely
        // retaining it as a dependency does not select every library class.
        .filter(|declaration| &declaration.source != standard)
    {
        let node = resources.node(declaration)?;
        if !is_class(resources, declaration)? {
            continue;
        }
        if node
            .children
            .iter()
            .any(|node| node.name.namespace.is_none() && node.name.local == "eTypeParameters")
        {
            generic.push(declaration);
        } else {
            concrete.push(classifier(declaration, false)?);
        }
    }
    let resolver = if let Some(conversions) = conversions {
        resolver
            .with_conversions(conversions)
            .map_err(|error| error.to_string())?
    } else {
        resolver
    };
    let mut selection = BTreeMap::new();
    expand(resources, &resolver, &top, concrete, &mut selection)?;
    if matches!(mode, Selection::EObject { rule_class: true }) {
        let object = classifier(&top, false)?;
        selection.insert(object.identity().to_owned(), object);
    }
    // A reference to a concrete application selects that exact projection.
    // A generic declaration with no concrete use still has its Ecore raw view.
    for declaration in generic {
        if !selection.values().any(|ty| {
            matches!(ty.expression(), Type::Classifier {
            declaration: selected, .. } if selected == declaration)
        }) {
            expand(
                resources,
                &resolver,
                &top,
                vec![classifier(declaration, true)?],
                &mut selection,
            )?;
        }
    }
    if matches!(mode, Selection::Imported) {
        // Multiple applications share one grammar name. Add its raw
        // projection without changing the types of references or inherited
        // members. Expanding a raw view can expose another such declaration.
        loop {
            let mut projections = BTreeMap::<_, (usize, bool)>::new();
            for runtime in selection.values() {
                if let Type::Classifier {
                    declaration, raw, ..
                } = runtime.expression()
                {
                    let (count, has_raw) = projections.entry(declaration).or_default();
                    *count += 1;
                    *has_raw |= raw;
                }
            }
            let raw_views = projections
                .into_iter()
                .filter(|(_, (count, has_raw))| *count > 1 && !has_raw)
                .map(|(declaration, _)| classifier(declaration, true))
                .collect::<Result<Vec<_>, _>>()?;
            if raw_views.is_empty() {
                break;
            }
            expand(resources, &resolver, &top, raw_views, &mut selection)?;
        }
    }
    Ok((!selection.is_empty()).then(|| selection.into_values().collect()))
}

/// Include structural dependencies even when their namespaces are absent from
/// the grammar's import table. They keep their original declaration identities.
pub(super) fn expand_runtime_types(
    bundle: &DefinitionBundle,
    resources: &ResourceSet,
    requested: &mut Vec<RuntimeType>,
    conversions: Option<&ConversionRegistry<'_>>,
    limits: ParseLimits,
) -> Result<(), String> {
    let resolver = Resolver::new_with_limits(bundle, limits).map_err(|error| error.to_string())?;
    let resolver = if let Some(conversions) = conversions {
        resolver
            .with_conversions(conversions)
            .map_err(|error| error.to_string())?
    } else {
        resolver
    };
    let mut selection = BTreeMap::new();
    expand(
        resources,
        &resolver,
        &eobject_reference_top_declaration()?,
        requested.clone(),
        &mut selection,
    )?;
    for root in requested.iter() {
        selection.remove(root.identity());
    }
    requested.extend(selection.into_values());
    Ok(())
}

fn classifier(declaration: &DeclarationId, raw: bool) -> Result<RuntimeType, String> {
    RuntimeType::new(Type::Classifier {
        declaration: declaration.clone(),
        arguments: vec![],
        raw,
    })
}

fn is_class(resources: &ResourceSet, declaration: &DeclarationId) -> Result<bool, String> {
    Ok(resources
        .node(declaration)?
        .attributes
        .iter()
        .any(|attribute| {
            attribute.name.namespace.as_deref() == Some(XSI)
                && attribute.name.local == "type"
                && attribute
                    .type_name
                    .as_ref()
                    .is_some_and(|name| name.local == "EClass")
        }))
}

fn expand(
    resources: &ResourceSet,
    resolver: &Resolver,
    top: &DeclarationId,
    roots: Vec<RuntimeType>,
    selection: &mut BTreeMap<String, RuntimeType>,
) -> Result<(), String> {
    let has_standard_resource = resources.document(&top.source).is_ok();
    let mut pending = Vec::new();
    for root in roots {
        enqueue(root, &mut pending, selection)?;
    }
    while let Some(receiver) = pending.pop() {
        let members = resolver
            .runtime_members(&receiver)
            .map_err(|error| error.to_string())?;
        let projected = members
            .members
            .iter()
            .flat_map(|member| &member.signatures)
            .flat_map(|signature| &signature.specialized);
        for ty in members.parents.iter().chain(projected) {
            if let Type::Classifier { declaration, .. } = ty
                && declaration != top
                && (declaration.source != top.source || has_standard_resource)
                && is_class(resources, declaration)?
            {
                enqueue(RuntimeType::new(ty.clone())?, &mut pending, selection)?;
            }
        }
    }
    Ok(())
}

fn enqueue(
    receiver: RuntimeType,
    pending: &mut Vec<RuntimeType>,
    selection: &mut BTreeMap<String, RuntimeType>,
) -> Result<(), String> {
    if !selection.contains_key(receiver.identity()) {
        if selection.len() == 1024 {
            return Err("Generic import requires more than 1024 runtime types".into());
        }
        selection.insert(receiver.identity().to_owned(), receiver.clone());
        pending.push(receiver);
    }
    Ok(())
}
