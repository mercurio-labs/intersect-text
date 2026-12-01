//! Native Xtext metamodel inference. Handwritten language algorithms consume the
//! shared source-bound syntax tree and materialize through the Rcore compiler.
use crate::compiler;
use crate::grammar;
use crate::grammar::SourceLimits;
use crate::grammar::syntax;
use crate::grammar::syntax::Element;
use crate::grammar::syntax::ElementKind;
use crate::grammar::syntax::Located;
use crate::grammar::syntax::RuleKind;
use crate::grammar::syntax::Syntax;
use intersect_model::definitions::bundle::DefinitionBundle;
use intersect_model::definitions::bundle::DefinitionSource;
use intersect_model::definitions::bundle::SourceId;
use intersect_model::definitions::bundle::SourceKind;
use intersect_model::definitions::bundle::SourceSpan;
use intersect_model::definitions::conversion::ConversionRegistry;
use intersect_model::definitions::declarations::DeclarationCollection;
use intersect_model::definitions::ecore::{ECORE, ImportError, ObservedImportError, ParseLimits};
use intersect_model::definitions::generic_types::Type;
use intersect_model::definitions::model_definition::{
    CompiledStructure, PhysicalInputCapture, StructureSelection,
};
use intersect_model::definitions::resources::ResourceSet;
use intersect_model::definitions::schema::Diagnostic;
use intersect_model::definitions::schema::DiagnosticOrigin;
use intersect_model::definitions::schema::Schema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[path = "inference_emit.rs"]
mod emit;
#[path = "inference_fragments.rs"]
mod fragments;
#[path = "inference_generic_imports.rs"]
mod generic_imports;
#[path = "hidden_policy.rs"]
mod hidden_policy;
#[path = "inference_linking_diagnostics.rs"]
mod linking_diagnostics;
use linking_diagnostics::{ClassifierLookupFailure, MetamodelAdmissionDiagnostics};
#[path = "ordinary.rs"]
pub mod ordinary;
#[path = "parameter_program.rs"]
pub(crate) mod parameter_program;
#[path = "inference_parameters.rs"]
mod parameters;
pub(crate) use parameter_program::{
    called_default_parameter_entries, default_parameter_calls, non_default_call_keywords,
};
#[path = "inference_providers.rs"]
pub mod providers;
#[path = "inference_sources.rs"]
mod sources;
#[path = "inference_unordered.rs"]
mod unordered;

type Result<T> = std::result::Result<T, Diagnostic>;
type AdmissionResult<T> = std::result::Result<T, grammar::SourceAdmissionFailure>;
type SourceInferenceResult<T> = std::result::Result<T, RejectedInference>;

struct RejectedInference {
    report: grammar::SourceAdmissionFailure,
    declarations: Option<PreparedInference>,
}

impl From<grammar::SourceAdmissionFailure> for RejectedInference {
    fn from(report: grammar::SourceAdmissionFailure) -> Self {
        Self {
            report,
            declarations: None,
        }
    }
}

impl From<Diagnostic> for RejectedInference {
    fn from(error: Diagnostic) -> Self {
        Self::from(grammar::SourceAdmissionFailure::from(error))
    }
}

pub(crate) fn prepare_deferred_opaque_schema(
    selection: StructureSelection<'_>,
    conversions: Option<&ConversionRegistry<'_>>,
    limits: ParseLimits,
) -> std::result::Result<Schema, ImportError> {
    CompiledStructure::prepare_with_deferred_opaque_attributes(
        selection,
        DeclarationCollection::None,
        PhysicalInputCapture::None,
        conversions,
        limits,
    )
    .map(CompiledStructure::into_schema)
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TypeId {
    pub namespace: String,
    pub name: String,
}
impl TypeId {
    fn builtin(name: &str) -> Self {
        Self {
            namespace: ECORE.into(),
            name: name.into(),
        }
    }
    pub fn identity(&self) -> String {
        format!("{}#//{}", self.namespace, self.name)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Origin {
    pub kind: String,
    pub span: SourceSpan,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Feature {
    pub name: String,
    pub target: TypeId,
    pub reference: bool,
    pub containment: bool,
    pub many: bool,
    pub unique: bool,
    pub origins: Vec<Origin>,
}
impl Feature {
    fn same_shape(&self, other: &Self) -> bool {
        self.target == other.target && self.same_configuration(other)
    }
    fn same_configuration(&self, other: &Self) -> bool {
        self.name == other.name
            && self.reference == other.reference
            && self.containment == other.containment
            && self.many == other.many
            && self.unique == other.unique
    }
    fn add_origins(&mut self, origins: Vec<Origin>) {
        for origin in origins {
            if !self.origins.contains(&origin) {
                self.origins.push(origin);
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Literal {
    pub name: String,
    pub literal: String,
    pub value: i32,
    pub origins: Vec<Origin>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ClassifierKind {
    Class,
    Enumeration,
    Datatype,
}
#[derive(Clone, Debug, Serialize)]
pub struct Classifier {
    pub id: TypeId,
    pub kind: ClassifierKind,
    pub parents: Vec<TypeId>,
    pub features: Vec<Feature>,
    pub literals: Vec<Literal>,
    /// Explicit TypeRefs and action refs, corresponding to upstream source adapters.
    pub origins: Vec<Origin>,
    /// All introducing rule/name declarations, including implicit return types.
    pub declarations: Vec<SourceSpan>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Metamodel {
    pub name: String,
    pub namespace: String,
    pub alias: Option<String>,
    pub classifiers: Vec<Classifier>,
}
#[derive(Clone, Debug, Serialize)]
pub struct GeneratedOrigin {
    pub generated: SourceSpan,
    pub original: Vec<SourceSpan>,
}
/// Source-bound return classification, separate from executable grammar DTOs.
#[derive(Clone, Debug, Serialize)]
pub struct RuleBinding {
    /// Declaration positions are identities even when authored names repeat.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<Located<String>>,
    pub grammar: String,
    pub declaration: SourceSpan,
    pub kind: RuleKind,
    /// No return classifier exists for a wildcard parser fragment.
    pub target: Option<TypeId>,
    pub wildcard: bool,
    pub implicit: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct GrammarInference {
    #[serde(skip)]
    parameterized: bool,
    #[serde(skip)]
    final_rules: BTreeSet<String>,
    pub source: SourceId,
    pub name: String,
    pub metamodels: Vec<Metamodel>,
    pub generated_sources: Vec<DefinitionSource>,
    #[serde(skip)]
    generated_origins: Vec<GeneratedOrigin>,
    pub rules: BTreeMap<String, RuleBinding>,
    #[serde(skip)]
    scope: InferenceScope,
    #[serde(skip)]
    unordered_rules: BTreeSet<String>,
}
/// Additional correspondence to a sealed inherited feature, without rewriting it.
#[derive(Clone, Debug, Serialize)]
pub struct InheritedOrigin {
    pub declaration: intersect_model::definitions::resources::DeclarationId,
    pub origin: Origin,
}
/// Complete inferred definitions, not an executable grammar or provider registry.
#[derive(Clone, Debug, Serialize)]
pub struct InferredMetamodels {
    pub original: DefinitionSource,
    pub metamodels: Vec<Metamodel>,
    pub generated_sources: Vec<DefinitionSource>,
    pub origins: Vec<GeneratedOrigin>,
    pub bundle: DefinitionBundle,
    pub entry_source: SourceId,
    pub namespace: String,
    pub schema: Schema,
    pub materialized_types: Vec<intersect_model::definitions::generic_types::RuntimeType>,
    pub grammars: Vec<GrammarInference>,
    pub effective_rules: BTreeMap<String, RuleBinding>,
    pub inherited_origins: Vec<InheritedOrigin>,
    #[serde(skip)]
    diagnostic_origins: Vec<GeneratedOrigin>,
    #[serde(skip)]
    has_generic_imports: bool,
}
// A declaration library has no structural selection. It carries the same
// source-bound classifications into its child without a fabricated Schema.
struct LibraryInference {
    recovered_headers: BTreeSet<(SourceId, usize)>,
    source: SourceId,
    bundle: DefinitionBundle,
    grammars: Vec<GrammarInference>,
    effective_rules: BTreeMap<String, RuleBinding>,
    classifiers: BTreeMap<TypeId, Info>,
    imports: Vec<Schema>,
    generic_schemas: Vec<usize>,
}
enum PreparedInference {
    Model(Box<InferredMetamodels>),
    Library(Box<LibraryInference>),
}
impl PreparedInference {
    fn recovered_headers(&self) -> Option<&BTreeSet<(SourceId, usize)>> {
        match self {
            Self::Model(_) => None,
            Self::Library(library) => Some(&library.recovered_headers),
        }
    }
    fn model(&self) -> Option<&InferredMetamodels> {
        match self {
            Self::Model(model) => Some(model),
            Self::Library(_) => None,
        }
    }
    fn grammars(&self) -> &[GrammarInference] {
        match self {
            Self::Model(model) => &model.grammars,
            Self::Library(library) => &library.grammars,
        }
    }
    fn bundle(&self) -> &DefinitionBundle {
        match self {
            Self::Model(model) => &model.bundle,
            Self::Library(library) => &library.bundle,
        }
    }
    fn effective_rules(&self) -> &BTreeMap<String, RuleBinding> {
        match self {
            Self::Model(model) => &model.effective_rules,
            Self::Library(library) => &library.effective_rules,
        }
    }
    fn inherited_origins(&self) -> &[InheritedOrigin] {
        match self {
            Self::Model(model) => &model.inherited_origins,
            Self::Library(_) => &[],
        }
    }
    fn into_model(self) -> Result<InferredMetamodels> {
        match self {
            Self::Model(model) => Ok(*model),
            Self::Library(library) => Err(Diagnostic::at_source(
                &library.source,
                0,
                1,
                "Selected grammar is a declaration library; a generated model context is required",
            )),
        }
    }
}
#[derive(Clone, Copy)]
struct Location {
    package: usize,
    classifier: usize,
}
#[derive(Clone)]
struct Info {
    kind: ClassifierKind,
    generated: Option<Location>,
    imported: Option<(usize, String)>,
}
#[derive(Clone, Debug)]
struct InferenceScope {
    source: SourceId,
    aliases: BTreeMap<String, Vec<String>>,
    rules: BTreeMap<String, RuleBinding>,
    fragments: BTreeMap<String, Element>,
    referenced_ecore: bool,
    explicit_parser_calls: bool,
}
// A schema storage key is never an authored classifier name. Resolve only an
// exact retained declaration through the existing source resolver. This is a
// synchronous reconstruction tail, not a cooperative allocation claim.
fn source_datatype_identity(
    bundle: &DefinitionBundle,
    declaration: &intersect_model::definitions::resources::DeclarationId,
    expected_name: &str,
    limits: SourceLimits,
) -> std::result::Result<TypeId, String> {
    let standard = compiler::standard_datatype_source();
    let standard_bundle;
    let selected = if declaration.source == standard.id {
        standard_bundle = DefinitionBundle {
            version: 1,
            sources: vec![standard.clone()],
            namespaces: vec![],
        };
        &standard_bundle
    } else {
        bundle
    };
    let resources = ResourceSet::new_with_limits(
        selected,
        intersect_model::definitions::ecore::ParseLimits {
            source_bytes: limits.source_bytes,
        },
    )
    .map_err(|error| error.to_string())?;
    let node = resources.node(declaration)?;
    if node.name.local != "eClassifiers"
        || !node.attributes.iter().any(|attribute| {
            attribute.type_name.as_ref().is_some_and(|kind| {
                kind.namespace.as_deref() == Some(ECORE) && kind.local == "EDataType"
            })
        })
    {
        return Err("Feature datatype declaration is not an exact EDataType".into());
    }
    let name = node
        .attributes
        .iter()
        .find(|attribute| attribute.name.namespace.is_none() && attribute.name.local == "name")
        .ok_or("Feature datatype declaration has no name")?;
    if name.value != expected_name {
        return Err("Feature datatype name differs from its source declaration".into());
    }
    let mut owner: Option<(&str, usize)> = None;
    for (namespace, package) in resources.packages(&declaration.source)? {
        if declaration.path.len() <= package.path.len()
            || !declaration.path.starts_with(&package.path)
        {
            continue;
        }
        match owner {
            Some((_, depth)) if depth > package.path.len() => {}
            Some((prior, depth)) if depth == package.path.len() && prior != namespace => {
                return Err("Feature datatype has ambiguous containing package identity".into());
            }
            _ => owner = Some((namespace, package.path.len())),
        }
    }
    let (namespace, _) = owner.ok_or("Feature datatype has no retained containing package")?;
    Ok(TypeId {
        namespace: namespace.into(),
        name: name.value.clone(),
    })
}

struct Engine<'a> {
    recovered_headers: &'a BTreeSet<usize>,
    syntax: &'a Syntax,
    qualified_calls: BTreeSet<String>,
    source: &'a DefinitionSource,
    bundle: &'a DefinitionBundle,
    limits: SourceLimits,
    context: String,
    packages: Vec<Metamodel>,
    aliases: BTreeMap<String, Vec<String>>,
    types: BTreeMap<TypeId, Info>,
    rules: BTreeMap<String, TypeId>,
    imports: Vec<Schema>,
    skeleton: Option<Schema>,
    inherited: Option<&'a PreparedInference>,
    inherited_origins: Vec<InheritedOrigin>,
    fragment_scope: Option<InferenceScope>,
    active_fragments: BTreeSet<(SourceId, String)>,
    conversions: Option<&'a intersect_model::definitions::conversion::ConversionRegistry<'a>>,
    materialized_imports: Option<&'a Schema>,
    infer_generic_imports: bool,
    generic_schemas: Vec<usize>,
    contextual_first_rule: bool,
    scoped_terminal_returns: bool,
    local_metamodel_aliases: bool,
    scoped_hidden_tokens: bool,
    durable_documents: bool,
    imported_assignment_compatibility: bool,
    imported_action_current_types: bool,
    coalesce_generated_features: bool,
    explicit_parser_calls: bool,
    unordered_groups: bool,
    alias_feature_diagnostics: Option<Vec<Diagnostic>>,
}
impl<'a> Engine<'a> {
    fn error(&self, message: impl Into<String>) -> Diagnostic {
        Diagnostic::new(
            &self.source.id.uri,
            self.syntax.start,
            self.syntax.end,
            message,
        )
        .with_context(&self.source.id)
    }
    fn at<T>(&self, node: &Located<T>, message: impl Into<String>) -> Diagnostic {
        Diagnostic::from_span(self.span(node), message)
    }
    fn span<T>(&self, node: &Located<T>) -> SourceSpan {
        SourceSpan {
            source: self.current_source().clone(),
            start: node.start,
            end: node.end,
        }
    }
    fn origin<T>(&self, node: &Located<T>, kind: &str) -> Origin {
        Origin {
            kind: kind.into(),
            span: self.span(node),
        }
    }
    fn record(&self, id: &TypeId) -> Option<&Classifier> {
        let location = self.types.get(id)?.generated?;
        self.packages
            .get(location.package)?
            .classifiers
            .get(location.classifier)
    }
    fn record_mut(&mut self, id: &TypeId) -> Option<&mut Classifier> {
        let location = self.types.get(id)?.generated?;
        self.packages
            .get_mut(location.package)?
            .classifiers
            .get_mut(location.classifier)
    }
    fn class(&self, id: &TypeId) -> bool {
        id == &TypeId::builtin("EObject")
            || self
                .types
                .get(id)
                .is_some_and(|info| info.kind == ClassifierKind::Class)
    }
    fn default_namespace(&self) -> Result<String> {
        let candidates = self
            .packages
            .iter()
            .filter(|p| p.alias.is_none())
            .collect::<Vec<_>>();
        if candidates.is_empty() && self.packages.is_empty() {
            if let [namespace] = self.default_classifier_namespaces() {
                return Ok(namespace.clone());
            }
            return Err(self.error("Imported implicit returns require one unaliased metamodel"));
        }
        if candidates.len() != 1 {
            return Err(self.error("Inference requires one unaliased generated package"));
        }
        Ok(candidates[0].namespace.clone())
    }
    fn default_classifier_namespaces(&self) -> &[String] {
        self.current_aliases()
            .get("")
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    fn existing_default_classifier(&self, name: &Located<String>) -> Result<Option<TypeId>> {
        let mut candidates = self
            .default_classifier_namespaces()
            .iter()
            .map(|namespace| TypeId {
                namespace: namespace.clone(),
                name: name.value.clone(),
            })
            .filter(|id| self.types.contains_key(id));
        let first = candidates.next();
        if candidates.next().is_some() {
            return Err(self.at(name, format!("Ambiguous classifier {}", name.value)));
        }
        Ok(first)
    }

    fn resolve<T>(
        &mut self,
        name: &Located<String>,
        create: Option<ClassifierKind>,
        declaration: &Located<T>,
    ) -> Result<TypeId> {
        let id = match self.resolve_type_id(name) {
            Err(error @ ClassifierLookupFailure::MissingAlias(_))
                if self.alias_feature_diagnostics.is_some() =>
            {
                self.alias_fallback_type(name)
                    .ok_or_else(|| error.diagnostic(name))?
            }
            result => result.map_err(|error| error.diagnostic(name))?,
        };
        self.bind_type(id, create, name, declaration)
    }

    fn resolve_type_id(
        &self,
        name: &Located<String>,
    ) -> std::result::Result<TypeId, ClassifierLookupFailure> {
        let qualified = name.value.split_once("::");
        let (namespaces, local) = if let Some((alias, local)) = qualified {
            let alias = if self.local_metamodel_aliases {
                alias
            } else {
                alias.strip_prefix('^').unwrap_or(alias)
            };
            (
                self.current_aliases().get(alias).cloned().ok_or_else(|| {
                    let mut span = self.span(name);
                    if self.local_metamodel_aliases {
                        span.end = span.start + alias.len();
                    }
                    if self.explicit_parser_calls {
                        ClassifierLookupFailure::MissingAlias(span)
                    } else {
                        Diagnostic::from_span(span, format!("Unknown metamodel alias {alias}"))
                            .into()
                    }
                })?,
                local,
            )
        } else if self.local_metamodel_aliases {
            if let Some(id) = self.existing_default_classifier(name)? {
                return Ok(id);
            }
            let namespace = self
                .default_namespace()
                .map_err(|error| self.at(name, error.message))?;
            (vec![namespace], name.value.as_str())
        } else {
            let found = self
                .types
                .keys()
                .filter(|id| {
                    id.name == name.value
                        && self
                            .current_aliases()
                            .values()
                            .flatten()
                            .any(|uri| uri == &id.namespace)
                })
                .cloned()
                .collect::<Vec<_>>();
            if found.len() > 1 {
                return Err(self
                    .at(name, format!("Ambiguous classifier {}", name.value))
                    .into());
            }
            if let Some(id) = found.first() {
                return Ok(id.clone());
            }
            (vec![self.default_namespace()?], name.value.as_str())
        };
        if namespaces.is_empty() {
            return Err(ClassifierLookupFailure::MissingPackage(self.span(name)));
        }
        let candidates = namespaces
            .iter()
            .map(|namespace| TypeId {
                namespace: namespace.clone(),
                name: local.into(),
            })
            .filter(|id| self.types.contains_key(id))
            .collect::<Vec<_>>();
        let id = match candidates.as_slice() {
            [id] => id.clone(),
            [] => {
                let generated = namespaces
                    .iter()
                    .filter(|namespace| self.packages.iter().any(|p| &p.namespace == *namespace))
                    .collect::<Vec<_>>();
                let namespace = match generated.as_slice() {
                    [namespace] => (*namespace).clone(),
                    [] if self.explicit_parser_calls && qualified.is_some() => {
                        return Err(ClassifierLookupFailure::MissingImported(
                            self.classifier_span(name, local),
                        ));
                    }
                    _ => {
                        return Err(self
                            .at(name, "Unknown or ambiguous generated metamodel alias")
                            .into());
                    }
                };
                TypeId {
                    namespace,
                    name: local.into(),
                }
            }
            _ => return Err(self.at(name, "Ambiguous metamodel alias classifier").into()),
        };
        Ok(id)
    }
    fn bind_type<T>(
        &mut self,
        id: TypeId,
        create: Option<ClassifierKind>,
        name: &Located<String>,
        declaration: &Located<T>,
    ) -> Result<TypeId> {
        if self.types.contains_key(&id) {
            self.require_kind(&id, create, name)?;
            self.add_declaration(&id, name, declaration);
            return Ok(id);
        }
        let kind =
            create.ok_or_else(|| self.at(name, format!("Unknown classifier {}", id.identity())))?;
        let package = self
            .packages
            .iter()
            .position(|p| p.namespace == id.namespace)
            .ok_or_else(|| self.at(name, "Cannot add a classifier to an imported package"))?;
        if kind == ClassifierKind::Datatype {
            return Err(self.at(name, "Pinned Xtext cannot create a new terminal datatype"));
        }
        if self.types.len() >= 16_384 {
            return Err(self.at(name, "Inferred classifier budget exceeded"));
        }
        let classifier = self.packages[package].classifiers.len();
        self.packages[package].classifiers.push(Classifier {
            id: id.clone(),
            kind,
            parents: vec![],
            features: vec![],
            literals: vec![],
            origins: vec![],
            declarations: vec![],
        });
        self.types.insert(
            id.clone(),
            Info {
                kind,
                generated: Some(Location {
                    package,
                    classifier,
                }),
                imported: None,
            },
        );
        self.add_declaration(&id, name, declaration);
        Ok(id)
    }
    fn require_kind<T>(
        &self,
        id: &TypeId,
        kind: Option<ClassifierKind>,
        node: &Located<T>,
    ) -> Result<()> {
        if let Some(kind) = kind {
            let actual = self
                .types
                .get(id)
                .ok_or_else(|| self.at(node, "Missing classifier input"))?
                .kind;
            if actual != kind
                && !(kind == ClassifierKind::Datatype && actual == ClassifierKind::Enumeration)
            {
                return Err(self.at(
                    node,
                    format!("Incompatible classifier category for {}", id.identity()),
                ));
            }
        }
        Ok(())
    }
    fn add_declaration<T>(
        &mut self,
        id: &TypeId,
        name: &Located<String>,
        declaration: &Located<T>,
    ) {
        let source = self.span(declaration);
        // Implicit rule names have no upstream TypeRef adapter; keep their origin
        // in the independent declaration correspondence instead.
        let explicit = name.start != declaration.start || name.end != declaration.end;
        let origin = self.origin(name, "TypeRef");
        if let Some(record) = self.record_mut(id) {
            if !record.declarations.contains(&source) {
                record.declarations.push(source);
            }
            if explicit && !record.origins.contains(&origin) {
                record.origins.push(origin);
            }
        }
    }
    fn standard_classifiers() -> std::result::Result<BTreeMap<TypeId, Info>, ImportError> {
        let document = intersect_model::definitions::ecore::Document::parse(
            compiler::standard_datatype_source(),
        )?;
        let mut types = BTreeMap::new();
        for node in &document.root.children {
            if node.name.local != "eClassifiers" {
                continue;
            }
            let Some(name) = node
                .attributes
                .iter()
                .find(|a| a.name.namespace.is_none() && a.name.local == "name")
            else {
                continue;
            };
            let category = node
                .attributes
                .iter()
                .find_map(|a| a.type_name.as_ref())
                .map(|n| n.local.as_str());
            let kind = match category {
                Some("EClass") => ClassifierKind::Class,
                Some("EEnum") => ClassifierKind::Enumeration,
                _ => ClassifierKind::Datatype,
            };
            types.insert(
                TypeId::builtin(&name.value),
                Info {
                    kind,
                    generated: None,
                    imported: None,
                },
            );
        }
        Ok(types)
    }
    fn initialize(&mut self) -> Result<MetamodelAdmissionDiagnostics> {
        let resources = ResourceSet::new_with_limits(
            self.bundle,
            intersect_model::definitions::ecore::ParseLimits {
                source_bytes: self.limits.source_bytes,
            },
        )
        .map_err(|e| self.error(e.to_string()))?;
        let mut reachable = BTreeSet::new();
        let mut pending = self.source.dependencies.clone();
        if let Some(parent) = self.inherited {
            pending.extend(
                parent
                    .grammars()
                    .iter()
                    .flat_map(|g| g.generated_sources.iter().map(|s| s.id.clone())),
            );
            if let Some(model) = parent.model() {
                let schema = model.schema.clone();
                if model.has_generic_imports {
                    self.register_generic_schema(schema)?;
                } else {
                    let index = self.imports.len();
                    for (key, declaration) in &schema.declarations {
                        let kind = if schema.classes.contains_key(key) {
                            ClassifierKind::Class
                        } else if schema.enumerations.contains_key(key) {
                            ClassifierKind::Enumeration
                        } else {
                            ClassifierKind::Datatype
                        };
                        self.types.insert(
                            TypeId {
                                namespace: declaration.namespace.clone(),
                                name: declaration.name.clone(),
                            },
                            Info {
                                kind,
                                generated: None,
                                imported: Some((index, key.clone())),
                            },
                        );
                    }
                    self.imports.push(schema);
                }
            } else if let PreparedInference::Library(library) = parent {
                self.types.clone_from(&library.classifiers);
                self.imports.clone_from(&library.imports);
                self.generic_schemas.clone_from(&library.generic_schemas);
            }
            for (name, rule) in parent.effective_rules() {
                if let Some(target) = &rule.target {
                    self.rules.insert(name.clone(), target.clone());
                    self.rules.insert(format!("super::{name}"), target.clone());
                }
            }
        }
        while let Some(id) = pending.pop() {
            if reachable.insert(id.clone()) {
                let source = self.bundle.source(&id).map_err(|e| self.error(e))?;
                pending.extend(source.dependencies.iter().cloned());
            }
        }
        if self.scoped_terminal_returns
            && !self.local_metamodel_aliases
            && let Some(parent) = self.inherited
        {
            for grammar in parent.grammars() {
                for (alias, namespaces) in &grammar.scope.aliases {
                    let selected = self.aliases.entry(alias.clone()).or_default();
                    for namespace in namespaces {
                        if !selected.contains(namespace) {
                            selected.push(namespace.clone());
                        }
                    }
                }
            }
        }
        let mut namespaces = BTreeSet::new();
        let mut generated_aliases = BTreeSet::new();
        let syntax = self.syntax;
        let mut diagnostics = MetamodelAdmissionDiagnostics::default();
        let mut imported_namespaces = BTreeMap::<&str, usize>::new();
        let mut imported_alias_counts = BTreeMap::<(&str, &str), usize>::new();
        let mut generated_alias_counts = BTreeMap::<&str, usize>::new();
        let metamodels = syntax
            .metamodels
            .iter()
            .map(|entry| {
                entry
                    .value
                    .uri
                    .value
                    .to_scalar_string()
                    .map(|uri| (entry, uri))
                    .map_err(|error| self.at(entry, error))
            })
            .collect::<Result<Vec<_>>>()?;
        if self.explicit_parser_calls {
            for (entry, uri) in &metamodels {
                let alias = entry
                    .value
                    .alias
                    .as_ref()
                    .map_or("", |alias| alias.value.as_str());
                if entry.value.generated_name.is_some() {
                    *generated_alias_counts.entry(alias).or_default() += 1;
                } else {
                    *imported_namespaces.entry(uri).or_default() += 1;
                    *imported_alias_counts
                        .entry((uri.as_str(), alias))
                        .or_default() += 1;
                }
            }
        }
        let ambiguous_aliases: BTreeSet<_> = imported_alias_counts
            .into_iter()
            .filter_map(|((_, alias), count)| (count > 1).then_some(alias))
            .collect();
        let inherited_namespaces: BTreeSet<_> = self
            .inherited
            .into_iter()
            .flat_map(|parent| parent.grammars())
            .flat_map(|grammar| grammar.scope.aliases.values().flatten().map(String::as_str))
            .collect();
        let mut generated_namespaces = BTreeMap::<&str, usize>::new();
        for (entry, uri) in &metamodels {
            let alias = entry.value.alias.as_ref().map_or("", |a| a.value.as_str());
            if entry.value.generated_name.is_some() && generated_alias_counts.get(alias) == Some(&1)
            {
                *generated_namespaces.entry(uri).or_default() += 1;
            }
        }
        for (entry, uri) in &metamodels {
            let alias = entry.value.alias.as_ref().map_or("", |a| a.value.as_str());
            let imports = imported_namespaces
                .get(uri.as_str())
                .copied()
                .unwrap_or_default();
            if self.explicit_parser_calls
                && let Some(name) = &entry.value.generated_name
            {
                if imports > 0 || inherited_namespaces.contains(uri.as_str()) {
                    diagnostics
                        .inference
                        .push(self.at(name, "Cannot create EPackage without NsURI."));
                    self.aliases.entry(alias.into()).or_default();
                    continue;
                }
                if generated_alias_counts
                    .get(alias)
                    .is_some_and(|&count| count > 1)
                {
                    if !generated_aliases.insert(alias.to_owned()) {
                        diagnostics.inference.push(
                            self.at(name, format!("Alias '{alias}' registered more than once.")),
                        );
                    }
                    self.aliases.remove(alias);
                    if alias.is_empty() {
                        self.aliases.entry(String::new()).or_default();
                    }
                    continue;
                }
            }
            let already_loaded = !namespaces.insert(uri.clone());
            let duplicate_generated = imports == 0
                && generated_namespaces
                    .get(uri.as_str())
                    .is_some_and(|&count| count > 1);
            if imports > 1 || duplicate_generated {
                let diagnostic = self.at(
                    &entry.value.uri,
                    format!("EPackage with ns-uri '{uri}' is used twice."),
                );
                diagnostics.validation.push(diagnostic);
            } else if already_loaded {
                return Err(self.at(entry, "Duplicate metamodel namespace"));
            }
            if ambiguous_aliases.contains(alias) {
                self.aliases.remove(alias);
            } else {
                let selected = self.aliases.entry(alias.into()).or_default();
                if !self.scoped_terminal_returns || !selected.contains(uri) {
                    selected.push(uri.clone());
                }
            }
            if already_loaded && !duplicate_generated {
                continue;
            }
            if let Some(name) = &entry.value.generated_name {
                if !generated_aliases.insert(alias.to_owned()) {
                    return Err(self.at(entry, "Duplicate generated metamodel alias"));
                }
                self.packages.push(Metamodel {
                    name: name.value.clone(),
                    namespace: uri.clone(),
                    alias: entry.value.alias.as_ref().map(|a| a.value.clone()),
                    classifiers: vec![],
                });
            } else if uri == ECORE {
                self.types.extend(
                    Self::standard_classifiers()
                        .map_err(|error| self.at(entry, error.to_string()))?,
                );
            } else {
                let binding = self.bundle.namespaces.iter().find(|b| b.namespace == *uri);
                let mut candidates = vec![];
                for source in &self.bundle.sources {
                    if source.kind == SourceKind::Rcore
                        && resources
                            .packages(&source.id)
                            .map_err(|e| self.at(entry, e))?
                            .contains_key(uri)
                        && binding.is_none_or(|b| b.source == source.id)
                    {
                        candidates.push(source.id.clone());
                    }
                }
                if candidates.len() != 1 {
                    return Err(self.at(
                        entry,
                        "Imported namespace requires one exact selected Rcore package",
                    ));
                }
                if !reachable.contains(&candidates[0]) {
                    return Err(
                        self.at(entry, "Imported package is not an exact grammar dependency")
                    );
                }
                let inherited_schema =
                    self.inherited
                        .and_then(PreparedInference::model)
                        .filter(|parent| {
                            parent
                                .grammars
                                .iter()
                                .flat_map(|g| &g.generated_sources)
                                .any(|s| s.id == candidates[0])
                        });
                let schema = if let Some(parent) = inherited_schema {
                    parent.schema.clone()
                } else if let Some(schema) = self.materialized_imports.filter(|schema| {
                    schema.declarations.values().any(|declaration| {
                        declaration.namespace == *uri && declaration.source == candidates[0]
                    })
                }) {
                    schema.clone()
                } else {
                    let limits = intersect_model::definitions::ecore::ParseLimits {
                        source_bytes: self.limits.source_bytes,
                    };
                    match compiler::compile_structure_bundle_with_limits_observed(
                        self.bundle,
                        &candidates[0],
                        uri,
                        self.conversions,
                        &Default::default(),
                        limits,
                    ) {
                        Ok(schema) => schema,
                        Err(intersect_model::definitions::ecore::ObservedImportError::Import(
                            error,
                        )) if self.infer_generic_imports
                            && error.kind
                                == intersect_model::definitions::ecore::ErrorKind::Unsupported =>
                        {
                            if let Some(schema) = generic_imports::materialize(
                                self.bundle,
                                &resources,
                                &candidates[0],
                                uri,
                                self.conversions,
                                limits,
                            )
                            .map_err(|e| self.at(entry, e))?
                            {
                                self.register_generic_schema(schema)?;
                                continue;
                            }
                            self.prepare_inferred_structure(
                                StructureSelection {
                                    bundle: self.bundle,
                                    entry: &candidates[0],
                                    namespace: uri,
                                    materialized_types: &[],
                                },
                                limits,
                            )
                            .map_err(|_| self.at(entry, error.to_string()))?
                        }
                        Err(error) => return Err(self.at(entry, error.to_string())),
                    }
                };
                let index = self.imports.len();
                for (key, declaration) in &schema.declarations {
                    if declaration.namespace != *uri {
                        continue;
                    }
                    let kind = if schema.classes.contains_key(key) {
                        ClassifierKind::Class
                    } else if schema.enumerations.contains_key(key) {
                        ClassifierKind::Enumeration
                    } else {
                        ClassifierKind::Datatype
                    };
                    let id = TypeId {
                        namespace: uri.clone(),
                        name: declaration.name.clone(),
                    };
                    self.types.insert(
                        id,
                        Info {
                            kind,
                            generated: None,
                            imported: Some((index, key.clone())),
                        },
                    );
                }
                self.imports.push(schema);
            }
        }
        // A parent can import Ecore without using every standard classifier
        // in its materialized schema. The implicit scalar scope still inherits
        // that declared import, while explicit aliases remain source-local.
        if self.explicit_parser_calls
            && self.referenced_ecore()
            && !self.types.contains_key(&TypeId::builtin("EString"))
        {
            for (id, info) in
                Self::standard_classifiers().map_err(|error| self.error(error.to_string()))?
            {
                self.types.entry(id).or_insert(info);
            }
        }
        if syntax.rules.is_empty() {
            return Err(self.error("Pinned Xtext requires at least one authored rule"));
        }
        Ok(diagnostics)
    }
    fn scalar_body(&self, element: &Element, scalar: &BTreeSet<String>) -> bool {
        match &element.value {
            ElementKind::Keyword(_)
            | ElementKind::Range { .. }
            | ElementKind::Wildcard
            | ElementKind::Eof => true,
            ElementKind::Call { rule, .. } => {
                if self.explicit_parser_calls
                    && let Some((_, local)) = rule.value.rsplit_once("::")
                {
                    return self.binding(&rule.value).is_some_and(|binding| {
                        binding.kind != RuleKind::TerminalFragment
                            && if binding.declaration.source == self.source.id {
                                scalar.contains(local)
                            } else {
                                binding
                                    .target
                                    .as_ref()
                                    .is_some_and(|target| !self.class(target))
                            }
                    });
                }
                self.rule_kind(&rule.value) != Some(RuleKind::TerminalFragment)
                    && scalar.contains(&rule.value)
            }
            ElementKind::Group(e)
            | ElementKind::Cardinality { element: e, .. }
            | ElementKind::Predicate { element: e, .. } => self.scalar_body(e, scalar),
            ElementKind::Unordered(items) if self.unordered_groups => {
                items.iter().all(|e| self.scalar_body(e, scalar))
            }
            ElementKind::Sequence(items)
            | ElementKind::Alternatives(items)
            | ElementKind::Guard {
                elements: items, ..
            } => items.iter().all(|e| self.scalar_body(e, scalar)),
            _ => false,
        }
    }
    fn explicit_scalar_returns(&self, scalar: &mut BTreeSet<String>) -> BTreeMap<&'a str, usize> {
        let mut generated_enums = BTreeSet::new();
        let mut generated_returns = BTreeMap::new();
        for rule in &self.syntax.rules {
            let declaration = &rule.value;
            let enumeration = declaration.kind == RuleKind::Enum;
            let Some(name) = declaration.return_type.as_ref().or_else(|| {
                (self.local_metamodel_aliases && enumeration).then_some(&declaration.name)
            }) else {
                continue;
            };
            let Ok(id) = self.resolve_type_id(name) else {
                continue;
            };
            if let Some(info) = self.types.get(&id) {
                if info.kind != ClassifierKind::Class {
                    scalar.insert(declaration.name.value.clone());
                }
            } else if self.local_metamodel_aliases && enumeration {
                // Probe only the kind. The binding pass still creates the
                // classifier in authored order and reports category conflicts.
                generated_enums.insert(id);
            } else if generated_enums.contains(&id)
                && matches!(declaration.kind, RuleKind::Parser | RuleKind::Fragment)
            {
                scalar.insert(declaration.name.value.clone());
                generated_returns.insert(declaration.name.value.as_str(), rule.start);
            }
        }
        generated_returns
    }

    fn check_generated_scalar_order(
        &self,
        scalar: &BTreeSet<String>,
        generated_returns: &BTreeMap<&str, usize>,
    ) -> Result<()> {
        if generated_returns.is_empty() {
            return Ok(());
        }
        let wrappers: BTreeMap<_, _> = self
            .syntax
            .rules
            .iter()
            .filter(|rule| {
                matches!(rule.value.kind, RuleKind::Parser | RuleKind::Fragment)
                    && rule.value.return_type.is_none()
                    && scalar.contains(&rule.value.name.value)
            })
            .map(|rule| (rule.value.name.value.as_str(), rule))
            .collect();
        // Explicitly typed rules are classification boundaries. Index the
        // calls from implicit datatype rules so each body is visited once.
        let mut callers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (&name, rule) in &wrappers {
            let mut pending = vec![&rule.value.body];
            while let Some(element) = pending.pop() {
                match &element.value {
                    ElementKind::Call { rule: call, .. } => {
                        let local = if let Some((qualifier, local)) = call.value.rsplit_once("::") {
                            if !grammar::qualified_grammar_matches(
                                qualifier,
                                &self.syntax.name.value,
                            ) {
                                continue;
                            }
                            local
                        } else {
                            call.value.as_str()
                        };
                        if wrappers.contains_key(local) || generated_returns.contains_key(local) {
                            callers.entry(local).or_default().push(name);
                        }
                    }
                    ElementKind::Group(value)
                    | ElementKind::Cardinality { element: value, .. }
                    | ElementKind::Predicate { element: value, .. } => pending.push(value),
                    ElementKind::Sequence(values)
                    | ElementKind::Alternatives(values)
                    | ElementKind::Unordered(values)
                    | ElementKind::Guard {
                        elements: values, ..
                    } => pending.extend(values),
                    _ => {}
                }
            }
        }
        // Walking latest declarations first associates each wrapper with its
        // latest typed dependency, including through shared or cyclic calls.
        let mut targets: Vec<_> = generated_returns.iter().collect();
        targets.sort_unstable_by_key(|(_, start)| std::cmp::Reverse(**start));
        let mut visited = BTreeSet::new();
        let mut invalid: Option<&Located<syntax::Rule>> = None;
        for (&target, &start) in targets {
            let mut pending = vec![target];
            while let Some(called) = pending.pop() {
                if !visited.insert(called) {
                    continue;
                }
                for &caller in callers.get(called).into_iter().flatten() {
                    let rule = wrappers[caller];
                    if rule.start < start && invalid.is_none_or(|prior| prior.start > rule.start) {
                        invalid = Some(rule);
                    }
                    pending.push(caller);
                }
            }
        }
        if let Some(rule) = invalid {
            return Err(self.at(
                &rule.value.name,
                "Datatype rules may only use other datatype rules, lexer rules and keywords.",
            ));
        }
        Ok(())
    }

    fn referenced_ecore(&self) -> bool {
        self.syntax.metamodels.iter().any(|entry| {
            entry.value.generated_name.is_none()
                && entry
                    .value
                    .uri
                    .value
                    .to_scalar_string()
                    .is_ok_and(|uri| uri == ECORE)
        }) || self.inherited.is_some_and(|parent| {
            parent
                .grammars()
                .iter()
                .any(|grammar| grammar.scope.referenced_ecore)
        })
    }
    fn scalar_rule_names(
        &self,
        local_names: &BTreeSet<&str>,
    ) -> (BTreeSet<String>, BTreeMap<&'a str, usize>) {
        let syntax = self.syntax;
        let mut scalar = syntax
            .rules
            .iter()
            .filter(|r| {
                !self.recovered_headers.contains(&r.start)
                    || !matches!(&r.value.body.value, ElementKind::Sequence(items) if items.is_empty())
            })
            .filter(|r| {
                matches!(
                    r.value.kind,
                    RuleKind::Terminal | RuleKind::TerminalFragment | RuleKind::Enum
                ) || (r.value.return_type.is_none() && !r.value.wildcard)
            })
            .map(|r| r.value.name.value.clone())
            .collect::<BTreeSet<_>>();
        for (name, target) in &self.rules {
            if !local_names.contains(name.as_str()) && !self.class(target) {
                scalar.insert(name.clone());
            }
        }
        let generated_returns = self.explicit_scalar_returns(&mut scalar);
        loop {
            let rejected = syntax
                .rules
                .iter()
                .filter(|r| {
                    matches!(r.value.kind, RuleKind::Parser | RuleKind::Fragment)
                        && !r.value.wildcard
                        && r.value.return_type.is_none()
                        && scalar.contains(&r.value.name.value)
                        && !self.scalar_body(&r.value.body, &scalar)
                })
                .map(|r| r.value.name.value.clone())
                .collect::<Vec<_>>();
            if rejected.is_empty() {
                break;
            }
            for name in rejected {
                scalar.remove(&name);
            }
        }
        (scalar, generated_returns)
    }

    fn infer_types(&mut self) -> Result<()> {
        let syntax = self.syntax;
        if self.explicit_parser_calls {
            syntax.validate_rule_names(
                self.inherited
                    .into_iter()
                    .flat_map(|parent| parent.effective_rules().keys().map(String::as_str)),
            )?;
        }
        let parameterized = parameter_program::requires(syntax)
            || self
                .inherited
                .is_some_and(|parent| parent.grammars().iter().any(|g| g.parameterized));
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for rule in &syntax.rules {
            if self.durable_documents
                && !self.explicit_parser_calls
                && names
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&rule.value.name.value))
            {
                return Err(self.at(
                    rule,
                    "Grammar rule names must be distinct ignoring ASCII case",
                ));
            }
            if !names.insert(rule.value.name.value.as_str()) {
                return Err(self.at(rule, "Duplicate grammar rule"));
            }
            if parameterized {
                parameters::check_rule(self, rule)?;
            }
            if rule.value.kind == RuleKind::Fragment {
                fragments::check_actions(self, &rule.value.body)?;
            }
        }
        if !self.contextual_first_rule
            && syntax
                .rules
                .first()
                .is_some_and(|r| r.value.kind == RuleKind::Fragment)
        {
            return Err(self.error("The first rule must not be a parser fragment"));
        }
        let (scalar, generated_returns) = self.scalar_rule_names(&names);
        for rule in &syntax.rules {
            let r = &rule.value;
            if r.wildcard {
                if parameterized && self.explicit_parser_calls {
                    parameters::check_override(self, rule)?;
                }
                self.check_fragment_override(rule, None)?;
                continue;
            }
            let kind = match r.kind {
                RuleKind::Enum => ClassifierKind::Enumeration,
                RuleKind::Terminal | RuleKind::TerminalFragment => ClassifierKind::Datatype,
                _ => ClassifierKind::Class,
            };
            let id = if let Some(ty) = &r.return_type {
                // Parser rules may explicitly return imported scalar/enum types.
                let required = if matches!(r.kind, RuleKind::Parser | RuleKind::Fragment) {
                    None
                } else {
                    Some(kind)
                };
                let create = required.or(Some(ClassifierKind::Class));
                let known = self.resolve(ty, None, ty);
                match known {
                    Ok(id) => {
                        self.require_kind(&id, required, ty)?;
                        id
                    }
                    Err(_) => self.resolve(ty, create, ty)?,
                }
            } else if scalar.contains(&r.name.value) && r.kind != RuleKind::Enum {
                if self.scoped_terminal_returns && !self.referenced_ecore() {
                    return Err(self.at(rule, "Implicit scalar return requires a referenced Ecore package in the authored grammar scope"));
                }
                if !self.types.contains_key(&TypeId::builtin("EString")) {
                    return Err(self.at(rule, "Scalar inference needs the pinned Ecore import"));
                }
                TypeId::builtin("EString")
            } else {
                // A type name without an alias is introduced in this grammar's
                // metamodel scope. Inherited calls already carry their own types.
                let existing = if self.local_metamodel_aliases || self.packages.is_empty() {
                    self.existing_default_classifier(&r.name)?
                } else {
                    None
                };
                if let Some(id) = existing {
                    self.require_kind(&id, Some(kind), &r.name)?;
                    id
                } else if self.packages.is_empty() {
                    if self.explicit_parser_calls && r.kind == RuleKind::Enum {
                        return Err(self.at(
                            &r.name,
                            format!(
                                "Cannot create type for {} because its EPackage is unknown.",
                                r.name.value
                            ),
                        ));
                    }
                    return Err(self.at(&r.name, "No imported classifier for the implicit return"));
                } else {
                    self.bind_type(
                        TypeId {
                            namespace: self.default_namespace().map_err(|error| {
                                if self.local_metamodel_aliases {
                                    self.at(&r.name, error.message)
                                } else {
                                    error
                                }
                            })?,
                            name: r.name.value.clone(),
                        },
                        Some(kind),
                        &r.name,
                        &r.name,
                    )?
                }
            };
            if let Some(ty) = &r.return_type {
                let origin = self.origin(ty, "TypeRef");
                if let Some(record) = self.record_mut(&id)
                    && !record.origins.contains(&origin)
                {
                    record.origins.push(origin);
                }
            }
            if parameterized && self.explicit_parser_calls && self.class(&id) {
                // Class-returning overrides participate in type hierarchy
                // inference, which requires matching formal names.
                parameters::check_override(self, rule)?;
            }
            let inherited = self
                .inherited
                .and_then(|p| p.effective_rules().get(&r.name.value));
            self.check_rule_override(rule, &id, inherited)?;
            if let Some(prior) = inherited.and_then(|binding| binding.target.as_ref())
                && self.class(&id)
                && self.class(prior)
            {
                self.add_parent(&id, prior, &r.body)?;
            }
            self.rules.insert(r.name.value.clone(), id);
        }
        self.check_generated_scalar_order(&scalar, &generated_returns)?;
        // Bind the default reference spelling in the declaring source scope
        // before specialization can remove parameter declarations.
        let implicit_reference_error = if self.explicit_parser_calls {
            match self.binding("ID") {
                None => Some((
                    "Implicit cross-reference requires an ID rule in the grammar scope",
                    false,
                )),
                Some(id) if id.kind == RuleKind::TerminalFragment => {
                    Some(("Only terminal rules may use terminal fragments.", true))
                }
                Some(id) if id.target != Some(TypeId::builtin("EString")) => Some((
                    "Implicit cross-reference requires ID to return EString",
                    false,
                )),
                Some(id) if !id.parameters.is_empty() => Some((
                    "Implicit cross-reference cannot supply arguments to ID",
                    true,
                )),
                Some(_) => None,
            }
        } else {
            None
        };
        for rule in &syntax.rules {
            self.resolve_body_declarations(&rule.value.body, implicit_reference_error)?;
            if self.explicit_parser_calls && rule.value.kind != RuleKind::Enum {
                self.check_authored_call_kinds(&rule.value)?;
            }
        }
        if parameterized {
            for rule in &syntax.rules {
                parameters::check_authored_actions(self, rule)?;
            }
        }
        for rule in &syntax.rules {
            if rule.value.kind == RuleKind::Enum {
                self.enum_literals(&rule.value.body, &self.rule_type(&rule.value.name)?)?;
            }
        }
        Ok(())
    }
    fn check_authored_call_kinds(&self, caller: &grammar::syntax::Rule) -> Result<()> {
        let parser = matches!(caller.kind, RuleKind::Parser | RuleKind::Fragment);
        let datatype = parser
            && self
                .rules
                .get(&caller.name.value)
                .is_some_and(|target| !self.class(target));
        let mut pending = vec![(&caller.body, false)];
        while let Some((element, assigned)) = pending.pop() {
            // A predicate on a rule call is part of its authored range.
            let call = match &element.value {
                ElementKind::Predicate {
                    element: operand, ..
                } => &operand.value,
                other => other,
            };
            if let ElementKind::Call { rule, .. } = call {
                let kind = match (self.rule_kind(&rule.value), rule.value.as_str()) {
                    (None, "super") => self
                        .inherited
                        .and_then(|parent| parent.effective_rules().get(&caller.name.value))
                        .map(|binding| binding.kind),
                    (kind, _) => kind,
                };
                match (parser, kind) {
                    (true, Some(RuleKind::TerminalFragment)) => {
                        return Err(
                            self.at(rule, "Only terminal rules may use terminal fragments.")
                        );
                    }
                    (true, Some(RuleKind::Fragment)) if assigned => {
                        return Err(self.at(rule, "Fragments cannot supply assigned parser values"));
                    }
                    (false, Some(RuleKind::Parser | RuleKind::Fragment)) => {
                        return Err(self.at(rule, "Cannot call parser rule from terminal rule."));
                    }
                    (false, Some(RuleKind::Enum)) => {
                        return Err(self.at(rule, "Cannot call enum rule from terminal rule."));
                    }
                    (true, Some(RuleKind::Enum)) if datatype && caller.return_type.is_some() => {
                        return Err(self.at(
                            &caller.name,
                            "Datatype parser bodies cannot call enum declarations",
                        ));
                    }
                    (true, Some(RuleKind::Enum)) if !assigned => {
                        return Err(self.at(element, "Cannot call enum rule without assignment."));
                    }
                    _ => {}
                }
                continue;
            }
            let assigned = match element.value {
                ElementKind::Assignment { .. } => true,
                // The spelling parses text, while the reference supplies the value.
                ElementKind::CrossReference { .. } => false,
                _ => assigned,
            };
            pending.extend(element.children().rev().map(|child| (child, assigned)));
        }
        Ok(())
    }
    fn used_first_rule_summary(&self) -> grammar::first_rule::Summary {
        grammar::first_rule::Summary {
            contains_non_datatype_parser: self.inherited.is_some_and(|parent| {
                parent
                    .grammars()
                    .iter()
                    .flat_map(|g| g.rules.values())
                    .any(|r| {
                        matches!(r.kind, RuleKind::Parser | RuleKind::Fragment)
                            && !r
                                .target
                                .as_ref()
                                .and_then(|target| self.types.get(target))
                                .is_some_and(|ty| ty.kind != ClassifierKind::Class)
                    })
            }),
        }
    }

    fn first_rule_issue(&self) -> Result<Option<grammar::first_rule::Issue>> {
        let (summary, first) =
            grammar::first_rule::classify(self.syntax, self.used_first_rule_summary(), |rule| {
                if rule.value.wildcard {
                    return Ok(false);
                }
                let target = self.rule_type(&rule.value.name)?;
                self.types
                    .get(&target)
                    .map(|ty| ty.kind != ClassifierKind::Class)
                    .ok_or_else(|| self.at(rule, "Missing resolved authored parser category"))
            })?;
        Ok(grammar::first_rule::check(first, summary.contains_non_datatype_parser).err())
    }

    fn rule_type(&self, name: &Located<String>) -> Result<TypeId> {
        if let Some(scope) = &self.fragment_scope {
            return scope
                .rules
                .get(&name.value)
                .and_then(|rule| rule.target.clone())
                .ok_or_else(|| self.at(name, "Unknown or wildcard value rule in fragment scope"));
        }
        if self.explicit_parser_calls && name.value.contains("::") {
            return self
                .binding(&name.value)
                .and_then(|rule| rule.target)
                .ok_or_else(|| self.at(name, format!("Unknown value rule {}", name.value)));
        }
        self.rules
            .get(&name.value)
            .cloned()
            .ok_or_else(|| self.at(name, format!("Unknown value rule {}", name.value)))
    }
    fn rule_kind(&self, name: &str) -> Option<RuleKind> {
        self.binding(name).map(|binding| binding.kind)
    }
    fn value_rule_type(&self, name: &Located<String>) -> Result<TypeId> {
        if matches!(
            self.rule_kind(&name.value),
            Some(RuleKind::TerminalFragment | RuleKind::Fragment)
        ) {
            return Err(self.at(name, "Fragments cannot supply assigned parser values"));
        }
        self.rule_type(name)
    }
    fn resolve_body_declarations(
        &mut self,
        element: &Element,
        implicit_reference_error: Option<(&str, bool)>,
    ) -> Result<()> {
        match &element.value {
            ElementKind::Action { ty, .. } => {
                self.resolve(ty, Some(ClassifierKind::Class), element)?;
            }
            ElementKind::CrossReference { spelling: None, .. } => {
                if let Some((message, opening_bracket_only)) = implicit_reference_error {
                    let mut span = self.span(element);
                    if opening_bracket_only {
                        // The implicit ID call has no authored name or arguments.
                        // Locate its call-site error at the opening bracket.
                        span.end = span.start + 1;
                    }
                    return Err(Diagnostic::from_span(span, message));
                }
            }
            ElementKind::CrossReference {
                spelling: Some(spelling),
                ..
            } if self.explicit_parser_calls => {
                if let ElementKind::Call { rule, .. } = &spelling.value {
                    let selected = self.binding(&rule.value).ok_or_else(|| {
                        self.at(
                            rule,
                            format!("Unknown cross-reference spelling rule {}", rule.value),
                        )
                    })?;
                    if selected.kind == RuleKind::TerminalFragment {
                        return Err(
                            self.at(rule, "Only terminal rules may use terminal fragments.")
                        );
                    }
                    if selected.target != Some(TypeId::builtin("EString")) {
                        return Err(
                            self.at(rule, "Cross-reference spelling requires an EString rule")
                        );
                    }
                }
            }
            ElementKind::Group(e)
            | ElementKind::Cardinality { element: e, .. }
            | ElementKind::Predicate { element: e, .. }
            | ElementKind::Assignment { value: e, .. } => {
                self.resolve_body_declarations(e, implicit_reference_error)?;
            }
            ElementKind::Unordered(items) if self.unordered_groups => {
                for member in items {
                    self.resolve_body_declarations(member, implicit_reference_error)?;
                }
            }
            ElementKind::Sequence(items)
            | ElementKind::Alternatives(items)
            | ElementKind::Guard {
                elements: items, ..
            } => {
                for e in items {
                    self.resolve_body_declarations(e, implicit_reference_error)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn enum_literals(&mut self, element: &Element, id: &TypeId) -> Result<()> {
        match &element.value {
            ElementKind::Alternatives(items)
            | ElementKind::Sequence(items)
            | ElementKind::Guard {
                elements: items, ..
            } => {
                for e in items {
                    self.enum_literals(e, id)?;
                }
            }
            ElementKind::EnumLiteral { name, keyword } => {
                if self.record(id).is_none() {
                    let info = self
                        .types
                        .get(id)
                        .and_then(|i| i.imported.as_ref())
                        .ok_or_else(|| self.at(element, "Missing imported enum"))?;
                    if self.imports[info.0]
                        .enumerations
                        .get(&info.1)
                        .is_none_or(|e| e.by_name(&name.value).is_none())
                    {
                        return Err(self.at(name, "Unknown imported enum literal"));
                    }
                    return Ok(());
                }
                let origin = self.origin(element, "EnumLiteralDeclaration");
                if let Some(record) = self.record_mut(id) {
                    if let Some(literal) = record.literals.iter_mut().find(|l| l.name == name.value)
                    {
                        // Later alternatives reuse the first literal's model
                        // spelling. Their keywords stay on the parser rule.
                        literal.origins.push(origin);
                        return Ok(());
                    }
                    let spelling = if let Some(keyword) = keyword {
                        let report = |message| {
                            Diagnostic::from_span(
                                SourceSpan {
                                    start: keyword.start,
                                    end: keyword.end,
                                    ..origin.span.clone()
                                },
                                message,
                            )
                        };
                        match &keyword.value {
                            ElementKind::Keyword(s) => s.to_scalar_string().map_err(|_| {
                                report("Generated enum literal spelling contains an isolated UTF-16 unit")
                            })?,
                            _ => return Err(report("Enum inference requires a keyword")),
                        }
                    } else {
                        name.value.clone()
                    };
                    let value = i32::try_from(record.literals.len()).map_err(|_| {
                        Diagnostic::from_span(origin.span.clone(), "Enum value overflow")
                    })?;
                    record.literals.push(Literal {
                        name: name.value.clone(),
                        literal: spelling,
                        value,
                        origins: vec![origin],
                    });
                }
            }
            _ => return Err(self.at(element, "Unsupported enum inference element")),
        }
        Ok(())
    }
    fn add_parent<T>(
        &mut self,
        child: &TypeId,
        parent: &TypeId,
        element: &Located<T>,
    ) -> Result<()> {
        if child == parent {
            return Ok(());
        }
        if !self.class(child) || !self.class(parent) {
            return Err(self.at(element, "Model hierarchy requires class types"));
        }
        if self.coalesce_generated_features && parent == &TypeId::builtin("EObject") {
            // The universal reference type already accepts every class.
            return Ok(());
        }
        if let Some(record) = self.record_mut(child) {
            if !record.parents.contains(parent) {
                record.parents.push(parent.clone());
            }
            return Ok(());
        }
        if let Some((index, key)) = self.types.get(child).and_then(|i| i.imported.as_ref())
            && let Some(parent_key) = self.key(&self.imports[*index], parent)
            && self.imports[*index].conforms(key, parent_key)
        {
            return Ok(());
        }
        Err(self.at(element, "Cannot add a supertype to an imported class"))
    }
    fn hierarchy(
        &mut self,
        element: &Element,
        current: BTreeSet<TypeId>,
        root: &TypeId,
    ) -> Result<BTreeSet<TypeId>> {
        match &element.value {
            ElementKind::Unordered(items) if self.unordered_groups => {
                let mut result = current;
                for member in items {
                    result = self.hierarchy(member, result, root)?;
                }
                Ok(result)
            }
            ElementKind::Sequence(items)
            | ElementKind::Guard {
                elements: items, ..
            } => {
                let mut result = current;
                for e in items {
                    result = self.hierarchy(e, result, root)?;
                }
                Ok(result)
            }
            ElementKind::Alternatives(items) => {
                let mut result = BTreeSet::new();
                for e in items {
                    result.extend(self.hierarchy(e, current.clone(), root)?);
                }
                Ok(result)
            }
            ElementKind::Group(e) | ElementKind::Predicate { element: e, .. } => {
                self.hierarchy(e, current, root)
            }
            ElementKind::Cardinality {
                element: e,
                operator,
            } => {
                let next = self.hierarchy(e, current.clone(), root)?;
                Ok(if matches!(operator, '?' | '*') {
                    current
                } else {
                    next
                })
            }
            ElementKind::Call { rule, .. } => {
                if let Some(binding) = self
                    .binding(&rule.value)
                    .filter(|b| b.kind == RuleKind::Fragment)
                {
                    return self.fragment_hierarchy(rule, &binding, current, root);
                }
                let id = self.value_rule_type(rule)?;
                if self.class(&id) {
                    self.add_parent(&id, root, element)?;
                    Ok(BTreeSet::from([id]))
                } else {
                    Ok(current)
                }
            }
            ElementKind::Action { ty, .. } => {
                let id = self.resolve(ty, None, ty)?;
                self.add_parent(&id, root, element)?;
                Ok(BTreeSet::from([id]))
            }
            ElementKind::Assignment { .. } | ElementKind::Keyword(_) => Ok(current),
            _ => Err(self.at(element, "Unsupported model inference flow element")),
        }
    }
}
/// Infer native definitions from exact sources. Executable grammar compilation
/// is a separate consumer; unsupported inference returns no successful report.
pub fn infer_metamodels(
    bundle: &DefinitionBundle,
    source: &SourceId,
    limits: SourceLimits,
) -> Result<InferredMetamodels> {
    sources::infer(bundle, source, limits)
}
/// Infer the same exact source world with explicitly installed native conversions.
/// Providers remain caller-owned; no generated or serialized output installs code.
pub fn infer_metamodels_with_conversions(
    bundle: &DefinitionBundle,
    source: &SourceId,
    limits: SourceLimits,
    conversions: &intersect_model::definitions::conversion::ConversionRegistry<'_>,
) -> Result<InferredMetamodels> {
    sources::infer_with_conversions(bundle, source, limits, Some(conversions))
}

/// Infer and materialize structural metadata with the selected text profile.
/// Language hosts can inspect imported member identities before supplying
/// the semantic providers required by executable compilation.
pub fn infer_metamodels_with_profile(
    bundle: &DefinitionBundle,
    source: &SourceId,
    limits: SourceLimits,
    profile: grammar::Profile,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<InferredMetamodels> {
    sources::infer_with_profile(bundle, source, limits, profile, conversions)
}
// Immutable private source-validation selection. Public legacy/fixed helpers
// retain their exact defaults; no wire context or runtime policy setter.
#[derive(Clone, Copy, Default)]
struct SourceValidation<'a> {
    materialized_imports: Option<&'a Schema>,
    select_imported_entry: bool,
    infer_generic_imports: bool,
    contextual_first_rule: bool,
    scoped_terminal_returns: bool,
    local_metamodel_aliases: bool,
    scoped_hidden_tokens: bool,
    reject_duplicate_hidden_tokens: bool,
    validate_rule_bodies: bool,
    authored_identifier_offsets: bool,
    durable_documents: bool,
    imported_assignment_compatibility: bool,
    imported_action_current_types: bool,
    coalesce_generated_features: bool,
    explicit_parser_calls: bool,
    unordered_groups: bool,
}
struct SourceAdmissionContext<'a> {
    syntax: Syntax,
    diagnostics: Vec<Diagnostic>,
    recovered_headers: BTreeSet<usize>,
    parent: Option<&'a PreparedInference>,
    failure: Option<grammar::SourceAdmissionFailure>,
    missing_parent: bool,
    retain_failed_declarations: bool,
}

fn infer_local(
    bundle: &DefinitionBundle,
    source: &SourceId,
    limits: SourceLimits,
    admission: SourceAdmissionContext<'_>,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    validation: SourceValidation<'_>,
) -> SourceInferenceResult<PreparedInference> {
    let SourceAdmissionContext {
        mut syntax,
        diagnostics: parse_diagnostics,
        recovered_headers,
        parent: inherited,
        failure: parent_failure,
        missing_parent,
        retain_failed_declarations,
    } = admission;
    let SourceValidation {
        materialized_imports,
        select_imported_entry,
        infer_generic_imports,
        contextual_first_rule,
        scoped_terminal_returns,
        local_metamodel_aliases,
        scoped_hidden_tokens,
        reject_duplicate_hidden_tokens,
        validate_rule_bodies,
        authored_identifier_offsets: _,
        durable_documents,
        imported_assignment_compatibility,
        imported_action_current_types,
        coalesce_generated_features,
        explicit_parser_calls,
        unordered_groups,
    } = validation;
    bundle
        .validate()
        .map_err(|e| Diagnostic::new(&source.uri, 0, 1, e).with_context(source))?;
    let original = bundle
        .source(source)
        .map_err(|e| Diagnostic::new(&source.uri, 0, 1, e).with_context(source))?;
    for input in &bundle.sources {
        if input.kind == SourceKind::Ecore
            && !(infer_generic_imports && compiler::is_pinned_standard_ecore(input))
        {
            return Err(Diagnostic::at_source(
                &input.id,
                0,
                input.text.len(),
                "Migrate Ecore explicitly before native inference",
            )
            .into());
        }
        if input.text.len() > limits.source_bytes {
            return Err(Diagnostic::at_source(
                &input.id,
                0,
                input.text.len(),
                "Inference source size budget exceeded",
            )
            .into());
        }
    }
    let mut authored_diagnostics = Vec::new();
    let mut grammar_name_diagnostics = Vec::new();
    if validate_rule_bodies {
        authored_diagnostics.extend(syntax.parser_annotation_diagnostics());
        authored_diagnostics.extend(syntax.rule_body_diagnostics());
    }
    if explicit_parser_calls {
        grammar_name_diagnostics.extend(syntax.grammar_name_diagnostics());
        authored_diagnostics.extend(syntax.override_annotation_diagnostics(
            |name| inherited.is_some_and(|parent| parent.effective_rules().contains_key(name)),
            !missing_parent && !syntax.parents.is_empty(),
        ));
        if let Some(parent) = inherited {
            authored_diagnostics.extend(syntax.final_override_diagnostics(|name| {
                let owner = &parent.effective_rules().get(name)?.declaration.source;
                parent
                    .grammars()
                    .iter()
                    .find(|grammar| &grammar.source == owner && grammar.final_rules.contains(name))
                    .map(|grammar| grammar.name.as_str())
            }));
        }
    }
    let qualified_calls = if explicit_parser_calls {
        let inherited_super =
            inherited.is_some_and(|parent| parent.effective_rules().contains_key("super"));
        fragments::normalize_qualified_calls(&mut syntax, inherited_super)
    } else {
        BTreeSet::new()
    };
    let mut inputs = bundle
        .sources
        .iter()
        .map(|input| {
            let mut dependencies = input.dependencies.iter().collect::<Vec<_>>();
            dependencies.sort();
            (&input.id, dependencies)
        })
        .collect::<Vec<_>>();
    inputs.sort_by(|left, right| left.0.cmp(right.0));
    let mut namespaces = bundle
        .namespaces
        .iter()
        .map(|binding| (&binding.namespace, &binding.source))
        .collect::<Vec<_>>();
    namespaces.sort();
    let manifest = serde_json::to_string(&(
        1u32,
        &original.id,
        inputs,
        namespaces,
        compiler::standard_datatype_source().id,
    ))
    .map_err(|e| Diagnostic::new(&source.uri, 0, 1, e.to_string()).with_context(source))?;
    let context = SourceId::for_text("intersect:inference-context:v1", &manifest).sha256;
    let new_engine = || Engine {
        recovered_headers: &recovered_headers,
        syntax: &syntax,
        qualified_calls: qualified_calls.clone(),
        source: original,
        bundle,
        limits,
        context: context.clone(),
        packages: vec![],
        aliases: BTreeMap::new(),
        types: BTreeMap::new(),
        rules: BTreeMap::new(),
        imports: vec![],
        skeleton: None,
        inherited,
        inherited_origins: vec![],
        fragment_scope: None,
        active_fragments: BTreeSet::new(),
        conversions,
        materialized_imports,
        infer_generic_imports,
        generic_schemas: vec![],
        contextual_first_rule,
        scoped_terminal_returns,
        local_metamodel_aliases,
        scoped_hidden_tokens,
        durable_documents,
        imported_assignment_compatibility,
        imported_action_current_types,
        coalesce_generated_features,
        explicit_parser_calls,
        unordered_groups,
        alias_feature_diagnostics: None,
    };
    let inherited_rejected = parent_failure.is_some();
    let recover = || {
        if inherited_rejected {
            Vec::new()
        } else {
            new_engine().recover_alias_feature_diagnostics()
        }
    };
    let mut engine = new_engine();
    let initialized = engine.initialize();
    if parent_failure.is_some()
        || !parse_diagnostics.is_empty()
        || !grammar_name_diagnostics.is_empty()
        || !authored_diagnostics.is_empty()
        || initialized
            .as_ref()
            .is_ok_and(|diagnostics| !diagnostics.is_empty())
    {
        let mut diagnostics = if let Ok(metamodels) = &initialized {
            engine.collect_authored_diagnostics(
                parse_diagnostics,
                grammar_name_diagnostics,
                authored_diagnostics,
                None,
                recover,
                metamodels,
            )
        } else {
            parse_diagnostics
                .into_iter()
                .chain(grammar_name_diagnostics)
                .chain(authored_diagnostics)
                .collect()
        }
        .into_iter();
        let own_report = diagnostics.next().map(|first| {
            grammar::SourceAdmissionFailure::with_related(first, diagnostics.collect())
        });
        let report = match (parent_failure, own_report) {
            (Some(mut parent), Some(own)) => {
                parent.append(own);
                parent
            }
            (Some(report), None) | (None, Some(report)) => report,
            (None, None) => {
                return Err(engine.error("Missing authored grammar diagnostics").into());
            }
        };
        return Err(if initialized.is_ok() {
            if retain_failed_declarations {
                let _ = engine.infer_types();
            }
            engine.reject_with_declarations(report, retain_failed_declarations)
        } else {
            report.into()
        });
    }
    let metamodels = initialized?;
    engine.infer_types().map_err(|primary| {
        engine.reject_with_declarations(
            engine.linking_diagnostics(primary, recover),
            retain_failed_declarations,
        )
    })?;
    let unordered_rules = if validate_rule_bodies {
        engine.check_unordered_usage().map_err(|failure| {
            engine.reject_with_declarations(failure, retain_failed_declarations)
        })?
    } else {
        BTreeSet::new()
    };
    if engine.scoped_hidden_tokens {
        engine
            .check_hidden_policy(reject_duplicate_hidden_tokens)
            .map_err(|failure| {
                engine.reject_with_declarations(failure, retain_failed_declarations)
            })?;
    }
    if contextual_first_rule
        && let Some(issue) = engine.first_rule_issue().map_err(|error| {
            engine.reject_with_declarations(error.into(), retain_failed_declarations)
        })?
    {
        let authored_source = explicit_parser_calls.then_some(original.text.as_str());
        let primary = issue.diagnostic(&syntax, authored_source);
        let report = if explicit_parser_calls {
            let mut diagnostics = engine
                .collect_authored_diagnostics(
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Some(issue),
                    recover,
                    &metamodels,
                )
                .into_iter();
            match diagnostics.next() {
                Some(first) => {
                    grammar::SourceAdmissionFailure::with_related(first, diagnostics.collect())
                }
                None => primary.into(),
            }
        } else {
            primary.into()
        };
        return Err(engine.reject_with_declarations(report, retain_failed_declarations));
    }
    engine.infer_hierarchy().map_err(|primary| {
        engine.reject_with_declarations(
            engine.linking_diagnostics(primary, recover),
            retain_failed_declarations,
        )
    })?;
    engine.materialize_skeleton()?;
    engine.infer_features().map_err(|primary| {
        engine.reject_with_declarations(
            engine.linking_diagnostics(primary, recover),
            retain_failed_declarations,
        )
    })?;
    engine.lift_features()?;
    let mut empty_packages = engine
        .empty_generated_package_diagnostics(false)
        .into_iter();
    if let Some(first) = empty_packages.next() {
        let report = grammar::SourceAdmissionFailure::with_related(first, empty_packages.collect());
        return Err(engine.reject_with_declarations(report, retain_failed_declarations));
    }
    Ok(engine.finish(select_imported_entry, unordered_rules)?)
}

fn raw_class_projection(schema: &Schema, key: &str) -> bool {
    schema.classes.contains_key(key)
        && matches!(
            schema.instantiations.get(key).map(|ty| ty.expression()),
            Some(Type::Classifier { raw: true, .. })
        )
}

impl Engine<'_> {
    fn register_generic_schema(&mut self, schema: Schema) -> Result<()> {
        let index = self.imports.len();
        // Register the raw class view first so a grammar name resolves to
        // the declaration even when multiple applied parents are retained.
        let (raw, other): (Vec<_>, Vec<_>) = schema
            .declarations
            .iter()
            .partition(|(key, _)| raw_class_projection(&schema, key));
        for (key, declaration) in raw.into_iter().chain(other) {
            let id = TypeId {
                namespace: declaration.namespace.clone(),
                name: declaration.name.clone(),
            };
            let kind = if schema.classes.contains_key(key) {
                ClassifierKind::Class
            } else if schema.enumerations.contains_key(key) {
                ClassifierKind::Enumeration
            } else {
                ClassifierKind::Datatype
            };
            let info = Info {
                kind,
                generated: None,
                imported: Some((index, key.clone())),
            };
            if let Some((owner, previous)) =
                self.types.get(&id).and_then(|info| info.imported.as_ref())
                && *owner == index
            {
                if kind == ClassifierKind::Class
                    && raw_class_projection(&schema, previous)
                    && schema.declarations.get(previous).is_some_and(|prior| {
                        prior.source == declaration.source && prior.path == declaration.path
                    })
                {
                    continue;
                }
                // Grammar names denote EClassifier declarations. Retain each
                // application in the schema under its own runtime key.
                let Some((prior, current)) = schema
                    .datatypes
                    .get(previous)
                    .zip(schema.datatypes.get(key))
                    .filter(|(prior, current)| prior.declaration() == current.declaration())
                else {
                    return Err(self.error(format!(
                        "Multiple concrete runtime types for {}",
                        id.identity()
                    )));
                };
                if prior.application().is_none() || current.application().is_some() {
                    continue;
                }
            }
            self.types.insert(id, info);
        }
        self.generic_schemas.push(index);
        self.imports.push(schema);
        Ok(())
    }
    fn has_production_rule(&self) -> bool {
        self.syntax.rules.iter().any(|rule| {
            rule.value.kind == RuleKind::Parser
                && self
                    .rules
                    .get(&rule.value.name.value)
                    .is_some_and(|target| self.class(target))
        }) || self.inherited.is_some_and(|parent| {
            parent.effective_rules().values().any(|rule| {
                rule.kind == RuleKind::Parser
                    && rule
                        .target
                        .as_ref()
                        .is_some_and(|target| self.class(target))
            })
        })
    }

    fn imported_class_declaration(
        &self,
        target: &TypeId,
    ) -> Option<&intersect_model::definitions::schema::ClassifierDeclaration> {
        let info = self.types.get(target)?;
        if info.kind != ClassifierKind::Class {
            return None;
        }
        let (index, key) = info.imported.as_ref()?;
        self.imports[*index].declarations.get(key)
    }

    fn prepare_inferred_structure(
        &self,
        selection: StructureSelection<'_>,
        limits: ParseLimits,
    ) -> std::result::Result<Schema, ImportError> {
        if self.infer_generic_imports {
            prepare_deferred_opaque_schema(selection, self.conversions, limits)
        } else {
            compiler::materialize_runtime_bundle_with_limits(
                selection.bundle,
                selection.entry,
                selection.namespace,
                selection.materialized_types,
                self.conversions,
                limits,
            )
        }
    }

    fn materialize_skeleton(&mut self) -> Result<()> {
        if self.local_metamodel_aliases && !self.has_production_rule() {
            return Ok(());
        }
        let generated = emit::sources(self)?;
        let Some((entry, namespace)) = &generated.selection else {
            return Ok(());
        };
        // The pinned Ecore library declares generic types even when a generated
        // metamodel only uses its scalars. Select concrete classes explicitly
        // instead of lowering the whole reachable library as a flat schema.
        let has_pinned_ecore = self.infer_generic_imports
            && generated
                .bundle
                .sources
                .iter()
                .any(compiler::is_pinned_standard_ecore);
        // A parent can infer EObject without an explicit Ecore import.
        let has_reference_top = self.coalesce_generated_features
            && (self
                .inherited
                .and_then(PreparedInference::model)
                .is_some_and(|parent| parent.schema.reference_top.is_some())
                || self
                    .imports
                    .iter()
                    .any(|schema| schema.reference_top.is_some()));
        let requested = if !self.generic_schemas.is_empty() || has_pinned_ecore || has_reference_top
        {
            Some(self.inferred_runtime_types(&generated.bundle, entry, false)?)
        } else {
            None
        };
        let limits = ParseLimits {
            source_bytes: self.limits.source_bytes,
        };
        let schema = if self.infer_generic_imports || requested.is_some() {
            self.prepare_inferred_structure(
                StructureSelection {
                    bundle: &generated.bundle,
                    entry,
                    namespace,
                    materialized_types: requested.as_deref().unwrap_or_default(),
                },
                limits,
            )
            .map_err(ObservedImportError::Import)
        } else {
            compiler::compile_structure_bundle_with_limits_observed(
                &generated.bundle,
                entry,
                namespace,
                self.conversions,
                &Default::default(),
                limits,
            )
        }
        .map_err(|error| match error {
            ObservedImportError::Import(error) => {
                emit::diagnostic(self, &generated.origins, &error)
            }
            ObservedImportError::Observation(message) => self.error(message),
        })?;
        self.skeleton = Some(schema);
        Ok(())
    }
    fn key<'a>(&self, schema: &'a Schema, id: &TypeId) -> Option<&'a str> {
        let matches_name = |d: &intersect_model::definitions::schema::ClassifierDeclaration| {
            d.namespace == id.namespace && d.name == id.name
        };
        if let Some((index, key)) = self.types.get(id).and_then(|info| info.imported.as_ref())
            && let Some((candidate, declaration)) = schema.declarations.get_key_value(key)
            && matches_name(declaration)
            && self.imports[*index]
                .declarations
                .get(key)
                .is_some_and(|imported| {
                    imported.source == declaration.source && imported.path == declaration.path
                })
        {
            return Some(candidate);
        }
        schema
            .declarations
            .iter()
            .find_map(|(key, declaration)| matches_name(declaration).then_some(key.as_str()))
    }
    fn common_type(&self, types: &[TypeId], element: &Element) -> Result<TypeId> {
        let first = types
            .first()
            .ok_or_else(|| self.at(element, "Assignment has no value type"))?;
        if types.iter().all(|id| id == first) {
            return Ok(first.clone());
        }
        if !types.iter().all(|id| self.class(id)) {
            return Err(self.at(
                element,
                "Assignment alternatives have incompatible scalar/model types",
            ));
        }
        let eobject = TypeId::builtin("EObject");
        if self.coalesce_generated_features && types.contains(&eobject) {
            return Ok(eobject);
        }
        if let Some(schema) = &self.skeleton {
            return self.common_type_in_schema(schema, types, element);
        }
        if !self.durable_documents {
            return Err(self.at(element, "Missing inferred hierarchy"));
        }
        // Imported-only grammars have no generated skeleton. Reuse an actual
        // checked imported schema containing every exact namespace/name instead
        // of guessing an inherited relation or inventing a generated contract.
        let mut answers = BTreeSet::new();
        for schema in &self.imports {
            if types.iter().all(|id| {
                schema
                    .declarations
                    .values()
                    .filter(|d| d.namespace == id.namespace && d.name == id.name)
                    .count()
                    == 1
            }) {
                answers.insert(self.common_type_in_schema(schema, types, element)?);
            }
        }
        match answers.len() {
            1 => answers
                .into_iter()
                .next()
                .ok_or_else(|| self.at(element, "Missing checked common model type")),
            0 => Err(self.at(
                element,
                "Missing exact imported hierarchy for assignment alternatives",
            )),
            _ => Err(self.at(element, "Conflicting checked imported common model types")),
        }
    }
    fn common_type_in_schema(
        &self,
        schema: &Schema,
        types: &[TypeId],
        element: &Element,
    ) -> Result<TypeId> {
        if self.coalesce_generated_features
            && let [first, rest @ ..] = types
        {
            // Each alternative widens the type inferred so far in source order.
            return rest.iter().try_fold(first.clone(), |current, next| {
                self.select_common_model_type(schema, &[&current, next], element)
            });
        }
        self.select_common_model_type(schema, &types.iter().collect::<Vec<_>>(), element)
    }
    fn select_common_model_type(
        &self,
        schema: &Schema,
        types: &[&TypeId],
        element: &Element,
    ) -> Result<TypeId> {
        let Some(actuals) = types
            .iter()
            .map(|ty| self.key(schema, ty))
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(TypeId::builtin("EObject"));
        };
        let candidates = self
            .types
            .iter()
            .filter(|(_, info)| info.kind == ClassifierKind::Class)
            .filter_map(|(id, _)| {
                let key = self.key(schema, id)?;
                actuals
                    .iter()
                    .all(|actual| schema.conforms(actual, key))
                    .then_some((id, key))
            })
            .collect::<Vec<_>>();
        // A common ancestor on only one of the shared inheritance paths
        // cannot represent all of them. Keep the lowest comparable ancestor.
        let eligible = candidates
            .iter()
            .filter(|(_, key)| {
                !self.coalesce_generated_features
                    || candidates.iter().all(|(_, other)| {
                        schema.conforms(key, other) || schema.conforms(other, key)
                    })
            })
            .copied()
            .collect::<Vec<_>>();
        let minimal = eligible
            .iter()
            .filter(|(id, key)| {
                !eligible
                    .iter()
                    .any(|(other, actual)| other != id && schema.conforms(actual, key))
            })
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        match minimal.as_slice() {
            [id] => Ok((*id).clone()),
            [] => Ok(TypeId::builtin("EObject")),
            _ => Err(self.at(element, "Ambiguous common model type")),
        }
    }
    fn value_type(&mut self, element: &Element) -> Result<(TypeId, bool, bool)> {
        match &element.value {
            ElementKind::Keyword(_) => Ok((TypeId::builtin("EString"), false, false)),
            ElementKind::Call { rule, .. } => {
                let id = self.value_rule_type(rule)?;
                let class = self.class(&id);
                Ok((id, class, class))
            }
            ElementKind::CrossReference { ty, .. } => {
                let id = match self.resolve(ty, None, ty) {
                    Err(error)
                        if self.alias_feature_diagnostics.is_some()
                            && matches!(
                                self.resolve_type_id(ty),
                                Err(ClassifierLookupFailure::MissingAlias(_))
                            ) =>
                    {
                        ty.value
                            .split_once("::")
                            .and_then(|(_, local)| self.scoped_classifier(local))
                            .ok_or(error)?
                    }
                    result => result?,
                };
                if !self.class(&id) {
                    return Err(self.at(ty, "Cross-reference requires a class type"));
                }
                Ok((id, true, false))
            }
            ElementKind::Group(e)
            | ElementKind::Cardinality { element: e, .. }
            | ElementKind::Predicate { element: e, .. } => self.value_type(e),
            ElementKind::Alternatives(items) => {
                let mut types = vec![];
                let mut category = None;
                for item in items {
                    let (ty, reference, containment) = self.value_type(item)?;
                    if category.is_some_and(|c| c != (reference, containment)) {
                        return Err(
                            self.at(item, "Mixed attribute/reference/containment alternatives")
                        );
                    }
                    category = Some((reference, containment));
                    types.push(ty);
                }
                let (reference, containment) =
                    category.ok_or_else(|| self.at(element, "Empty assigned alternatives"))?;
                Ok((self.common_type(&types, element)?, reference, containment))
            }
            ElementKind::Sequence(items) if items.len() == 1 => self.value_type(&items[0]),
            _ => Err(self.at(element, "Unsupported assigned value inference element")),
        }
    }
    fn imported_feature(&self, owner: &TypeId, name: &str) -> Result<Option<Feature>> {
        let Some((index, key)) = self.types.get(owner).and_then(|i| i.imported.as_ref()) else {
            return Ok(None);
        };
        self.schema_feature(&self.imports[*index], key, name)
    }
    fn schema_feature(&self, schema: &Schema, key: &str, name: &str) -> Result<Option<Feature>> {
        let fields = schema.features(key).map_err(|e| self.error(e))?;
        let Some(field) = fields.get(name) else {
            return Ok(None);
        };
        let target = if let Some(datatype) = &field.datatype {
            schema
                .declarations
                .values()
                .find(|d| d.source == datatype.source && d.path == datatype.path)
                .map(|d| TypeId {
                    namespace: d.namespace.clone(),
                    name: d.name.clone(),
                })
        } else {
            None
        };
        let target = if target.is_none() && self.durable_documents {
            if let Some(declaration) = &field.datatype {
                let selected = schema
                    .datatypes
                    .get(&field.target)
                    .filter(|datatype| datatype.declaration() == declaration)
                    .ok_or_else(|| {
                        self.error(
                            "Feature datatype storage key does not select its exact declaration",
                        )
                    })?;
                let id = source_datatype_identity(
                    self.bundle,
                    declaration,
                    selected.name(),
                    self.limits,
                )
                .map_err(|message| self.error(message))?;
                if !self
                    .types
                    .get(&id)
                    .is_some_and(|info| info.kind == ClassifierKind::Datatype)
                {
                    return Err(self.error(
                        "Feature datatype declaration is outside the checked grammar type scope",
                    ));
                }
                Some(id)
            } else {
                target
            }
        } else {
            target
        };
        let target = target
            .or_else(|| {
                schema.declarations.get(&field.target).map(|d| TypeId {
                    namespace: d.namespace.clone(),
                    name: d.name.clone(),
                })
            })
            .unwrap_or_else(|| {
                TypeId::builtin(
                    if field.target == intersect_model::definitions::schema::EOBJECT_REFERENCE_TOP {
                        "EObject"
                    } else {
                        &field.target
                    },
                )
            });
        Ok(Some(Feature {
            name: field.name.clone(),
            target,
            reference: field.reference,
            containment: field.containment,
            many: field.upper != 1,
            unique: field.unique,
            origins: vec![],
        }))
    }
    fn scalar_assignment_codec(
        &self,
        target: &TypeId,
    ) -> Option<intersect_model::definitions::scalars::Builtin> {
        if target.namespace == ECORE {
            return intersect_model::definitions::scalars::Builtin::named(&target.name);
        }
        self.imports
            .iter()
            .chain(self.skeleton.iter())
            .find_map(|schema| {
                let key = self.key(schema, target)?;
                let datatype = schema.datatypes.get(key)?;
                datatype.codec().ok()
            })
    }

    fn same_scalar_codec(&self, left: &TypeId, right: &TypeId) -> bool {
        self.scalar_assignment_codec(left)
            .zip(self.scalar_assignment_codec(right))
            .is_some_and(|(left, right)| left == right)
    }

    fn typed_assignment_target(
        &self,
        owner: &TypeId,
        name: &str,
    ) -> Option<&intersect_model::definitions::datatypes::Datatype> {
        let (index, class) = self.types.get(owner)?.imported.as_ref()?;
        let schema = &self.imports[*index];
        if !schema.feature_domains(class, name).is_empty() {
            return None;
        }
        let field = schema.effective_feature(class, name).ok()?.feature;
        let datatype = schema.datatypes.get(&field.target)?;
        (Some(datatype.declaration()) == field.datatype.as_ref() && datatype.codec().is_err())
            .then_some(datatype)
    }

    // Imported features retain their authored uniqueness. The grammar's +=
    // creation default is not an additional constraint on that sealed feature.
    fn imported_assignment_shape(
        &self,
        owner: &TypeId,
        expected: &Feature,
        actual: &Feature,
        allow_reference_top_subtypes: bool,
    ) -> bool {
        let compatible_scalar = || {
            let Some(source) = self.scalar_assignment_codec(&actual.target) else {
                return false;
            };
            if let Some(target) = self.scalar_assignment_codec(&expected.target) {
                return crate::rule_conversion::scalar_assignment_matches(
                    grammar::Profile::NativeV82,
                    target,
                    source,
                );
            }
            self.conversions
                .zip(self.typed_assignment_target(owner, &expected.name))
                .is_some_and(|(registry, target)| {
                    registry.supports_scalar_conversion(target, source) == Ok(true)
                })
        };
        if expected.same_shape(actual)
            || (self.imported_assignment_compatibility
                && expected.name == actual.name
                && (expected.target == actual.target || compatible_scalar())
                && expected.reference == actual.reference
                && expected.containment == actual.containment
                && expected.many == actual.many)
        {
            return true;
        }
        if !self.scoped_hidden_tokens
            || expected.name != actual.name
            || expected.reference != actual.reference
            || expected.containment != actual.containment
            || expected.many != actual.many
            || (!self.imported_assignment_compatibility && expected.unique != actual.unique)
            || !self.class(&expected.target)
            || !self.class(&actual.target)
        {
            return false;
        }
        // An assignment on an imported class can use the universal target's
        // subtypes. A generated subclass must infer the inherited top exactly.
        if allow_reference_top_subtypes
            && self.imported_assignment_compatibility
            && expected.target == TypeId::builtin("EObject")
        {
            return true;
        }
        // Ordinary imported-class assignments are covariant. Reuse the exact
        // selected schema hierarchy for object assignments.
        self.imports
            .iter()
            .chain(self.skeleton.iter())
            .any(|schema| {
                match (
                    self.key(schema, &actual.target),
                    self.key(schema, &expected.target),
                ) {
                    (Some(actual), Some(expected)) => schema.conforms(actual, expected),
                    _ => false,
                }
            })
    }
    fn imported_assignment_is_writable(&self, owner: &TypeId, name: &str) -> Result<bool> {
        let Some((index, key)) = self
            .types
            .get(owner)
            .and_then(|info| info.imported.as_ref())
        else {
            return Ok(false);
        };
        let schema = &self.imports[*index];
        let selected = schema
            .effective_feature(key, name)
            .map_err(|error| self.error(error))?;
        Ok(selected.feature.changeable
            && !schema
                .is_container_feature(selected.feature)
                .map_err(|error| self.error(error))?)
    }
    fn add_feature(&mut self, owner: &TypeId, feature: Feature, element: &Element) -> Result<()> {
        if self.record(owner).is_none() {
            let Some(existing) = self.imported_feature(owner, &feature.name)? else {
                if self.alias_feature_diagnostics.is_some() {
                    self.record_alias_feature_error(
                        owner,
                        &feature.name,
                        format!(
                            "The type '{}' does not have a feature '{}'.",
                            owner.name, feature.name
                        ),
                        element,
                    );
                    return Ok(());
                }
                return Err(self.at(element, "Cannot add a feature to an imported class"));
            };
            let writable = !self.imported_assignment_compatibility
                || self.imported_assignment_is_writable(owner, &feature.name)?;
            if !writable || !self.imported_assignment_shape(owner, &existing, &feature, true) {
                if self.imported_assignment_compatibility
                    && writable
                    && self.conversions.is_none()
                    && existing.target != feature.target
                    && !existing.reference
                    && !feature.reference
                    && !existing.containment
                    && !feature.containment
                    && existing.many == feature.many
                    && self.scalar_assignment_codec(&feature.target).is_some()
                    && self.typed_assignment_target(owner, &feature.name).is_some()
                {
                    return Err(self.at(
                        element,
                        "Explicit conversion registry required for typed assignment",
                    ));
                }
                if self.alias_feature_diagnostics.is_some() {
                    if existing.many != feature.many {
                        self.record_alias_feature_error(
                            owner,
                            &feature.name,
                            format!(
                                "The existing feature '{}' has a different cardinality.",
                                feature.name
                            ),
                            element,
                        );
                        return Ok(());
                    }
                    if existing.reference
                        && feature.reference
                        && existing.containment != feature.containment
                    {
                        // Check the target against the same authored hierarchy used
                        // for admission before reporting the containment mismatch.
                        let same_containment = Feature {
                            containment: existing.containment,
                            ..feature.clone()
                        };
                        let detail = if self.imported_assignment_shape(
                            owner,
                            &existing,
                            &same_containment,
                            true,
                        ) {
                            let qualifier = if existing.containment { "" } else { "not " };
                            format!(
                                "The existing reference '{}' is {qualifier}a containment reference.",
                                feature.name
                            )
                        } else {
                            self.alias_feature_type_error(&existing, &feature)
                        };
                        self.record_alias_feature_error(owner, &feature.name, detail, element);
                        return Ok(());
                    }
                    if existing.target != feature.target
                        && !self.imported_assignment_shape(owner, &existing, &feature, true)
                    {
                        let detail = self.alias_feature_type_error(&existing, &feature);
                        self.record_alias_feature_error(owner, &feature.name, detail, element);
                        return Ok(());
                    }
                }
                return Err(self.at(
                    element,
                    "Grammar assignment conflicts with the imported feature",
                ));
            }
            return Ok(());
        }
        if let Some(schema) = &self.skeleton
            && let Some(key) = self.key(schema, owner)
            && let Ok(inherited) = schema.effective_feature(key, &feature.name)
        {
            if !self
                .schema_feature(schema, key, &feature.name)?
                .is_some_and(|existing| {
                    if self.coalesce_generated_features && feature.reference {
                        self.imported_assignment_shape(owner, &existing, &feature, false)
                    } else {
                        existing.same_shape(&feature)
                    }
                })
            {
                return Err(self.at(
                    element,
                    "Assignment conflicts with the sealed inherited feature",
                ));
            }
            if let intersect_model::definitions::schema::MemberIdentity::Source { declaration } =
                inherited.identity
            {
                for origin in &feature.origins {
                    self.inherited_origins.push(InheritedOrigin {
                        declaration: declaration.clone(),
                        origin: origin.clone(),
                    });
                }
                // The shared compiler checks the inherited contract;
                // retain the assignment's correspondence without a duplicate declaration.
                return Ok(());
            }
        }
        let merge_assignments = self.coalesce_generated_features
            && matches!(
                element.value,
                ElementKind::Assignment { .. } | ElementKind::Action { .. }
            );
        if merge_assignments
            && !feature.reference
            && let Some((inherited, existing)) =
                self.inherited_generated_feature(owner, &feature)?
            && existing.target != feature.target
        {
            // A compatible inherited field already exists when this
            // assignment is visited. Keep its declared datatype identity.
            let inherited = inherited.clone();
            let source = self.source;
            let existing = self
                .record_mut(&inherited)
                .and_then(|record| record.features.iter_mut().find(|f| f.name == feature.name))
                .ok_or_else(|| {
                    Diagnostic::at_source(&source.id, 0, 1, "Missing inherited inferred feature")
                })?;
            existing.add_origins(feature.origins);
            return Ok(());
        }
        let source = self.source.id.uri.clone();
        let provenance = self.span(element);
        let existing = self.record(owner).and_then(|record| {
            record
                .features
                .iter()
                .enumerate()
                .find(|(_, field)| field.name == feature.name)
        });
        let existing = match existing {
            Some((index, prior))
                if prior.same_shape(&feature)
                    || (merge_assignments
                        && !prior.reference
                        && prior.same_configuration(&feature)
                        && self.same_scalar_codec(&prior.target, &feature.target)) =>
            {
                Some((index, None))
            }
            Some((index, prior))
                if merge_assignments && prior.reference && prior.same_configuration(&feature) =>
            {
                let target =
                    self.common_type(&[prior.target.clone(), feature.target.clone()], element)?;
                Some((index, Some(target)))
            }
            Some(_) => {
                return Err(Diagnostic::new(
                    &source,
                    element.start,
                    element.end,
                    "Conflicting inferred feature type/cardinality/containment",
                )
                .with_span(provenance.clone()));
            }
            None => None,
        };
        let record = self.record_mut(owner).ok_or_else(|| {
            Diagnostic::new(
                &source,
                element.start,
                element.end,
                "Missing generated class",
            )
            .with_span(provenance.clone())
        })?;
        if let Some((index, target)) = existing {
            let existing = &mut record.features[index];
            if let Some(target) = target {
                existing.target = target;
            }
            existing.add_origins(feature.origins);
        } else {
            if record.features.len() >= 16_384 {
                return Err(Diagnostic::new(
                    &source,
                    element.start,
                    element.end,
                    "Inferred feature budget exceeded",
                )
                .with_span(provenance.clone()));
            }
            record.features.push(feature);
        }
        Ok(())
    }
    fn features(
        &mut self,
        element: &Element,
        current: BTreeSet<TypeId>,
        root: &TypeId,
        origin_override: Option<&Element>,
    ) -> Result<BTreeSet<TypeId>> {
        match &element.value {
            ElementKind::Unordered(items) if self.unordered_groups => {
                let mut result = current;
                for member in items {
                    result = self.features(member, result, root, None)?;
                }
                Ok(result)
            }
            ElementKind::Sequence(items)
            | ElementKind::Guard {
                elements: items, ..
            } => {
                let mut result = current;
                for e in items {
                    result = self.features(e, result, root, None)?;
                }
                Ok(result)
            }
            ElementKind::Alternatives(items) => {
                let mut result = BTreeSet::new();
                for e in items {
                    result.extend(self.features(e, current.clone(), root, None)?);
                }
                Ok(result)
            }
            ElementKind::Group(e) | ElementKind::Predicate { element: e, .. } => {
                self.features(e, current, root, None)
            }
            ElementKind::Cardinality {
                element: e,
                operator,
            } => {
                let location = matches!(e.value, ElementKind::Assignment { .. }).then_some(element);
                let mut next = self.features(e, current.clone(), root, location)?;
                if self.imported_action_current_types
                    && matches!(
                        e.value,
                        ElementKind::Group(_) | ElementKind::Alternatives(_)
                    )
                {
                    // A repeated compound element can feed its result back to
                    // an action at the start of the next iteration.
                    let alternatives = matches!(
                        &e.value,
                        ElementKind::Group(inner)
                            if matches!(inner.value, ElementKind::Alternatives(_))
                    ) || matches!(e.value, ElementKind::Alternatives(_));
                    let optional = matches!(operator, '?' | '*');
                    if optional && alternatives {
                        next.extend(current.iter().cloned());
                    }
                    if matches!(operator, '*' | '+') && next != current {
                        self.features(e, next.clone(), root, None)?;
                    }
                    if optional && !alternatives {
                        next.extend(current);
                    }
                    return Ok(next);
                }
                Ok(if matches!(operator, '?' | '*') {
                    current
                } else {
                    next
                })
            }
            ElementKind::Assignment {
                feature,
                operator,
                value,
            } => {
                if self.explicit_parser_calls
                    && let Some(missing) =
                        linking_diagnostics::implicit_assignment_type(operator, value)
                    && !self
                        .fragment_scope
                        .as_ref()
                        .map_or_else(|| self.referenced_ecore(), |scope| scope.referenced_ecore)
                {
                    return Err(self.at(element, format!("Cannot resolve type {missing}")));
                }
                let (target, reference, containment) = if operator == "?=" {
                    (TypeId::builtin("EBoolean"), false, false)
                } else {
                    match self.value_type(value) {
                        Err(error)
                            if self.alias_feature_diagnostics.is_some()
                                && error.message.starts_with("Unknown value rule ") =>
                        {
                            return Ok(current);
                        }
                        result => result?,
                    }
                };
                let origin = self.origin(origin_override.unwrap_or(element), "Assignment");
                for owner in &current {
                    self.add_feature(
                        owner,
                        Feature {
                            name: feature.value.clone(),
                            target: target.clone(),
                            reference,
                            containment,
                            many: operator == "+=",
                            // Pinned EClassifierInfo.createStructuralFeature:
                            // only containment references remain unique when many.
                            unique: operator != "+=" || (reference && containment),
                            origins: vec![origin.clone()],
                        },
                        element,
                    )?;
                }
                Ok(current)
            }
            ElementKind::Action {
                ty,
                feature,
                operator,
            } => {
                let id = self.resolve(ty, None, ty)?;
                if let Some(feature) = feature {
                    let origin = self.origin(element, "Action");
                    // Imported features must accept each type held by current
                    // before the action replaces it with the new object.
                    let targets =
                        if self.imported_action_current_types && self.record(&id).is_none() {
                            current
                        } else {
                            BTreeSet::from([root.clone()])
                        };
                    for target in targets {
                        self.add_feature(
                            &id,
                            Feature {
                                name: feature.value.clone(),
                                target,
                                reference: true,
                                containment: true,
                                many: operator.as_deref() == Some("+="),
                                unique: true,
                                origins: vec![origin.clone()],
                            },
                            element,
                        )?;
                    }
                }
                Ok(BTreeSet::from([id]))
            }
            ElementKind::Call { rule, .. } => {
                if let Some(binding) = self
                    .binding(&rule.value)
                    .filter(|b| b.kind == RuleKind::Fragment)
                {
                    return if binding.wildcard {
                        self.fragment_features(rule, &binding, current, root)
                    } else {
                        Ok(current)
                    };
                }
                let id = self.value_rule_type(rule)?;
                Ok(if self.class(&id) {
                    BTreeSet::from([id])
                } else {
                    current
                })
            }
            ElementKind::Keyword(_) => Ok(current),
            _ => Err(self.at(element, "Unsupported model feature inference element")),
        }
    }
    fn infer_hierarchy(&mut self) -> Result<()> {
        for rule in &self.syntax.rules {
            if matches!(rule.value.kind, RuleKind::Parser | RuleKind::Fragment)
                && !rule.value.wildcard
            {
                let root = self.rule_type(&rule.value.name)?;
                if self.class(&root) {
                    self.hierarchy(&rule.value.body, BTreeSet::from([root.clone()]), &root)?;
                }
            }
        }
        Ok(())
    }

    fn infer_features(&mut self) -> Result<()> {
        let syntax = self.syntax;
        for rule in &syntax.rules {
            if matches!(rule.value.kind, RuleKind::Parser | RuleKind::Fragment)
                && !rule.value.wildcard
            {
                let root = self.rule_type(&rule.value.name)?;
                if self.class(&root) {
                    self.features(
                        &rule.value.body,
                        BTreeSet::from([root.clone()]),
                        &root,
                        None,
                    )?;
                }
            }
        }
        Ok(())
    }
    fn effective_feature(
        &self,
        owner: &TypeId,
        name: &str,
        active: &mut BTreeSet<TypeId>,
    ) -> Result<Option<Feature>> {
        if !active.insert(owner.clone()) {
            return Err(self.error("Cyclic inferred feature hierarchy"));
        }
        let result = if let Some(record) = self.record(owner) {
            if let Some(feature) = record.features.iter().find(|f| f.name == name) {
                Some(feature.clone())
            } else {
                let mut found = None;
                for parent in &record.parents {
                    if let Some(feature) = self.effective_feature(parent, name, active)? {
                        if let Some(prior) = &found {
                            let prior: &Feature = prior;
                            if !prior.same_shape(&feature) {
                                return Err(self.error("Incompatible inherited inferred features"));
                            }
                        } else {
                            found = Some(feature);
                        }
                    }
                }
                found
            }
        } else {
            self.imported_feature(owner, name)?
        };
        active.remove(owner);
        Ok(result)
    }
    fn inferred_feature_accepts(&self, field: &Feature, incoming: &Feature) -> bool {
        if field.same_shape(incoming) {
            return true;
        }
        if !field.same_configuration(incoming) {
            return false;
        }
        if !field.reference {
            return self.same_scalar_codec(&field.target, &incoming.target);
        }
        field.target == TypeId::builtin("EObject")
            || self.skeleton.as_ref().is_some_and(|schema| {
                self.key(schema, &incoming.target)
                    .zip(self.key(schema, &field.target))
                    .is_some_and(|(incoming, field)| schema.conforms(incoming, field))
            })
    }

    fn inherited_generated_feature(
        &self,
        child: &TypeId,
        feature: &Feature,
    ) -> Result<Option<(&TypeId, &Feature)>> {
        let Some(class) = self.record(child) else {
            return Ok(None);
        };
        let mut pending: Vec<_> = class.parents.iter().collect();
        let mut seen = BTreeSet::new();
        let mut owner = None;
        while let Some(candidate) = pending.pop() {
            if !seen.insert(candidate) {
                continue;
            }
            let Some(record) = self.record(candidate) else {
                if self.imported_feature(candidate, &feature.name)?.is_some() {
                    return Ok(None);
                }
                continue;
            };
            if let Some(inherited) = record
                .features
                .iter()
                .find(|field| field.name == feature.name)
            {
                if !inherited.same_configuration(feature)
                    || (!inherited.reference && !self.inferred_feature_accepts(inherited, feature))
                    || owner.is_some()
                {
                    return Ok(None);
                }
                owner = Some((candidate, inherited));
            } else {
                pending.extend(&record.parents);
            }
        }
        Ok(owner)
    }

    fn coalesce_inherited_generated_features(
        &mut self,
        classes: &[TypeId],
        element: &Element,
    ) -> Result<()> {
        let source = self.source;
        // Merge each ancestor before its descendants so widening follows the
        // same inherited feature through a chain of generated classes.
        let mut pending: Vec<_> = classes
            .iter()
            .rev()
            .cloned()
            .map(|id| (id, false))
            .collect();
        let mut visited = BTreeSet::new();
        while let Some((child, ready)) = pending.pop() {
            let Some(record) = self.record(&child) else {
                continue;
            };
            if !ready {
                if visited.insert(child.clone()) {
                    pending.push((child, true));
                    pending.extend(record.parents.iter().rev().cloned().map(|id| (id, false)));
                }
                continue;
            }
            let mut inherited = Vec::new();
            for (index, feature) in record.features.iter().enumerate() {
                if let Some((owner, original)) =
                    self.inherited_generated_feature(&child, feature)?
                {
                    let target = if feature.reference {
                        self.common_type(
                            &[original.target.clone(), feature.target.clone()],
                            element,
                        )?
                    } else {
                        // A pre-existing child declaration supplies the
                        // datatype when it is merged into the ancestor.
                        feature.target.clone()
                    };
                    inherited.push((index, owner.clone(), target));
                }
            }
            for (index, owner, target) in inherited.into_iter().rev() {
                let duplicate = self
                    .record_mut(&child)
                    .ok_or_else(|| {
                        Diagnostic::at_source(&source.id, 0, 1, "Missing inferred subclass")
                    })?
                    .features
                    .remove(index);
                let original = self
                    .record_mut(&owner)
                    .and_then(|ancestor| {
                        ancestor
                            .features
                            .iter_mut()
                            .find(|field| field.name == duplicate.name)
                    })
                    .ok_or_else(|| {
                        Diagnostic::at_source(
                            &source.id,
                            0,
                            1,
                            "Missing inferred inherited feature",
                        )
                    })?;
                original.target = target;
                original.add_origins(duplicate.origins);
            }
        }
        Ok(())
    }

    fn lift_declared_features(&mut self, classes: &[TypeId]) -> Result<()> {
        let indexes: BTreeMap<_, _> = classes
            .iter()
            .enumerate()
            .map(|(index, class)| (class, index))
            .collect();
        let mut children = vec![Vec::new(); classes.len()];
        let mut roots = Vec::new();
        for (index, class) in classes.iter().enumerate() {
            let record = self
                .record(class)
                .ok_or_else(|| self.error("Missing generated class"))?;
            let mut generated_parent = false;
            for parent in &record.parents {
                if let Some(&parent) = indexes.get(parent) {
                    children[parent].push(index);
                    generated_parent = true;
                }
            }
            if !generated_parent {
                roots.push(index);
            }
        }
        let element = Located {
            start: self.syntax.start,
            end: self.syntax.end,
            value: ElementKind::Keyword(syntax::SyntaxString(vec![])),
        };
        let mut pending: Vec<_> = roots
            .into_iter()
            .rev()
            .map(|index| (index, false))
            .collect();
        let mut visited = BTreeSet::new();
        let mut removals = BTreeMap::<usize, BTreeSet<String>>::new();
        while let Some((index, ready)) = pending.pop() {
            let children = &children[index];
            if !ready {
                if visited.insert(index) {
                    pending.push((index, true));
                    pending.extend(children.iter().rev().map(|&child| (child, false)));
                }
                continue;
            }
            let [first, others @ ..] = children.as_slice() else {
                continue;
            };
            let parent = &classes[index];
            let types: Vec<_> = children
                .iter()
                .map(|&child| classes[child].clone())
                .collect();
            if self.common_type(&types, &element)? != *parent {
                continue;
            }
            let fields = self
                .record(&classes[*first])
                .ok_or_else(|| self.error("Missing generated subclass"))?
                .features
                .clone();
            'feature: for mut field in fields {
                for &child in others {
                    let Some(other) =
                        self.effective_feature(&classes[child], &field.name, &mut BTreeSet::new())?
                    else {
                        continue 'feature;
                    };
                    if !self.inferred_feature_accepts(&other, &field) {
                        continue 'feature;
                    }
                    for origin in other.origins {
                        if !field.origins.contains(&origin) {
                            field.origins.push(origin);
                        }
                    }
                }
                let parent_field =
                    self.effective_feature(parent, &field.name, &mut BTreeSet::new())?;
                if parent_field
                    .as_ref()
                    .is_some_and(|existing| !self.inferred_feature_accepts(existing, &field))
                {
                    continue;
                }
                // A child shared by two parents must remain visible to both.
                for &child in children {
                    if self.record(&classes[child]).is_some_and(|record| {
                        record
                            .features
                            .iter()
                            .any(|declared| self.inferred_feature_accepts(&field, declared))
                    }) {
                        removals
                            .entry(child)
                            .or_default()
                            .insert(field.name.clone());
                    }
                }
                if let Some(existing) = parent_field {
                    field.target = existing.target;
                }
                self.add_feature(parent, field, &element)?;
            }
        }
        for (child, fields) in removals {
            if let Some(record) = self.record_mut(&classes[child]) {
                record
                    .features
                    .retain(|field| !fields.contains(&field.name));
            }
        }
        self.coalesce_inherited_generated_features(classes, &element)
    }

    fn lift_features(&mut self) -> Result<()> {
        let classes = self
            .packages
            .iter()
            .flat_map(|p| p.classifiers.iter())
            .filter(|c| c.kind == ClassifierKind::Class)
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        if self.coalesce_generated_features {
            return self.lift_declared_features(&classes);
        }
        // Each lift installs a parent declaration at most once and the
        // class/feature inventory bounds the loop.
        let mut lifted = BTreeSet::new();
        loop {
            let mut changed = false;
            for parent in &classes {
                let children = classes
                    .iter()
                    .filter(|id| self.record(id).is_some_and(|c| c.parents.contains(parent)))
                    .cloned()
                    .collect::<Vec<_>>();
                if children.len() < 2 {
                    continue;
                }
                let names = classes
                    .iter()
                    .filter_map(|id| self.record(id))
                    .flat_map(|c| c.features.iter().map(|f| f.name.clone()))
                    .collect::<BTreeSet<_>>();
                for name in names {
                    if lifted.contains(&(parent.clone(), name.clone())) {
                        continue;
                    }
                    let mut fields = vec![];
                    for child in &children {
                        if let Some(field) =
                            self.effective_feature(child, &name, &mut BTreeSet::new())?
                        {
                            fields.push(field);
                        } else {
                            break;
                        }
                    }
                    if fields.len() != children.len()
                        || !fields.iter().all(|f| f.same_shape(&fields[0]))
                    {
                        continue;
                    }
                    let mut field = fields[0].clone();
                    for other in fields.iter().skip(1) {
                        for origin in &other.origins {
                            if !field.origins.contains(origin) {
                                field.origins.push(origin.clone());
                            }
                        }
                    }
                    let node = Located {
                        start: self.syntax.start,
                        end: self.syntax.end,
                        value: (),
                    };
                    // Preserve the source order of first declaration on a parent.
                    let element = Located {
                        start: node.start,
                        end: node.end,
                        value: ElementKind::Keyword(syntax::SyntaxString(vec![])),
                    };
                    self.add_feature(parent, field, &element)?;
                    for child in &children {
                        if let Some(record) = self.record_mut(child) {
                            record.features.retain(|f| f.name != name);
                        }
                    }
                    lifted.insert((parent.clone(), name));
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        Ok(())
    }
    fn describe_grammar(
        &self,
        rules: BTreeMap<String, RuleBinding>,
        generated: Option<&emit::Generated>,
        unordered_rules: BTreeSet<String>,
    ) -> GrammarInference {
        GrammarInference {
            parameterized: parameter_program::requires(self.syntax),
            final_rules: self
                .syntax
                .rules
                .iter()
                .filter(|rule| rule.value.annotations.iter().any(|a| a.value == "Final"))
                .map(|rule| rule.value.name.value.clone())
                .collect(),
            source: self.source.id.clone(),
            name: self.syntax.name.value.clone(),
            metamodels: self.packages.clone(),
            generated_sources: generated
                .map(|sources| sources.sources.clone())
                .unwrap_or_default(),
            generated_origins: generated
                .map(|sources| sources.origins.clone())
                .unwrap_or_default(),
            rules,
            scope: self.local_scope(),
            unordered_rules,
        }
    }

    fn finish(
        self,
        select_imported_entry: bool,
        unordered_rules: BTreeSet<String>,
    ) -> Result<PreparedInference> {
        if let Some((index, _)) = self
            .packages
            .iter()
            .enumerate()
            .find(|(_, package)| package.classifiers.is_empty())
        {
            let message = "Pinned Xtext generated packages may not be empty";
            let declaration = self
                .syntax
                .metamodels
                .iter()
                .filter(|entry| entry.value.generated_name.is_some())
                .nth(index);
            return Err(match declaration {
                Some(declaration) if self.local_metamodel_aliases => {
                    self.at(&declaration.value.uri, message)
                }
                _ => self.error(message),
            });
        }
        let mut generated = emit::sources(&self)?;
        let mut effective_rules = self
            .inherited
            .map(|p| p.effective_rules().clone())
            .unwrap_or_default();
        let mut local_rules = BTreeMap::new();
        for rule in &self.syntax.rules {
            let target = if rule.value.wildcard {
                None
            } else {
                Some(self.rule_type(&rule.value.name)?)
            };
            let binding = RuleBinding {
                parameters: rule.value.parameters.clone().unwrap_or_default(),
                grammar: self.syntax.name.value.clone(),
                declaration: self.span(rule),
                kind: rule.value.kind,
                target,
                wildcard: rule.value.wildcard,
                implicit: rule.value.return_type.is_none(),
            };
            local_rules.insert(rule.value.name.value.clone(), binding.clone());
            effective_rules.insert(rule.value.name.value.clone(), binding);
        }
        let mut grammars = self
            .inherited
            .map(|p| p.grammars().to_vec())
            .unwrap_or_default();
        grammars.push(self.describe_grammar(local_rules, Some(&generated), unordered_rules));
        let mut inherited_origins = self
            .inherited
            .map(|p| p.inherited_origins().to_vec())
            .unwrap_or_default();
        inherited_origins.extend(self.inherited_origins.iter().cloned());
        let imported_target = if generated.selection.is_none() && select_imported_entry {
            self.syntax
                .rules
                .first()
                .and_then(|rule| effective_rules.get(&rule.value.name.value))
                .filter(|rule| rule.kind == RuleKind::Parser)
                .and_then(|rule| rule.target.as_ref())
        } else {
            None
        };
        let imported_entry = imported_target.and_then(|target| {
            if target != &TypeId::builtin("EObject") {
                return self.imported_class_declaration(target);
            }
            // EObject supplies the rule type. Anchor the schema in an
            // authored model package and retain all selected classifiers.
            effective_rules
                .values()
                .filter(|rule| rule.kind == RuleKind::Parser)
                .filter_map(|rule| {
                    let declaration = self.imported_class_declaration(rule.target.as_ref()?)?;
                    Some((rule, declaration))
                })
                .min_by_key(|(rule, _)| {
                    (
                        rule.declaration.source != self.source.id,
                        rule.declaration.start,
                    )
                })
                .map(|(_, declaration)| declaration)
                .or_else(|| {
                    self.imports.iter().find_map(|schema| {
                        schema.declarations.iter().find_map(|(key, declaration)| {
                            (declaration.namespace == schema.uri
                                && schema.classes.contains_key(key))
                            .then_some(declaration)
                        })
                    })
                })
        });
        let uses_imported_entry = imported_entry.is_some();
        let mut selection = generated.selection.or_else(|| {
            imported_entry.map(|entry| (entry.source.clone(), entry.namespace.clone()))
        });
        if selection.is_none() && imported_target == Some(&TypeId::builtin("EObject")) {
            // A standalone parser has no authored model package. Give the
            // existing materializer an empty Rcore package; the requested
            // EObject still comes from the exact standard declaration.
            let namespace = format!("urn:intersect:inferred:{}:standalone", self.context);
            let mut source = DefinitionSource::new(
                format!("intersect-inferred:{}:standalone.rcore", self.context),
                SourceKind::Rcore,
                format!(
                    "rcore 1; package standalone version \"1\"; metamodel \"{namespace}\" prefix standalone {{}}"
                ),
            );
            source.dependencies.push(self.source.id.clone());
            selection = Some((source.id.clone(), namespace));
            generated.bundle.sources.push(source);
            generated
                .bundle
                .validate()
                .map_err(|error| self.error(error))?;
        }
        // An authored library can generate datatype declarations without
        // offering a production parser. Keep its sources for the consumer
        // instead of materializing an empty object-class selection here.
        let selection =
            selection.filter(|_| !self.local_metamodel_aliases || self.has_production_rule());
        let Some((entry, namespace)) = selection else {
            return Ok(PreparedInference::Library(Box::new(LibraryInference {
                source: self.source.id.clone(),
                bundle: generated.bundle,
                grammars,
                effective_rules,
                recovered_headers: BTreeSet::new(),
                classifiers: self
                    .types
                    .into_iter()
                    .map(|(id, mut info)| {
                        info.generated = None;
                        if !self.infer_generic_imports {
                            info.imported = None;
                        }
                        (id, info)
                    })
                    .collect(),
                imports: if self.infer_generic_imports {
                    self.imports
                } else {
                    vec![]
                },
                generic_schemas: self.generic_schemas,
            })));
        };
        let requested =
            self.inferred_runtime_types(&generated.bundle, &entry, uses_imported_entry)?;
        let limits = ParseLimits {
            source_bytes: self.limits.source_bytes,
        };
        let mut schema = self
            .prepare_inferred_structure(
                StructureSelection {
                    bundle: &generated.bundle,
                    entry: &entry,
                    namespace: &namespace,
                    materialized_types: &requested,
                },
                limits,
            )
            .map_err(|error| emit::diagnostic(&self, &generated.origins, &error))?;
        if self.local_metamodel_aliases {
            emit::retain_rule_enumerations(
                &mut schema,
                &generated.bundle,
                &entry,
                &grammars,
                &self.types,
                self.limits,
            )
            .map_err(|error| self.error(error))?;
        }
        let diagnostic_origins = grammars
            .iter()
            .flat_map(|g| g.generated_origins.iter().cloned())
            .collect();
        Ok(PreparedInference::Model(Box::new(InferredMetamodels {
            original: self.source.clone(),
            metamodels: self.packages,
            generated_sources: generated.sources,
            origins: generated.origins,
            bundle: generated.bundle,
            entry_source: entry,
            namespace,
            schema,
            materialized_types: requested,
            grammars,
            effective_rules,
            inherited_origins,
            diagnostic_origins,
            has_generic_imports: !self.generic_schemas.is_empty(),
        })))
    }

    fn inferred_runtime_types(
        &self,
        bundle: &DefinitionBundle,
        entry: &SourceId,
        uses_imported_entry: bool,
    ) -> Result<Vec<intersect_model::definitions::generic_types::RuntimeType>> {
        let resources = ResourceSet::new_with_limits(
            bundle,
            intersect_model::definitions::ecore::ParseLimits {
                source_bytes: self.limits.source_bytes,
            },
        )
        .map_err(|e| self.error(e.to_string()))?;
        let mut requested = Vec::new();
        let eobject = TypeId::builtin("EObject");
        if self.coalesce_generated_features
            && (self.rules.values().any(|target| target == &eobject)
                || self.inherited.is_some_and(|parent| {
                    parent.effective_rules().values().any(|rule| {
                        rule.kind == RuleKind::Parser && rule.target.as_ref() == Some(&eobject)
                    })
                }))
        {
            use intersect_model::definitions::{generic_types, schema};
            let declaration =
                schema::eobject_reference_top_declaration().map_err(|e| self.error(e))?;
            requested.push(
                generic_types::RuntimeType::new(generic_types::Type::Classifier {
                    declaration,
                    arguments: vec![],
                    raw: false,
                })
                .map_err(|e| self.error(e))?,
            );
        }
        for (id, info) in &self.types {
            if info.kind != ClassifierKind::Class || id.namespace == ECORE {
                continue;
            }
            if let Some((index, key)) = &info.imported
                && let Some(projection) = self.imports[*index].instantiations.get(key)
            {
                requested.push(projection.clone());
                continue;
            }
            let imported = info.imported.as_ref().and_then(|(index, key)| {
                (uses_imported_entry || self.generic_schemas.contains(index))
                    .then(|| self.imports[*index].declarations.get(key))
                    .flatten()
            });
            let declaration = if let Some(declaration) = imported {
                intersect_model::definitions::resources::DeclarationId {
                    source: declaration.source.clone(),
                    path: declaration.path.clone(),
                }
            } else {
                resources
                    .resolve(entry, &id.identity())
                    .map_err(|e| self.error(e))?
            };
            requested.push(
                intersect_model::definitions::generic_types::RuntimeType::new(
                    intersect_model::definitions::generic_types::Type::Classifier {
                        declaration,
                        arguments: vec![],
                        raw: false,
                    },
                )
                .map_err(|e| self.error(e))?,
            );
        }
        if self.infer_generic_imports && !self.imports.is_empty() {
            generic_imports::expand_runtime_types(
                bundle,
                &resources,
                &mut requested,
                self.conversions,
                intersect_model::definitions::ecore::ParseLimits {
                    source_bytes: self.limits.source_bytes,
                },
            )
            .map_err(|error| self.error(error))?;
        }
        Ok(requested)
    }
}

/// Source inputs for the language-owned inference frontend. Deserializing these
/// inputs authorizes no metadata; compile always rebuilds definitions and text.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InferenceRequest {
    pub version: u32,
    pub bundle: DefinitionBundle,
    pub grammar: SourceId,
}
/// Validated in-process language result. Adapter replay uses the original request,
/// never the serialized generated schema or grammar. The package also retains
/// those inputs for language-owned replay. Archive/Toolkit adoption is separate.
pub struct InferredLanguage {
    request: InferenceRequest,
    definitions: InferredMetamodels,
    package: crate::package::Package,
}
impl InferenceRequest {
    pub fn compile(
        &self,
        limits: SourceLimits,
    ) -> std::result::Result<InferredLanguage, Vec<Diagnostic>> {
        self.compile_with_context(limits, &[], None, None)
    }
    /// Explicit source-bound requirements and caller-owned executable conversions.
    /// A behavior selection is part of the original replay recipe, not cached IR.
    pub fn compile_with_context(
        &self,
        limits: SourceLimits,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
        behavior: Option<&SourceId>,
    ) -> std::result::Result<InferredLanguage, Vec<Diagnostic>> {
        self.compile_with_selected_profile(limits, None, settings, conversions, behavior)
    }
    /// Select the general native source profile explicitly. Historical callers
    /// and recipes retain their original inference capability selection.
    pub fn compile_with_selected_profile(
        &self,
        limits: SourceLimits,
        selected: Option<grammar::Profile>,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
        behavior: Option<&SourceId>,
    ) -> std::result::Result<InferredLanguage, Vec<Diagnostic>> {
        self.compile_with_options(
            limits,
            selected,
            Default::default(),
            settings,
            conversions,
            behavior,
        )
    }

    /// Compile a NativeV82 source recipe with Xtext's case-insensitive parser keywords.
    /// Terminal rules retain their authored character sets.
    pub fn compile_with_case_insensitive_keywords(
        &self,
        limits: SourceLimits,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
        behavior: Option<&SourceId>,
    ) -> std::result::Result<InferredLanguage, Vec<Diagnostic>> {
        self.compile_with_generator_options(
            limits,
            grammar::GeneratorOptions {
                case_insensitive_keywords: true,
                ..Default::default()
            },
            settings,
            conversions,
            behavior,
        )
    }

    /// Compile NativeV82 source with explicit runtime parser-generator options.
    pub fn compile_with_generator_options(
        &self,
        limits: SourceLimits,
        options: grammar::GeneratorOptions,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
        behavior: Option<&SourceId>,
    ) -> std::result::Result<InferredLanguage, Vec<Diagnostic>> {
        self.compile_with_options(
            limits,
            Some(grammar::Profile::NativeV82),
            options,
            settings,
            conversions,
            behavior,
        )
    }

    pub(crate) fn compile_with_options(
        &self,
        limits: SourceLimits,
        selected: Option<grammar::Profile>,
        options: grammar::GeneratorOptions,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
        behavior: Option<&SourceId>,
    ) -> std::result::Result<InferredLanguage, Vec<Diagnostic>> {
        if selected.is_some_and(|profile| profile != grammar::Profile::NativeV82)
            || (options != grammar::GeneratorOptions::default() && selected.is_none())
        {
            return Err(vec![Diagnostic::at_source(
                &self.grammar,
                0,
                1,
                "Explicit general inference requires NativeV82",
            )]);
        }
        self.validate_version()?;
        if behavior.is_none()
            && settings
                .iter()
                .flat_map(|contract| &contract.sources)
                .any(|id| {
                    self.bundle
                        .source(id)
                        .is_ok_and(|source| source.kind == SourceKind::RcoreBehavior)
                })
        {
            return Err(vec![Diagnostic::at_source(
                &self.grammar,
                0,
                1,
                "Inferred settings referencing Rcore behavior require an explicit behavior source",
            )]);
        }
        if let Some(id) = behavior {
            self.bundle
                .validate()
                .map_err(|e| vec![Diagnostic::at_source(id, 0, 1, e).with_context(id)])?;
            let source = self
                .bundle
                .source(id)
                .map_err(|e| vec![Diagnostic::at_source(id, 0, 1, e)])?;
            if !matches!(source.kind, SourceKind::Rcore | SourceKind::RcoreBehavior) {
                return Err(vec![Diagnostic::at_source(
                    id,
                    0,
                    source.text.len(),
                    "Selected inference behavior must be an authored Rcore source",
                )]);
            }
            let mut reached = BTreeSet::new();
            let mut pending = vec![self.grammar.clone()];
            while let Some(next) = pending.pop() {
                if reached.insert(next.clone()) {
                    pending.extend(
                        self.bundle
                            .source(&next)
                            .map_err(|e| vec![Diagnostic::at_source(&next, 0, 1, e)])?
                            .dependencies
                            .iter()
                            .cloned(),
                    );
                }
            }
            if !reached.contains(id) {
                return Err(vec![Diagnostic::at_source(
                    id,
                    0,
                    1,
                    "Selected inference behavior is not an exact grammar dependency",
                )]);
            }
        }
        let definitions = match selected {
            Some(profile) => sources::infer_with_profile_report(
                &self.bundle,
                &self.grammar,
                limits,
                profile,
                conversions,
            )
            .map_err(grammar::SourceAdmissionFailure::into_diagnostics),
            None => {
                sources::infer_with_conversions(&self.bundle, &self.grammar, limits, conversions)
                    .map_err(|e| vec![e])
            }
        }?;
        let program = parameter_program::prepare(&definitions, limits).map_err(|e| vec![e])?;
        let profile = selected.unwrap_or(if program.is_some() {
            grammar::Profile::NativeV57
        } else {
            grammar::Profile::NativeV56
        });
        let policy = crate::package::CompilationSourcePolicy {
            structure_bytes: limits.source_bytes,
            xtext_bytes: limits.source_bytes,
            xtext_declarations: limits.declarations,
        };
        let mut package = compiler::compile_inferred_structure(
            crate::package::BundleCompilation {
                materialized_types: definitions.materialized_types.clone(),
                bundle: definitions.bundle.clone(),
                ecore: definitions.entry_source.clone(),
                namespace: definitions.namespace.clone(),
                xtext: None,
                rcore_behavior: behavior.unwrap_or(&definitions.entry_source).clone(),
            },
            profile,
            settings,
            conversions,
            policy,
            behavior.is_some(),
        )
        .map_err(|errors| {
            errors
                .into_iter()
                .map(|error| emit::project_diagnostic(error, &definitions.diagnostic_origins))
                .collect::<Vec<_>>()
        })?;
        if profile == grammar::Profile::NativeV82 {
            emit::copy_rule_enumerations(&mut package.schema, &definitions.schema)
                .map_err(|error| vec![Diagnostic::at_source(&self.grammar, 0, 1, error)])?;
        }
        let (mut grammar, generated) = self.compile_grammar(
            &definitions,
            program,
            &mut package.schema,
            profile,
            options,
            limits,
            settings,
            conversions,
        )?;
        // Inference retains the generator option in its original recipe.
        grammar.case_insensitive_keywords = false;
        grammar.parser_backtracking = false;
        grammar.parser_lookahead = None;
        package.grammar = Some(grammar);
        for source in generated {
            package
                .sources
                .insert(format!("generated:xtext:{}", source.id.uri), source.text);
        }
        package
            .sources
            .insert("xtext".into(), definitions.original.text.clone());
        package.compilation = None;
        package.xtext_inference = Some(crate::package::XtextInferenceInputs {
            profile: selected,
            case_insensitive_keywords: options.case_insensitive_keywords,
            parser_backtracking: options.parser_backtracking,
            parser_lookahead: options.parser_lookahead,
            version: self.version,
            bundle: self.bundle.clone(),
            grammar: self.grammar.clone(),
            behavior: behavior.cloned(),
        });
        Ok(InferredLanguage {
            request: self.clone(),
            definitions,
            package,
        })
    }

    /// Check declarative grammar admission with NativeV82 using freshly inferred
    /// structural definitions. The result reports grammar diagnostics independently
    /// of the host's model behavior. Use executable compilation to check both.
    pub fn validate_grammar(
        &self,
        limits: SourceLimits,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    ) -> std::result::Result<(), Vec<Diagnostic>> {
        self.validate_version()?;
        let profile = grammar::Profile::NativeV82;
        let definitions = sources::infer_with_profile_report(
            &self.bundle,
            &self.grammar,
            limits,
            profile,
            conversions,
        )
        .map_err(grammar::SourceAdmissionFailure::into_diagnostics)?;
        let program =
            parameter_program::prepare(&definitions, limits).map_err(|error| vec![error])?;
        let mut schema = definitions.schema.clone();
        self.compile_grammar(
            &definitions,
            program,
            &mut schema,
            profile,
            Default::default(),
            limits,
            settings,
            conversions,
        )
        .map(|_| ())
    }

    fn validate_version(&self) -> std::result::Result<(), Vec<Diagnostic>> {
        if self.version != 1 {
            return Err(vec![
                Diagnostic::new(
                    &self.grammar.uri,
                    0,
                    1,
                    "Unsupported inference request version",
                )
                .with_context(&self.grammar),
            ]);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)] // Shared grammar compilation for syntax admission and strict replay.
    fn compile_grammar(
        &self,
        definitions: &InferredMetamodels,
        program: Option<parameter_program::Program>,
        schema: &mut Schema,
        profile: grammar::Profile,
        options: grammar::GeneratorOptions,
        limits: SourceLimits,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    ) -> std::result::Result<(grammar::Grammar, Vec<DefinitionSource>), Vec<Diagnostic>> {
        let mut diagnostic_origins = definitions.diagnostic_origins.clone();
        if let Some(program) = &program {
            diagnostic_origins.extend(program.origins.iter().cloned());
        }
        let bindings = definitions
            .grammars
            .iter()
            .map(|source| grammar::GeneratedRuleTypes {
                source: source.source.clone(),
                types: source
                    .rules
                    .iter()
                    .filter_map(|(name, binding)| {
                        binding.target.as_ref().map(|target| {
                            (
                                name.clone(),
                                (target.namespace.clone(), target.name.clone()),
                            )
                        })
                    })
                    .collect(),
            })
            .collect::<Vec<_>>();
        let program_bundle = program
            .as_ref()
            .map_or(&definitions.bundle, |program| &program.bundle);
        let program_entry = program
            .as_ref()
            .map_or(&definitions.original.id, |program| &program.entry);
        let program_bindings = program
            .as_ref()
            .map_or(bindings.as_slice(), |program| program.bindings.as_slice());
        let empty_producers = BTreeMap::new();
        let program_producers = program
            .as_ref()
            .map_or(&empty_producers, |program| &program.producers);
        let source_program = grammar::SourceProgram {
            bindings: program_bindings,
            producers: program_producers,
        };
        let validate = |bundle: &DefinitionBundle, entry: &SourceId, limits: SourceLimits| {
            let original = self
                .bundle
                .source(entry)
                .map_err(|e| Diagnostic::at_source(entry, 0, 1, e))?;
            if bundle
                .source(entry)
                .map_err(|e| Diagnostic::at_source(entry, 0, 1, e))?
                != original
            {
                return Err(Diagnostic::at_source(
                    entry,
                    0,
                    1,
                    "Generated program changed its original inference source",
                ));
            }
            // Validate the original source world. The generated bundle also
            // contains derived namespace bindings, which are not authored inputs.
            sources::prepare_with_profile_and_conversions(
                &self.bundle,
                entry,
                limits,
                profile,
                conversions,
            )
            .map(|_| ())
        };
        let program_profile = if options == grammar::GeneratorOptions::default() {
            profile
        } else {
            grammar::Profile::NativeV82
        };
        let validate_authored: Option<&grammar::AuthoredSourceValidator<'_>> =
            (program_profile == grammar::Profile::NativeV82).then_some(&validate);
        let mut grammar = grammar::compile_source_program_context(
            program_bundle,
            program_entry,
            schema,
            program_profile,
            limits,
            settings,
            grammar::SourceProgramContext {
                program: &source_program,
                validate_authored,
                conversions,
                authored_source_limits: limits,
                options,
                work_budget: grammar::GrammarAnalysisWorkBudget::default(),
            },
        )
        .map_err(|error| {
            error
                .into_diagnostics()
                .into_iter()
                .map(|diagnostic| emit::project_diagnostic(diagnostic, &diagnostic_origins))
                .collect::<Vec<_>>()
        })?;
        let generated = if let Some(mut program) = program {
            program.attach_parameter_metadata(&mut grammar);
            program.generated
        } else {
            Vec::new()
        };
        Ok((grammar, generated))
    }
}
impl InferredLanguage {
    pub fn into_package(self) -> crate::package::Package {
        self.package
    }
    pub fn package(&self) -> &crate::package::Package {
        &self.package
    }
    pub fn definitions(&self) -> &InferredMetamodels {
        &self.definitions
    }
    pub fn request(&self) -> &InferenceRequest {
        &self.request
    }
    pub fn recompile(&self, limits: SourceLimits) -> std::result::Result<Self, Vec<Diagnostic>> {
        self.recompile_with_context(limits, &[], None)
    }
    pub fn recompile_with_context(
        &self,
        limits: SourceLimits,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    ) -> std::result::Result<Self, Vec<Diagnostic>> {
        let inputs = self.package.xtext_inference.as_ref();
        self.request.compile_with_options(
            limits,
            inputs.and_then(|inputs| inputs.profile),
            inputs.map_or_else(Default::default, |inputs| inputs.generator_options()),
            settings,
            conversions,
            inputs.and_then(|inputs| inputs.behavior.as_ref()),
        )
    }
}

#[cfg(test)]
mod nominal_feature_identity_controls {
    use super::*;
    use intersect_model::definitions::resources::DeclarationId;

    #[test]
    fn exact_standard_and_same_name_source_declarations() {
        let standard = compiler::standard_datatype_source();
        let bundle = DefinitionBundle {
            version: 1,
            sources: vec![],
            namespaces: vec![],
        };
        let exact = DeclarationId {
            source: standard.id.clone(),
            path: vec![39],
        };
        assert_eq!(
            source_datatype_identity(&bundle, &exact, "EJavaObject", SourceLimits::default())
                .unwrap(),
            TypeId::builtin("EJavaObject")
        );
        let source = DefinitionSource::new(
            "memory:nominal-identity/lookalike.ecore",
            SourceKind::Ecore,
            r#"<e:EPackage xmlns:e="http://www.eclipse.org/emf/2002/Ecore" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" name="other" nsURI="urn:other" nsPrefix="o"><eClassifiers xsi:type="e:EDataType" name="EJavaObject" instanceClassName="java.lang.Object"/><eClassifiers xsi:type="e:EClass" name="ClassValue"/></e:EPackage>"#,
        );
        let bundle = DefinitionBundle {
            version: 1,
            sources: vec![source.clone()],
            namespaces: vec![],
        };
        let other = DeclarationId {
            source: source.id.clone(),
            path: vec![0],
        };
        let id = source_datatype_identity(&bundle, &other, "EJavaObject", SourceLimits::default())
            .unwrap();
        assert_eq!(id.namespace, "urn:other");
        assert_ne!(id, TypeId::builtin("EJavaObject"));
        assert!(
            source_datatype_identity(
                &bundle,
                &other,
                "__standard_EJavaObject",
                SourceLimits::default()
            )
            .is_err()
        );
        let class = DeclarationId {
            source: source.id.clone(),
            path: vec![1],
        };
        assert!(
            source_datatype_identity(&bundle, &class, "ClassValue", SourceLimits::default())
                .is_err()
        );
        let mut stale = other;
        stale.source.sha256 = "0".repeat(64);
        assert!(
            source_datatype_identity(&bundle, &stale, "EJavaObject", SourceLimits::default())
                .is_err()
        );
    }
    #[test]
    fn declaration_identity_resolution_keeps_exact_source_limit() {
        let source = compiler::standard_datatype_source();
        let bundle = DefinitionBundle {
            version: 1,
            sources: vec![],
            namespaces: vec![],
        };
        let id = DeclarationId {
            source: source.id.clone(),
            path: vec![39],
        };
        assert!(
            source_datatype_identity(
                &bundle,
                &id,
                "EJavaObject",
                SourceLimits {
                    source_bytes: source.text.len(),
                    ..SourceLimits::default()
                }
            )
            .is_ok()
        );
        assert!(
            source_datatype_identity(
                &bundle,
                &id,
                "EJavaObject",
                SourceLimits {
                    source_bytes: source.text.len() - 1,
                    ..SourceLimits::default()
                }
            )
            .is_err()
        );
    }
}
