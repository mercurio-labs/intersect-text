//! Language-neutral installation point for language-owned scoping policies.
//! This module implements no KerML/SysML name, namespace or import algorithm.
use crate::{grammar::Profile, package::Package};
use intersect_model::core::storage::ResolvedReferenceOccurrences;
use intersect_model::core::{
    query::QueryBudget,
    storage::{ModelRead, Query},
};
use intersect_model::definitions::{
    conversion::ConversionRegistry, datatypes::Datatype, scalars::Builtin, schema::Schema,
};
use serde_json::Value;
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
};

#[path = "linking_conformance.rs"]
mod conformance;
#[path = "linking_resource_scope.rs"]
mod resource_scope;
pub use resource_scope::XtextResourceScope;

/// Exact pending text reference; source coordinates retain the parser's meaning.
#[derive(Clone, Copy, Debug)]
pub struct ReferenceRequest<'a> {
    pub owner: &'a str,
    pub feature: &'a str,
    pub spelling: &'a str,
    pub target_class: &'a str,
    pub uri: &'a str,
    pub start: usize,
    pub end: usize,
}

impl<'a> From<&'a crate::Pending> for ReferenceRequest<'a> {
    fn from(reference: &'a crate::Pending) -> Self {
        Self {
            owner: &reference.owner,
            feature: &reference.field,
            spelling: &reference.spelling,
            target_class: &reference.target,
            uri: &reference.uri,
            start: reference.start,
            end: reference.end,
        }
    }
}

type ReferenceIndex<'a> = BTreeMap<&'a str, BTreeMap<&'a str, Vec<&'a crate::Pending>>>;

/// Borrowed lookup of successfully converted references from the parse stage.
/// Links already installed in the model do not change these observations.
pub struct AuthoredReferences<'a> {
    pending: &'a [crate::Pending],
    index: OnceCell<ReferenceIndex<'a>>,
}

impl<'a> AuthoredReferences<'a> {
    pub(crate) fn new(pending: &'a [crate::Pending]) -> Self {
        Self {
            pending,
            index: OnceCell::new(),
        }
    }

    /// Return active occurrences for one owner and feature in parser order.
    /// The optional value is the exact converted name for non-UTF-8 spellings.
    /// The first lookup charges once per parsed occurrence to build the index.
    pub fn for_feature<'view>(
        &'view self,
        owner: &str,
        feature: &str,
        work: &mut QueryBudget,
    ) -> Result<
        impl Iterator<Item = (ReferenceRequest<'a>, Option<&'a Value>)> + use<'a, 'view>,
        String,
    > {
        work.charge()?;
        if self.index.get().is_none() {
            work.charge_many(self.pending.len())?;
        }
        let index = self.index.get_or_init(|| {
            let mut index = ReferenceIndex::new();
            for reference in self.pending {
                if reference.active && reference.conversion_error.is_none() {
                    index
                        .entry(&reference.owner)
                        .or_default()
                        .entry(&reference.field)
                        .or_default()
                        .push(reference);
                }
            }
            index
        });
        let occurrences = index
            .get(owner)
            .and_then(|features| features.get(feature))
            .map(Vec::as_slice)
            .unwrap_or_default();
        work.charge_many(occurrences.len())?;
        Ok(occurrences
            .iter()
            .map(|&reference| (reference.into(), reference.exact_spelling.as_deref())))
    }
}

/// Read-only language policy. Validate exact schema/source contracts before use.
/// Return candidates in deterministic order; distinct paths to one visible object
/// must be deduplicated by the policy. The shared linker performs final type and
/// reference checks. Returning no candidates never invokes a global fallback.
/// Unknown semantics must return an error instead of fabricating a candidate.
pub trait ReferenceCandidates {
    /// The source-bound resource-set policy, when installed for the staged linker.
    fn xtext_resource_scope(&self) -> Option<&XtextResourceScope<'_>> {
        None
    }

    /// A freshly source-compiled scope selection, when required by the package.
    /// The shared worker invokes this verified selection directly; a legacy
    /// name provider cannot silently replace a source-authored binding.
    fn rcore_scopes(&self) -> Option<&crate::rcore_scopes::RcoreScopes<'_>> {
        None
    }
    /// Validate this actual borrowed definition before any parser/store work.
    fn validate_definition(
        &self,
        package: crate::package::TextPackageView<'_>,
    ) -> Result<(), String>;
    /// Compatibility entry point for callers retaining an ordinary package DTO.
    fn validate_package(&self, package: &Package) -> Result<(), String> {
        self.validate_definition(package.into())
    }
    fn candidates(
        &self,
        store: &dyn ModelRead,
        reference: &ReferenceRequest<'_>,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String>;

    /// Resolve a link using other authored references when needed.
    /// Existing policies retain their ordinary and exact-name entry points.
    fn candidates_with_authored_references(
        &self,
        store: &dyn ModelRead,
        reference: &ReferenceRequest<'_>,
        exact_name: Option<&Value>,
        _authored: &AuthoredReferences<'_>,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        if let Some(name) = exact_name {
            self.candidates_for_exact_name(store, reference, name, work)
        } else {
            self.candidates(store, reference, work)
        }
    }

    /// Resolve an exact converted name that has no UTF-8 spelling.
    /// `reference.spelling` retains the authored source for this request.
    fn candidates_for_exact_name(
        &self,
        _store: &dyn ModelRead,
        _reference: &ReferenceRequest<'_>,
        _name: &Value,
        _work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        Err("Installed reference scope does not accept isolated UTF-16 units".into())
    }
}

/// Transient caller-owned context; never serialized or retained in the parser.
/// Core charges one unit per reference and returned candidate. A policy charges
/// its own query/traversal work to this same budget, without refunds. This logical
/// budget does not qualify physical payload copies, arbitrary provider bodies,
/// cancellation, storage cursor work or the remaining S09 obligations.
pub struct LinkingContext<'a> {
    pub resolver: &'a dyn ReferenceCandidates,
    pub work: &'a mut QueryBudget,
}

/// Explicit adapter for the existing global unique-name lookup. Old APIs keep
/// their exact original path, without constructing this adapter or new budgets.
pub struct UniqueNames;
impl ReferenceCandidates for UniqueNames {
    fn validate_definition(
        &self,
        package: crate::package::TextPackageView<'_>,
    ) -> Result<(), String> {
        if package.semantics.scope != "unique_names" {
            return Err("UniqueNames requires the package's unique_names scope".into());
        }
        Ok(())
    }
    fn candidates(
        &self,
        store: &dyn ModelRead,
        reference: &ReferenceRequest<'_>,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        work.charge()?;
        store.query(Query::Value(
            "name",
            &Value::String(reference.spelling.to_owned()),
        ))
    }
    fn candidates_for_exact_name(
        &self,
        store: &dyn ModelRead,
        _reference: &ReferenceRequest<'_>,
        name: &Value,
        work: &mut QueryBudget,
    ) -> Result<Vec<String>, String> {
        work.charge()?;
        store.query(Query::Value("name", name))
    }
}

// One shared worker. Compatibility policy preserves its exact callback/fee order.
pub(crate) struct PendingCandidates {
    pub ids: Vec<String>,
    pub require_authored_target: bool,
}

pub(crate) trait PendingPolicy<S: crate::storage::ModelStore> {
    fn before_owner(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn candidates(
        &mut self,
        store: &S,
        request: &ReferenceRequest<'_>,
        owner: &str,
        exact_name: Option<&Value>,
        authored: &AuthoredReferences<'_>,
        allow_class_views: bool,
    ) -> Result<PendingCandidates, String>;
    fn before_candidate(&mut self) -> Result<(), String>;
    fn allows_class_views(&self) -> bool {
        false
    }
    fn setting_budget(&mut self) -> Option<&mut QueryBudget> {
        None
    }
}
pub(crate) struct LegacyPending<'a, 'b, 'sources> {
    context: Option<&'a mut LinkingContext<'b>>,
    sources: &'sources [crate::Source],
    profile: Profile,
    schema: &'sources Schema,
    nominal_names: Option<Vec<&'sources Datatype>>,
    index: Option<resource_scope::PreparedScope>,
}
impl<'a, 'b, 'sources> LegacyPending<'a, 'b, 'sources> {
    pub(crate) fn new(
        context: Option<&'a mut LinkingContext<'b>>,
        sources: &'sources [crate::Source],
        profile: Profile,
        schema: &'sources Schema,
    ) -> Self {
        Self {
            context,
            sources,
            profile,
            schema,
            nominal_names: None,
            index: None,
        }
    }

    fn unqualified_names(
        &mut self,
        store: &dyn ModelRead,
        name: &Value,
    ) -> Result<Vec<String>, String> {
        let mut ids = store.query(Query::Value("name", name))?;
        if name["kind"] == "utf16_string" && Builtin::EString.validate(name).is_err() {
            // The exact spelling can be parsed even when no nominal EString
            // feature in this runtime can hold it.
            return Ok(ids);
        }
        if self.profile == Profile::NativeV82 && !self.schema.datatypes.is_empty() {
            let bindings = self.nominal_names.get_or_insert_with(|| {
                self.schema
                    .classes
                    .values()
                    .filter_map(|class| class.features.get("name"))
                    .filter_map(|feature| {
                        crate::document::resource_index::nominal_text_type(self.schema, feature)
                    })
                    .map(|datatype| (datatype.declaration(), datatype))
                    .collect::<BTreeMap<_, _>>()
                    .into_values()
                    .collect()
            });
            if !bindings.is_empty() {
                let mut seen: BTreeSet<_> = ids.iter().cloned().collect();
                for datatype in bindings {
                    let value = serde_json::to_value(datatype.bind_value(name.clone())?)
                        .map_err(|error| error.to_string())?;
                    ids.extend(
                        store
                            .query(Query::Value("name", &value))?
                            .into_iter()
                            .filter(|id| seen.insert(id.clone())),
                    );
                }
            }
        }
        Ok(ids)
    }
}

impl<S: crate::storage::ModelStore> PendingPolicy<S> for LegacyPending<'_, '_, '_> {
    fn candidates(
        &mut self,
        store: &S,
        request: &ReferenceRequest<'_>,
        owner_class: &str,
        exact_name: Option<&Value>,
        authored: &AuthoredReferences<'_>,
        allow_class_views: bool,
    ) -> Result<PendingCandidates, String> {
        let (ids, require_authored_target) = if let Some(context) = self.context.as_deref_mut() {
            context.work.charge()?;
            if exact_name.is_none()
                && let Some(scopes) = context.resolver.rcore_scopes()
            {
                (scopes.candidates(store, request, context.work)?, true)
            } else if let Some(scope) = context.resolver.xtext_resource_scope() {
                if self.index.is_none() {
                    self.index = Some(scope.prepare(store, self.sources, context.work)?);
                }
                let ids = self
                    .index
                    .as_ref()
                    .ok_or("Missing prepared Xtext resource scope")?
                    .candidates(
                        scope,
                        request,
                        owner_class,
                        exact_name,
                        allow_class_views,
                        context.work,
                    )?;
                (ids, false)
            } else {
                (
                    context.resolver.candidates_with_authored_references(
                        store,
                        request,
                        exact_name,
                        authored,
                        context.work,
                    )?,
                    true,
                )
            }
        } else if let Some(name) = exact_name {
            (self.unqualified_names(store, name)?, false)
        } else if self.profile == Profile::NativeV82 && request.spelling.is_empty() {
            (Vec::new(), false)
        } else {
            let ids = self.unqualified_names(store, &Value::String(request.spelling.to_owned()))?;
            (ids, self.profile != Profile::NativeV82)
        };
        Ok(PendingCandidates {
            ids,
            require_authored_target,
        })
    }
    fn before_candidate(&mut self) -> Result<(), String> {
        if let Some(context) = self.context.as_deref_mut() {
            context.work.charge()?;
        }
        Ok(())
    }
    fn allows_class_views(&self) -> bool {
        self.profile == Profile::NativeV82
            && self
                .context
                .as_ref()
                .is_none_or(|context| context.resolver.xtext_resource_scope().is_some())
    }
    fn setting_budget(&mut self) -> Option<&mut QueryBudget> {
        self.context
            .as_deref_mut()
            .map(|context| &mut *context.work)
    }
}
pub(crate) struct PendingLinkOptions {
    pub reuse_metadata: bool,
    pub preserve_occurrences: bool,
}

pub(crate) fn link_pending<S: crate::storage::ModelStore, P: PendingPolicy<S>>(
    schema: &intersect_model::definitions::schema::Schema,
    pending: Vec<crate::Pending>,
    store: &mut S,
    policy: &mut P,
    output: &mut crate::StoredEvaluation,
    options: PendingLinkOptions,
    computed: Option<ComputedReferences<'_, '_>>,
) -> Result<ResolvedReferenceOccurrences, String> {
    let allow_class_views = options.preserve_occurrences && policy.allows_class_views();
    let mut access = OrdinaryPendingAccess {
        store,
        policy,
        computed,
        occurrence_schema: options.preserve_occurrences.then_some(schema),
        allow_class_views,
        occurrences: ResolvedReferenceOccurrences::default(),
    };
    link_pending_with_access(schema, pending, &mut access, output, options.reuse_metadata)?;
    Ok(access.occurrences)
}

pub(crate) struct ComputedReferences<'a, 'sources> {
    pub settings: &'a crate::setting::TextSettings<'a>,
    pub conversions: Option<&'a ConversionRegistry<'a>>,
    pub budgets: BTreeMap<&'sources str, QueryBudget>,
}

// The scheduling/decision body below is shared, including duplicates, diagnostics
// and output order. The specialized adapter cannot masquerade as ModelStore.
pub(crate) trait PendingAccess {
    fn before_owner(&mut self) -> Result<(), String>;
    fn class(&mut self, object: &str) -> Result<Option<String>, String>;
    fn candidates(
        &mut self,
        request: &ReferenceRequest<'_>,
        actual: &str,
        exact_name: Option<&Value>,
        authored: &AuthoredReferences<'_>,
        allow_class_views: bool,
    ) -> Result<PendingCandidates, String>;
    fn before_candidate(&mut self) -> Result<(), String>;
    fn candidate_view(
        &mut self,
        _: &crate::Pending,
        _: &str,
        _: &str,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn record_view(&mut self, _: &crate::Pending, _: &str, _: String) {}
    fn resolve(
        &mut self,
        pending: &crate::Pending,
        actual: &str,
        target: &str,
    ) -> Result<(), String>;
}
struct OrdinaryPendingAccess<
    'a,
    'services,
    'sources,
    S: crate::storage::ModelStore,
    P: PendingPolicy<S>,
> {
    store: &'a mut S,
    policy: &'a mut P,
    computed: Option<ComputedReferences<'services, 'sources>>,
    occurrence_schema: Option<&'a Schema>,
    allow_class_views: bool,
    occurrences: ResolvedReferenceOccurrences,
}
impl<S: crate::storage::ModelStore, P: PendingPolicy<S>> PendingAccess
    for OrdinaryPendingAccess<'_, '_, '_, S, P>
{
    fn before_owner(&mut self) -> Result<(), String> {
        self.policy.before_owner()
    }
    fn class(&mut self, object: &str) -> Result<Option<String>, String> {
        self.store.class(object)
    }
    fn candidates(
        &mut self,
        request: &ReferenceRequest<'_>,
        actual: &str,
        exact_name: Option<&Value>,
        authored: &AuthoredReferences<'_>,
        allow_class_views: bool,
    ) -> Result<PendingCandidates, String> {
        self.policy.candidates(
            self.store,
            request,
            actual,
            exact_name,
            authored,
            self.allow_class_views && allow_class_views,
        )
    }
    fn before_candidate(&mut self) -> Result<(), String> {
        self.policy.before_candidate()
    }
    fn candidate_view(
        &mut self,
        reference: &crate::Pending,
        owner: &str,
        actual: &str,
    ) -> Result<Option<String>, String> {
        if self.allow_class_views
            && reference.computed.is_none()
            && let Some(schema) = self.occurrence_schema
        {
            return generic_reference_view(schema, owner, &reference.field, actual);
        }
        Ok(None)
    }
    fn record_view(&mut self, pending: &crate::Pending, target: &str, raw: String) {
        self.occurrences.record_reference_view(
            pending.owner.to_string(),
            pending.field.to_string(),
            pending.index.unwrap_or(0),
            target.to_owned(),
            raw,
        );
    }
    fn resolve(
        &mut self,
        pending: &crate::Pending,
        actual: &str,
        target: &str,
    ) -> Result<(), String> {
        if let Some(assignment) = pending.computed {
            let computed = self
                .computed
                .as_mut()
                .ok_or("Missing computed reference settings")?;
            let budget = computed
                .budgets
                .get_mut(pending.uri.as_ref())
                .ok_or("Missing computed reference work budget")?;
            let edit = assignment.resolved_edit(target.to_owned());
            let Some(caller) = self.policy.setting_budget() else {
                return computed.settings.apply(
                    self.store,
                    &pending.owner,
                    (actual, &pending.field),
                    edit,
                    budget,
                    computed.conversions,
                );
            };
            // The resource and the installed linking policy both bound the edit.
            let mut work = QueryBudget::new(budget.remaining().min(caller.remaining()));
            let result = computed.settings.apply(
                self.store,
                &pending.owner,
                (actual, &pending.field),
                edit,
                &mut work,
                computed.conversions,
            );
            budget.charge_many(work.reads)?;
            caller.charge_many(work.reads)?;
            return result;
        }
        self.store
            .resolve_reference(&pending.owner, &pending.field, pending.index, target)?;
        if let Some(index) = pending.index
            && let Some(schema) = self.occurrence_schema
        {
            let member = schema.effective_feature(actual, &pending.field)?;
            if member.feature.reference && !member.feature.containment && member.feature.unique {
                self.occurrences
                    .record(&pending.owner, &pending.field, index, target);
            }
        }
        Ok(())
    }
}

fn generic_reference_view(
    schema: &Schema,
    owner: &str,
    name: &str,
    class: &str,
) -> Result<Option<String>, String> {
    if schema.instantiations.is_empty() {
        return Ok(None);
    }
    let field = schema.effective_feature(owner, name)?.feature;
    if !field.reference || field.containment {
        return Ok(None);
    }
    let Some(raw) =
        crate::grammar::assignment_class_view(schema, Profile::NativeV82, class, &field.target)
    else {
        return Ok(None);
    };
    Ok(schema
        .reference_conforms_with_class_view(owner, name, class, raw)?
        .then(|| raw.to_owned()))
}

#[derive(Default)]
pub(crate) struct ComputedReferenceOrdinals<'a>(BTreeMap<(&'a str, &'a str), usize>);

impl<'a> ComputedReferenceOrdinals<'a> {
    pub(crate) fn index(&mut self, reference: &'a crate::Pending) -> Option<usize> {
        if reference.computed == Some(crate::setting::ReferenceAssignment::Append) {
            let next = self
                .0
                .entry((&reference.owner, &reference.field))
                .or_default();
            let ordinal = *next;
            *next += 1;
            Some(ordinal)
        } else {
            reference.index
        }
    }
}

pub(crate) fn link_pending_with_access<A: PendingAccess>(
    schema: &intersect_model::definitions::schema::Schema,
    pending: Vec<crate::Pending>,
    access: &mut A,
    output: &mut crate::StoredEvaluation,
    reuse_metadata: bool,
) -> Result<(), String> {
    let mut metadata = reuse_metadata.then(|| conformance::ConformanceCache::new(schema));
    let authored = AuthoredReferences::new(&pending);
    let mut computed_ordinals = ComputedReferenceOrdinals::default();
    for reference in pending.iter().filter(|reference| reference.active) {
        access.before_owner()?;
        let ordinal = computed_ordinals.index(reference);
        let unresolved_at = |output: &mut crate::StoredEvaluation, message: String| {
            output.diagnostics.push(crate::Diagnostic::new(
                &reference.uri,
                reference.start,
                reference.end,
                message,
            ));
            if reference.computed.is_some() || reference.exact_spelling.is_some() {
                let mut occurrence = crate::UnresolvedReference::from(reference);
                occurrence.index = ordinal;
                output.unresolved_references.push(occurrence);
            }
        };
        if let Some(error) = &reference.conversion_error {
            unresolved_at(output, format!("Invalid reference spelling: {error}"));
            continue;
        }
        let mut targets = Vec::new();
        let mut unresolved = None;
        let owner_class = access
            .class(&reference.owner)?
            .ok_or("Missing reference owner")?;
        let candidates = access.candidates(
            &reference.into(),
            &owner_class,
            reference.exact_spelling.as_deref(),
            &authored,
            reference.computed.is_none(),
        )?;
        for id in candidates.ids {
            access.before_candidate()?;
            let class = access.class(&id)?.ok_or("Missing indexed name target")?;
            // The built-in Xtext lookup uses the model feature's type. Custom
            // policies can still rely on the authored cross-reference target.
            let matches_target = !candidates.require_authored_target
                || match &mut metadata {
                    Some(cache) => cache.class_matches(&class, &reference.target),
                    None => schema.conforms(&class, &reference.target),
                };
            if matches_target {
                let conforms = match &mut metadata {
                    Some(cache) => cache.reference_matches(&owner_class, &reference.field, &class),
                    None => schema.reference_conforms(&owner_class, &reference.field, &class),
                };
                match conforms {
                    Ok(true) => targets.push((id, None)),
                    Ok(false) => match access.candidate_view(reference, &owner_class, &class) {
                        Ok(Some(raw)) => targets.push((id, Some(raw))),
                        Ok(None) => {}
                        Err(message) => unresolved = Some(message),
                    },
                    Err(message) => unresolved = Some(message),
                }
            }
        }
        if let Some(message) = unresolved {
            unresolved_at(output, message);
            continue;
        }
        if targets.len() != 1 {
            unresolved_at(
                output,
                format!(
                    "{} reference '{}' ({})",
                    if targets.is_empty() {
                        "Unresolved"
                    } else {
                        "Ambiguous"
                    },
                    reference.spelling,
                    reference.target
                ),
            );
            continue;
        }
        let (target, raw) = targets.pop().ok_or("Missing chosen link target")?;
        access.resolve(reference, &owner_class, &target)?;
        if let Some(raw) = raw {
            access.record_view(reference, &target, raw);
        }
        output.references.push(crate::Reference {
            uri: reference.uri.to_string(),
            start: reference.start,
            end: reference.end,
            target,
        });
    }
    Ok(())
}
