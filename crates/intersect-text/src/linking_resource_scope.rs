//! Resource-set lookup for source-checked Xtext resource descriptions.
use super::{ReferenceCandidates, ReferenceRequest};
use crate::document::resource_index::{
    ExportedTypes, NameSegment, ResourceName, describe_resource, qualified_name, resource_objects,
    scalar_name, stored_attribute_name,
};
use crate::{Source, document::DocumentLanguage, package::TextPackageView};
use intersect_model::{
    core::{model::Model, query::QueryBudget, resources::ResourceLoadState, storage::ModelRead},
    definitions::schema::Schema,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Reference policy for loaded resources using NativeV82 qualified names and exports.
/// Install through the ordinary linking context for one evaluation of the resource set.
pub struct XtextResourceScope<'a> {
    definition: TextPackageView<'a>,
    visible_resources: Option<&'a BTreeMap<String, Vec<String>>>,
}

impl<'a> XtextResourceScope<'a> {
    pub fn new(language: &'a DocumentLanguage) -> Self {
        Self {
            definition: TextPackageView::from_package(language.package()),
            visible_resources: None,
        }
    }

    /// Use the host's ordered resource URIs from visible workspace containers.
    /// A missing entry grants no cross-resource visibility. The referring
    /// resource's local scope always applies.
    pub fn with_visible_resources(
        mut self,
        visible_resources: &'a BTreeMap<String, Vec<String>>,
    ) -> Self {
        self.visible_resources = Some(visible_resources);
        self
    }

    pub(super) fn prepare(
        &self,
        store: &dyn ModelRead,
        sources: &[Source],
        work: &mut QueryBudget,
    ) -> Result<PreparedScope, String> {
        let mut model = Model {
            schema_revision: store.revision()?,
            resources: store.resource_records()?,
            elements: Vec::new(),
        };
        intersect_model::core::storage::visit(store, |object| {
            work.charge()?;
            model.elements.push(object);
            Ok(())
        })?;
        let exports = ExportedTypes::prepare(self.definition, work)?;
        let mut objects = resource_objects(self.definition.schema, &model, work)?;
        let mut prepared = PreparedScope::default();
        let mut visited = BTreeSet::new();
        for uri in sources
            .iter()
            .map(|source| source.uri.as_str())
            .chain(model.resources.keys().map(String::as_str))
        {
            work.charge()?;
            if !visited.insert(uri) {
                continue;
            }
            let Some(record) = model
                .resources
                .get(uri)
                .filter(|record| record.load_state == ResourceLoadState::Loaded)
            else {
                continue;
            };
            let objects = objects.remove(uri).unwrap_or_default();
            let description = describe_resource(record, uri, &objects, &exports, work)?;
            let mut local = LocalNames {
                parents: description.parents,
                ..LocalNames::default()
            };
            for (object, parent) in &local.parents {
                work.charge()?;
                let element = objects
                    .get(object.as_str())
                    .ok_or("Missing imported namespace owner")?;
                let Some(value) = element.values.get("importedNamespace") else {
                    continue;
                };
                let member = self
                    .schema()
                    .effective_feature(&element.class, "importedNamespace")?;
                let Some(value) =
                    stored_attribute_name(self.schema(), member.feature, value, work)?
                else {
                    continue;
                };
                if let Some(import) = NamespaceImport::parse(qualified_name(value, work)?) {
                    local
                        .imports
                        .entry(parent.clone())
                        .or_default()
                        .push(import);
                }
            }
            for entry in description.names {
                work.charge()?;
                local
                    .by_object
                    .insert(entry.object.clone(), entry.segments.clone());
                if entry.exported {
                    let exports = if self.visible_resources.is_some() {
                        &mut local.exports
                    } else {
                        &mut prepared.exports
                    };
                    exports
                        .entry(entry.segments.clone())
                        .or_default()
                        .push(entry.clone());
                }
                local
                    .names
                    .entry(entry.segments.clone())
                    .or_default()
                    .push(entry);
            }
            prepared.resources.insert(uri.into(), local);
        }
        Ok(prepared)
    }

    pub(super) fn schema(&self) -> &Schema {
        self.definition.schema
    }
}

impl ReferenceCandidates for XtextResourceScope<'_> {
    fn xtext_resource_scope(&self) -> Option<&XtextResourceScope<'_>> {
        Some(self)
    }

    fn validate_definition(&self, package: TextPackageView<'_>) -> Result<(), String> {
        if !self.definition.same_world(package) {
            return Err("Xtext resource scope belongs to another compiled package".into());
        }
        if !package
            .grammar
            .is_some_and(|grammar| grammar.profile == crate::grammar::Profile::NativeV82)
        {
            return Err("Xtext resource scope requires NativeV82".into());
        }
        Ok(())
    }

    fn candidates(
        &self,
        store: &dyn ModelRead,
        reference: &ReferenceRequest<'_>,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        let owner_class = store
            .class(reference.owner)?
            .ok_or("Missing reference owner")?;
        self.prepare(store, &[], work)?
            .candidates(self, reference, &owner_class, None, false, work)
    }

    fn candidates_for_exact_name(
        &self,
        store: &dyn ModelRead,
        reference: &ReferenceRequest<'_>,
        name: &Value,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        let owner_class = store
            .class(reference.owner)?
            .ok_or("Missing reference owner")?;
        self.prepare(store, &[], work)?.candidates(
            self,
            reference,
            &owner_class,
            Some(name),
            false,
            work,
        )
    }
}

#[derive(Default)]
pub(super) struct PreparedScope {
    resources: BTreeMap<String, LocalNames>,
    exports: Names,
}

type Names = BTreeMap<Vec<NameSegment>, Vec<ResourceName>>;

#[derive(Default)]
struct LocalNames {
    names: Names,
    exports: Names,
    by_object: BTreeMap<String, Vec<NameSegment>>,
    parents: BTreeMap<String, String>,
    imports: BTreeMap<String, Vec<NamespaceImport>>,
}

struct NamespaceImport {
    path: Vec<NameSegment>,
    wildcard: bool,
}

impl NamespaceImport {
    fn parse(mut path: Vec<NameSegment>) -> Option<Self> {
        let wildcard = matches!(path.last()?, NameSegment::Scalar(text) if text == "*");
        if wildcard {
            path.pop();
        }
        (!path.is_empty()).then_some(Self { path, wildcard })
    }

    fn resolve(
        &self,
        name: &[NameSegment],
        work: &mut QueryBudget,
    ) -> Result<Option<Vec<NameSegment>>, String> {
        if self.wildcard && !name.is_empty() {
            return extend_name(&self.path, name, work).map(Some);
        }
        if !self.wildcard && name.len() == 1 && name.last() == self.path.last() {
            return extend_name(&self.path, &[], work).map(Some);
        }
        Ok(None)
    }
}

fn extend_name(
    prefix: &[NameSegment],
    name: &[NameSegment],
    work: &mut QueryBudget,
) -> Result<Vec<NameSegment>, String> {
    for segment in prefix.iter().chain(name) {
        work.charge_many(segment.bytes() + 1)?;
    }
    Ok([prefix, name].concat())
}

enum Layer<'a> {
    Relative(&'a [NameSegment]),
    Imports(&'a [NamespaceImport]),
}

// An imported name is looked up in the enclosing scope. Keep continuations on
// the heap so nesting and fan-out use the caller's work budget.
enum Lookup<'a> {
    Find {
        from: usize,
        name: Vec<NameSegment>,
    },
    ResumeImports {
        from: usize,
        name: Vec<NameSegment>,
        remaining: &'a [NamespaceImport],
        selected: Option<String>,
    },
}

impl PreparedScope {
    pub(super) fn candidates(
        &self,
        scope: &XtextResourceScope<'_>,
        request: &ReferenceRequest<'_>,
        owner_class: &str,
        exact_name: Option<&Value>,
        allow_class_views: bool,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        if request.spelling.is_empty() {
            return Ok(Vec::new());
        }
        let local = self
            .resources
            .get(request.uri)
            .ok_or("Missing reference resource")?;
        let schema = scope.schema();
        let name = match exact_name {
            Some(exact) => qualified_name(exact, work)?,
            None => scalar_name(request.spelling, work)?,
        };
        let select = |names: &Names,
                      key: &[NameSegment],
                      work: &mut QueryBudget|
         -> Result<Option<String>, String> {
            work.charge()?;
            for candidate in names.get(key).into_iter().flatten() {
                work.charge()?;
                if schema.reference_conforms(owner_class, request.feature, &candidate.class)?
                    || (allow_class_views
                        && super::generic_reference_view(
                            schema,
                            owner_class,
                            request.feature,
                            &candidate.class,
                        )?
                        .is_some())
                {
                    work.charge_many(candidate.object.len())?;
                    return Ok(Some(candidate.object.clone()));
                }
            }
            Ok(None)
        };
        let mut layers = Vec::new();
        let mut owner = Some(request.owner);
        while let Some(object) = owner {
            work.charge()?;
            let prefix = local.by_object.get(object);
            if let Some(prefix) = prefix {
                layers.push(Layer::Relative(prefix));
            }
            if let Some(imports) = local.imports.get(object) {
                layers.push(Layer::Imports(imports));
                // Resolved import names can also see this container's relative
                // names before the search proceeds to ancestor scopes.
                if let Some(prefix) = prefix {
                    layers.push(Layer::Relative(prefix));
                }
            }
            owner = local.parents.get(object).map(String::as_str);
        }
        let mut tasks = vec![Lookup::Find { from: 0, name }];
        let mut result = None;
        while let Some(task) = tasks.pop() {
            work.charge()?;
            match task {
                Lookup::Find { from, name } => {
                    result = None;
                    match layers.get(from) {
                        Some(Layer::Relative(prefix)) => {
                            if !name.is_empty() {
                                let qualified = extend_name(prefix, &name, work)?;
                                result = select(&local.names, &qualified, work)?;
                            }
                            if result.is_none() {
                                tasks.push(Lookup::Find {
                                    from: from + 1,
                                    name,
                                });
                            }
                        }
                        Some(Layer::Imports(imports)) => tasks.push(Lookup::ResumeImports {
                            from: from + 1,
                            name,
                            remaining: imports,
                            selected: None,
                        }),
                        None => {
                            result = select(&local.names, &name, work)?;
                            if result.is_none() {
                                if let Some(visible) = scope.visible_resources {
                                    for uri in visible.get(request.uri).into_iter().flatten() {
                                        work.charge()?;
                                        if uri != request.uri
                                            && let Some(resource) = self.resources.get(uri)
                                            && let Some(target) =
                                                select(&resource.exports, &name, work)?
                                        {
                                            result = Some(target);
                                            break;
                                        }
                                    }
                                } else {
                                    result = select(&self.exports, &name, work)?;
                                }
                            }
                        }
                    }
                }
                Lookup::ResumeImports {
                    from,
                    name,
                    mut remaining,
                    mut selected,
                } => {
                    if let Some(candidate) = result.take() {
                        if selected
                            .as_ref()
                            .is_some_and(|previous| previous != &candidate)
                        {
                            tasks.push(Lookup::Find { from, name });
                            continue;
                        }
                        selected = Some(candidate);
                    }
                    let mut resolved = None;
                    while let Some((import, rest)) = remaining.split_first() {
                        work.charge()?;
                        remaining = rest;
                        resolved = import.resolve(&name, work)?;
                        if resolved.is_some() {
                            break;
                        }
                    }
                    if let Some(qualified) = resolved {
                        tasks.push(Lookup::ResumeImports {
                            from,
                            name,
                            remaining,
                            selected,
                        });
                        tasks.push(Lookup::Find {
                            from,
                            name: qualified,
                        });
                    } else if selected.is_some() {
                        result = selected;
                    } else {
                        tasks.push(Lookup::Find { from, name });
                    }
                }
            }
        }
        Ok(result.into_iter().collect())
    }
}
