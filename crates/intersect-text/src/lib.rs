//! Handwritten Xtext interpreter and explicit unique-name scope policy.
//! Shared Rcore execution belongs to intersect-model.
//! It consumes compiled definitions; it does not implement KerML/SysML policy.
//!
//! # Application APIs
//! Start with [`compiler::compile_rcore_project`], [`Source`] and [`evaluate`].
//! Use [`document`], [`source_edit`] and [`serialization`] for editing, and
//! [`distribution`] for source-authoritative language archives.
//!
//! # Retained component sessions
//! With the `components` feature, `components::ComponentSession` retains saved
//! and current editor text. An installed language adapter analyzes the buffers
//! against host-prepared dependencies. Prepare a usage change against an exact
//! lock, then adopt the candidate at the same session revision.
//!
//! # Advanced extension contracts
//! [`extensions`] separates getter activation and runtime-guarded execution
//! from ordinary evaluation, and identifies the owning provider/policy modules.
use crate::package::Package;
use intersect_model::core::storage::{self, ModelRead, ModelStore, Query};
use intersect_model::core::{
    frozen::{FrozenStore, Metamodel},
    model::Model,
};
pub mod compiler;
pub mod distribution;
pub mod grammar;
pub mod preparation;

/// Identity of Xtext's own package inputs, enabled features and available lock
/// context, computed by the host-only build-support package. Recipe v3 no longer
/// scans model's sources. Use [`compiler_identity`] for combined compiler output
/// or [`compiler_cache_identity`] for profile/provider-specific host caches.
pub const SOURCE_IDENTITY: &str = env!("INTERSECT_TEXT_SOURCE_IDENTITY");
/// Installed language package release, independent of the model package release.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
mod identity;
use crate::grammar::Expr;
use crate::grammar::Kind;
use crate::grammar::Token;
use crate::grammar::token_cursor::TokenCursor;
pub use identity::{CACHE_IDENTITY_RECIPE, compiler_cache_identity, compiler_identity};
use intersect_model::definitions::schema::Diagnostic;
use intersect_model::definitions::schema::Expression;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
mod datatype_text;
pub mod document;
pub mod draft;
pub mod entry;
pub mod inference;
pub mod linking;
pub mod migration;
pub mod package;
use linking::ReferenceCandidates;
pub mod extensions;
mod rcore_getters;
pub mod rcore_scopes;
mod rule_trampoline;
pub mod serialization;
pub mod source_edit;
pub mod text_services;
pub use inference::ordinary;
mod replay;
use datatype_text::{DatatypeText, TextCheckpoint};
use intersect_model::initialization;
use intersect_model::query;
pub mod setting;
pub use replay::{
    compile_inputs_with_context as compile_inference_inputs_with_context, recompile,
    recompile_with_context, recompile_with_source_policy,
};

mod bounded_runtime;
#[cfg(test)]
mod bounded_runtime_tests;
mod resource_accounting;
pub mod rule_conversion;

#[cfg(test)]
mod resource_accounting_tests;

#[cfg(test)]
mod document_tests;
#[cfg(test)]
mod index_policy_tests;
#[cfg(test)]
mod linking_tests;
#[cfg(test)]
mod owned_rule_spans_tests;
#[cfg(test)]
mod parser_tests;
#[cfg(test)]
mod source_edit_tests;

#[cfg(test)]
fn compile_migrated_fixture(
    ecore: &str,
    xtext: &str,
    behavior: &str,
) -> Result<Package, Vec<Diagnostic>> {
    compile_migrated_fixture_with_profile(ecore, xtext, behavior, grammar::Profile::default())
}
#[cfg(test)]
fn compile_migrated_fixture_with_profile(
    ecore: &str,
    xtext: &str,
    behavior: &str,
    profile: grammar::Profile,
) -> Result<Package, Vec<Diagnostic>> {
    use intersect_model::definitions::bundle::{DefinitionSource, SourceKind};
    let report = intersect_model::migration::migrate_ecore(
        DefinitionSource::new("memory:oracle.ecore", SourceKind::Ecore, ecore),
        "memory:fixture.rcore",
    )
    .map_err(|error| {
        vec![Diagnostic::new(
            "ecore",
            error.span.start,
            error.span.end,
            error.message,
        )]
    })?;
    let converted = report.converted.ok_or_else(|| {
        vec![Diagnostic::new(
            "ecore",
            0,
            ecore.len(),
            format!("Fixture migration failed: {:?}", report.issues),
        )]
    })?;
    compiler::compile_rcore_with_profile(&converted.text, Some(xtext), Some(behavior), profile)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Source {
    pub uri: String,
    pub text: String,
}

fn parsed_object_index(uri: &str, id: &str) -> Option<usize> {
    id.strip_prefix(uri)?.strip_prefix('#')?.parse().ok()
}

#[cfg(feature = "components")]
pub mod components;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reference {
    pub uri: String,
    pub start: usize,
    pub end: usize,
    pub target: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Evaluation {
    pub model: Model,
    pub diagnostics: Vec<Diagnostic>,
    pub references: Vec<Reference>,
    pub derived: BTreeMap<String, BTreeMap<String, Value>>,
}
/// Host-selected deterministic evaluation budgets. `None` removes that ceiling.
/// These are not memory quotas; hosts must manage cancellation and memory separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvaluationLimits {
    pub resources: Option<usize>,
    pub input_bytes: Option<usize>,
    pub elements_per_resource: Option<usize>,
    pub tokens_per_resource: Option<usize>,
    pub steps_per_resource: Option<usize>,
    pub nesting: usize,
}
impl EvaluationLimits {
    /// No size or step ceiling. Keep the recursive parser's nesting protection.
    pub const fn native() -> Self {
        Self {
            resources: None,
            input_bytes: None,
            elements_per_resource: None,
            tokens_per_resource: None,
            steps_per_resource: None,
            nesting: 64,
        }
    }
    /// The browser workbench's original resource policy.
    pub const fn workbench() -> Self {
        Self {
            resources: Some(8),
            input_bytes: Some(256_000),
            elements_per_resource: Some(512),
            tokens_per_resource: Some(50_000),
            steps_per_resource: Some(100_000),
            nesting: 64,
        }
    }
}
impl Default for EvaluationLimits {
    fn default() -> Self {
        Self::native()
    }
}
#[derive(Clone)]
struct Pending {
    // A resource's references repeat their owner, feature, target class and
    // URI; each spelling is shared rather than copied per reference.
    owner: std::rc::Rc<str>,
    field: std::rc::Rc<str>,
    spelling: String,
    exact_spelling: Option<Box<Value>>,
    target: std::rc::Rc<str>,
    uri: std::rc::Rc<str>,
    start: usize,
    end: usize,
    index: Option<usize>,
    computed: Option<setting::ReferenceAssignment>,
    active: bool,
    conversion_error: Option<String>,
}
#[derive(Debug)]
struct ReferenceSpelling {
    text: String,
    exact: Option<Box<Value>>,
    start: usize,
    end: usize,
    conversion_error: Option<String>,
}
impl ReferenceSpelling {
    fn matched(text: String, start: usize, end: usize) -> Self {
        Self {
            text,
            exact: None,
            start,
            end,
            conversion_error: None,
        }
    }
}
#[derive(Debug)]
enum ParseError {
    Syntax(String),
    Budget(String),
    Storage(String),
    Construction {
        message: String,
        start: usize,
    },
    /// Runtime prediction could not choose one alternative for the actual
    /// input. Not a syntax error (no recovery or backtracking hides it), but
    /// located: the machine records the decision's first token in
    /// `diagnostic_position` and the resource is rejected with a diagnostic.
    Ambiguous(String),
    ReferenceConversion {
        message: String,
        start: usize,
        end: usize,
    },
}
impl ParseError {
    fn message(self) -> String {
        match self {
            Self::Syntax(message)
            | Self::Budget(message)
            | Self::Storage(message)
            | Self::Construction { message, .. }
            | Self::Ambiguous(message)
            | Self::ReferenceConversion { message, .. } => message,
        }
    }
}
// ModelStore savepoints own model rollback; this journal only restores parser-local references.
enum Undo<'a> {
    Scalar {
        owner: usize,
        field: &'a str,
        unresolved: Option<usize>,
    },
    ContainmentView,
}
// Origin travels with the actual current-object slot, including rollback.
// An assigned child value uses a separate slot and cannot replace caller origin.
#[derive(Clone, Copy)]
struct Current {
    index: usize,
    delegated: bool,
    from_unordered_group: bool,
}
impl Current {
    fn local(index: usize) -> Self {
        Self {
            index,
            delegated: false,
            from_unordered_group: false,
        }
    }
    fn called(index: usize) -> Self {
        Self {
            index,
            delegated: true,
            from_unordered_group: false,
        }
    }
}
// Canonical object-rule context shared by literal and suspended execution.
struct CurrentRulePhase<'a> {
    current: Option<Current>,
    previous_construction: Option<(&'a str, usize)>,
    entry_token: usize,
    start: usize,
    undo_start: usize,
    profile: grammar::Profile,
}
// The same once() envelope is retained across a tail dispatch.
enum OncePhase<'a> {
    FollowCall,
    Document {
        previous_origin: Option<&'a str>,
        previous_feature: Option<(usize, &'a str)>,
        captured_node: Option<intersect_model::core::text_document::NodeId>,
        node: Option<intersect_model::core::text_document::NodeId>,
    },
}

/// The allocation count and a detached-object marker travel together through
/// parser savepoints. Keep both in the existing count word.
#[derive(Clone, Copy, Default)]
struct ParsedElements(usize);

impl ParsedElements {
    fn count(self) -> usize {
        self.0 >> 1
    }

    fn after_allocation(self) -> Result<Self, ParseError> {
        self.0
            .checked_add(2)
            .map(Self)
            .ok_or_else(|| ParseError::Budget("Model element count overflow".into()))
    }

    fn record_replacement(&mut self, replaced: bool) {
        self.0 |= usize::from(replaced);
    }

    fn has_superseded_current(self) -> bool {
        self.0 & 1 != 0
    }
}

type ModelDatatype = intersect_model::definitions::datatypes::Datatype;

#[derive(Clone, Copy)]
enum DatatypeCapture<'a> {
    Destination(&'a ModelDatatype),
    Span(usize, usize),
    RecoveredEmpty(usize),
}

impl DatatypeCapture<'_> {
    fn span(self) -> Option<(usize, usize)> {
        match self {
            Self::Span(start, end) => Some((start, end)),
            Self::RecoveredEmpty(at) => Some((at, at)),
            Self::Destination(_) => None,
        }
    }
}

enum RecoveryMark {
    Document(document::Mark),
    Compact {
        repairs: usize,
        last_resync: Option<usize>,
        report_after_match: usize,
    },
}

impl RecoveryMark {
    fn document(&self) -> Option<&document::Mark> {
        match self {
            Self::Document(mark) => Some(mark),
            Self::Compact { .. } => None,
        }
    }
}

struct Checkpoint<'a> {
    recovery: RecoveryMark,
    /// None when an enclosing checkpoint restores the store: see
    /// `Machine::propagating_checkpoint`.
    storage: Option<storage::Checkpoint>,
    text: Option<TextCheckpoint>,
    cursor: TokenCursor,
    datatype_span: Option<DatatypeCapture<'a>>,
    elements: ParsedElements,
    undo: usize,
    pending: usize,
    depth: usize,
}
#[derive(Clone)]
struct LexicalType {
    /// Key of the schema datatype, when the target is one.
    datatype: Option<String>,
    target: String,
    constrained: bool,
}

/// Parser tables that depend only on a language's schema and grammar:
/// keywords, punctuation keywords, unsettable features and attribute lexical
/// types. Building them walks every class's effective features, so contexts
/// that parse many resources of one language keep them (`parse_tables`).
pub(crate) struct ParseTables {
    keywords: BTreeSet<String>,
    punctuation: Option<grammar::PunctuationKeywords>,
    unsettable: BTreeMap<String, BTreeSet<String>>,
    lexical_types: BTreeMap<String, BTreeMap<String, LexicalType>>,
}
impl ParseTables {
    pub(crate) fn build(
        schema: &intersect_model::definitions::schema::Schema,
        grammar: &grammar::Grammar,
    ) -> Result<Self, String> {
        let keywords: BTreeSet<String> = grammar.keywords().into_iter().collect();
        let punctuation = (!grammar.profile.is_workbench()).then(|| {
            if grammar.hidden.is_some() {
                grammar::PunctuationKeywords::all(keywords.iter().map(String::as_str))
            } else {
                grammar::PunctuationKeywords::new(keywords.iter().map(String::as_str))
            }
        });
        let mut unsettable = BTreeMap::<String, BTreeSet<String>>::new();
        let mut lexical_types = BTreeMap::<String, BTreeMap<String, LexicalType>>::new();
        for class in schema.classes.keys() {
            let effective = schema.effective_features(class)?;
            for member in &effective {
                let field = member.feature;
                if field.unsettable {
                    unsettable
                        .entry(class.clone())
                        .or_default()
                        .insert(field.name.clone());
                }
                if field.reference {
                    continue;
                }
                let constrained = !schema.feature_domains(class, &field.name).is_empty();
                // The class's effective features are already here; the plain
                // lookup would compute them again for every attribute.
                let target = schema.runtime_attribute_lexical_target_among(
                    class,
                    &field.name,
                    &effective,
                )?;
                if let Some(target) = target {
                    let datatype = schema
                        .datatypes
                        .contains_key(target)
                        .then(|| target.to_owned());
                    if constrained || datatype.is_some() {
                        lexical_types.entry(class.clone()).or_default().insert(
                            field.name.clone(),
                            LexicalType {
                                datatype,
                                target: target.to_owned(),
                                constrained,
                            },
                        );
                    }
                }
            }
        }
        Ok(Self {
            keywords,
            punctuation,
            unsettable,
            lexical_types,
        })
    }
}
/// Nested decision selections over one machine's fixed tokens, shared by all of
/// its predictions so sibling members reuse what earlier ones predicted.
#[derive(Default)]
struct NestedDecisions<'source> {
    outcomes: NestedOutcomes,
    /// Boxed so the machine keeps its size.
    reuse: Box<Reuse<'source>>,
}
#[derive(Default)]
struct NestedOutcomes {
    selections: std::collections::HashMap<grammar::NestedDecisionKey, Option<usize>>,
    viability: std::collections::HashMap<grammar::ViabilityKey, bool>,
}
/// An element index and its identity spelling.
type RecentIdentity = Option<(usize, std::rc::Rc<str>)>;
/// Prediction storage owned by one machine and kept outside its inline state.
#[derive(Default)]
struct Reuse<'source> {
    memo: PredictionMemo,
    completion_scopes: grammar::ScopeCache<'source>,
    pending_names: PendingNames,
    // The undo index ties each scalar write to its parser transaction.
    assignment_ranges: Vec<(usize, AuthoredAssignmentRange)>,
    containment_views: Vec<ContainmentWrite>,
    follow_calls: Option<Vec<&'source str>>,
    compact_diagnostic_calls: Option<Vec<&'source str>>,
    compact_repairs: Option<Vec<CompactRepair>>,
    compact_resync_at: Option<usize>,
    compact_report_after_match: usize,
    compact_assigned_choice: bool,
    compact_token_failure: Option<CompactTokenFailure<'source>>,
    compact_eof_failure: Option<CompactEofFailure<'source>>,
    /// Recently spelled element identities, by element index.
    identities: std::cell::RefCell<[RecentIdentity; 8]>,
}
struct ContainmentWrite {
    undo: usize,
    owner: String,
    feature: String,
    index: usize,
    target: String,
    raw: String,
}

struct CompactRepair {
    token: usize,
    diagnostic: Diagnostic,
    conversion_start: Option<usize>,
    discarded_end: Option<usize>,
}
#[derive(Clone, Copy)]
struct CompactEmptyDatatype {
    repairs_before: usize,
    offset: usize,
}
struct CompactEofFailure<'source> {
    primary: String,
    position: usize,
    call: Option<&'source str>,
    followup: Option<Diagnostic>,
}
/// Shared spellings of one machine's pending references.
#[derive(Default)]
struct PendingNames {
    names: BTreeSet<std::rc::Rc<str>>,
}
impl PendingNames {
    fn name(&mut self, name: &str) -> std::rc::Rc<str> {
        if let Some(known) = self.names.get(name) {
            return known.clone();
        }
        let shared: std::rc::Rc<str> = name.into();
        self.names.insert(shared.clone());
        shared
    }
}
/// Outcomes of predictions that read only their token classifications: no
/// nested-decision state, budget, document or audit. Such a prediction is a
/// function of its decision and the classifications it read, so the same
/// classifications at another position select the same alternative.
#[derive(Default)]
struct PredictionMemo {
    // Expression and borrowed hidden-policy identities from this machine's
    // immutable grammar.
    decisions: std::collections::HashMap<(usize, usize), Vec<MemoizedPrediction>>,
}
struct MemoizedPrediction {
    suffix: Box<str>,
    /// Classification of every token the prediction read, in order.
    symbols: Box<[u32]>,
    selected: Option<usize>,
    /// Reported lookahead extent, relative to the first token.
    furthest: usize,
}
impl PredictionMemo {
    const END: u32 = u32::MAX;
    const MAX_SYMBOLS: usize = 8;
    const MAX_OUTCOMES: usize = 32;
    fn symbol<T>(tokens: &[Token<T>], position: usize) -> Option<u32> {
        match tokens.get(position) {
            Some(token) => token
                .lexical_alternative
                .and_then(|alternative| u32::try_from(alternative).ok())
                .filter(|symbol| *symbol != Self::END),
            None => (position == tokens.len()).then_some(Self::END),
        }
    }
    fn get<T>(
        &self,
        key: (usize, usize),
        suffix: &str,
        tokens: &[Token<T>],
        start: usize,
    ) -> Option<(Option<usize>, usize)> {
        self.decisions.get(&key)?.iter().find_map(|outcome| {
            (&*outcome.suffix == suffix
                && outcome
                    .symbols
                    .iter()
                    .enumerate()
                    .all(|(offset, symbol)| Self::symbol(tokens, start + offset) == Some(*symbol)))
            .then_some((outcome.selected, start + outcome.furthest))
        })
    }
    fn insert<T>(
        &mut self,
        key: (usize, usize),
        suffix: &str,
        tokens: &[Token<T>],
        read: std::ops::Range<usize>,
        selected: Option<usize>,
        furthest: usize,
    ) {
        if read.len() > Self::MAX_SYMBOLS || furthest < read.start {
            return;
        }
        let Some(symbols) = read
            .clone()
            .map(|position| Self::symbol(tokens, position))
            .collect::<Option<Box<[u32]>>>()
        else {
            return;
        };
        let outcomes = self.decisions.entry(key).or_default();
        if outcomes.len() < Self::MAX_OUTCOMES {
            outcomes.push(MemoizedPrediction {
                suffix: suffix.into(),
                symbols,
                selected,
                furthest: furthest - read.start,
            });
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum DatatypeUse {
    Value,
    Assignment,
    Presence,
    Entry,
    Discard,
    Reference,
}

fn nominal_terminal_datatype<'a>(
    schema: &'a intersect_model::definitions::schema::Schema,
    terminal: &grammar::Terminal,
) -> Option<(
    &'a String,
    &'a intersect_model::definitions::datatypes::Datatype,
)> {
    let declaration = terminal.nominal_return.as_ref()?;
    let mut matching = schema
        .datatypes
        .iter()
        .filter(|(_, datatype)| datatype.declaration() == declaration);
    let first = matching.next()?;
    matching.next().is_none().then_some(first)
}

struct CompactTokenFailure<'a> {
    expected: grammar::PredictionSymbol,
    original: String,
    path: &'a str,
    token: usize,
    hidden: &'a [String],
    callers: Vec<&'a str>,
}

enum CompactTokenRepair {
    Insert,
    Delete,
}

struct Machine<'a, 'store, S: ModelStore, C: draft::ParseContext<S> = Package> {
    document: Option<Box<document::Capture>>,
    document_origin: Option<&'a str>,
    document_feature: Option<(usize, &'a str)>,
    retained_tokens: bool,
    hidden_policy: &'a [String],
    datatype_use: DatatypeUse,
    construction: Option<(&'a str, usize)>,
    settings: Option<&'a setting::TextSettings<'a>>,
    raw_source: &'a str,
    utf16_positions: Vec<usize>,
    datatype_text: Option<DatatypeText>,
    conversions: Option<&'a intersect_model::definitions::conversion::ConversionRegistry<'a>>,
    initializers: Option<&'a initialization::PackageInitializers>,
    lexical_types: &'a BTreeMap<String, BTreeMap<String, LexicalType>>,
    unsettable: &'a BTreeMap<String, BTreeSet<String>>,
    keywords: &'a BTreeSet<String>,
    undo: Vec<Undo<'a>>,
    limits: EvaluationLimits,
    package: &'a C,
    uri: &'a str,
    tokens: Vec<Token<Cow<'a, str>>>,
    cursor: TokenCursor,
    datatype_span: Option<DatatypeCapture<'a>>,
    store: &'store mut S,
    elements: ParsedElements,
    pending: Vec<Pending>,
    scalar_pending: BTreeMap<(usize, &'a str), usize>,
    steps: usize,
    depth: usize,
    // Preserve called-rule values in caller-generic fragment bodies. The model
    // API admits them against the actual owner; field-directed coercion would
    // incorrectly turn a numeric EString into an integer.
    generic_fragment: bool,
    farthest: usize,
    diagnostic_position: Option<usize>,
    expected: String,
    nested_decisions: NestedDecisions<'a>,
}
fn hidden_token<T>(
    token: &Token<T>,
    policy: &[String],
    lexical: &grammar::LexerPrediction,
) -> Result<bool, String> {
    let alternative = token
        .lexical_alternative
        .ok_or("Missing retained token classification")?;
    Ok(
        matches!(lexical.alternative(alternative)?, grammar::LexicalAlternative::Terminal(name) if policy.contains(name)),
    )
}
// Borrow the one authoritative classified token stream. This adapter runs no
// lexer, model action or conversion; replay never refunds charged traversal.
struct PredictionTokens<'a, T> {
    cursor: TokenCursor,
    tokens: &'a [Token<T>],
    policy: &'a [String],
    predicate_policies: Vec<Vec<String>>,
    lexical: &'a grammar::LexerPrediction,
    retained: bool,
    document: bool,
    furthest: usize,
    lookahead_mismatch: Option<usize>,
    /// Nested decision selections over the machine's retained tokens.
    nested: &'a mut NestedOutcomes,
    /// Live predictions in progress that resolve deferred nested decisions,
    /// and the interrupted chain awaiting resolution, deepest first.
    deferral: usize,
    deferred: Vec<grammar::DeferredNestedDecision>,
    /// One past the last token position any read reached; never restored.
    read: usize,
    /// Whether nested-decision state was recorded.
    stateful: bool,
}
impl<T> PredictionTokens<'_, T> {
    fn read_next(
        &mut self,
        work: &mut Option<usize>,
    ) -> Result<Option<grammar::PredictionSymbol>, String> {
        let result = self.read_body(work);
        self.furthest = self.furthest.max(self.cursor.position);
        self.read = self.read.max(self.cursor.position);
        result
    }
    fn skip_hidden(&mut self, work: &mut Option<usize>) -> Result<(), String> {
        if self.retained {
            let policy = self
                .predicate_policies
                .last()
                .map_or(self.policy, Vec::as_slice);
            self.cursor.skip_hidden(
                self.tokens,
                |token| {
                    if self.document && token.lexical_alternative.is_none() {
                        Ok(true)
                    } else {
                        hidden_token(token, policy, self.lexical)
                    }
                },
                work,
            )?;
        }
        Ok(())
    }
    fn read_body(
        &mut self,
        work: &mut Option<usize>,
    ) -> Result<Option<grammar::PredictionSymbol>, String> {
        self.skip_hidden(work)?;
        if let Some(token) = self.tokens.get(self.cursor.position) {
            self.cursor.position += 1;
            let alternative = token
                .lexical_alternative
                .ok_or("Missing lexical token classification")?;
            Ok(Some(match self.lexical.alternative(alternative)? {
                grammar::LexicalAlternative::Keyword(value) => {
                    grammar::PredictionSymbol::Keyword(value.clone())
                }
                grammar::LexicalAlternative::UnitKeyword(value) => {
                    grammar::PredictionSymbol::UnitKeyword(value.clone())
                }
                grammar::LexicalAlternative::Terminal(value) => {
                    grammar::PredictionSymbol::Terminal(value.clone())
                }
            }))
        } else if self.cursor.position == self.tokens.len() {
            self.cursor.position += 1;
            Ok(Some(grammar::PredictionSymbol::End))
        } else {
            Ok(None)
        }
    }
}
impl<T> grammar::PredictionInput for PredictionTokens<'_, T> {
    fn viability(&self, key: &grammar::ViabilityKey) -> Option<bool> {
        if !self.predicate_policies.is_empty() {
            return None;
        }
        self.nested.viability.get(key).copied()
    }
    fn record_viability(&mut self, keys: Vec<grammar::ViabilityKey>, accepted: bool) {
        if !self.predicate_policies.is_empty() {
            return;
        }
        self.stateful = true;
        for key in keys {
            self.nested.viability.insert(key, accepted);
        }
    }
    fn begin_nested_deferral(&mut self) -> bool {
        self.deferral += 1;
        true
    }
    fn end_nested_deferral(&mut self) {
        self.deferral = self.deferral.saturating_sub(1);
    }
    fn defer_nested_decision(&mut self, deferred: grammar::DeferredNestedDecision) -> bool {
        if self.deferral == 0 || !self.predicate_policies.is_empty() {
            return false;
        }
        self.deferred.push(deferred);
        true
    }
    fn take_deferred_nested_decisions(&mut self) -> Vec<grammar::DeferredNestedDecision> {
        std::mem::take(&mut self.deferred)
    }
    fn replay_position(&self) -> Option<usize> {
        Some(self.cursor.position)
    }
    fn lookahead_mark(&self) -> Option<usize> {
        Some(self.furthest)
    }
    fn restore_lookahead(&mut self, mark: usize) {
        self.furthest = mark;
    }
    fn record_fixed_lookahead_mismatch(&mut self, position: usize) {
        self.lookahead_mismatch = Some(position);
    }
    fn nested_decision_outcome(&self, key: &grammar::NestedDecisionKey) -> Option<Option<usize>> {
        if !self.predicate_policies.is_empty() {
            return None;
        }
        self.nested.selections.get(key).copied()
    }
    fn record_nested_decision_outcome(
        &mut self,
        key: grammar::NestedDecisionKey,
        selected: Option<usize>,
    ) {
        if !self.predicate_policies.is_empty() {
            return;
        }
        self.stateful = true;
        self.nested.selections.insert(key, selected);
    }
    fn checkpoint(&self) -> Result<usize, String> {
        Ok(self.cursor.position)
    }
    fn rewind(&mut self, checkpoint: usize) -> Result<(), String> {
        if checkpoint > self.tokens.len().saturating_add(1) {
            return Err("Prediction checkpoint escapes retained source tokens".into());
        }
        self.cursor.position = checkpoint;
        Ok(())
    }
    fn enter_predicate_hidden(
        &mut self,
        hidden: &[String],
        work: &mut Option<usize>,
    ) -> Result<(), String> {
        if !self.retained {
            return Err("Scoped syntactic predicate requires retained source tokens".into());
        }
        let cursor = self.cursor;
        if let Err(error) = self.skip_hidden(work) {
            self.cursor = cursor;
            return Err(error);
        }
        // Memo rows are keyed by source position in a single visible stream.
        self.stateful = true;
        self.predicate_policies.push(hidden.to_vec());
        Ok(())
    }
    fn leave_predicate_hidden(&mut self) {
        self.predicate_policies.pop();
    }
    fn return_predicate_hidden(&mut self, work: &mut Option<usize>) -> Result<(), String> {
        self.skip_hidden(work)?;
        self.leave_predicate_hidden();
        Ok(())
    }
    fn read(
        &mut self,
        work: &mut Option<usize>,
    ) -> Result<Option<grammar::PredictionSymbol>, String> {
        self.read_next(work)
    }
}
// Transient observed-only adapter. No field is added to Machine/PredictionTokens.
struct RuntimeAuditedInput<'a, I, P, G> {
    input: &'a mut I,
    phase: P,
    geometry: G,
}
impl<I: grammar::PredictionInput, P, G> grammar::PredictionInput
    for RuntimeAuditedInput<'_, I, P, G>
where
    P: FnMut(&'static str, Option<usize>),
    G: FnMut(grammar::RuntimeWorkGeometry),
{
    fn runtime_work_diagnostics(&self) -> bool {
        true
    }
    fn runtime_work_snapshot(&mut self, phase: &'static str, remaining: Option<usize>) {
        (self.phase)(phase, remaining);
    }
    fn runtime_work_geometry(&mut self, event: grammar::RuntimeWorkGeometry) {
        (self.geometry)(event);
    }
    fn replay_position(&self) -> Option<usize> {
        self.input.replay_position()
    }
    fn lookahead_mark(&self) -> Option<usize> {
        self.input.lookahead_mark()
    }
    fn restore_lookahead(&mut self, mark: usize) {
        self.input.restore_lookahead(mark);
    }
    fn record_fixed_lookahead_mismatch(&mut self, position: usize) {
        self.input.record_fixed_lookahead_mismatch(position);
    }
    fn viability(&self, key: &grammar::ViabilityKey) -> Option<bool> {
        self.input.viability(key)
    }
    fn record_viability(&mut self, keys: Vec<grammar::ViabilityKey>, accepted: bool) {
        self.input.record_viability(keys, accepted);
    }
    fn begin_nested_deferral(&mut self) -> bool {
        self.input.begin_nested_deferral()
    }
    fn end_nested_deferral(&mut self) {
        self.input.end_nested_deferral();
    }
    fn defer_nested_decision(&mut self, deferred: grammar::DeferredNestedDecision) -> bool {
        self.input.defer_nested_decision(deferred)
    }
    fn take_deferred_nested_decisions(&mut self) -> Vec<grammar::DeferredNestedDecision> {
        self.input.take_deferred_nested_decisions()
    }
    fn nested_decision_outcome(&self, key: &grammar::NestedDecisionKey) -> Option<Option<usize>> {
        self.input.nested_decision_outcome(key)
    }
    fn record_nested_decision_outcome(
        &mut self,
        key: grammar::NestedDecisionKey,
        selected: Option<usize>,
    ) {
        self.input.record_nested_decision_outcome(key, selected);
    }
    fn read(
        &mut self,
        work: &mut Option<usize>,
    ) -> Result<Option<grammar::PredictionSymbol>, String> {
        self.input.read(work)
    }
    fn checkpoint(&self) -> Result<usize, String> {
        self.input.checkpoint()
    }
    fn rewind(&mut self, mark: usize) -> Result<(), String> {
        self.input.rewind(mark)
    }
    fn enter_predicate_hidden(
        &mut self,
        hidden: &[String],
        work: &mut Option<usize>,
    ) -> Result<(), String> {
        self.input.enter_predicate_hidden(hidden, work)
    }
    fn leave_predicate_hidden(&mut self) {
        self.input.leave_predicate_hidden();
    }
    fn return_predicate_hidden(&mut self, work: &mut Option<usize>) -> Result<(), String> {
        self.input.return_predicate_hidden(work)
    }
}
impl<'a, S: ModelStore, C: draft::ParseContext<S>> Machine<'a, '_, S, C> {
    fn previous_token_index(&self) -> Option<usize> {
        if self.retained_tokens {
            self.cursor.last_matched
        } else {
            self.cursor.position.checked_sub(1)
        }
    }

    fn previous_token(&self) -> Option<&Token<Cow<'a, str>>> {
        self.tokens.get(self.previous_token_index()?)
    }
    // NativeV71 reuses the construction slot as the owning rule's retained
    // token entry. Local actions keep that rule scope; delegated values retain
    // their callee's finalized interval. These are charged bounded lookups,
    // not a second token walk or allocator-byte accounting.
    fn has_owned_rule_spans(&self) -> bool {
        self.package.grammar().is_some_and(|g| {
            matches!(
                g.profile,
                grammar::Profile::NativeV71
                    | grammar::Profile::NativeV72
                    | grammar::Profile::NativeV73
                    | grammar::Profile::NativeV74
                    | grammar::Profile::NativeV75
                    | grammar::Profile::NativeV76
                    | grammar::Profile::NativeV77
                    | grammar::Profile::NativeV78
                    | grammar::Profile::NativeV79
                    | grammar::Profile::NativeV80
                    | grammar::Profile::NativeV81
                    | grammar::Profile::NativeV82
            )
        })
    }
    fn construction_offset(&mut self, entry: Option<usize>) -> Result<usize, ParseError> {
        self.step()?;
        let entry = entry
            .ok_or_else(|| ParseError::Storage("Missing owned rule construction context".into()))?;
        if entry > self.tokens.len() {
            return Err(ParseError::Storage(
                "Owned rule entry escapes retained source tokens".into(),
            ));
        }
        // Preserve the existing provisional EOF offset. Final publication uses
        // the actual last matched token, including a zero-token rule interval.
        Ok(self.tokens.get(entry).map_or(0, |token| token.start))
    }
    fn owned_rule_interval(&mut self, entry: Option<usize>) -> Result<(usize, usize), ParseError> {
        self.step()?;
        let entry =
            entry.ok_or_else(|| ParseError::Storage("Missing owned rule span context".into()))?;
        if entry > self.tokens.len() {
            return Err(ParseError::Storage(
                "Owned rule entry escapes retained source tokens".into(),
            ));
        }
        let Some(last) = self.cursor.last_matched else {
            return Ok((0, 0));
        };
        let last_token = self.tokens.get(last).ok_or_else(|| {
            ParseError::Storage("Owned rule last match escapes retained source tokens".into())
        })?;
        if last < entry {
            return Ok((last_token.end, last_token.end));
        }
        let first_token = self
            .tokens
            .get(entry)
            .ok_or_else(|| ParseError::Storage("Missing owned rule first token".into()))?;
        if first_token.start > last_token.end {
            return Err(ParseError::Storage(
                "Owned rule source interval is inverted".into(),
            ));
        }
        Ok((first_token.start, last_token.end))
    }
    fn skip_hidden(&mut self) -> Result<(), ParseError> {
        if !self.retained_tokens {
            return Ok(());
        }
        let lexical = self
            .package
            .grammar()
            .and_then(|grammar| grammar.lexical_prediction.as_ref())
            .ok_or_else(|| ParseError::Storage("Missing retained lexical program".into()))?;
        let mut remaining = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps));
        let before = remaining;
        let document = self.document.is_some();
        let result = self.cursor.skip_hidden(
            &self.tokens,
            |token| {
                if document && token.lexical_alternative.is_none() {
                    Ok(true)
                } else {
                    hidden_token(token, self.hidden_policy, lexical)
                }
            },
            &mut remaining,
        );
        if let (Some(before), Some(after)) = (before, remaining) {
            self.steps = self.steps.saturating_add(before - after);
        }
        result.map_err(|error| {
            if error.contains("budget") {
                ParseError::Budget(error)
            } else {
                ParseError::Storage(error)
            }
        })
    }
    fn enter_hidden(
        &mut self,
        policy: Option<&'a [String]>,
    ) -> Result<Option<&'a [String]>, ParseError> {
        if !self.retained_tokens {
            return Ok(None);
        }
        // Upstream setHiddenTokens observes LT(1) under the OLD policy first.
        self.skip_hidden()?;
        Ok(policy.map(|policy| std::mem::replace(&mut self.hidden_policy, policy)))
    }
    fn restore_hidden(&mut self, previous: Option<&'a [String]>) -> Result<(), ParseError> {
        let Some(previous) = previous else {
            return Ok(());
        };
        // Always restore the parent, including a denied child-trivia admission.
        let result = self.skip_hidden();
        self.hidden_policy = previous;
        result
    }
    fn assignment_owner(&mut self, owner: &mut Option<Current>) -> Result<usize, ParseError> {
        if owner.is_none()
            && self.package.grammar().is_some_and(|g| {
                matches!(
                    g.profile,
                    grammar::Profile::NativeV28
                        | grammar::Profile::NativeV29
                        | grammar::Profile::NativeV30
                        | grammar::Profile::NativeV31
                        | grammar::Profile::NativeV32
                        | grammar::Profile::NativeV33
                        | grammar::Profile::NativeV34
                        | grammar::Profile::NativeV35
                        | grammar::Profile::NativeV36
                        | grammar::Profile::NativeV37
                        | grammar::Profile::NativeV38
                        | grammar::Profile::NativeV39
                        | grammar::Profile::NativeV40
                        | grammar::Profile::NativeV41
                        | grammar::Profile::NativeV42
                        | grammar::Profile::NativeV43
                        | grammar::Profile::NativeV44
                        | grammar::Profile::NativeV45
                        | grammar::Profile::NativeV46
                        | grammar::Profile::NativeV47
                        | grammar::Profile::NativeV48
                        | grammar::Profile::NativeV49
                        | grammar::Profile::NativeV50
                        | grammar::Profile::NativeV51
                        | grammar::Profile::NativeV52
                        | grammar::Profile::NativeV53
                        | grammar::Profile::NativeV54
                        | grammar::Profile::NativeV55
                        | grammar::Profile::NativeV56
                        | grammar::Profile::NativeV57
                        | grammar::Profile::NativeV58
                        | grammar::Profile::NativeV59
                        | grammar::Profile::NativeV60
                        | grammar::Profile::NativeV61
                        | grammar::Profile::NativeV62
                        | grammar::Profile::NativeV63
                        | grammar::Profile::NativeV64
                        | grammar::Profile::NativeV65
                        | grammar::Profile::NativeV66
                        | grammar::Profile::NativeV67
                        | grammar::Profile::NativeV68
                        | grammar::Profile::NativeV69
                        | grammar::Profile::NativeV70
                        | grammar::Profile::NativeV71
                        | grammar::Profile::NativeV72
                        | grammar::Profile::NativeV73
                        | grammar::Profile::NativeV74
                        | grammar::Profile::NativeV75
                        | grammar::Profile::NativeV76
                        | grammar::Profile::NativeV77
                        | grammar::Profile::NativeV78
                        | grammar::Profile::NativeV79
                        | grammar::Profile::NativeV80
                        | grammar::Profile::NativeV81
                        | grammar::Profile::NativeV82
                )
            })
        {
            let owned_start = if self.has_owned_rule_spans() {
                Some(self.construction_offset(self.construction.map(|(_, entry)| entry))?)
            } else {
                None
            };
            let (class, start) = self.construction.ok_or_else(|| {
                ParseError::Storage("Missing implicit construction context".into())
            })?;
            *owner = Some(Current::local(
                self.create_current(class, owned_start.unwrap_or(start))?,
            ));
        }
        owner
            .as_mut()
            .map(|current| {
                current.from_unordered_group = false;
                current.index
            })
            .ok_or_else(|| ParseError::Storage("Assignment requires a current object".into()))
    }
    /// `{uri}#{index}`. The spelling depends only on this machine's resource
    /// and the index, so recent ones are shared rather than rebuilt.
    fn identity(&self, index: usize) -> std::rc::Rc<str> {
        if let Ok(mut recent) = self.nested_decisions.reuse.identities.try_borrow_mut() {
            let slot = &mut recent[index % 8];
            if let Some((known, identity)) = slot
                && *known == index
            {
                return identity.clone();
            }
            let identity: std::rc::Rc<str> = self.spell_identity(index).into();
            *slot = Some((index, identity.clone()));
            return identity;
        }
        self.spell_identity(index).into()
    }
    fn spell_identity(&self, index: usize) -> String {
        let mut digits = [0u8; 20];
        let mut at = digits.len();
        let mut rest = index;
        loop {
            at -= 1;
            digits[at] = b'0' + (rest % 10) as u8;
            rest /= 10;
            if rest == 0 {
                break;
            }
        }
        let mut id = String::with_capacity(self.uri.len() + 1 + digits.len() - at);
        id.push_str(self.uri);
        id.push('#');
        id.extend(digits[at..].iter().map(|digit| char::from(*digit)));
        id
    }
    /// Parser state only, for an attempt whose failure always propagates to
    /// an enclosing checkpoint. Outside document recovery, a failed
    /// exactly-once or predicted expression returns its error (see
    /// `finish_expr_attempt`) to the nearest unpredicted optional, repeated
    /// or alternative attempt, or to the resource transaction, which rolls
    /// the store back to an earlier state; nothing between reads or writes
    /// the store. A nested store frame would therefore be
    /// merged into, or discarded with, that outer frame unobserved.
    fn propagating_checkpoint(&self) -> Checkpoint<'a> {
        Checkpoint {
            recovery: RecoveryMark::Compact {
                repairs: 0,
                last_resync: None,
                report_after_match: 0,
            },
            storage: None,
            text: self.datatype_text.as_ref().map(DatatypeText::checkpoint),
            cursor: self.cursor,
            datatype_span: self.datatype_span,
            elements: self.elements,
            undo: self.undo.len(),
            pending: self.pending.len(),
            depth: self.depth,
        }
    }
    fn checkpoint(&mut self) -> Result<Checkpoint<'a>, ParseError> {
        let document = self
            .document
            .as_mut()
            .map(|document| document.mark())
            .transpose()
            .map_err(ParseError::Storage)?;
        let storage = match self.store.begin() {
            Ok(storage) => storage,
            Err(error) => {
                if let (Some(document), Some(mark)) = (self.document.as_mut(), document) {
                    document.rollback(mark).map_err(ParseError::Storage)?;
                }
                return Err(ParseError::Storage(error));
            }
        };
        Ok(Checkpoint {
            recovery: match document {
                Some(mark) => RecoveryMark::Document(mark),
                None => RecoveryMark::Compact {
                    repairs: self
                        .nested_decisions
                        .reuse
                        .compact_repairs
                        .as_ref()
                        .map_or(0, Vec::len),
                    last_resync: self.nested_decisions.reuse.compact_resync_at,
                    report_after_match: self.nested_decisions.reuse.compact_report_after_match,
                },
            },
            storage: Some(storage),
            text: self.datatype_text.as_ref().map(DatatypeText::checkpoint),
            cursor: self.cursor,
            datatype_span: self.datatype_span,
            elements: self.elements,
            undo: self.undo.len(),
            pending: self.pending.len(),
            depth: self.depth,
        })
    }
    fn commit_checkpoint(&mut self, checkpoint: Checkpoint<'a>) -> Result<(), ParseError> {
        if let (Some(document), Some(mark)) =
            (self.document.as_ref(), checkpoint.recovery.document())
        {
            document.check_mark(mark).map_err(ParseError::Storage)?;
        }
        let Some(storage) = &checkpoint.storage else {
            return Ok(());
        };
        if let Err(error) = self.store.commit(storage) {
            self.store.rollback(storage).map_err(ParseError::Storage)?;
            if let (Some(document), RecoveryMark::Document(mark)) =
                (self.document.as_mut(), checkpoint.recovery)
            {
                document.rollback(mark).map_err(ParseError::Storage)?;
            }
            return Err(ParseError::Storage(error));
        }
        if let (Some(document), RecoveryMark::Document(mark)) =
            (self.document.as_mut(), checkpoint.recovery)
        {
            document.commit(mark).map_err(ParseError::Storage)?;
        }
        Ok(())
    }
    fn rollback(&mut self, checkpoint: Checkpoint<'a>) -> Result<(), ParseError> {
        match (self.datatype_text.as_mut(), checkpoint.text) {
            (Some(text), Some(previous)) => text.rollback(previous).map_err(ParseError::Storage)?,
            (None, None) => {}
            _ => {
                return Err(ParseError::Storage(
                    "Invalid datatype parsing context".into(),
                ));
            }
        }
        if let Some(storage) = &checkpoint.storage {
            self.store.rollback(storage).map_err(ParseError::Storage)?;
            if let RecoveryMark::Compact {
                repairs,
                last_resync,
                report_after_match,
            } = &checkpoint.recovery
            {
                let reuse = &mut self.nested_decisions.reuse;
                if let Some(diagnostics) = &mut reuse.compact_repairs {
                    diagnostics.truncate(*repairs);
                }
                reuse.compact_resync_at = *last_resync;
                reuse.compact_report_after_match = *report_after_match;
            }
        }
        while self.undo.len() > checkpoint.undo {
            let undo = self
                .undo
                .pop()
                .ok_or_else(|| ParseError::Storage("Missing parser undo entry".into()))?;
            if let Undo::Scalar {
                owner,
                field,
                unresolved,
            } = undo
            {
                self.set_scalar_pending(owner, field, unresolved)?;
            }
        }
        if let (Some(document), RecoveryMark::Document(mark)) =
            (self.document.as_mut(), checkpoint.recovery)
        {
            document.rollback(mark).map_err(ParseError::Storage)?;
        }
        self.elements = checkpoint.elements;
        self.scalar_pending
            .retain(|(owner, _), _| *owner < checkpoint.elements.count());
        self.cursor = checkpoint.cursor;
        self.datatype_span = checkpoint.datatype_span;
        self.pending.truncate(checkpoint.pending);
        self.rollback_assignment_ranges(checkpoint.undo);
        let views = &mut self.nested_decisions.reuse.containment_views;
        views.truncate(views.partition_point(|write| write.undo <= checkpoint.undo));
        self.depth = checkpoint.depth;
        Ok(())
    }
    fn rollback_assignment_ranges(&mut self, undo: usize) {
        let ranges = &mut self.nested_decisions.reuse.assignment_ranges;
        ranges.truncate(ranges.partition_point(|(write, _)| *write <= undo));
    }

    fn record_assignment_range(
        &mut self,
        owner: &str,
        feature: &str,
        operand: &Expr,
        before: usize,
    ) -> Result<(), ParseError> {
        let grammar = self.package.grammar();
        let direct_token = matches!(operand.kind, Kind::Literal(_) | Kind::UnitLiteral(_))
            || matches!(&operand.kind, Kind::Call(name) if grammar.is_some_and(|g| g.is_terminal_call(name)));
        let range = if direct_token {
            self.previous_token_index()
                .filter(|index| *index >= before)
                .and_then(|index| self.tokens.get(index))
                .map(|token| (token.start, token.end))
        } else if self.uses_native_v82()
            && matches!(&operand.kind, Kind::Call(name) if grammar
                .and_then(|g| g.rules.get(name))
                .is_some_and(|rule| rule.datatype.is_some()))
        {
            self.datatype_span.and_then(DatatypeCapture::span)
        } else {
            None
        };
        if let Some((start, end)) = range.filter(|(start, end)| start < end) {
            self.step()?;
            self.nested_decisions.reuse.assignment_ranges.push((
                self.undo.len(),
                AuthoredAssignmentRange {
                    owner: owner.into(),
                    feature: feature.into(),
                    start,
                    end,
                },
            ));
        }
        Ok(())
    }

    fn set_scalar_pending(
        &mut self,
        owner: usize,
        field: &'a str,
        next: Option<usize>,
    ) -> Result<(), ParseError> {
        if let Some(previous) = self.scalar_pending.remove(&(owner, field)) {
            self.pending
                .get_mut(previous)
                .ok_or_else(|| ParseError::Storage("Invalid parser reference state".into()))?
                .active = false;
        }
        if let Some(next) = next {
            self.pending
                .get_mut(next)
                .ok_or_else(|| ParseError::Storage("Invalid parser reference state".into()))?
                .active = true;
            self.scalar_pending.insert((owner, field), next);
        }
        Ok(())
    }
    fn fail(&mut self, expected: impl Into<String>) -> ParseError {
        let expected = expected.into();
        if self.cursor.position >= self.farthest {
            self.farthest = self.cursor.position;
            self.expected = expected.clone();
            self.nested_decisions.reuse.compact_token_failure = None;
            self.nested_decisions.reuse.compact_eof_failure = None;
        }
        ParseError::Syntax(expected)
    }
    fn compact_choice_failure(
        &self,
        expr: &Expr,
        start: usize,
        rejected: usize,
        lookahead_mismatch: Option<usize>,
    ) -> String {
        const FALLBACK: &str = "No viable predicted alternative";
        if self.document.is_some() || !self.uses_native_v82() || expr.cardinality != '1' {
            return FALLBACK.into();
        }
        let Kind::Alternative(arms) = &expr.kind else {
            return FALLBACK.into();
        };
        let grammar = self.package.grammar();
        let ordinary_assignment = Self::assigned_call_choice(expr, arms);
        let program = grammar
            .and_then(|grammar| grammar.parser_prediction.as_ref())
            .zip(expr.prediction_path.as_deref());
        let options = grammar
            .map(|grammar| self.package.generator_options(grammar))
            .unwrap_or_default();
        // Every arm requires a literal at the choice's first token. A branch
        // either continues past that token or spells part of a datatype in a
        // committed assigned call.
        let keyword_opening = start == rejected
            && ((self.nested_decisions.reuse.compact_assigned_choice
                && self.datatype_text.is_some())
                || arms
                    .iter()
                    .any(|arm| matches!(&arm.kind, Kind::Sequence(items) if items.len() > 1)))
            && arms.iter().all(|arm| {
                let head = match &arm.kind {
                    Kind::Sequence(items) => items.first(),
                    _ => Some(arm),
                };
                arm.cardinality == '1'
                    && !arm.first_set_predicated
                    && head.is_some_and(|head| {
                        head.cardinality == '1'
                            && !head.first_set_predicated
                            && matches!(head.kind, Kind::Literal(_) | Kind::UnitLiteral(_))
                    })
            });
        let default_lookahead =
            !options.parser_backtracking && options.parser_lookahead.is_none_or(|limit| limit == 0);
        // A sequence with a required leading token can reject at the same
        // opening as a single-token arm under default lookahead.
        let token_choice = start == rejected
            && grammar.is_some_and(|grammar| {
                arms.iter().all(|arm| {
                    Self::single_token_choice_arm(grammar, arm)
                        || (default_lookahead
                            && arm.cardinality == '1'
                            && !arm.first_set_predicated
                            && matches!(&arm.kind, Kind::Sequence(items) if items
                                .first()
                                .is_some_and(|head| Self::single_token_choice_arm(grammar, head))))
                })
            });
        if !keyword_opening && !ordinary_assignment && !token_choice {
            // A table-driven call choice can reject at its opening even
            // when the arms write different features or contain references.
            let table_rejects_at_start = start == rejected
                && lookahead_mismatch.is_none()
                && program.is_some_and(|(program, path)| {
                    program.call_choice_uses_table(path, options) == Some(true)
                });
            let opening_rejected = start == rejected
                && default_lookahead
                && !options.case_insensitive_keywords
                && grammar
                    .zip(program)
                    .is_some_and(|(grammar, (program, path))| {
                        self.prediction_symbol_at(start).is_ok_and(|opening| {
                            program.choice_excludes_opening(
                                path,
                                &opening,
                                grammar,
                                self.hidden_policy,
                            )
                        })
                    });
            if !table_rejects_at_start && !opening_rejected {
                return FALLBACK.into();
            }
        }
        let table = if ordinary_assignment && start != rejected {
            program.and_then(|(program, path)| program.call_choice_uses_table(path, options))
        } else {
            None
        };
        // An inline decision reports its opening. A multiway decision may
        // split into several smaller choices before it rejects the lookahead.
        let rejected = match table {
            Some(false) => start,
            // A probe can read past the token where the choice rejected.
            Some(true) => lookahead_mismatch.unwrap_or(rejected),
            None if ordinary_assignment
                && (arms.len() > 2
                    || options.parser_backtracking
                    || options.parser_lookahead.is_some_and(|limit| limit > 0))
                && start != rejected =>
            {
                return FALLBACK.into();
            }
            _ => rejected,
        };
        self.compact_token_message(rejected, "no viable alternative at input '", "'")
            .unwrap_or_else(|| FALLBACK.into())
    }
    fn choice_lookahead_failure(
        &mut self,
        start: usize,
        rejected: usize,
    ) -> Result<ParseError, ParseError> {
        let message = if let Some(document) = self.document.as_mut() {
            document
                .token_message(rejected, "no viable alternative at input '", "'")
                .map_err(ParseError::Storage)?
        } else {
            self.compact_token_message(rejected, "no viable alternative at input '", "'")
                .ok_or_else(|| ParseError::Storage("Invalid parser lookahead token".into()))?
        };
        // The displayed token can follow the choice's recovery location.
        self.farthest = start;
        Ok(self.fail(message))
    }
    fn single_token_choice_arm(grammar: &grammar::Grammar, arm: &Expr) -> bool {
        if arm.cardinality != '1' || arm.first_set_predicated {
            return false;
        }
        match &arm.kind {
            Kind::Literal(_) | Kind::UnitLiteral(_) => true,
            Kind::Call(name) => grammar.is_terminal_call(name),
            Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => {
                Self::single_token_choice_arm(grammar, value)
            }
            Kind::Sequence(items) => match items.as_slice() {
                [item] => Self::single_token_choice_arm(grammar, item),
                _ => false,
            },
            Kind::Alternative(arms) => arms
                .iter()
                .all(|arm| Self::single_token_choice_arm(grammar, arm)),
            _ => false,
        }
    }
    fn assigned_call_choice(expr: &Expr, arms: &[Expr]) -> bool {
        fn assigned_call(arm: &Expr) -> Option<&str> {
            match &arm.kind {
                Kind::Assign { feature, value, .. }
                    if arm.cardinality == '1'
                        && !arm.first_set_predicated
                        && value.cardinality == '1'
                        && !value.first_set_predicated
                        && matches!(value.kind, Kind::Call(_)) =>
                {
                    Some(feature.as_str())
                }
                _ => None,
            }
        }
        expr.cardinality == '1'
            && matches!(arms, [first, rest @ ..] if !rest.is_empty()
            && assigned_call(first).is_some_and(|feature| {
                rest.iter().all(|arm| assigned_call(arm) == Some(feature))
            }))
    }
    fn compact_token_message(&self, index: usize, prefix: &str, suffix: &str) -> Option<String> {
        let mut message: Vec<u16> = prefix.encode_utf16().collect();
        if let Some(token) = self.tokens.get(index) {
            let raw = self.raw_source.get(token.start..token.end)?;
            let (units, _) =
                datatype_text::covered_units(raw, self.token_overlaps(index, token)).ok()?;
            for unit in units {
                document::append_error_unit(&mut message, Some(unit));
            }
        } else {
            document::append_error_unit(&mut message, None);
        }
        message.extend(suffix.encode_utf16());
        Some(document::unit_message(message).0)
    }
    fn parse_location(&self) -> Result<draft::ParseLocation<'a>, ParseError> {
        let token = self.tokens.get(self.cursor.position);
        // Legacy Package neither inspects capture state nor allocates an origin.
        let capture_origin = if C::NEEDS_ADMISSION {
            self.document
                .as_deref()
                .map(document::Capture::active_origin)
                .transpose()
                .map_err(ParseError::Storage)?
                .flatten()
        } else {
            None
        };
        Ok(draft::ParseLocation {
            uri: self.uri,
            start: token.map_or(self.raw_source.len(), |token| token.start),
            end: token.map_or(self.raw_source.len(), |token| token.end),
            path: self.document_origin,
            capture_origin,
        })
    }
    fn admit_assignment(
        &mut self,
        owner: usize,
        feature: &str,
        many: bool,
    ) -> Result<(), ParseError> {
        if !C::NEEDS_ADMISSION {
            return Ok(());
        }
        let remaining = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps))
            .unwrap_or(usize::MAX);
        let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
        let result = self.package.admit(
            self.store,
            &self.identity(owner),
            feature,
            many,
            self.parse_location()?,
            &mut budget,
        );
        self.steps = self.steps.saturating_add(budget.reads);
        result.map_err(ParseError::Storage)
    }
    fn admit_assignment_value(
        &mut self,
        owner: usize,
        feature: &str,
        many: bool,
        value: &Value,
        mut location: draft::ParseLocation<'a>,
    ) -> Result<(), ParseError> {
        if !C::NEEDS_VALUE_ADMISSION {
            return Ok(());
        }
        location.end = self
            .previous_token()
            .map_or(location.end, |token| location.end.max(token.end));
        let remaining = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps))
            .unwrap_or(usize::MAX);
        let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
        let result = self.package.admit_value(
            self.store,
            (&self.identity(owner), feature, many),
            value,
            location,
            &mut budget,
        );
        self.steps = self.steps.saturating_add(budget.reads);
        result.map_err(ParseError::Storage)
    }
    fn audit_machine_work<T>(
        &self,
        phase: &'static str,
        detail: Option<&str>,
        before: usize,
        result: &Result<T, ParseError>,
    ) {
        if C::AUDIT_PREDICTION {
            self.package.audit_machine_work(draft::MachineWorkAudit {
                uri: self.uri,
                phase,
                detail,
                before,
                after: self.steps,
                resource_grant: self.limits.steps_per_resource,
                result: result.as_ref().map(|_| ()).map_err(|error| match error {
                    ParseError::Syntax(message)
                    | ParseError::Budget(message)
                    | ParseError::Storage(message)
                    | ParseError::Construction { message, .. }
                    | ParseError::Ambiguous(message)
                    | ParseError::ReferenceConversion { message, .. } => message.as_str(),
                }),
            });
        }
    }
    fn create_current(&mut self, class: &str, start: usize) -> Result<usize, ParseError> {
        let before = self.steps;
        self.audit_machine_work(
            "create_current_begin",
            Some(class),
            before,
            &Ok::<(), ParseError>(()),
        );
        let result = self.create_current_body(class, start);
        self.audit_machine_work("create_current", Some(class), before, &result);
        result
    }
    fn create_current_body(&mut self, class: &str, start: usize) -> Result<usize, ParseError> {
        // Report a non-instantiable classifier as a failure of the selected
        // resource, before a storage write or a creation provider can run.
        if self.uses_native_v82()
            && let Some(classifier) = self.package.schema().classes.get(class)
            && (classifier.abstract_type || classifier.interface_type)
        {
            let kind = if classifier.abstract_type {
                "abstract"
            } else {
                "interface"
            };
            return Err(ParseError::Construction {
                message: format!("Cannot instantiate {kind} class {class}"),
                start,
            });
        }
        let index = self.elements.count();
        let allocated = self.elements.after_allocation()?;
        let id = self.identity(index);
        let request = draft::ParserCreation {
            class,
            id: &id,
            uri: self.uri,
            start,
            remaining: self
                .limits
                .steps_per_resource
                .map(|limit| limit.saturating_sub(self.steps))
                .unwrap_or(usize::MAX),
            conversions: self.conversions,
            initializers: self.initializers,
            location: self.parse_location()?,
        };
        let (result, work, set_span) = self.package.create(self.store, request);
        self.steps = self.steps.saturating_add(work);
        result.map_err(ParseError::Storage)?;
        if set_span {
            self.store
                .set_span(&id, start, start)
                .map_err(ParseError::Storage)?;
        }
        self.elements = allocated;
        if let Some(document) = self.document.as_mut() {
            document.associate(index).map_err(ParseError::Storage)?;
        }
        Ok(index)
    }
    fn try_delegated_assignment(
        &mut self,
        owner: usize,
        feature: &str,
        append: bool,
        value: &Value,
        location: Option<draft::ParseLocation<'a>>,
    ) -> Result<bool, ParseError> {
        if !self.package.has_delegated_assignments() {
            return Ok(false);
        }
        let location = match location {
            Some(location) => location,
            None => self.parse_location()?,
        };
        let remaining = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps))
            .unwrap_or(usize::MAX);
        let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
        let id = self.identity(owner);
        let target = self.package.delegated_assignment_target(
            self.store,
            (&id, feature, append),
            value,
            location,
            &mut budget,
        );
        self.steps = self.steps.saturating_add(budget.reads);
        let Some(target) = target.map_err(ParseError::Storage)? else {
            return Ok(false);
        };
        match self.package.physical_metadata() {
            Some(metadata) => storage::set_with_opposite_prepared(
                self.store,
                self.package.schema(),
                metadata,
                &id,
                &target,
                value.clone(),
            ),
            None => storage::set_with_opposite(
                self.store,
                self.package.schema(),
                &id,
                &target,
                value.clone(),
            ),
        }
        .map_err(ParseError::Storage)?;
        Ok(true)
    }
    fn already_in_unique_attribute(
        &mut self,
        id: &str,
        feature: &str,
        value: &Value,
    ) -> Result<bool, ParseError> {
        self.step()?;
        let class = self
            .store
            .class(id)
            .map_err(ParseError::Storage)?
            .ok_or_else(|| ParseError::Storage("Missing parsed value receiver".into()))?;
        let field = match self.package.feature_index() {
            Some(index) => index.effective_feature(&class, feature),
            None => self.package.schema().effective_feature(&class, feature),
        }
        .map_err(ParseError::Storage)?
        .feature;
        if field.reference || !field.unique {
            return Ok(false);
        }
        self.step()?;
        if value.is_null() {
            // Value postings omit nulls, including members of a collection.
            let remaining = self
                .limits
                .steps_per_resource
                .map_or(usize::MAX, |limit| limit.saturating_sub(self.steps));
            let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
            let mut present = false;
            let result = self.store.inspect(id, &mut |object| {
                if let Some(members) = object.value(feature).and_then(|value| value.collection()) {
                    for member in members.iter() {
                        budget.charge()?;
                        if member.is_null() {
                            present = true;
                            break;
                        }
                    }
                }
                Ok(())
            });
            self.steps = self.steps.saturating_add(budget.reads);
            result.map_err(ParseError::Storage)?;
            return Ok(present);
        }
        self.store
            .matches(id, Query::Value(feature, value))
            .map_err(ParseError::Storage)
    }
    fn record_containment_view(
        &mut self,
        owner: &str,
        feature: &str,
        index: usize,
        value: &Value,
    ) -> Result<(), ParseError> {
        let schema = self.package.schema();
        if schema.instantiations.is_empty() {
            return Ok(());
        }
        let Some(owner_class) = self.store.class(owner).map_err(ParseError::Storage)? else {
            return Ok(());
        };
        let field = schema
            .effective_feature(&owner_class, feature)
            .map_err(ParseError::Storage)?
            .feature;
        if !field.containment || !schema.instantiations.contains_key(&field.target) {
            return Ok(());
        }
        let Some(target) = value.as_str() else {
            return Ok(());
        };
        let Some(actual) = self.store.class(target).map_err(ParseError::Storage)? else {
            return Ok(());
        };
        if let Some(raw) = grammar::assignment_class_view(
            schema,
            grammar::Profile::NativeV82,
            &actual,
            &field.target,
        ) {
            let raw = raw.to_owned();
            self.step()?;
            self.undo.push(Undo::ContainmentView);
            self.nested_decisions
                .reuse
                .containment_views
                .push(ContainmentWrite {
                    undo: self.undo.len(),
                    owner: owner.into(),
                    feature: feature.into(),
                    index,
                    target: target.into(),
                    raw,
                });
        }
        Ok(())
    }

    fn write_parsed_value(
        &mut self,
        id: &str,
        feature: &str,
        many: bool,
        value: Value,
    ) -> Result<(), ParseError> {
        if !C::RECONCILE_PARSED_CONTAINMENT {
            return if many {
                self.store.append_value(id, feature, value)
            } else {
                self.store.set_value(id, feature, Some(value))
            }
            .map_err(ParseError::Storage);
        }
        let remaining = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps))
            .unwrap_or(usize::MAX);
        let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
        let schema = self.package.schema();
        let metadata = self.package.physical_metadata();
        let result = (|| {
            budget.charge()?;
            let actual = self
                .store
                .class(id)?
                .ok_or("Missing parsed value receiver")?;
            budget.charge()?;
            let field = match self.package.feature_index() {
                Some(index) => index.effective_feature(&actual, feature)?.feature,
                None => schema.effective_feature(&actual, feature)?.feature,
            };
            let reconcile =
                field.reference && !field.derived && field.containment && field.opposite.is_some();
            if reconcile && (!many || field.upper == 1) {
                if !self.uses_native_v82() || many || field.upper != 1 {
                    return Err("Unsupported parsed scalar containment reconciliation".into());
                }
                if !value.is_null() && !value.as_str().is_some_and(|id| !id.starts_with('?')) {
                    return Err(
                        "Parsed containment reconciliation requires canonical resolved references"
                            .into(),
                    );
                }
                // The checked setter reads the old endpoint before replacing
                // it. Both inverses participate in the parser's transaction.
                budget.charge()?;
                return match metadata {
                    Some(metadata) => storage::set_with_opposite_prepared(
                        self.store, schema, metadata, id, feature, value,
                    ),
                    None => storage::set_with_opposite(self.store, schema, id, feature, value),
                };
            }
            budget.charge()?;
            if let (true, false, Some(metadata), Some(index)) = (
                reconcile,
                field.unsettable,
                metadata,
                self.package.feature_index(),
            ) {
                // Prepared schema: connect only the appended member's inverse.
                let resolved = value.as_str().is_some_and(|id| !id.starts_with('?'));
                if !resolved {
                    return Err(
                        "Parsed containment reconciliation requires canonical resolved references"
                            .into(),
                    );
                }
                return storage::append_with_opposite_prepared(
                    self.store, index, metadata, id, feature, value,
                );
            }
            storage::atomic(self.store, |store| {
                budget.charge()?;
                if many {
                    store.append_value(id, feature, value)?;
                } else {
                    store.set_value(id, feature, Some(value))?;
                }
                if reconcile {
                    let mut current = None;
                    budget.charge()?;
                    let found = store.inspect(id, &mut |object| {
                        budget.charge()?;
                        let value = object.value(feature).ok_or("Missing parsed containment value")?;
                        budget.charge()?;
                        let values = value.collection().ok_or("Parsed containment append requires a collection")?;
                        for atom in values.iter() {
                            budget.charge()?;
                            // Canonical stores expose reference views; JSON-backed
                            // stores (FrozenStore) expose identity strings.
                            let resolved = match atom.reference() {
                                Some(reference) => matches!(reference, storage::ReferenceView::Resolved(_)),
                                None => atom.as_str().is_some_and(|id| !id.starts_with('?')),
                            };
                            if !resolved {
                                return Err("Parsed containment reconciliation requires canonical resolved references".into());
                            }
                        }
                        // Canonical state was checked before this lossy adapter.
                        budget.charge()?;
                        current = Some(value.to_json());
                        Ok(())
                    })?;
                    if !found {
                        return Err("Parsed containment receiver disappeared".into());
                    }
                    budget.charge()?;
                    // Existing write_inner repairs retained members' inverses.
                    // No new inverse walk or language alias is implemented here.
                    let current = current.ok_or("Missing canonical parsed containment value")?;
                    match metadata {
                        Some(metadata) => storage::set_with_opposite_prepared(
                            store, schema, metadata, id, feature, current,
                        )?,
                        None => storage::set_with_opposite(store, schema, id, feature, current)?,
                    }
                }
                Ok(())
            })
        })();
        self.steps = self.steps.saturating_add(budget.reads);
        result.map_err(ParseError::Storage)
    }
    fn current_index(&self, value: &Value) -> Result<usize, ParseError> {
        value
            .as_str()
            .and_then(|id| parsed_object_index(self.uri, id))
            .filter(|index| *index < self.elements.count())
            .ok_or_else(|| ParseError::Storage("Invalid current-object identity".into()))
    }
    fn discard_detached_objects(
        &mut self,
        resource: &str,
        root: Option<&str>,
    ) -> Result<Option<Vec<usize>>, String> {
        let uri = self.uri;
        let count = self.elements.count();
        let parsed_index = |id: &str| parsed_object_index(uri, id).filter(|index| *index < count);
        let mut budget = intersect_model::core::query::QueryBudget::new(
            self.limits
                .steps_per_resource
                .map_or(usize::MAX, |limit| limit.saturating_sub(self.steps)),
        );
        let result = (|| {
            budget.charge()?;
            let record = self
                .store
                .resource_record(resource)?
                .ok_or("Missing parsed resource")?;
            budget.charge_many(record.roots.len())?;
            if let Some(root) = root
                && (record.roots.len() < 2 || !record.roots.iter().any(|id| id == root))
            {
                return Ok(None);
            }
            let mut detached: Vec<_> = record
                .roots
                .iter()
                .filter(|id| Some(id.as_str()) != root && parsed_index(id).is_some())
                .cloned()
                .collect();
            if detached.is_empty() {
                return Ok(None);
            }
            let features =
                intersect_model::definitions::schema::FeatureIndex::new(self.package.schema());
            let mut removed = BTreeSet::new();
            while let Some(id) = detached.pop() {
                budget.charge()?;
                let index = parsed_index(&id)
                    .filter(|_| Some(id.as_str()) != root)
                    .ok_or("Detached containment escapes the parsed objects")?;
                if !removed.insert(index) {
                    continue;
                }
                if !self.store.inspect(&id, &mut |object| {
                    use intersect_model::definitions::schema::FeatureLookup;
                    let fields = features.feature_map(object.class())?;
                    budget.charge_many(fields.fields().len())?;
                    for field in fields
                        .fields()
                        .values()
                        .filter(|field| field.containment && !field.derived)
                    {
                        if let Some(value) =
                            object.value(&field.name).filter(|value| !value.is_null())
                        {
                            let mut retain_child = |value: storage::ValueView<'_>| {
                                budget.charge()?;
                                detached.push(
                                    value
                                        .as_str()
                                        .ok_or("Invalid detached containment value")?
                                        .to_owned(),
                                );
                                Ok::<_, String>(())
                            };
                            if let Some(items) = value.collection() {
                                for item in items.iter() {
                                    retain_child(item)?;
                                }
                            } else {
                                retain_child(value)?;
                            }
                        }
                    }
                    Ok(())
                })? {
                    return Err("Missing detached parsed object".into());
                }
                self.store.remove(&id)?;
            }
            budget.charge_many(self.pending.len())?;
            self.pending.retain(|reference| {
                parsed_index(&reference.owner).is_none_or(|index| !removed.contains(&index))
            });
            budget.charge_many(count)?;
            Ok(Some(
                (0..count)
                    .filter(|index| !removed.contains(index))
                    .collect(),
            ))
        })();
        self.steps = self.steps.saturating_add(budget.reads);
        result
    }
    fn computed_assignment(
        &mut self,
        owner: usize,
        feature: &'a str,
        many: bool,
        value: Value,
    ) -> Result<bool, ParseError> {
        if C::CONTEXT_SETTINGS {
            let context = self.package;
            return match context.computed_settings() {
                Some(settings) => {
                    self.computed_assignment_with(settings, owner, feature, many, value)
                }
                None => Ok(false),
            };
        }
        let Some(settings) = self.settings else {
            return Ok(false);
        };
        self.computed_assignment_with(settings, owner, feature, many, value)
    }
    fn computed_assignment_with<D: draft::ParserComputedSettings<S> + ?Sized>(
        &mut self,
        settings: &D,
        owner: usize,
        feature: &'a str,
        many: bool,
        value: Value,
    ) -> Result<bool, ParseError> {
        let id = self.identity(owner);
        let class = self
            .store
            .class(&id)
            .map_err(ParseError::Storage)?
            .ok_or_else(|| ParseError::Storage("Missing computed owner".into()))?;
        if !settings.supports(&class, feature) {
            return Ok(false);
        }
        let remaining = self
            .limits
            .steps_per_resource
            .map(|n| n.saturating_sub(self.steps))
            .unwrap_or(usize::MAX);
        let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
        let edit = if many {
            storage::ComputedEdit::Append(value)
        } else {
            storage::ComputedEdit::Set(value)
        };
        let result = settings.apply(
            self.store,
            &id,
            (&class, feature),
            edit,
            &mut budget,
            self.conversions,
        );
        self.steps = self.steps.saturating_add(budget.reads);
        result.map_err(ParseError::Storage)?;
        if !many && let Some(&previous) = self.scalar_pending.get(&(owner, feature)) {
            self.undo.push(Undo::Scalar {
                owner,
                field: feature,
                unresolved: Some(previous),
            });
            self.set_scalar_pending(owner, feature, None)?;
        }
        Ok(true)
    }
    fn capture_without_object(
        &mut self,
        class: &str,
        feature: &'a str,
        many: bool,
    ) -> Result<usize, ParseError> {
        if !self.uses_native_v82() {
            return Err(ParseError::Storage(
                "Capture requires a current object".into(),
            ));
        }
        // An admitted object call can complete without constructing an object.
        // Capture still creates its wrapper. Only a scalar capture assigns a
        // value when there is no child.
        let start = self.construction_offset(self.construction.map(|(_, entry)| entry))?;
        let next = self.create_current(class, start)?;
        if !many {
            let end = self.previous_token().map_or(start, |token| token.end);
            self.write_captured_value(next, feature, false, Value::Null, (end, end))?;
        }
        Ok(next)
    }
    fn capture_current(
        &mut self,
        owner: Current,
        class: &str,
        feature: &'a str,
        many: bool,
    ) -> Result<usize, ParseError> {
        let delegated = self.retained_tokens && owner.delegated;
        let owned_span = if self.has_owned_rule_spans() && !delegated {
            Some(self.owned_rule_interval(self.construction.map(|(_, entry)| entry))?)
        } else {
            None
        };
        let owner = owner.index;
        let mut span = None;
        self.store
            .inspect(&self.identity(owner), &mut |object| {
                span = Some((object.start(), object.end()));
                Ok(())
            })
            .map_err(ParseError::Storage)?;
        let (previous_start, previous_end) =
            span.ok_or_else(|| ParseError::Storage("Missing captured object".into()))?;
        let (start, end) = owned_span.unwrap_or_else(|| {
            (
                previous_start,
                self.previous_token()
                    .map_or(previous_start, |token| token.end),
            )
        });
        if !delegated && (start != previous_start || end != previous_end) {
            self.store
                .set_span(&self.identity(owner), start, end)
                .map_err(ParseError::Storage)?;
        }
        let action_start = if self.has_owned_rule_spans() {
            self.construction_offset(self.construction.map(|(_, entry)| entry))?
        } else if self.retained_tokens {
            self.construction.map_or(start, |(_, start)| start)
        } else {
            start
        };
        let next = self.create_current(class, action_start)?;
        let captured = Value::String(self.identity(owner).to_string());
        self.write_captured_value(next, feature, many, captured, (start, end))?;
        Ok(next)
    }
    fn write_captured_value(
        &mut self,
        next: usize,
        feature: &'a str,
        many: bool,
        captured: Value,
        (start, end): (usize, usize),
    ) -> Result<(), ParseError> {
        self.admit_assignment(next, feature, many)?;
        if C::NEEDS_VALUE_ADMISSION {
            if end < start {
                return Err(ParseError::Storage(
                    "Invalid captured object source range".into(),
                ));
            }
            let mut location = self.parse_location()?;
            // Existing captured-object start and last consumed token, not the
            // following lookahead token, define this already parsed value.
            location.start = start;
            location.end = end;
            self.admit_assignment_value(next, feature, many, &captured, location)?;
        }
        if self.computed_assignment(next, feature, many, captured.clone())? {
            return Ok(());
        }
        self.assignment_undo(next, feature, many)?;
        self.write_parsed_value(&self.identity(next), feature, many, captured)?;
        if !many {
            self.set_scalar_pending(next, feature, None)?;
        }
        Ok(())
    }
    fn prediction_symbol_at(&self, index: usize) -> Result<grammar::PredictionSymbol, ParseError> {
        let Some(token) = self.tokens.get(index) else {
            return Ok(grammar::PredictionSymbol::End);
        };
        let lexical = self
            .package
            .grammar()
            .and_then(|g| g.lexical_prediction.as_ref())
            .ok_or_else(|| ParseError::Storage("Missing document lexical program".into()))?;
        let selected = token
            .lexical_alternative
            .ok_or_else(|| ParseError::Storage("Missing original lexical winner".into()))?;
        Ok(
            match lexical.alternative(selected).map_err(ParseError::Storage)? {
                grammar::LexicalAlternative::Keyword(s) => {
                    grammar::PredictionSymbol::Keyword(s.clone())
                }
                grammar::LexicalAlternative::UnitKeyword(value) => {
                    grammar::PredictionSymbol::UnitKeyword(value.clone())
                }
                grammar::LexicalAlternative::Terminal(s) => {
                    grammar::PredictionSymbol::Terminal(s.clone())
                }
            },
        )
    }
    fn document_peek_after(&mut self) -> Result<usize, ParseError> {
        self.visible_token_after(self.cursor.position)
    }
    fn visible_token_after(&mut self, position: usize) -> Result<usize, ParseError> {
        self.visible_token_after_with_policy(position, self.hidden_policy)
    }
    fn visible_token_after_with_policy(
        &mut self,
        position: usize,
        hidden: &[String],
    ) -> Result<usize, ParseError> {
        let mut cursor = self.cursor;
        cursor.position = position
            .checked_add(1)
            .ok_or_else(|| ParseError::Storage("Document cursor overflow".into()))?;
        let lexical = self
            .package
            .grammar()
            .and_then(|g| g.lexical_prediction.as_ref())
            .ok_or_else(|| ParseError::Storage("Missing document lexical program".into()))?;
        let mut work = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps));
        let before = work;
        let result = cursor.skip_hidden(
            &self.tokens,
            |t| {
                if t.lexical_alternative.is_none() {
                    Ok(true)
                } else {
                    hidden_token(t, hidden, lexical)
                }
            },
            &mut work,
        );
        if let (Some(before), Some(after)) = (before, work) {
            self.steps = self.steps.saturating_add(before - after)
        }
        result.map_err(ParseError::Budget)?;
        Ok(cursor.position)
    }
    fn document_follow(
        &mut self,
        path: &str,
        callers: usize,
    ) -> Result<BTreeSet<grammar::PredictionSymbol>, ParseError> {
        let document = self
            .document
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing document capture".into()))?;
        let callers = document
            .calls
            .get(..callers)
            .ok_or_else(|| ParseError::Storage("Invalid document return context".into()))?
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        Self::token_follow(self.package, self.limits, &mut self.steps, path, &callers)
    }
    fn token_follow(
        package: &C,
        limits: EvaluationLimits,
        steps: &mut usize,
        path: &str,
        callers: &[&str],
    ) -> Result<BTreeSet<grammar::PredictionSymbol>, ParseError> {
        let program = package
            .grammar()
            .and_then(|g| g.parser_prediction.as_ref())
            .ok_or_else(|| {
                ParseError::Storage("Missing prediction program for token recovery".into())
            })?;
        let mut work = limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(*steps));
        let before = work;
        let result = program.recovery_symbols_with_work(path, callers, &mut work);
        if let (Some(before), Some(after)) = (before, work) {
            *steps = steps.saturating_add(before - after)
        }
        result.map_err(|e| {
            if e.contains("budget") || e.contains("depth") {
                ParseError::Budget(e)
            } else {
                ParseError::Storage(e)
            }
        })
    }
    fn document_expected(&self, symbol: &grammar::PredictionSymbol) -> String {
        match symbol {
            grammar::PredictionSymbol::Keyword(s) => format!("'{s}'"),
            grammar::PredictionSymbol::UnitKeyword(units) => {
                format!("'{}'", document::unit_message(units.clone()).0)
            }
            grammar::PredictionSymbol::Terminal(s) => {
                let name = s.rsplit("::").next().unwrap_or(s);
                let Some(grammar) = self
                    .package
                    .grammar()
                    .filter(|grammar| grammar.profile == grammar::Profile::NativeV82)
                else {
                    return format!("RULE_{name}");
                };
                // Xtext labels the retained declarations in lexical order.
                // Display names never participate in recognition or recovery.
                if s.starts_with('@') {
                    let rank = grammar
                        .terminal_order
                        .iter()
                        .filter(|terminal| terminal.rsplit("::").next() == Some(name))
                        .position(|terminal| terminal == s);
                    match rank {
                        Some(1) => return format!("SUPER_{name}"),
                        Some(rank) if rank > 1 => return format!("SUPER_{}_{name}", rank - 1),
                        _ => {}
                    }
                }
                format!("RULE_{}", name.to_ascii_uppercase())
            }
            grammar::PredictionSymbol::End => "EOF".into(),
        }
    }

    fn compact_token_failure(
        &mut self,
        message: String,
        path: Option<&'a str>,
        expected: impl FnOnce() -> grammar::PredictionSymbol,
    ) -> ParseError {
        let required_at_eof = self.uses_native_v82() && self.cursor.position == self.tokens.len();
        let error = self.fail(message);
        let reuse = &mut self.nested_decisions.reuse;
        if (required_at_eof || reuse.compact_diagnostic_calls.is_some())
            && self.cursor.position == self.farthest
            && let Some(path) = path
        {
            reuse.compact_token_failure = Some(CompactTokenFailure {
                expected: expected(),
                original: self.expected.clone(),
                path,
                token: self.cursor.position,
                hidden: self.hidden_policy,
                callers: reuse.compact_diagnostic_calls.clone().unwrap_or_default(),
            });
        }
        error
    }

    fn compact_recover_token(
        &mut self,
        path: Option<&str>,
        expected: &grammar::PredictionSymbol,
    ) -> Result<Option<CompactTokenRepair>, ParseError> {
        let at = self.cursor.position;
        let reuse = &self.nested_decisions.reuse;
        let (Some(path), Some(_), Some(callers)) = (
            path,
            reuse.compact_repairs.as_ref(),
            reuse.compact_diagnostic_calls.as_ref(),
        ) else {
            return Ok(None);
        };
        if at >= self.tokens.len() {
            return Ok(None);
        }
        let callers = callers.clone();
        let next = self.visible_token_after(at)?;
        let label = self.document_expected(expected);
        let (repair, message) = if &self.prediction_symbol_at(next)? == expected {
            self.step()?;
            if self.datatype_use == DatatypeUse::Reference {
                self.append_datatype_token(at)?;
            }
            // Lookahead already traversed this hidden trivia under the current policy.
            self.cursor.position = next;
            (
                CompactTokenRepair::Delete,
                self.compact_token_message(
                    at,
                    "extraneous input '",
                    &format!("' expecting {label}"),
                ),
            )
        } else if Self::token_follow(self.package, self.limits, &mut self.steps, path, &callers)?
            .contains(&self.prediction_symbol_at(at)?)
        {
            (
                CompactTokenRepair::Insert,
                self.compact_token_message(at, &format!("missing {label} at '"), "'"),
            )
        } else {
            return Ok(None);
        };
        let token = &self.tokens[at];
        let message =
            message.ok_or_else(|| ParseError::Storage("Missing compact recovery token".into()))?;
        let reuse = &mut self.nested_decisions.reuse;
        let repairs = reuse
            .compact_repairs
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing compact recovery diagnostics".into()))?;
        // The token matched after a deletion is part of the same repair.
        // A subsequent ordinary match re-enables reporting in both modes.
        if self.cursor.matched >= reuse.compact_report_after_match
            && repairs
                .last()
                .is_none_or(|previous| previous.conversion_start.is_some() || previous.token != at)
        {
            repairs.push(CompactRepair {
                token: at,
                diagnostic: Diagnostic::new(self.uri, token.start, token.end, message),
                conversion_start: None,
                discarded_end: None,
            });
        }
        let matches_to_resume = if matches!(repair, CompactTokenRepair::Delete) {
            2
        } else {
            1
        };
        reuse.compact_report_after_match = self.cursor.matched.saturating_add(matches_to_resume);
        Ok(Some(repair))
    }

    fn compact_token_diagnostic(&mut self, original: &str) -> Option<String> {
        let failure = self.nested_decisions.reuse.compact_token_failure.take()?;
        let position = self
            .diagnostic_position
            .unwrap_or_else(|| self.farthest.max(self.cursor.position));
        if position != failure.token || position > self.tokens.len() || original != failure.original
        {
            return None;
        }
        let grammar = self.package.grammar()?;
        let expected = failure.expected;
        let label = self.document_expected(&expected);
        let mismatch = format!("' expecting {label}");
        if position == self.tokens.len() {
            return self.compact_token_message(position, "mismatched input '", &mismatch);
        }
        let following = self
            .visible_token_after_with_policy(position, failure.hidden)
            .ok()?;
        // The next visible token can prove a deletion without a return stack.
        if self.prediction_symbol_at(following).ok()? == expected {
            return self.compact_token_message(position, "extraneous input '", &mismatch);
        }

        // Use the caller occurrences active at the mismatch. The parser has
        // already unwound them by the time the compact diagnostic is rendered.
        let program = grammar.parser_prediction.as_ref()?;
        let before = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps));
        let mut work = before;
        let follow = program.recovery_symbols_with_work(failure.path, &failure.callers, &mut work);
        if let (Some(before), Some(after)) = (before, work) {
            self.steps += before - after;
        }
        if follow
            .ok()?
            .contains(&self.prediction_symbol_at(position).ok()?)
        {
            self.compact_token_message(position, &format!("missing {label} at '"), "'")
        } else {
            self.compact_token_message(position, "mismatched input '", &mismatch)
        }
    }

    fn record_compact_eof_followup(&mut self, call: &Expr, message: &str) -> Option<()> {
        let reuse = &mut self.nested_decisions.reuse;
        let failure = reuse.compact_eof_failure.as_mut()?;
        let (site, callers) = reuse.compact_diagnostic_calls.as_deref()?.split_last()?;
        if failure.call != Some(*site)
            || Some(*site) != call.prediction_path.as_deref()
            || failure.primary != message
        {
            return None;
        }
        // Consult the failing call's continuation once, including in recursion.
        failure.call = None;
        let program = self.package.grammar()?.parser_prediction.as_ref()?;
        let before = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps));
        let mut work = before;
        let keyword = program.recovery_keyword_after_call(site, callers, &mut work);
        if let (Some(before), Some(after)) = (before, work) {
            self.steps += before - after;
        }
        let suffix = format!("' expecting {}", self.document_expected(keyword?));
        let text = self.compact_token_message(self.tokens.len(), "mismatched input '", &suffix)?;
        let last = self.tokens.last()?;
        self.nested_decisions
            .reuse
            .compact_eof_failure
            .as_mut()?
            .followup = Some(Diagnostic::new(self.uri, last.start, last.end, text));
        Some(())
    }
    fn document_report(
        &mut self,
        message: String,
        expected: Option<String>,
        recovery: document::Recovery,
        force: bool,
    ) -> Result<(), ParseError> {
        let at = self.cursor.position;
        if self.uses_native_v82()
            && at < self.tokens.len()
            && let Some(end) = self
                .document
                .as_ref()
                .and_then(|document| document.pending_lexical_end_before(at))
        {
            // Recovery reports at the visible lookahead. Record preceding
            // lexical errors before a diagnostic anchored to that token.
            self.document_flush(end)?;
        }
        let start = self.document_at(at);
        let end = self
            .document
            .as_ref()
            .and_then(|d| d.token_range(at))
            .map_or(start, |r| r.end);
        self.document
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing document report context".into()))?
            .report(
                message,
                intersect_model::core::text_document::TextRange { start, end },
                expected,
                recovery,
                force,
            )
            .map_err(ParseError::Storage)
    }
    fn document_conversion_failure(
        &mut self,
        start: usize,
        message: String,
        target: document::ConversionNode,
        value: Value,
    ) -> Result<Value, ParseError> {
        let end = if self.uses_native_v82()
            && self.retained_tokens
            && matches!(target, document::ConversionNode::CalledRule)
        {
            // Lookahead can skip trailing hidden tokens after the rule's
            // final match. Those tokens are outside the converted spelling.
            self.cursor.last_matched
        } else {
            self.cursor.position.checked_sub(1)
        }
        .ok_or_else(|| ParseError::Storage("Conversion has no committed token".into()))?;
        let capture = self
            .document
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing conversion document context".into()))?;
        let first = capture
            .token_range(start)
            .ok_or_else(|| ParseError::Storage("Missing first conversion source token".into()))?;
        let last = capture
            .token_range(end)
            .ok_or_else(|| ParseError::Storage("Missing final conversion source token".into()))?;
        capture
            .conversion_issue(
                message,
                intersect_model::core::text_document::TextRange {
                    start: first.start,
                    end: last.end,
                },
                target,
            )
            .map_err(ParseError::Storage)?;
        Ok(value)
    }
    fn complete_scalar_conversion(
        &mut self,
        value: Result<Value, String>,
        start: usize,
        target: document::ConversionNode,
    ) -> Result<Value, ParseError> {
        match value {
            Ok(value) => Ok(value),
            Err(message) if self.datatype_use == DatatypeUse::Reference => {
                let (start, end) = if self.retained_tokens
                    && matches!(target, document::ConversionNode::CalledRule)
                {
                    self.datatype_span
                        .and_then(DatatypeCapture::span)
                        .ok_or_else(|| {
                            ParseError::Storage("Missing datatype reference conversion span".into())
                        })?
                } else {
                    let start = self
                        .tokens
                        .get(start)
                        .ok_or_else(|| {
                            ParseError::Storage("Missing first reference conversion token".into())
                        })?
                        .start;
                    let end = self
                        .previous_token()
                        .ok_or_else(|| {
                            ParseError::Storage("Missing last reference conversion token".into())
                        })?
                        .end;
                    (start, end)
                };
                Err(ParseError::ReferenceConversion {
                    message,
                    start,
                    end,
                })
            }
            Err(message) if self.document.is_some() && self.uses_native_v82() => {
                self.document_conversion_failure(start, message, target, Value::Null)
            }
            Err(message) => {
                self.cursor.position = start;
                Err(self.fail(message))
            }
        }
    }
    fn finish_nominal_spelling_failure(
        &mut self,
        start: usize,
        message: String,
        scope: Option<(usize, Option<CompactEmptyDatatype>)>,
    ) -> Result<Value, ParseError> {
        if self.document.is_none()
            && self.datatype_use != DatatypeUse::Reference
            && let Some((first, last)) = self.datatype_span.and_then(DatatypeCapture::span)
            && first < last
            && let Some(repairs) = &mut self.nested_decisions.reuse.compact_repairs
        {
            // The spelling provider failed after the rule committed its tokens.
            // Report the full consumed range and omit the failed assignment.
            repairs.push(CompactRepair {
                token: start,
                diagnostic: Diagnostic::new(self.uri, first, last, message),
                conversion_start: Some(
                    scope
                        .and_then(|(_, compact)| compact)
                        .map_or(first, |compact| compact.offset),
                ),
                discarded_end: None,
            });
            return Ok(Value::Null);
        }
        let value = self.complete_scalar_conversion(
            Err(message),
            start,
            document::ConversionNode::CalledRule,
        )?;
        if let (Some((first, _)), Some(doc)) = (scope, &mut self.document) {
            doc.order_last_conversion_before(first)
                .map_err(ParseError::Storage)?;
        }
        Ok(value)
    }

    fn complete_committed_scalar_conversion(
        &mut self,
        result: Result<Value, String>,
        matched: usize,
        target: document::ConversionNode,
    ) -> Result<Value, ParseError> {
        if self.uses_native_v82()
            && self.document.is_none()
            && self.datatype_use != DatatypeUse::Reference
            && let Err(message) = &result
            && let Some((start, end)) = match target {
                document::ConversionNode::CalledRule => {
                    self.datatype_span.and_then(DatatypeCapture::span)
                }
                document::ConversionNode::MatchedTerminal => self
                    .tokens
                    .get(matched)
                    .map(|token| (token.start, token.end)),
            }
            && let Some(repairs) = &mut self.nested_decisions.reuse.compact_repairs
        {
            repairs.push(CompactRepair {
                token: matched,
                diagnostic: Diagnostic::new(self.uri, start, end, message.clone()),
                conversion_start: Some(start),
                discarded_end: None,
            });
            return Ok(Value::Null);
        }
        self.complete_scalar_conversion(result, matched, target)
    }

    fn complete_string_conversion(
        &mut self,
        spelling: &str,
        start: usize,
        target: document::ConversionNode,
    ) -> Result<Value, ParseError> {
        if self.uses_native_v82() {
            return self.complete_recovering_string_conversion(
                spelling.encode_utf16(),
                start,
                target,
            );
        }
        self.complete_scalar_conversion(
            rule_conversion::string(spelling)
                .map(Value::String)
                .map_err(|message| {
                    if matches!(target, document::ConversionNode::MatchedTerminal) {
                        format!("Invalid STRING literal: {message}")
                    } else {
                        message
                    }
                }),
            start,
            target,
        )
    }
    fn complete_recovering_string_conversion(
        &mut self,
        units: impl Iterator<Item = u16> + Clone,
        start: usize,
        target: document::ConversionNode,
    ) -> Result<Value, ParseError> {
        let reference = self.datatype_use == DatatypeUse::Reference;
        match rule_conversion::recovering_string(units, reference) {
            Ok((value, Some(message))) if !reference && self.document.is_some() => {
                self.document_conversion_failure(start, message, target, value)
            }
            Ok((_, Some(message))) if !reference => {
                self.complete_scalar_conversion(Err(message), start, target)
            }
            Ok((value, _)) => Ok(value),
            Err(message) => self.complete_scalar_conversion(Err(message), start, target),
        }
    }
    fn complete_unit_string_conversion(
        &mut self,
        units: &[u16],
        converter: Option<grammar::StandardDatatypeConverter>,
        start: usize,
        target: document::ConversionNode,
    ) -> Result<Value, ParseError> {
        if converter == Some(grammar::StandardDatatypeConverter::QuotedString) {
            return self.complete_recovering_string_conversion(
                units.iter().copied(),
                start,
                target,
            );
        }
        self.complete_scalar_conversion(
            rule_conversion::unquoted_string_units(
                units,
                converter,
                self.datatype_use == DatatypeUse::Reference,
            ),
            start,
            target,
        )
    }
    fn document_discard(&mut self) -> Result<(), ParseError> {
        self.step()?;
        let index = self.cursor.position;
        if index >= self.tokens.len() {
            return Ok(());
        }
        self.document_flush(index)?;
        let key = match self.prediction_symbol_at(index)? {
            grammar::PredictionSymbol::Terminal(name) => Some(format!("terminal/{name}")),
            _ => None,
        };
        let previous = self.document_feature.take();
        let result = self.document_leaf(index, key.as_deref(), false);
        self.document_feature = previous;
        result?;
        if self.datatype_use == DatatypeUse::Reference {
            self.append_datatype_token(index)?;
        }
        self.cursor.position += 1;
        self.skip_hidden()
    }
    /// True consumes an actually observed unwanted token and retries the real
    /// match; false inserts a logical missing token with no synthetic source leaf.
    fn document_recover_token(
        &mut self,
        expected: grammar::PredictionSymbol,
    ) -> Result<bool, ParseError> {
        let index = self.cursor.position;
        let label = self.document_expected(&expected);
        let label_units: Vec<u16> = match &expected {
            grammar::PredictionSymbol::UnitKeyword(units) => {
                let quote = u16::from(b'\'');
                std::iter::once(quote)
                    .chain(units.iter().copied())
                    .chain(std::iter::once(quote))
                    .collect()
            }
            _ => label.encode_utf16().collect(),
        };
        let following = if index < self.tokens.len() {
            Some(self.document_peek_after()?)
        } else {
            None
        };
        let unwanted = if let Some(at) = following {
            self.prediction_symbol_at(at)? == expected
        } else {
            false
        };
        if unwanted {
            let document = self
                .document
                .as_mut()
                .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?;
            let message = document
                .token_message_units(
                    index,
                    "extraneous input '".encode_utf16(),
                    "' expecting "
                        .encode_utf16()
                        .chain(label_units.iter().copied()),
                )
                .map_err(ParseError::Storage)?;
            self.document_report(message, Some(label), document::Recovery::Delete, false)?;
            self.document_discard()?;
            self.document
                .as_mut()
                .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?
                .recovered_match = true;
            return Ok(true);
        }
        // The generated outer wrapper uses FOLLOW_2={EOR}; with no live
        // caller frames ANTLR keeps EOR, admitting missing EOF at any LA(1).
        // Deletion above still takes precedence. Inner rule end follows remain
        // the exact actual call-return context, never a grammar-wide union.
        if expected == grammar::PredictionSymbol::End {
            let message = self
                .document
                .as_mut()
                .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?
                .token_message(index, "missing EOF at '", "'")
                .map_err(ParseError::Storage)?;
            self.document_report(message, Some(label), document::Recovery::Insert, false)?;
            return Ok(false);
        }
        if index < self.tokens.len() {
            let path = self.document_origin.ok_or_else(|| {
                ParseError::Storage("Missing original mismatch occurrence".into())
            })?;
            let calls = self
                .document
                .as_ref()
                .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?
                .calls
                .len();
            if self
                .document_follow(path, calls)?
                .contains(&self.prediction_symbol_at(index)?)
            {
                let document = self.document.as_mut().ok_or_else(|| {
                    ParseError::Storage("Missing document recovery context".into())
                })?;
                let message = document
                    .token_message_units(
                        index,
                        "missing "
                            .encode_utf16()
                            .chain(label_units.iter().copied())
                            .chain(" at '".encode_utf16()),
                        "'".encode_utf16(),
                    )
                    .map_err(ParseError::Storage)?;
                self.document_report(message, Some(label), document::Recovery::Insert, false)?;
                return Ok(false);
            }
        }
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?;
        let message = document
            .token_message_units(
                index,
                "mismatched input '".encode_utf16(),
                "' expecting "
                    .encode_utf16()
                    .chain(label_units.iter().copied()),
            )
            .map_err(ParseError::Storage)?;
        Err(self.fail(message))
    }
    fn document_recover_rule(&mut self, message: String) -> Result<(), ParseError> {
        let message = if message == "No viable predicted alternative" {
            self.document
                .as_mut()
                .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?
                .token_message(
                    self.cursor.position,
                    "no viable alternative at input '",
                    "'",
                )
                .map_err(ParseError::Storage)?
        } else {
            message
        };
        self.document_report(message, None, document::Recovery::Resynchronize, true)?;
        let previous = self
            .document
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?
            .last_error_index;
        if previous == Some(self.cursor.position) && self.cursor.position < self.tokens.len() {
            self.document_discard()?;
        }
        self.document
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?
            .last_error_index = Some(self.cursor.position);
        let calls = self
            .document
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing document recovery context".into()))?
            .calls
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let follow =
            Self::rule_recovery_follow(self.package, self.limits, &mut self.steps, &calls)?;
        while !follow.contains(&self.prediction_symbol_at(self.cursor.position)?) {
            self.document_discard()?;
        }
        Ok(())
    }
    fn rule_recovery_follow(
        package: &C,
        limits: EvaluationLimits,
        steps: &mut usize,
        calls: &[&str],
    ) -> Result<BTreeSet<grammar::PredictionSymbol>, ParseError> {
        let grammar = package
            .grammar()
            .ok_or_else(|| ParseError::Storage("Missing document recovery grammar".into()))?;
        let program = grammar
            .parser_prediction
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing document prediction program".into()))?;
        let mut work = limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(*steps));
        let before = work;
        let mut follow = BTreeSet::from([grammar::PredictionSymbol::End]);
        let result = (|| -> Result<(), String> {
            let Some(entry_call) = calls.first() else {
                return Ok(());
            };
            let mut prefixed_states = None;
            for (index, path) in calls.iter().enumerate() {
                // A compact group dispatches to a synthetic member rule.
                // Keep its return context for authored calls, but it is not
                // an independent recovery boundary around the member.
                if path
                    .split('/')
                    .nth(1)
                    .is_some_and(grammar::is_compact_unordered_rule)
                {
                    continue;
                }
                program.extend_unordered_member_recovery(path, &mut follow, &mut work)?;
                if grammar.profile == grammar::Profile::NativeV82 {
                    program.extend_before_required_call_recovery(
                        path,
                        entry_call,
                        &mut prefixed_states,
                        &mut follow,
                        &mut work,
                    )?;
                }
                follow.extend(program.recovery_symbols_with_work(
                    path,
                    &calls[..index],
                    &mut work,
                )?);
            }
            Ok(())
        })();
        if let (Some(before), Some(after)) = (before, work) {
            *steps = steps.saturating_add(before - after)
        }
        result.map_err(|e| {
            if e.contains("budget") || e.contains("depth") {
                ParseError::Budget(e)
            } else {
                ParseError::Storage(e)
            }
        })?;
        Ok(follow)
    }
    fn compact_recover_called_rule(&mut self, original: &str) -> Result<bool, ParseError> {
        let reuse = &self.nested_decisions.reuse;
        let Some(calls) = reuse
            .compact_diagnostic_calls
            .as_ref()
            .filter(|calls| !calls.is_empty())
        else {
            return Ok(false);
        };
        let at = self.cursor.position;
        if reuse.compact_repairs.is_none() || at >= self.tokens.len() {
            return Ok(false);
        }
        let calls = calls.clone();
        let message = self
            .compact_token_diagnostic(original)
            .or_else(|| {
                (original == "No viable predicted alternative")
                    .then(|| {
                        self.compact_token_message(at, "no viable alternative at input '", "'")
                    })
                    .flatten()
            })
            .unwrap_or_else(|| original.to_owned());
        let token = &self.tokens[at];
        let reuse = &mut self.nested_decisions.reuse;
        let mut recorded = None;
        if let Some(diagnostics) = &mut reuse.compact_repairs
            && diagnostics
                .last()
                .is_none_or(|previous| previous.conversion_start.is_some() || previous.token != at)
        {
            recorded = Some(diagnostics.len());
            diagnostics.push(CompactRepair {
                token: at,
                diagnostic: Diagnostic::new(self.uri, token.start, token.end, message),
                conversion_start: None,
                discarded_end: None,
            });
        }
        let mut discarded_end = None;
        if reuse.compact_resync_at == Some(at) {
            discarded_end = Some(token.end);
            self.discard_compact_recovery_token()?;
        }
        self.nested_decisions.reuse.compact_resync_at = Some(self.cursor.position);
        let follow =
            Self::rule_recovery_follow(self.package, self.limits, &mut self.steps, &calls)?;
        while !follow.contains(&self.prediction_symbol_at(self.cursor.position)?) {
            discarded_end = self.tokens.get(self.cursor.position).map(|token| token.end);
            self.discard_compact_recovery_token()?;
        }
        if let Some(index) = recorded
            && let Some(repair) = self
                .nested_decisions
                .reuse
                .compact_repairs
                .as_mut()
                .and_then(|repairs| repairs.get_mut(index))
        {
            repair.discarded_end = discarded_end;
        }
        self.farthest = self.cursor.position;
        self.diagnostic_position = None;
        self.expected.clear();
        self.nested_decisions.reuse.compact_eof_failure = None;
        Ok(true)
    }

    fn discard_compact_recovery_token(&mut self) -> Result<(), ParseError> {
        self.step()?;
        if self.datatype_use == DatatypeUse::Reference {
            self.append_datatype_token(self.cursor.position)?;
        }
        self.cursor.position += 1;
        self.skip_hidden()
    }
    fn recover_rule(&mut self, message: &str) -> Result<bool, ParseError> {
        if self.document.is_some() {
            self.document_recover_rule(message.to_owned())?;
            Ok(true)
        } else {
            self.compact_recover_called_rule(message)
        }
    }
    fn finish_rule_syntax(&mut self, result: Result<Value, ParseError>) -> Result<(), ParseError> {
        match result {
            Err(ParseError::Syntax(ref message)) if self.recover_rule(message)? => Ok(()),
            result => result.map(drop),
        }
    }
    fn document_at(&self, index: usize) -> usize {
        if self.document.is_none() {
            return 0;
        }
        self.utf16_positions
            .get(index)
            .copied()
            .unwrap_or_else(|| self.raw_source.encode_utf16().count())
    }
    fn document_call_at(&self) -> usize {
        // A call can match empty input before trivia still owed to its caller.
        self.document_at(
            self.document
                .as_ref()
                .map_or(self.cursor.position, |d| d.emitted),
        )
    }
    fn document_leaf(
        &mut self,
        index: usize,
        origin: Option<&str>,
        hidden: bool,
    ) -> Result<(), ParseError> {
        if self.document.is_none() {
            return Ok(());
        }
        self.tokens
            .get(index)
            .ok_or_else(|| ParseError::Storage("Missing document lexical record".into()))?;
        let range = self
            .document
            .as_ref()
            .and_then(|d| d.token_range(index))
            .ok_or_else(|| {
                ParseError::Storage("Missing exact document source-unit range".into())
            })?;
        let native_v82 = self.uses_native_v82();
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing document capture".into()))?;
        let node = if let Some(node) = document
            .lexical_leaf(index, range, native_v82)
            .map_err(ParseError::Storage)?
        {
            node
        } else {
            document
                .leaf(origin, range, hidden)
                .map_err(ParseError::Storage)?
        };
        if !hidden && let Some((owner, feature)) = self.document_feature {
            document
                .feature(&format!("{}#{owner}", self.uri), feature, node)
                .map_err(ParseError::Storage)?;
        }
        document.emitted = index + 1;
        Ok(())
    }
    fn document_flush(&mut self, until: usize) -> Result<(), ParseError> {
        while let Some(index) = self
            .document
            .as_ref()
            .map(|d| d.emitted)
            .filter(|index| *index < until)
        {
            let token = self
                .tokens
                .get(index)
                .ok_or_else(|| ParseError::Storage("Missing retained document trivia".into()))?;
            let key = token
                .lexical_alternative
                .and_then(|index| {
                    self.package
                        .grammar()?
                        .lexical_prediction
                        .as_ref()?
                        .alternative(index)
                        .ok()
                })
                .and_then(|a| {
                    if let grammar::LexicalAlternative::Terminal(name) = a {
                        Some(format!("terminal/{name}"))
                    } else {
                        None
                    }
                });
            self.document_leaf(index, key.as_deref(), true)?;
        }
        Ok(())
    }
    fn document_append_all(&mut self) -> Result<(), ParseError> {
        if self.document.is_none() {
            return Ok(());
        }
        while let Some(index) = self
            .document
            .as_ref()
            .map(|d| d.emitted)
            .filter(|i| *i < self.tokens.len())
        {
            let token = &self.tokens[index];
            let lexical = self
                .package
                .grammar()
                .and_then(|g| g.lexical_prediction.as_ref())
                .ok_or_else(|| ParseError::Storage("Missing document lexical program".into()))?;
            let hidden = if token.lexical_alternative.is_none() {
                true
            } else {
                hidden_token(token, self.hidden_policy, lexical).map_err(ParseError::Storage)?
            };
            let key = token
                .lexical_alternative
                .and_then(|i| lexical.alternative(i).ok())
                .and_then(|a| {
                    if let grammar::LexicalAlternative::Terminal(name) = a {
                        Some(format!("terminal/{name}"))
                    } else {
                        None
                    }
                });
            self.document_leaf(index, key.as_deref(), hidden)?;
        }
        self.cursor.position = self.tokens.len();
        Ok(())
    }
    fn document_match(&mut self, index: usize) -> Result<(), ParseError> {
        if self.document.is_none() {
            return Ok(());
        }
        self.document
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing document match context".into()))?
            .matched();
        self.document_flush(index)?;
        self.document_leaf(index, self.document_origin, false)
    }
    fn reconcile_live_work(
        &mut self,
        before: Option<usize>,
        after: Option<usize>,
    ) -> Result<(), ParseError> {
        match (before, after) {
            (Some(before), Some(after)) => {
                let used = before.checked_sub(after).ok_or_else(|| {
                    ParseError::Budget("Live caller hook expanded the original work pool".into())
                })?;
                self.steps = self.steps.checked_add(used).ok_or_else(|| {
                    ParseError::Budget("Live caller work accounting overflow".into())
                })?;
                Ok(())
            }
            (None, None) => Ok(()),
            _ => Err(ParseError::Budget(
                "Live caller hook changed the original finite-pool association".into(),
            )),
        }
    }
    fn live_entry_event(
        &mut self,
        entry: &str,
        begin: bool,
        success: bool,
    ) -> Result<(), ParseError> {
        let mut work = self
            .limits
            .steps_per_resource
            .map(|n| n.saturating_sub(self.steps));
        let before = work;
        let result = self
            .package
            .live_entry(self.uri, entry, begin, success, &mut work);
        self.reconcile_live_work(before, work)?;
        result.map_err(|e| {
            if e.contains("budget") || e.contains("depth") {
                ParseError::Budget(e)
            } else {
                ParseError::Storage(e)
            }
        })
    }
    fn live_call_event(&mut self, expression: &Expr, enter: bool) -> Result<(), ParseError> {
        let mut work = self
            .limits
            .steps_per_resource
            .map(|n| n.saturating_sub(self.steps));
        let before = work;
        let result = self
            .package
            .live_call(self.uri, expression, enter, &mut work);
        self.reconcile_live_work(before, work)?;
        result.map_err(|e| {
            if e.contains("budget") || e.contains("depth") {
                ParseError::Budget(e)
            } else {
                ParseError::Storage(e)
            }
        })
    }
    fn with_live_call<T>(
        &mut self,
        expression: &'a Expr,
        f: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        self.live_call_event(expression, true)?;
        let result = f(self);
        let closed = self.live_call_event(expression, false);
        match (result, closed) {
            (Err(original), _) => Err(original),
            (_, Err(error)) => Err(error),
            (Ok(value), Ok(())) => Ok(value),
        }
    }
    fn entry(&mut self, name: &str) -> Result<Value, ParseError> {
        if !C::LIVE_CALLERS {
            return self.entry_literal(name);
        }
        self.live_entry_event(name, true, true)?;
        let result = self.entry_literal(name);
        let closed = self.live_entry_event(name, false, result.is_ok());
        match (result, closed) {
            (Err(original), _) => Err(original),
            (_, Err(error)) => Err(error),
            (Ok(value), Ok(())) => Ok(value),
        }
    }
    fn entry_literal(&mut self, name: &str) -> Result<Value, ParseError> {
        let at = self.document_at(0);
        let node = self
            .document
            .as_mut()
            .map(|d| d.begin(&format!("rule/{name}/declaration"), at))
            .transpose()
            .map_err(ParseError::Storage)?;
        let result = self.entry_body(name);
        if result.is_ok() {
            self.document_append_all()?;
        } else if self.document.is_some()
            && let Err(ParseError::Syntax(message)) = &result
        {
            self.document_recover_rule(message.clone())?;
        }
        if let (Some(document), Some(node)) = (self.document.as_mut(), node) {
            document.close(node).map_err(ParseError::Storage)?;
        }
        result
    }
    fn entry_body(&mut self, name: &str) -> Result<Value, ParseError> {
        if !self.retained_tokens {
            return self.rule(name);
        }
        let policy = self
            .package
            .grammar()
            .and_then(|grammar| grammar.rules.get(name))
            .and_then(|rule| rule.hidden.as_deref());
        // Generated entryRule and rule both install explicit hidden clauses.
        // The outer entry policy remains active through its EOF match.
        let previous = self.enter_hidden(policy)?;
        let result = self.rule(name).and_then(|value| {
            self.skip_hidden()?;
            if self.cursor.position != self.tokens.len() {
                if self.document.is_some() {
                    self.document_recover_token(grammar::PredictionSymbol::End)?;
                    return Ok(value);
                }
                let reuse = &self.nested_decisions.reuse;
                if self.cursor.matched < reuse.compact_report_after_match
                    && reuse
                        .compact_repairs
                        .as_ref()
                        .is_some_and(|repairs| !repairs.is_empty())
                {
                    // The wrapper's EOF check is still inside the previous
                    // token recovery episode. Its repair rejects the resource.
                    return Ok(value);
                }
                if self.uses_native_v82()
                    && let Ok(next) = self.visible_token_after(self.cursor.position)
                {
                    let (prefix, suffix) = if next == self.tokens.len() {
                        ("extraneous input '", "' expecting EOF")
                    } else {
                        ("missing EOF at '", "'")
                    };
                    if let Some(message) =
                        self.compact_token_message(self.cursor.position, prefix, suffix)
                    {
                        return Err(self.fail(message));
                    }
                }
                return Err(self.fail("Unexpected trailing input"));
            }
            Ok(value)
        });
        // An ambiguous prediction already recorded its own decision token.
        if result.is_err() && !matches!(result, Err(ParseError::Ambiguous(_))) {
            self.diagnostic_position = Some(self.farthest.max(self.cursor.position));
        }
        self.restore_hidden(previous)?;
        result
    }
    fn rule(&mut self, name: &str) -> Result<Value, ParseError> {
        if self
            .package
            .grammar()
            .is_some_and(|g| g.profile.has_constant_guards())
        {
            self.rule_with_direct_dispatch(name)
        } else {
            self.rule_literal(name, false)
        }
    }
    fn rule_literal(
        &mut self,
        name: &str,
        fragment_as_spelling: bool,
    ) -> Result<Value, ParseError> {
        let policy = self
            .package
            .grammar()
            .and_then(|grammar| grammar.rules.get(name))
            .and_then(|rule| rule.hidden.as_deref());
        let previous = self.enter_hidden(policy)?;
        let result = self.rule_body(name, fragment_as_spelling);
        self.restore_hidden(previous)?;
        result
    }
    fn rule_body(&mut self, name: &str, fragment_as_spelling: bool) -> Result<Value, ParseError> {
        let undo_start = self.undo.len();
        self.depth += 1;
        if self.depth > self.limits.nesting {
            return Err(ParseError::Budget("Model nesting budget exceeded".into()));
        }
        let package = self.package;
        let grammar = package
            .grammar()
            .ok_or_else(|| ParseError::Syntax("Package has no text grammar".into()))?;
        let rule = grammar
            .rules
            .get(name)
            .ok_or_else(|| ParseError::Syntax("Missing parser rule".into()))?;
        // EObject semantic spans begin at the first significant token under
        // the newly installed policy, not at leading retained trivia.
        self.skip_hidden()?;
        let datatype_fragment = rule.is_authored_datatype_fragment(grammar.profile, name);
        if rule.fragment && !datatype_fragment {
            return Err(ParseError::Syntax(
                "Parser fragment requires a caller object".into(),
            ));
        }
        if rule.datatype.is_some() {
            let destination = match self.datatype_span {
                Some(DatatypeCapture::Destination(datatype)) => {
                    self.datatype_span = None;
                    Some(datatype)
                }
                _ => None,
            };
            let datatype_start = self.cursor.position;
            let empty_at = self.document_call_at();
            let issues_before = self.document.as_ref().map_or(0, |doc| doc.issues.len());
            let compact_empty = destination
                .and(self.nested_decisions.reuse.compact_repairs.as_ref())
                .filter(|_| {
                    self.datatype_use == DatatypeUse::Assignment && self.datatype_text.is_none()
                })
                .map(|repairs| CompactEmptyDatatype {
                    repairs_before: repairs.len(),
                    offset: self.previous_token().map_or(0, |token| token.end),
                });
            let parent = self.datatype_text.replace(DatatypeText::default());
            let result = self.expr(&rule.body, &mut None);
            let matched = result.is_ok();
            self.depth -= 1;
            let recovered = self.finish_rule_syntax(result);
            let child = self.datatype_text.take();
            self.datatype_text = parent;
            let child =
                child.ok_or_else(|| ParseError::Storage("Missing datatype text context".into()))?;
            if let Some(compact) = compact_empty
                && let Some(datatype) = destination
                && child.source_start().is_none()
                && self.cursor.position == self.tokens.len()
                && matches!(recovered, Err(ParseError::Syntax(_)))
                && let Some(Err(message)) = self.nominal_empty_conversion(name, datatype)
            {
                // At EOF a required token cannot be repaired locally. The
                // assigned rule's empty conversion can still own the issue.
                self.record_compact_empty_conversion(compact, message)?;
                return Ok(Value::Null);
            }
            recovered?;
            if let Some(parent) = self.datatype_text.as_mut() {
                let merged = if self.datatype_use == DatatypeUse::Reference {
                    parent.merge_reference(&child)
                } else {
                    parent.merge(&child)
                };
                merged.map_err(ParseError::Storage)?;
            }
            if datatype_fragment && !fragment_as_spelling {
                // A fragment contributes its nested lexical token to a datatype
                // caller, or only consumes syntax for an object caller. A
                // cross-reference consumes the fragment's matched spelling.
                return Ok(Value::Null);
            }
            let first_offset = child.source_start();
            let reference_end = (self.datatype_use == DatatypeUse::Reference)
                .then(|| child.reference_end())
                .flatten();
            let units = match child.into_units() {
                Some(units) => units,
                None if grammar.profile == grammar::Profile::NativeV82
                    || self.document.is_some() =>
                {
                    if grammar.profile == grammar::Profile::NativeV82
                        && matched
                        && rule.enum_literals.len() + rule.enum_unit_literals.len() == 1
                        && let Some(value) = rule.enum_values().next()
                    {
                        // An inserted literal completes a single-literal enum
                        // without supplying a source token.
                        return serde_json::to_value(value)
                            .map_err(|error| ParseError::Storage(error.to_string()));
                    }
                    if grammar.profile == grammar::Profile::NativeV82
                        && self.datatype_text.is_none()
                        && self.datatype_use == DatatypeUse::Assignment
                    {
                        let recovered_empty = destination.is_some()
                            && self.document.as_ref().is_some_and(|doc| {
                                doc.issues[issues_before..].iter().any(|issue| {
                                    matches!(
                                        issue.recovery,
                                        document::Recovery::Insert
                                            | document::Recovery::Resynchronize
                                    )
                                })
                            });
                        let value = self.complete_empty_datatype(
                            name,
                            rule,
                            self.empty_datatype_range(
                                empty_at,
                                recovered_empty.then_some(datatype_start),
                            ),
                            matched
                                || recovered_empty
                                || compact_empty.is_some_and(|compact| {
                                    self.nested_decisions
                                        .reuse
                                        .compact_repairs
                                        .as_ref()
                                        .is_some_and(|repairs| {
                                            repairs.len() > compact.repairs_before
                                        })
                                }),
                            destination,
                            compact_empty,
                        )?;
                        if destination.is_some()
                            && let Some(doc) = &mut self.document
                        {
                            doc.order_last_conversion_before(issues_before)
                                .map_err(ParseError::Storage)?;
                        }
                        if recovered_empty
                            && value.is_null()
                            && let Some(DatatypeCapture::Span(start, end)) = self.datatype_span
                            && start == end
                        {
                            self.datatype_span = Some(DatatypeCapture::RecoveredEmpty(start));
                        }
                        return Ok(value);
                    }
                    return Ok(Value::Null);
                }
                None => return Err(self.fail("Nullable datatype parser result is unsupported")),
            };
            if self.retained_tokens {
                let first_offset = first_offset
                    .ok_or_else(|| ParseError::Storage("Missing datatype source start".into()))?;
                let index = self
                    .utf16_positions
                    .binary_search(&first_offset)
                    .map_err(|_| {
                        ParseError::Storage("Datatype source start has no retained token".into())
                    })?;
                let start = self
                    .tokens
                    .get(index)
                    .ok_or_else(|| ParseError::Storage("Missing first datatype token".into()))?
                    .start;
                let last = match reference_end {
                    Some(end) => self
                        .utf16_positions
                        .partition_point(|offset| *offset < end)
                        .checked_sub(1)
                        .and_then(|index| self.tokens.get(index)),
                    None => self.previous_token(),
                };
                let end = last
                    .ok_or_else(|| ParseError::Storage("Missing final datatype token".into()))?
                    .end;
                self.datatype_span = Some(DatatypeCapture::Span(start, end));
            }
            let spelling = String::from_utf16(&units);
            if spelling.is_err() && self.datatype_text.is_some() {
                // The enclosing rule already owns the merged units and will
                // decide whether and how to convert them.
                return Ok(Value::Null);
            }
            if matches!(
                self.datatype_use,
                DatatypeUse::Presence | DatatypeUse::Entry | DatatypeUse::Discard
            ) || (self.datatype_use == DatatypeUse::Reference && self.datatype_text.is_some())
            {
                return match spelling {
                    Ok(text) => Ok(Value::String(text)),
                    Err(_)
                        if self.datatype_use == DatatypeUse::Entry
                            && grammar.profile == grammar::Profile::NativeV82 =>
                    {
                        Ok(Value::Array(units.into_iter().map(Value::from).collect()))
                    }
                    // A Boolean cross-reference operand only consumes syntax.
                    Err(_)
                        if self.datatype_use == DatatypeUse::Presence
                            && grammar.profile == grammar::Profile::NativeV82 =>
                    {
                        Ok(Value::Null)
                    }
                    Err(_) if self.datatype_use == DatatypeUse::Discard => Ok(Value::Null),
                    Err(_) => self.complete_scalar_conversion(
                        Err("Datatype spelling contains an isolated UTF-16 unit".into()),
                        datatype_start,
                        document::ConversionNode::CalledRule,
                    ),
                };
            }
            if rule.is_enum_declaration() {
                let value = if grammar
                    .lexical_prediction
                    .as_ref()
                    .is_some_and(|lexer| lexer.case_insensitive_keywords())
                {
                    let index = self.previous_token_index().ok_or_else(|| {
                        ParseError::Storage("Missing matched enum keyword token".into())
                    })?;
                    let keyword = self.prediction_symbol_at(index)?;
                    rule.enum_literals
                        .iter()
                        .find_map(|(text, value)| {
                            (grammar.keyword_symbol(text) == keyword).then_some(value)
                        })
                        .or_else(|| {
                            rule.enum_unit_literals.iter().find_map(|(units, value)| {
                                (grammar.unit_keyword_symbol(units) == keyword).then_some(value)
                            })
                        })
                } else {
                    match &spelling {
                        Ok(text) => rule.enum_literals.get(text),
                        Err(_) => rule
                            .enum_unit_literals
                            .iter()
                            .find(|(keyword, _)| keyword == &units)
                            .map(|(_, value)| value),
                    }
                }
                .ok_or_else(|| ParseError::Storage("Missing enum keyword binding".into()))?;
                package
                    .schema()
                    .enumerations
                    .get(&rule.class)
                    .ok_or_else(|| ParseError::Storage("Missing enum rule type".into()))?
                    .validate_value(value)
                    .map_err(ParseError::Storage)?;
                return serde_json::to_value(value)
                    .map_err(|error| ParseError::Storage(error.to_string()));
            }
            let nominal = if self.datatype_text.is_none()
                && rule.datatype == Some(grammar::Datatype::Nominal)
            {
                Some(self.nominal_parser_datatype(rule, destination)?)
            } else {
                None
            };
            let text = match spelling {
                Ok(text) => text,
                Err(_) => {
                    let conversion = document::ConversionNode::CalledRule;
                    if self.uses_native_v82() && rule.datatype == Some(grammar::Datatype::Enum) {
                        if self.datatype_text.is_some() {
                            // The parent datatype already received the raw units.
                            return Ok(Value::Null);
                        }
                        let enumeration = package
                            .schema()
                            .enumerations
                            .get(&rule.class)
                            .ok_or_else(|| ParseError::Storage("Missing enum rule type".into()))?;
                        if enumeration.serializable() {
                            let message = rule_conversion::invalid_enumerator_units(
                                enumeration.name(),
                                &units,
                            );
                            let message = if let Some(capture) = self.document.as_mut() {
                                capture
                                    .source_unit_message(message)
                                    .map_err(ParseError::Storage)?
                            } else {
                                document::unit_message(message.collect()).0
                            };
                            return self.complete_scalar_conversion(
                                Err(message),
                                datatype_start,
                                conversion,
                            );
                        }
                    }
                    let return_type =
                        nominal.map_or(rule.datatype, rule_conversion::nominal_scalar_return);
                    let builtin_character =
                        return_type.is_some_and(grammar::Datatype::is_builtin_character);
                    let ordinary_string = return_type == Some(grammar::Datatype::EString)
                        && if self.datatype_use == DatatypeUse::Reference {
                            self.step()?;
                            !self.package.has_string_rule_converter(name)
                        } else {
                            !self.package.supports_string_rule_conversion(name)
                        };
                    if grammar.profile == grammar::Profile::NativeV82
                        && match self.datatype_use {
                            DatatypeUse::Value | DatatypeUse::Assignment => {
                                builtin_character || ordinary_string
                            }
                            DatatypeUse::Reference => ordinary_string && nominal.is_none(),
                            DatatypeUse::Presence | DatatypeUse::Entry | DatatypeUse::Discard => {
                                false
                            }
                        }
                    {
                        let converter = self.standard_rule_converter(name, rule, nominal);
                        if let Some(converter) = converter
                            && let Err(message) = converter.check_return(return_type)
                        {
                            return self.complete_scalar_conversion(
                                Err(message),
                                datatype_start,
                                conversion,
                            );
                        }
                        if let Some(datatype) = nominal.filter(|datatype| !datatype.serializable())
                        {
                            return self.complete_scalar_conversion(
                                Err(format!("Datatype {} is not serializable", datatype.name())),
                                datatype_start,
                                conversion,
                            );
                        }
                        self.step()?;
                        let value = if builtin_character {
                            serde_json::json!({"kind": "char16", "unit": units[0]})
                        } else {
                            self.complete_unit_string_conversion(
                                &units,
                                converter,
                                datatype_start,
                                conversion,
                            )?
                        };
                        return match nominal {
                            Some(datatype) if !value.is_null() => datatype
                                .bind_value(value)
                                .and_then(|value| {
                                    serde_json::to_value(value).map_err(|error| error.to_string())
                                })
                                .map_err(ParseError::Storage),
                            _ => Ok(value),
                        };
                    }
                    return self.complete_scalar_conversion(
                        Err("Datatype spelling contains an isolated UTF-16 unit".into()),
                        datatype_start,
                        conversion,
                    );
                }
            };
            if rule.datatype == Some(grammar::Datatype::EString)
                && self.datatype_text.is_none()
                && package.supports_string_rule_conversion(name)
            {
                self.step()?;
                let mut location = self.parse_location()?;
                self.step()?;
                let (start, first_end) = self
                    .tokens
                    .get(datatype_start)
                    .map(|token| (token.start, token.end))
                    .ok_or_else(|| {
                        ParseError::Storage("Missing EString datatype start token".into())
                    })?;
                location.start = start;
                self.step()?;
                location.end = self.previous_token().map_or(first_end, |token| token.end);
                let remaining = self
                    .limits
                    .steps_per_resource
                    .map(|limit| limit.saturating_sub(self.steps))
                    .unwrap_or(usize::MAX);
                let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
                let result = package.convert_string_rule(name, &text, location, &mut budget);
                self.steps = self.steps.saturating_add(budget.reads);
                if let Some(converted) = result.map_err(ParseError::Storage)? {
                    return Ok(Value::String(converted));
                }
            }
            if grammar.profile == grammar::Profile::NativeV82
                && self.datatype_text.is_none()
                && !rule.is_enum_declaration()
                && let Some(converter) = self.standard_rule_converter(name, rule, nominal)
            {
                for _ in 0..text.len().div_ceil(256).max(1) {
                    self.step()?;
                }
                if self.datatype_use == DatatypeUse::Reference
                    && converter == grammar::StandardDatatypeConverter::Integer
                {
                    return self.complete_scalar_conversion(
                        rule_conversion::integer_reference_spelling(&text),
                        datatype_start,
                        document::ConversionNode::CalledRule,
                    );
                }
                let return_type = match nominal {
                    Some(datatype) => rule_conversion::nominal_scalar_return(datatype),
                    None => rule.datatype,
                };
                let value = if matches!(converter, grammar::StandardDatatypeConverter::QuotedString)
                    && return_type == Some(grammar::Datatype::EString)
                {
                    self.complete_string_conversion(
                        &text,
                        datatype_start,
                        document::ConversionNode::CalledRule,
                    )?
                } else {
                    self.complete_scalar_conversion(
                        converter.convert(return_type, &text),
                        datatype_start,
                        document::ConversionNode::CalledRule,
                    )?
                };
                return match nominal {
                    Some(datatype) if !value.is_null() => datatype
                        .bind_value(value)
                        .and_then(|value| serde_json::to_value(value).map_err(|e| e.to_string()))
                        .map_err(ParseError::Storage),
                    _ => Ok(value),
                };
            }
            if self.datatype_text.is_some()
                && grammar.profile.has_durable_documents()
                && (matches!(
                    rule.datatype,
                    Some(grammar::Datatype::Nominal | grammar::Datatype::Builtin(_))
                ) || (grammar.profile == grammar::Profile::NativeV82
                    && (matches!(
                        rule.datatype,
                        Some(grammar::Datatype::EBoolean | grammar::Datatype::EDouble)
                    ) || (rule.datatype == Some(grammar::Datatype::Enum)
                        && !rule.is_enum_declaration()))))
            {
                // A containing datatype rule consumes this already-merged
                // lexical token text; its own committed return owns conversion.
                return Ok(Value::String(text));
            }
            if let Some(datatype) = nominal {
                if !grammar.profile.has_durable_documents() {
                    return Err(ParseError::Storage(
                        "Nominal datatype execution requires the explicit durable profile".into(),
                    ));
                }
                self.step()?;
                let converted = if grammar.profile == grammar::Profile::NativeV82
                    && datatype.codec().is_ok()
                {
                    datatype
                        .parse_with_registry(&text, self.conversions)
                        .and_then(|value| serde_json::to_value(value).map_err(|e| e.to_string()))
                } else {
                    let spelling = match self.nominal_rule_spelling(name, datatype, &text) {
                        Ok(spelling) => spelling,
                        Err(message) => {
                            let scope = destination.map(|_| (issues_before, compact_empty));
                            return self.finish_nominal_spelling_failure(
                                datatype_start,
                                message,
                                scope,
                            );
                        }
                    };
                    self.parse_registered_datatype(datatype, spelling.as_deref().unwrap_or(&text))
                };
                return match converted {
                    Ok(value) => Ok(value),
                    Err(error) if self.document.is_some() => self.document_conversion_failure(
                        datatype_start,
                        error,
                        document::ConversionNode::CalledRule,
                        Value::Null,
                    ),
                    Err(error) => {
                        self.cursor.position = datatype_start;
                        Err(self.fail(format!("Invalid {} literal: {error}", datatype.name())))
                    }
                };
            }
            if rule.datatype == Some(grammar::Datatype::EBoolean) {
                if C::HAS_BOOLEAN_RULE_CONVERSIONS {
                    // The committed datatype already consumed its exact tokens.
                    // Lookup/conversion work is debited from this SAME remaining
                    // resource allowance, including error/rollback paths.
                    self.step()?;
                    let mut location = self.parse_location()?;
                    self.step()?;
                    let (start, first_end) = self
                        .tokens
                        .get(datatype_start)
                        .map(|token| (token.start, token.end))
                        .ok_or_else(|| {
                            ParseError::Storage("Missing Boolean datatype start token".into())
                        })?;
                    location.start = start;
                    self.step()?;
                    location.end = self.previous_token().map_or(first_end, |token| token.end);
                    let remaining = self
                        .limits
                        .steps_per_resource
                        .map(|limit| limit.saturating_sub(self.steps))
                        .unwrap_or(usize::MAX);
                    let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
                    let result = package.convert_boolean_rule(name, &text, location, &mut budget);
                    self.steps = self.steps.saturating_add(budget.reads);
                    return result.map_err(ParseError::Storage);
                }
                // Default Package conversion/provider order is unchanged.
                let executable = package.execution_definition().ok_or_else(|| {
                    ParseError::Storage("Unsupported draft Boolean rule conversion".into())
                })?;
                // Charge bounded binding validation and provider lookup before execution.
                for binding in &executable.semantics.rule_conversions {
                    self.step()?;
                    for _ in binding.keywords.keys() {
                        self.step()?;
                    }
                }
                self.step()?;
                return self.complete_scalar_conversion(
                    rule_conversion::boolean_definition(executable, name, &text),
                    datatype_start,
                    document::ConversionNode::CalledRule,
                );
            }
            if let Some(grammar::Datatype::Builtin(codec)) = rule.datatype {
                if !grammar.profile.has_builtin_scalar_returns() {
                    return Err(ParseError::Storage(
                        "Builtin rule return requires NativeV81".into(),
                    ));
                }
                for _ in 0..text.len().div_ceil(256).max(1) {
                    self.step()?;
                }
                let converted = intersect_model::definitions::conversion::parse_builtin(
                    codec,
                    &text,
                    self.conversions,
                )
                .map_err(|error| format!("Invalid {codec:?} rule literal: {error}"));
                if codec == intersect_model::definitions::scalars::Builtin::EBigDecimal {
                    return self.complete_committed_scalar_conversion(
                        converted,
                        datatype_start,
                        document::ConversionNode::CalledRule,
                    );
                }
                return self.complete_scalar_conversion(
                    converted,
                    datatype_start,
                    document::ConversionNode::CalledRule,
                );
            }
            if rule.datatype == Some(grammar::Datatype::EDouble) {
                // Reuse the authoritative Ecore IEEE codec, including nonfinite bits.
                for _ in 0..text.len().div_ceil(256).max(1) {
                    self.step()?;
                }
                return self.complete_scalar_conversion(
                    intersect_model::definitions::scalars::Builtin::EDouble.parse(&text),
                    datatype_start,
                    document::ConversionNode::CalledRule,
                );
            }
            if rule.datatype == Some(grammar::Datatype::Enum) {
                let enumeration = self
                    .package
                    .schema()
                    .enumerations
                    .get(&rule.class)
                    .ok_or_else(|| ParseError::Storage("Missing enum rule type".into()))?;
                if matches!(
                    grammar.profile,
                    grammar::Profile::NativeV46
                        | grammar::Profile::NativeV47
                        | grammar::Profile::NativeV48
                        | grammar::Profile::NativeV49
                        | grammar::Profile::NativeV50
                        | grammar::Profile::NativeV51
                        | grammar::Profile::NativeV52
                        | grammar::Profile::NativeV53
                        | grammar::Profile::NativeV54
                        | grammar::Profile::NativeV55
                        | grammar::Profile::NativeV56
                        | grammar::Profile::NativeV57
                        | grammar::Profile::NativeV58
                        | grammar::Profile::NativeV59
                        | grammar::Profile::NativeV60
                        | grammar::Profile::NativeV61
                        | grammar::Profile::NativeV62
                        | grammar::Profile::NativeV63
                        | grammar::Profile::NativeV64
                        | grammar::Profile::NativeV65
                        | grammar::Profile::NativeV66
                        | grammar::Profile::NativeV67
                        | grammar::Profile::NativeV68
                        | grammar::Profile::NativeV69
                        | grammar::Profile::NativeV70
                        | grammar::Profile::NativeV71
                        | grammar::Profile::NativeV72
                        | grammar::Profile::NativeV73
                        | grammar::Profile::NativeV74
                        | grammar::Profile::NativeV75
                        | grammar::Profile::NativeV76
                        | grammar::Profile::NativeV77
                        | grammar::Profile::NativeV78
                        | grammar::Profile::NativeV79
                        | grammar::Profile::NativeV80
                        | grammar::Profile::NativeV81
                        | grammar::Profile::NativeV82
                ) {
                    if self.uses_native_v82()
                        && self.datatype_text.is_none()
                        && !rule.is_enum_declaration()
                        && enumeration.serializable()
                        && package.supports_enum_literal(name)
                    {
                        self.step()?;
                        let remaining = self
                            .limits
                            .steps_per_resource
                            .map(|limit| limit.saturating_sub(self.steps))
                            .unwrap_or(usize::MAX);
                        let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
                        let selected = package.enum_literal(name, &text, &mut budget);
                        self.steps = self.steps.saturating_add(budget.reads);
                        if let Some(selected) = selected.transpose() {
                            let converted = selected.and_then(|name| {
                                let literal = enumeration.by_name(&name).ok_or_else(|| {
                                    format!("Unknown literal {name:?} in {}", enumeration.name())
                                })?;
                                let value = intersect_model::definitions::enums::EnumValue::Enum {
                                    enumeration: enumeration.declaration().clone(),
                                    literal: literal.declaration.clone(),
                                };
                                serde_json::to_value(value).map_err(|error| error.to_string())
                            });
                            return self.complete_scalar_conversion(
                                converted,
                                datatype_start,
                                document::ConversionNode::CalledRule,
                            );
                        }
                    }
                    // Ordinary datatype parser rules use the imported enum's
                    // lexical codec. Enum declarations retain keyword bindings.
                    return match enumeration.parse(&text) {
                        Ok(value) => serde_json::to_value(value)
                            .map_err(|error| ParseError::Storage(error.to_string())),
                        Err(_) if self.uses_native_v82() && enumeration.serializable() => self
                            .complete_scalar_conversion(
                                Err(rule_conversion::invalid_enumerator(
                                    enumeration.name(),
                                    &text,
                                )),
                                datatype_start,
                                document::ConversionNode::CalledRule,
                            ),
                        Err(message) => self.complete_scalar_conversion(
                            Err(message),
                            datatype_start,
                            document::ConversionNode::CalledRule,
                        ),
                    };
                }
                return Err(ParseError::Storage("Missing enum keyword binding".into()));
            }
            return Ok(Value::String(text));
        }
        if rule.is_dispatch(grammar) {
            // No caller object exists for pure delegation. The selected rule
            // owns construction, initialization, source ordinals and spans.
            let value = if matches!(
                grammar.profile,
                grammar::Profile::NativeV25
                    | grammar::Profile::NativeV26
                    | grammar::Profile::NativeV27
                    | grammar::Profile::NativeV28
                    | grammar::Profile::NativeV29
                    | grammar::Profile::NativeV30
                    | grammar::Profile::NativeV31
                    | grammar::Profile::NativeV32
                    | grammar::Profile::NativeV33
                    | grammar::Profile::NativeV34
                    | grammar::Profile::NativeV35
                    | grammar::Profile::NativeV36
                    | grammar::Profile::NativeV37
                    | grammar::Profile::NativeV38
                    | grammar::Profile::NativeV39
                    | grammar::Profile::NativeV40
                    | grammar::Profile::NativeV41
                    | grammar::Profile::NativeV42
                    | grammar::Profile::NativeV43
                    | grammar::Profile::NativeV44
                    | grammar::Profile::NativeV45
                    | grammar::Profile::NativeV46
                    | grammar::Profile::NativeV47
                    | grammar::Profile::NativeV48
                    | grammar::Profile::NativeV49
                    | grammar::Profile::NativeV50
                    | grammar::Profile::NativeV51
                    | grammar::Profile::NativeV52
                    | grammar::Profile::NativeV53
                    | grammar::Profile::NativeV54
                    | grammar::Profile::NativeV55
                    | grammar::Profile::NativeV56
                    | grammar::Profile::NativeV57
                    | grammar::Profile::NativeV58
                    | grammar::Profile::NativeV59
                    | grammar::Profile::NativeV60
                    | grammar::Profile::NativeV61
                    | grammar::Profile::NativeV62
                    | grammar::Profile::NativeV63
                    | grammar::Profile::NativeV64
                    | grammar::Profile::NativeV65
                    | grammar::Profile::NativeV66
                    | grammar::Profile::NativeV67
                    | grammar::Profile::NativeV68
                    | grammar::Profile::NativeV69
                    | grammar::Profile::NativeV70
                    | grammar::Profile::NativeV71
                    | grammar::Profile::NativeV72
                    | grammar::Profile::NativeV73
                    | grammar::Profile::NativeV74
                    | grammar::Profile::NativeV75
                    | grammar::Profile::NativeV76
                    | grammar::Profile::NativeV77
                    | grammar::Profile::NativeV78
                    | grammar::Profile::NativeV79
                    | grammar::Profile::NativeV80
                    | grammar::Profile::NativeV81
                    | grammar::Profile::NativeV82
            ) {
                let mut current = None;
                let result = self.expr(&rule.body, &mut current);
                self.finish_forwarding_rule(current, result, grammar.profile)?
            } else {
                self.dispatch(&rule.body)?
            };
            self.depth -= 1;
            return Ok(value);
        }
        let mut phase = self.begin_current_rule_phase(rule, grammar, undo_start)?;
        let parsed = self.expr(&rule.body, &mut phase.current);
        self.finish_current_rule_phase(phase, parsed)
    }

    fn standard_rule_converter(
        &self,
        name: &str,
        rule: &grammar::Rule,
        nominal: Option<&intersect_model::definitions::datatypes::Datatype>,
    ) -> Option<grammar::StandardDatatypeConverter> {
        let converter = rule
            .specialized_converter
            .or_else(|| grammar::StandardDatatypeConverter::for_rule_name(name))?;
        // Opaque returns use their exact provider's spelling policy. A provider
        // missing at execution must be reported by that datatype path.
        if self.uses_native_v82() && nominal.is_some_and(|datatype| datatype.codec().is_err()) {
            return None;
        }
        Some(converter)
    }

    fn nominal_rule_spelling(
        &mut self,
        name: &str,
        datatype: &intersect_model::definitions::datatypes::Datatype,
        spelling: &str,
    ) -> Result<Option<String>, String> {
        let Some(grammar) = self
            .package
            .grammar()
            .filter(|grammar| grammar.profile == grammar::Profile::NativeV82)
        else {
            return Ok(None);
        };
        let remaining = self
            .limits
            .steps_per_resource
            .map_or(usize::MAX, |limit| limit.saturating_sub(self.steps));
        let mut budget = intersect_model::core::query::QueryBudget::new(remaining);
        let result =
            self.package
                .nominal_rule_spelling(grammar, name, datatype, spelling, &mut budget);
        self.steps = self.steps.saturating_add(budget.reads);
        result
    }

    fn nominal_parser_datatype(
        &self,
        rule: &grammar::Rule,
        destination: Option<&'a ModelDatatype>,
    ) -> Result<&'a ModelDatatype, ParseError> {
        let declaration = rule
            .nominal_return
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing exact nominal rule return".into()))?;
        let (datatype, message) = if rule.uses_destination_datatype() {
            (
                destination.filter(|datatype| datatype.application().is_some()),
                "Nominal parser rule requires an exact destination datatype application",
            )
        } else {
            (
                self.package.schema().datatypes.get(&rule.class),
                "Nominal rule return differs from the current schema datatype",
            )
        };
        datatype
            .filter(|datatype| datatype.declaration() == declaration)
            .ok_or_else(|| ParseError::Storage(message.into()))
    }

    fn complete_empty_datatype(
        &mut self,
        name: &str,
        rule: &grammar::Rule,
        range: intersect_model::core::text_document::TextRange,
        matched: bool,
        destination: Option<&'a ModelDatatype>,
        compact_empty: Option<CompactEmptyDatatype>,
    ) -> Result<Value, ParseError> {
        let conversion_error = if let Some(datatype) = builtin_datatype_return(rule) {
            (!datatype.nullable()).then(|| format!("Couldn't convert 'null' to {datatype:?}."))
        } else if rule.datatype == Some(grammar::Datatype::Nominal) {
            let datatype = self.nominal_parser_datatype(rule, destination)?;
            if matched && let Some(converted) = self.nominal_empty_conversion(name, datatype) {
                let converted = match (compact_empty, converted) {
                    (Some(compact), Err(message)) => {
                        self.record_compact_empty_conversion(compact, message)?;
                        return Ok(Value::Null);
                    }
                    (_, converted) => converted,
                };
                return self.complete_empty_datatype_conversion(range, converted);
            }
            if let Some(converter) = self.standard_rule_converter(name, rule, Some(datatype)) {
                converter
                    .convert_empty(rule_conversion::nominal_scalar_return(datatype))
                    .err()
            } else {
                match datatype.codec() {
                    Ok(_) if !datatype.serializable() => {
                        Some(format!("Datatype {} is not serializable", datatype.name()))
                    }
                    Ok(codec) => (!codec.nullable())
                        .then(|| format!("Couldn't convert 'null' to {}.", datatype.name())),
                    Err(_)
                        if self.conversions.is_some_and(|registry| {
                            registry.require_datatype(datatype).is_ok()
                        }) =>
                    {
                        None
                    }
                    Err(_) => (!datatype.serializable())
                        .then(|| "Explicit conversion registry required for datatype rule".into()),
                }
            }
        } else if rule.datatype == Some(grammar::Datatype::Enum) && !rule.is_enum_declaration() {
            let enumeration = self
                .package
                .schema()
                .enumerations
                .get(&rule.class)
                .ok_or_else(|| ParseError::Storage("Missing enum rule type".into()))?;
            Some(rule_conversion::invalid_enumerator(
                enumeration.name(),
                "null",
            ))
        } else {
            return Ok(Value::Null);
        };
        self.complete_empty_datatype_conversion(
            range,
            conversion_error.map_or(Ok(Value::Null), Err),
        )
    }

    fn nominal_empty_conversion(
        &mut self,
        name: &str,
        datatype: &ModelDatatype,
    ) -> Option<Result<Value, String>> {
        if datatype.codec().is_ok() {
            return None;
        }
        match self.nominal_rule_spelling(name, datatype, "") {
            Ok(None) => None,
            Ok(Some(spelling)) => Some(self.parse_registered_datatype(datatype, &spelling)),
            Err(message) => Some(Err(message)),
        }
    }

    fn record_compact_empty_conversion(
        &mut self,
        checkpoint: CompactEmptyDatatype,
        message: String,
    ) -> Result<(), ParseError> {
        let reuse = &mut self.nested_decisions.reuse;
        let repairs = reuse
            .compact_repairs
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing compact datatype diagnostics".into()))?;
        // A skipped token already owns the syntax issue. An insertion still
        // pending on the empty call is replaced by the conversion error.
        let syntax = if repairs.len() > checkpoint.repairs_before
            && repairs
                .last()
                .is_some_and(|repair| repair.conversion_start.is_none())
        {
            repairs
                .pop()
                .filter(|repair| repair.discarded_end.is_some())
        } else {
            None
        };
        let (start, end) =
            syntax
                .as_ref()
                .map_or((checkpoint.offset, checkpoint.offset), |repair| {
                    (
                        repair.diagnostic.start,
                        repair.discarded_end.unwrap_or(repair.diagnostic.end),
                    )
                });
        repairs.push(CompactRepair {
            token: self.cursor.position,
            diagnostic: Diagnostic::new(self.uri, start, end, message),
            conversion_start: Some(checkpoint.offset),
            discarded_end: None,
        });
        repairs.extend(syntax);
        reuse.compact_token_failure = None;
        reuse.compact_eof_failure = None;
        self.diagnostic_position = None;
        self.farthest = self.cursor.position;
        self.expected.clear();
        Ok(())
    }

    fn parse_registered_datatype(
        &self,
        datatype: &intersect_model::definitions::datatypes::Datatype,
        spelling: &str,
    ) -> Result<Value, String> {
        self.conversions
            .ok_or("Explicit conversion registry required for datatype rule")?
            .parse_datatype(datatype, spelling)
    }

    fn complete_empty_datatype_conversion(
        &mut self,
        range: intersect_model::core::text_document::TextRange,
        result: Result<Value, String>,
    ) -> Result<Value, ParseError> {
        let message = match result {
            Ok(value) => {
                let end = self.previous_token().map_or(0, |token| token.end);
                self.datatype_span = Some(DatatypeCapture::Span(end, end));
                return Ok(value);
            }
            Err(message) => message,
        };
        let Some(document) = self.document.as_mut() else {
            return Err(self.fail(message));
        };
        document
            .conversion_issue(message, range, document::ConversionNode::CalledRule)
            .map_err(ParseError::Storage)?;
        Ok(Value::Null)
    }

    fn empty_datatype_range(
        &self,
        offset: usize,
        recovered_start: Option<usize>,
    ) -> intersect_model::core::text_document::TextRange {
        use intersect_model::core::text_document::TextRange;
        if let Some(start) = recovered_start
            && let Some(doc) = &self.document
            && doc.emitted > start
            && let Some(first) = doc.token_range(start)
            && let Some(last) = doc.token_range(doc.emitted - 1)
        {
            return TextRange {
                start: first.start,
                end: last.end,
            };
        }
        TextRange {
            start: offset,
            end: offset,
        }
    }
    fn begin_current_rule_phase(
        &mut self,
        rule: &'a grammar::Rule,
        grammar: &'a grammar::Grammar,
        undo_start: usize,
    ) -> Result<CurrentRulePhase<'a>, ParseError> {
        let entry_token = self.cursor.position;
        let start = self.tokens.get(entry_token).map_or(0, |t| t.start);
        let current = if grammar.profile.has_constant_guards() || rule.uses_current_flow(grammar) {
            None
        } else {
            Some(Current::local(
                self.create_current(rule.construction_class(), start)?,
            ))
        };
        // Nested rules temporarily replace this context; fragments retain their
        // caller's context. Restore it on both success and failure.
        let construction_entry = if self.has_owned_rule_spans() {
            entry_token
        } else {
            start
        };
        let previous_construction = self
            .construction
            .replace((rule.construction_class(), construction_entry));
        Ok(CurrentRulePhase {
            current,
            previous_construction,
            entry_token,
            start,
            undo_start,
            profile: grammar.profile,
        })
    }
    fn finish_current_rule_phase(
        &mut self,
        phase: CurrentRulePhase<'a>,
        parsed: Result<Value, ParseError>,
    ) -> Result<Value, ParseError> {
        self.construction = phase.previous_construction;
        self.finish_current_rule(
            phase.current,
            parsed,
            phase.entry_token,
            phase.start,
            phase.undo_start,
            phase.profile,
        )
    }
    fn finish_current_rule(
        &mut self,
        current: Option<Current>,
        parsed: Result<Value, ParseError>,
        entry_token: usize,
        start: usize,
        undo_start: usize,
        profile: grammar::Profile,
    ) -> Result<Value, ParseError> {
        self.finish_rule_syntax(parsed)?;
        if current.is_none() && profile.has_constant_guards() {
            self.depth -= 1;
            self.undo.truncate(undo_start);
            return Ok(Value::Null);
        }
        let current = current
            .ok_or_else(|| ParseError::Storage("Object rule produced no current object".into()))?;
        let index = current.index;
        let id = self.identity(index);
        // A speculative rule at the end of a repetition must be allowed to fail
        // syntactically without rejecting a model exactly at the element limit.
        if let Some(limit) = self.limits.elements_per_resource
            && self.elements.count() > limit
        {
            return Err(ParseError::Budget(format!(
                "Model element budget exceeded ({limit} per resource)"
            )));
        }
        if !self.retained_tokens || !current.delegated {
            let (start, end) = if self.has_owned_rule_spans() {
                self.owned_rule_interval(Some(entry_token))?
            } else {
                (start, self.previous_token().map_or(start, |t| t.end))
            };
            self.store
                .set_span(&id, start, end)
                .map_err(ParseError::Storage)?;
        }
        self.depth -= 1;
        // A rule owns its newly created objects. Store savepoints restore their
        // model state; reference undo is needed only while the rule is speculative.
        self.undo.truncate(undo_start);
        self.scalar_pending.retain(|(owner, _), _| *owner != index);
        Ok(Value::String(id.to_string()))
    }
    fn finish_forwarding_rule(
        &mut self,
        current: Option<Current>,
        result: Result<Value, ParseError>,
        profile: grammar::Profile,
    ) -> Result<Value, ParseError> {
        self.finish_rule_syntax(result)?;
        match current {
            Some(current) => Ok(Value::String(self.identity(current.index).to_string())),
            None if profile.has_constant_guards() => Ok(Value::Null),
            None => Err(ParseError::Storage(
                "Forwarding rule produced no object".into(),
            )),
        }
    }
    fn dispatch(&mut self, expr: &'a Expr) -> Result<Value, ParseError> {
        self.step()?;
        match &expr.kind {
            Kind::SyntacticPredicate(value) => self.dispatch(value),
            Kind::Call(name) => {
                if C::LIVE_CALLERS {
                    self.with_live_call(expr, |machine| machine.rule(name))
                } else {
                    self.rule(name)
                }
            }
            Kind::Sequence(items) if items.len() == 1 => self.dispatch(&items[0]),
            Kind::Alternative(items) => {
                if items.is_empty() {
                    return Err(self.fail("Boolean guard is false"));
                }
                if expr.prediction_path.is_some() {
                    let selected = self
                        .predict(expr, "choice", false)?
                        .ok_or_else(|| ParseError::Syntax(self.expected.clone()))?;
                    let item = items.get(selected).ok_or_else(|| {
                        ParseError::Storage("Invalid predicted dispatch alternative".into())
                    })?;
                    return self.dispatch(item);
                }
                for item in items {
                    let checkpoint = self.checkpoint()?;
                    match self.dispatch(item) {
                        Ok(value) => {
                            self.commit_checkpoint(checkpoint)?;
                            return Ok(value);
                        }
                        Err(error) if !matches!(error, ParseError::Syntax(_)) => {
                            self.rollback(checkpoint)?;
                            return Err(error);
                        }
                        Err(_) => self.rollback(checkpoint)?,
                    }
                }
                Err(ParseError::Syntax(self.expected.clone()))
            }
            _ => Err(ParseError::Syntax("Invalid parser dispatch".into())),
        }
    }
    fn predict(
        &mut self,
        expr: &Expr,
        suffix: &str,
        required_first: bool,
    ) -> Result<Option<usize>, ParseError> {
        let before = self.steps;
        self.audit_machine_work(
            "predict_begin",
            expr.prediction_path.as_deref(),
            before,
            &Ok::<(), ParseError>(()),
        );
        let result = self.predict_body(expr, suffix, required_first);
        self.audit_machine_work("predict", expr.prediction_path.as_deref(), before, &result);
        result
    }
    fn predict_body(
        &mut self,
        expr: &Expr,
        suffix: &str,
        required_first: bool,
    ) -> Result<Option<usize>, ParseError> {
        self.skip_hidden()?;
        let path = expr
            .prediction_path
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing parser decision path".into()))?;
        let grammar = self
            .package
            .grammar()
            .ok_or_else(|| ParseError::Storage("Missing prediction grammar".into()))?;
        let options = self.package.generator_options(grammar);
        let program = grammar
            .parser_prediction
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing parser prediction program".into()))?;
        if suffix == "repeat"
            && expr.cardinality == '?'
            && let Some(opening) = program.committed_nullable_member_option(path)
        {
            // After membership commits, a single-token option belongs to
            // this member even when the group's caller can read that token.
            self.step()?;
            return Ok((self.prediction_symbol_at(self.cursor.position)? == *opening).then_some(0));
        }
        let lexical = grammar
            .lexical_prediction
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing lexical prediction program".into()))?;
        let mut remaining = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps));
        let before = remaining;
        let mut cursor = self.cursor;
        let prediction_start = cursor.position;
        let tokens = &self.tokens;
        let policy = self.hidden_policy;
        let retained = self.retained_tokens;
        let document = self.document.is_some();
        let direct_callers = self.nested_decisions.reuse.follow_calls.as_deref();
        let decision = format!("{path}/{suffix}");
        let unordered_diagnostics = matches!(suffix, "choice" | "member-prefix")
            && path.strip_prefix("rule/").is_some_and(|name| {
                program.unordered_checks_entry_lookahead(name)
                    || program.unordered_checks_exit(name)
                    || grammar::is_required_unordered_state(name, expr)
            });
        let called_keyword_repeat = if suffix == "repeat" && (document || direct_callers.is_some())
        {
            program.called_keyword_repeat_plan(&decision)
        } else {
            None
        };
        // With no budget, document, audit or recorded nested decision, the
        // outcome depends only on the classifications the prediction reads.
        let memoizable = !C::LIVE_CALLERS
            && !C::AUDIT_PREDICTION
            && !C::AUDIT_RUNTIME_WORK
            && !document
            && !unordered_diagnostics
            && called_keyword_repeat.is_none()
            && remaining.is_none()
            && matches!(
                grammar.profile,
                grammar::Profile::NativeV74
                    | grammar::Profile::NativeV75
                    | grammar::Profile::NativeV76
                    | grammar::Profile::NativeV77
                    | grammar::Profile::NativeV78
                    | grammar::Profile::NativeV79
                    | grammar::Profile::NativeV80
                    | grammar::Profile::NativeV81
                    | grammar::Profile::NativeV82
            )
            && self.nested_decisions.outcomes.selections.is_empty()
            && self.nested_decisions.outcomes.viability.is_empty();
        let recover_repeat = suffix == "repeat"
            && expr.cardinality == '+'
            && grammar.profile == grammar::Profile::NativeV82;
        let memo_key = (std::ptr::from_ref(expr) as usize, policy.as_ptr() as usize);
        if memoizable
            && let Some((selected, furthest)) =
                self.nested_decisions
                    .reuse
                    .memo
                    .get(memo_key, suffix, tokens, prediction_start)
            && (selected.is_some() || !recover_repeat)
        {
            if selected.is_none() && suffix == "choice" {
                let farthest = furthest.saturating_sub(1).min(tokens.len());
                if farthest >= self.farthest {
                    self.farthest = farthest;
                    self.expected =
                        self.compact_choice_failure(expr, prediction_start, farthest, None);
                }
            }
            return Ok(selected);
        }
        let mut input = PredictionTokens {
            cursor,
            tokens,
            policy,
            predicate_policies: Vec::new(),
            lexical,
            retained,
            document,
            furthest: cursor.position,
            lookahead_mismatch: None,
            nested: &mut self.nested_decisions.outcomes,
            deferral: 0,
            deferred: Vec::new(),
            read: cursor.position,
            stateful: false,
        };
        let mut result = if C::LIVE_CALLERS {
            if C::AUDIT_RUNTIME_WORK {
                let mut observed = RuntimeAuditedInput {
                    input: &mut input,
                    phase: |phase, work| {
                        self.package
                            .audit_runtime_work(draft::RuntimePredictionWorkAudit {
                                uri: self.uri,
                                decision: &decision,
                                detail: draft::RuntimePredictionWorkDetail::Phase(phase, work),
                            })
                    },
                    geometry: |event| {
                        self.package
                            .audit_runtime_work(draft::RuntimePredictionWorkAudit {
                                uri: self.uri,
                                decision: &decision,
                                detail: draft::RuntimePredictionWorkDetail::Geometry(event),
                            })
                    },
                };
                self.package.live_prediction(
                    draft::prediction_sources::Request {
                        grammar,
                        expression: expr,
                        suffix,
                        decision: &decision,
                        uri: self.uri,
                        hidden: policy,
                    },
                    &mut observed,
                    &mut remaining,
                )
            } else {
                self.package.live_prediction(
                    draft::prediction_sources::Request {
                        grammar,
                        expression: expr,
                        suffix,
                        decision: &decision,
                        uri: self.uri,
                        hidden: policy,
                    },
                    &mut input,
                    &mut remaining,
                )
            }
        } else if C::SOURCE_PREDICTION && grammar.profile == grammar::Profile::NativeV67 {
            if C::AUDIT_RUNTIME_WORK {
                let mut observed = RuntimeAuditedInput {
                    input: &mut input,
                    phase: |phase, work| {
                        self.package
                            .audit_runtime_work(draft::RuntimePredictionWorkAudit {
                                uri: self.uri,
                                decision: &decision,
                                detail: draft::RuntimePredictionWorkDetail::Phase(phase, work),
                            })
                    },
                    geometry: |event| {
                        self.package
                            .audit_runtime_work(draft::RuntimePredictionWorkAudit {
                                uri: self.uri,
                                decision: &decision,
                                detail: draft::RuntimePredictionWorkDetail::Geometry(event),
                            })
                    },
                };
                self.package.source_prediction(
                    draft::prediction_sources::Request {
                        grammar,
                        expression: expr,
                        suffix,
                        decision: &decision,
                        uri: self.uri,
                        hidden: policy,
                    },
                    &mut observed,
                    &mut remaining,
                )
            } else {
                self.package.source_prediction(
                    draft::prediction_sources::Request {
                        grammar,
                        expression: expr,
                        suffix,
                        decision: &decision,
                        uri: self.uri,
                        hidden: policy,
                    },
                    &mut input,
                    &mut remaining,
                )
            }
        } else if program.has_limited_lookahead(&decision) {
            program.predict_with_replay_input_and_completion_verification(
                &decision,
                &mut input,
                &mut remaining,
                grammar::CompletionVerification::GuardedKeywordAlternatives,
            )
        } else if matches!(
            grammar.profile,
            grammar::Profile::NativeV77
                | grammar::Profile::NativeV78
                | grammar::Profile::NativeV79
                | grammar::Profile::NativeV80
                | grammar::Profile::NativeV81
                | grammar::Profile::NativeV82
        ) {
            (|| -> Result<Option<usize>, String> {
                match grammar.qualified_nullable_decision_with_work(&decision, &mut remaining)? {
                    Some(grammar::QualifiedNullableDecision::FullRepeat(proof)) => {
                        if !std::ptr::eq(proof.expression(), expr) {
                            return Err(
                                "Nullable repeat path differs from the actual parser expression"
                                    .into(),
                            );
                        }
                        program.predict_productive_nullable_full_repeat_with_replay_input(
                            &decision,
                            proof.callee(),
                            proof.keyword(),
                            &mut input,
                            &mut remaining,
                            grammar::CompletionVerification::GuardOverapproximation,
                        )
                    }
                    Some(grammar::QualifiedNullableDecision::KeywordOptional(proof))
                        if grammar.profile != grammar::Profile::NativeV82
                            || program.requires_rule_local_keyword_optional(&decision) =>
                    {
                        if !std::ptr::eq(proof.expression(), expr) {
                            return Err(
                                "Bounded keyword path differs from the actual parser expression"
                                    .into(),
                            );
                        }
                        program.predict_rule_bounded_keyword_optional_with_replay_input(
                            &decision,
                            proof.owner(),
                            proof.keyword(),
                            &mut input,
                            &mut remaining,
                            grammar::CompletionVerification::GuardOverapproximation,
                        )
                    }
                    Some(grammar::QualifiedNullableDecision::KeywordOptional(_)) | None => {
                        if grammar.profile == grammar::Profile::NativeV82 {
                            if let Some(plan) = called_keyword_repeat {
                                let callers = self
                                    .document
                                    .iter()
                                    .flat_map(|document| document.calls.iter().map(String::as_str))
                                    .chain(direct_callers.into_iter().flatten().copied());
                                if let Some(take) = program.predict_called_keyword_repeat(
                                    path,
                                    plan,
                                    callers,
                                    &mut input,
                                    &mut remaining,
                                )? {
                                    return Ok(take.then_some(0));
                                }
                            }
                            if suffix == "repeat"
                                && let Some(result) = program.predict_quantified_leading_keyword(
                                    &decision,
                                    grammar,
                                    &mut input,
                                    &mut remaining,
                                )
                            {
                                return result;
                            }
                            if let Some(result) = program.predict_ordered_suffix_predicates(
                                &decision,
                                grammar,
                                &mut input,
                                &mut remaining,
                            ) {
                                return result;
                            }
                        }
                        program.predict_with_completion_scopes(
                            &decision,
                            &mut input,
                            &mut remaining,
                            if grammar.profile == grammar::Profile::NativeV82 {
                                grammar::CompletionVerification::GuardedKeywordAlternatives
                            } else {
                                grammar::CompletionVerification::GuardOverapproximation
                            },
                            (grammar.profile == grammar::Profile::NativeV82 && before.is_some())
                                .then_some(&self.nested_decisions.reuse.completion_scopes),
                        )
                    }
                }
            })()
        } else if matches!(
            grammar.profile,
            grammar::Profile::NativeV74
                | grammar::Profile::NativeV75
                | grammar::Profile::NativeV76
                | grammar::Profile::NativeV77
                | grammar::Profile::NativeV78
                | grammar::Profile::NativeV79
                | grammar::Profile::NativeV80
                | grammar::Profile::NativeV81
                | grammar::Profile::NativeV82
        ) {
            program.predict_with_replay_input_and_completion_verification(
                &decision,
                &mut input,
                &mut remaining,
                crate::grammar::CompletionVerification::GuardOverapproximation,
            )
        } else if grammar.profile.has_full_syntactic_predicates() {
            program.predict_with_replay_input(&decision, &mut input, &mut remaining)
        } else {
            program.predict_with_input_work(&decision, |work| input.read_next(work), &mut remaining)
        };
        let last_token = input.cursor.position.saturating_sub(1).min(tokens.len());
        let full_repeat_rejection = if grammar.profile == grammar::Profile::NativeV82
            && suffix == "repeat"
            && expr.cardinality == '*'
            && matches!(expr.kind, Kind::SyntacticPredicate(_))
            && result.is_ok()
        {
            let previous = std::mem::replace(&mut input.cursor.position, prediction_start);
            let selected_take = !C::LIVE_CALLERS && matches!(result, Ok(Some(0)));
            let rejected = program.full_repeat_rejection(
                path,
                grammar,
                policy,
                options,
                selected_take,
                &mut input,
                &mut remaining,
            );
            input.cursor.position = previous;
            match rejected {
                Ok(position) => position,
                Err(error) => {
                    result = Err(error);
                    None
                }
            }
        } else {
            None
        };
        let uniform_policy = || {
            grammar
                .rules
                .values()
                .all(|rule| rule.hidden.as_deref().is_none_or(|hidden| hidden == policy))
        };
        let guarded_operand = (result.as_ref().is_ok_and(Option::is_none)
            && recover_repeat
            && last_token > prediction_start)
            .then(|| program.guarded_repeat_operand(path, options))
            .flatten()
            .filter(|(_, table)| {
                // A later inline iteration can legally exit at a shared
                // token. The first required iteration cannot. Completion
                // without a scoped plan also needs one hidden-token policy.
                *table
                    || (required_first
                        && !program.has_limited_lookahead(&decision)
                        && uniform_policy())
            });
        if let Some((operand, table)) = guarded_operand {
            // A later malformed iteration can invalidate the continuation
            // while the current iteration still reaches its own boundary.
            let rejected_cursor = std::mem::replace(&mut input.cursor.position, prediction_start);
            let mut completed =
                program.complete_guarded_repeat_operand(operand, &mut input, &mut remaining);
            if matches!(completed, Ok(false))
                && table
                && required_first
                && !program.has_limited_lookahead(&decision)
                && uniform_policy()
            {
                input.cursor.position = prediction_start;
                completed =
                    program.guarded_repeat_has_extended_prefix(operand, &mut input, &mut remaining);
            }
            input.cursor.position = rejected_cursor;
            match completed {
                Ok(true) => result = Ok(Some(0)),
                Ok(false) => {}
                Err(error) if error.contains("budget") || error.contains("depth") => {
                    result = Err(error);
                }
                // An operand without a completion proof keeps the original rejection.
                Err(_) => {}
            }
        }
        cursor.position = input.furthest;
        let lookahead_mismatch = input.lookahead_mismatch;
        let nullable_call_choice = (result.as_ref().is_ok_and(Option::is_none)
            && suffix == "choice"
            && expr.cardinality == '1'
            && grammar.profile == grammar::Profile::NativeV82)
            .then(|| program.nullable_call_choice_uses_table(path, options))
            .flatten();
        let fixed_backtracking_rejection = if result.as_ref().is_ok_and(Option::is_none)
            && suffix == "choice"
            && expr.cardinality == '1'
            && grammar.profile == grammar::Profile::NativeV82
            && program.fixed_backtracking_choice_uses_table(path, options) == Some(true)
        {
            // A cutoff probe records its own rejection token. Before the cutoff,
            // the ordinary prediction cursor still points just past the failure.
            Some(lookahead_mismatch.unwrap_or(last_token))
        } else {
            None
        };
        let rejected_repetition = suffix == "repeat" && lookahead_mismatch.is_some();
        let memoize = (memoizable
            && !input.stateful
            && !rejected_repetition
            && fixed_backtracking_rejection.is_none()
            && guarded_operand.is_none()
            && full_repeat_rejection.is_none()
            && nullable_call_choice.is_none())
        .then_some(input.read);
        if let (Some(read), Ok(selected)) = (memoize, &result) {
            self.nested_decisions.reuse.memo.insert(
                memo_key,
                suffix,
                tokens,
                prediction_start..read,
                *selected,
                cursor.position,
            );
        }
        if let (Some(before), Some(after)) = (before, remaining) {
            self.steps = self.steps.saturating_add(before - after);
        }
        if C::AUDIT_PREDICTION {
            self.package.audit_prediction(draft::PredictionAudit {
                uri: self.uri,
                decision: &decision,
                cursor_start: prediction_start,
                input_furthest: cursor.position,
                remaining_before: before,
                remaining_after: remaining,
                result: result.as_ref().copied().map_err(String::as_str),
            });
        }
        if result.is_ok()
            && let Some(document) = self.document.as_mut()
        {
            document
                .prediction(
                    &format!("{path}/{suffix}"),
                    prediction_start,
                    cursor.position,
                    policy,
                )
                .map_err(ParseError::Storage)?;
        }
        let result = match result {
            Ok(selected) => selected,
            Err(error) if error.contains("budget") || error.contains("depth") => {
                return Err(ParseError::Budget(error));
            }
            Err(error)
                if error.starts_with("Ambiguous")
                    || error.starts_with("Recursive prediction requires visible predicate") =>
            {
                // Locate the rejection at the decision's first token.
                self.diagnostic_position = Some(prediction_start);
                return Err(ParseError::Ambiguous(format!("{error} at {decision}")));
            }
            Err(error) => return Err(ParseError::Storage(error)),
        };
        if let Some(rejected) = full_repeat_rejection.or_else(|| match nullable_call_choice {
            Some(grammar::NullableCallChoice::Optional(true)) => {
                Some(lookahead_mismatch.unwrap_or(last_token))
            }
            Some(grammar::NullableCallChoice::Optional(false)) => Some(prediction_start),
            _ => None,
        }) {
            return Err(self.choice_lookahead_failure(prediction_start, rejected)?);
        }
        if result.is_none()
            && suffix == "choice"
            && let Some(name) = path.strip_prefix("rule/")
            && program.unordered_allows_mixed_nullable_inline_exit(name)
            && let Kind::Alternative(items) = &expr.kind
            && let Some(last) = items.last()
            && matches!(&last.kind, Kind::Sequence(items) if items.is_empty())
        {
            // Once membership is satisfied, an inline loop can exit even
            // when the caller still has a token to recover.
            return Ok(Some(items.len() - 1));
        }
        if result.is_none() && guarded_operand.is_some_and(|(_, table)| table) {
            // Name the failed lookahead. The committed cursor still marks
            // the start of the iteration for diagnostics and recovery.
            let message = if let Some(document) = self.document.as_mut() {
                document
                    .token_message(last_token, "no viable alternative at input '", "'")
                    .map_err(ParseError::Storage)?
            } else {
                self.compact_token_message(last_token, "no viable alternative at input '", "'")
                    .ok_or_else(|| ParseError::Storage("Invalid repeat lookahead token".into()))?
            };
            let error = self.fail(message.clone());
            if !document
                && last_token == self.tokens.len()
                && let Some(&call) = self
                    .nested_decisions
                    .reuse
                    .compact_diagnostic_calls
                    .as_ref()
                    .and_then(|calls| calls.last())
            {
                self.nested_decisions.reuse.compact_eof_failure = Some(CompactEofFailure {
                    primary: message,
                    position: prediction_start,
                    call: Some(call),
                    followup: None,
                });
            }
            return Err(error);
        }
        if result.is_none()
            && suffix == "repeat"
            && let Some(position) = lookahead_mismatch
        {
            let message = if let Some(document) = self.document.as_mut() {
                document
                    .token_message(position, "no viable alternative at input '", "'")
                    .map_err(ParseError::Storage)?
            } else {
                "No viable predicted alternative".into()
            };
            return Err(self.fail(message));
        }
        let token_count = tokens.len();
        if (document || grammar.profile == grammar::Profile::NativeV82)
            && result.is_none()
            && matches!(suffix, "choice" | "member-prefix")
            && let Some(name) = path.strip_prefix("rule/")
            && grammar::is_required_unordered_state(name, expr)
        {
            if let Some(error) =
                self.mixed_nullable_membership_failure(name, None, lookahead_mismatch)?
            {
                return Err(error);
            }
            let leaves_loop = if program.unordered_has_inline_membership_check(name) {
                true
            } else if let Some(state) = program.unordered_membership_exit_prefix(name) {
                self.unordered_exit_prefix_mismatch(program, state)?
                    .is_none()
            } else {
                false
            };
            if leaves_loop {
                return Err(self.fail("Required unordered group member is missing"));
            }
        }
        if (document || grammar.profile == grammar::Profile::NativeV82)
            && result.is_none()
            && matches!(suffix, "choice" | "member-prefix")
            && let Some(name) = path.strip_prefix("rule/")
            && grammar::is_required_unordered_state(name, expr)
            && let Some(state) = program.unordered_group_exit_prefix(name)
        {
            if let Some(position) = self.unordered_exit_prefix_mismatch(program, state)? {
                let rejected = lookahead_mismatch
                    .unwrap_or_else(|| cursor.position.saturating_sub(1).max(prediction_start));
                return Err(self.compact_unordered_lookahead_error(position.max(rejected))?);
            }
            if program.is_required_unordered_entry(name) {
                return Err(self.required_repetition_failure());
            }
            return Err(self.fail("Required unordered group member is missing"));
        }
        if (document || grammar.profile == grammar::Profile::NativeV82)
            && result.is_none()
            && unordered_diagnostics
            && let Some(name) = path.strip_prefix("rule/")
            && program.unordered_checks_entry_lookahead(name)
        {
            let position = lookahead_mismatch
                .unwrap_or_else(|| cursor.position.saturating_sub(1).max(prediction_start));
            return Err(self.compact_unordered_lookahead_error(position)?);
        }
        if (document || grammar.profile == grammar::Profile::NativeV82)
            && unordered_diagnostics
            && let Some(name) = path.strip_prefix("rule/")
            && program.unordered_checks_exit(name)
            && result.is_none_or(|index| {
                matches!(&expr.kind, Kind::Alternative(items)
                    if matches!(items.get(index).map(|item| &item.kind),
                        Some(Kind::Sequence(items)) if items.is_empty()))
            })
        {
            let position = lookahead_mismatch
                .unwrap_or_else(|| cursor.position.saturating_sub(1).max(prediction_start));
            if let Some(position) = self.unordered_checked_exit_failure(name, position)? {
                return Err(self.compact_unordered_lookahead_error(position)?);
            }
        }
        if result.is_none() && suffix == "choice" {
            let farthest = cursor.position.saturating_sub(1).min(token_count);

            if grammar.profile == grammar::Profile::NativeV82
                && expr.cardinality == '1'
                && program.forwarded_keyword_choice_reports_opening(path, options)
            {
                return Err(self.choice_lookahead_failure(prediction_start, prediction_start)?);
            }

            // Required unordered membership has already resolved its own errors.
            if let Some(grammar::NullableCallChoice::Returning(table)) = nullable_call_choice {
                let rejected = if table {
                    lookahead_mismatch.unwrap_or(last_token)
                } else {
                    prediction_start
                };
                return Err(self.choice_lookahead_failure(prediction_start, rejected)?);
            }
            if grammar.profile == grammar::Profile::NativeV82
                && expr.cardinality == '1'
                && let Some(table) = program.guarded_token_choice_uses_table(path, options)
            {
                let rejected = if table {
                    lookahead_mismatch.unwrap_or(farthest)
                } else {
                    prediction_start
                };
                // The decision opens at the caller's committed cursor, even
                // when a scoped probe reads ahead to choose the display token.
                self.farthest = prediction_start;
                self.expected = if let Some(document) = self.document.as_mut() {
                    document
                        .token_message(rejected, "no viable alternative at input '", "'")
                        .map_err(ParseError::Storage)?
                } else {
                    self.compact_token_message(rejected, "no viable alternative at input '", "'")
                        .ok_or_else(|| ParseError::Storage("Invalid scoped choice token".into()))?
                };
                return Ok(None);
            }
            if let Some(rejected) = fixed_backtracking_rejection {
                return Err(self.choice_lookahead_failure(prediction_start, rejected)?);
            }
            let table_choice = self
                .document
                .as_ref()
                .filter(|_| expr.cardinality == '1')
                .and_then(|document| document.choice_names_rejected_token(path));
            // An inline choice reports its opening token even when the
            // bounded predictor observed a later mismatch.
            let inline_configured_choice = table_choice == Some(false)
                && (options.parser_backtracking
                    || options.parser_lookahead.is_some_and(|limit| limit > 0));
            if let (Some(position), Some(document)) = (
                lookahead_mismatch.filter(|_| !inline_configured_choice),
                self.document.as_mut(),
            ) {
                self.expected = document
                    .token_message(position, "no viable alternative at input '", "'")
                    .map_err(ParseError::Storage)?;
            } else if farthest >= self.farthest {
                self.farthest = farthest;
                // Table-driven choices name the rejected lookahead while
                // retaining the committed cursor for recovery.
                self.expected = if self.uses_native_v82()
                    && farthest > prediction_start
                    && match table_choice {
                        Some(names_rejected_token) => names_rejected_token,
                        None => {
                            farthest < token_count
                                && matches!(&expr.kind, Kind::Alternative(items) if items.iter().all(|item|
                                    item.cardinality == '1' && matches!(item.kind, Kind::Call(_))))
                                && self.document.is_some()
                                && farthest > self.visible_token_after(prediction_start)?
                        }
                    }
                    && let Some(document) = self.document.as_mut()
                {
                    document
                        .token_message(farthest, "no viable alternative at input '", "'")
                        .map_err(ParseError::Storage)?
                } else {
                    self.compact_choice_failure(
                        expr,
                        prediction_start,
                        farthest,
                        lookahead_mismatch,
                    )
                };
            }
        }
        if document
            && suffix == "choice"
            && let Some(name) = path.strip_prefix("rule/")
            && grammar::is_generated_unordered_rule(name)
            && let Some(index) = result
            && matches!(&expr.kind, Kind::Alternative(items)
                if matches!(items.get(index).map(|item| &item.kind),
                    Some(Kind::Sequence(items)) if items.is_empty()))
        {
            self.check_unordered_subset_suffix(name)?;
            let rejected = lookahead_mismatch
                .unwrap_or_else(|| cursor.position.saturating_sub(1).max(prediction_start));
            self.check_unordered_completion_exit(name, rejected)?;
        }
        Ok(result)
    }
    fn expr(&mut self, expr: &'a Expr, owner: &mut Option<Current>) -> Result<Value, ParseError> {
        self.expr_in_context(expr, owner, false)
    }
    fn expr_in_context(
        &mut self,
        expr: &'a Expr,
        owner: &mut Option<Current>,
        needs_value: bool,
    ) -> Result<Value, ParseError> {
        let package = self.package;
        let program = package
            .grammar()
            .and_then(|grammar| grammar.parser_prediction.as_ref());
        let (unordered_repeat_opening, backtracking_unordered_repeat) =
            if let (Some(program), Some(path)) = (program, expr.prediction_path.as_deref())
                && ['*', '+'].contains(&expr.cardinality)
            {
                program
                    .unordered_repeat_opening(path)
                    .map(|(group, opening)| {
                        if program.has_local_backtracking_repeat(path) {
                            return (None, true);
                        }
                        let committed = path.strip_prefix("rule/").is_some_and(|name| {
                            program.unordered_member_continuation(name).is_some()
                        });
                        (Some((group, opening, committed)), false)
                    })
                    .unwrap_or_default()
            } else {
                (None, false)
            };
        let shared_unordered_opening =
            if let Some((group, opening, false)) = unordered_repeat_opening {
                !self
                    .unordered_group_follow(group, None)?
                    .is_disjoint(opening)
            } else {
                false
            };
        let mut count = 0;
        let mut result = Value::Null;
        loop {
            self.step()?;
            let predicted = expr.prediction_path.is_some() && expr.cardinality != '1';
            let required_first = expr.cardinality == '+' && count == 0;
            let unordered_opening =
                unordered_repeat_opening.filter(|_| count != 0 || !shared_unordered_opening);
            if let Some((_, opening, _)) = unordered_opening {
                // Once selected, a member repeats on its opening token.
                // Its body owns token recovery until that repetition ends.
                self.skip_hidden()?;
                if !opening.contains(&self.prediction_symbol_at(self.cursor.position)?) {
                    if required_first {
                        return Err(self.required_repetition_failure());
                    }
                    break;
                }
            }
            let mut predict_first = false;
            if unordered_opening.is_none()
                && required_first
                && let Some(grammar) = self
                    .package
                    .grammar()
                    .filter(|grammar| grammar.profile == grammar::Profile::NativeV82)
                && (predicted || expr.first_set_predicated)
            {
                let program = grammar.parser_prediction.as_ref().ok_or_else(|| {
                    ParseError::Storage("Missing parser prediction program".into())
                })?;
                let occurrence = expr.prediction_path.as_deref().ok_or_else(|| {
                    ParseError::Storage("Missing first-token predicate path".into())
                })?;
                let scoped_predicate = program.has_scoped_repeat_predicate(occurrence);
                predict_first = backtracking_unordered_repeat
                    || scoped_predicate
                    || program.predicts_required_repeat_entry(occurrence);
                let guard = if expr.first_set_predicated && !scoped_predicate {
                    Some(occurrence)
                } else {
                    program.repeat_first_guard(occurrence)
                };
                if let Some(guard) = guard {
                    self.skip_hidden()?;
                    let symbol = self.prediction_symbol_at(self.cursor.position)?;
                    if !program
                        .accepts_first_guard(guard, &symbol)
                        .map_err(ParseError::Storage)?
                    {
                        return Err(self.required_repetition_failure());
                    }
                    // Passing the guard establishes a viable opening token.
                    // The repeat decision can still reserve it for the exit.
                    predict_first = true;
                } else if let Some(keyword) = program.repeat_entry_keyword(occurrence) {
                    // Select the first iteration before recovery can delete
                    // input or insert a missing token inside the body.
                    self.skip_hidden()?;
                    let symbol = self.prediction_symbol_at(self.cursor.position)?;
                    if !matches!(symbol, grammar::PredictionSymbol::Keyword(actual) if actual == keyword)
                    {
                        return Err(self.required_repetition_failure());
                    }
                } else {
                    // Calls, terminals and choices have no direct keyword
                    // check. Select entry before any body recovery can run.
                    predict_first = true;
                }
            }
            if unordered_opening.is_none()
                && predicted
                && (!required_first || predict_first)
                && self.predict(expr, "repeat", required_first)?.is_none()
            {
                if required_first {
                    return Err(self.required_repetition_failure());
                }
                break;
            }
            let checkpoint = if (expr.cardinality == '1' || predicted) && self.document.is_none() {
                self.propagating_checkpoint()
            } else {
                self.checkpoint()?
            };
            let previous_current = *owner;
            let outcome = self.once(expr, owner, needs_value);
            match self.finish_expr_attempt(
                expr,
                owner,
                checkpoint,
                previous_current,
                count,
                predicted,
                outcome,
            )? {
                Some(value) => {
                    result = value;
                    count += 1;
                }
                None => break,
            }
            if !['*', '+'].contains(&expr.cardinality) {
                break;
            }
        }
        Ok(result)
    }

    fn unordered_group_follow(
        &mut self,
        group: &str,
        call: Option<&str>,
    ) -> Result<BTreeSet<grammar::PredictionSymbol>, ParseError> {
        // The call into this group can compete with the first iteration.
        // A different lowered group may own that call when groups nest.
        let document_calls: Vec<_> = self
            .document
            .iter()
            .flat_map(|document| document.calls.iter().map(String::as_str))
            .collect();
        let calls = self
            .nested_decisions
            .reuse
            .follow_calls
            .as_deref()
            .or(self
                .nested_decisions
                .reuse
                .compact_diagnostic_calls
                .as_deref())
            .unwrap_or(&document_calls);
        let (site, callers) = if let Some(index) = calls.iter().rposition(|path| {
            path.split('/').nth(1).is_some_and(|owner| {
                !owner
                    .strip_prefix(group)
                    .is_some_and(|suffix| suffix.starts_with('.'))
            })
        }) {
            (calls[index], &calls[..index])
        } else if let Some(call) = call {
            (call, &[][..])
        } else {
            return Ok(BTreeSet::new());
        };
        let program = self
            .package
            .grammar()
            .and_then(|grammar| grammar.parser_prediction.as_ref())
            .ok_or_else(|| ParseError::Storage("Missing unordered prediction program".into()))?;
        let before = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps));
        let mut remaining = before;
        let follow = program.recovery_symbols_with_work(site, callers, &mut remaining);
        if let (Some(before), Some(after)) = (before, remaining) {
            self.steps += before - after;
        }
        follow.map_err(ParseError::Budget)
    }

    fn push_follow_call(&mut self, expression: &'a Expr) -> bool {
        let Some(path) = expression.prediction_path.as_deref() else {
            return false;
        };
        let reuse = &mut self.nested_decisions.reuse;
        for calls in [&mut reuse.follow_calls, &mut reuse.compact_diagnostic_calls]
            .into_iter()
            .flatten()
        {
            calls.push(path);
        }
        reuse.follow_calls.is_some() || reuse.compact_diagnostic_calls.is_some()
    }

    fn pop_follow_call(&mut self) {
        let reuse = &mut self.nested_decisions.reuse;
        for calls in [&mut reuse.follow_calls, &mut reuse.compact_diagnostic_calls]
            .into_iter()
            .flatten()
        {
            calls.pop();
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn finish_expr_attempt(
        &mut self,
        expr: &Expr,
        owner: &mut Option<Current>,
        checkpoint: Checkpoint<'a>,
        previous_current: Option<Current>,
        count: usize,
        predicted: bool,
        outcome: Result<Value, ParseError>,
    ) -> Result<Option<Value>, ParseError> {
        match outcome {
            Ok(value) => {
                if self.cursor.matched == checkpoint.cursor.matched
                    && ['*', '+'].contains(&expr.cardinality)
                {
                    let recovery = self
                        .document
                        .as_ref()
                        .zip(checkpoint.recovery.document())
                        .filter(|_| self.uses_native_v82());
                    // A changed recovery position either follows discarded
                    // input or makes the next recovery at this token discard it.
                    if recovery.is_some_and(|(document, mark)| document.resynchronized_since(mark))
                    {
                        self.commit_checkpoint(checkpoint)?;
                        return Ok(Some(value));
                    }
                    let recovered_first_required = count == 0
                        && expr.cardinality == '+'
                        && recovery.is_some_and(|(document, mark)| document.reported_since(mark));
                    self.rollback(checkpoint)?;
                    *owner = previous_current;
                    if recovered_first_required {
                        self.skip_hidden()?;
                        return Err(self.required_repetition_failure());
                    }
                    return Err(ParseError::Budget(
                        "Non-consuming grammar repetition".into(),
                    ));
                }
                self.commit_checkpoint(checkpoint)?;
                Ok(Some(value))
            }
            Err(error) => {
                let reuse = &self.nested_decisions.reuse;
                // A suspended caller owns a savepoint even for required
                // syntax. Keep committed repairs if its suffix fails.
                if (self.document.is_some()
                    || reuse.compact_repairs.as_ref().is_some_and(|repairs| {
                        !repairs.is_empty()
                            || reuse
                                .compact_diagnostic_calls
                                .as_ref()
                                .is_some_and(|calls| !calls.is_empty())
                    }))
                    && matches!(error, ParseError::Syntax(_))
                    && (predicted || expr.cardinality == '1')
                {
                    self.commit_checkpoint(checkpoint)?;
                    return Err(error);
                }
                self.rollback(checkpoint)?;
                *owner = previous_current;
                if predicted || !matches!(error, ParseError::Syntax(_)) {
                    return Err(error);
                }
                if count == 0 && !['?', '*'].contains(&expr.cardinality) {
                    return Err(error);
                }
                Ok(None)
            }
        }
    }
    fn required_repetition_failure(&mut self) -> ParseError {
        let position = self.cursor.position;
        let prefix = "required (...)+ loop did not match anything at input '";
        let message = if let Some(document) = self.document.as_mut() {
            document.token_message(position, prefix, "'")
        } else if self.uses_native_v82() {
            self.compact_token_message(position, prefix, "'")
                .ok_or_else(|| "Invalid required repetition token".to_owned())
        } else {
            return self.fail("Required repetition did not match");
        };
        match message {
            Ok(message) => self.fail(message),
            Err(error) => ParseError::Storage(error),
        }
    }
    fn step(&mut self) -> Result<(), ParseError> {
        if let Some(limit) = self.limits.steps_per_resource {
            if self.steps >= limit {
                return Err(ParseError::Budget("Execution budget exceeded".into()));
            }
            self.steps += 1;
        }
        Ok(())
    }
    // The caller has already skipped hidden tokens for the first match.
    fn recognize_keyword(
        &mut self,
        text: &'a str,
        path: Option<&'a str>,
    ) -> Result<Option<(usize, usize)>, ParseError> {
        let grammar = self.package.grammar();
        let alias = grammar.and_then(|grammar| grammar.keyword_aliases.get(text));
        let prediction = grammar.and_then(|grammar| grammar.lexical_prediction.as_ref());
        let case_insensitive =
            prediction.is_some_and(|prediction| prediction.case_insensitive_keywords());
        let spelling = grammar.map_or(text, |grammar| grammar.keyword_spelling(text));
        loop {
            let token = self.tokens.get(self.cursor.position).filter(|token| {
                let alternative = token.lexical_alternative.and_then(|index| {
                    prediction.and_then(|prediction| prediction.alternative(index).ok())
                });
                match alias {
                    Some(name) => matches!(alternative, Some(grammar::LexicalAlternative::Terminal(selected)) if selected == name),
                    None => !token.quoted
                        && match alternative {
                            Some(grammar::LexicalAlternative::Keyword(selected)) => {
                                (case_insensitive || token.text == text)
                                    && selected == spelling
                            }
                            _ => token.lexical_alternative.is_none() && token.text == text,
                        },
                }
            });
            if let Some(token) = token {
                let span = (token.start, token.end);
                self.document_match(self.cursor.position)?;
                self.cursor.consume().map_err(ParseError::Storage)?;
                return Ok(Some(span));
            }
            let expected = grammar.map_or_else(
                || grammar::PredictionSymbol::Keyword(text.into()),
                |grammar| grammar.keyword_symbol(text),
            );
            if self.document.is_none() {
                match self.compact_recover_token(path, &expected)? {
                    Some(CompactTokenRepair::Insert) => return Ok(None),
                    Some(CompactTokenRepair::Delete) => continue,
                    None => {}
                }
                return Err(
                    self.compact_token_failure(format!("Expected '{text}'"), path, || expected)
                );
            }
            if !self.document_recover_token(expected)? {
                return Ok(None);
            }
            self.skip_hidden()?;
        }
    }

    fn matched_keyword_spelling(&self, start: usize, end: usize) -> Result<String, ParseError> {
        self.raw_source
            .get(start..end)
            .map(str::to_owned)
            .ok_or_else(|| ParseError::Storage("Invalid matched keyword span".into()))
    }

    fn matched_unit_keyword_units(&self) -> Result<Vec<u16>, ParseError> {
        let index = self
            .previous_token_index()
            .ok_or_else(|| ParseError::Storage("Missing matched unit keyword token".into()))?;
        let token = self
            .tokens
            .get(index)
            .ok_or_else(|| ParseError::Storage("Invalid matched unit keyword token".into()))?;
        let raw = self
            .raw_source
            .get(token.start..token.end)
            .ok_or_else(|| ParseError::Storage("Invalid matched unit keyword span".into()))?;
        let (units, _) = datatype_text::covered_units(raw, self.token_overlaps(index, token))
            .map_err(ParseError::Storage)?;
        Ok(units.collect())
    }

    fn matched_unit_keyword_value(&self) -> Result<Value, ParseError> {
        let units = self.matched_unit_keyword_units()?;
        rule_conversion::isolated_string_wire(&units).map_err(ParseError::Storage)
    }

    fn recognize_unit_keyword(
        &mut self,
        units: &[u16],
        path: Option<&'a str>,
    ) -> Result<Option<(usize, usize)>, ParseError> {
        let expected = self.package.grammar().map_or_else(
            || grammar::PredictionSymbol::UnitKeyword(units.into()),
            |grammar| grammar.unit_keyword_symbol(units),
        );
        loop {
            if let Some(token) = self.tokens.get(self.cursor.position)
                && self.prediction_symbol_at(self.cursor.position)? == expected
            {
                let span = (token.start, token.end);
                self.document_match(self.cursor.position)?;
                self.cursor.consume().map_err(ParseError::Storage)?;
                return Ok(Some(span));
            }
            if self.document.is_none() {
                match self.compact_recover_token(path, &expected)? {
                    Some(CompactTokenRepair::Insert) => return Ok(None),
                    Some(CompactTokenRepair::Delete) => continue,
                    None => {}
                }
                let message = format!("Expected {}", self.document_expected(&expected));
                return Err(self.compact_token_failure(message, path, || expected));
            }
            if !self.document_recover_token(expected.clone())? {
                return Ok(None);
            }
            self.skip_hidden()?;
        }
    }

    fn recognize_terminal(
        &mut self,
        name: &str,
        path: Option<&'a str>,
    ) -> Result<Option<Token<Cow<'a, str>>>, ParseError> {
        let mismatch = |machine: &mut Self| {
            machine.compact_token_failure(format!("Expected {name}"), path, || {
                grammar::PredictionSymbol::Terminal(name.into())
            })
        };
        loop {
            self.skip_hidden()?;
            let selected = self.tokens.get(self.cursor.position).cloned();
            if selected.is_none() && self.document.is_some() {
                if self.document_recover_token(grammar::PredictionSymbol::Terminal(name.into()))? {
                    continue;
                } else {
                    return Ok(None);
                }
            }
            let Some(t) = selected else {
                return Err(mismatch(self));
            };
            let custom = self
                .package
                .grammar()
                .and_then(|grammar| grammar.terminals.get(name));
            let valid = if let Some(index) = t.lexical_alternative {
                let prediction = self
                    .package
                    .grammar()
                    .and_then(|grammar| grammar.lexical_prediction.as_ref())
                    .ok_or_else(|| {
                        ParseError::Storage("Missing lexical prediction program".into())
                    })?;
                matches!(prediction.alternative(index).map_err(ParseError::Storage)?, grammar::LexicalAlternative::Terminal(selected) if selected == name)
            } else if let Some(terminal) = custom {
                !t.quoted && terminal.starts(&t.text) && !self.keywords.contains(t.text.as_ref())
            } else {
                match name {
                    "STRING" => t.quoted,
                    "INT" => {
                        !t.quoted
                            && !t.text.is_empty()
                            && t.text.chars().all(|c| c.is_ascii_digit())
                    }
                    _ => {
                        !t.quoted
                            && t.text
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_alphabetic() || c == '_')
                            && !self.keywords.contains(t.text.as_ref())
                    }
                }
            };
            if !valid {
                if self.document.is_some() {
                    if self
                        .document_recover_token(grammar::PredictionSymbol::Terminal(name.into()))?
                    {
                        continue;
                    } else {
                        return Ok(None);
                    }
                }
                if self.nested_decisions.reuse.compact_repairs.is_some() {
                    match self.compact_recover_token(
                        path,
                        &grammar::PredictionSymbol::Terminal(name.into()),
                    )? {
                        Some(CompactTokenRepair::Insert) => return Ok(None),
                        Some(CompactTokenRepair::Delete) => continue,
                        None => {}
                    }
                }
                return Err(mismatch(self));
            }
            self.document_match(self.cursor.position)?;
            self.cursor.consume().map_err(ParseError::Storage)?;
            return Ok(Some(t));
        }
    }
    fn recognize_assignment_terminal(
        &mut self,
        value: &'a Expr,
        name: &str,
    ) -> Result<Option<Token<Cow<'a, str>>>, ParseError> {
        let previous = self.document_origin;
        self.document_origin = value.prediction_path.as_deref();
        let token = self.recognize_terminal(
            name,
            value
                .prediction_path
                .as_deref()
                .filter(|_| value.cardinality == '1'),
        );
        self.document_origin = previous;
        token
    }
    fn recognize_assignment_keyword(
        &mut self,
        value: &'a Expr,
    ) -> Result<Option<(usize, usize)>, ParseError> {
        if let Kind::UnitLiteral(units) = &value.kind {
            let previous = self.document_origin;
            self.document_origin = value.prediction_path.as_deref();
            let path = self.document_origin.filter(|_| value.cardinality == '1');
            let matched = self
                .step()
                .and_then(|()| self.skip_hidden())
                .and_then(|()| self.recognize_unit_keyword(units, path));
            self.document_origin = previous;
            return matched;
        }
        if self.expr(value, &mut None)?.is_null() {
            return Ok(None);
        }
        let token = self
            .previous_token()
            .ok_or_else(|| ParseError::Storage("Missing recognized assignment token".into()))?;
        Ok(Some((token.start, token.end)))
    }
    fn associate_recognized_assignment(
        &mut self,
        owner: usize,
        feature: &str,
    ) -> Result<(), ParseError> {
        let identity = self.identity(owner);
        let document = self
            .document
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing document assignment".into()))?;
        let node = document
            .builder
            .last_node()
            .ok_or_else(|| ParseError::Storage("Missing recognized assignment leaf".into()))?;
        document
            .feature(&identity, feature, node)
            .map_err(ParseError::Storage)
    }
    fn append_datatype_token(&mut self, index: usize) -> Result<(), ParseError> {
        if self.datatype_text.is_none() {
            return Ok(());
        }
        let token = self
            .tokens
            .get(index)
            .ok_or_else(|| ParseError::Storage("Missing datatype token".into()))?;
        let raw = self
            .raw_source
            .get(token.start..token.end)
            .ok_or_else(|| ParseError::Storage("Invalid datatype token span".into()))?;
        let offset = self
            .utf16_positions
            .get(index)
            .ok_or_else(|| ParseError::Storage("Missing datatype token UTF-16 position".into()))?;
        let (starts_inside, ends_inside) = self.token_overlaps(index, token);
        let text = self
            .datatype_text
            .as_mut()
            .ok_or_else(|| ParseError::Storage("Missing datatype text".into()))?;
        if starts_inside || ends_inside {
            let (units, length) = datatype_text::covered_units(raw, (starts_inside, ends_inside))
                .map_err(ParseError::Storage)?;
            text.push_units(units, length, *offset)
        } else {
            text.push(raw, *offset)
        }
        .map_err(ParseError::Storage)
    }
    fn token_overlaps(&self, index: usize, token: &Token<Cow<'a, str>>) -> (bool, bool) {
        let starts_inside = index
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .is_some_and(|previous| previous.end > token.start);
        let ends_inside = self
            .tokens
            .get(index + 1)
            .is_some_and(|next| next.start < token.end);
        (starts_inside, ends_inside)
    }
    fn terminal(
        &mut self,
        name: &str,
        path: Option<&'a str>,
        lexical: bool,
        nominal: Option<&intersect_model::definitions::datatypes::Datatype>,
    ) -> Result<Value, ParseError> {
        self.skip_hidden()?;
        let token_index = self.cursor.position;
        let Some(token) = self.recognize_terminal(name, path)? else {
            return Ok(Value::Null);
        };
        self.terminal_value(name, lexical, token_index, token, nominal)
    }
    fn terminal_value(
        &mut self,
        name: &str,
        lexical: bool,
        token_index: usize,
        t: Token<Cow<'a, str>>,
        nominal: Option<&intersect_model::definitions::datatypes::Datatype>,
    ) -> Result<Value, ParseError> {
        // The unit lexer stores the byte cover of each token. Adjacent covers
        // overlap only when their shared boundary splits a Unicode scalar.
        // Recovery can skip input before committing the terminal match.
        let matched_index = self.cursor.last_matched.unwrap_or(token_index);
        if self.datatype_text.is_some() {
            self.append_datatype_token(matched_index)?;
            return Ok(Value::Null);
        }
        let (starts_inside, ends_inside) = self.token_overlaps(matched_index, &t);
        if starts_inside
            || ends_inside
            || self
                .document
                .as_ref()
                .is_some_and(|d| !d.scalar_token(matched_index))
        {
            if self.uses_native_v82()
                && (starts_inside || ends_inside)
                && let Some(terminal) = self.package.grammar().and_then(|g| g.terminals.get(name))
                && let Some(source) = self.raw_source.get(t.start..t.end)
            {
                let nominal = nominal_terminal_datatype(self.package.schema(), terminal)
                    .map(|(_, datatype)| datatype);
                let return_type = nominal.map_or(
                    Some(terminal.datatype),
                    rule_conversion::nominal_scalar_return,
                );
                let builtin_character =
                    return_type.is_some_and(grammar::Datatype::is_builtin_character);
                let ordinary_string = matches!(
                    return_type,
                    Some(
                        grammar::Datatype::EString
                            | grammar::Datatype::Builtin(
                                intersect_model::definitions::scalars::Builtin::EString
                            )
                    )
                ) && match self.datatype_use {
                    DatatypeUse::Reference => true,
                    DatatypeUse::Value | DatatypeUse::Assignment => {
                        self.package.legacy_package().is_some()
                    }
                    DatatypeUse::Presence | DatatypeUse::Entry | DatatypeUse::Discard => false,
                };
                if builtin_character || ordinary_string {
                    let conversion_node = document::ConversionNode::MatchedTerminal;
                    let converter = grammar::StandardDatatypeConverter::for_terminal_name(name);
                    if let Some(converter) = converter
                        && let Err(message) = converter.check_return(return_type)
                    {
                        return self.complete_scalar_conversion(
                            Err(message),
                            matched_index,
                            conversion_node,
                        );
                    }
                    if let Some(datatype) = nominal.filter(|datatype| !datatype.serializable()) {
                        return self.complete_scalar_conversion(
                            Err(format!("Datatype {} is not serializable", datatype.name())),
                            matched_index,
                            conversion_node,
                        );
                    }
                    self.step()?;
                    let (mut units, length) =
                        datatype_text::covered_units(source, (starts_inside, ends_inside))
                            .map_err(ParseError::Storage)?;
                    if builtin_character {
                        let unit = units
                            .next()
                            .ok_or_else(|| ParseError::Storage("Missing character unit".into()))?;
                        return Ok(serde_json::json!({"kind": "char16", "unit": unit}));
                    }
                    for _ in 0..length.div_ceil(256) {
                        self.step()?;
                    }
                    return self.complete_unit_string_conversion(
                        &units.collect::<Vec<_>>(),
                        converter,
                        matched_index,
                        conversion_node,
                    );
                }
            }
            return Err(ParseError::Syntax(
                "Non-scalar lexical values require explicit model source-unit String support"
                    .into(),
            ));
        }
        let terminal = self
            .package
            .grammar()
            .and_then(|grammar| grammar.terminals.get(name));
        let datatype = terminal.map(|terminal| terminal.datatype);
        let default_converter = self
            .uses_native_v82()
            .then(|| grammar::StandardDatatypeConverter::for_terminal_name(name))
            .flatten();
        if lexical
            && let Some(nominal) = nominal
            && terminal.and_then(|terminal| terminal.nominal_return.as_ref())
                == Some(nominal.declaration())
            && nominal.codec().is_err()
        {
            match self.nominal_rule_spelling(name, nominal, &t.text) {
                Ok(Some(spelling)) => return Ok(Value::String(spelling)),
                Ok(None) => {}
                Err(error) => {
                    return self.complete_scalar_conversion(
                        Err(error),
                        matched_index,
                        document::ConversionNode::MatchedTerminal,
                    );
                }
            }
            // The exact datatype provider owns the lexical spelling.
            if default_converter.is_some() {
                return Ok(Value::String(t.text.into_owned()));
            }
        }
        let default_string = self.package.grammar().is_some_and(|grammar| {
            matches!(
                grammar.profile,
                grammar::Profile::NativeV52
                    | grammar::Profile::NativeV53
                    | grammar::Profile::NativeV54
                    | grammar::Profile::NativeV55
                    | grammar::Profile::NativeV56
                    | grammar::Profile::NativeV57
                    | grammar::Profile::NativeV58
                    | grammar::Profile::NativeV59
                    | grammar::Profile::NativeV60
                    | grammar::Profile::NativeV61
                    | grammar::Profile::NativeV62
                    | grammar::Profile::NativeV63
                    | grammar::Profile::NativeV64
                    | grammar::Profile::NativeV65
                    | grammar::Profile::NativeV66
                    | grammar::Profile::NativeV67
                    | grammar::Profile::NativeV68
                    | grammar::Profile::NativeV69
                    | grammar::Profile::NativeV70
                    | grammar::Profile::NativeV71
                    | grammar::Profile::NativeV72
                    | grammar::Profile::NativeV73
                    | grammar::Profile::NativeV74
                    | grammar::Profile::NativeV75
                    | grammar::Profile::NativeV76
                    | grammar::Profile::NativeV77
                    | grammar::Profile::NativeV78
                    | grammar::Profile::NativeV79
                    | grammar::Profile::NativeV80
                    | grammar::Profile::NativeV81
                    | grammar::Profile::NativeV82
            ) && (name == "STRING" || name == "@org.eclipse.xtext.common.Terminals::STRING")
        });
        // A language's own terminal value converter (for example KerML's
        // comment bodies), when its parse context has one.
        if !default_string
            && let Some(converted) = self
                .package
                .convert_terminal(name, &t.text)
                .map_err(ParseError::Storage)?
        {
            return Ok(Value::String(converted));
        }
        if self.datatype_use == DatatypeUse::Reference
            && default_converter == Some(grammar::StandardDatatypeConverter::Integer)
        {
            return self.complete_scalar_conversion(
                rule_conversion::integer_reference_spelling(&t.text),
                token_index,
                document::ConversionNode::MatchedTerminal,
            );
        }
        if let (Some(converter), Some(declared)) = (default_converter, datatype)
            && (declared != grammar::Datatype::Nominal || nominal.is_some())
            && let Err(message) = converter.check_return(match nominal {
                Some(datatype) if declared == grammar::Datatype::Nominal => {
                    rule_conversion::nominal_scalar_return(datatype)
                }
                _ => Some(declared),
            })
        {
            return self.complete_scalar_conversion(
                Err(message),
                token_index,
                document::ConversionNode::MatchedTerminal,
            );
        }
        if default_string {
            let raw = self
                .raw_source
                .get(t.start..t.end)
                .ok_or_else(|| ParseError::Storage("Invalid STRING token span".into()))?;
            return self.complete_string_conversion(
                raw,
                token_index,
                document::ConversionNode::MatchedTerminal,
            );
        }
        if self.uses_default_id_conversion(name)
            && let Some(unescaped) = t.text.strip_prefix('^')
        {
            return Ok(Value::String(unescaped.to_owned()));
        }
        if !lexical
            && default_converter == Some(grammar::StandardDatatypeConverter::Integer)
            && matches!(
                datatype,
                Some(
                    grammar::Datatype::EInt
                        | grammar::Datatype::Builtin(
                            intersect_model::definitions::scalars::Builtin::EInt
                                | intersect_model::definitions::scalars::Builtin::EIntegerObject
                        )
                )
            )
        {
            return self.complete_committed_scalar_conversion(
                rule_conversion::parse_default_integer(&t.text),
                matched_index,
                document::ConversionNode::MatchedTerminal,
            );
        }
        if !lexical
            && let Some(key) = self
                .package
                .grammar()
                .and_then(|grammar| grammar.terminals.get(name))
                .and_then(|terminal| terminal.enumeration.as_deref())
        {
            let enumeration = self
                .package
                .schema()
                .enumerations
                .get(key)
                .ok_or_else(|| ParseError::Storage("Missing enum terminal type".into()))?;
            return match enumeration.parse(&t.text) {
                Ok(value) => serde_json::to_value(value)
                    .map_err(|error| ParseError::Storage(error.to_string())),
                Err(message) => self.complete_scalar_conversion(
                    Err(message),
                    token_index,
                    document::ConversionNode::MatchedTerminal,
                ),
            };
        }
        let conversion_start = if self.uses_native_v82() {
            token_index
        } else {
            self.cursor.position
        };
        if !lexical && let Some(grammar::Datatype::Builtin(codec)) = datatype {
            if self
                .package
                .grammar()
                .is_none_or(|grammar| !grammar.profile.has_builtin_scalar_returns())
            {
                return Err(ParseError::Storage(
                    "Builtin terminal return requires NativeV81".into(),
                ));
            }
            self.step()?;
            return self.complete_scalar_conversion(
                intersect_model::definitions::conversion::parse_builtin(
                    codec,
                    &t.text,
                    self.conversions,
                )
                .map_err(|error| format!("Invalid {codec:?} terminal literal: {error}")),
                conversion_start,
                document::ConversionNode::MatchedTerminal,
            );
        }
        let integer = datatype.map_or(name == "INT", |datatype| {
            datatype == grammar::Datatype::EInt
        });
        if integer && !lexical {
            self.complete_scalar_conversion(
                intersect_model::definitions::scalars::Builtin::EInt
                    .parse(&t.text)
                    .map_err(|error| format!("INT outside EInt range: {error}")),
                conversion_start,
                document::ConversionNode::MatchedTerminal,
            )
        } else {
            Ok(Value::String(t.text.into_owned()))
        }
    }
    fn rebind_nominal_assignment(
        &self,
        class: &str,
        feature: &str,
        value: Value,
        source_codec: Option<intersect_model::definitions::scalars::Builtin>,
    ) -> Result<Value, ParseError> {
        use intersect_model::definitions::datatypes::DatatypeValue;

        if value.is_null() || !self.uses_native_v82() {
            return Ok(value);
        }
        let schema = self.package.schema();
        if matches!(
            value.get("kind").and_then(Value::as_str),
            Some("converted" | "converted_application_v1")
        ) {
            // A datatype rule's explicit provider has already bound this value.
            // Validate the destination without treating the envelope as a scalar.
            let field = schema
                .effective_feature(class, feature)
                .map_err(ParseError::Storage)?
                .feature;
            schema
                .validate_runtime_attribute(class, field, &value, self.conversions)
                .map_err(ParseError::Storage)?;
            return Ok(value);
        }
        let target = self
            .lexical_types
            .get(class)
            .and_then(|fields| fields.get(feature))
            .and_then(|field| field.datatype.as_ref())
            .and_then(|key| Some((key, schema.datatypes.get(key)?)));
        let payload = if value.get("kind").and_then(Value::as_str) == Some("datatype") {
            let nominal: DatatypeValue = serde_json::from_value(value.clone())
                .map_err(|error| ParseError::Storage(error.to_string()))?;
            let DatatypeValue::Datatype {
                datatype: source, ..
            } = &nominal;
            if target.is_some_and(|(_, target)| target.declaration() == source) {
                return Ok(value);
            }
            let source = schema
                .datatypes
                .values()
                .find(|datatype| datatype.declaration() == source)
                .ok_or_else(|| ParseError::Storage("Missing nominal assignment source".into()))?;
            source
                .validate_value(&nominal)
                .map_err(ParseError::Storage)?
                .clone()
        } else if target.is_some() {
            value
        } else {
            return Ok(value);
        };
        if let Some((key, target)) = target {
            if let Some(source) = source_codec
                && let Some(binding) = self
                    .package
                    .grammar()
                    .and_then(|grammar| grammar.assignment_conversions.get(key))
                && binding.sources.contains(&source)
            {
                let registry = self.conversions.ok_or_else(|| {
                    ParseError::Storage(
                        "Typed assignment requires the selected conversion registry".into(),
                    )
                })?;
                if !registry
                    .contains_contract(&binding.contract)
                    .map_err(ParseError::Storage)?
                {
                    return Err(ParseError::Storage(
                        "Typed assignment conversion differs from the admitted contract".into(),
                    ));
                }
                let value = registry
                    .convert_scalar(target, source, &payload)
                    .map_err(ParseError::Storage)?;
                return serde_json::to_value(value)
                    .map_err(|error| ParseError::Storage(error.to_string()));
            }
            let bound = target.bind_value(payload).map_err(ParseError::Storage)?;
            serde_json::to_value(bound).map_err(|error| ParseError::Storage(error.to_string()))
        } else {
            Ok(payload)
        }
    }

    fn bind_literal_assignment(
        &self,
        owner: usize,
        feature: &str,
        value: Value,
    ) -> Result<Value, ParseError> {
        if !self.uses_native_v82() || self.package.schema().datatypes.is_empty() {
            return Ok(value);
        }
        let class = self
            .store
            .class(&self.identity(owner))
            .map_err(ParseError::Storage)?
            .ok_or_else(|| ParseError::Storage("Missing parser owner".into()))?;
        let source = if value.is_boolean() {
            intersect_model::definitions::scalars::Builtin::EBoolean
        } else {
            intersect_model::definitions::scalars::Builtin::EString
        };
        self.rebind_nominal_assignment(&class, feature, value, Some(source))
    }

    fn assignment_lexical_type(
        &self,
        class: &str,
        feature: &str,
        terminal: &str,
    ) -> Option<LexicalType> {
        let target = self
            .lexical_types
            .get(class)
            .and_then(|fields| fields.get(feature));
        if !self.uses_native_v82() || target.is_some_and(|lexical| lexical.constrained) {
            return target.cloned();
        }
        let schema = self.package.schema();
        if let Some(target) = target.and_then(|target| target.datatype.as_ref())
            && let Some(grammar) = self.package.grammar()
            && let Some(source) = grammar.assignment_source_codec(schema, terminal)
            && grammar
                .assignment_conversions
                .get(target)
                .is_some_and(|binding| binding.sources.contains(&source))
        {
            // A typed conversion consumes the declared terminal value.
            return None;
        }
        let nominal_source = self
            .package
            .grammar()
            .and_then(|grammar| grammar.terminals.get(terminal))
            .and_then(|terminal| nominal_terminal_datatype(schema, terminal));
        let target_has_no_lexical_conversion = target
            .and_then(|target| target.datatype.as_ref())
            .and_then(|key| schema.datatypes.get(key))
            .is_some_and(|datatype| !datatype.serializable() && datatype.codec().is_ok());
        let source_has_no_lexical_conversion = nominal_source
            .is_some_and(|(_, datatype)| !datatype.serializable() && datatype.codec().is_ok());
        if target_has_no_lexical_conversion || source_has_no_lexical_conversion || target.is_none()
        {
            // Convert using the source terminal, then bind the produced value
            // to the destination. A destination can hold values without a
            // lexical converter of its own.
            nominal_source.map(|(key, _)| LexicalType {
                datatype: Some(key.clone()),
                target: key.clone(),
                constrained: false,
            })
        } else {
            target.cloned()
        }
    }

    fn lexical_assignment(
        &mut self,
        name: &str,
        lexical: LexicalType,
        owner: usize,
        feature: &str,
        prefetched: Option<(usize, Token<Cow<'a, str>>)>,
    ) -> Result<Value, ParseError> {
        self.step()?;
        let package = self.package;
        let datatype = lexical
            .datatype
            .as_deref()
            .and_then(|key| package.schema().datatypes.get(key));
        let start = prefetched
            .as_ref()
            .map_or(self.cursor.position, |(at, _)| *at);
        let text = if let Some((at, token)) = prefetched {
            self.terminal_value(name, true, at, token, datatype)?
        } else {
            self.terminal(name, None, true, datatype)?
        };
        if text.is_null() && self.document.is_some() {
            return Ok(Value::Null);
        }
        if !lexical.constrained
            && matches!(text["kind"].as_str(), Some("char16" | "utf16_string"))
            && let Some(datatype) = datatype
        {
            return datatype
                .bind_value(text)
                .and_then(|value| serde_json::to_value(value).map_err(|error| error.to_string()))
                .map_err(ParseError::Storage);
        }
        let text = text
            .as_str()
            .ok_or_else(|| self.fail("Terminal did not produce lexical text"))?;
        let owner_class = self
            .store
            .class(&self.identity(owner))
            .map_err(ParseError::Storage)?
            .ok_or_else(|| ParseError::Storage("Missing parser owner".into()))?;
        let result = if lexical.constrained {
            self.package.schema().parse_runtime_attribute(
                &owner_class,
                feature,
                text,
                self.conversions,
            )
        } else if let Some(datatype) = datatype {
            if datatype.codec().is_ok() {
                let value = if self.uses_native_v82()
                    && !datatype.serializable()
                    && package
                        .grammar()
                        .and_then(|grammar| grammar.terminals.get(name)?.nominal_return.as_ref())
                        == Some(datatype.declaration())
                    && let Some(converter) =
                        grammar::StandardDatatypeConverter::for_terminal_name(name)
                {
                    // The named converter owns token decoding. Bind its scalar
                    // directly, even when the declaration has no lexical codec.
                    match converter {
                        grammar::StandardDatatypeConverter::Identifier
                        | grammar::StandardDatatypeConverter::QuotedString => {
                            Ok(Value::String(text.to_owned()))
                        }
                        grammar::StandardDatatypeConverter::Integer => converter
                            .convert(rule_conversion::nominal_scalar_return(datatype), text),
                    }
                    .and_then(|value| datatype.bind_value(value))
                } else {
                    datatype.parse_with_registry(text, self.conversions)
                };
                value.and_then(|value| serde_json::to_value(value).map_err(|e| e.to_string()))
            } else {
                self.conversions
                    .ok_or_else(|| "Explicit conversion registry required for terminal".to_string())
                    .and_then(|registry| registry.parse_datatype(datatype, text))
            }
        } else {
            Err("Missing selected lexical datatype".into())
        };
        if self.document.is_some() {
            return match result {
                Ok(value) => Ok(value),
                Err(error) => self.document_conversion_failure(
                    self.cursor.position.saturating_sub(1),
                    error,
                    document::ConversionNode::MatchedTerminal,
                    Value::Null,
                ),
            };
        }
        result.map_err(|error| {
            // Keep the token that failed conversion, not the following token, as
            // the source of the diagnostic after speculative parsing rolls back.
            self.cursor.position = start;
            self.fail(format!(
                "Invalid {} literal: {error}",
                datatype.map_or(lexical.target.as_str(), |datatype| datatype.name())
            ))
        })
    }
    fn uses_default_id_conversion(&self, terminal: &str) -> bool {
        self.package
            .grammar()
            .is_some_and(|grammar| rule_conversion::uses_default_id(grammar.profile, terminal))
    }
    fn assignment_reference(
        &mut self,
        value: &'a Expr,
        spelling_rule: Option<&str>,
        assignment: Option<(usize, &'a str)>,
    ) -> Result<Option<ReferenceSpelling>, ParseError> {
        let at = self.document_call_at();
        let previous_origin = self.document_origin;
        let previous_feature = self.document_feature;
        let parser_spelling = spelling_rule.is_some_and(|name| {
            self.package
                .grammar()
                .is_some_and(|grammar| grammar.rules.contains_key(name))
        });
        let node = if self.document.is_some() {
            let path = value.prediction_path.as_deref().ok_or_else(|| {
                ParseError::Storage("Missing original reference occurrence".into())
            })?;
            self.document_origin = Some(path);
            self.document_feature = assignment;
            if parser_spelling {
                let owner = assignment.map(|(owner, feature)| (self.identity(owner), feature));
                let document = self
                    .document
                    .as_mut()
                    .ok_or_else(|| ParseError::Storage("Missing reference document".into()))?;
                let node = document.begin(path, at).map_err(ParseError::Storage)?;
                if let Some((owner, feature)) = owner {
                    document
                        .feature(&owner, feature, node)
                        .map_err(ParseError::Storage)?;
                }
                document.push_call(path).map_err(ParseError::Storage)?;
                self.document_feature = None;
                Some(node)
            } else {
                None
            }
        } else {
            None
        };
        let convert = assignment.is_some();
        let previous_use = self.datatype_use;
        if convert && self.uses_native_v82() {
            // A recovered spelling can resolve a reference without changing
            // the parse verdict. Attribute assignment still reports the issue.
            self.datatype_use = DatatypeUse::Reference;
        }
        let recorded_follow_call = parser_spelling && self.push_follow_call(value);
        let path = value
            .prediction_path
            .as_deref()
            .filter(|_| value.cardinality == '1');
        let spelling = if let Kind::KeywordReference { text, .. } = &value.kind {
            self.skip_hidden()
                .and_then(|()| self.recognize_keyword(text, path))
                .and_then(|matched| {
                    matched
                        .map(|(start, end)| {
                            self.matched_keyword_spelling(start, end)
                                .map(|spelling| ReferenceSpelling::matched(spelling, start, end))
                        })
                        .transpose()
                })
        } else if let Kind::UnitKeywordReference { units, .. } = &value.kind {
            self.skip_hidden()
                .and_then(|()| self.recognize_unit_keyword(units, path))
                .and_then(|matched| match matched {
                    Some((start, end)) => self.converted_reference_spelling(
                        serde_json::json!({
                            "kind": "utf16_string",
                            "units": self.matched_unit_keyword_units()?,
                        }),
                        start,
                        end,
                    ),
                    None => Ok(None),
                })
        } else if C::LIVE_CALLERS && parser_spelling {
            self.with_live_call(value, |machine| {
                machine.reference_spelling(spelling_rule, path, convert)
            })
        } else {
            self.reference_spelling(spelling_rule, path, convert)
        };
        if recorded_follow_call {
            self.pop_follow_call();
        }
        self.datatype_use = previous_use;
        if let (Some(document), Some(node)) = (self.document.as_mut(), node) {
            document.calls.pop();
            document.close(node).map_err(ParseError::Storage)?;
        }
        self.document_origin = previous_origin;
        self.document_feature = previous_feature;
        match spelling {
            Err(ParseError::ReferenceConversion {
                message,
                start,
                end,
            }) => {
                let text = self.raw_source.get(start..end).ok_or_else(|| {
                    ParseError::Storage("Invalid reference conversion span".into())
                })?;
                Ok(Some(ReferenceSpelling {
                    text: text.to_owned(),
                    exact: None,
                    start,
                    end,
                    conversion_error: Some(message),
                }))
            }
            other => other,
        }
    }
    fn reference_spelling(
        &mut self,
        rule: Option<&str>,
        path: Option<&'a str>,
        convert: bool,
    ) -> Result<Option<ReferenceSpelling>, ParseError> {
        let convert_id = self.uses_default_id_conversion("ID");
        let terminal = match rule {
            Some(name)
                if self
                    .package
                    .grammar()
                    .is_some_and(|grammar| grammar.has_terminal_reference_spelling(name)) =>
            {
                Some(name)
            }
            None if convert_id || self.document.is_some() => Some("ID"),
            _ => None,
        };
        if let Some(name) = terminal {
            let Some(token) = self.recognize_terminal(name, path)? else {
                return Ok(None);
            };
            let (start, end) = (token.start, token.end);
            return if convert && (rule.is_some() || convert_id) {
                let value =
                    self.terminal_value(name, false, self.cursor.position - 1, token, None)?;
                self.converted_reference_spelling(value, start, end)
            } else {
                Ok(Some(ReferenceSpelling::matched(
                    token.text.into_owned(),
                    start,
                    end,
                )))
            };
        }
        self.skip_hidden()?;
        let first = self.tokens.get(self.cursor.position).cloned();
        if let Some(rule) = rule {
            let allows_empty = self
                .package
                .grammar()
                .is_some_and(|grammar| grammar.profile == grammar::Profile::NativeV82);
            if first.is_none() && !allows_empty {
                return Err(self.fail("Expected reference name"));
            }
            let previous = self.datatype_use;
            if !convert {
                self.datatype_use = DatatypeUse::Presence;
            }
            let fragment = self.package.grammar().is_some_and(|grammar| {
                grammar.rules.get(rule).is_some_and(|spelling| {
                    spelling.is_authored_datatype_fragment(grammar.profile, rule)
                })
            });
            let value = if fragment {
                self.rule_literal(rule, true)
            } else {
                self.rule(rule)
            };
            self.datatype_use = previous;
            let value = value?;
            if value.is_null() && (allows_empty || self.document.is_some()) {
                return Ok(None);
            }
            let end = self
                .previous_token()
                .ok_or_else(|| ParseError::Storage("Missing datatype reference span".into()))?
                .end;
            let (start, end) = if self.retained_tokens {
                self.datatype_span
                    .and_then(DatatypeCapture::span)
                    .ok_or_else(|| {
                        ParseError::Storage("Missing matched reference datatype span".into())
                    })?
            } else {
                (
                    first
                        .ok_or_else(|| self.fail("Expected reference name"))?
                        .start,
                    end,
                )
            };
            self.converted_reference_spelling(value, start, end)
        } else {
            let first = first.ok_or_else(|| self.fail("Expected reference name"))?;
            // Preserve the original ID-reference lexical contract verbatim.
            if first.quoted
                || !first
                    .text
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || c == '_')
            {
                return Err(self.fail("Expected reference name"));
            }
            self.document_match(self.cursor.position)?;
            self.cursor.consume().map_err(ParseError::Storage)?;
            Ok(Some(ReferenceSpelling::matched(
                first.text.into_owned(),
                first.start,
                first.end,
            )))
        }
    }
    fn converted_reference_spelling(
        &mut self,
        value: Value,
        start: usize,
        end: usize,
    ) -> Result<Option<ReferenceSpelling>, ParseError> {
        match value {
            Value::String(text) => Ok(Some(ReferenceSpelling::matched(text, start, end))),
            Value::Null if self.document.is_some() => Ok(None),
            value if value["kind"] == "utf16_string" => {
                let text = self.raw_source.get(start..end).ok_or_else(|| {
                    ParseError::Storage("Invalid exact reference source span".into())
                })?;
                Ok(Some(ReferenceSpelling {
                    text: text.to_owned(),
                    exact: Some(Box::new(value)),
                    start,
                    end,
                    conversion_error: None,
                }))
            }
            _ => Err(self.fail("Reference did not produce a string")),
        }
    }
    fn once(
        &mut self,
        expr: &'a Expr,
        owner: &mut Option<Current>,
        needs_value: bool,
    ) -> Result<Value, ParseError> {
        if C::LIVE_CALLERS
            && matches!(&expr.kind, Kind::Call(name) if self.package.grammar().is_some_and(|g| g.rules.contains_key(name) && !g.is_terminal_call(name)))
        {
            return self.with_live_call(expr, |machine| {
                machine.once_literal(expr, owner, needs_value)
            });
        }
        self.once_literal(expr, owner, needs_value)
    }
    fn once_literal(
        &mut self,
        expr: &'a Expr,
        owner: &mut Option<Current>,
        needs_value: bool,
    ) -> Result<Value, ParseError> {
        let document = self.begin_once(expr, owner)?;
        let result = self.once_body(expr, owner, needs_value);
        self.finish_once(expr, owner, document, result)
    }
    fn object_presence(&mut self, value: &'a Expr, owner: usize) -> Result<bool, ParseError> {
        self.step()?;
        let parse = |machine: &mut Self| {
            let mut current = Some(Current::local(owner));
            let phase = machine.begin_once(value, &mut current)?;
            let result = machine.discard_object_value(value, &mut current);
            machine.finish_once(value, &mut current, phase, result)
        };
        let result = if C::LIVE_CALLERS {
            self.with_live_call(value, parse)
        } else {
            parse(self)
        };
        Ok(!result?.is_null())
    }
    fn discard_object_value(
        &mut self,
        value: &'a Expr,
        current: &mut Option<Current>,
    ) -> Result<Value, ParseError> {
        // Consume source and keep diagnostics while discarding the object graph
        // produced by a call that supplies only Boolean presence.
        let checkpoint = self.propagating_checkpoint();
        let storage = self.store.begin().map_err(ParseError::Storage)?;
        let previous = self
            .document
            .as_mut()
            .map(|document| std::mem::replace(&mut document.suppress_model_links, true));
        let result = self.once_body(value, current, true);
        if let (Some(document), Some(previous)) = (self.document.as_mut(), previous) {
            document.suppress_model_links = previous;
        }
        self.store.rollback(&storage).map_err(ParseError::Storage)?;
        self.elements = checkpoint.elements;
        self.pending.truncate(checkpoint.pending);
        self.undo.truncate(checkpoint.undo);
        self.rollback_assignment_ranges(checkpoint.undo);
        let views = &mut self.nested_decisions.reuse.containment_views;
        views.truncate(views.partition_point(|write| write.undo <= checkpoint.undo));
        self.depth = checkpoint.depth;
        self.datatype_span = checkpoint.datatype_span;
        self.scalar_pending
            .retain(|(owner, _), _| *owner < checkpoint.elements.count());
        result
    }
    fn begin_once(
        &mut self,
        expr: &'a Expr,
        owner: &mut Option<Current>,
    ) -> Result<Option<OncePhase<'a>>, ParseError> {
        if self.document.is_none() {
            if (self.nested_decisions.reuse.follow_calls.is_some()
                || self
                    .nested_decisions
                    .reuse
                    .compact_diagnostic_calls
                    .is_some())
                && matches!(&expr.kind, Kind::Call(name) if self.package.grammar().is_some_and(|g| g.rules.contains_key(name)))
                && self.push_follow_call(expr)
            {
                return Ok(Some(OncePhase::FollowCall));
            }
            return Ok(None);
        }
        let previous_origin = self.document_origin;
        let previous_feature = self.document_feature;
        self.document_origin = expr.prediction_path.as_deref();
        let captured_node = if matches!(&expr.kind, Kind::Action(_) | Kind::Capture { .. }) {
            let path = expr
                .prediction_path
                .as_deref()
                .ok_or_else(|| ParseError::Storage("Missing action source occurrence".into()))?;
            Some(
                self.document
                    .as_mut()
                    .ok_or_else(|| ParseError::Storage("Missing action document".into()))?
                    .action(path)
                    .map_err(ParseError::Storage)?,
            )
        } else {
            None
        };
        if let Kind::Assign { feature, .. } | Kind::BooleanAssign { feature, .. } = &expr.kind
            && let Some(current) = owner
        {
            self.document_feature = Some((current.index, feature));
        }
        let called = matches!(&expr.kind,Kind::Call(name) if self.package.grammar().is_some_and(|g|g.rules.contains_key(name)));
        let at = self.document_call_at();
        let node = if called {
            let path = expr
                .prediction_path
                .as_deref()
                .ok_or_else(|| ParseError::Storage("Missing document call occurrence".into()))?;
            let document = self
                .document
                .as_mut()
                .ok_or_else(|| ParseError::Storage("Missing document capture".into()))?;
            let node = document.begin(path, at).map_err(ParseError::Storage)?;
            if let Some((index, feature)) = self.document_feature {
                document
                    .feature(&format!("{}#{index}", self.uri), feature, node)
                    .map_err(ParseError::Storage)?;
            }
            document.push_call(path).map_err(ParseError::Storage)?;
            self.document_feature = None;
            Some(node)
        } else {
            None
        };
        Ok(Some(OncePhase::Document {
            previous_origin,
            previous_feature,
            captured_node,
            node,
        }))
    }
    fn finish_once(
        &mut self,
        expr: &'a Expr,
        owner: &mut Option<Current>,
        document: Option<OncePhase<'a>>,
        result: Result<Value, ParseError>,
    ) -> Result<Value, ParseError> {
        if matches!(document, Some(OncePhase::FollowCall)) {
            self.pop_follow_call();
            return result;
        }
        let Some(OncePhase::Document {
            previous_origin,
            previous_feature,
            captured_node,
            node,
        }) = document
        else {
            return result;
        };
        if result.is_ok()
            && let (Kind::Capture { feature, .. }, Some(node), Some(current)) =
                (&expr.kind, captured_node, *owner)
        {
            let id = self.identity(current.index);
            self.document
                .as_mut()
                .ok_or_else(|| ParseError::Storage("Missing captured feature document".into()))?
                .feature(&id, feature, node)
                .map_err(ParseError::Storage)?;
        }
        if let (Some(document), Some(node)) = (self.document.as_mut(), node) {
            document.calls.pop();
            document.close(node).map_err(ParseError::Storage)?;
        }
        self.document_origin = previous_origin;
        self.document_feature = previous_feature;
        result
    }
    fn once_body(
        &mut self,
        expr: &'a Expr,
        owner: &mut Option<Current>,
        needs_value: bool,
    ) -> Result<Value, ParseError> {
        self.skip_hidden()?;
        match &expr.kind {
            Kind::SyntacticPredicate(value) => self.expr_in_context(value, owner, needs_value),
            // A simple action can establish the slot or replace an object
            // initialized solely by unordered members.
            Kind::Action(class)
                if owner.is_none_or(|current| current.from_unordered_group)
                    && self.package.grammar().is_some_and(|grammar| {
                        matches!(
                            grammar.profile,
                            grammar::Profile::NativeV26
                                | grammar::Profile::NativeV27
                                | grammar::Profile::NativeV28
                                | grammar::Profile::NativeV29
                                | grammar::Profile::NativeV30
                                | grammar::Profile::NativeV31
                                | grammar::Profile::NativeV32
                                | grammar::Profile::NativeV33
                                | grammar::Profile::NativeV34
                                | grammar::Profile::NativeV35
                                | grammar::Profile::NativeV36
                                | grammar::Profile::NativeV37
                                | grammar::Profile::NativeV38
                                | grammar::Profile::NativeV39
                                | grammar::Profile::NativeV40
                                | grammar::Profile::NativeV41
                                | grammar::Profile::NativeV42
                                | grammar::Profile::NativeV43
                                | grammar::Profile::NativeV44
                                | grammar::Profile::NativeV45
                                | grammar::Profile::NativeV46
                                | grammar::Profile::NativeV47
                                | grammar::Profile::NativeV48
                                | grammar::Profile::NativeV49
                                | grammar::Profile::NativeV50
                                | grammar::Profile::NativeV51
                                | grammar::Profile::NativeV52
                                | grammar::Profile::NativeV53
                                | grammar::Profile::NativeV54
                                | grammar::Profile::NativeV55
                                | grammar::Profile::NativeV56
                                | grammar::Profile::NativeV57
                                | grammar::Profile::NativeV58
                                | grammar::Profile::NativeV59
                                | grammar::Profile::NativeV60
                                | grammar::Profile::NativeV61
                                | grammar::Profile::NativeV62
                                | grammar::Profile::NativeV63
                                | grammar::Profile::NativeV64
                                | grammar::Profile::NativeV65
                                | grammar::Profile::NativeV66
                                | grammar::Profile::NativeV67
                                | grammar::Profile::NativeV68
                                | grammar::Profile::NativeV69
                                | grammar::Profile::NativeV70
                                | grammar::Profile::NativeV71
                                | grammar::Profile::NativeV72
                                | grammar::Profile::NativeV73
                                | grammar::Profile::NativeV74
                                | grammar::Profile::NativeV75
                                | grammar::Profile::NativeV76
                                | grammar::Profile::NativeV77
                                | grammar::Profile::NativeV78
                                | grammar::Profile::NativeV79
                                | grammar::Profile::NativeV80
                                | grammar::Profile::NativeV81
                                | grammar::Profile::NativeV82
                        )
                    }) =>
            {
                let start = self
                    .tokens
                    .get(self.cursor.position)
                    .map_or(0, |token| token.start);
                let index = self.create_current(class, start)?;
                self.elements.record_replacement(owner.is_some());
                *owner = Some(Current::local(index));
                Ok(Value::Null)
            }
            // Ordinary leading actions selected their class before rule entry;
            // their owner is already initialized and must not be created twice.
            Kind::Action(_) => Ok(Value::Null),
            Kind::Capture {
                class,
                feature,
                many,
            } => {
                let next = if let Some(previous) = *owner {
                    self.capture_current(previous, class, feature, *many)?
                } else {
                    self.capture_without_object(class, feature, *many)?
                };
                *owner = Some(Current::local(next));
                Ok(Value::String(self.identity(next).to_string()))
            }
            Kind::Literal(text) => {
                let path = expr
                    .prediction_path
                    .as_deref()
                    .filter(|_| expr.cardinality == '1');
                let Some((start, end)) = self.recognize_keyword(text, path)? else {
                    return Ok(Value::Null);
                };
                self.append_datatype_token(self.cursor.position - 1)?;
                self.matched_keyword_spelling(start, end).map(Value::String)
            }
            Kind::UnitLiteral(units) => {
                let path = expr
                    .prediction_path
                    .as_deref()
                    .filter(|_| expr.cardinality == '1');
                if self.recognize_unit_keyword(units, path)?.is_none() {
                    return Ok(Value::Null);
                }
                self.append_datatype_token(self.cursor.position - 1)?;
                if needs_value {
                    self.matched_unit_keyword_value()
                } else {
                    Ok(Value::Null)
                }
            }
            Kind::Call(name)
                if self
                    .package
                    .grammar()
                    .is_some_and(|grammar| grammar.is_terminal_call(name)) =>
            {
                let path = expr
                    .prediction_path
                    .as_deref()
                    .filter(|_| expr.cardinality == '1');
                if !needs_value && self.datatype_text.is_none() && self.uses_native_v82() {
                    self.recognize_terminal(name, path)?;
                    Ok(Value::Null)
                } else {
                    self.terminal(name, path, false, None)
                }
            }
            Kind::Call(name) => {
                let fragment = self.package.grammar().and_then(|grammar| {
                    grammar.rules.get(name).filter(|rule| {
                        rule.fragment && !rule.is_authored_datatype_fragment(grammar.profile, name)
                    })
                });
                if let Some(fragment) = fragment {
                    let generated = crate::grammar::is_generated_unordered_rule(name);
                    let group_owns_current =
                        generated && owner.is_none_or(|current| current.from_unordered_group);
                    // An EObject fragment runs on the canonical caller even
                    // when its body takes an empty path. Generated Xtext callers
                    // create that object before passing current to the fragment.
                    // Datatype/terminal paths own no EObject; an already called
                    // or action-created current is preserved without a wrapper.
                    // NativeV82 unordered groups lower to generated fragments, but
                    // Xtext creates no object for an unordered group itself: only
                    // its members' assignments, actions and calls construct one.
                    if owner.is_none()
                        && fragment.datatype.is_none()
                        && self.datatype_text.is_none()
                        && !generated
                    {
                        self.assignment_owner(owner)?;
                    }
                    self.depth += 1;
                    if self.depth > self.limits.nesting {
                        return Err(ParseError::Budget("Model nesting budget exceeded".into()));
                    }
                    // Fragment writes stay in the caller journal; a surrounding
                    // failed group must restore values, markers and references.
                    let previous = self.generic_fragment;
                    self.generic_fragment |= fragment.wildcard;
                    let prior_policy = self.enter_hidden(fragment.hidden.as_deref())?;
                    let mut result = (|| {
                        if grammar::is_compact_unordered_rule(name) {
                            if grammar::compact_uses_branching(name) {
                                return self.compact_branching_unordered(
                                    name,
                                    &fragment.body,
                                    owner,
                                );
                            }
                            return self.compact_unordered_members(
                                name,
                                &fragment.body,
                                expr,
                                owner,
                            );
                        }
                        if grammar::is_required_unordered_state(name, &fragment.body) {
                            self.skip_hidden()?;
                            let path =
                                fragment.body.prediction_path.as_deref().ok_or_else(|| {
                                    ParseError::Storage(
                                        "Missing unordered state prediction path".into(),
                                    )
                                })?;
                            let program = self
                                .package
                                .grammar()
                                .and_then(|grammar| grammar.parser_prediction.as_ref())
                                .ok_or_else(|| {
                                    ParseError::Storage("Missing parser prediction program".into())
                                })?;
                            let has_member = if program.has_unordered_member_prefix_guard(name) {
                                self.predict(&fragment.body, "member-prefix", false)?
                                    .is_some()
                            } else if program.has_nullable_unordered_member(name) {
                                true
                            } else {
                                let symbol = self.prediction_symbol_at(self.cursor.position)?;
                                program
                                    .accepts_first_guard(path, &symbol)
                                    .map_err(ParseError::Storage)?
                            };
                            if !has_member {
                                if let Some(error) = self.mixed_nullable_membership_failure(
                                    name,
                                    expr.prediction_path.as_deref(),
                                    None,
                                )? {
                                    return Err(error);
                                }
                                if (self.document.is_some() || self.uses_native_v82())
                                    && let Some((group, _)) = name.rsplit_once(".state.")
                                    && program.unordered_checks_group_lookahead(group)
                                {
                                    let opening =
                                        self.prediction_symbol_at(self.cursor.position)?;
                                    let follow = self.unordered_group_follow(
                                        group,
                                        expr.prediction_path.as_deref(),
                                    )?;
                                    // With no available member, only the caller's
                                    // continuation can let this decision exit.
                                    let mismatch = if !follow.contains(&opening) {
                                        Some(self.cursor.position)
                                    } else if let Some(state) =
                                        program.unordered_group_exit_prefix(name)
                                    {
                                        self.unordered_exit_prefix_mismatch(program, state)?
                                    } else {
                                        None
                                    };
                                    if let Some(position) = mismatch {
                                        return Err(
                                            self.compact_unordered_lookahead_error(position)?
                                        );
                                    }
                                }
                                if program.is_required_unordered_entry(name) {
                                    if self.uses_native_v82()
                                        && program.unordered_checks_exit(name)
                                        && !self.unordered_exit_starts_here(name)?
                                    {
                                        return Err(self.compact_unordered_lookahead_error(
                                            self.cursor.position,
                                        )?);
                                    }
                                    return Err(self.required_repetition_failure());
                                }
                                return Err(self.fail("Required unordered group member is missing"));
                            }
                        }
                        if generated
                            && matches!(&fragment.body.kind, Kind::Sequence(items) if items.is_empty())
                        {
                            self.check_unordered_subset_suffix(name)?;
                            self.check_unordered_completion_exit(name, self.cursor.position)?;
                            self.check_unordered_exit(name)?;
                        }
                        self.expr(&fragment.body, owner)
                    })();
                    // A lowered unordered group belongs to its authored
                    // rule. Its synthetic calls propagate syntax failures
                    // so recovery cannot resume inside that rule's suffix.
                    if !generated && let Err(ParseError::Syntax(message)) = &result {
                        if self.recover_rule(message)? {
                            result = Ok(Value::Null);
                        } else {
                            let _ = self.record_compact_eof_followup(expr, message);
                        }
                    }
                    let restored = self.restore_hidden(prior_policy);
                    self.generic_fragment = previous;
                    self.depth -= 1;
                    restored?;
                    if let Some(current) = owner {
                        current.from_unordered_group = group_owns_current;
                    }
                    result
                } else {
                    // Ordinary called rules construct/check their own context.
                    let previous = self.generic_fragment;
                    self.generic_fragment = false;
                    let previous_use = self.datatype_use;
                    if !needs_value
                        && self.uses_native_v82()
                        && self.datatype_use != DatatypeUse::Reference
                        && self
                            .package
                            .grammar()
                            .and_then(|grammar| grammar.rules.get(name))
                            .is_some_and(|rule| rule.datatype.is_some())
                    {
                        self.datatype_use = DatatypeUse::Discard;
                    }
                    let result = self.rule(name);
                    self.datatype_use = previous_use;
                    self.generic_fragment = previous;
                    let value = result?;
                    let replaces_group = owner.is_some_and(|current| current.from_unordered_group);
                    if (!value.is_null() || replaces_group)
                        && self
                            .package
                            .grammar()
                            .and_then(|g| g.rules.get(name))
                            .is_some_and(|r| r.datatype.is_none())
                    {
                        self.elements.record_replacement(replaces_group);
                        if !value.is_null() {
                            *owner = Some(Current::called(self.current_index(&value)?));
                        } else if replaces_group {
                            *owner = None;
                        }
                    }
                    Ok(value)
                }
            }
            Kind::Reference(_)
            | Kind::ScalarReference { .. }
            | Kind::KeywordReference { .. }
            | Kind::UnitKeywordReference { .. } => Err(ParseError::Syntax(
                "Cross-reference must be assigned".into(),
            )),
            Kind::Assign {
                feature,
                many,
                value,
            } => {
                let value = self.assignment_operand(value)?;
                let mut prefetched = None;
                let mut keyword_span = None;
                let mut inserted_token = false;
                let grammar = self.package.grammar();
                let terminal = match &value.kind {
                    Kind::Call(name) if grammar.is_some_and(|g| g.is_terminal_call(name)) => {
                        Some(name.as_str())
                    }
                    Kind::Literal(text) => grammar
                        .and_then(|g| g.keyword_aliases.get(text))
                        .map(String::as_str),
                    _ => None,
                };
                if self.document.is_some() && owner.is_none() && value.cardinality == '1' {
                    if let Some(name) = terminal {
                        self.skip_hidden()?;
                        let at = self.cursor.position;
                        if let Some(token) = self.recognize_assignment_terminal(value, name)? {
                            prefetched = Some((at, token));
                        } else {
                            inserted_token = true;
                        }
                    } else if self.uses_native_v82()
                        && matches!(value.kind, Kind::Literal(_) | Kind::UnitLiteral(_))
                    {
                        keyword_span = self.recognize_assignment_keyword(value)?;
                        inserted_token = keyword_span.is_none();
                    }
                }
                let prefetched_span = prefetched
                    .as_ref()
                    .map(|(_, token)| (token.start, token.end))
                    .or(keyword_span);
                let owner = self.assignment_owner(owner)?;
                self.admit_assignment(owner, feature, *many)?;
                let value_location = if C::NEEDS_VALUE_ADMISSION {
                    // The first token may already have been recognized to
                    // create its owner. Preserve that actual token range.
                    let location = if let Some((start, end)) = prefetched_span {
                        let mut location = self.parse_location()?;
                        location.start = start;
                        location.end = end;
                        location
                    } else {
                        self.skip_hidden()?;
                        self.parse_location()?
                    };
                    Some(location)
                } else {
                    None
                };
                let owner_id = self.identity(owner);
                if self.document.is_some() {
                    self.document_feature = Some((owner, feature));
                    if prefetched_span.is_some() {
                        self.associate_recognized_assignment(owner, feature)?;
                    }
                }
                // A genuine missing-token insertion returns to the generated
                // assignment action: create its owner, but publish no synthetic
                // leaf or value. A thrown mismatch never reaches this point.
                if inserted_token {
                    return Ok(Value::Null);
                }
                let reference = match &value.kind {
                    Kind::Reference(target)
                    | Kind::KeywordReference { target, .. }
                    | Kind::UnitKeywordReference { target, .. } => Some((target, None)),
                    Kind::ScalarReference { target, rule } => Some((target, Some(rule.as_str()))),
                    _ => None,
                };
                let range_start = (!*many && self.package.observes_assignment(feature))
                    .then_some(self.cursor.position);
                let mut writes_empty_datatype = false;
                let field_value = if let Some((target, spelling_rule)) = reference {
                    let class = self
                        .store
                        .class(&owner_id)
                        .map_err(ParseError::Storage)?
                        .ok_or_else(|| ParseError::Storage("Missing reference owner".into()))?;
                    let computed = if C::CONTEXT_SETTINGS {
                        let selected = self
                            .package
                            .computed_settings()
                            .is_some_and(|settings| settings.supports(&class, feature));
                        if selected && !self.package.defer_computed_references() {
                            return Err(ParseError::Storage("Computed references require a linking context that can invoke their setting provider".into()));
                        }
                        selected
                    } else {
                        self.settings
                            .is_some_and(|settings| settings.supports(&class, feature))
                    };
                    let computed = computed.then_some(if *many {
                        setting::ReferenceAssignment::Append
                    } else {
                        setting::ReferenceAssignment::Set
                    });
                    let spelling =
                        self.assignment_reference(value, spelling_rule, Some((owner, feature)))?;
                    let Some(ReferenceSpelling {
                        text: spelling,
                        exact: exact_spelling,
                        start,
                        end,
                        conversion_error,
                    }) = spelling
                    else {
                        return Ok(Value::Null);
                    };
                    self.validate_generic_assignment(owner, feature, *many, None)?;
                    let index = if computed.is_some() {
                        if !many {
                            self.undo.push(Undo::Scalar {
                                owner,
                                field: feature,
                                unresolved: self
                                    .scalar_pending
                                    .get(&(owner, feature.as_str()))
                                    .copied(),
                            });
                        }
                        None
                    } else {
                        let index = self.assignment_undo(owner, feature, *many)?;
                        self.store
                            .set_unresolved_reference(&owner_id, feature, &spelling, *many)
                            .map_err(ParseError::Storage)?;
                        index
                    };
                    let pending = self.pending.len();
                    let names = &mut self.nested_decisions.reuse.pending_names;
                    self.pending.push(Pending {
                        owner: owner_id,
                        field: names.name(feature),
                        spelling,
                        exact_spelling,
                        target: names.name(target),
                        uri: names.name(self.uri),
                        start,
                        end,
                        index,
                        computed,
                        active: true,
                        conversion_error,
                    });
                    if !many {
                        self.set_scalar_pending(owner, feature, Some(pending))?;
                    }
                    // Unresolved spelling lives in a reference state, not in a
                    // magic string masquerading as an ordinary model value.
                    return Ok(Value::Null);
                } else if let Kind::Call(name) = &value.kind {
                    let owner_class = self
                        .store
                        .class(&self.identity(owner))
                        .map_err(ParseError::Storage)?
                        .ok_or_else(|| ParseError::Storage("Missing parser owner".into()))?;
                    let datatype = self.assignment_lexical_type(&owner_class, feature, name);
                    let value = if let Some(datatype) = datatype.as_ref().filter(|_| {
                        !self.generic_fragment
                            && self
                                .package
                                .grammar()
                                .is_some_and(|grammar| grammar.is_terminal_call(name))
                    }) {
                        let previous = self.document_origin;
                        if self.document.is_some() {
                            self.document_origin = value.prediction_path.as_deref();
                        }
                        let result = self.lexical_assignment(
                            name,
                            datatype.clone(),
                            owner,
                            feature,
                            prefetched.take(),
                        );
                        self.document_origin = previous;
                        result?
                    } else if let Some((at, token)) = prefetched.take() {
                        self.terminal_value(name, false, at, token, None)?
                    } else {
                        let datatype_rule = grammar
                            .filter(|grammar| grammar.profile == grammar::Profile::NativeV82)
                            .and_then(|grammar| grammar.rules.get(name))
                            .filter(|rule| rule.datatype.is_some());
                        let previous_use = self.datatype_use;
                        if let Some(rule) = datatype_rule {
                            let destination = if rule.uses_destination_datatype() {
                                datatype
                                    .as_ref()
                                    .and_then(|lexical| lexical.datatype.as_ref())
                                    .and_then(|key| self.package.schema().datatypes.get(key))
                            } else {
                                None
                            };
                            self.datatype_use = DatatypeUse::Assignment;
                            self.datatype_span = destination.map(DatatypeCapture::Destination);
                        }
                        let parsed =
                            self.expr_in_context(value, &mut Some(Current::local(owner)), true);
                        self.datatype_use = previous_use;
                        let parsed = parsed?;
                        if datatype_rule.is_some()
                            && parsed.is_null()
                            && self
                                .datatype_span
                                .and_then(DatatypeCapture::span)
                                .is_some_and(|(start, end)| start == end)
                        {
                            use intersect_model::definitions::scalars::Builtin;
                            let schema = self.package.schema();
                            let field = schema
                                .effective_feature(&owner_class, feature)
                                .map_err(ParseError::Storage)?
                                .feature;
                            let nominal_null =
                                schema.datatypes.get(&field.target).is_some_and(|datatype| {
                                    field.datatype.as_ref() == Some(datatype.declaration())
                                        && datatype.codec().map_or_else(
                                            |_| datatype.serializable(),
                                            Builtin::nullable,
                                        )
                                });
                            // The raw recovery graph can represent a missing
                            // list value in an already rejected resource.
                            let recovered_member = !field.derived
                                && matches!(
                                    self.datatype_span,
                                    Some(DatatypeCapture::RecoveredEmpty(_))
                                );
                            writes_empty_datatype = !field.reference
                                && (Builtin::named(&field.target).is_some_and(Builtin::nullable)
                                    || nominal_null)
                                && (!many
                                    || recovered_member
                                    || schema
                                        .validate_runtime_attribute(
                                            &owner_class,
                                            field,
                                            &parsed,
                                            self.conversions,
                                        )
                                        .is_ok());
                        }
                        parsed
                    };
                    let source_codec = grammar.and_then(|grammar| {
                        grammar.assignment_source_codec(self.package.schema(), name)
                    });
                    self.rebind_nominal_assignment(&owner_class, feature, value, source_codec)?
                } else if matches!(value.kind, Kind::Literal(_) | Kind::UnitLiteral(_)) {
                    let parsed = match (&value.kind, prefetched_span) {
                        (Kind::Literal(_), Some((start, end))) => {
                            Value::String(self.matched_keyword_spelling(start, end)?)
                        }
                        (Kind::UnitLiteral(_), Some(_)) => self.matched_unit_keyword_value()?,
                        _ => self.expr_in_context(value, &mut Some(Current::local(owner)), true)?,
                    };
                    self.bind_literal_assignment(owner, feature, parsed)?
                } else {
                    self.expr_in_context(value, &mut Some(Current::local(owner)), true)?
                };
                if field_value.is_null()
                    && !writes_empty_datatype
                    && self
                        .package
                        .grammar()
                        .is_some_and(|g| g.profile.has_constant_guards())
                {
                    return Ok(Value::Null);
                }
                self.validate_generic_assignment(owner, feature, *many, Some(&field_value))?;
                if self.try_delegated_assignment(
                    owner,
                    feature,
                    *many,
                    &field_value,
                    value_location,
                )? {
                    return Ok(field_value);
                }
                if let Some(location) = value_location {
                    self.admit_assignment_value(owner, feature, *many, &field_value, location)?;
                }
                if self.computed_assignment(owner, feature, *many, field_value.clone())? {
                    return Ok(field_value);
                }
                // The parsed leaf is already retained. Only the collection
                // write is elided when conversion produced an existing value.
                if *many
                    && self.uses_native_v82()
                    && self.already_in_unique_attribute(&owner_id, feature, &field_value)?
                {
                    return Ok(field_value);
                }
                let index = self.assignment_undo(owner, feature, *many)?.unwrap_or(0);
                self.write_parsed_value(&owner_id, feature, *many, field_value.clone())?;
                if self.uses_native_v82() && matches!(value.kind, Kind::Call(_)) {
                    self.record_containment_view(&owner_id, feature, index, &field_value)?;
                }
                if let Some(before) = range_start {
                    self.record_assignment_range(&owner_id, feature, value, before)?;
                }
                if !many {
                    self.set_scalar_pending(owner, feature, None)?;
                }
                Ok(field_value)
            }
            Kind::BooleanAssign { feature, value } => {
                let value = self.assignment_operand(value)?;
                let reference_rule = match &value.kind {
                    Kind::Reference(_)
                    | Kind::KeywordReference { .. }
                    | Kind::UnitKeywordReference { .. } => Some(None),
                    Kind::ScalarReference { rule, .. } => Some(Some(rule.as_str())),
                    _ => None,
                };
                if let Some(rule) = reference_rule {
                    // This operand consumes a spelling without a feature write
                    // or a deferred reference to link.
                    self.assignment_owner(owner)?;
                    self.assignment_reference(value, rule, None)?;
                    return Ok(Value::Null);
                }
                let terminal_name = if let Kind::Call(name) = &value.kind
                    && self
                        .package
                        .grammar()
                        .is_some_and(|grammar| grammar.is_terminal_call(name))
                {
                    Some(name.as_str())
                } else {
                    None
                };
                let keyword = matches!(value.kind, Kind::Literal(_) | Kind::UnitLiteral(_));
                // A mismatch must fail before creating an implicit owner. An
                // insertion still reaches owner creation, with no matched token.
                let prefetched = if owner.is_some() {
                    None
                } else if let Some(name) = terminal_name {
                    Some(
                        self.recognize_assignment_terminal(value, name)?
                            .map(|token| (token.start, token.end)),
                    )
                } else if keyword && self.uses_native_v82() && self.document.is_some() {
                    Some(self.recognize_assignment_keyword(value)?)
                } else {
                    None
                };
                let owner = self.assignment_owner(owner)?;
                // Like ordinary Assign, owner creation may occur after the
                // document phase began. Attribute the matched token to that
                // actual owner before a computed setting can return early.
                if self.document.is_some() {
                    self.document_feature = Some((owner, feature));
                    if prefetched.as_ref().is_some_and(Option::is_some) {
                        self.associate_recognized_assignment(owner, feature)?;
                    }
                }
                self.admit_assignment(owner, feature, false)?;
                let value_location = if C::NEEDS_VALUE_ADMISSION {
                    if let Some(Some((start, end))) = prefetched {
                        let mut location = self.parse_location()?;
                        location.start = start;
                        location.end = end;
                        Some(location)
                    } else {
                        self.skip_hidden()?;
                        Some(self.parse_location()?)
                    }
                } else {
                    None
                };
                // Match before writing the Boolean feature. Shared savepoints preserve
                // unsettable assignment markers when an enclosing branch fails.
                let present = if let Some(token) = prefetched {
                    token.is_some()
                } else if let Some(name) = terminal_name {
                    self.recognize_assignment_terminal(value, name)?.is_some()
                } else if matches!(value.kind, Kind::UnitLiteral(_)) {
                    self.recognize_assignment_keyword(value)?.is_some()
                } else if let Kind::Call(name) = &value.kind
                    && self.package.grammar().is_some_and(|grammar| {
                        grammar
                            .rules
                            .get(name)
                            .is_some_and(|rule| rule.datatype.is_none())
                    })
                {
                    let present = self.object_presence(value, owner)?;
                    if !present && self.uses_native_v82() {
                        // A called object rule can return no object. The
                        // presence assignment then leaves the feature alone.
                        return Ok(Value::Null);
                    }
                    present
                } else if let Kind::Call(name) = &value.kind {
                    let parsed = self.expr(value, &mut Some(Current::local(owner)))?;
                    if !parsed.is_null() {
                        true
                    } else if self.uses_native_v82()
                        && let Some(rule) = self.package.grammar().and_then(|g| g.rules.get(name))
                        && rule.datatype.is_some()
                    {
                        // Datatype parsers supply presence on empty matches.
                        // An enum call that returns no value leaves the flag alone.
                        if rule.is_enum_declaration() {
                            return Ok(Value::Null);
                        }
                        true
                    } else {
                        false
                    }
                } else {
                    let parsed = self.expr(value, &mut Some(Current::local(owner)))?;
                    !keyword || !self.uses_native_v82() || !parsed.is_null()
                };
                if !present && self.uses_native_v82() && (keyword || terminal_name.is_some()) {
                    return Ok(Value::Null);
                }
                let boolean = self.bind_literal_assignment(owner, feature, Value::Bool(present))?;
                self.validate_generic_assignment(owner, feature, false, Some(&boolean))?;
                if self.try_delegated_assignment(owner, feature, false, &boolean, value_location)? {
                    return Ok(boolean);
                }
                if let Some(location) = value_location {
                    self.admit_assignment_value(owner, feature, false, &boolean, location)?;
                }
                if self.computed_assignment(owner, feature, false, boolean.clone())? {
                    return Ok(boolean);
                }
                self.assignment_undo(owner, feature, false)?;
                self.store
                    .set_value(&self.identity(owner), feature, Some(boolean.clone()))
                    .map_err(ParseError::Storage)?;
                self.set_scalar_pending(owner, feature, None)?;
                Ok(boolean)
            }
            Kind::Sequence(items) => {
                if items.len() == 1
                    && self.package.grammar().is_some_and(|grammar| {
                        matches!(
                            grammar.profile,
                            grammar::Profile::NativeV27
                                | grammar::Profile::NativeV28
                                | grammar::Profile::NativeV29
                                | grammar::Profile::NativeV30
                                | grammar::Profile::NativeV31
                                | grammar::Profile::NativeV32
                                | grammar::Profile::NativeV33
                                | grammar::Profile::NativeV34
                                | grammar::Profile::NativeV35
                                | grammar::Profile::NativeV36
                                | grammar::Profile::NativeV37
                                | grammar::Profile::NativeV38
                                | grammar::Profile::NativeV39
                                | grammar::Profile::NativeV40
                                | grammar::Profile::NativeV41
                                | grammar::Profile::NativeV42
                                | grammar::Profile::NativeV43
                                | grammar::Profile::NativeV44
                                | grammar::Profile::NativeV45
                                | grammar::Profile::NativeV46
                                | grammar::Profile::NativeV47
                                | grammar::Profile::NativeV48
                                | grammar::Profile::NativeV49
                                | grammar::Profile::NativeV50
                                | grammar::Profile::NativeV51
                                | grammar::Profile::NativeV52
                                | grammar::Profile::NativeV53
                                | grammar::Profile::NativeV54
                                | grammar::Profile::NativeV55
                                | grammar::Profile::NativeV56
                                | grammar::Profile::NativeV57
                                | grammar::Profile::NativeV58
                                | grammar::Profile::NativeV59
                                | grammar::Profile::NativeV60
                                | grammar::Profile::NativeV61
                                | grammar::Profile::NativeV62
                                | grammar::Profile::NativeV63
                                | grammar::Profile::NativeV64
                                | grammar::Profile::NativeV65
                                | grammar::Profile::NativeV66
                                | grammar::Profile::NativeV67
                                | grammar::Profile::NativeV68
                                | grammar::Profile::NativeV69
                                | grammar::Profile::NativeV70
                                | grammar::Profile::NativeV71
                                | grammar::Profile::NativeV72
                                | grammar::Profile::NativeV73
                                | grammar::Profile::NativeV74
                                | grammar::Profile::NativeV75
                                | grammar::Profile::NativeV76
                                | grammar::Profile::NativeV77
                                | grammar::Profile::NativeV78
                                | grammar::Profile::NativeV79
                                | grammar::Profile::NativeV80
                                | grammar::Profile::NativeV81
                                | grammar::Profile::NativeV82
                        )
                    })
                {
                    return self.expr_in_context(&items[0], owner, needs_value);
                }
                for item in items {
                    self.expr_in_context(item, owner, needs_value)?;
                }
                Ok(Value::Null)
            }
            Kind::Alternative(items) => {
                if items.is_empty() {
                    return Err(self.fail("Boolean guard is false"));
                }
                if expr.prediction_path.is_some() {
                    let item = self.predicted_alternative(expr, items)?;
                    let previous = self.nested_decisions.reuse.compact_assigned_choice;
                    if !previous
                        && self.document.is_none()
                        && self.uses_native_v82()
                        && Self::assigned_call_choice(expr, items)
                        && self.package.grammar().is_some_and(|grammar| {
                            grammar
                                .parser_prediction
                                .as_ref()
                                .zip(expr.prediction_path.as_deref())
                                .is_some_and(|(program, path)| {
                                    program
                                        .call_choice_uses_table(
                                            path,
                                            self.package.generator_options(grammar),
                                        )
                                        .is_some()
                                })
                        })
                    {
                        self.nested_decisions.reuse.compact_assigned_choice = true;
                    }
                    let result = self.expr_in_context(item, owner, needs_value);
                    self.nested_decisions.reuse.compact_assigned_choice = previous;
                    return result;
                }
                for item in items {
                    let checkpoint = self.checkpoint()?;
                    let previous_current = *owner;
                    match self.expr_in_context(item, owner, needs_value) {
                        Ok(value) => {
                            self.commit_checkpoint(checkpoint)?;
                            return Ok(value);
                        }
                        Err(error) if !matches!(error, ParseError::Syntax(_)) => {
                            self.rollback(checkpoint)?;
                            return Err(error);
                        }
                        Err(_) => {
                            self.rollback(checkpoint)?;
                            *owner = previous_current;
                        }
                    }
                }
                Err(ParseError::Syntax(self.expected.clone()))
            }
        }
    }
    fn predicted_alternative(
        &mut self,
        expr: &'a Expr,
        items: &'a [Expr],
    ) -> Result<&'a Expr, ParseError> {
        let Some(index) = self.predict(expr, "choice", false)? else {
            if let Some(name) = expr
                .prediction_path
                .as_deref()
                .and_then(|path| path.strip_prefix("rule/"))
                && self
                    .package
                    .grammar()
                    .and_then(|grammar| grammar.parser_prediction.as_ref())
                    .is_some_and(|program| program.is_required_unordered_entry(name))
            {
                return Err(self.required_repetition_failure());
            }
            return Err(ParseError::Syntax(self.expected.clone()));
        };
        let selected = items
            .get(index)
            .ok_or_else(|| ParseError::Storage("Invalid predicted model alternative".into()))?;
        // Direct evaluation can reuse a memoized selection before document
        // recovery runs. Its subset checks still run after selection.
        if self.document.is_none()
            && matches!(&selected.kind, Kind::Sequence(items) if items.is_empty())
            && let Some(name) = expr
                .prediction_path
                .as_deref()
                .and_then(|path| path.strip_prefix("rule/"))
            && grammar::is_generated_unordered_rule(name)
        {
            self.check_unordered_subset_suffix(name)?;
        }
        Ok(selected)
    }

    fn check_unordered_subset_suffix(&mut self, name: &str) -> Result<(), ParseError> {
        let Some(program) = self
            .package
            .grammar()
            .and_then(|grammar| grammar.parser_prediction.as_ref())
        else {
            return Ok(());
        };
        for available in [true, false] {
            if let Some((roots, limit)) = program.unordered_subset_suffix(name, available) {
                self.skip_hidden()?;
                self.check_unordered_suffix_candidates(
                    name,
                    program,
                    roots.iter().copied(),
                    Some(limit),
                    available,
                )?;
            }
        }
        Ok(())
    }

    fn check_unordered_completion_exit(
        &mut self,
        name: &str,
        rejected: usize,
    ) -> Result<(), ParseError> {
        if (self.document.is_some() || self.uses_native_v82())
            && let Some(program) = self
                .package
                .grammar()
                .and_then(|grammar| grammar.parser_prediction.as_ref())
            && let Some(state) = program.unordered_group_exit_prefix(name)
        {
            self.skip_hidden()?;
            if let Some(position) = self.unordered_exit_prefix_mismatch(program, state)? {
                return Err(self.compact_unordered_lookahead_error(position.max(rejected))?);
            }
        }
        Ok(())
    }

    fn compact_unordered_members(
        &mut self,
        name: &str,
        body: &'a Expr,
        call: &'a Expr,
        owner: &mut Option<Current>,
    ) -> Result<Value, ParseError> {
        let Kind::Alternative(members) = &body.kind else {
            return Err(ParseError::Storage("Invalid unordered member list".into()));
        };
        let grammar = self
            .package
            .grammar()
            .ok_or_else(|| ParseError::Storage("Missing unordered member rules".into()))?;
        let program = grammar.parser_prediction.as_ref();
        let mut available = BTreeMap::new();
        let mut required = 0;
        for member in members {
            self.step()?;
            let Kind::Call(member_name) = &member.kind else {
                return Err(ParseError::Storage("Invalid unordered member call".into()));
            };
            let optional = grammar::compact_member_optional(member_name).ok_or_else(|| {
                ParseError::Storage("Missing unordered member cardinality".into())
            })?;
            let member_body = &grammar
                .rules
                .get(member_name)
                .ok_or_else(|| ParseError::Storage("Missing unordered member".into()))?
                .body;
            let (prefix, calls) = grammar::compact_member_prefix(grammar, name, member_body)
                .ok_or_else(|| {
                    ParseError::Storage("Missing unordered member opening token".into())
                })?;
            for _ in 0..calls {
                self.step()?;
            }
            required += usize::from(!optional);
            if available
                .insert(
                    prefix,
                    (member, member_name.as_str(), member_body, optional),
                )
                .is_some()
            {
                return Err(ParseError::Storage(
                    "Duplicate unordered member opening token".into(),
                ));
            }
        }
        // The adjacent prefixes in sorted order share the longest opening
        // with each member. Stop reading as soon as that member is distinct.
        if available.keys().any(|prefix| prefix.len() > 1) {
            let mut shortened = BTreeMap::new();
            let mut rows = available.into_iter().peekable();
            let mut shared_with_previous = 0;
            while let Some((mut prefix, member)) = rows.next() {
                let mut shared_with_next = 0;
                if let Some((next, _)) = rows.peek() {
                    for (left, right) in prefix.iter().zip(next) {
                        self.step()?;
                        if left != right {
                            break;
                        }
                        shared_with_next += 1;
                    }
                }
                prefix.truncate(shared_with_previous.max(shared_with_next) + 1);
                shortened.insert(prefix, member);
                shared_with_previous = shared_with_next;
            }
            available = shortened;
        }
        let checks_used_suffix =
            program.is_some_and(|program| program.compact_unordered_checks_used_suffix(name));
        let mut matched = false;
        // Ordinary selection excludes used members. An end-of-input tie
        // can select one first and fail its eligibility at the group cursor.
        let mut selected_continuations = BTreeMap::new();
        // Disjoint opening tokens select a member immediately. Run the
        // existing member expression for construction and recovery.
        while !available.is_empty() || !selected_continuations.is_empty() {
            self.step()?;
            self.skip_hidden()?;
            let mut position = self.cursor.position;
            let opening = self.prediction_symbol_at(position)?;
            if let Some(program) = program
                && let Some(&(root, Some(end_tie))) = selected_continuations.get(&opening)
                && self
                    .probe_unordered_continuation(
                        program,
                        root,
                        std::iter::once(opening.clone()),
                        position,
                        None,
                    )?
                    .0
                    == Some(end_tie)
            {
                return Err(self.fail("Unordered group member is already selected"));
            }
            let mut prefix = vec![opening.clone()];
            while !available.contains_key(&prefix) {
                let continues = available
                    .range(prefix.clone()..)
                    .next()
                    .is_some_and(|(candidate, _)| candidate.starts_with(&prefix));
                if !continues {
                    if prefix.len() > 1 {
                        let suffix = self.compact_unordered_suffix_matches(name, position + 1)?;
                        if suffix == Some(false)
                            || (suffix.is_none()
                                && (!self.uses_native_v82()
                                    || program.is_some_and(|program| {
                                        program.unordered_checks_exit(name)
                                    })))
                        {
                            return Err(self.compact_unordered_lookahead_error(position)?);
                        }
                    }
                    break;
                }
                self.step()?;
                position = self.visible_token_after(position)?;
                prefix.push(self.prediction_symbol_at(position)?);
            }
            let Some((member, member_name, member_body, optional)) = available.remove(&prefix)
            else {
                if checks_used_suffix
                    && let Some(program) = program
                    && let Some(&(root, _)) = selected_continuations.get(&opening)
                {
                    self.check_unordered_suffix_candidates(
                        name,
                        program,
                        std::iter::once(root),
                        None,
                        false,
                    )?;
                }
                break;
            };
            let committed = if let Some(program) = program
                && let Some((root, end_tie)) = program.unordered_member_continuation(member_name)
            {
                let opening = prefix[0].clone();
                let (selected, last) = self.probe_unordered_continuation(
                    program,
                    root,
                    prefix.into_iter(),
                    position,
                    None,
                )?;
                if selected.is_none() {
                    if self.compact_unordered_suffix_matches(name, last + 1)? == Some(false) {
                        return Err(self.compact_unordered_lookahead_error(last)?);
                    }
                    break;
                }
                if checks_used_suffix || end_tie.is_some() {
                    selected_continuations.insert(opening, (root, end_tie));
                }
                true
            } else {
                false
            };
            if !committed
                && optional
                && let Some((group, opening)) =
                    member_body.prediction_path.as_deref().and_then(|path| {
                        grammar
                            .parser_prediction
                            .as_ref()?
                            .unordered_repeat_opening(path)
                    })
                && !self
                    .unordered_group_follow(group, call.prediction_path.as_deref())?
                    .is_disjoint(opening)
                && self.predict(member_body, "repeat", false)?.is_none()
            {
                // The shared token can start the continuation. Leave the
                // group if the optional member cannot enter its body.
                break;
            }
            self.expr(member, owner)?;
            required -= usize::from(!optional);
            matched = true;
        }
        self.check_unordered_exit(name)?;
        if body.cardinality == '+' && !matched {
            return Err(self.required_repetition_failure());
        }
        if required != 0 {
            return Err(self.fail("Required unordered group member is missing"));
        }
        Ok(Value::Null)
    }
    fn probe_unordered_continuation(
        &mut self,
        program: &grammar::ParserPrediction,
        root: usize,
        mut prefix: impl Iterator<Item = grammar::PredictionSymbol>,
        mut position: usize,
        limit: Option<u32>,
    ) -> Result<(Option<usize>, usize), ParseError> {
        let selected = program.select_unordered_continuation(root, limit, |work| {
            for _ in 0..work {
                self.step()?;
            }
            if let Some(symbol) = prefix.next() {
                return Ok(symbol);
            }
            position = self.visible_token_after(position)?;
            self.prediction_symbol_at(position)
        })?;
        Ok((selected, position))
    }
    fn check_unordered_suffix_candidates(
        &mut self,
        name: &str,
        program: &grammar::ParserPrediction,
        roots: impl IntoIterator<Item = usize>,
        limit: Option<u32>,
        available: bool,
    ) -> Result<(), ParseError> {
        // The shared first token permits leaving at a one-token cutoff.
        // With more lookahead, rule out the suffix before reporting a
        // failed decision at the group cursor.
        if limit == Some(1) {
            return Ok(());
        }
        let start = self.cursor.position;
        let opening = self.prediction_symbol_at(start)?;
        let mut furthest = start;
        for root in roots {
            self.step()?;
            let (selected, last) = self.probe_unordered_continuation(
                program,
                root,
                std::iter::once(opening.clone()),
                start,
                limit,
            )?;
            if available && selected.is_some() {
                return Ok(());
            }
            furthest = furthest.max(last);
        }
        if furthest > start
            && !self.unordered_suffix_prefix_matches(program, name, opening, furthest + 1)?
        {
            return Err(self.compact_unordered_lookahead_error(furthest)?);
        }
        Ok(())
    }

    fn compact_unordered_suffix_matches(
        &mut self,
        name: &str,
        through: usize,
    ) -> Result<Option<bool>, ParseError> {
        let grammar = self
            .package
            .grammar()
            .ok_or_else(|| ParseError::Storage("Missing unordered grammar".into()))?;
        let program = grammar
            .parser_prediction
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing unordered prediction program".into()))?;
        let opening = self.prediction_symbol_at(self.cursor.position)?;
        if !program.compact_unordered_reserves_opening(name, &opening) {
            return Ok(None);
        }
        self.unordered_suffix_prefix_matches(program, name, opening, through)
            .map(Some)
    }
    fn unordered_suffix_prefix_matches(
        &mut self,
        program: &grammar::ParserPrediction,
        name: &str,
        opening: grammar::PredictionSymbol,
        through: usize,
    ) -> Result<bool, ParseError> {
        let grammar = self
            .package
            .grammar()
            .ok_or_else(|| ParseError::Storage("Missing unordered grammar".into()))?;
        let mut position = self.cursor.position;
        let mut symbols = vec![opening];
        while position + 1 < through {
            position = self.visible_token_after(position)?;
            if position >= through {
                break;
            }
            self.step()?;
            symbols.push(self.prediction_symbol_at(position)?);
        }
        let before = self
            .limits
            .steps_per_resource
            .map(|limit| limit.saturating_sub(self.steps));
        let mut remaining = before;
        let matched =
            program.compact_unordered_suffix_matches(name, &grammar.entry, symbols, &mut remaining);
        if let (Some(before), Some(after)) = (before, remaining) {
            self.steps += before - after;
        }
        matched.map_err(ParseError::Budget)
    }
    fn compact_unordered_lookahead_error(
        &mut self,
        position: usize,
    ) -> Result<ParseError, ParseError> {
        // Report the rejected lookahead token. Recovery uses the parser cursor.
        let message = if let Some(document) = self.document.as_mut() {
            document
                .token_message(position, "no viable alternative at input '", "'")
                .map_err(ParseError::Storage)?
        } else if self.uses_native_v82() {
            self.compact_token_message(position, "no viable alternative at input '", "'")
                .ok_or_else(|| ParseError::Storage("Invalid unordered lookahead token".into()))?
        } else {
            "No viable predicted alternative".into()
        };
        Ok(self.fail(message))
    }

    fn compact_branching_unordered(
        &mut self,
        name: &str,
        body: &'a Expr,
        owner: &mut Option<Current>,
    ) -> Result<Value, ParseError> {
        let Kind::Alternative(members) = &body.kind else {
            return Err(ParseError::Storage("Invalid unordered member list".into()));
        };
        let grammar = self
            .package
            .grammar()
            .ok_or_else(|| ParseError::Storage("Missing unordered grammar".into()))?;
        let program = grammar
            .parser_prediction
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing unordered prediction program".into()))?;
        let lexical = grammar
            .lexical_prediction
            .as_ref()
            .ok_or_else(|| ParseError::Storage("Missing lexical prediction program".into()))?;
        let mut available = BTreeSet::new();
        let mut required = BTreeSet::new();
        for (index, member) in members.iter().enumerate() {
            self.step()?;
            let Kind::Call(member_name) = &member.kind else {
                return Err(ParseError::Storage("Invalid unordered member call".into()));
            };
            if grammar::compact_member_optional(member_name) == Some(false) {
                required.insert(index);
            }
            available.insert(index);
        }
        let checks_used_suffix = program.compact_unordered_checks_used_suffix(name);
        let recover = self.document.is_some() || grammar.profile == grammar::Profile::NativeV82;
        while !available.is_empty() || checks_used_suffix {
            self.skip_hidden()?;
            let start = self.cursor.position;
            let mut input = PredictionTokens {
                cursor: self.cursor,
                tokens: &self.tokens,
                policy: self.hidden_policy,
                predicate_policies: Vec::new(),
                lexical,
                retained: self.retained_tokens,
                document: self.document.is_some(),
                furthest: start,
                lookahead_mismatch: None,
                nested: &mut self.nested_decisions.outcomes,
                deferral: 0,
                deferred: Vec::new(),
                read: start,
                stateful: false,
            };
            let before = self
                .limits
                .steps_per_resource
                .map(|limit| limit.saturating_sub(self.steps));
            let mut remaining = before;
            let selected = program.select_compact_branching_member(
                name,
                &available,
                &required,
                (self.depth, recover),
                &mut input,
                &mut remaining,
            );
            let furthest = input.furthest;
            let lookahead_mismatch = input
                .lookahead_mismatch
                .filter(|_| recover && program.unordered_checks_exit(name));
            if let (Some(before), Some(remaining)) = (before, remaining) {
                self.steps += before - remaining;
            }
            let Some(selected) = selected.map_err(ParseError::Budget)? else {
                if let Some(position) = lookahead_mismatch {
                    if (available.len() == members.len() && body.cardinality == '+')
                        || !self.unordered_exit_starts_here(name)?
                    {
                        return Err(self.compact_unordered_lookahead_error(position)?);
                    }
                } else if furthest > start + 1 {
                    if self.compact_unordered_suffix_matches(name, furthest)? != Some(true) {
                        return Err(self.compact_unordered_lookahead_error(furthest - 1)?);
                    }
                } else if checks_used_suffix {
                    let used = members.iter().enumerate().filter_map(|(index, member)| {
                        let Kind::Call(member) = &member.kind else {
                            return None;
                        };
                        if available.contains(&index) {
                            return None;
                        }
                        program
                            .unordered_member_continuation(member)
                            .map(|(root, _)| root)
                    });
                    self.check_unordered_suffix_candidates(
                        name,
                        program,
                        used,
                        program.compact_unordered_lookahead(name),
                        false,
                    )?;
                }
                break;
            };
            let member = members
                .get(selected)
                .ok_or_else(|| ParseError::Storage("Invalid predicted unordered member".into()))?;
            self.expr(member, owner)?;
            available.remove(&selected);
            required.remove(&selected);
        }
        if !required.is_empty()
            && let Some(error) = self.mixed_nullable_membership_failure(name, None, None)?
        {
            return Err(error);
        }
        self.check_unordered_exit(name)?;
        if body.cardinality == '+' && available.len() == members.len() {
            return Err(self.required_repetition_failure());
        }
        if !required.is_empty() {
            return Err(self.fail("Required unordered group member is missing"));
        }
        Ok(Value::Null)
    }
    fn mixed_nullable_membership_failure(
        &mut self,
        name: &str,
        call: Option<&str>,
        rejected: Option<usize>,
    ) -> Result<Option<ParseError>, ParseError> {
        if !self.uses_native_v82() {
            return Ok(None);
        }
        let (group, _) = name
            .rsplit_once(".state.")
            .or_else(|| name.rsplit_once('.'))
            .ok_or_else(|| ParseError::Storage("Missing unordered group name".into()))?;
        let Some(program) = self
            .package
            .grammar()
            .and_then(|grammar| grammar.parser_prediction.as_ref())
            .filter(|program| program.unordered_checks_mixed_nullable_exit(group))
        else {
            return Ok(None);
        };
        if let Some(rejected) = rejected {
            return self.compact_unordered_lookahead_error(rejected).map(Some);
        }
        let position = self.cursor.position;
        let symbol = self.prediction_symbol_at(position)?;
        // A possible caller exit is read before required membership rules
        // it out. The diagnostic range still belongs to the current token.
        let reads_after = if symbol == grammar::PredictionSymbol::End {
            false
        } else if let Some(reads_after) = program.mixed_backtracking_reads_after(group, &symbol) {
            reads_after
        } else {
            self.unordered_group_follow(group, call)?.contains(&symbol)
        };
        let rejected = if reads_after {
            self.visible_token_after(position)?
        } else {
            position
        };
        self.compact_unordered_lookahead_error(rejected).map(Some)
    }
    fn check_unordered_exit(&mut self, name: &str) -> Result<(), ParseError> {
        if (self.document.is_none() && !self.uses_native_v82())
            || !self
                .package
                .grammar()
                .and_then(|grammar| grammar.parser_prediction.as_ref())
                .is_some_and(|program| program.unordered_checks_exit(name))
        {
            return Ok(());
        }
        self.skip_hidden()?;
        if let Some(position) = self.unordered_checked_exit_failure(name, self.cursor.position)? {
            return Err(self.compact_unordered_lookahead_error(position)?);
        }
        Ok(())
    }
    fn unordered_checked_exit_failure(
        &mut self,
        name: &str,
        rejected: usize,
    ) -> Result<Option<usize>, ParseError> {
        let group = name
            .rsplit_once(".state.")
            .or_else(|| name.rsplit_once('.'))
            .map(|(group, _)| group)
            .ok_or_else(|| ParseError::Storage("Missing unordered group name".into()))?;
        let program = self
            .package
            .grammar()
            .and_then(|grammar| grammar.parser_prediction.as_ref())
            .ok_or_else(|| ParseError::Storage("Missing unordered prediction program".into()))?;
        if self.cursor.position >= self.tokens.len() {
            return Ok((program.unordered_checks_nullable_exit(name)
                && !program
                    .mixed_backtracking_starts_caller(group, &grammar::PredictionSymbol::End)
                && !self
                    .unordered_group_follow(group, None)?
                    .contains(&grammar::PredictionSymbol::End))
            .then_some(rejected));
        }
        let Some(state) = program.unordered_checked_exit_prefix(group) else {
            return Ok((!self.unordered_exit_starts_here(name)?).then_some(rejected));
        };
        Ok(self
            .unordered_exit_prefix_mismatch(program, state)?
            .map(|at| rejected.max(at)))
    }
    fn unordered_exit_prefix_mismatch(
        &mut self,
        program: &grammar::ParserPrediction,
        mut state: usize,
    ) -> Result<Option<usize>, ParseError> {
        let mut at = self.cursor.position;
        loop {
            let token = self.prediction_symbol_at(at)?;
            let before = self
                .limits
                .steps_per_resource
                .map(|limit| limit.saturating_sub(self.steps));
            let mut remaining = before;
            let transition = program.unordered_checked_exit_step(state, &token, &mut remaining);
            if let (Some(before), Some(after)) = (before, remaining) {
                self.steps += before - after;
            }
            let Some((next, accepts)) = transition.map_err(ParseError::Budget)? else {
                return Ok(Some(at));
            };
            if accepts {
                return Ok(None);
            }
            state = next;
            at = self.visible_token_after(at)?;
        }
    }
    fn unordered_exit_starts_here(&mut self, name: &str) -> Result<bool, ParseError> {
        let opening = self.prediction_symbol_at(self.cursor.position)?;
        // At end of input the caller still owns diagnostics for its
        // remaining syntax after an otherwise complete group.
        if opening != grammar::PredictionSymbol::End {
            let (group, _) = name
                .rsplit_once(".state.")
                .or_else(|| name.rsplit_once('.'))
                .ok_or_else(|| ParseError::Storage("Missing unordered group name".into()))?;
            // This generated loop can exit on the opening of any of its
            // callers. The actual caller checks its own remaining syntax.
            if self
                .package
                .grammar()
                .and_then(|grammar| grammar.parser_prediction.as_ref())
                .is_some_and(|program| program.mixed_backtracking_starts_caller(group, &opening))
            {
                return Ok(true);
            }
            return Ok(self.unordered_group_follow(group, None)?.contains(&opening));
        }
        Ok(true)
    }
    fn uses_native_v82(&self) -> bool {
        self.package
            .grammar()
            .is_some_and(|grammar| grammar.profile == grammar::Profile::NativeV82)
    }
    fn assignment_operand(&mut self, mut value: &'a Expr) -> Result<&'a Expr, ParseError> {
        if !self.uses_native_v82() {
            return Ok(value);
        }
        // Select the operand before creating its owner or admitting a feature write.
        while value.cardinality == '1' {
            value = match &value.kind {
                Kind::Sequence(items) if items.len() == 1 => {
                    self.step()?;
                    &items[0]
                }
                Kind::Alternative(items)
                    if !items.is_empty() && value.prediction_path.is_some() =>
                {
                    self.step()?;
                    self.predicted_alternative(value, items)?
                }
                _ => break,
            };
        }
        Ok(value)
    }
    fn validate_generic_assignment(
        &self,
        owner: usize,
        feature: &str,
        many: bool,
        value: Option<&Value>,
    ) -> Result<(), ParseError> {
        if !self.generic_fragment {
            return Ok(());
        }
        let schema = self.package.schema();
        let class = self
            .store
            .class(&self.identity(owner))
            .map_err(ParseError::Storage)?
            .ok_or_else(|| ParseError::Storage("Missing parser owner".into()))?;
        let fields = schema.features(&class).map_err(ParseError::Storage)?;
        let field = fields
            .get(feature)
            .ok_or_else(|| ParseError::Storage(format!("Unknown feature {class}.{feature}")))?;
        if many != (field.upper != 1) {
            return Err(ParseError::Storage(format!(
                "Assignment multiplicity mismatch: {class}.{feature}"
            )));
        }
        if let Some(value) = value {
            if field.reference {
                let target = value
                    .as_str()
                    .ok_or_else(|| ParseError::Storage("Reference must be an identity".into()))?;
                let target_class = self
                    .store
                    .class(target)
                    .map_err(ParseError::Storage)?
                    .ok_or_else(|| ParseError::Storage("Missing reference target".into()))?;
                if !schema
                    .reference_conforms(&class, feature, &target_class)
                    .map_err(ParseError::Storage)?
                {
                    return Err(ParseError::Storage(format!(
                        "Reference type mismatch: {class}.{feature}"
                    )));
                }
            } else if !value.is_null() {
                schema
                    .validate_runtime_attribute(&class, field, value, self.conversions)
                    .map_err(ParseError::Storage)?;
            }
        } else if !field.reference {
            return Err(ParseError::Storage(format!(
                "Cross-reference requires a reference feature: {class}.{feature}"
            )));
        }
        Ok(())
    }
    fn assignment_undo(
        &mut self,
        owner: usize,
        field: &'a str,
        many: bool,
    ) -> Result<Option<usize>, ParseError> {
        let id = self.identity(owner);
        // Legacy grammars retain their existing per-assignment cost. New classes
        // cache effective unsettable names once, including inherited references.
        if !self.unsettable.is_empty() {
            let class = self
                .store
                .class(&id)
                .map_err(ParseError::Storage)?
                .ok_or_else(|| ParseError::Storage("Missing parser owner".into()))?;
            if self
                .unsettable
                .get(&class)
                .is_some_and(|fields| fields.contains(field))
            {
                let mut previous = None;
                self.store
                    .inspect(&id, &mut |object| {
                        let state = object
                            .assignment_state()
                            .ok_or("Missing parser assignment state")?;
                        if !state.explicitly_set(field) {
                            previous = Some(state.clone());
                        }
                        Ok(())
                    })
                    .map_err(ParseError::Storage)?;
                if let Some(previous) = previous {
                    let next = previous
                        .with_assignment(field, true)
                        .map_err(ParseError::Storage)?;
                    self.store
                        .set_assignment_state(&id, Some(next))
                        .map_err(ParseError::Storage)?;
                }
            }
        }
        if many
            && let Some(length) = self
                .store
                .value_len(&id, field)
                .map_err(ParseError::Storage)?
        {
            return Ok(Some(length));
        }
        let unresolved = self.scalar_pending.get(&(owner, field)).copied();
        self.undo.push(Undo::Scalar {
            owner,
            field,
            unresolved,
        });
        Ok(many.then_some(0))
    }
}

fn builtin_datatype_return(
    rule: &grammar::Rule,
) -> Option<intersect_model::definitions::scalars::Builtin> {
    use grammar::Datatype;
    use intersect_model::definitions::scalars::Builtin;

    Some(match rule.datatype? {
        Datatype::EString => Builtin::EString,
        Datatype::EInt => Builtin::EInt,
        Datatype::EBoolean => Builtin::EBoolean,
        Datatype::EDouble => Builtin::EDouble,
        Datatype::Builtin(builtin) => builtin,
        _ => return None,
    })
}
pub fn keywords(package: &Package) -> Vec<String> {
    package
        .grammar
        .as_ref()
        .map_or_else(Vec::new, grammar::Grammar::keywords)
}

/// Evaluate without model-size or execution-step ceilings.
/// Recursive nesting remains bounded. Use `evaluate_with_limits` for host budgets.
pub fn evaluate(package: &Package, sources: &[Source]) -> Evaluation {
    evaluate_with_limits(package, sources, EvaluationLimits::native())
}

/// Byte cover of a successful scalar token or datatype-rule assignment in
/// the parsed source. The parser does not report inserted or empty matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthoredAssignmentRange {
    pub owner: String,
    pub feature: String,
    pub start: usize,
    pub end: usize,
}

/// Evaluation metadata without materializing the stored model.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StoredEvaluation {
    pub diagnostics: Vec<Diagnostic>,
    pub references: Vec<Reference>,
    /// Active occurrences from construction-only parsing and unresolved occurrences
    /// that require a computed setting or an exact code-unit spelling.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved_references: Vec<UnresolvedReference>,
    pub derived: BTreeMap<String, BTreeMap<String, Value>>,
}

/// Language-neutral source occurrence without a resolved target.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnresolvedReference {
    pub owner: String,
    pub feature: String,
    pub spelling: String,
    /// Exact converted name when its units cannot be represented in `spelling`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact_spelling: Option<Value>,
    pub target_class: String,
    pub uri: String,
    pub start: usize,
    pub end: usize,
    /// Stored proxy index, or zero-based authored ordinal for a computed append.
    pub index: Option<usize>,
    /// A source observation. Applying the write still requires a checked setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computed: Option<setting::ReferenceAssignment>,
    /// Conversion failure recorded before a linker is asked to resolve a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_error: Option<String>,
}

impl From<&Pending> for UnresolvedReference {
    fn from(reference: &Pending) -> Self {
        Self {
            owner: reference.owner.to_string(),
            feature: reference.field.to_string(),
            spelling: reference.spelling.clone(),
            exact_spelling: reference.exact_spelling.as_deref().cloned(),
            target_class: reference.target.to_string(),
            uri: reference.uri.to_string(),
            start: reference.start,
            end: reference.end,
            index: reference.index,
            computed: reference.computed,
            conversion_error: reference.conversion_error.clone(),
        }
    }
}

/// A live, compact model and its evaluation metadata. Creating this result does
/// not materialize the owned compatibility model or retain source text/tokens.
pub struct EvaluatedStore {
    pub store: FrozenStore,
    pub evaluation: StoredEvaluation,
}

/// Evaluate into an owned compact store, retaining successfully parsed resources
/// when another resource has diagnostics. Use `evaluate_into` when any diagnostic
/// must instead roll back an entire replacement of an existing model.
pub fn evaluate_stored(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
) -> Result<EvaluatedStore, String> {
    evaluate_stored_context(
        package,
        sources,
        limits,
        None,
        None,
        &query::PackageDerived(package),
        None,
    )
}
/// Evaluate the default entry into a compact store using a host-selected rule
/// converter. Converted values still pass through the registered datatype
/// provider. Document snapshots and syntax recovery are available through
/// [`document::DocumentLanguage`].
pub fn evaluate_stored_with_string_rules(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    string_rules: &dyn draft::StringRuleConversion,
) -> Result<EvaluatedStore, String> {
    evaluate_stored_context(
        package,
        sources,
        limits,
        conversions,
        None,
        &query::PackageDerived(package),
        Some(string_rules),
    )
}
/// Evaluate with explicitly selected source-bound computed setters. Unresolved
/// references are linked and strictly validated before a result is published.
pub fn evaluate_stored_with_settings(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    settings: &setting::TextSettings<'_>,
) -> Result<EvaluatedStore, String> {
    evaluate_stored_context(
        package,
        sources,
        limits,
        None,
        Some(settings),
        &query::PackageDerived(package),
        None,
    )
}
/// Evaluate using an explicitly installed language-owned name candidate policy.
/// The shared linker still checks target classes/reference conformance, emits the
/// original unresolved/ambiguous diagnostics and resolves through the same store.
/// The caller owns one logical work budget for the complete linking pass.
pub fn evaluate_stored_with_linking_context(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    derived: &dyn query::DerivedValues,
    linking: &mut linking::LinkingContext<'_>,
) -> Result<EvaluatedStore, String> {
    let mut store = new_evaluation_store(package)?;
    let evaluation = storage::atomic(&mut store, |store| {
        evaluate_staged_with_linking(
            package,
            sources,
            Invocation::resource(limits),
            store,
            conversions,
            settings,
            derived,
            Some(linking),
            None,
        )
    })?;
    Ok(EvaluatedStore { store, evaluation })
}

fn evaluate_stored_context(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    derived: &dyn query::DerivedValues,
    string_rules: Option<&dyn draft::StringRuleConversion>,
) -> Result<EvaluatedStore, String> {
    let mut store = new_evaluation_store(package)?;
    let evaluation = storage::atomic(&mut store, |store| {
        evaluate_staged_with_linking(
            package,
            sources,
            Invocation::resource(limits),
            store,
            conversions,
            settings,
            derived,
            None,
            string_rules,
        )
    })?;
    Ok(EvaluatedStore { store, evaluation })
}

fn new_evaluation_store(package: &Package) -> Result<FrozenStore, String> {
    new_evaluation_store_definition(crate::package::TextPackageView::from_package(package))
}
fn new_evaluation_store_definition(
    package: crate::package::TextPackageView<'_>,
) -> Result<FrozenStore, String> {
    let metamodel = Metamodel::freeze(package.schema).map_err(|error| error.to_string())?;
    Ok(FrozenStore::with_index_policy(
        std::sync::Arc::new(metamodel),
        evaluation_index_policy_definition(package),
    ))
}

#[cfg(test)]
fn evaluation_index_policy(package: &Package) -> storage::IndexPolicy {
    evaluation_index_policy_definition(crate::package::TextPackageView::from_package(package))
}
fn evaluation_index_policy_definition(
    package: crate::package::TextPackageView<'_>,
) -> storage::IndexPolicy {
    // Unique-name linking, incoming-edge semantics and reciprocal validation
    // require repeated lookups. Index opposite endpoints too: checking each
    // child's membership in an unindexed parent collection would be quadratic.
    // NativeV82 also tests unique scalar membership at every append.
    let unique_scalar_appends = package
        .grammar
        .is_some_and(|grammar| grammar.profile == grammar::Profile::NativeV82);
    let indexed_features = std::iter::once("name".to_owned())
        .chain(
            package
                .semantics
                .derived
                .iter()
                .filter_map(|rule| match &rule.expression {
                    Expression::NoIncoming { feature, .. } => Some(feature.clone()),
                    Expression::Count { .. }
                    | Expression::Stored { .. }
                    | Expression::External { .. }
                    | Expression::Source { .. } => None,
                }),
        )
        .chain(
            package
                .semantics
                .validations
                .iter()
                .map(|rule| rule.feature.clone()),
        )
        .chain(
            package
                .schema
                .classes
                .values()
                .flat_map(|class| class.features.values())
                .filter_map(|field| field.opposite.as_deref())
                .filter_map(|opposite| opposite.split_once('/'))
                .map(|(_, feature)| feature.to_owned()),
        )
        .chain(
            package
                .schema
                .classes
                .values()
                .flat_map(|class| class.features.values())
                .filter(|field| {
                    unique_scalar_appends
                        && !field.reference
                        && !field.derived
                        && field.upper != 1
                        && field.unique
                })
                .map(|field| field.name.clone()),
        );
    storage::IndexPolicy::selected(indexed_features)
}

pub fn evaluate_with_limits(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
) -> Evaluation {
    evaluate_context(
        package,
        sources,
        limits,
        None,
        &query::PackageDerived(package),
    )
}
/// Evaluate text and model semantics using an explicit shared derived provider.
pub fn evaluate_with_provider(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    derived: &dyn query::DerivedValues,
) -> Evaluation {
    evaluate_context(package, sources, limits, None, derived)
}

pub fn evaluate_with_conversions(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    conversions: &intersect_model::definitions::conversion::ConversionRegistry<'_>,
) -> Evaluation {
    evaluate_context(
        package,
        sources,
        limits,
        Some(conversions),
        &query::PackageDerived(package),
    )
}
fn evaluate_context(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    derived: &dyn query::DerivedValues,
) -> Evaluation {
    evaluate_with_context(package, sources, limits, conversions, None, derived)
}
/// Evaluate the default resource entry with explicit conversions, source-bound
/// setters and derived reads. The original default-entry diagnostics and partial
/// resource semantics are shared with the context-free evaluation APIs.
pub fn evaluate_with_context(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    derived: &dyn query::DerivedValues,
) -> Evaluation {
    match evaluate_stored_context(
        package,
        sources,
        limits,
        conversions,
        settings,
        derived,
        None,
    )
    .and_then(|result| Ok((result.evaluation, result.store.into_model()?)))
    {
        Ok((result, model)) => Evaluation {
            model,
            diagnostics: result.diagnostics,
            references: result.references,
            derived: result.derived,
        },
        Err(error) => Evaluation {
            model: Model::default(),
            diagnostics: vec![Diagnostic::new("model", 0, 0, error)],
            references: vec![],
            derived: BTreeMap::new(),
        },
    }
}

/// Atomically replace a model from source. Syntax, linking, structural and
/// semantic diagnostics roll back the entire import, retaining the previous
/// model and its indexes. Storage failures abort; failures encountered during
/// validation or opposite reconciliation may be attached as diagnostics.
/// Resource parsers construct directly into shared store savepoints. A compact
/// parser journal tracks pending references; current-resource tokens remain in memory.
/// Ok returns metadata for the attempted import, including when diagnostics
/// reject it. Only an empty diagnostics list means the replacement committed;
/// references and derived values from a rejected attempt do not describe the
/// retained store.
pub fn evaluate_into(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    store: &mut impl ModelStore,
) -> Result<StoredEvaluation, String> {
    evaluate_into_context(package, sources, limits, store, None)
}
pub fn evaluate_into_with_conversions(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    store: &mut impl ModelStore,
    conversions: &intersect_model::definitions::conversion::ConversionRegistry<'_>,
) -> Result<StoredEvaluation, String> {
    evaluate_into_context(package, sources, limits, store, Some(conversions))
}
fn evaluate_into_context(
    package: &Package,
    sources: &[Source],
    limits: EvaluationLimits,
    store: &mut impl ModelStore,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<StoredEvaluation, String> {
    let mut result = StoredEvaluation::default();
    let mut rejected = false;
    let outcome = storage::atomic(store, |store| {
        storage::bind_schema(store, &package.schema)?;
        let mut after = None;
        loop {
            let page = store.id_page(after, 128)?;
            if page.is_empty() {
                break;
            }
            for (cursor, id) in page {
                after = Some(cursor);
                store.remove(&id)?;
            }
        }
        for uri in store.resource_records()?.keys() {
            store.remove_resource_record(uri)?;
        }
        result = evaluate_staged(
            package,
            sources,
            Invocation::resource(limits),
            store,
            conversions,
            None,
            &query::PackageDerived(package),
        )?;
        if !result.diagnostics.is_empty() {
            rejected = true;
            return Err("Import rejected by diagnostics".into());
        }
        Ok(())
    });
    match outcome {
        Ok(()) => Ok(result),
        Err(error) if rejected && error == "Import rejected by diagnostics" => Ok(result),
        Err(error) => Err(error),
    }
}

struct Invocation<'entry, 'values> {
    documents: Option<document::Request<'values>>,
    limits: EvaluationLimits,
    entry: Option<&'entry str>,
    values: Option<&'values mut BTreeMap<String, entry::EntryValue>>,
}
impl Invocation<'static, 'static> {
    fn resource(limits: EvaluationLimits) -> Self {
        Self {
            limits,
            entry: None,
            values: None,
            documents: None,
        }
    }
}
fn evaluate_staged(
    package: &Package,
    sources: &[Source],
    invocation: Invocation<'_, '_>,
    store: &mut impl ModelStore,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    derived: &dyn query::DerivedValues,
) -> Result<StoredEvaluation, String> {
    evaluate_staged_with_linking(
        package,
        sources,
        invocation,
        store,
        conversions,
        settings,
        derived,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)] // Keep transient linking separate from existing resident invocation/parser layouts.
fn evaluate_staged_with_linking(
    package: &Package,
    sources: &[Source],
    invocation: Invocation<'_, '_>,
    store: &mut impl ModelStore,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    derived: &dyn query::DerivedValues,
    linking: Option<&mut linking::LinkingContext<'_>>,
    string_rules: Option<&dyn draft::StringRuleConversion>,
) -> Result<StoredEvaluation, String> {
    if let Some(provider) = string_rules {
        return evaluate_staged_with_parse_context(
            crate::package::TextPackageView::from_package(package),
            sources,
            invocation,
            store,
            conversions,
            settings,
            derived,
            linking,
            &draft::OrdinaryStringRules { package, provider },
            &mut resource_accounting::NoResourceAccounting,
        );
    }
    evaluate_staged_with_parse_context(
        crate::package::TextPackageView::from_package(package),
        sources,
        invocation,
        store,
        conversions,
        settings,
        derived,
        linking,
        package,
        &mut resource_accounting::NoResourceAccounting,
    )
}
#[allow(clippy::too_many_arguments)]
fn evaluate_staged_with_parse_context<
    S: ModelStore,
    C: draft::ParseContext<S>,
    A: resource_accounting::ResourceAccounting,
>(
    package: crate::package::TextPackageView<'_>,
    sources: &[Source],
    mut invocation: Invocation<'_, '_>,
    store: &mut S,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    derived: &dyn query::DerivedValues,
    mut linking: Option<&mut linking::LinkingContext<'_>>,
    parse_context: &C,
    accounting: &mut A,
) -> Result<StoredEvaluation, String> {
    crate::rcore_scopes::validate_retained_scope_bindings_for_definition(package)?;
    if let Some(context) = linking.as_deref_mut() {
        if !package.semantics.scope_bindings.is_empty() {
            context
                .resolver
                .rcore_scopes()
                .ok_or("Source-authored Rcore scopes require their compiled scope context")?
                .validate_definition(package)?;
        }
        context.resolver.validate_definition(package)?;
        if let Some(scope) = context.resolver.xtext_resource_scope() {
            scope.validate_definition(package)?;
        }
    } else if !package.semantics.scope_bindings.is_empty() {
        return Err("Source-authored Rcore scopes require an installed Rcore scope context".into());
    }
    let limits = invocation.limits;
    let initializers = if package.semantics.initializers.is_empty() {
        None
    } else {
        Some(initialization::PackageInitializers::with_model_definition(
            package.model_definition(),
            package
                .compilation
                .ok_or("Missing retained initializer compilation inputs")?
                .bundle,
        )?)
    };
    let mut output = StoredEvaluation::default();
    let Some(grammar) = package.grammar.as_ref() else {
        output.diagnostics.push(Diagnostic::new(
            "model",
            0,
            0,
            "Ecore-only package has no text grammar; construct instances through the model API",
        ));
        return Ok(output);
    };
    let selected_entry = invocation.entry.unwrap_or(&grammar.entry);
    if invocation.entry.is_none() && grammar.parameterized_rules.contains(selected_entry) {
        for source in sources {
            output.diagnostics.push(Diagnostic::new(
                &source.uri,
                0,
                0,
                "Named parameterized rule has no no-argument parser entry",
            ));
        }
        return Ok(output);
    }
    if let Some(selected) = settings {
        if !selected.belongs_to_definition(package) {
            return Err("Text providers belong to another package".into());
        }
    } else if !grammar.computed_settings.is_empty() {
        return Err("Text computed-setting providers are not installed".into());
    }

    storage::bind_schema(store, package.schema)?;
    store.configure_schema(package.schema)?;
    let input_exceeded = limits.input_bytes.is_some_and(|limit| {
        sources
            .iter()
            .try_fold(0usize, |total, s| total.checked_add(s.text.len()))
            .is_none_or(|total| total > limit)
    });
    if limits.resources.is_some_and(|limit| sources.len() > limit) || input_exceeded {
        output.diagnostics.push(Diagnostic::new(
            "model",
            0,
            0,
            "Model resource budget exceeded",
        ));
        return Ok(output);
    }
    let reuse_link_metadata = linking.is_none()
        && invocation.documents.is_none()
        && conversions.is_none()
        && settings.is_none()
        && initializers.is_none()
        && accounting.reuse_link_metadata();
    let parsed = parse_resources_accounted(
        parse_context,
        sources,
        store,
        limits,
        &mut invocation,
        initializers.as_ref(),
        conversions,
        settings,
        selected_entry,
        &mut output,
        None,
        accounting,
    )?;
    let syntax_clean = output.diagnostics.is_empty();
    let mut occurrences = linking::link_pending(
        package.schema,
        parsed.pending,
        store,
        &mut linking::LegacyPending::new(linking, sources, grammar.profile, package.schema),
        &mut output,
        linking::PendingLinkOptions {
            reuse_metadata: reuse_link_metadata,
            preserve_occurrences: grammar.profile == grammar::Profile::NativeV82,
        },
        settings.map(|settings| linking::ComputedReferences {
            settings,
            conversions,
            budgets: parsed.setting_budgets,
        }),
    )?;
    for write in parsed.containment_views {
        occurrences.record_reference_view(
            write.owner,
            write.feature,
            write.index,
            write.target,
            write.raw,
        );
    }
    let link_failed = syntax_clean && !output.diagnostics.is_empty();
    reconcile_stored_opposites(store, package.schema, grammar.profile, &mut output)?;
    if output.diagnostics.is_empty() {
        let validation = storage::validate_with_resolved_occurrences(
            store,
            package.schema,
            conversions,
            &occurrences,
        );
        if let Err(error) = validation {
            // Model's validator owns acceptance. A failed count or reciprocal
            // check still permits observation of the other supported issues.
            if grammar.profile == grammar::Profile::NativeV82
                && (error.starts_with(MULTIPLICITY_DIAGNOSTIC)
                    || error.starts_with(RECIPROCAL_DIAGNOSTIC))
                && let Ok(issues) = structural_diagnostics(store, package.schema)
                && issues.iter().any(|issue| issue.message == error)
            {
                output.diagnostics.extend(issues);
            } else {
                output.diagnostics.push(Diagnostic::new(
                    sources.first().map_or("model", |s| &s.uri),
                    0,
                    1,
                    error,
                ));
            }
        } else {
            intersect_model::model_rules::apply_model_with_provider(
                package.model_definition(),
                store,
                &mut output.derived,
                &mut output.diagnostics,
                derived,
            )?;
        }
    } else if grammar.profile == grammar::Profile::NativeV82
        && link_failed
        && let Ok(issues) = structural_diagnostics(store, package.schema)
    {
        output.diagnostics.extend(issues);
    }
    attach_source_correspondence(store, sources, &parsed.resources, &output.diagnostics)?;
    Ok(output)
}

const MULTIPLICITY_DIAGNOSTIC: &str = "Multiplicity violation: ";
const RECIPROCAL_DIAGNOSTIC: &str = "Missing reciprocal opposite ";

fn structural_diagnostics(
    store: &dyn ModelRead,
    schema: &intersect_model::definitions::schema::Schema,
) -> Result<Vec<Diagnostic>, String> {
    use intersect_model::definitions::schema::{FeatureIndex, FeatureLookup};

    let features = FeatureIndex::new(schema);
    let mut diagnostics = Vec::new();
    storage::visit_views(store, |object| {
        let class = object.class();
        let fields = features.feature_map(class)?;
        for field in fields.fields().values().filter(|field| !field.derived) {
            let mut report = |message| {
                diagnostics.push(Diagnostic::new(
                    object.resource(),
                    object.start(),
                    object.end(),
                    message,
                ));
            };
            let value = object.value(&field.name);
            let count = value
                .filter(|value| !value.is_null())
                .map_or(0, |value| value.collection().map_or(1, |items| items.len()));
            if count < field.lower || (field.upper >= 0 && count > field.upper as usize) {
                report(format!("{MULTIPLICITY_DIAGNOSTIC}{class}.{}", field.name));
            }
            if let (Some(opposite), Some(value)) = (field.opposite.as_deref(), value) {
                let (_, inverse) = opposite.split_once('/').ok_or("Invalid opposite")?;
                let owner = Value::String(object.id().to_owned());
                let mut check = |value: storage::ValueView<'_>| -> Result<(), String> {
                    if let Some(target) = value.as_str().filter(|id| !id.starts_with('?'))
                        && !store.matches(target, Query::Value(inverse, &owner))?
                    {
                        report(format!("{RECIPROCAL_DIAGNOSTIC}{opposite}"));
                    }
                    Ok(())
                };
                if let Some(items) = value.collection() {
                    for item in items.iter() {
                        check(item)?;
                    }
                } else {
                    check(value)?;
                }
            }
        }
        Ok(())
    })?;
    Ok(diagnostics)
}

/// Recompute derived values through the shared storage evaluator and append
/// semantic diagnostics to the existing list. Use a fresh diagnostics list when
/// recomputing after edits to avoid retaining diagnostics from an earlier pass.
pub fn apply_semantics(package: &Package, result: &mut Evaluation) {
    apply_semantics_with_provider(package, result, &query::PackageDerived(package));
}

/// Recompute model semantics with an explicitly installed derived provider.
pub fn apply_semantics_with_provider<'a>(
    package: impl Into<intersect_model::definitions::model_definition::ModelDefinitionView<'a>>,
    result: &mut Evaluation,
    derived: &dyn query::DerivedValues,
) {
    let package = package.into();
    let mut metadata = StoredEvaluation::default();
    let outcome = storage::ModelView::new(&result.model).and_then(|view| {
        apply_stored_semantics_with_provider(package, &view, &mut metadata, derived)
    });
    result.derived = metadata.derived;
    result.diagnostics.extend(metadata.diagnostics);
    if let Err(error) = outcome {
        result
            .diagnostics
            .push(Diagnostic::new("model", 0, 0, error));
    }
}

/// Recompute derived values and append semantic diagnostics. The caller owns
/// diagnostic provenance: pass fresh metadata for an independent rerun instead
/// of accumulating obsolete findings. Shared model-rule services own execution;
/// stores supply generic indexed reads.
pub fn apply_stored_semantics(
    package: &Package,
    store: &impl ModelRead,
    result: &mut StoredEvaluation,
) -> Result<(), String> {
    apply_stored_semantics_with_provider(package, store, result, &query::PackageDerived(package))
}

pub fn apply_stored_semantics_with_provider<'a>(
    package: impl Into<intersect_model::definitions::model_definition::ModelDefinitionView<'a>>,
    store: &impl ModelRead,
    result: &mut StoredEvaluation,
    derived: &dyn query::DerivedValues,
) -> Result<(), String> {
    intersect_model::model_rules::apply_with_provider(
        package,
        store,
        &mut result.derived,
        &mut result.diagnostics,
        derived,
    )
}

#[allow(clippy::too_many_arguments)] // Exact shared stage; keep resident invocation and Machine holders unchanged.
#[cfg(test)]
fn parse_resources<'sources, S: ModelStore, C: draft::ParseContext<S>>(
    package: &C,
    sources: &'sources [Source],
    store: &mut S,
    limits: EvaluationLimits,
    invocation: &mut Invocation<'_, '_>,
    initializers: Option<&initialization::PackageInitializers>,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    selected_entry: &str,
    output: &mut StoredEvaluation,
    work: Option<&mut usize>,
) -> Result<ParsedResources<'sources>, String> {
    parse_resources_accounted(
        package,
        sources,
        store,
        limits,
        invocation,
        initializers,
        conversions,
        settings,
        selected_entry,
        output,
        work,
        &mut resource_accounting::NoResourceAccounting,
    )
}

#[derive(Default)]
struct ParsedResources<'a> {
    assignment_ranges: Vec<AuthoredAssignmentRange>,
    containment_views: Vec<ContainmentWrite>,
    pending: Vec<Pending>,
    resources: BTreeSet<&'a str>,
    setting_budgets: BTreeMap<&'a str, query::QueryBudget>,
}

#[allow(clippy::too_many_arguments)] // Exact shared stage; keep resident invocation and Machine holders unchanged.
fn parse_resources_accounted<
    'sources,
    S: ModelStore,
    C: draft::ParseContext<S>,
    A: resource_accounting::ResourceAccounting,
>(
    package: &C,
    sources: &'sources [Source],
    store: &mut S,
    limits: EvaluationLimits,
    invocation: &mut Invocation<'_, '_>,
    initializers: Option<&initialization::PackageInitializers>,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    settings: Option<&setting::TextSettings<'_>>,
    selected_entry: &str,
    output: &mut StoredEvaluation,
    mut work: Option<&mut usize>,
    accounting: &mut A,
) -> Result<ParsedResources<'sources>, String> {
    let grammar = package.grammar().ok_or("Missing parser grammar")?;
    if !C::LIVE_CALLERS
        && grammar
            .parser_prediction
            .as_ref()
            .is_some_and(|program| program.requires_runtime_capability())
    {
        return Err("Parser program requires its typed bounded live runtime capability".into());
    }
    // Language-wide tables: kept by the context when it can, else built here.
    let built;
    let tables = match package.parse_tables() {
        Some(tables) => tables,
        None => {
            built = ParseTables::build(package.schema(), grammar)?;
            &built
        }
    };
    let (keywords, punctuation, unsettable, lexical_types) = (
        &tables.keywords,
        &tables.punctuation,
        &tables.unsettable,
        &tables.lexical_types,
    );
    let can_replace_containment = grammar.profile == grammar::Profile::NativeV82
        && package.schema().classes.values().any(|class| {
            class
                .features
                .values()
                .any(|field| field.containment && field.upper == 1)
        });
    let datatype_entry = grammar
        .rules
        .get(selected_entry)
        .is_some_and(|rule| rule.datatype.is_some());
    let has_datatype_rules = grammar.rules.values().any(|rule| rule.datatype.is_some());
    let has_unit_keywords = grammar
        .lexical_prediction
        .as_ref()
        .is_some_and(grammar::LexerPrediction::has_unit_keywords);
    let mut seen = std::collections::BTreeSet::new();
    let mut parsed_resources = ParsedResources::default();
    for source in sources {
        if !seen.insert(&source.uri) {
            output
                .diagnostics
                .push(Diagnostic::new(&source.uri, 0, 0, "Duplicate resource URI"));
            continue;
        }
        let limits = accounting.begin(limits);
        let mut resource_work = 0;
        let parsed_resource = (|| -> Result<(), String> {
            // Exact remaining-resource view, followed by unconditional debit
            // transfer. This is a ledger bridge, not a new allowance.
            let mut lexical_work = limits.steps_per_resource;
            let mut association_work =
                intersect_model::core::query::QueryBudget::new(lexical_work.unwrap_or(usize::MAX));
            let associated = package.source_resource(source, &mut association_work);
            if let Some(remaining) = lexical_work.as_mut() {
                *remaining = remaining
                    .checked_sub(association_work.reads)
                    .ok_or("Source/resource work exceeded its original allowance")?;
            }
            resource_work = association_work.reads;
            let associated = associated?;
            let resource = associated.map_or(source.uri.as_str(), |row| row.resource_uri());
            intersect_model::core::resources::create_resource(store, resource)?;
            let mut capture = invocation
                .documents
                .as_ref()
                .map(|request| match associated {
                    Some(row) => request.capture_associated(source, row),
                    None => request.capture(source),
                })
                .transpose()?;
            // Terminals can end between the two UTF-16 units of a supplementary
            // scalar even when parsing performs no datatype conversion.
            let split_tokens = grammar.profile == grammar::Profile::NativeV82
                && (has_unit_keywords || source.text.bytes().any(|byte| byte >= 0xf0));
            let lowercase_input = package.lowercase_lexer_input(grammar);
            let mut unit_positions = None;
            let mut lexical_diagnostics = Vec::new();
            let lexed = if capture.is_some() || split_tokens || lowercase_input {
                let compact_recovery =
                    capture.is_none() && grammar.profile == grammar::Profile::NativeV82;
                let diagnostics = compact_recovery.then_some(&mut lexical_diagnostics);
                let prediction = grammar
                    .lexical_prediction
                    .as_ref()
                    .ok_or("Missing document lexical program")?;
                let lexical = if lowercase_input {
                    grammar::lex_document_lowercase(
                        &source.text,
                        limits.tokens_per_resource,
                        &grammar.terminals,
                        prediction,
                        grammar.profile == grammar::Profile::NativeV82,
                        diagnostics,
                        &mut lexical_work,
                    )
                } else {
                    match package.lexical_initial() {
                        Some(prepared) => grammar::lex_document_with_prepared_initial(
                            &source.text,
                            limits.tokens_per_resource,
                            &grammar.terminals,
                            prediction,
                            prepared,
                            diagnostics,
                            &mut lexical_work,
                        ),
                        None => grammar::lex_document(
                            &source.text,
                            limits.tokens_per_resource,
                            &grammar.terminals,
                            prediction,
                            grammar.profile == grammar::Profile::NativeV82,
                            diagnostics,
                            &mut lexical_work,
                        ),
                    }
                };
                lexical.map_err(|(at, error)| (at..at + 1, error)).and_then(
                    |(tokens, issues, ranges)| {
                        if let Some(capture) = capture.as_mut() {
                            capture
                                .lexical_issues(issues, ranges)
                                .map_err(|e| (0..1, e))?;
                        } else if let Some(issue) = issues.first() {
                            let token = &tokens[issue.token];
                            return Err((
                                token.start..token.start + 1,
                                "No viable lexical alternative".into(),
                            ));
                        } else {
                            unit_positions =
                                Some(ranges.into_iter().map(|range| range.utf16_start).collect());
                        }
                        Ok(tokens)
                    },
                )
            } else {
                grammar::lex_borrowed_for_grammar(
                    &source.text,
                    limits.tokens_per_resource,
                    punctuation.as_ref(),
                    grammar,
                    &mut lexical_diagnostics,
                    &mut lexical_work,
                )
            };
            resource_work = limits
                .steps_per_resource
                .zip(lexical_work)
                .map_or(0, |(limit, remaining)| limit.saturating_sub(remaining));
            let tokens = match lexed {
                Ok(t) => t,
                Err((range, error)) => {
                    if lexical_diagnostics.is_empty() {
                        lexical_diagnostics.push((range, error));
                    }
                    output
                        .diagnostics
                        .extend(lexical_diagnostics.into_iter().map(|(range, message)| {
                            Diagnostic::new(&source.uri, range.start, range.end, message)
                        }));
                    return Ok(());
                }
            };
            let utf16_positions = if let Some(capture) = &capture {
                capture.token_positions()
            } else if let Some(positions) = unit_positions {
                positions
            } else if has_datatype_rules {
                datatype_text::utf16_offsets(&source.text, tokens.iter().map(|token| token.start))?
            } else {
                Vec::new()
            };
            let mut rejected = None;
            let mut compact_followup = None;
            let document_mode = capture.is_some();
            let mut recovery_diagnostics = lexical_diagnostics;
            let lexical_rejection = !recovery_diagnostics.is_empty();
            let mut document_diagnostics = Vec::new();
            let parsed = storage::atomic(store, |store| {
                let mut nested_decisions = NestedDecisions::default();
                if !document_mode && grammar.profile == grammar::Profile::NativeV82 {
                    nested_decisions.reuse.compact_diagnostic_calls = Some(Vec::new());
                    nested_decisions.reuse.compact_repairs = Some(Vec::new());
                }
                if !document_mode
                    && grammar
                        .parser_prediction
                        .as_ref()
                        .is_some_and(|prediction| {
                            prediction.has_unordered_repeat_openings()
                                || (!C::LIVE_CALLERS && prediction.has_called_keyword_repeats())
                        })
                {
                    nested_decisions.reuse.follow_calls = Some(Vec::new());
                }
                let mut machine = Machine {
                    nested_decisions,
                    document: capture.map(Box::new),
                    document_origin: None,
                    document_feature: None,
                    retained_tokens: grammar.profile.has_scoped_hidden_tokens(),
                    hidden_policy: grammar.hidden.as_deref().unwrap_or(&[]),
                    datatype_use: if invocation.entry.is_some()
                        && grammar
                            .rules
                            .get(selected_entry)
                            .is_some_and(|rule| rule.datatype.is_some())
                    {
                        DatatypeUse::Entry
                    } else {
                        DatatypeUse::Value
                    },
                    construction: None,
                    settings,
                    raw_source: &source.text,
                    utf16_positions,
                    datatype_text: None,
                    initializers,
                    conversions,
                    lexical_types,
                    unsettable,
                    keywords,
                    undo: Vec::new(),
                    limits,
                    package,
                    uri: &source.uri,
                    tokens,
                    cursor: TokenCursor::default(),
                    datatype_span: None,
                    store,
                    elements: ParsedElements::default(),
                    pending: vec![],
                    scalar_pending: BTreeMap::new(),
                    steps: limits
                        .steps_per_resource
                        .zip(lexical_work)
                        .map_or(0, |(limit, remaining)| limit.saturating_sub(remaining)),
                    depth: 0,
                    generic_fragment: false,
                    farthest: 0,
                    diagnostic_position: None,
                    expected: String::new(),
                };
                // A successfully consumed resource can have no EObject root. Keep
                // that outcome separate from syntax rejection and storage failure.
                let machine_entry = machine.steps;
                machine.audit_machine_work(
                    "resource_machine_begin",
                    Some(selected_entry),
                    machine_entry,
                    &Ok::<(), ParseError>(()),
                );
                let mut result = machine.entry(selected_entry);
                machine.audit_machine_work(
                    "resource_machine",
                    Some(selected_entry),
                    machine_entry,
                    &result,
                );
                if !document_mode
                    && let Err(ParseError::Syntax(message)) = &mut result
                    && let Some(diagnostic) = machine.compact_token_diagnostic(message)
                {
                    *message = diagnostic;
                }
                let repairs = machine.nested_decisions.reuse.compact_repairs.as_deref();
                let has_repairs = repairs.is_some_and(|repairs| !repairs.is_empty());
                // Continuing after a conversion can encounter a failing provider
                // or exhaust the parser budget. Report those failures normally.
                let failed_after_conversion =
                    !matches!(&result, Ok(_) | Err(ParseError::Syntax(_)))
                        && repairs.is_some_and(|repairs| {
                            repairs
                                .iter()
                                .any(|repair| repair.conversion_start.is_some())
                        });
                if lexical_rejection || (has_repairs && !failed_after_conversion) {
                    resource_work = machine.steps;
                    if let Some(work) = work.as_deref_mut() {
                        *work = machine.steps;
                    }
                    let repairs = machine
                        .nested_decisions
                        .reuse
                        .compact_repairs
                        .take()
                        .unwrap_or_default();
                    if let Err(ParseError::Syntax(message)) = result {
                        let position = machine
                            .diagnostic_position
                            .unwrap_or_else(|| machine.farthest.max(machine.cursor.position));
                        // A final lexical error already owns the last leaf at EOF.
                        let token = machine.tokens.get(position).or_else(|| {
                            let token = machine.tokens.last()?;
                            recovery_diagnostics
                                .last()
                                .is_none_or(|(last_error, _)| last_error.start < token.end)
                                .then_some(token)
                        });
                        if let Some(token) = token
                            && repairs.last().is_none_or(|previous| {
                                previous.conversion_start.is_some()
                                    || previous.token
                                        != position.min(machine.tokens.len().saturating_sub(1))
                            })
                        {
                            recovery_diagnostics.push((token.start..token.end, message));
                        }
                    }
                    // A conversion is attached to the called rule before any
                    // lexical errors in its leading trivia or skipped tokens.
                    let mut ordered: Vec<_> = std::mem::take(&mut recovery_diagnostics)
                        .into_iter()
                        .map(|(range, message)| ((range.start, true), range, message))
                        .chain(repairs.into_iter().map(|repair| {
                            let diagnostic = repair.diagnostic;
                            let key = repair
                                .conversion_start
                                .map_or((diagnostic.start, true), |start| (start, false));
                            (key, diagnostic.start..diagnostic.end, diagnostic.message)
                        }))
                        .collect();
                    ordered.sort_by_key(|(key, _, _)| *key);
                    recovery_diagnostics.extend(
                        ordered
                            .into_iter()
                            .map(|(_, range, message)| (range, message)),
                    );
                    return Err("Resource parse rejected".into());
                }
                let retained = match &result {
                    Ok(Value::String(root))
                        if !datatype_entry
                            && (can_replace_containment
                                || machine.elements.has_superseded_current()) =>
                    {
                        machine.discard_detached_objects(resource, Some(root))
                    }
                    Ok(Value::Null)
                        if !datatype_entry && machine.elements.has_superseded_current() =>
                    {
                        machine.discard_detached_objects(resource, None)
                    }
                    _ => Ok(None),
                };
                resource_work = machine.steps;
                if let Some(work) = work.as_deref_mut() {
                    *work = machine.steps;
                }
                let retained = retained?;
                if let Err(ParseError::Storage(error)) = result {
                    return Err(error);
                }
                if let Err(ParseError::Construction { message, start }) = result {
                    if document_mode {
                        return Err(message);
                    }
                    rejected = Some(Diagnostic::new(&source.uri, start, start, message));
                    return Err("Resource parse rejected".into());
                }
                if document_mode && let Err(ParseError::Budget(error)) = &result {
                    return Err(error.clone());
                }
                // Document recovery covers syntax errors only; an ambiguous
                // prediction stops the document with its source offset.
                if document_mode && let Err(ParseError::Ambiguous(error)) = &result {
                    let offset = machine
                        .diagnostic_position
                        .and_then(|position| machine.tokens.get(position))
                        .map_or(source.text.len(), |token| token.start);
                    return Err(format!("{error} (offset {offset})"));
                }
                if let Some(mut document) = machine.document.take() {
                    if let Some(ordinals) = retained.as_deref() {
                        document.retain_parse_objects(
                            &source.uri,
                            machine.elements.count(),
                            ordinals,
                        )?;
                    }
                    let native_v82 = machine.uses_native_v82();
                    let mut snapshot = (*document).finish(native_v82)?;
                    let source_end = snapshot.document.utf16_len();
                    for node in snapshot.document.nodes() {
                        if let Some(index) = node.data.syntax_error {
                            let issue = &mut snapshot.syntax_issues[index];
                            let pending_eof = match issue.recovery {
                                document::Recovery::Resynchronize => {
                                    issue.range.start == source_end && issue.range.end == source_end
                                }
                                document::Recovery::Insert => {
                                    issue.expected.as_deref() == Some("EOF")
                                }
                                _ => false,
                            };
                            if native_v82 && pending_eof {
                                // Pending EOF recovery follows the attached leaf.
                                // Restoring the wrapper's caller policy can hide
                                // the token that originally appeared in the message.
                                issue.range = node.range;
                            }
                            let range =
                                document::diagnostic_byte_cover(&snapshot.document, node.range)?;
                            document_diagnostics.push(Diagnostic::new(
                                &source.uri,
                                range.start,
                                range.end,
                                issue.message.clone(),
                            ));
                        }
                    }
                    if !snapshot.syntax_issues.is_empty() {
                        for node in snapshot
                            .document
                            .nodes()
                            .iter()
                            .filter(|n| n.data.direct_semantic_association)
                        {
                            if let Some(index) = node.data.semantic_object {
                                let ordinal = match retained.as_deref() {
                                    Some(ordinals) => *ordinals
                                        .get(index)
                                        .ok_or("Unknown retained document object")?,
                                    None => index,
                                };
                                let range = snapshot
                                    .document
                                    .utf8_range(node.range)?
                                    .ok_or("Recovered object has an interior UTF16 boundary")?;
                                machine.store.set_span(
                                    &format!("{}#{ordinal}", source.uri),
                                    range.start,
                                    range.end,
                                )?;
                            }
                        }
                    }
                    snapshot.capture_parse_stage(
                        machine.store,
                        (0..machine.elements.count()).filter(|index| {
                            retained
                                .as_ref()
                                .is_none_or(|ordinals| ordinals.binary_search(index).is_ok())
                        }),
                        &machine.pending,
                        result.as_ref().ok(),
                        datatype_entry,
                        invocation
                            .documents
                            .as_ref()
                            .ok_or("Missing document request")?
                            .limits(),
                    )?;
                    invocation
                        .documents
                        .as_mut()
                        .ok_or("Missing document request")?
                        .push(snapshot);
                }
                if result.is_err() || machine.cursor.position != machine.tokens.len() {
                    let position = machine
                        .diagnostic_position
                        .unwrap_or_else(|| machine.farthest.max(machine.cursor.position));
                    if let Err(ParseError::Syntax(message)) = &result
                        && let Some(failure) =
                            machine.nested_decisions.reuse.compact_eof_failure.take()
                        && failure.position == position
                        && failure.primary == *message
                    {
                        compact_followup = failure.followup;
                    }
                    let mut at = machine.tokens.get(position);
                    if at.is_none()
                        && !document_mode
                        && machine.uses_native_v82()
                        && matches!(&result, Err(ParseError::Syntax(_)))
                    {
                        // Match the EOF attachment in document recovery, including
                        // a final hidden token. Empty input has no token to attach to.
                        at = machine.tokens.last();
                    }
                    let start = at.map_or(source.text.len(), |t| t.start);
                    let end = at.map_or(start, |t| t.end);
                    let message = result.err().map(ParseError::message).unwrap_or_else(|| {
                        if machine.expected.is_empty() {
                            "Unexpected trailing input".into()
                        } else {
                            machine.expected.clone()
                        }
                    });
                    rejected = Some(Diagnostic::new(&source.uri, start, end, message));
                    if document_mode {
                        Ok((machine.pending, Value::Null, Vec::new(), Vec::new()))
                    } else {
                        Err("Resource parse rejected".into())
                    }
                } else {
                    let ranges =
                        std::mem::take(&mut machine.nested_decisions.reuse.assignment_ranges);
                    Ok((
                        machine.pending,
                        result.map_err(ParseError::message)?,
                        ranges,
                        std::mem::take(&mut machine.nested_decisions.reuse.containment_views),
                    ))
                }
            });
            match parsed {
                Ok((references, value, assignment_ranges, containment_views)) => {
                    parsed_resources.containment_views.extend(containment_views);
                    parsed_resources
                        .assignment_ranges
                        .extend(assignment_ranges.into_iter().map(|(_, range)| range));
                    if document_mode
                        && document_diagnostics.is_empty()
                        && let Some(diagnostic) = rejected.take()
                    {
                        output.diagnostics.push(diagnostic);
                    }
                    output.diagnostics.append(&mut document_diagnostics);
                    if let Some(values) = invocation.values.as_mut() {
                        let selected = entry::EntryValue::from_parse_value(&value, datatype_entry)?;
                        values.insert(source.uri.clone(), selected);
                    }
                    parsed_resources.resources.insert(source.uri.as_str());
                    if settings.is_some()
                        && references
                            .iter()
                            .any(|item| item.active && item.computed.is_some())
                    {
                        let remaining = limits
                            .steps_per_resource
                            .map_or(usize::MAX, |limit| limit.saturating_sub(resource_work));
                        parsed_resources
                            .setting_budgets
                            .insert(&source.uri, query::QueryBudget::new(remaining));
                    }
                    parsed_resources.pending.extend(references);
                }
                Err(error)
                    if !recovery_diagnostics.is_empty() && error == "Resource parse rejected" =>
                {
                    output
                        .diagnostics
                        .extend(recovery_diagnostics.into_iter().map(|(range, message)| {
                            Diagnostic::new(&source.uri, range.start, range.end, message)
                        }));
                }
                Err(error) if rejected.is_some() && error == "Resource parse rejected" => {
                    if let Some(diagnostic) = rejected {
                        output.diagnostics.push(diagnostic);
                    }
                    output.diagnostics.extend(compact_followup);
                }
                Err(error) => return Err(error),
            }
            Ok(())
        })();
        if C::AUDIT_PREDICTION {
            package.audit_machine_work(draft::MachineWorkAudit {
                uri: &source.uri,
                phase: "resource_report",
                detail: Some(selected_entry),
                before: 0,
                after: resource_work,
                resource_grant: limits.steps_per_resource,
                result: parsed_resource.as_ref().map(|_| ()).map_err(String::as_str),
            });
        }
        // Debit all lex/parser work even if an existing storage/capture error
        // left the resource early. Accounting adds no parser work units.
        accounting.finish(resource_work, &mut work)?;
        parsed_resource?;
    }
    Ok(parsed_resources)
}

fn reconcile_stored_opposites(
    store: &mut impl ModelStore,
    schema: &intersect_model::definitions::schema::Schema,
    profile: grammar::Profile,
    output: &mut StoredEvaluation,
) -> Result<(), String> {
    reconcile_stored_opposites_with_metadata(store, schema, profile, output, None)
}
fn reconcile_stored_opposites_with_metadata(
    store: &mut impl ModelStore,
    schema: &intersect_model::definitions::schema::Schema,
    profile: grammar::Profile,
    output: &mut StoredEvaluation,
    metadata: Option<&intersect_model::definitions::preparation::PreparedPhysicalMetadata<'_>>,
) -> Result<(), String> {
    // Retain original populated endpoints, rather than a second model snapshot.
    let mut opposite_edits = Vec::new();
    let mut opposite_fields = BTreeMap::new();
    for name in schema.classes.keys() {
        let mut fields = Vec::new();
        for (name, field) in schema.features(name)? {
            let Some(opposite) = &field.opposite else {
                continue;
            };
            // Resolving a text cross-reference fills its own slot. Containment
            // construction still needs its reciprocal container reference.
            if profile == grammar::Profile::NativeV82 && !field.containment {
                let (class, inverse) = opposite.split_once('/').ok_or("Invalid opposite")?;
                if !schema
                    .effective_feature(class, inverse)?
                    .feature
                    .containment
                {
                    continue;
                }
            }
            fields.push((name, field));
        }
        opposite_fields.insert(name.as_str(), fields);
    }
    storage::visit_views(store, |element| {
        for (name, field) in opposite_fields
            .get(element.class())
            .ok_or("Unknown class")?
        {
            if field.opposite.is_some()
                && let Some(value) = element
                    .value(name)
                    .filter(|v| !v.is_null() && v.collection().is_none_or(|a| !a.is_empty()))
            {
                opposite_edits.push((element.id().to_owned(), name.clone(), value.to_json()));
            }
        }
        Ok(())
    })?;
    for (id, name, value) in opposite_edits {
        let result = match metadata {
            Some(metadata) => {
                storage::set_with_opposite_prepared(store, schema, metadata, &id, &name, value)
            }
            None => storage::set_with_opposite(store, schema, &id, &name, value),
        };
        if let Err(error) = result {
            let element = store.get(&id)?.ok_or("Missing opposite owner")?;
            output.diagnostics.push(Diagnostic::new(
                &element.resource,
                element.start,
                element.end,
                error,
            ));
        }
    }
    Ok(())
}

fn attach_source_correspondence(
    store: &mut impl ModelStore,
    sources: &[Source],
    parsed_resources: &BTreeSet<&str>,
    diagnostics: &[Diagnostic],
) -> Result<(), String> {
    attach_source_correspondence_with_resources(
        store,
        sources,
        parsed_resources,
        diagnostics,
        |_| Ok(None),
    )
}
fn attach_source_correspondence_with_resources<'a>(
    store: &mut impl ModelStore,
    sources: &[Source],
    parsed_resources: &BTreeSet<&str>,
    diagnostics: &[Diagnostic],
    mut association: impl FnMut(
        &Source,
    ) -> Result<
        Option<&'a intersect_model::core::text_document::DocumentResourceAssociation>,
        String,
    >,
) -> Result<(), String> {
    // Attach correspondence after linking/opposite writes, which invalidate old
    // source evidence. Parse-rejected resources remain resident and explicitly
    // diagnosed, without claiming element/source correspondence.
    let mut retained = BTreeSet::new();
    for source in sources {
        if !retained.insert(source.uri.as_str()) {
            continue;
        }
        let associated = association(source)?;
        let resource = associated.map_or(source.uri.as_str(), |row| row.resource_uri());
        if let Some(mut record) = store.resource_record(resource)? {
            record.source = if parsed_resources.contains(source.uri.as_str()) {
                let identity = intersect_model::definitions::bundle::SourceId::for_text(
                    &source.uri,
                    &source.text,
                );
                Some(intersect_model::core::resources::SourceCorrespondence {
                    uri: identity.uri,
                    revision: identity.sha256,
                })
            } else {
                None
            };
            record.diagnostics = diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.source == source.uri)
                .map(|diagnostic| {
                    format!(
                        "{}..{}: {}",
                        diagnostic.start, diagnostic.end, diagnostic.message
                    )
                })
                .collect();
            store.set_resource_record(record)?;
        }
    }
    Ok(())
}
