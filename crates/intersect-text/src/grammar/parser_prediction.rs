// Copyright (c) 2026 Mercurio Labs
// SPDX-License-Identifier: MIT
//! Syntax-only token decisions. Model construction and conversions never run here.
//! The explicit call/return and caller-FOLLOW design follows Mercurio's pinned
//! xtext_nfa_experiment.rs; this compiles Intersect grammar IR natively instead
//! of loading an exported ANTLR graph. Unresolved ambiguity remains an error.

use super::admission_observation::pool_blocks::{
    Block as PoolBlock, CompilerPoolDiagnostic, Observation as PoolWork, scope as pool_scope,
};
mod adjacent;
#[cfg(test)]
mod adjacent_tests;
mod bounded_witness;
mod disjoint;
mod frontier;
mod partial_token_probe;
mod projected_tail;
mod transparent_chain;
mod transparent_ports;
use disjoint::call_free::{CallFreeCandidates, CallFreeTemplates};
mod analysis_calls;
mod guard_facts;
mod live_callers;
mod nullable_inventory;
mod nullable_repeat;
mod quantified_follow;
mod runtime_guarded;
pub use runtime_guarded::{
    RuntimeAdmissionLoadMode, RuntimeGuardedAdmission, RuntimeGuardedPolicy, SavedRuntimeAdmission,
};
mod ordinary_returns;
mod shared_returns;
use analysis_calls::Calls;
pub use live_callers::LiveCallerPrediction;
mod runtime_memo;
pub(crate) use runtime_memo::ScopeCache;
pub use runtime_memo::{
    RuntimePredictionMemo, RuntimePredictionMemoMode, RuntimePredictionMemoStats,
};
#[cfg(test)]
mod runtime_memo_tests;
mod runtime_source;
pub use runtime_source::{
    InitialPreparation, PortRuntimePredictionSource, PreparedLiveRuntimePredictionContext,
    PreparedRuntimePredictionContext, RepeatedRuntimePredictionSource, RuntimePredictionSource,
};
mod recursion;
mod repeat_certificates;
mod unordered_members;
use super::follow::repeat_certificates::{GraphBinding, RepeatCertificates};
use nullable_inventory::GraphBuildContext;
mod required_call;
use super::admission_observation::{
    AdjacentCharge, AdjacentContext, AdjacentEvent, AdjacentWorkObservation, ObservedEdge,
    RecursiveAnalysisCounters, RecursiveWorkCategory as Work, ScheduleEvent, ScheduleSite,
};
use super::{Expr, Grammar, Kind};
use quantified_follow::FollowSelection;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::collections::{BTreeMap, BTreeSet};
type SequenceContinuation<'e, 'p> = Option<(&'e [Expr], usize, &'p str)>;

type AdjacentAnalysisContext<'measured, 'templates, 'graph, 'exact> = (
    bool,
    Option<&'measured RecursiveAnalysisCounters>,
    Option<&'templates mut CallFreeTemplates<'graph>>,
    (bool, bool),
    Option<&'exact AdjacentWorkObservation>,
);

type AnalysisTokens<C = analysis_calls::VecCalls> =
    BTreeMap<PredictionSymbol, BTreeSet<AnalysisConfiguration<C>>>;

struct FrontierAnalysis<'work, 'template, 'graph> {
    remaining: &'work mut usize,
    witnesses: &'work mut BTreeMap<(usize, usize), bool>,
    recursive: &'work mut BTreeSet<usize>,
    truncated: &'work mut bool,
    templates: &'work mut Option<&'template mut CallFreeTemplates<'graph>>,
    shared_recursion: bool,
    unique_closure: bool,
    measured: Option<&'work RecursiveAnalysisCounters>,
    exact: Option<&'work AdjacentWorkObservation>,
    frontier: u64,
    pending_frontiers: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PredictionSymbol {
    Keyword(String),
    Terminal(String),
    End,
    UnitKeyword(Vec<u16>),
}
/// Explicit compiler search scheduling. This never supplies a recursion result,
/// source certificate, new budget or runtime commitment policy. The selection is
/// transient and unserialized; a later compiler invocation must select it again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecursiveFrontierOrder {
    /// Keep every historical profile's existing traversal and work order.
    #[default]
    Historical,
    /// Visit completed token frontiers in deterministic FIFO order. This can
    /// change which real error/witness is reached first under a finite budget.
    BreadthFirst,
    /// While completing the FIRST epsilon closure, allow one positive-only
    /// continuation proof from actual same-token configurations under two
    /// alternatives. The same classifier runs on a prepaid full-key subset;
    /// false keeps the unfinished outer closure, and real errors propagate.
    /// No partial set becomes completed-token/adoption authority.
    BreadthFirstSharedTokenProbe,
    /// FIFO with lazy, source-checked epsilon/action chain summaries. The
    /// classifier still executes every Call/return/FOLLOW and guard boundary.
    /// Summary work and retained entries use the original analysis pool.
    /// Intermediate pure states can be omitted from the transient full-key
    /// queue; finite error/witness order can therefore differ. No partial-token
    /// probe is enabled, and later compilations must explicitly reselect this.
    BreadthFirstTransparentChains,
    /// Explicit eager pure epsilon/action DAG-port scheduling. The same
    /// classifier executes all effect/Call/return/FOLLOW and predicate ports.
    /// Only immutable topology is shared, with cold/lookup/copy/retention
    /// debits from the original pool. Full alternative and ordered return
    /// keys remain live. Finite error/witness and callback order may differ
    /// from expanded FIFO; successful semantic paths are not approximated.
    /// This transient policy must be reselected after serialization/reload.
    BreadthFirstTransparentPorts,
    /// Same eager ports and canonical effects, with paid reuse of an existing
    /// completed acyclic pure component reached inside another root. The4096
    /// expanded-node proof is conservative; finite denial order can differ.
    BreadthFirstComposedTransparentPorts,
    /// Explicit same-classifier physical sharing of complete ordered call pairs.
    /// Not serialized into the prediction program; recompilation must reselect.
    BreadthFirstSharedCallPorts,
}

/// Explicit capability for the sufficient static proof used by Full replay.
/// This never changes the graph, runtime guard execution or commitment order.
/// It is not serialized authority; checked hosts select it from their profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CompletionVerification {
    #[default]
    Legacy,
    /// Prove disjointness after enlarging branch languages by removing guard
    /// restrictions. Overlap or unproved guard visibility still rejects.
    GuardOverapproximation,
    /// Ordinary NativeV82 can exclude impossible keyword predicates and bind
    /// a leading Full keyword sequence, a recursive choice with one guarded
    /// pair of overlapping entry frontiers, or a proven ordered choice.
    GuardedKeywordAlternatives,
    /// Same enlarged guard language, with existing bounded discovery and
    /// filtered/callee-fence proofs before exact relative fallback. This is a
    /// transient strategy, not serialized admission or a new work allowance.
    BoundedGuardOverapproximation,
    /// Explicit per-input completion contract. Only a checked literal-prefixed
    /// loop may defer global disjointness to the SAME bounded Decision worker.
    /// This selector is not serialized compiler or runtime authority.
    InputCheckedCompletion,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Edge {
    Epsilon(usize),
    Action(usize),
    First {
        path: String,
        target: usize,
    },
    Full {
        target: usize,
        stop: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<Box<ScopedPredicate>>,
    },
    Token(PredictionSymbol, usize),
    Call {
        target: usize,
        follow: usize,
    },
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct State {
    rule_stop: bool,
    accepting: bool,
    /// Declaration-order selection certified for this decision.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    ordered_choice: bool,
    /// The authored caller proof found a shared end-of-input edge.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    ordered_choice_shared_end: bool,
    /// Positive token limit on this decision's prediction frontier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lookahead: Option<LookaheadLimit>,
    /// A qualified whole-Full repeat requires this callee's optional to
    /// consume locally, as it did during the productive predicate probe.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    rule_local_keyword_optional: bool,
    /// An unordered group can select a zero-width member at its first token.
    /// Its fragment's literal-led optional also commits on that literal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    nullable_unordered_member: bool,
    /// The decision owns a complete set of member-selection prefixes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unordered_member_selection: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    continuation_guard: Option<ContinuationGuard>,
    edges: Vec<Edge>,
    follow: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct LookaheadLimit {
    tokens: std::num::NonZeroU32,
    /// Exact end of a choice arm or repetition body for local speculation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    operand_stop: Option<std::num::NonZeroU16>,
    /// Bounded prediction qualified for a recursive choice with later entry guards.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    recursive_guard_cutoff: bool,
}

impl LookaheadLimit {
    fn operand_stop(self) -> Option<usize> {
        self.operand_stop.map(|stop| usize::from(stop.get()) - 1)
    }
}
#[path = "parser_prediction/backtracking.rs"]
mod backtracking;
pub(super) use disjoint::RECURSIVE_PREFIX_CONFLICT;

fn ordered_choice_boundary_path(entry: usize) -> String {
    format!("@ordered-choice-boundary/{entry}/recovery")
}
fn speculative_optional_choice_path(entry: usize) -> String {
    format!("@speculative-optional-choice/{entry}/recovery")
}
fn full_call_boundary_path(entry: usize) -> String {
    format!("@full-call-boundary/{entry}/recovery")
}

fn guarded_cutoff_resolves(candidates: &BTreeSet<usize>, guarded: &BTreeSet<usize>) -> bool {
    candidates
        .iter()
        .take(candidates.len().saturating_sub(1))
        .all(|alternative| guarded.contains(alternative))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum ContinuationGuard {
    Leading,
    Shadowed,
    Preferred,
    QuantifiedFollow,
    ScopedOptional,
    /// The checked inline operand chooses locally, with one nullable fallback.
    ScopedChoice {
        fallback: bool,
    },
    /// The selected parse commits by token while a full predicate may use
    /// longer syntactic lookahead through the same authored choice.
    ParsedFirstChoice,
    /// Select under the called rule's policy, including its nullable arm's
    /// authored continuation tokens.
    CalledFirstChoice,
    /// Explicit one-token choice with disjoint starter sets.
    SingleTokenChoice,
    /// A token-selected arm can follow a failed full predicate in a call.
    CalledChoiceArm,
    /// A token-selected full predicate in a called choice.
    CalledFull,
    /// Speculation on a shared starter replays the enclosed choice.
    SpeculativeOptional,
    /// A nullable full predicate can run on the enclosing branch's starters.
    LeadingFull,
    /// A short unguarded arm can use caller tokens to distinguish an extension.
    LeadingFullWithFollow,
    /// A choice with a source-checked local speculation boundary.
    BacktrackingChoice,
    /// The final arm must pass its authored full predicate.
    BacktrackingChoiceWithTrailingPredicate,
    /// A short guarded arm shares its token with a longer qualified arm.
    TokenExtensionChoice,
    /// A compound optional probe has selected one authored alternative.
    OptionalOperandCommit,
    /// A compound optional probe can try another positive occurrence.
    OptionalOperandRepeat,
}

impl ContinuationGuard {
    fn is_backtracking_choice(self) -> bool {
        matches!(
            self,
            Self::BacktrackingChoice | Self::BacktrackingChoiceWithTrailingPredicate
        )
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ScopedPredicate {
    hidden: Vec<String>,
    first: BTreeSet<PredictionSymbol>,
    #[serde(default, skip_serializing_if = "super::is_false")]
    nullable: bool,
    #[serde(default, skip_serializing_if = "super::is_false")]
    entire_empty_repeat: bool,
    #[serde(default, skip_serializing_if = "super::is_false")]
    productive_repeat: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    scoped_calls: BTreeMap<usize, Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    scoped_decisions: BTreeMap<usize, ScopedDecision>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    scoped_follow_decisions: BTreeSet<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ScopedDecision {
    #[serde(with = "scoped_token_table")]
    tokens: BTreeMap<PredictionSymbol, usize>,
    fallback: usize,
}

mod scoped_token_table {
    use super::PredictionSymbol;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub(super) fn serialize<S: Serializer>(
        tokens: &BTreeMap<PredictionSymbol, usize>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        // Keep the old encoding for the keys that JSON could already write.
        if tokens.keys().all(|symbol| *symbol == PredictionSymbol::End) {
            tokens.serialize(serializer)
        } else {
            serializer.collect_seq(tokens)
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<PredictionSymbol, usize>, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Tokens {
            Pairs(Vec<(PredictionSymbol, usize)>),
            Legacy(BTreeMap<PredictionSymbol, usize>),
        }
        match Tokens::deserialize(deserializer)? {
            Tokens::Legacy(tokens) => Ok(tokens),
            Tokens::Pairs(pairs) => {
                let count = pairs.len();
                let tokens: BTreeMap<_, _> = pairs.into_iter().collect();
                if tokens.len() != count {
                    return Err(serde::de::Error::custom(
                        "Duplicate scoped prediction token",
                    ));
                }
                Ok(tokens)
            }
        }
    }
}

fn continuation_guard_path(state: usize) -> String {
    format!("@continuation-guard/{state}")
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Decision {
    entries: Vec<usize>,
    exit: Option<usize>,
}

struct FullRepeatTable {
    take: usize,
    exit: usize,
    guard: usize,
    stop: usize,
    entry: Option<(usize, usize)>,
}

struct RecursiveFullPredicate {
    guard: usize,
    guard_precedes_fallback: bool,
}
/// A deterministic, bounded syntax-only lookahead program.
///
/// NativeV6 binds admitted first-token guards into this shared program. Earlier
/// profiles retain their original FIRST/FOLLOW and predicate admission rules.
/// Decisions are named by exact effective rule and expression path. The caller
/// supplies already-lexed symbols and owns the execution-work ceiling.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParserPrediction {
    #[serde(skip)]
    allow_empty_choices: bool,
    /// Permit visible predicates to resolve a shared continuation
    /// in declaration order, including a predicate on a later alternative.
    #[serde(
        default,
        alias = "ordered_first_choices",
        skip_serializing_if = "std::ops::Not::not"
    )]
    ordered_guard_choices: bool,
    /// Combined call depth (outer callers plus prediction returns) the
    /// prediction analysis and runtime accept. Serialized only when it differs
    /// from `DEFAULT_CALL_DEPTH`, so existing programs keep their wire shape.
    #[serde(
        default = "default_call_depth",
        skip_serializing_if = "is_default_call_depth"
    )]
    call_depth: u16,
    states: Vec<State>,
    rules: BTreeMap<String, (usize, usize)>,
    decisions: BTreeMap<String, Decision>,
    // Source predicates are keyed by path, continuation guards by state.
    first_guards: BTreeMap<String, BTreeSet<PredictionSymbol>>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    recursive_decisions: BTreeSet<String>,
    /// Requirement only; serialized data never supplies the live capability,
    /// except the single host-cache restore through
    /// `CompiledRuntimeGrammar::load_host_cache` under the
    /// `VerifiedExecutable::load_trusted` contract (see `runtime_guarded`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runtime_requirement: Option<Box<runtime_guarded::Requirement>>,
}
/// Combined call depth a prediction program accepts unless its language asks
/// for more (`RuntimeGuardedAdmission::with_call_depth`).
pub const DEFAULT_CALL_DEPTH: usize = 128;
/// Structural bound on return stacks in prediction storage. A configured call
/// depth is at most this; the program's own checks apply the configured one.
pub const MAX_CALL_DEPTH: usize = 1024;
pub(super) const MAX_PREDICTION_STATES: usize = 10_000;
const CHOICE_TABLE_STATES: usize = 10;

enum ChoiceEntry {
    Ordinary,
    Scoped {
        branching: bool,
        shared_return: bool,
    },
}

pub(crate) enum NullableCallChoice {
    Optional(bool),
    Returning(bool),
}

type ChoicePosition = (usize, Vec<usize>);
type ChoiceFollowers<'a> = BTreeMap<&'a PredictionSymbol, BTreeSet<ChoicePosition>>;
fn default_call_depth() -> u16 {
    DEFAULT_CALL_DEPTH as u16
}
fn is_default_call_depth(depth: &u16) -> bool {
    usize::from(*depth) == DEFAULT_CALL_DEPTH
}
const _: () = assert!(MAX_CALL_DEPTH <= u16::MAX as usize);
impl ParserPrediction {
    /// The combined call depth this program accepts.
    pub fn call_depth(&self) -> usize {
        usize::from(self.call_depth)
    }

    /// Choices with a proved token layout in every arm. A recorded false
    /// preserves the opening token for inline choices through parser calls.
    pub(crate) fn document_choice_failure_tokens(
        &self,
        grammar: &Grammar,
        options: super::GeneratorOptions,
    ) -> BTreeMap<String, bool> {
        let fixed_lookahead = options.parser_lookahead.filter(|&limit| limit > 0);
        let authored_entry = self.entry_end_of_input(&grammar.entry).ok();
        // For configured choices or case-folded keywords, classify a guarded
        // pair of calls with identical paths or a resolved final-token decision.
        let require_shared_guarded_calls = options.parser_backtracking
            || fixed_lookahead.is_some()
            || options.case_insensitive_keywords;
        self.decisions
            .iter()
            .filter_map(|(name, decision)| {
                let path = name.strip_suffix("/choice")?;
                if decision.entries.len() < 2 {
                    return None;
                }
                let [_, end] = self
                    .decisions
                    .get(&format!("{path}/recovery"))?
                    .entries
                    .as_slice()
                else {
                    return None;
                };
                if let Some(table) = self.call_choice_table(path, decision, options) {
                    return Some((path.to_owned(), table));
                }
                let guarded_call = match decision.entries.as_slice() {
                    [first, other]
                        if matches!(self.states[*other].edges.as_slice(), [Edge::Call { .. }]) =>
                    {
                        match self.states[*first].edges.as_slice() {
                            [Edge::First { target, .. }]
                                if matches!(
                                    self.states[*target].edges.as_slice(),
                                    [Edge::Call { .. }]
                                ) =>
                            {
                                Some((*first, *target))
                            }
                            [Edge::Full { target, stop, .. }]
                                if matches!(self.states[*target].edges.as_slice(),
                                [Edge::Call { follow, .. }] if follow == stop) =>
                            {
                                Some((*first, *target))
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let mut remaining = MAX_PREDICTION_STATES;
                let mut arms = decision
                    .entries
                    .iter()
                    .map(|&start| {
                        let start = guarded_call
                            .filter(|&(guard, _)| guard == start)
                            .map_or(start, |(_, target)| target);
                        self.linear_choice_path(start, *end, &mut remaining)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let guarded_extension = guarded_call.and_then(|_| {
                    let (short, long) = if arms[0].len() < arms[1].len() {
                        (&arms[0], &arms[1])
                    } else {
                        (&arms[1], &arms[0])
                    };
                    let (extension, prefix) = long.split_last()?;
                    if short != prefix || !matches!(extension, PredictionSymbol::Keyword(_)) {
                        return None;
                    }
                    // The decision start and two accepting arms account for three states.
                    let needed = fixed_lookahead.map_or(CHOICE_TABLE_STATES - 3, |limit| {
                        (limit as usize).min(CHOICE_TABLE_STATES - 3)
                    });
                    self.guarded_extension_shared_tokens(
                        *end,
                        extension,
                        short.len(),
                        needed,
                        authored_entry,
                        &mut remaining,
                    )
                });
                if require_shared_guarded_calls
                    && guarded_call.is_some()
                    && arms[0] != arms[1]
                    && guarded_extension.is_none()
                {
                    let (_, left) = arms[0].split_last()?;
                    let (_, right) = arms[1].split_last()?;
                    if left.is_empty() || left != right {
                        return None;
                    }
                }
                // The pinned generator uses a table at ten or more acyclic
                // decision states. One state accepts each arm. Every distinct
                // prefix shared by multiple arms adds another, including empty.
                arms.sort_unstable();
                let mut states = 1 + arms.len();
                let mut prior = 0usize;
                for pair in arms.windows(2) {
                    let mut shared = pair[0]
                        .iter()
                        .zip(&pair[1])
                        .take_while(|(left, right)| left == right)
                        .count();
                    if shared == pair[0].len().min(pair[1].len()) {
                        guarded_call?;
                        if pair[0].len() != pair[1].len() {
                            shared = guarded_extension?;
                        }
                    }
                    if guarded_call.is_none()
                        && fixed_lookahead.is_some_and(|limit| shared >= limit as usize)
                    {
                        return None;
                    }
                    let shared = fixed_lookahead.map_or(shared, |limit| shared.min(limit as usize));
                    states += shared.saturating_sub(prior);
                    prior = shared;
                }
                let table = states >= CHOICE_TABLE_STATES;
                let called = decision.entries.iter().all(|&start| {
                    matches!(self.states[start].edges.as_slice(), [Edge::Call { .. }])
                });
                (table || called || guarded_call.is_some()).then(|| (path.to_owned(), table))
            })
            .collect()
    }

    /// Classify an ordinary choice using its reachable token transitions.
    /// Configured decisions need either scoped-predicate evidence or a
    /// one-token inline backtracking decision. The graph uses the
    /// grammar's lexical token identity for keywords.
    pub(crate) fn call_choice_uses_table(
        &self,
        path: &str,
        options: super::GeneratorOptions,
    ) -> Option<bool> {
        let decision = self.decisions.get(&format!("{path}/choice"))?;
        self.call_choice_table(path, decision, options)
    }

    pub(crate) fn forwarded_keyword_choice_reports_opening(
        &self,
        path: &str,
        options: super::GeneratorOptions,
    ) -> bool {
        if options.parser_backtracking || options.parser_lookahead.is_some_and(|limit| limit > 0) {
            return false;
        }
        let Some(decision) = self.decisions.get(&format!("{path}/choice")) else {
            return false;
        };
        let Some((&first, rest)) = decision.entries.split_first() else {
            return false;
        };
        if !rest
            .iter()
            .all(|&arm| matches!(self.states[arm].edges.as_slice(), [Edge::Call { .. }]))
        {
            return false;
        }
        match self.states[first].edges.as_slice() {
            [Edge::Call { .. }] => {
                self.states[first].continuation_guard == Some(ContinuationGuard::SingleTokenChoice)
            }
            [
                Edge::First {
                    path: guard,
                    target,
                },
            ] if guard.strip_suffix("/choice/called-keyword") == Some(path) => {
                let Some([_, end]) = self
                    .decisions
                    .get(&format!("{path}/recovery"))
                    .map(|decision| decision.entries.as_slice())
                else {
                    return false;
                };
                // The forwarded guard restricts the existing caller branch.
                // Count shared prefixes up to the guarded branch's return.
                let mut entries = decision.entries.clone();
                entries[0] = *target;
                self.choice_graph_uses_table(
                    path,
                    &Decision {
                        entries,
                        exit: decision.exit,
                    },
                    ChoiceEntry::Ordinary,
                    None,
                    Some((*end, false)),
                ) == Some((false, false))
            }
            _ => false,
        }
    }

    pub(crate) fn fixed_backtracking_choice_uses_table(
        &self,
        path: &str,
        options: super::GeneratorOptions,
    ) -> Option<bool> {
        if !options.parser_backtracking {
            return None;
        }
        // Transition symbols already use the lexer's keyword identities.
        let decision = self.decisions.get(&format!("{path}/choice"))?;
        let limit = self.states[*decision.entries.first()?].lookahead?;
        limit.operand_stop()?;
        self.choice_graph_uses_table(
            path,
            decision,
            ChoiceEntry::Ordinary,
            Some(limit.tokens.get()),
            None,
        )
        .map(|(table, _)| table)
    }

    pub(crate) fn nullable_call_choice_uses_table(
        &self,
        path: &str,
        options: super::GeneratorOptions,
    ) -> Option<NullableCallChoice> {
        let limit = options.parser_lookahead.filter(|&limit| limit > 0);
        let decision = self.decisions.get(&format!("{path}/choice"))?;
        // This fast path matches a call paired with an optional copy. The
        // continuation analysis below checks every arm of a returning choice.
        let shares_optional_call = |direct: usize, optional: usize| {
            let [Edge::Call { target, .. }] = self.states[direct].edges.as_slice() else {
                return false;
            };
            let [Edge::Epsilon(take), Edge::Epsilon(skip)] = self.states[optional].edges.as_slice()
            else {
                return false;
            };
            matches!(
                self.states[*take].edges.as_slice(),
                [Edge::Call { target: called, follow }]
                    if called == target
                        && matches!(self.states[*follow].edges.as_slice(),
                            [Edge::Epsilon(next)] if next == skip)
            )
        };
        if limit.is_none()
            && !options.parser_backtracking
            && !options.case_insensitive_keywords
            && let [first, second] = decision.entries.as_slice()
            && (shares_optional_call(*first, *second) || shares_optional_call(*second, *first))
        {
            return self
                .choice_graph_uses_table(path, decision, ChoiceEntry::Ordinary, None, None)
                .map(|(table, _)| NullableCallChoice::Optional(table));
        }
        let [_, end] = self
            .decisions
            .get(&format!("{path}/recovery"))?
            .entries
            .as_slice()
        else {
            return None;
        };
        let mut guarded = false;
        let mut operands = Vec::with_capacity(decision.entries.len());
        for &arm in &decision.entries {
            operands.push(match self.states[arm].edges.as_slice() {
                [Edge::Call { .. }] => arm,
                [Edge::Full { target, stop, .. }]
                    if stop == end
                        && matches!(self.states[*target].edges.as_slice(), [Edge::Call { follow, .. }] if follow == stop) =>
                {
                    guarded = true;
                    *target
                }
                _ => return None,
            });
        }
        // The caller's follow tokens participate only when a branch can both
        // return and continue after consuming part of its body.
        // Generated unordered states have dedicated repetition and
        // membership diagnostics for their loops.
        let owner = path.strip_prefix("rule/")?.split('/').next()?;
        let authored = !super::is_generated_unordered_rule(owner);
        let Some((branching, shared_return)) =
            self.scoped_choice_branches(decision, *end, authored, &mut Some(MAX_PREDICTION_STATES))
        else {
            let mut work = MAX_PREDICTION_STATES;
            if !authored
                || !operands.iter().any(|&arm| {
                    let [Edge::Call { target, .. }] = self.states[arm].edges.as_slice() else {
                        return false;
                    };
                    self.recursion_witness(*target, self.call_depth(), &mut work) == Ok(true)
                })
            {
                return None;
            }
            // Private recursion can exhaust the per-arm return walk even
            // though a bounded prefix separates the arms. Count the shared
            // frontiers of the calls. The whole-call guards still control
            // selection at runtime and need no expansion for this count.
            let operands = Decision {
                entries: operands,
                exit: decision.exit,
            };
            let entry = if guarded {
                ChoiceEntry::Scoped {
                    branching: true,
                    shared_return: false,
                }
            } else {
                ChoiceEntry::Ordinary
            };
            return self
                .choice_graph_uses_table(path, &operands, entry, limit, None)
                .filter(|(table, _)| !table)
                .map(|_| NullableCallChoice::Returning(false));
        };
        if !shared_return {
            return None;
        }
        let entry = if guarded {
            ChoiceEntry::Scoped {
                branching,
                shared_return,
            }
        } else {
            ChoiceEntry::Ordinary
        };
        self.choice_graph_uses_table(path, decision, entry, limit, None)
            .map(|(table, _)| NullableCallChoice::Returning(table))
    }

    pub(crate) fn choice_excludes_opening(
        &self,
        path: &str,
        opening: &PredictionSymbol,
        grammar: &super::Grammar,
        active_hidden: &[String],
    ) -> bool {
        let Some(choice) = self.decisions.get(&format!("{path}/choice")) else {
            return false;
        };
        let Some([_, stop]) = self
            .decisions
            .get(&format!("{path}/recovery"))
            .map(|decision| decision.entries.as_slice())
        else {
            return false;
        };
        if !self.can_project_active_hidden(grammar, active_hidden) {
            return false;
        }
        let mut work = Some(MAX_PREDICTION_STATES);
        choice.entries.iter().all(|&arm| {
            let mut requires_token = false;
            let mut can_start = false;
            // Ignore guards to include every possible opener. Stop at the
            // choice boundary so a nullable arm cannot certify rejection.
            self.visit_continuation_tokens(
                VecDeque::from([(arm, Vec::new())]),
                None,
                &mut work,
                Some(*stop),
                false,
                |symbol, _, _| {
                    requires_token = true;
                    can_start |= symbol == opening;
                },
            )
            .is_ok_and(|visited| {
                requires_token && !can_start && !visited.contains(&(*stop, Vec::new()))
            })
        })
    }

    pub(crate) fn guarded_token_choice_uses_table(
        &self,
        path: &str,
        options: super::GeneratorOptions,
    ) -> Option<bool> {
        let decision = self.decisions.get(&format!("{path}/choice"))?;
        if self.states[*decision.entries.first()?].continuation_guard
            == Some(ContinuationGuard::SingleTokenChoice)
            && decision
                .entries
                .iter()
                .any(|&entry| matches!(self.states[entry].edges.as_slice(), [Edge::Full { .. }]))
        {
            // All branches are distinguished by their first token. A failed
            // start or a rejected probe keeps the diagnostic at the opening.
            return Some(false);
        }
        let [_, end] = self
            .decisions
            .get(&format!("{path}/recovery"))?
            .entries
            .as_slice()
        else {
            return None;
        };
        let mut work = MAX_PREDICTION_STATES;
        let mut scoped = false;
        let mut branching = false;
        let limit = options.parser_lookahead.filter(|&limit| limit > 0);
        let mixed = decision
            .entries
            .iter()
            .any(|&arm| matches!(self.states[arm].edges.as_slice(), [Edge::First { .. }]));
        for &arm in &decision.entries {
            let operand = match self.states[arm].edges.as_slice() {
                [
                    Edge::Full {
                        stop,
                        scope: Some(_),
                        ..
                    },
                ] if stop == end => {
                    // The graph walk checks the full operand and its scope.
                    scoped = true;
                    continue;
                }
                [Edge::First { target, .. }] => {
                    // The graph walk also checks that the first-token guard
                    // covers the opener of this consuming operand.
                    *target
                }
                _ => arm,
            };
            if self.linear_choice_path(operand, *end, &mut work).is_none() {
                branching = true;
                if !mixed {
                    continue;
                }
                let mut remaining = Some(work);
                let mut consuming = false;
                let opening = self
                    .visit_continuation_tokens(
                        VecDeque::from([(operand, Vec::new())]),
                        None,
                        &mut remaining,
                        Some(*end),
                        false,
                        |_, next, _| consuming |= next.is_some(),
                    )
                    .ok()?;
                if !consuming
                    || opening.contains(&(*end, Vec::new()))
                    || !self
                        .full_operand_has_witness(operand, *end, None, &mut remaining)
                        .ok()?
                {
                    return None;
                }
                work = remaining?;
            }
        }
        scoped.then_some(())?;
        let shared_return = if !mixed && (branching || limit.is_some()) {
            match self.scoped_choice_branches(decision, *end, false, &mut Some(work)) {
                Some((true, shared_return)) => {
                    branching = true;
                    shared_return
                }
                _ if branching => return None,
                _ => false,
            }
        } else {
            false
        };
        self.choice_graph_uses_table(
            path,
            decision,
            ChoiceEntry::Scoped {
                branching,
                shared_return,
            },
            limit,
            None,
        )
        .map(|(table, _)| table)
    }

    fn scoped_choice_branches(
        &self,
        decision: &Decision,
        end: usize,
        allow_returning_loops: bool,
        remaining: &mut Option<usize>,
    ) -> Option<(bool, bool)> {
        let mut branching = false;
        let mut shared_return = false;
        for &arm in &decision.entries {
            let start = match self.states[arm].edges.as_slice() {
                [Edge::Full { target, stop, .. }] if *stop == end => *target,
                _ => arm,
            };
            let mut pending = vec![(BTreeSet::from([(start, Vec::new())]), false)];
            let mut explored = BTreeMap::new();
            let mut arm_can_return = false;
            while let Some((positions, leaving)) = pending.pop() {
                if leaving {
                    explored.insert(positions, false);
                    continue;
                }
                if let Some(on_path) = explored.get(&positions) {
                    if *on_path && !allow_returning_loops {
                        return None;
                    }
                    continue;
                }
                let mut followers = ChoiceFollowers::new();
                let mut escapes = false;
                let seen = self
                    .visit_continuation_tokens(
                        positions.iter().cloned().collect(),
                        None,
                        remaining,
                        Some(end),
                        false,
                        |symbol, next, returns| match next {
                            Some(next) => {
                                followers
                                    .entry(symbol)
                                    .or_default()
                                    .insert((next, returns.to_vec()));
                            }
                            None => escapes = true,
                        },
                    )
                    .ok()?;
                if escapes {
                    return None;
                }
                let returns = seen.contains(&(end, Vec::new()));
                let nested_predicate = seen.iter().any(|(state, _)| {
                    self.states[*state]
                        .edges
                        .iter()
                        .any(|edge| matches!(edge, Edge::First { .. } | Edge::Full { .. }))
                });
                if nested_predicate
                    && !self
                        .choice_predicates_covered(seen, end, remaining.as_mut()?)
                        .ok()?
                {
                    return None;
                }
                if returns {
                    arm_can_return = true;
                    if explored.is_empty() {
                        return None;
                    }
                    if followers.is_empty() {
                        explored.insert(positions, false);
                        continue;
                    }
                    // The diagnostic graph follows both continuations past
                    // this boundary, even when they start with the same token.
                    shared_return = true;
                    branching = true;
                }
                if followers.is_empty() {
                    return None;
                }
                branching |= followers.len() > 1;
                explored.insert(positions.clone(), true);
                pending.push((positions, true));
                pending.extend(followers.into_values().map(|next| (next, false)));
            }
            // The choice graph counts loops only while more than one
            // arm remains viable. An arm's private loop must still have
            // a reachable return to the caller.
            if !arm_can_return {
                return None;
            }
        }
        Some((branching, shared_return))
    }

    fn call_choice_table(
        &self,
        path: &str,
        decision: &Decision,
        options: super::GeneratorOptions,
    ) -> Option<bool> {
        if decision.entries.len() < 2
            || !decision
                .entries
                .iter()
                .all(|&entry| matches!(self.states[entry].edges.as_slice(), [Edge::Call { .. }]))
        {
            return None;
        }
        // A proved shared loop requires a table even when its acyclic
        // prefixes would fit in an inline decision.
        if !options.case_insensitive_keywords && self.has_cyclic_choice(decision.entries[0]) {
            return Some(true);
        }
        let limit = options.parser_lookahead.filter(|&limit| limit > 0);
        let (table, scoped) =
            self.choice_graph_uses_table(path, decision, ChoiceEntry::Ordinary, limit, None)?;
        // A one-token inline decision can probe the selected calls without
        // traversing their scoped operands in the prediction graph.
        let inline_backtracking = limit == Some(1) && options.parser_backtracking && !table;
        let configured =
            limit.is_some() || options.parser_backtracking || options.case_insensitive_keywords;
        (!configured || scoped || inline_backtracking).then_some(table)
    }

    pub(crate) fn guarded_repeat_operand(
        &self,
        occurrence: &str,
        options: super::GeneratorOptions,
    ) -> Option<((usize, usize), bool)> {
        if options.parser_backtracking
            || options.case_insensitive_keywords
            || options.parser_lookahead.is_some_and(|limit| limit > 0)
        {
            return None;
        }
        let decision = self.decisions.get(&format!("{occurrence}/repeat"))?;
        let [body, exit] = decision.entries.as_slice() else {
            return None;
        };
        let [Edge::First { path, target }] = self.states[*body].edges.as_slice() else {
            return None;
        };
        let stop = self
            .decisions
            .get(&format!("{path}/recovery"))
            .and_then(|scope| scope.entries.get(1))?;
        let frontier = Decision {
            entries: vec![*target, *exit],
            exit: decision.exit,
        };
        let (table, _) = self.choice_graph_uses_table(
            occurrence,
            &frontier,
            ChoiceEntry::Ordinary,
            None,
            Some((*stop, false)),
        )?;
        Some(((*body, *stop), table))
    }

    pub(crate) fn complete_guarded_repeat_operand(
        &self,
        operand: (usize, usize),
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        self.probe_backtracking_operand(
            operand,
            CompletionProductivity::MustConsumeSourceToken,
            input,
            remaining,
            0,
        )
    }

    pub(crate) fn guarded_repeat_has_extended_prefix(
        &self,
        (entry, stop): (usize, usize),
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let [Edge::First { path, target }] = self.states[entry].edges.as_slice() else {
            return Ok(false);
        };
        let mut work = Some(MAX_PREDICTION_STATES);
        let mut frontier = VecDeque::from([(*target, Vec::new())]);
        let mut consumed = false;
        loop {
            charge(remaining)?;
            let Some(symbol) = input.read(remaining)? else {
                return Ok(false);
            };
            if !consumed && !self.accepts_first_guard(path, &symbol)? {
                return Ok(false);
            }
            let mut next = BTreeSet::new();
            let Ok(visited) = self.walk_continuation_tokens(
                frontier,
                quantified_follow::ContinuationWalk::Fragment {
                    callers: false,
                    unguarded: true,
                },
                &mut work,
                Some(stop),
                |expected, target, returns| {
                    if *expected == symbol
                        && let Some(target) = target
                    {
                        next.insert((target, returns.to_vec()));
                    }
                },
            ) else {
                return Ok(false);
            };
            if next.is_empty() {
                return Ok(false);
            }
            // The first guard can commit after a complete short operand,
            // while the actual nested parser continues a longer form.
            if consumed && visited.contains(&(stop, Vec::new())) {
                return Ok(true);
            }
            consumed = true;
            frontier = next.into_iter().collect();
        }
    }

    #[allow(clippy::too_many_arguments)] // Keep source options explicit for inferred packages.
    pub(crate) fn full_repeat_rejection(
        &self,
        occurrence: &str,
        grammar: &super::Grammar,
        active_hidden: &[String],
        options: super::GeneratorOptions,
        selected_take: bool,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        let has_hidden_overrides = grammar.rules.values().any(|rule| rule.hidden.is_some());
        if selected_take && !has_hidden_overrides {
            return Ok(None);
        }
        let Some((table, classified)) = self.full_repeat_table(occurrence, options) else {
            return Ok(None);
        };
        match classified {
            Some(true) if !selected_take => {}
            None if table.entry.is_none()
                && self.can_project_active_hidden(grammar, active_hidden) =>
            {
                return self.fragment_repeat_opening_rejection(
                    &table,
                    has_hidden_overrides.then_some(grammar),
                    input,
                    remaining,
                );
            }
            _ => return Ok(None),
        }
        let start = input.checkpoint()?;
        let mut work = MAX_PREDICTION_STATES;
        let mut take = VecDeque::from([(table.take, Vec::new())]);
        let mut exit = VecDeque::from([(table.exit, Vec::new())]);
        loop {
            let Some((mut take_tokens, _)) =
                self.choice_follower_tokens(take, table.entry, false, Some(table.stop), &mut work)
            else {
                return Ok(None);
            };
            let Some((mut exit_tokens, _)) =
                self.choice_follower_tokens(exit, table.entry, false, None, &mut work)
            else {
                return Ok(None);
            };
            if take_tokens.is_empty() {
                return Ok(None);
            }
            charge(remaining)?;
            let Some(symbol) = input.read(remaining)? else {
                return Ok(None);
            };
            let rejected = input
                .replay_position()
                .and_then(|index| index.checked_sub(1));
            match (take_tokens.remove(&symbol), exit_tokens.remove(&symbol)) {
                (Some(take_positions), Some(exit_positions)) => {
                    take = take_positions.into_iter().collect();
                    exit = exit_positions.into_iter().collect();
                }
                (Some(_), None) => {
                    input.rewind(start)?;
                    // A full predicate checks the repeated operand from its opening.
                    return match self.complete_guarded_repeat_operand(
                        (table.guard, table.stop),
                        input,
                        remaining,
                    ) {
                        Ok(true) => Ok(None),
                        Ok(false) => Ok(rejected),
                        Err(error) if error.contains("budget") || error.contains("depth") => {
                            Err(error)
                        }
                        Err(_) => Ok(None),
                    };
                }
                (None, Some(_)) => return Ok(None),
                // A token outside both starters may belong to the caller.
                // After a shared prefix, the choice owns the rejection.
                (None, None) => return Ok(rejected.filter(|&position| position > start)),
            }
        }
    }

    fn full_repeat_table(
        &self,
        occurrence: &str,
        options: super::GeneratorOptions,
    ) -> Option<(FullRepeatTable, Option<bool>)> {
        if options.parser_backtracking
            || options.case_insensitive_keywords
            || options.parser_lookahead.is_some_and(|limit| limit > 0)
        {
            return None;
        }
        let decision = self.decisions.get(&format!("{occurrence}/repeat"))?;
        let [body, exit] = decision.entries.as_slice() else {
            return None;
        };
        let [
            Edge::Full {
                target,
                stop,
                scope: None,
            },
        ] = self.states[*body].edges.as_slice()
        else {
            return None;
        };
        if !matches!(self.states[*target].edges.as_slice(), [Edge::Call { follow, .. }] if follow == stop)
        {
            return None;
        }
        let owner = occurrence.strip_prefix("rule/")?.split('/').next()?;
        let entry = self.entry_end_of_input(owner).ok();
        let frontier = Decision {
            entries: vec![*target, *exit],
            exit: decision.exit,
        };
        let classified = self
            .choice_graph_uses_table(
                occurrence,
                &frontier,
                ChoiceEntry::Ordinary,
                None,
                Some((*stop, true)),
            )
            .map(|(table, _)| table);
        Some((
            FullRepeatTable {
                take: *target,
                exit: *exit,
                guard: *body,
                stop: *stop,
                entry,
            },
            classified,
        ))
    }

    fn can_project_active_hidden(
        &self,
        grammar: &super::Grammar,
        active_hidden: &[String],
    ) -> bool {
        let mut overrides = grammar
            .rules
            .values()
            .filter_map(|rule| rule.hidden.as_deref());
        let Some(first) = overrides.next() else {
            return true;
        };
        // Filtering by the active policy only widens the operand and exit
        // languages if other policies cannot hide additional input. Any
        // terminal removed by this projection must also be unmatchable by
        // the parser, even in a rule that makes it visible.
        let mut work = Some(MAX_PREDICTION_STATES);
        let mut projected = BTreeSet::new();
        for terminal in active_hidden {
            if charge(&mut work).is_err() {
                return false;
            }
            projected.insert(terminal.as_str());
        }
        let policies = [grammar.hidden.as_deref().unwrap_or(&[]), first]
            .into_iter()
            .chain(overrides);
        for policy in policies {
            if charge(&mut work).is_err() {
                return false;
            }
            for terminal in policy {
                if charge(&mut work).is_err() || !projected.contains(terminal.as_str()) {
                    return false;
                }
            }
        }
        for state in &self.states {
            if charge(&mut work).is_err() {
                return false;
            }
            for edge in &state.edges {
                if charge(&mut work).is_err()
                    || matches!(edge, Edge::Token(PredictionSymbol::Terminal(name), _) if projected.contains(name.as_str()))
                {
                    return false;
                }
            }
        }
        true
    }

    fn fragment_repeat_opening_rejection(
        &self,
        table: &FullRepeatTable,
        scoped_grammar: Option<&super::Grammar>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        use quantified_follow::ContinuationWalk::Fragment;

        let start = input.checkpoint()?;
        charge(remaining)?;
        let Some(mut symbol) = input.read(remaining)? else {
            return Ok(None);
        };
        let opening = symbol.clone();
        let mut work = Some(MAX_PREDICTION_STATES);
        let mut starters = |root, stop, callers, unguarded| {
            let mut tokens = BTreeSet::new();
            self.walk_continuation_tokens(
                VecDeque::from([(root, Vec::new())]),
                Fragment { callers, unguarded },
                &mut work,
                stop,
                |symbol, _, _| {
                    tokens.insert(symbol);
                },
            )
            .ok()
            .map(|_| tokens)
        };
        // Follow every authored caller of the fragment before excluding an
        // exit. Removing guards here only enlarges the set of possible exits.
        let Some(possible_exit) = starters(table.exit, None, true, false) else {
            return Ok(None);
        };
        if possible_exit.contains(&opening) {
            return Ok(None);
        }
        let Some(unguarded_take) = starters(table.take, Some(table.stop), false, true) else {
            return Ok(None);
        };
        let Some(unguarded_exit) = starters(table.exit, None, true, true) else {
            return Ok(None);
        };
        let shared = unguarded_take.intersection(&unguarded_exit).count();
        let take_only = unguarded_take.difference(&possible_exit).count();
        // Count only routes that need no nested predicate witness. A shared
        // starter proves the guarded take/exit decision needs lookahead.
        if shared == 0 || 3 + shared + take_only < CHOICE_TABLE_STATES {
            return Ok(None);
        }

        let mut work = Some(MAX_PREDICTION_STATES);
        let mut frontier = VecDeque::from([(table.take, Vec::new())]);
        let mut matched_opening = false;
        loop {
            let mut next = BTreeSet::new();
            let Ok(visited) = self.walk_continuation_tokens(
                frontier,
                Fragment {
                    callers: false,
                    unguarded: false,
                },
                &mut work,
                Some(table.stop),
                |expected, target, returns| {
                    if *expected == symbol
                        && let Some(target) = target
                    {
                        next.insert((target, returns.to_vec()));
                    }
                },
            ) else {
                return Ok(None);
            };
            if visited.contains(&(table.stop, Vec::new())) {
                let Some(grammar) = scoped_grammar.filter(|_| matched_opening) else {
                    return Ok(None);
                };
                // The projected stream may have skipped tokens that were
                // visible inside the operand. Replay to the same boundary
                // using the actual call policies before committing.
                input.rewind(start)?;
                return self
                    .scoped_fragment_repeat_rejects(table, grammar, input, remaining)
                    .map(|rejects| rejects.then_some(start));
            }
            // The widened operand must have an opening transition, which can
            // itself pass through a nested full guard. Its later failure
            // proves the required outer guard cannot succeed.
            if next.is_empty() {
                return Ok(matched_opening.then_some(start));
            }
            matched_opening = true;
            frontier = next.into_iter().collect();
            charge(remaining)?;
            let Some(next_symbol) = input.read(remaining)? else {
                return Ok(None);
            };
            symbol = next_symbol;
        }
    }

    fn scoped_fragment_repeat_rejects(
        &self,
        table: &FullRepeatTable,
        grammar: &super::Grammar,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        let mut work = MAX_PREDICTION_STATES;
        let mut plan = ScopedPredicate::default();
        for (name, rule) in &grammar.rules {
            if analysis_charge(&mut work).is_err() {
                return Ok(false);
            }
            if let Some(hidden) = &rule.hidden
                && let Some(&(entry, _)) = self.rules.get(name)
            {
                for _ in hidden {
                    if analysis_charge(&mut work).is_err() {
                        return Ok(false);
                    }
                }
                plan.scoped_calls.insert(entry, hidden.clone());
            }
        }
        if plan.scoped_calls.is_empty() {
            return Ok(false);
        }
        let verification = CompletionVerification::GuardedKeywordAlternatives;
        let Ok((scope, _)) = self.verify_completion_scope_inner_with_local_decision(
            table.take,
            table.stop,
            &mut work,
            verification,
            None,
            Some(&plan),
        ) else {
            return Ok(false);
        };
        let outcome = self.run_prediction_at_depth_with_completion_verification(
            PredictionGoal::Completion {
                start: table.take,
                stop: table.stop,
                scope: &scope,
                productivity: CompletionProductivity::MustConsumeSourceToken,
            },
            input,
            remaining,
            0,
            verification,
        );
        match outcome {
            Ok(PredictionOutcome::Completed(matched)) => Ok(!matched),
            Err(error) if error.contains("budget") || error.contains("depth") => Err(error),
            _ => Ok(false),
        }
    }

    fn choice_graph_uses_table(
        &self,
        path: &str,
        decision: &Decision,
        choice_entry: ChoiceEntry,
        limit: Option<u32>,
        guarded_arm: Option<(usize, bool)>,
    ) -> Option<(bool, bool)> {
        let owner = path.strip_prefix("rule/")?.split('/').next()?;
        let entry = self.entry_end_of_input(owner).ok();
        let mut remaining = MAX_PREDICTION_STATES;
        let predicate_state = guarded_arm.is_some_and(|(_, full)| full);
        // With a fixed cutoff, the scoped diagnostic table counts the
        // accepting transitions from each frontier before they are joined.
        let scoped_entry = matches!(choice_entry, ChoiceEntry::Scoped { .. });
        let scoped_branching = matches!(
            choice_entry,
            ChoiceEntry::Scoped {
                branching: true,
                ..
            }
        );
        let count_fixed_paths = scoped_branching && limit.is_some();
        let count_shared_returns = matches!(
            choice_entry,
            ChoiceEntry::Scoped {
                shared_return: true,
                ..
            }
        ) && limit.is_none();
        let mut states = if count_fixed_paths || count_shared_returns {
            1
        } else {
            1 + decision.entries.len()
        };
        let start = decision
            .entries
            .iter()
            .enumerate()
            .map(|(arm, &start)| (arm, BTreeSet::from([(start, Vec::new())])))
            .collect::<Vec<_>>();
        let mut pending = vec![(start, limit, false)];
        let mut explored = BTreeMap::new();
        let mut outgoing_frontiers = BTreeMap::new();
        let mut accepts = BTreeSet::new();
        let mut cyclic = false;
        let mut scoped = false;
        'frontiers: while let Some((active, tokens_left, leaving)) = pending.pop() {
            if leaving {
                explored.insert((active, tokens_left), false);
                continue;
            }
            if (!count_fixed_paths || states >= CHOICE_TABLE_STATES)
                && let Some(on_path) = explored.get(&(active.clone(), tokens_left))
            {
                // A return to the current path proves a loop. A state
                // reached from a finished path is only a join.
                cyclic |= *on_path;
                continue;
            }
            let after_prefix = !explored.is_empty();
            explored.insert((active.clone(), tokens_left), true);
            let mut transitions = BTreeMap::new();
            for (arm, positions) in &active {
                let (tokens, scoped_operand) = self.choice_follower_tokens(
                    positions.iter().cloned().collect(),
                    entry,
                    after_prefix || scoped_entry,
                    guarded_arm.filter(|_| *arm == 0).map(|(stop, _)| stop),
                    &mut remaining,
                )?;
                if tokens.is_empty() {
                    // Reaching the guarded operand's boundary resolves the
                    // loop decision. Its next iteration adds no states here.
                    explored.insert((active, tokens_left), false);
                    continue 'frontiers;
                }
                scoped |= scoped_operand;
                for (symbol, positions) in tokens {
                    remaining = remaining.checked_sub(1)?;
                    transitions
                        .entry(symbol)
                        .or_insert_with(Vec::new)
                        .push((*arm, positions));
                }
            }
            if scoped_branching && limit.is_none() {
                // Different return stacks can finish the same calls before
                // reading another token. When their labeled successors are
                // identical, count the outgoing paths only once.
                if let Some(prior) = outgoing_frontiers.get(&transitions) {
                    cyclic |= explored.get(prior).copied().unwrap_or(false);
                    explored.insert((active, tokens_left), false);
                    continue;
                }
                outgoing_frontiers.insert(transitions.clone(), (active.clone(), tokens_left));
            }
            pending.push((active, tokens_left, true));
            let next_left = tokens_left.map(|left| left - 1);
            if predicate_state && !after_prefix {
                // Each body-only opening token gets a guarded accept state,
                // including tokens that lead to the same body frontier.
                states += transitions
                    .values()
                    .filter(|targets| matches!(targets.as_slice(), [(0, _)]))
                    .count();
            }
            // A unique token selects its arm. Shared tokens add another
            // state and carry each survivor's exact call and return positions.
            for targets in transitions.into_values() {
                let shared = targets.len() > 1;
                if !shared && !count_fixed_paths {
                    // The returning and continuing paths can select the
                    // same arm at different positions in the grammar.
                    if count_shared_returns && accepts.insert(targets) {
                        states += 1;
                    }
                    continue;
                }
                states += 1;
                if predicate_state && states >= CHOICE_TABLE_STATES {
                    return Some((true, scoped));
                }
                if shared && next_left != Some(0) {
                    pending.push((targets, next_left, false));
                }
            }
        }
        Some((cyclic || states >= CHOICE_TABLE_STATES, scoped))
    }

    fn choice_follower_tokens(
        &self,
        positions: VecDeque<ChoicePosition>,
        entry: Option<(usize, usize)>,
        after_prefix: bool,
        stop: Option<usize>,
        remaining: &mut usize,
    ) -> Option<(ChoiceFollowers<'_>, bool)> {
        let mut work = Some(*remaining);
        let mut tokens = BTreeMap::new();
        // Include this rule's independent EOF entry alongside its callers.
        let visited = self
            .visit_continuation_tokens(
                positions,
                entry,
                &mut work,
                stop,
                false,
                |symbol, next, returns| {
                    let positions = tokens.entry(symbol).or_insert_with(BTreeSet::new);
                    if let Some(next) = next {
                        positions.insert((next, returns.to_vec()));
                    }
                },
            )
            .ok()?;
        *remaining = work?;
        if stop.is_some_and(|stop| visited.contains(&(stop, Vec::new()))) {
            return Some((BTreeMap::new(), false));
        }
        let scoped = visited.iter().any(|(state, _)| {
            self.states[*state]
                .edges
                .iter()
                .any(|edge| matches!(edge, Edge::Full { scope: Some(_), .. }))
        });
        let mut predicates = visited
            .iter()
            .filter(|(state, _)| {
                self.states[*state]
                    .edges
                    .iter()
                    .any(|edge| matches!(edge, Edge::First { .. } | Edge::Full { .. }))
            })
            .peekable();
        if predicates.peek().is_some() {
            // An enclosing predicate can select an arm before its first
            // token. Inside a call, use the consuming operand's proof.
            if !after_prefix && predicates.any(|(_, returns)| returns.is_empty()) {
                return None;
            }
            if !self
                .choice_predicates_covered(visited, entry?.0, remaining)
                .ok()?
            {
                return None;
            }
        }
        (!tokens.is_empty()).then_some((tokens, scoped))
    }

    fn guarded_extension_shared_tokens(
        &self,
        end: usize,
        extension: &PredictionSymbol,
        mut shared: usize,
        needed: usize,
        authored_entry: Option<(usize, usize)>,
        remaining: &mut usize,
    ) -> Option<usize> {
        let mut continuation = (end, Vec::new());
        let mut follower = self.local_choice_keyword(&mut continuation, remaining)?;
        while follower == extension && shared < needed {
            shared += 1;
            if shared == needed {
                break;
            }
            if let Some(symbol) = self.local_choice_keyword(&mut continuation, remaining) {
                follower = symbol;
                continue;
            }
            // Check all authored callers before treating a return as the
            // end of the common prefix. A named entry can also reach EOF.
            let mut repeats_extension = false;
            self.visit_continuation_tokens(
                VecDeque::from([continuation]),
                Some(authored_entry?),
                &mut Some(*remaining),
                None,
                false,
                |symbol, _, _| repeats_extension |= symbol == extension,
            )
            .ok()?;
            return (!repeats_extension).then_some(shared);
        }
        Some(shared)
    }

    fn local_choice_keyword(
        &self,
        continuation: &mut (usize, Vec<usize>),
        remaining: &mut usize,
    ) -> Option<&PredictionSymbol> {
        let (state, returns) = continuation;
        loop {
            *remaining = remaining.checked_sub(1)?;
            let node = self.states.get(*state)?;
            if node.rule_stop {
                *state = returns.pop()?;
                continue;
            }
            match node.edges.as_slice() {
                [Edge::Epsilon(next)] => *state = *next,
                [Edge::Call { target, follow }] if returns.len() < self.call_depth() => {
                    returns.push(*follow);
                    *state = *target;
                }
                [Edge::Token(symbol @ PredictionSymbol::Keyword(_), next)] => {
                    *state = *next;
                    return Some(symbol);
                }
                _ => return None,
            }
        }
    }

    fn linear_choice_path(
        &self,
        mut state: usize,
        end: usize,
        remaining: &mut usize,
    ) -> Option<Vec<&PredictionSymbol>> {
        let mut path = Vec::new();
        let mut calls = Vec::new();
        while state != end || !calls.is_empty() {
            *remaining = remaining.checked_sub(1)?;
            let node = self.states.get(state)?;
            if node.rule_stop {
                let (_, follow) = calls.pop()?;
                state = follow;
                continue;
            }
            state = match node.edges.as_slice() {
                [Edge::Epsilon(next) | Edge::Action(next)] => *next,
                // Ordinary lookahead uses the current rule's token visibility.
                // The selected callee applies its own policy when it runs.
                [Edge::Call { target, follow }]
                    if calls.len() < self.call_depth()
                        && !calls.iter().any(|(entry, _)| entry == target) =>
                {
                    calls.push((*target, *follow));
                    *target
                }
                [Edge::Token(symbol, next)] => {
                    path.push(symbol);
                    *next
                }
                _ => return None,
            };
        }
        (!path.is_empty()).then_some(path)
    }
}
impl ParserPrediction {
    pub fn compile(grammar: &Grammar) -> Result<Self, String> {
        Self::compile_with_first_predicates(grammar, &BTreeSet::new())
    }
    /// Bind first-token predicates to exact effective expression paths.
    /// Source admission belongs to the grammar compiler; model execution uses
    /// this same syntax-only program without running semantic actions in probes.
    pub fn compile_with_first_predicates(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
    ) -> Result<Self, String> {
        Self::compile_predicates(grammar, predicates, false, None)
    }
    /// Analyze recursive alternatives before admitting first-token commitment.
    /// Existing profiles use `compile_with_first_predicates` and retain rejection.
    pub fn compile_with_recursive_first_predicates(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
    ) -> Result<Self, String> {
        Self::compile_predicates(grammar, predicates, true, None)
    }
    pub(super) fn compile_observed(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: super::AnalysisObservation<'_>,
    ) -> Result<Self, String> {
        Self::compile_predicates(grammar, predicates, recursive, Some(observation))
    }
    fn compile_predicates(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: Option<super::AnalysisObservation<'_>>,
    ) -> Result<Self, String> {
        Self::compile_predicates_impl(grammar, predicates, recursive, observation, None)
    }
    pub(super) fn compile_certified_repeats(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: Option<super::AnalysisObservation<'_>>,
        certificates: &mut RepeatCertificates,
    ) -> Result<Self, String> {
        if !matches!(
            grammar.profile,
            super::Profile::NativeV74
                | super::Profile::NativeV75
                | super::Profile::NativeV76
                | super::Profile::NativeV77
                | super::Profile::NativeV78
                | super::Profile::NativeV79
                | super::Profile::NativeV80
                | super::Profile::NativeV81
                | super::Profile::NativeV82
        ) {
            return Err("Source repeat certificates require their explicit profile".into());
        }
        Self::compile_predicates_impl(
            grammar,
            predicates,
            recursive,
            observation,
            Some(certificates),
        )
    }
    #[allow(clippy::too_many_arguments)] // Same canonical worker; transient diagnostic only.
    pub(super) fn compile_with_recursive_frontier_order_pool(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: Option<super::AnalysisObservation<'_>>,
        certificates: Option<&mut RepeatCertificates>,
        order: RecursiveFrontierOrder,
        pool: Option<&CompilerPoolDiagnostic>,
    ) -> Result<Self, String> {
        if order != RecursiveFrontierOrder::Historical
            && grammar.profile != super::Profile::NativeV80
        {
            return Err("Recursive frontier selection requires NativeV80".into());
        }
        Self::compile_predicates_impl_frontier_selected_pool(
            grammar,
            predicates,
            recursive,
            observation,
            certificates,
            order,
            pool,
        )
    }
    fn compile_predicates_impl(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: Option<super::AnalysisObservation<'_>>,
        certificates: Option<&mut RepeatCertificates>,
    ) -> Result<Self, String> {
        Self::compile_predicates_impl_frontier_selected(
            grammar,
            predicates,
            recursive,
            observation,
            certificates,
            RecursiveFrontierOrder::Historical,
        )
    }
    #[allow(clippy::too_many_arguments)] // Same worker plus explicit transient search order.
    fn compile_predicates_impl_frontier_selected(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: Option<super::AnalysisObservation<'_>>,
        certificates: Option<&mut RepeatCertificates>,
        order: RecursiveFrontierOrder,
    ) -> Result<Self, String> {
        Self::compile_predicates_impl_frontier_selected_pool(
            grammar,
            predicates,
            recursive,
            observation,
            certificates,
            order,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)] // Same canonical worker; transient diagnostic only.
    pub(super) fn compile_runtime_guarded_linear_repeats(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        observation: Option<super::AnalysisObservation<'_>>,
        certificates: Option<&mut RepeatCertificates>,
        admission: &mut RuntimeGuardedAdmission,
    ) -> Result<Self, String> {
        if !grammar.profile.supports_guarded_runtime() {
            return Err("Runtime guarded admission requires NativeV80 or NativeV82".into());
        }
        Self::compile_predicates_impl_prediction_policy::<true>(
            grammar,
            predicates,
            true,
            observation,
            certificates,
            RecursiveFrontierOrder::Historical,
            None,
            Some(admission),
        )
    }
    fn compile_predicates_impl_frontier_selected_pool(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: Option<super::AnalysisObservation<'_>>,
        certificates: Option<&mut RepeatCertificates>,
        order: RecursiveFrontierOrder,
        pool: Option<&CompilerPoolDiagnostic>,
    ) -> Result<Self, String> {
        Self::compile_predicates_impl_prediction_policy::<true>(
            grammar,
            predicates,
            recursive,
            observation,
            certificates,
            order,
            pool,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn compile_predicates_impl_prediction_policy<const REUSE_GUARD_FACTS: bool>(
        grammar: &Grammar,
        predicates: &BTreeSet<String>,
        recursive: bool,
        observation: Option<super::AnalysisObservation<'_>>,
        mut certificates: Option<&mut RepeatCertificates>,
        order: RecursiveFrontierOrder,
        pool: Option<&CompilerPoolDiagnostic>,
        mut runtime: Option<&mut RuntimeGuardedAdmission>,
    ) -> Result<Self, String> {
        if matches!(
            grammar.profile,
            super::Profile::NativeV74
                | super::Profile::NativeV75
                | super::Profile::NativeV76
                | super::Profile::NativeV77
                | super::Profile::NativeV78
                | super::Profile::NativeV79
                | super::Profile::NativeV80
                | super::Profile::NativeV81
                | super::Profile::NativeV82
        ) && let Some(work) = observation.and_then(|context| context.recursive_work)
        {
            work.coverage(
                super::admission_observation::Coverage::RepeatCertificateAnalysisUninstrumented,
            );
        }
        if matches!(
            grammar.profile,
            super::Profile::NativeV75
                | super::Profile::NativeV76
                | super::Profile::NativeV77
                | super::Profile::NativeV78
                | super::Profile::NativeV79
                | super::Profile::NativeV80
                | super::Profile::NativeV81
                | super::Profile::NativeV82
        ) && let Some(work) = observation.and_then(|context| context.recursive_work)
        {
            work.coverage(
                super::admission_observation::Coverage::CallFreeRelativeClosureUninstrumented,
            );
        }
        if matches!(
            grammar.profile,
            super::Profile::NativeV76
                | super::Profile::NativeV77
                | super::Profile::NativeV78
                | super::Profile::NativeV79
                | super::Profile::NativeV80
                | super::Profile::NativeV81
                | super::Profile::NativeV82
        ) && let Some(work) = observation.and_then(|context| context.recursive_work)
        {
            work.coverage(
                super::admission_observation::Coverage::AdjacentClosureSourceUninstrumented,
            );
        }
        let work_budget = runtime
            .as_ref()
            .map_or(grammar.analysis_work_budget, |a| a.work_budget());
        let work_limit = work_budget.units();
        let mut prepared_guards = runtime
            .as_ref()
            .filter(|admission| {
                REUSE_GUARD_FACTS
                    && matches!(
                        admission.policy(),
                        RuntimeGuardedPolicy::StrictCompletionScopes
                            | RuntimeGuardedPolicy::InputCheckedCompletionScopes
                    )
            })
            .map(|_| guard_facts::GuardFacts::new(grammar));
        let mut first_guards = BTreeMap::new();
        let mut unresolved = predicates.clone();
        let mut budget = work_limit;
        if !predicates.is_empty() {
            for (name, rule) in &grammar.rules {
                let prepared = prepared_guards.as_mut().zip(runtime.as_deref_mut());
                let collected = match prepared {
                    Some(prepared) => collect_guards_with_facts_and_budget(
                        &rule.body,
                        grammar,
                        &format!("rule/{name}"),
                        &mut unresolved,
                        &mut first_guards,
                        &mut budget,
                        (0, recursive, work_budget),
                        Some(prepared),
                    ),
                    None => collect_guards(
                        &rule.body,
                        grammar,
                        &format!("rule/{name}"),
                        &mut unresolved,
                        &mut first_guards,
                        &mut budget,
                        (0, recursive, work_budget),
                    ),
                };
                observe_parser_phase(
                    collected,
                    grammar,
                    observation,
                    super::admission_observation::Phase::ParserGuardCollection,
                    (Some(name), None),
                    (Some(work_limit - budget), None),
                )?;
            }
        }
        if !unresolved.is_empty() {
            return Err("Unknown first-token predicate expression path".into());
        }
        let mut result = Self {
            allow_empty_choices: grammar.profile.has_constant_guards(),
            ordered_guard_choices: grammar.profile == super::Profile::NativeV82,
            call_depth: u16::try_from(grammar.prediction_call_depth())
                .map_err(|_| "Prediction call depth exceeds its storage")?,
            states: Vec::new(),
            rules: BTreeMap::new(),
            decisions: BTreeMap::new(),
            first_guards,
            recursive_decisions: BTreeSet::new(),
            runtime_requirement: None,
        };
        // Reuse the existing source-checked decision map: older profiles add no
        // decision records and retain their exact serialized program. The typed
        // None requirement holder growth is checked separately from wire shape.
        if grammar.profile.has_durable_documents() {
            result.decisions.insert(
                "@document-recovery".into(),
                Decision {
                    entries: Vec::new(),
                    exit: None,
                },
            );
        }
        for name in grammar.rules.keys() {
            let start = observe_parser_phase(
                result.state(),
                grammar,
                observation,
                super::admission_observation::Phase::ParserRuleStates,
                (Some(name), None),
                (None, Some(result.states.len())),
            )?;
            let end = observe_parser_phase(
                result.state(),
                grammar,
                observation,
                super::admission_observation::Phase::ParserRuleStates,
                (Some(name), None),
                (None, Some(result.states.len())),
            )?;
            result.states[end].rule_stop = true;
            result.rules.insert(name.clone(), (start, end));
        }
        let entry_eof = if !(matches!(
            grammar.profile,
            super::Profile::NativeV51
                | super::Profile::NativeV52
                | super::Profile::NativeV53
                | super::Profile::NativeV54
                | super::Profile::NativeV55
                | super::Profile::NativeV56
                | super::Profile::NativeV57
                | super::Profile::NativeV58
                | super::Profile::NativeV59
                | super::Profile::NativeV60
                | super::Profile::NativeV61
                | super::Profile::NativeV62
                | super::Profile::NativeV63
                | super::Profile::NativeV64
                | super::Profile::NativeV65
                | super::Profile::NativeV66
                | super::Profile::NativeV67
                | super::Profile::NativeV68
                | super::Profile::NativeV69
                | super::Profile::NativeV70
                | super::Profile::NativeV71
                | super::Profile::NativeV72
                | super::Profile::NativeV73
                | super::Profile::NativeV74
                | super::Profile::NativeV75
                | super::Profile::NativeV76
                | super::Profile::NativeV77
                | super::Profile::NativeV78
                | super::Profile::NativeV79
                | super::Profile::NativeV80
                | super::Profile::NativeV81
                | super::Profile::NativeV82
        ) && grammar.entry.is_empty())
        {
            let entry = result
                .rules
                .get(&grammar.entry)
                .ok_or("Missing parser entry")?
                .1;
            let eof = observe_parser_phase(
                result.state(),
                grammar,
                observation,
                super::admission_observation::Phase::ParserEntryStates,
                (Some(&grammar.entry), None),
                (None, Some(result.states.len())),
            )?;
            let accepted = observe_parser_phase(
                result.state(),
                grammar,
                observation,
                super::admission_observation::Phase::ParserEntryStates,
                (Some(&grammar.entry), None),
                (None, Some(result.states.len())),
            )?;
            result.states[accepted].accepting = true;
            result.states[entry].follow.push(eof);
            result.states[eof]
                .edges
                .push(Edge::Token(PredictionSymbol::End, accepted));
            Some(eof)
        } else {
            None
        };
        // Source-bound wildcard composition retains unused inherited rules in
        // the definition graph. Their callers must not contribute FOLLOW paths
        // to decisions in fragments reachable from the actual source entry.
        // Keep all rule/decision metadata and ordinary-profile behavior intact.
        let mut reachable = BTreeSet::new();
        if grammar.rules.values().any(|rule| rule.wildcard) {
            let mut pending = BTreeSet::from([grammar.entry.clone()]);
            while let Some(name) = pending.pop_first() {
                if !reachable.insert(name.clone()) {
                    continue;
                }
                if let Some(rule) = grammar.rules.get(&name) {
                    let calls = super::follow::calls(&rule.body, &mut pending, &mut budget);
                    observe_parser_phase(
                        calls,
                        grammar,
                        observation,
                        super::admission_observation::Phase::ParserReachability,
                        (Some(&name), None),
                        (Some(work_limit - budget), Some(result.states.len())),
                    )?;
                }
            }
        }
        // This is the SAME pool later used by recursive classification. New
        // source binding fees are consumed now and never reset at that phase.
        let mut analysis_remaining = work_limit;
        if let Some(admission) = runtime.as_deref_mut() {
            admission.begin_analysis_work(analysis_remaining);
        }
        let pool_work =
            pool.map(|capture| PoolWork::new_with_topology(analysis_remaining, capture));
        let pool_work = pool_work.as_ref();
        let pool_ordinal = match (pool, observation) {
            (Some(capture), Some(context)) => capture.begin(context.stage, context.entry, order),
            (Some(capture), None) => {
                capture.unavailable();
                None
            }
            _ => None,
        };
        let pool_root =
            pool_work.and_then(|work| work.enter(PoolBlock::PoolRemainder, analysis_remaining));
        let exact = observation
            .and_then(|context| context.adjacent_work)
            .filter(|work| {
                if grammar.profile == super::Profile::NativeV76 {
                    true
                } else {
                    work.unsupported_profile();
                    false
                }
            });
        if let (Some(work), Some(context)) = (exact, observation) {
            work.begin(context.stage, context.entry, analysis_remaining);
        }
        // Capture only the Result exit; the original pool, body and error order
        // stay shared. Earlier guard/FOLLOW pools are intentionally not counted.
        let pool_result = (|| {
            if let Some(work) = observation.and_then(|context| context.recursive_work) {
                work.selected_static_prepare(
                    grammar.profile == super::Profile::NativeV80
                        && order == RecursiveFrontierOrder::Historical,
                );
            }
            let mut call_free = (recursive
                && matches!(
                    grammar.profile,
                    super::Profile::NativeV75
                        | super::Profile::NativeV76
                        | super::Profile::NativeV77
                        | super::Profile::NativeV78
                        | super::Profile::NativeV79
                        | super::Profile::NativeV80
                        | super::Profile::NativeV81
                        | super::Profile::NativeV82
                ))
            .then(CallFreeCandidates::default);
            {
                // This private collection retains the SAME admission borrow through
                // graph construction and canonical nullable qualification.
                let mut inventory = match runtime.as_deref_mut() {
                    Some(admission) => Some(nullable_inventory::Collection::new(
                        grammar,
                        admission,
                        &mut analysis_remaining,
                    )?),
                    None => None,
                };
                let mut disconnected = BTreeSet::new();
                let unordered_entries = super::unordered::initial_states(grammar.rules.keys());
                let mut unordered_first = BTreeMap::new();
                let mut nullable_unordered_groups = BTreeSet::new();
                for &name in &unordered_entries {
                    if let Some(group) = super::unordered::state_group(name)
                        && super::unordered::has_nullable_member(
                            name,
                            &grammar.rules[name].body,
                            grammar,
                            &mut unordered_first,
                            &mut analysis_remaining,
                        )?
                    {
                        nullable_unordered_groups.insert(group);
                    }
                }
                for (name, rule) in &grammar.rules {
                    let (start, end) =
                        *result.rules.get(name).ok_or("Missing parser rule states")?;
                    let first = result.states.len();
                    let graph_scope = pool_work.and_then(|work| {
                        work.enter(PoolBlock::GraphSourceBinding, analysis_remaining)
                    });
                    let certificates = certificates.as_deref_mut();
                    let inventory = inventory
                        .as_mut()
                        .and_then(nullable_inventory::Collection::builder);
                    let mut repeat_context = if certificates.is_some() || inventory.is_some() {
                        Some(GraphBuildContext {
                            grammar,
                            owner: name,
                            rule,
                            certificates,
                            inventory,
                            remaining: &mut analysis_remaining,
                            exact,
                        })
                    } else {
                        None
                    };
                    let saw_call = std::cell::Cell::new(false);
                    let graph = result
                        .expression(
                            &rule.body,
                            start,
                            end,
                            &format!("rule/{name}"),
                            (Some(grammar), 0, repeat_context.as_mut(), None),
                            call_free.as_ref().map(|_| &saw_call),
                        )
                        .map(|()| {
                            // Unordered membership is checked after commitment.
                            // Lookahead can exit the syntactic member loop.
                            // Optional states already have an explicit exit in
                            // the lowered choice. Keep its decision fan-out exact.
                            if super::unordered::required_state(name, &rule.body) {
                                result.epsilon(start, end);
                                if unordered_entries.contains(name.as_str()) {
                                    result.decisions.insert(
                                        format!("@unordered-entry/{start}/recovery"),
                                        Decision {
                                            entries: vec![start, end],
                                            exit: None,
                                        },
                                    );
                                }
                            }
                        })
                        .and_then(|()| {
                            if super::unordered::state_group(name)
                                .or_else(|| name.strip_suffix(".required"))
                                .is_some_and(|group| nullable_unordered_groups.contains(group))
                            {
                                result.states[start].nullable_unordered_member =
                                    super::unordered::has_nullable_member(
                                        name,
                                        &rule.body,
                                        grammar,
                                        &mut unordered_first,
                                        &mut analysis_remaining,
                                    )?;
                                // Removing a member changes eligibility within the
                                // group, while the token used to select stays the same.
                                if let Some(first) = result
                                    .decisions
                                    .get(&format!("rule/{name}/choice"))
                                    .and_then(|decision| decision.entries.first())
                                {
                                    result.states[*first].nullable_unordered_member = true;
                                }
                            }
                            Ok(())
                        })
                        .and_then(|()| match call_free.as_mut() {
                            Some(candidates) => {
                                if exact.is_some() {
                                    candidates.record_rule_observed(
                                        start,
                                        end,
                                        saw_call.get(),
                                        &mut analysis_remaining,
                                        exact,
                                    )
                                } else {
                                    candidates.record_rule(
                                        start,
                                        end,
                                        saw_call.get(),
                                        &mut analysis_remaining,
                                    )
                                }
                            }
                            None => Ok(()),
                        });
                    if let Some(work) = pool_work {
                        work.leave(graph_scope, analysis_remaining, graph.is_ok());
                    }
                    observe_parser_phase(
                        graph,
                        grammar,
                        observation,
                        super::admission_observation::Phase::ParserRuleGraph,
                        (Some(name), None),
                        (
                            (matches!(
                                grammar.profile,
                                super::Profile::NativeV74
                                    | super::Profile::NativeV75
                                    | super::Profile::NativeV76
                                    | super::Profile::NativeV77
                                    | super::Profile::NativeV78
                                    | super::Profile::NativeV79
                                    | super::Profile::NativeV80
                                    | super::Profile::NativeV81
                                    | super::Profile::NativeV82
                            ))
                            .then_some(work_limit - analysis_remaining),
                            Some(result.states.len()),
                        ),
                    )?;
                    if let Some(work) = observation.and_then(|context| context.recursive_work) {
                        // Existing builder IDs only; no new graph/source lookup.
                        work.selected_static_rule(name, [start, end, first, result.states.len()]);
                    }
                    if !reachable.is_empty() && !reachable.contains(name) {
                        disconnected.extend([start, end]);
                        disconnected.extend(first..result.states.len());
                    }
                }
                for (name, rule) in &grammar.rules {
                    if grammar.profile == super::Profile::NativeV82
                        && super::unordered::member_group(name).is_some()
                        && rule.body.cardinality == '1'
                        && matches!(rule.body.kind, Kind::Sequence(_) | Kind::Alternative(_))
                        && super::first_sets::analyze_with_remaining(
                            &rule.body,
                            grammar,
                            0,
                            &mut analysis_remaining,
                        )?
                        .1
                    {
                        analysis_charge(&mut analysis_remaining)?;
                        result.bind_nullable_unordered_member(name);
                    }
                    if super::unordered::member_rule(name)
                        && let Some(callee) =
                            super::unordered::optional_member_callee(rule, grammar)
                        && let Some(first) = result
                            .decisions
                            .get(&format!("rule/{callee}/repeat"))
                            .and_then(|decision| decision.entries.first())
                    {
                        analysis_charge(&mut analysis_remaining)?;
                        result.states[*first].nullable_unordered_member = true;
                    }
                }
                if !disconnected.is_empty() {
                    for state in &mut result.states {
                        state.follow.retain(|target| !disconnected.contains(target));
                    }
                }
                if grammar.profile == super::Profile::NativeV82
                    && let Some(eof) = entry_eof
                {
                    // A parser rule has its own end-of-input entry as well
                    // as its authored callers. Each contributes a possible
                    // continuation when prediction has no live return stack.
                    for (name, rule) in &grammar.rules {
                        if rule.fragment || rule.wildcard {
                            continue;
                        }
                        let (_, stop) = result.rules[name];
                        if !result.states[stop].follow.contains(&eof) {
                            result.states[stop].follow.push(eof);
                        }
                    }
                }
                result.bind_unordered_member_selection(grammar, &mut analysis_remaining)?;
                result.bind_compact_branching_members(grammar, &mut analysis_remaining)?;
                if grammar.profile == super::Profile::NativeV82 && entry_eof.is_some() {
                    result
                        .bind_compact_unordered_continuations(grammar, &mut analysis_remaining)?;
                }
                if let Some(inventory) = inventory {
                    inventory
                        .collect_with_guard_facts(
                            grammar,
                            &result,
                            &mut analysis_remaining,
                            observation,
                            certificates.as_deref_mut(),
                            prepared_guards.as_ref(),
                        )
                        .map_err(|cause| {
                            format!("Runtime guarded candidate collection failed: {cause}")
                        })?;
                }
            }
            if let Some(admission) = runtime.as_deref_mut() {
                admission.prebind_multiway_choices(grammar, &result, &mut analysis_remaining)?;
            }
            let mut recursive_decisions = BTreeSet::new();
            if recursive {
                let mut templates = call_free.map(|candidates| candidates.freeze(&result.states));
                let mut witnesses = BTreeMap::new();
                // Native80 exposes only the seven existing canonical worker
                // categories on explicit request. Source, template, geometric,
                // frontier-adoption and range-lookup fees remain outside them.
                // Coverage stays AdjacentClosureSourceUninstrumented; neither
                // the old V76 exact sidecar nor whole-pool conservation is granted.
                let measured = observation
                    .and_then(|context| context.recursive_work)
                    .filter(|_| {
                        !matches!(
                            grammar.profile,
                            super::Profile::NativeV74
                                | super::Profile::NativeV75
                                | super::Profile::NativeV76
                                | super::Profile::NativeV77
                                | super::Profile::NativeV78
                                | super::Profile::NativeV79
                        )
                    });
                if let (Some(work), Some(context)) = (measured, observation) {
                    work.begin_program(context.stage, analysis_remaining);
                }
                let emitted = (grammar.profile == super::Profile::NativeV82)
                    .then(|| super::emitted_parser_rules(grammar));
                let mut rule_local_keyword_entries = Vec::new();
                let analysis_result = (|| {
                    for (path, decision) in &result.decisions {
                        if let Some(capture) = pool {
                            capture.decision(path);
                        }
                        if !super::emitted_decision(emitted.as_ref(), path)
                            || result.is_ordered_unordered_decision(path)
                        {
                            continue;
                        }
                        // Recovery records retain expression continuations for the
                        // separate recovery API. They do not select parser branches.
                        // Old profiles keep their exact analysis/work/serialized path.
                        if grammar.profile.has_executable_recursive_analysis()
                            && !path.ends_with("/choice")
                            && !path.ends_with("/repeat")
                        {
                            if let Some(work) = measured {
                                work.skip(true);
                            }
                            continue;
                        }
                        if matches!(
                            grammar.profile,
                            super::Profile::NativeV79
                                | super::Profile::NativeV80
                                | super::Profile::NativeV81
                                | super::Profile::NativeV82
                        ) {
                            match pool_scope(
                                &mut analysis_remaining,
                                pool_work,
                                PoolBlock::NullableSourceQualification,
                                |remaining| {
                                    grammar.qualified_nullable_decision_with_finite_work(
                                        path, remaining,
                                    )
                                },
                            )? {
                                Some(super::QualifiedNullableDecision::FullRepeat(proof)) => {
                                    let entry = pool_scope(
                                        &mut analysis_remaining,
                                        pool_work,
                                        PoolBlock::NullableGraphProof,
                                        |remaining| {
                                            result.verify_productive_nullable_full_repeat(
                                                path,
                                                proof.callee(),
                                                proof.keyword(),
                                                remaining,
                                            )
                                        },
                                    )?;
                                    if grammar.profile == super::Profile::NativeV82 {
                                        analysis_charge(&mut analysis_remaining)?;
                                        rule_local_keyword_entries.push(entry);
                                    }
                                }
                                Some(super::QualifiedNullableDecision::KeywordOptional(proof)) => {
                                    pool_scope(
                                        &mut analysis_remaining,
                                        pool_work,
                                        PoolBlock::NullableGraphProof,
                                        |remaining| {
                                            result.verify_nullable_keyword_optional_binding(
                                                path,
                                                proof.owner(),
                                                proof.keyword(),
                                                remaining,
                                            )
                                        },
                                    )?;
                                }
                                None => {}
                            }
                        } else {
                            if matches!(
                                grammar.profile,
                                super::Profile::NativeV77
                                    | super::Profile::NativeV78
                                    | super::Profile::NativeV79
                                    | super::Profile::NativeV80
                                    | super::Profile::NativeV81
                                    | super::Profile::NativeV82
                            ) && let Some(proof) = grammar
                                .qualified_nullable_full_repeat_with_work(
                                    path,
                                    &mut analysis_remaining,
                                )?
                            {
                                result.verify_productive_nullable_full_repeat(
                                    path,
                                    proof.callee(),
                                    proof.keyword(),
                                    &mut analysis_remaining,
                                )?;
                            }
                            if matches!(
                                grammar.profile,
                                super::Profile::NativeV77
                                    | super::Profile::NativeV78
                                    | super::Profile::NativeV79
                                    | super::Profile::NativeV80
                                    | super::Profile::NativeV81
                                    | super::Profile::NativeV82
                            ) && let Some(proof) = grammar
                                .qualified_nullable_keyword_optional_with_work(
                                    path,
                                    &mut analysis_remaining,
                                )?
                            {
                                result.verify_nullable_keyword_optional_binding(
                                    path,
                                    proof.owner(),
                                    proof.keyword(),
                                    &mut analysis_remaining,
                                )?;
                            }
                        }
                        if let Some(admission) = runtime.as_deref() {
                            analysis_charge(&mut analysis_remaining)?; // new typed-obligation map lookup
                            if admission.contains(path)
                                || admission.conditional_choice_with_remaining(
                                    path,
                                    &mut analysis_remaining,
                                )?
                            {
                                // Compiler-owned exact source/graph candidate;
                                // its required proof must seal before publication.
                                // No recursion/priority classification is manufactured.
                                continue;
                            }
                        }
                        let guarded = decision.entries.iter().any(|entry| {
                            result.states[*entry]
                                .edges
                                .iter()
                                .any(|edge| matches!(edge, Edge::First { .. } | Edge::Full { .. }))
                        });
                        if !guarded {
                            if let Some(work) = measured {
                                work.skip(false);
                            }
                            continue;
                        }
                        if let (Some(work), Some(context)) = (measured, observation) {
                            work.begin_decision(grammar, context.entry, path);
                            work.selected_static_begin(path, analysis_remaining);
                        }
                        if let Some(work) = exact {
                            work.decision(path);
                        }
                        let certificate_scope = pool_work.and_then(|work| {
                            work.enter(PoolBlock::RepeatCertificate, analysis_remaining)
                        });
                        let certified = match certificates.as_deref_mut() {
                            Some(certificates) => {
                                if exact.is_some() {
                                    result.certified_repeat_is_nonconflicting_observed(
                                        path,
                                        decision,
                                        grammar,
                                        certificates,
                                        &mut analysis_remaining,
                                        exact,
                                    )
                                } else {
                                    result.certified_repeat_is_nonconflicting(
                                        path,
                                        decision,
                                        grammar,
                                        certificates,
                                        &mut analysis_remaining,
                                    )
                                }
                            }
                            None => Ok(false),
                        };
                        if let Some(work) = pool_work {
                            work.leave(certificate_scope, analysis_remaining, certified.is_ok());
                        }
                        let classifier_scope = pool_work.and_then(|work| {
                            work.enter(PoolBlock::ClassifierRemainder, analysis_remaining)
                        });
                        let decision_result = match certified {
                            Ok(true) => Ok(false),
                            Ok(false)
                                if grammar.profile == super::Profile::NativeV80
                                    && order == RecursiveFrontierOrder::BreadthFirstSharedTokenProbe =>
                            {
                                result.multiple_recursive_alternatives_with_probe::<
                                    adjacent::GeometricAdjacentQueue<'_>,
                                    frontier::AdoptFrontiers,
                                    true,
                                    partial_token_probe::FirstSharedToken,
                                >(
                                    decision,
                                    &mut analysis_remaining,
                                    true,
                                    &mut witnesses,
                                    false,
                                    (true, measured, templates.as_mut(), exact),
                                    &mut partial_token_probe::FirstSharedToken::new(false),
                                )
                            }
                            Ok(false)
                                if grammar.profile == super::Profile::NativeV80
                                    && order == RecursiveFrontierOrder::BreadthFirstTransparentChains =>
                            {
                                result.multiple_recursive_alternatives_with_frontiers::<
                                    transparent_chain::ChainQueue<'_>,
                                    frontier::AdoptFrontiers,
                                    true,
                                >(
                                    decision,
                                    &mut analysis_remaining,
                                    true,
                                    &mut witnesses,
                                    false,
                                    (true, measured, templates.as_mut(), exact),
                                )
                            }
                            Ok(false)
                                if grammar.profile == super::Profile::NativeV80
                                    && order == RecursiveFrontierOrder::BreadthFirstSharedCallPorts =>
                            {
                                result.multiple_recursive_alternatives_with_shared_call_ports(
                                    decision,&mut analysis_remaining,true,&mut witnesses,false,
                                    (true,measured,templates.as_mut(),exact),pool_work,
                                )
                            }
                            Ok(false)
                                if grammar.profile == super::Profile::NativeV80
                                    && order == RecursiveFrontierOrder::BreadthFirstComposedTransparentPorts =>
                            {
                                result.multiple_recursive_alternatives_with_frontiers_pool::<
                                    transparent_ports::BorrowedComponentPortQueue<'_>,
                                    frontier::AdoptFrontiers,
                                    true,
                                >(
                                    decision,
                                    &mut analysis_remaining,
                                    true,
                                    &mut witnesses,
                                    false,
                                    (true, measured, templates.as_mut(), exact),
                                pool_work,
)
                            }
                            Ok(false)
                                if grammar.profile == super::Profile::NativeV80
                                    && order == RecursiveFrontierOrder::BreadthFirstTransparentPorts =>
                            {
                                result.multiple_recursive_alternatives_with_frontiers_pool::<
                                    transparent_ports::PortQueue<'_>,
                                    frontier::AdoptFrontiers,
                                    true,
                                >(
                                    decision,
                                    &mut analysis_remaining,
                                    true,
                                    &mut witnesses,
                                    false,
                                    (true, measured, templates.as_mut(), exact),
                                pool_work,
)
                            }
                            Ok(false) if grammar.profile == super::Profile::NativeV80 => result
                                .multiple_recursive_alternatives_with_frontiers_pool::<
                                    adjacent::GeometricAdjacentQueue<'_>,
                                    frontier::AdoptFrontiers,
                                    true,
                                >(
                                    decision,
                                    &mut analysis_remaining,
                                    true,
                                    &mut witnesses,
                                    order == RecursiveFrontierOrder::Historical,
                                    (true, measured, templates.as_mut(), exact),
                                    pool_work,
                                ),
                            Ok(false) => result
                                .multiple_recursive_alternatives_with_queue_mode_observed(
                                    decision,
                                    &mut analysis_remaining,
                                    matches!(
                                        grammar.profile,
                                        super::Profile::NativeV38
                                            | super::Profile::NativeV39
                                            | super::Profile::NativeV40
                                            | super::Profile::NativeV41
                                            | super::Profile::NativeV42
                                            | super::Profile::NativeV43
                                            | super::Profile::NativeV44
                                            | super::Profile::NativeV45
                                            | super::Profile::NativeV46
                                            | super::Profile::NativeV47
                                            | super::Profile::NativeV48
                                            | super::Profile::NativeV49
                                            | super::Profile::NativeV50
                                            | super::Profile::NativeV51
                                            | super::Profile::NativeV52
                                            | super::Profile::NativeV53
                                            | super::Profile::NativeV54
                                            | super::Profile::NativeV55
                                            | super::Profile::NativeV56
                                            | super::Profile::NativeV57
                                            | super::Profile::NativeV58
                                            | super::Profile::NativeV59
                                            | super::Profile::NativeV60
                                            | super::Profile::NativeV61
                                            | super::Profile::NativeV62
                                            | super::Profile::NativeV63
                                            | super::Profile::NativeV64
                                            | super::Profile::NativeV65
                                            | super::Profile::NativeV66
                                            | super::Profile::NativeV67
                                            | super::Profile::NativeV68
                                            | super::Profile::NativeV69
                                            | super::Profile::NativeV70
                                            | super::Profile::NativeV71
                                            | super::Profile::NativeV72
                                            | super::Profile::NativeV73
                                            | super::Profile::NativeV74
                                            | super::Profile::NativeV75
                                            | super::Profile::NativeV76
                                            | super::Profile::NativeV77
                                            | super::Profile::NativeV78
                                            | super::Profile::NativeV79 | super::Profile::NativeV80 | super::Profile::NativeV81 | super::Profile::NativeV82
                                    ),
                                    &mut witnesses,
                                    matches!(
                                        grammar.profile,
                                        super::Profile::NativeV39
                                            | super::Profile::NativeV40
                                            | super::Profile::NativeV41
                                            | super::Profile::NativeV42
                                            | super::Profile::NativeV43
                                            | super::Profile::NativeV44
                                            | super::Profile::NativeV45
                                            | super::Profile::NativeV46
                                            | super::Profile::NativeV47
                                            | super::Profile::NativeV48
                                            | super::Profile::NativeV49
                                            | super::Profile::NativeV50
                                            | super::Profile::NativeV51
                                            | super::Profile::NativeV52
                                            | super::Profile::NativeV53
                                            | super::Profile::NativeV54
                                            | super::Profile::NativeV55
                                            | super::Profile::NativeV56
                                            | super::Profile::NativeV57
                                            | super::Profile::NativeV58
                                            | super::Profile::NativeV59
                                            | super::Profile::NativeV60
                                            | super::Profile::NativeV61
                                            | super::Profile::NativeV62
                                            | super::Profile::NativeV63
                                            | super::Profile::NativeV64
                                            | super::Profile::NativeV65
                                            | super::Profile::NativeV66
                                            | super::Profile::NativeV67
                                            | super::Profile::NativeV68
                                            | super::Profile::NativeV69
                                            | super::Profile::NativeV70
                                            | super::Profile::NativeV71
                                            | super::Profile::NativeV72
                                            | super::Profile::NativeV73
                                            | super::Profile::NativeV74
                                            | super::Profile::NativeV75
                                            | super::Profile::NativeV76
                                            | super::Profile::NativeV77
                                            | super::Profile::NativeV78
                                            | super::Profile::NativeV79 | super::Profile::NativeV80 | super::Profile::NativeV81 | super::Profile::NativeV82
                                    ),
                                    (
                                        matches!(
                                            grammar.profile,
                                            super::Profile::NativeV73
                                                | super::Profile::NativeV74
                                                | super::Profile::NativeV75
                                                | super::Profile::NativeV76
                                                | super::Profile::NativeV77
                                                | super::Profile::NativeV78
                                                | super::Profile::NativeV79 | super::Profile::NativeV80 | super::Profile::NativeV81 | super::Profile::NativeV82
                                        ),
                                        measured,
                                        templates.as_mut(),
                                        (
                                            matches!(
                                                grammar.profile,
                                                super::Profile::NativeV76
                                                    | super::Profile::NativeV77
                                                    | super::Profile::NativeV78
                                                    | super::Profile::NativeV79 | super::Profile::NativeV80 | super::Profile::NativeV81 | super::Profile::NativeV82
                                            ),
                                            matches!(
                                                grammar.profile,
                                                super::Profile::NativeV78
                                                    | super::Profile::NativeV79 | super::Profile::NativeV80 | super::Profile::NativeV81 | super::Profile::NativeV82
                                            ),
                                        ),
                                        exact,
                                    ),
                                ),
                            Err(error) => Err(error),
                        };
                        if let Some(work) = pool_work {
                            work.leave(
                                classifier_scope,
                                analysis_remaining,
                                decision_result.is_ok(),
                            );
                        }
                        if let Some(work) = measured {
                            work.selected_static_end(analysis_remaining, decision_result.is_err());
                            work.end_decision(&decision_result);
                        }
                        if observe_parser_phase(
                            decision_result,
                            grammar,
                            observation,
                            super::admission_observation::Phase::ParserRecursiveAnalysis,
                            (path.split('/').nth(1), Some(path)),
                            (
                                Some(work_limit - analysis_remaining),
                                Some(result.states.len()),
                            ),
                        )? {
                            recursive_decisions.insert(path.clone());
                        }
                    }
                    Ok::<(), String>(())
                })();
                if let Some(work) = measured {
                    work.end_program(analysis_remaining, analysis_result.is_ok());
                }
                analysis_result.map_err(|cause| {
                    if runtime.is_some() {
                        format!("Runtime guarded static remainder failed: {cause}")
                    } else {
                        cause
                    }
                })?;
                for entry in rule_local_keyword_entries {
                    result.states[entry].rule_local_keyword_optional = true;
                }
            }
            result.recursive_decisions = recursive_decisions;
            if let Some(admission) = runtime {
                admission
                    .seal_native_generated(grammar, &mut result, &mut analysis_remaining)
                    .map_err(|cause| format!("Runtime guarded sealing failed: {cause}"))?;
            }
            Ok(result)
        })();
        if let Some(work) = exact {
            work.end(analysis_remaining, pool_result.is_ok());
        }
        if let Some(work) = pool_work {
            work.leave(pool_root, analysis_remaining, pool_result.is_ok());
            work.end(analysis_remaining, pool_result.is_ok());
            if let (Some(capture), Some(ordinal)) = (pool, pool_ordinal) {
                capture.finish(ordinal, work.snapshot());
            }
        }
        pool_result
    }
    // Discover recursion only along still-conflicting token prefixes. Merely
    // reaching a recursive rule in a uniquely selected alternative is harmless.
    fn multiple_recursive_alternatives(
        &self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured): (bool, Option<&RecursiveAnalysisCounters>),
    ) -> Result<bool, String> {
        self.multiple_recursive_alternatives_impl(
            decision,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, None),
        )
    }
    fn multiple_recursive_alternatives_with_templates(
        &self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
        ),
    ) -> Result<bool, String> {
        if templates.is_none() {
            return self.multiple_recursive_alternatives(
                decision,
                remaining,
                shared_recursion,
                witnesses,
                depth_first,
                (unique_closure, measured),
            );
        }
        self.multiple_recursive_alternatives_impl(
            decision,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates),
        )
    }
    fn multiple_recursive_alternatives_with_queue_mode_observed(
        &self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        context: AdjacentAnalysisContext<'_, '_, '_, '_>,
    ) -> Result<bool, String> {
        let (unique, measured, templates, (adjacent, geometric), exact) = context;
        let context = (unique, measured, templates);
        if adjacent {
            if !context.0 {
                return Err("Adjacent closure batching requires exact-key reservations".into());
            }
            if geometric {
                return self.multiple_recursive_alternatives_with_frontiers::<
                    adjacent::GeometricAdjacentQueue<'_>, frontier::AdoptFrontiers, false,
                >(
                    decision,
                    remaining,
                    shared_recursion,
                    witnesses,
                    depth_first,
                    (context.0, context.1, context.2, exact),
                );
            }
            self.multiple_recursive_alternatives_with_queue_observed::<adjacent::AdjacentQueue<'_>>(
                decision,
                remaining,
                shared_recursion,
                witnesses,
                depth_first,
                (context.0, context.1, context.2, exact),
            )
        } else {
            self.multiple_recursive_alternatives_with_templates(
                decision,
                remaining,
                shared_recursion,
                witnesses,
                depth_first,
                context,
            )
        }
    }
    fn multiple_recursive_alternatives_impl(
        &self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
        ),
    ) -> Result<bool, String> {
        self.multiple_recursive_alternatives_with_queue::<VecDeque<AnalysisConfiguration>>(
            decision,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates),
        )
    }
    fn multiple_recursive_alternatives_with_queue<'graph, Q: adjacent::ClosureQueue<'graph>>(
        &'graph self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
        ),
    ) -> Result<bool, String> {
        self.multiple_recursive_alternatives_with_queue_observed::<Q>(
            decision,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates, None),
        )
    }
    fn multiple_recursive_alternatives_with_queue_observed<
        'graph,
        Q: adjacent::ClosureQueue<'graph>,
    >(
        &'graph self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
    ) -> Result<bool, String> {
        self.multiple_recursive_alternatives_with_frontiers::<Q, frontier::LegacyFrontiers, false>(
            decision,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates, exact),
        )
    }
    fn multiple_recursive_alternatives_with_frontiers<
        'graph,
        Q: adjacent::ClosureQueue<'graph>,
        F: frontier::FrontierPolicy,
        const REUSE_WITNESS_BOUNDS: bool,
    >(
        &'graph self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
    ) -> Result<bool, String> {
        self.multiple_recursive_alternatives_with_frontiers_pool::<Q, F, REUSE_WITNESS_BOUNDS>(
            decision,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates, exact),
            None,
        )
    }
    #[allow(clippy::too_many_arguments)] // Same canonical worker; transient diagnostic only.
    fn multiple_recursive_alternatives_with_frontiers_pool<
        'graph,
        Q: adjacent::ClosureQueue<'graph>,
        F: frontier::FrontierPolicy,
        const REUSE_WITNESS_BOUNDS: bool,
    >(
        &'graph self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
        pool: Option<&PoolWork>,
    ) -> Result<bool, String> {
        self.multiple_recursive_alternatives_with_probe_pool::<Q, F, REUSE_WITNESS_BOUNDS, partial_token_probe::NoProbe>(
            decision, remaining, shared_recursion, witnesses, depth_first,
            (unique_closure, measured, templates, exact), &mut partial_token_probe::NoProbe,
        pool,
)
    }
    #[allow(clippy::too_many_arguments)]
    fn multiple_recursive_alternatives_with_shared_call_ports<'graph>(
        &'graph self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
        pool: Option<&PoolWork>,
    ) -> Result<bool, String> {
        let initial = decision
            .entries
            .iter()
            .enumerate()
            .map(|(alternative, state)| AnalysisConfiguration {
                state: *state,
                alternative,
                calls: analysis_calls::SharedCalls::empty(),
            })
            .collect();
        self.multiple_recursive_configurations_with_call_storage::<
            analysis_calls::SharedCalls,transparent_ports::SharedCallPortQueue<'graph>,
            frontier::AdoptFrontiers,true,partial_token_probe::NoProbe,
        >(initial,remaining,shared_recursion,witnesses,depth_first,
          (unique_closure,measured,templates,exact),&mut partial_token_probe::NoProbe,pool)
    }

    #[allow(clippy::too_many_arguments)] // Same worker plus one transient search policy.
    fn multiple_recursive_alternatives_with_probe<
        'graph,
        Q: adjacent::ClosureQueue<'graph>,
        F: frontier::FrontierPolicy,
        const REUSE_WITNESS_BOUNDS: bool,
        P: partial_token_probe::TokenProbe,
    >(
        &'graph self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
        probe: &mut P,
    ) -> Result<bool, String> {
        self.multiple_recursive_alternatives_with_probe_pool::<Q, F, REUSE_WITNESS_BOUNDS, P>(
            decision,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates, exact),
            probe,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)] // Same canonical worker; transient diagnostic only.
    fn multiple_recursive_alternatives_with_probe_pool<
        'graph,
        Q: adjacent::ClosureQueue<'graph>,
        F: frontier::FrontierPolicy,
        const REUSE_WITNESS_BOUNDS: bool,
        P: partial_token_probe::TokenProbe,
    >(
        &'graph self,
        decision: &Decision,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
        probe: &mut P,
        pool: Option<&PoolWork>,
    ) -> Result<bool, String> {
        let initial: BTreeSet<_> = decision
            .entries
            .iter()
            .enumerate()
            .map(|(alternative, state)| AnalysisConfiguration {
                state: *state,
                alternative,
                calls: Vec::new(),
            })
            .collect();
        self.multiple_recursive_configurations_with_frontiers_pool::<Q, F, REUSE_WITNESS_BOUNDS, P>(
            initial,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates, exact),
            probe,
            pool,
        )
    }
    #[allow(clippy::too_many_arguments)] // Exact full keys, same pool and one disabled/enabled policy.
    #[cfg(test)]
    fn multiple_recursive_configurations_with_frontiers<
        'graph,
        Q: adjacent::ClosureQueue<'graph>,
        F: frontier::FrontierPolicy,
        const REUSE_WITNESS_BOUNDS: bool,
        P: partial_token_probe::TokenProbe,
    >(
        &'graph self,
        initial: BTreeSet<AnalysisConfiguration>,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
        probe: &mut P,
    ) -> Result<bool, String> {
        self.multiple_recursive_configurations_with_frontiers_pool::<Q, F, REUSE_WITNESS_BOUNDS, P>(
            initial,
            remaining,
            shared_recursion,
            witnesses,
            depth_first,
            (unique_closure, measured, templates, exact),
            probe,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)] // Same canonical worker; transient diagnostic only.
    fn multiple_recursive_configurations_with_frontiers_pool<
        'graph,
        Q: adjacent::ClosureQueue<'graph>,
        F: frontier::FrontierPolicy,
        const REUSE_WITNESS_BOUNDS: bool,
        P: partial_token_probe::TokenProbe,
    >(
        &'graph self,
        initial: BTreeSet<AnalysisConfiguration>,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
        probe: &mut P,
        pool: Option<&PoolWork>,
    ) -> Result<bool, String> {
        self.multiple_recursive_configurations_with_call_storage::<analysis_calls::VecCalls,Q,F,REUSE_WITNESS_BOUNDS,P>(
            initial,remaining,shared_recursion,witnesses,depth_first,
            (unique_closure,measured,templates,exact),probe,pool,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn multiple_recursive_configurations_with_call_storage<
        'graph,
        C: analysis_calls::Calls,
        Q: adjacent::ClosureQueue<'graph, C>,
        F: frontier::FrontierPolicy<C>,
        const REUSE_WITNESS_BOUNDS: bool,
        P: partial_token_probe::TokenProbe<C>,
    >(
        &'graph self,
        initial: BTreeSet<AnalysisConfiguration<C>>,
        remaining: &mut usize,
        shared_recursion: bool,
        witnesses: &mut BTreeMap<(usize, usize), bool>,
        depth_first: bool,
        (unique_closure, measured, mut templates, exact): (
            bool,
            Option<&RecursiveAnalysisCounters>,
            Option<&mut CallFreeTemplates<'_>>,
            Option<&AdjacentWorkObservation>,
        ),
        probe: &mut P,
        pool: Option<&PoolWork>,
    ) -> Result<bool, String> {
        let mut call_storage = C::scope(remaining)?;
        let mut pending = <F as frontier::FrontierPolicy<C>>::initial(initial, remaining)?;
        let mut visited = BTreeSet::new();
        let mut recursive = BTreeSet::new();
        let mut truncated = false;
        let mut frontier = 0u64;
        while let Some(frontier_rows) = if depth_first {
            pending.pop_back()
        } else {
            pending.pop_front()
        } {
            let (configurations, paid_token) =
                <F as frontier::FrontierPolicy<C>>::take(frontier_rows);
            frontier = frontier.saturating_add(1);
            observed_recursive_charge(
                remaining,
                Work::FrontierPop,
                measured,
                exact,
                AdjacentCharge::FrontierPop,
            )?;
            if measured_condition(
                configurations
                    .iter()
                    .map(|c| c.alternative)
                    .collect::<BTreeSet<_>>()
                    .len()
                    < 2,
                false,
                measured,
            ) {
                continue;
            }
            // The default Vec facade has no new iteration/debit. The shared
            // representation prepays each new Rc copy before the same visited
            // snapshot is retained; no source/result authority is introduced.
            if C::SHARED {
                for row in &configurations {
                    row.calls.snapshot_copy_fee(&mut call_storage, remaining)?;
                }
            }
            if measured_condition(!visited.insert(configurations.clone()), true, measured) {
                continue;
            }
            let tokens = if let Some(state) = <F as frontier::FrontierPolicy<C>>::uniform_state(
                paid_token,
                &configurations,
                remaining,
            )? {
                // The visited snapshot is the exact full-key set already retained above.
                let (mut closure, mut closed) = frontier::bind_adoption(
                    configurations,
                    &visited,
                    &self.states,
                    state,
                    remaining,
                )?;
                self.analyze_frontier_pool::<C, _, _, REUSE_WITNESS_BOUNDS, P>(
                    &mut closure,
                    &mut closed,
                    FrontierAnalysis {
                        remaining,
                        witnesses,
                        recursive: &mut recursive,
                        truncated: &mut truncated,
                        templates: &mut templates,
                        shared_recursion,
                        unique_closure,
                        measured,
                        exact,
                        frontier,
                        pending_frontiers: pending.len(),
                    },
                    probe,
                    pool,
                    &mut call_storage,
                )?
            } else {
                let mut closed = BTreeSet::new();
                let mut closure = if unique_closure {
                    let mut closure = Q::empty(&self.states);
                    for row in configurations {
                        Q::schedule_observed(
                            row,
                            &mut closure,
                            &mut closed,
                            remaining,
                            (true, ScheduleSite::Seed, measured),
                            exact,
                        )?;
                    }
                    closure
                } else {
                    Q::unreserved(configurations, &self.states)?
                };
                self.analyze_frontier_pool::<C, _, _, REUSE_WITNESS_BOUNDS, P>(
                    &mut closure,
                    &mut closed,
                    FrontierAnalysis {
                        remaining,
                        witnesses,
                        recursive: &mut recursive,
                        truncated: &mut truncated,
                        templates: &mut templates,
                        shared_recursion,
                        unique_closure,
                        measured,
                        exact,
                        frontier,
                        pending_frontiers: pending.len(),
                    },
                    probe,
                    pool,
                    &mut call_storage,
                )?
            };
            let Some(tokens) = tokens else {
                return Ok(true);
            };
            <F as frontier::FrontierPolicy<C>>::extend(&mut pending, tokens, remaining)?;
        }
        if truncated {
            return Err("Recursive prediction analysis remains unresolved".into());
        }
        Ok(false)
    }

    #[allow(clippy::too_many_arguments)] // Same canonical worker; transient diagnostic only.
    fn analyze_frontier_pool<
        'graph,
        C: analysis_calls::Calls,
        Q: adjacent::ClosureQueue<'graph, C>,
        K: frontier::ClosureKeys<C>,
        const REUSE_WITNESS_BOUNDS: bool,
        P: partial_token_probe::TokenProbe<C>,
    >(
        &'graph self,
        closure: &mut Q,
        closed: &mut K,
        context: FrontierAnalysis<'_, '_, '_>,
        probe: &mut P,
        pool: Option<&PoolWork>,
        call_storage: &mut C::Scope,
    ) -> Result<Option<AnalysisTokens<C>>, String> {
        let FrontierAnalysis {
            remaining,
            witnesses,
            recursive,
            truncated,
            templates,
            shared_recursion,
            unique_closure,
            measured,
            exact,
            frontier,
            pending_frontiers,
        } = context;
        let mut shared_calls: BTreeMap<usize, BTreeMap<usize, usize>> = BTreeMap::new();
        let mut tokens: BTreeMap<PredictionSymbol, BTreeSet<AnalysisConfiguration<C>>> =
            BTreeMap::new();
        while let Some(popped) = closure.pop_for_analysis(remaining, pool)? {
            let row = popped.row();
            if let Some(work) = measured {
                // The active Historical queues pop without semantic charges.
                work.selected_static_row(row.state, *remaining);
                work.closure_pop();
            }
            if let Some(work) = exact {
                let (queue_batches, front_siblings) = closure.observed_shape();
                work.context(AdjacentContext {
                    event: AdjacentEvent::ClosurePop,
                    frontier,
                    state: row.state,
                    alternative: row.alternative,
                    call_depth: row.calls.len(),
                    pending_frontiers,
                    queue_batches,
                    front_siblings,
                });
            }
            let share_before = *remaining;
            let share_scope =
                pool.and_then(|work| work.enter(PoolBlock::QueueShareRemainder, share_before));
            let shared = match popped {
                adjacent::AnalysisPop::Opaque(boundary) => {
                    closure.share_opaque_boundary(boundary, remaining, pool)
                }
                adjacent::AnalysisPop::Ordinary(row) => {
                    if let Some(work) = pool {
                        closure.share_with_pool(row, closed, remaining, measured, exact, work)
                    } else {
                        K::share(row, closure, closed, remaining, measured, exact)
                    }
                }
            };
            if let Some(work) = pool {
                work.leave(share_scope, *remaining, shared.is_ok());
                work.queue_span(Q::POOL_QUEUE_KIND, share_before, *remaining);
            }
            let Some(mut row) = shared? else {
                continue;
            };
            if !unique_closure {
                observed_recursive_charge(
                    remaining,
                    Work::ClosureVisit,
                    measured,
                    exact,
                    AdjacentCharge::LegacyClosureVisit,
                )?;
                let unique = closed.insert_reserved(row.clone());
                if let Some(work) = measured {
                    work.legacy_key(unique);
                }
                if !unique {
                    continue;
                }
            }
            let state = self
                .states
                .get(row.state)
                .ok_or("Dangling parser prediction state")?;
            if state.rule_stop {
                if let Some(((_, follow), rest)) = row.calls.popped(call_storage, remaining)? {
                    K::schedule(
                        AnalysisConfiguration::<C> {
                            state: follow,
                            calls: rest,
                            ..row
                        },
                        closure,
                        closed,
                        remaining,
                        (unique_closure, ScheduleSite::Return, measured),
                        exact,
                    )?;
                } else {
                    for target in &state.follow {
                        observed_recursive_charge(
                            remaining,
                            Work::CallerlessFollowEdge,
                            measured,
                            exact,
                            AdjacentCharge::CallerlessFollowEdge,
                        )?;
                        K::schedule(
                            AnalysisConfiguration::<C> {
                                state: *target,
                                ..row.clone()
                            },
                            closure,
                            closed,
                            remaining,
                            (unique_closure, ScheduleSite::Follow, measured),
                            exact,
                        )?;
                    }
                }
                continue;
            }
            for edge in &state.edges {
                if let Some(work) = measured {
                    // Close a prior Call's early-continue path BEFORE this edge
                    // receives its own canonical transition debit.
                    work.selected_static_call_end(*remaining);
                }
                observed_recursive_charge(
                    remaining,
                    Work::TransitionEdge,
                    measured,
                    exact,
                    AdjacentCharge::TransitionEdge,
                )?;
                if let Some(work) = exact {
                    work.edge(observed_edge(edge));
                }
                let mut next = row.clone();
                match edge {
                    Edge::Epsilon(target) | Edge::Action(target) => {
                        // The original edge debit and context clone above have
                        // already happened. The default hook is literal/no-fee.
                        next.state = closure.internal_target(*target, remaining)?;
                    }
                    Edge::First { target, .. } | Edge::Full { target, .. } => {
                        next.state = *target;
                    }
                    Edge::Token(symbol, target) => {
                        next.state = *target;
                        let rows = tokens.entry(symbol.clone()).or_default();
                        rows.insert(next);
                        // The original closure and its complete token map remain
                        // owned here. This is only a positive existential probe
                        // on actual full successor keys, never a negative fact.
                        if frontier == 1
                            && let Some(initial) = probe.select(
                                symbol, row.alternative, rows, remaining,
                            )?
                            && self.multiple_recursive_configurations_with_call_storage::<C,
                                adjacent::GeometricAdjacentQueue<'_,C>,
                                frontier::AdoptFrontiers,
                                true,
                                partial_token_probe::NoProbe,
                            >(
                                initial, remaining, shared_recursion, witnesses,
                                probe.depth_first(),
                                (true, measured, templates.as_deref_mut(), exact),
                                &mut partial_token_probe::NoProbe,
                            pool,
)?
                        {
                            return Ok(None);
                        }
                        continue;
                    }
                    Edge::Call { target, follow } => {
                        if let Some(work) = measured {
                            work.selected_static_call_begin(*target, *remaining);
                        }
                        if shared_recursion {
                            let callers = shared_calls.entry(*target).or_default();
                            callers
                                .entry(row.alternative)
                                .and_modify(|depth| *depth = (*depth).min(row.calls.len()))
                                .or_insert(row.calls.len());
                            if callers.len() > 1 {
                                let base = callers
                                    .values()
                                    .copied()
                                    .max()
                                    .ok_or("Missing shared caller")?;
                                if base < self.call_depth() {
                                    let bound = self.call_depth() - base;
                                    let key = (*target, bound);
                                    let recursive = if let Some(value) = witnesses.get(&key) {
                                        if let Some(work) = measured {
                                            work.witness_hit();
                                        }
                                        *value
                                    } else {
                                        if let Some(work) = measured {
                                            work.witness_miss();
                                        }
                                        // This remains an EXACT-key miss in the old counters.
                                        // Bound reuse never fabricates a hit or worker result.
                                        let completed = if REUSE_WITNESS_BOUNDS {
                                            bounded_witness::lookup_completed(
                                                witnesses, *target, bound, remaining,
                                            )?
                                        } else {
                                            None
                                        };
                                        if let Some(value) = completed {
                                            value
                                        } else {
                                            let before = *remaining;
                                            let value = if exact.is_some() {
                                                self.recursion_witness_observed(
                                                    *target, bound, remaining, measured, exact,
                                                )
                                            } else if measured.is_some() {
                                                self.recursion_witness_measured(
                                                    *target, bound, remaining, measured,
                                                )
                                            } else {
                                                self.recursion_witness(*target, bound, remaining)
                                            };
                                            if let Some(work) = measured {
                                                work.witness_result(
                                                    &value,
                                                    before.saturating_sub(*remaining),
                                                );
                                            }
                                            let value = value?;
                                            witnesses.insert(key, value);
                                            value
                                        }
                                    };
                                    if recursive {
                                        return Ok(None);
                                    }
                                }
                            }
                        }
                        let depth = row
                            .calls
                            .iter()
                            .filter(|(site, _)| *site == row.state)
                            .count();
                        if depth > 0 {
                            recursive.insert(row.alternative);
                            if recursive.len() > 1 {
                                return Ok(None);
                            }
                        }
                        if depth >= 2 {
                            *truncated = true;
                            continue;
                        }
                        if next.calls.len() >= self.call_depth() {
                            return Err("Parser prediction call depth exceeded".into());
                        }
                        next.calls
                            .pushed((row.state, *follow), call_storage, remaining)?;
                        next.state = *target;
                        if let Some(work) = measured {
                            work.selected_static_call_end(*remaining);
                        }
                        // Original Call/shared-site/witness/depth operations above
                        // run before any optional syntax-only template query.
                        if let Some(templates) = templates.as_deref_mut()
                            && templates.replay_call_recorded(
                                self,
                                &next,
                                &mut tokens,
                                remaining,
                                exact,
                                measured,
                            )?
                        {
                            continue;
                        }
                    }
                }
                K::schedule(
                    next,
                    closure,
                    closed,
                    remaining,
                    (unique_closure, ScheduleSite::Successor, measured),
                    exact,
                )?;
            }
        }
        if let Some(work) = measured {
            work.selected_static_row_end(*remaining);
        }
        Ok(Some(tokens))
    }
    /// FIRST of the actual expression continuation with explicit live caller
    /// return sites. A rule stop with no caller is EOF; unrelated callers are
    /// never taken from the grammar-wide FOLLOW union. Uses this same charged
    /// NFA, without running model actions or an independent recovery grammar.
    pub fn recovery_symbols_with_work(
        &self,
        path: &str,
        callers: &[&str],
        remaining: &mut Option<usize>,
    ) -> Result<BTreeSet<PredictionSymbol>, String> {
        self.continuation_symbols(path, callers, None, remaining)
    }

    /// A required literal reached directly after recovery returns from a call.
    /// A choice or predicate needs input to resolve and cannot establish this.
    pub(crate) fn recovery_keyword_after_call(
        &self,
        path: &str,
        callers: &[&str],
        remaining: &mut Option<usize>,
    ) -> Option<&PredictionSymbol> {
        let allowance = remaining
            .unwrap_or(MAX_PREDICTION_STATES)
            .min(MAX_PREDICTION_STATES);
        let mut work = allowance;
        let token = (|| {
            let mut returns = Vec::new();
            for caller in callers {
                work = work.checked_sub(1)?;
                if returns.len() >= self.call_depth() {
                    return None;
                }
                returns.push(self.recovery_continuation(caller).ok()?);
            }
            work = work.checked_sub(1)?;
            let mut continuation = (self.recovery_continuation(path).ok()?, returns);
            self.local_choice_keyword(&mut continuation, &mut work)
        })();
        if let Some(remaining) = remaining {
            *remaining -= allowance - work;
        }
        token
    }

    pub(super) fn bind_guarded_repeat_rules(
        &mut self,
        grammar: &Grammar,
        rules: &BTreeSet<String>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        for name in rules {
            analysis_charge(remaining)?;
            let members = grammar
                .rules
                .get(name)
                .and_then(|rule| super::guarded_repeat::rule_members(&rule.body))
                .ok_or("Missing guarded repeat rule body")?;
            self.bind_guarded_repeat_members(members, grammar, false, remaining)?;
        }
        Ok(())
    }

    fn bind_guarded_repeat_members(
        &mut self,
        members: &[Expr],
        grammar: &Grammar,
        predicate_operand: bool,
        remaining: &mut usize,
    ) -> Result<(), String> {
        for member in members {
            analysis_charge(remaining)?;
            if super::guarded_repeat::skippable_member(member) {
                let path = member
                    .prediction_path
                    .as_deref()
                    .ok_or("Missing guarded repeat member path")?;
                let entry = self.bind_leading_first_repeat(path)?;
                if predicate_operand
                    && let Some((choice, branches)) =
                        super::guarded_repeat::inline_skippable_choice(member)
                {
                    let path = choice
                        .prediction_path
                        .as_deref()
                        .ok_or("Missing inline predicate choice path")?;
                    let (choice_key, overlaps) =
                        self.bind_first_choice(path, branches, grammar, None, remaining)?;
                    if overlaps.is_empty() {
                        continue;
                    }
                    // Speculation can leave this member empty when a shared
                    // starter never resolves to one of its choice arms.
                    self.first_guards
                        .insert(continuation_guard_path(entry), overlaps);
                    let choice = self
                        .decisions
                        .get(&choice_key)
                        .ok_or("Missing speculative optional child choice")?;
                    for _ in &choice.entries {
                        analysis_charge(remaining)?;
                    }
                    let replay_path = speculative_optional_choice_path(entry);
                    if self.recursive_decisions.contains(&choice_key) {
                        self.recursive_decisions.insert(replay_path.clone());
                    }
                    self.decisions.insert(replay_path, choice.clone());
                    self.states[entry].continuation_guard =
                        Some(ContinuationGuard::SpeculativeOptional);
                }
            } else if let Some(branches) = super::guarded_repeat::required_choice(member) {
                self.bind_nullable_choice(member, branches, grammar, remaining)?;
            } else if let Some(group) = super::guarded_repeat::required_group(member) {
                self.bind_guarded_repeat_members(group, grammar, predicate_operand, remaining)?;
            }
        }
        Ok(())
    }

    fn bind_leading_first_repeat(&mut self, path: &str) -> Result<usize, String> {
        let entry = self
            .decisions
            .get(&format!("{path}/repeat"))
            .filter(|decision| decision.exit == Some(1) && decision.entries.len() == 2)
            .and_then(|decision| decision.entries.first())
            .copied()
            .ok_or("Missing guarded repetition decision")?;
        let state = self
            .states
            .get_mut(entry)
            .ok_or("Missing guarded repetition entry")?;
        if !matches!(state.edges.as_slice(), [Edge::First { path: guard, .. }] if guard == path) {
            return Err("Guarded repetition differs from its source predicate".into());
        }
        state.continuation_guard = Some(ContinuationGuard::Leading);
        Ok(entry)
    }

    fn bind_nullable_full_members(
        &mut self,
        branch: &Expr,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let (operand, suffix) = super::guarded_repeat::nullable_full_branch_parts(branch)
            .ok_or("Missing nullable full predicate source")?;
        if !super::erased_parser_body(operand) {
            let members = super::guarded_repeat::rule_members(operand)
                .ok_or("Missing nullable predicate members")?;
            self.bind_guarded_repeat_members(members, grammar, true, remaining)?;
        }
        self.bind_guarded_repeat_members(suffix, grammar, false, remaining)
    }

    fn bind_guarded_arm_members(
        &mut self,
        arm: &Expr,
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if arm.cardinality == '1'
            && let Kind::Alternative(branches) = &arm.kind
        {
            // The enclosing arm has its own entry test. Its inner choice
            // decides using the continuation that follows the choice.
            return self.bind_nullable_choice(arm, branches, grammar, remaining);
        }
        let members = if arm.cardinality == '?' {
            Some(std::slice::from_ref(arm))
        } else {
            super::guarded_repeat::inline_members(&arm.kind)
        };
        if let Some(members) = members {
            self.bind_guarded_repeat_members(members, grammar, false, remaining)?;
        }
        Ok(())
    }

    pub(super) fn bind_nullable_call_choices(
        &mut self,
        grammar: &Grammar,
        rules: &BTreeSet<String>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        for name in rules {
            analysis_charge(remaining)?;
            let (choice, branches) = grammar
                .rules
                .get(name)
                .and_then(|rule| super::guarded_repeat::nullable_choice(&rule.body))
                .ok_or("Missing called nullable choice")?;
            self.bind_nullable_choice(choice, branches, grammar, remaining)?;
        }
        Ok(())
    }

    fn bind_nullable_choice(
        &mut self,
        choice: &Expr,
        branches: &[Expr],
        grammar: &Grammar,
        remaining: &mut usize,
    ) -> Result<(), String> {
        let path = choice
            .prediction_path
            .as_deref()
            .ok_or("Missing nullable choice path")?;
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let mut work = Some(*remaining);
        let follow = self.continuation_symbols(path, &[], Some(entry_end), &mut work);
        *remaining = work.unwrap_or(0);
        self.bind_first_choice(path, branches, grammar, Some(follow?), remaining)?;
        let fallback = branches.last().ok_or("Missing nullable choice fallback")?;
        if let Some((operand, suffix)) = super::guarded_repeat::nullable_full_branch_parts(fallback)
        {
            if let Some(members) = super::guarded_repeat::rule_members(operand) {
                self.bind_guarded_repeat_members(members, grammar, true, remaining)?;
            }
            self.bind_guarded_repeat_members(suffix, grammar, false, remaining)?;
        } else if let Some(members) = super::guarded_repeat::called_fallback_members(fallback) {
            self.bind_guarded_repeat_members(members, grammar, false, remaining)?;
        }
        Ok(())
    }

    pub(super) fn is_bound_nullable_choice(&self, path: &str) -> bool {
        path.ends_with("/choice")
            && self
                .decisions
                .get(path)
                .and_then(|d| d.entries.last())
                .is_some_and(|&entry| {
                    matches!(
                        self.states[entry].continuation_guard,
                        Some(
                            ContinuationGuard::CalledFirstChoice
                                | ContinuationGuard::CalledChoiceArm
                                | ContinuationGuard::CalledFull
                        )
                    )
                })
    }

    pub(super) fn bind_quantified_choice_continuations(
        &mut self,
        grammar: &Grammar,
        choices: &BTreeMap<String, usize>,
        bound_choices: &BTreeSet<String>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        if choices.is_empty() {
            return Ok(());
        }
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        for (path, &index) in choices {
            analysis_charge(remaining)?;
            let key = format!("{path}/choice");
            if bound_choices.contains(&key) || self.is_bound_nullable_choice(&key) {
                continue;
            }
            let (_, _, choice) = super::nullable_repetition::prefix_source_occurrence_with_work(
                grammar, path, remaining,
            )?
            .ok_or("Missing quantified choice source")?;
            let Kind::Alternative(arms) = &choice.kind else {
                return Err("Quantified choice differs from its source".into());
            };
            let decision = self
                .decisions
                .get(&key)
                .filter(|decision| decision.exit.is_none() && decision.entries.len() == arms.len())
                .ok_or("Missing quantified choice")?;
            let entry = *decision
                .entries
                .get(index)
                .ok_or("Missing quantified choice entry")?;
            let mut work = Some(*remaining);
            let continuation = self.continuation_symbols(path, &[], Some(entry_end), &mut work);
            *remaining = work.unwrap_or(0);
            let mut continuation = continuation?;
            let mut shared = BTreeSet::new();
            let mut earlier_syntax = Vec::new();
            let mut earlier_full = BTreeMap::<_, Vec<_>>::new();
            let choice_end = self
                .decisions
                .get(&format!("{path}/recovery"))
                .and_then(|recovery| recovery.entries.get(1))
                .copied()
                .ok_or("Missing quantified choice continuation")?;
            for (arm_index, arm) in arms.iter().enumerate() {
                let (first, nullable) =
                    super::first_sets::analyze_with_remaining(arm, grammar, 0, remaining)?;
                let arm_entry = decision.entries[arm_index];
                let arm_state = &self.states[arm_entry];
                let whole_full = !nullable
                    && arm_state.continuation_guard.is_none()
                    && matches!(arm_state.edges.as_slice(), [Edge::Full { stop, .. }] if *stop == choice_end);
                if arm_index < index && !whole_full {
                    earlier_syntax.push(arm_entry);
                }
                let mut shadow_candidate =
                    arm_index > index && !first.is_empty() && !super::visible_entry_guard(arm);
                for token in first {
                    analysis_charge(remaining)?;
                    let token = prediction_symbol_from_first(&token)?;
                    if arm_index < index && whole_full {
                        earlier_full
                            .entry(token.clone())
                            .or_default()
                            .push(arm_entry);
                    }
                    if continuation.remove(&token) {
                        shared.insert(token);
                    } else if !shared.contains(&token) {
                        shadow_candidate = false;
                    }
                }
                if shadow_candidate {
                    self.check_quantified_arm_reachability(
                        arm_entry, choice_end, entry_end, remaining,
                    )?;
                }
            }
            let quantified_follow = if !shared.is_empty() {
                self.prove_quantified_follow(
                    path,
                    &decision.entries,
                    (&earlier_syntax, &earlier_full),
                    entry_end,
                    &shared,
                    remaining,
                )?
            } else {
                None
            };
            let bound_follow = if let Some(plan) = quantified_follow {
                self.bind_quantified_follow(entry, plan)?
            } else {
                false
            };
            if !continuation.is_empty() || bound_follow {
                // A continuation selects the arm. The required repetition
                // then reports an entry failure using its own first-token test.
                self.first_guards
                    .insert(continuation_guard_path(entry), continuation);
                self.states[entry].continuation_guard = Some(if bound_follow {
                    ContinuationGuard::QuantifiedFollow
                } else {
                    ContinuationGuard::Preferred
                });
            }
        }
        Ok(())
    }

    fn bind_first_choice(
        &mut self,
        path: &str,
        branches: &[Expr],
        grammar: &Grammar,
        nullable_follow: Option<BTreeSet<PredictionSymbol>>,
        remaining: &mut usize,
    ) -> Result<(String, BTreeSet<PredictionSymbol>), String> {
        let key = format!("{path}/choice");
        let decision = self
            .decisions
            .get(&key)
            .ok_or("Missing local prediction choice")?;
        if decision.exit.is_some() || decision.entries.len() != branches.len() {
            return Err("Local prediction choice differs from its source".into());
        }
        let mut previous = BTreeSet::new();
        let mut overlaps = BTreeSet::new();
        let called_with_full =
            nullable_follow.is_some() && branches.iter().any(super::guarded_repeat::full_branch);
        for (index, (&entry, branch)) in decision.entries.iter().zip(branches).enumerate() {
            let full = called_with_full && super::guarded_repeat::full_branch(branch);
            let (first, _) =
                super::first_sets::analyze_with_remaining(branch, grammar, 0, remaining)?;
            let mut tokens = BTreeSet::new();
            for symbol in first {
                analysis_charge(remaining)?;
                let symbol = prediction_symbol_from_first(&symbol)?;
                if full || previous.insert(symbol.clone()) {
                    tokens.insert(symbol);
                } else {
                    overlaps.insert(symbol);
                }
            }
            let guarded_fallback = nullable_follow.is_some()
                && index + 1 == branches.len()
                && matches!(self.states[entry].edges.as_slice(), [Edge::First { .. }]);
            if index + 1 == branches.len()
                && let Some(follow) = &nullable_follow
                && !guarded_fallback
            {
                for symbol in follow {
                    analysis_charge(remaining)?;
                    if !previous.contains(symbol) {
                        tokens.insert(symbol.clone());
                    }
                }
            }
            if tokens.is_empty() && !guarded_fallback {
                return Err("A predicate choice branch has no reachable starting token".into());
            }
            self.first_guards
                .insert(continuation_guard_path(entry), tokens);
            self.states[entry].continuation_guard = Some(if full {
                if !matches!(self.states[entry].edges.as_slice(), [Edge::Full { .. }]) {
                    return Err("Called choice differs from its full predicate".into());
                }
                ContinuationGuard::CalledFull
            } else if called_with_full {
                ContinuationGuard::CalledChoiceArm
            } else if nullable_follow.is_some() {
                ContinuationGuard::CalledFirstChoice
            } else {
                ContinuationGuard::ParsedFirstChoice
            });
            if index == 0 && nullable_follow.is_some() {
                self.states[entry].ordered_choice = true;
            }
        }
        Ok((key, overlaps))
    }

    pub(super) fn bind_guarded_optional_exit(
        &mut self,
        path: &str,
        grammar: &Grammar,
        may_shadow_exit: bool,
        ordered_choice: Option<&super::guarded_repeat::OrderedRepeatChoice>,
        remaining: &mut usize,
    ) -> Result<Option<String>, String> {
        if let Some(starters) = ordered_choice.and_then(|choice| choice.prefix_starters.as_ref()) {
            // The final arm's required guard must succeed before its suffix
            // can run. The suffix alone cannot open another iteration.
            let mut allowed = BTreeSet::new();
            for token in starters {
                analysis_charge(remaining)?;
                allowed.insert(prediction_symbol_from_first(token)?);
            }
            let guard = self
                .first_guards
                .get_mut(path)
                .ok_or("Missing first-token predicate")?;
            for _ in guard.iter() {
                analysis_charge(remaining)?;
            }
            guard.retain(|token| allowed.contains(token));
            if guard.is_empty() {
                return Err("Guarded repetition has no reachable starting token".into());
            }
        }
        let guard = self
            .first_guards
            .get(path)
            .ok_or("Missing first-token predicate")?;
        let mut work = Some(*remaining);
        let entry_end = self.entry_end_of_input(&grammar.entry)?;
        let result = self.continuation_symbols(path, &[], Some(entry_end), &mut work);
        *remaining = work.unwrap_or(0);
        let mut overlaps = false;
        let mut distinct_exit = false;
        for symbol in result? {
            analysis_charge(remaining)?;
            let guarded = guard.contains(&symbol);
            overlaps |= guarded;
            distinct_exit |= !guarded;
        }
        if overlaps && !may_shadow_exit && !distinct_exit {
            return Err("Ambiguous continuation of a guarded optional repetition".into());
        }
        if overlaps || ordered_choice.is_some() {
            self.bind_leading_first_repeat(path)?;
        }
        // The first matching member supplies the progress promised by the
        // loop predicate, even if a later member starts with the same token.
        let (_, _, expression) = super::nullable_repetition::prefix_source_occurrence_with_work(
            grammar, path, remaining,
        )?
        .ok_or("Missing guarded repetition source")?;
        if let Some(ordered) = ordered_choice {
            let (choice, trailing) = super::guarded_repeat::ordered_choice(expression)
                .ok_or("Missing first-token repeat choice")?;
            let choice_path = choice
                .prediction_path
                .as_deref()
                .ok_or("Missing repeat choice path")?;
            let key = format!("{choice_path}/choice");
            let Kind::Alternative(branches) = &choice.kind else {
                return Err("Guarded repetition choice differs from its source".into());
            };
            let (last, earlier) = branches
                .split_last()
                .ok_or("Empty guarded repetition choice")?;
            let has_full = earlier.iter().any(super::guarded_repeat::full_branch);
            let fallback_starts = if has_full && !ordered.authored_trailing_guard {
                let (first, nullable) =
                    super::first_sets::analyze_with_remaining(last, grammar, 0, remaining)?;
                nullable.then_some(first)
            } else {
                None
            };
            let trailing_full =
                ordered.authored_trailing_guard && super::guarded_repeat::full_branch(last);
            let prefix = ordered
                .authored_trailing_guard
                .then(|| super::guarded_repeat::first_guarded_prefix(last))
                .flatten();
            if let Some((_, suffix)) = prefix {
                self.bind_guarded_repeat_members(suffix, grammar, false, remaining)?;
            }
            let trailing = prefix.map_or(trailing, |(head, _)| {
                super::guarded_repeat::unwrap_branch_for_members(head)
            });
            let repeat_guard =
                if ordered.authored_trailing_guard && matches!(trailing.cardinality, '*' | '+') {
                    let path = trailing
                        .prediction_path
                        .as_deref()
                        .ok_or("Missing guarded trailing repetition path")?;
                    self.bind_leading_first_repeat(path)?;
                    Some(path)
                } else {
                    None
                };
            if trailing_full {
                if ordered.nullable_trailing_arm {
                    self.bind_nullable_full_members(last, grammar, remaining)?;
                }
            } else if repeat_guard.is_none()
                && (ordered.authored_trailing_guard || !has_full || fallback_starts.is_some())
            {
                self.bind_guarded_arm_members(trailing, grammar, remaining)?;
            }
            for &index in &ordered.nullable_full_arms {
                let branch = earlier.get(index).ok_or("Missing nullable repeat branch")?;
                self.bind_nullable_full_members(branch, grammar, remaining)?;
            }
            for &index in &ordered.nullable_first_arms {
                let arm = earlier.get(index).ok_or("Missing nullable repeat branch")?;
                let operand = super::guarded_repeat::unwrap_branch_for_members(arm);
                self.bind_guarded_arm_members(operand, grammar, remaining)?;
            }
            for &index in &ordered.nullable_quantified_arms {
                let arm = earlier.get(index).ok_or("Missing nullable repeat branch")?;
                let operand = super::guarded_repeat::unwrap_branch_for_members(arm);
                let path = operand
                    .prediction_path
                    .as_deref()
                    .ok_or("Missing guarded repetition path")?;
                self.bind_leading_first_repeat(path)?;
            }
            let decision = self
                .decisions
                .get(&key)
                .ok_or("Missing repeat choice decision")?;
            if decision.exit.is_some() || decision.entries.len() != branches.len() {
                return Err("Guarded repetition choice has different source branches".into());
            }
            let mut branch_starts = BTreeSet::new();
            let mut fallback = None;
            for (index, (&entry, branch)) in decision.entries.iter().zip(branches).enumerate() {
                analysis_charge(remaining)?;
                let trailing = index + 1 == branches.len();
                if !has_full
                    && trailing
                    && !ordered.authored_trailing_guard
                    && !branch.first_set_predicated
                {
                    if !super::first_sets::analyze_predicate(branch, grammar, remaining)?
                        .0
                        .is_empty()
                    {
                        return Err(
                            "Repeat branch with starters lacks its first-token predicate".into(),
                        );
                    }
                    // The repeat can enter only on an earlier consuming branch.
                    // The union check below verifies those starters.
                    continue;
                }
                let state = &mut self.states[entry];
                if ordered.nullable_quantified_arms.contains(&index) {
                    // The enclosing choice can select the nullable arm on
                    // continuation tokens. The repetition has its own entry test.
                    let repeat_starts = self
                        .first_guards
                        .get(path)
                        .ok_or("Missing repeat starting tokens")?;
                    for token in repeat_starts {
                        analysis_charge(remaining)?;
                        branch_starts.insert(token.clone());
                    }
                    self.first_guards
                        .insert(continuation_guard_path(entry), repeat_starts.clone());
                    state.continuation_guard = Some(ContinuationGuard::Preferred);
                    continue;
                }
                if trailing && let Some(path) = repeat_guard {
                    let first = self
                        .first_guards
                        .get(path)
                        .ok_or("Missing trailing repetition starting tokens")?;
                    for symbol in first {
                        analysis_charge(remaining)?;
                        branch_starts.insert(symbol.clone());
                    }
                    // The arm enters on the inner repeat's guard, and the
                    // inner repeat retains its own iteration and exit.
                    self.first_guards
                        .insert(continuation_guard_path(entry), first.clone());
                    state.continuation_guard = Some(ContinuationGuard::Preferred);
                    continue;
                }
                if trailing && let Some(first) = &fallback_starts {
                    for token in first {
                        analysis_charge(remaining)?;
                        branch_starts.insert(prediction_symbol_from_first(token)?);
                    }
                    fallback = Some(entry);
                    continue;
                }
                match state.edges.as_slice() {
                    [Edge::First { path: guard, .. }]
                        if super::visible_entry_guard_expression(branch)
                            .and_then(|source| source.prediction_path.as_ref())
                            == Some(guard) =>
                    {
                        let first = self
                            .first_guards
                            .get(guard)
                            .ok_or("Missing repeat branch starting tokens")?;
                        for symbol in first {
                            analysis_charge(remaining)?;
                            branch_starts.insert(symbol.clone());
                        }
                    }
                    [Edge::Full { .. }] if super::guarded_repeat::full_branch(branch) => {
                        let (first, nullable) = super::first_sets::analyze_with_remaining(
                            branch, grammar, 0, remaining,
                        )?;
                        if !trailing && nullable != ordered.nullable_full_arms.contains(&index) {
                            return Err(
                                "Full predicate repeat branch differs from its nullability proof"
                                    .into(),
                            );
                        }
                        let source = super::visible_entry_guard_expression(branch)
                            .ok_or("Missing full predicate repeat source")?;
                        let Kind::SyntacticPredicate(body) = &source.kind else {
                            return Err("Repeat branch lacks its full predicate".into());
                        };
                        let nullable_head = !nullable
                            && super::first_sets::analyze_with_remaining(
                                body, grammar, 0, remaining,
                            )?
                            .1;
                        let mut starts = BTreeSet::new();
                        for symbol in first {
                            analysis_charge(remaining)?;
                            let token = prediction_symbol_from_first(&symbol)?;
                            if nullable_head || trailing {
                                analysis_charge(remaining)?;
                                starts.insert(token.clone());
                            }
                            branch_starts.insert(token);
                        }
                        if nullable_head || trailing {
                            self.first_guards
                                .insert(continuation_guard_path(entry), starts);
                            state.continuation_guard = Some(ContinuationGuard::LeadingFull);
                            continue;
                        }
                    }
                    _ => {
                        return Err(
                            "Guarded repetition branch predicate differs from its source".into(),
                        );
                    }
                }
                state.continuation_guard = Some(ContinuationGuard::Leading);
            }
            let repeat_starts = self
                .first_guards
                .get(path)
                .ok_or("Missing repeat starting tokens")?;
            for token in repeat_starts {
                analysis_charge(remaining)?;
                if !branch_starts.contains(token) {
                    return Err("First-token repeat can enter without a matching branch".into());
                }
            }
            if let Some(entry) = fallback {
                // A failed full predicate can leave the nullable fallback
                // as the selected branch. Its own decisions run in its body.
                self.first_guards
                    .insert(continuation_guard_path(entry), repeat_starts.clone());
                self.states[entry].continuation_guard = Some(ContinuationGuard::Preferred);
            }
            return Ok(Some(key));
        }
        if let Some(members) = super::guarded_repeat::inline_members(&expression.kind) {
            self.bind_guarded_repeat_members(members, grammar, false, remaining)?;
        }
        Ok(None)
    }

    fn entry_end_of_input(&self, entry: &str) -> Result<(usize, usize), String> {
        let &(_, stop) = self.rules.get(entry).ok_or("Missing parser entry")?;
        let eof = self
            .states
            .get(stop)
            .ok_or("Dangling parser entry stop")?
            .follow
            .iter()
            .copied()
            .find(|&target| {
                self.states.get(target).is_some_and(|state| {
                    matches!(
                        state.edges.as_slice(),
                        [Edge::Token(PredictionSymbol::End, _)]
                    )
                })
            })
            .ok_or("Missing parser entry EOF")?;
        Ok((stop, eof))
    }

    fn continuation_symbols(
        &self,
        path: &str,
        callers: &[&str],
        authored_entry: Option<(usize, usize)>,
        remaining: &mut Option<usize>,
    ) -> Result<BTreeSet<PredictionSymbol>, String> {
        if !self.decisions.contains_key("@document-recovery") {
            return Err("Document recovery requires its explicit source-checked profile".into());
        }
        let mut returns = Vec::new();
        for caller in callers {
            charge(remaining)?;
            if returns.len() >= self.call_depth() {
                return Err("Parser recovery call depth exceeded".into());
            }
            returns.push(self.recovery_continuation(caller)?);
        }
        let mut symbols = BTreeSet::new();
        self.visit_continuation_tokens(
            VecDeque::from([(self.recovery_continuation(path)?, returns)]),
            authored_entry,
            remaining,
            None,
            false,
            |symbol, _, _| {
                symbols.insert(symbol.clone());
            },
        )?;
        Ok(symbols)
    }

    fn recovery_continuation(&self, path: &str) -> Result<usize, String> {
        self.decisions
            .get(&format!("{path}/recovery"))
            .ok_or("Missing source-checked recovery occurrence")?
            .entries
            .get(1)
            .copied()
            .ok_or_else(|| "Invalid recovery continuation".into())
    }

    pub(crate) fn extend_before_required_call_recovery(
        &self,
        path: &str,
        entry_call: &str,
        prefixed_states: &mut Option<BTreeSet<usize>>,
        follow: &mut BTreeSet<PredictionSymbol>,
        remaining: &mut Option<usize>,
    ) -> Result<(), String> {
        charge(remaining)?;
        let Some([call, resume]) = self
            .decisions
            .get(&format!("{path}/recovery"))
            .map(|decision| decision.entries.as_slice())
        else {
            return Ok(());
        };
        let [
            Edge::Call {
                target,
                follow: after,
            },
        ] = self.states[*call].edges.as_slice()
        else {
            return Ok(());
        };
        if after != resume {
            return Ok(());
        }
        let [Edge::Call { .. }] = self.states[*resume].edges.as_slice() else {
            return Ok(());
        };
        let mut callee_stop = None;
        for &(entry, stop) in self.rules.values() {
            charge(remaining)?;
            if entry == *target {
                callee_stop = Some(stop);
                break;
            }
        }
        let Some(stop) = callee_stop else {
            return Ok(());
        };

        // Only a zero-input path in this rule can expose its starters at
        // this recovery boundary. An empty return from another call does
        // not expose them.
        let mut pending = vec![*target];
        let mut seen = BTreeSet::new();
        let mut local_exit = false;
        while let Some(state) = pending.pop() {
            charge(remaining)?;
            if state == stop {
                local_exit = true;
                break;
            }
            if seen.insert(state) {
                for edge in &self.states[state].edges {
                    charge(remaining)?;
                    match edge {
                        Edge::Epsilon(next) | Edge::Action(next) => pending.push(*next),
                        Edge::First { target, .. } | Edge::Full { target, .. } => {
                            pending.push(*target);
                        }
                        Edge::Token(..) | Edge::Call { .. } => {}
                    }
                }
            }
        }
        if !local_exit {
            return Ok(());
        }
        let prefixed_states = match prefixed_states {
            Some(states) => states,
            slot @ None => slot.insert(self.recovery_prefixed_states(entry_call, remaining)?),
        };
        if !prefixed_states.contains(call) {
            return Ok(());
        }

        let mut starters = BTreeSet::new();
        self.visit_continuation_tokens(
            VecDeque::from([(*target, Vec::new())]),
            None,
            remaining,
            Some(stop),
            false,
            |symbol, _, _| {
                starters.insert(symbol.clone());
            },
        )?;
        follow.extend(starters);
        Ok(())
    }

    fn recovery_prefixed_states(
        &self,
        entry_call: &str,
        remaining: &mut Option<usize>,
    ) -> Result<BTreeSet<usize>, String> {
        let Some((entry, _)) = entry_call
            .strip_prefix("rule/")
            .and_then(|rest| rest.split('/').next())
            .and_then(|name| self.rules.get(name))
        else {
            return Ok(BTreeSet::new());
        };
        // The recovery set belongs to the authored occurrence. Any reachable
        // caller can expose its starters through preceding syntax. An optional
        // prefix counts even when skipped. Actions and guards are transparent.
        let mut pending = vec![(*entry, false)];
        let mut prefixed = BTreeSet::new();
        let mut leading = BTreeSet::new();
        while let Some((state, has_syntax)) = pending.pop() {
            charge(remaining)?;
            let seen = if has_syntax {
                &mut prefixed
            } else {
                &mut leading
            };
            if seen.insert(state) {
                for edge in &self.states[state].edges {
                    charge(remaining)?;
                    match edge {
                        Edge::Token(_, next) => pending.push((*next, true)),
                        Edge::Call { target, follow } => {
                            pending.push((*target, has_syntax));
                            pending.push((*follow, true));
                        }
                        Edge::Epsilon(next)
                        | Edge::Action(next)
                        | Edge::First { target: next, .. }
                        | Edge::Full { target: next, .. } => pending.push((*next, has_syntax)),
                    }
                }
            }
        }
        Ok(prefixed)
    }

    pub fn decisions(&self) -> impl Iterator<Item = &str> {
        self.decisions.keys().map(String::as_str)
    }
    pub(crate) fn has_limited_lookahead(&self, path: &str) -> bool {
        self.decisions
            .get(path)
            .and_then(|decision| decision.entries.first())
            .is_some_and(|&entry| self.states[entry].lookahead.is_some())
    }
    pub(super) fn is_ordered_unordered_decision(&self, path: &str) -> bool {
        if let Some(option) = path.strip_suffix("/repeat")
            && (self.committed_nullable_member_option(option).is_some()
                || self.decisions.get(path).is_some_and(|decision| {
                    decision
                        .entries
                        .first()
                        .is_some_and(|&body| self.mixed_optional_body_root(body).is_some())
                }))
        {
            return true;
        }
        if let Some((name, decision)) = path.strip_prefix("rule/").and_then(|s| s.split_once('/'))
            && matches!(decision, "choice" | "repeat")
            && super::unordered::compact_uses_branching(name)
            && self
                .decisions
                .contains_key(&format!("@unordered-compact/{name}"))
        {
            return true;
        }
        (path.ends_with("/choice") || path.ends_with("/repeat"))
            && self
                .decisions
                .get(path)
                .and_then(|decision| decision.entries.first())
                .is_some_and(|entry| {
                    let state = &self.states[*entry];
                    state.nullable_unordered_member
                        || state.unordered_member_selection
                        || path.ends_with("/choice")
                            && self.mixed_optional_choice_stop(*entry).is_some()
                })
    }
    pub(crate) fn has_nullable_unordered_member(&self, name: &str) -> bool {
        self.rules
            .get(name)
            .is_some_and(|(start, _)| self.states[*start].nullable_unordered_member)
    }
    pub(crate) fn has_unordered_member_prefix_guard(&self, name: &str) -> bool {
        self.rules
            .get(name)
            .is_some_and(|(start, _)| self.states[*start].unordered_member_selection)
    }
    pub(crate) fn is_required_unordered_entry(&self, name: &str) -> bool {
        // Only the initial subset has consumed no member. Later required
        // subsets represent outstanding membership, not an empty iteration.
        self.rules.get(name).is_some_and(|(start, _)| {
            self.decisions
                .contains_key(&format!("@unordered-entry/{start}/recovery"))
        })
    }
    pub(crate) fn accepts_first_guard(
        &self,
        path: &str,
        symbol: &PredictionSymbol,
    ) -> Result<bool, String> {
        self.first_guards
            .get(path)
            .map(|symbols| symbols.contains(symbol))
            .ok_or_else(|| "Missing first-token predicate".into())
    }
    fn state(&mut self) -> Result<usize, String> {
        if self.states.len() >= MAX_PREDICTION_STATES {
            return Err("Grammar prediction budget exceeded".into());
        }
        let id = self.states.len();
        self.states.push(State::default());
        Ok(id)
    }
    fn epsilon(&mut self, from: usize, to: usize) {
        self.states[from].edges.push(Edge::Epsilon(to));
    }
    fn expression(
        &mut self,
        expr: &Expr,
        start: usize,
        end: usize,
        path: &str,
        (grammar, depth, mut certified, continuation): (
            Option<&Grammar>,
            usize,
            Option<&mut GraphBuildContext<'_, '_, '_>>,
            SequenceContinuation<'_, '_>,
        ),
        observed_calls: Option<&std::cell::Cell<bool>>,
    ) -> Result<(), String> {
        if depth > 64 {
            return Err("Grammar prediction budget exceeded".into());
        }
        if self.decisions.contains_key("@document-recovery") {
            self.decisions.insert(
                format!("{path}/recovery"),
                Decision {
                    entries: vec![start, end],
                    exit: None,
                },
            );
        }
        match expr.cardinality {
            '1' => self.body(
                &expr.kind,
                start,
                end,
                path,
                (grammar, depth, certified),
                observed_calls,
            ),
            '?' | '*' | '+' => {
                let body = self.state()?;
                let done = self.state()?;
                let decision = if expr.cardinality == '+' { done } else { start };
                self.epsilon(decision, body);
                self.epsilon(decision, end);
                if expr.cardinality == '+' {
                    self.epsilon(start, body);
                }
                if expr.cardinality == '*' {
                    self.epsilon(done, start);
                }
                if expr.cardinality == '?' {
                    self.epsilon(done, end);
                }
                self.decisions.insert(
                    format!("{path}/repeat"),
                    Decision {
                        entries: vec![body, end],
                        exit: Some(1),
                    },
                );
                if grammar.is_some_and(|grammar| grammar.parser_backtracking) {
                    self.record_backtracking_operand(body, done);
                }
                self.body(
                    &expr.kind,
                    body,
                    done,
                    path,
                    (grammar, depth, certified.as_deref_mut()),
                    observed_calls,
                )?;
                if let Some(context) = certified {
                    context.bind(
                        expr,
                        path,
                        GraphBinding {
                            start,
                            body,
                            stop: done,
                            end,
                        },
                        continuation,
                    )?;
                }
                Ok(())
            }
            _ => Err("Unsupported parser prediction cardinality".into()),
        }
    }
    fn call(
        &mut self,
        name: &str,
        start: usize,
        end: usize,
        observed_calls: Option<&std::cell::Cell<bool>>,
    ) {
        if let Some(&(target, stop)) = self.rules.get(name) {
            if let Some(observed) = observed_calls {
                observed.set(true);
            }
            self.states[start].edges.push(Edge::Call {
                target,
                follow: end,
            });
            if !self.states[stop].follow.contains(&end) {
                self.states[stop].follow.push(end);
            }
        } else {
            self.states[start]
                .edges
                .push(Edge::Token(PredictionSymbol::Terminal(name.into()), end));
        }
    }
    fn body(
        &mut self,
        kind: &Kind,
        start: usize,
        end: usize,
        path: &str,
        (grammar, depth, mut certified): (
            Option<&Grammar>,
            usize,
            Option<&mut GraphBuildContext<'_, '_, '_>>,
        ),
        observed_calls: Option<&std::cell::Cell<bool>>,
    ) -> Result<(), String> {
        let start = if let Some(symbols) = self.first_guards.get(path) {
            let empty = symbols.is_empty();
            let target = self.state()?;
            let edge = if empty {
                // An empty entry predicate speculates over a zero-width
                // operand. The continuation still selects the branch.
                Edge::Full {
                    target,
                    stop: end,
                    scope: None,
                }
            } else {
                Edge::First {
                    path: path.into(),
                    target,
                }
            };
            self.states[start].edges.push(edge);
            target
        } else {
            start
        };
        match kind {
            Kind::Action(_) | Kind::Capture { .. } => {
                self.states[start].edges.push(Edge::Action(end))
            }
            Kind::Literal(value) | Kind::KeywordReference { text: value, .. } => {
                let symbol = grammar.map_or_else(
                    || PredictionSymbol::Keyword(value.clone()),
                    |grammar| grammar.keyword_symbol(value),
                );
                self.states[start].edges.push(Edge::Token(symbol, end));
            }
            Kind::UnitLiteral(value) | Kind::UnitKeywordReference { units: value, .. } => {
                let symbol = grammar.map_or_else(
                    || PredictionSymbol::UnitKeyword(value.clone()),
                    |grammar| grammar.unit_keyword_symbol(value),
                );
                self.states[start].edges.push(Edge::Token(symbol, end));
            }
            Kind::Reference(_) => self.call("ID", start, end, observed_calls),
            Kind::Call(name) | Kind::ScalarReference { rule: name, .. } => {
                self.call(name, start, end, observed_calls)
            }
            Kind::SyntacticPredicate(value) => {
                let target = self.state()?;
                self.states[start].edges.push(Edge::Full {
                    target,
                    stop: end,
                    scope: None,
                });
                self.expression(
                    value,
                    target,
                    end,
                    &format!("{path}/value"),
                    (grammar, depth + 1, certified, None),
                    observed_calls,
                )?;
            }
            Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => self.expression(
                value,
                start,
                end,
                &format!("{path}/value"),
                (grammar, depth + 1, certified, None),
                observed_calls,
            )?,
            Kind::Sequence(items) => {
                let mut previous = start;
                for (index, item) in items.iter().enumerate() {
                    let next = if index + 1 == items.len() {
                        end
                    } else {
                        self.state()?
                    };
                    self.expression(
                        item,
                        previous,
                        next,
                        &format!("{path}/s{index}"),
                        (
                            grammar,
                            depth + 1,
                            certified.as_deref_mut(),
                            Some((items.as_slice(), index + 1, path)),
                        ),
                        observed_calls,
                    )?;
                    previous = next;
                }
                if items.is_empty() {
                    self.epsilon(start, end);
                }
            }
            Kind::Alternative(items) => {
                let mut entries = Vec::new();
                for (index, item) in items.iter().enumerate() {
                    let branch = self.state()?;
                    self.epsilon(start, branch);
                    entries.push(branch);
                    self.expression(
                        item,
                        branch,
                        end,
                        &format!("{path}/a{index}"),
                        (grammar, depth + 1, certified.as_deref_mut(), None),
                        observed_calls,
                    )?;
                }
                if entries.is_empty() {
                    return if self.allow_empty_choices {
                        Ok(())
                    } else {
                        Err("Empty parser prediction decision".into())
                    };
                }
                self.decisions.insert(
                    format!("{path}/choice"),
                    Decision {
                        entries,
                        exit: None,
                    },
                );
            }
        }
        Ok(())
    }
    /// Return the selected zero-based branch, or None for no viable branch / exit.
    /// Selection commits as soon as one alternative remains. This must not scan
    /// an unrelated suffix or execute an action to determine the selected branch.
    pub fn predict(
        &self,
        decision: &str,
        mut input: impl FnMut() -> Result<Option<PredictionSymbol>, String>,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        self.predict_with_input_work(decision, |_| input(), remaining)
    }
    /// Same prediction engine with a charged retained-stream input adapter.
    /// Legacy callers retain their original callback and exact work stream.
    pub fn predict_with_input_work(
        &self,
        decision: &str,
        input: impl FnMut(&mut Option<usize>) -> Result<Option<PredictionSymbol>, String>,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        self.predict_with_replay_input(decision, &mut ForwardInput(input), remaining)
    }

    /// Use the same predictor with caller-owned, charged syntax input. A full
    /// syntactic guard requires checkpoint/rewind; no token tape is allocated.
    pub fn predict_with_replay_input(
        &self,
        decision: &str,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        self.predict_with_replay_input_and_completion_verification(
            decision,
            input,
            remaining,
            CompletionVerification::Legacy,
        )
    }

    /// Opt into a sufficient completion proof without changing actual Full
    /// recognition, guard visibility or the caller's shared allowance.
    /// Direct callers own this explicit capability. Checked language hosts use
    /// their selected profile; serialized prediction data cannot enable it.
    pub fn predict_with_replay_input_and_completion_verification(
        &self,
        decision: &str,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        verification: CompletionVerification,
    ) -> Result<Option<usize>, String> {
        self.predict_with_completion_scopes(decision, input, remaining, verification, None)
    }

    pub(crate) fn predict_with_completion_scopes<'program>(
        &'program self,
        decision: &str,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        verification: CompletionVerification,
        scopes: Option<&ScopeCache<'program>>,
    ) -> Result<Option<usize>, String> {
        if self.requires_runtime_capability() {
            return Err("Parser program requires its typed bounded live runtime capability".into());
        }
        let recursive_first = self.recursive_decisions.contains(decision);
        let decision = self
            .decisions
            .get(decision)
            .ok_or("Unknown parser prediction decision")?;
        if decision.exit.is_none()
            && decision.entries.first().is_some_and(|&entry| {
                matches!(
                    self.states[entry].continuation_guard,
                    Some(ContinuationGuard::ScopedChoice { .. })
                )
            })
        {
            let token = input.read(remaining)?;
            let mut fallback = None;
            for (index, &entry) in decision.entries.iter().enumerate() {
                charge(remaining)?;
                if self.matches_continuation_guard_token(entry, token.as_ref(), remaining)? {
                    return Ok(Some(index));
                }
                if self.states[entry].continuation_guard
                    == Some(ContinuationGuard::ScopedChoice { fallback: true })
                {
                    fallback = Some(index);
                }
            }
            return Ok(fallback);
        }
        let goal = PredictionGoal::Decision {
            decision,
            recursive_first,
            boundary: None,
            scoped_predicate: None,
        };
        let outcome = if let Some(scopes) = scopes {
            self.run_prediction_with_return_storage::<ordinary_returns::OrdinaryReturns, _>(
                goal,
                input,
                remaining,
                0,
                verification,
                None,
                &mut runtime_source::OrdinaryScopes(scopes),
                None,
            )
        } else {
            self.run_prediction_at_depth_with_completion_verification(
                goal,
                input,
                remaining,
                0,
                verification,
            )
        };
        match outcome? {
            PredictionOutcome::Selected(selected) => Ok(selected),
            PredictionOutcome::Completed(_) | PredictionOutcome::InitialPrepared(_) => {
                Err("Unexpected completion outcome for a decision".into())
            }
        }
    }

    /// Inspect one complete rule operand using the shared syntax-only engine.
    /// This low-level prerequisite does not admit full syntactic predicates.
    /// Inputs are already visible/classified tokens owned by the caller. A finite
    /// work allowance is mandatory and covers static verification and all reads.
    /// Nested decisions use this same evaluator and exact return context.
    /// Guard visibility or static commitment not proved by the scope rejects.
    pub fn probe_rule_completion(
        &self,
        rule: &str,
        symbols: &[PredictionSymbol],
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        if self.requires_runtime_capability() {
            return Err("Parser program requires its typed bounded live runtime capability".into());
        }
        let &(start, stop) = self.rules.get(rule).ok_or("Unknown completion rule")?;
        let work = remaining
            .as_mut()
            .ok_or("Rule completion requires a finite shared prediction work budget")?;
        let scope = self.verify_completion_scope(start, stop, work)?;
        let mut input = ReplayTokens::new(symbols);
        let checkpoint = input.checkpoint()?;
        let result = self.run_prediction(
            PredictionGoal::Completion {
                start,
                stop,
                scope: &scope,
                productivity: CompletionProductivity::Any,
            },
            &mut input,
            remaining,
        );
        // Restore syntax position on success, failed recognition and budget
        // failure. Consumed work remains consumed; no model action ran.
        input.rewind(checkpoint)?;
        match result? {
            PredictionOutcome::Completed(matched) => Ok(matched),
            PredictionOutcome::InitialPrepared(_) => {
                Err("Unexpected initial preparation outcome for completion".into())
            }
            PredictionOutcome::Selected(_) => {
                Err("Unexpected decision outcome for completion".into())
            }
        }
    }

    // SAME canonical guard-priority qualification used by all completion
    // policies. It grants no new source, runtime or disjointness authority.
    fn completion_entry_priority(
        &self,
        decision: &Decision,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let mut priority = decision.entries.len() > 1;
        for &entry in decision
            .entries
            .iter()
            .take(decision.entries.len().saturating_sub(1))
        {
            analysis_charge(remaining)?;
            let state = self.states.get(entry).ok_or("Dangling completion entry")?;
            priority &= match state.edges.as_slice() {
                [Edge::Full { .. }] => true,
                [Edge::First { path, .. }] => self
                    .first_guards
                    .get(path)
                    .is_some_and(|symbols| !symbols.is_empty()),
                _ => false,
            };
        }
        Ok(priority)
    }

    fn ordered_guard_alternatives(
        &self,
        decision: &Decision,
        mut charge_work: impl FnMut() -> Result<(), String>,
    ) -> Result<BTreeSet<usize>, String> {
        let mut guarded = BTreeSet::new();
        if self.ordered_guard_choices && decision.exit.is_none() {
            for (alternative, &entry) in decision.entries.iter().enumerate() {
                charge_work()?;
                let state = self.states.get(entry).ok_or("Dangling choice entry")?;
                let visible = match state.edges.as_slice() {
                    [Edge::Full { .. }] => true,
                    [Edge::First { path, .. }] => self
                        .first_guards
                        .get(path)
                        .is_some_and(|set| !set.is_empty()),
                    _ => false,
                };
                if visible {
                    guarded.insert(alternative);
                }
            }
        }
        Ok(guarded)
    }

    fn matches_continuation_guard_token(
        &self,
        state: usize,
        symbol: Option<&PredictionSymbol>,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        charge(remaining)?;
        let tokens = self
            .first_guards
            .get(&continuation_guard_path(state))
            .ok_or("Missing continuation guard tokens")?;
        Ok(symbol.is_some_and(|symbol| tokens.contains(symbol)))
    }

    fn scoped_optional_body(&self, decision: &Decision) -> Option<usize> {
        let [body, _] = decision.entries.as_slice() else {
            return None;
        };
        (decision.exit == Some(1)
            && self.states[*body].continuation_guard == Some(ContinuationGuard::ScopedOptional))
        .then_some(*body)
    }

    fn recursive_full_predicate_pair(
        &self,
        decision: &Decision,
        remaining: &mut usize,
    ) -> Result<Option<RecursiveFullPredicate>, String> {
        if !self.ordered_guard_choices || decision.exit.is_some() {
            return Ok(None);
        }
        // A unique overlapping pair leaves exactly one fallback for the
        // guarded entry. Other alternatives are distinguished before a call.
        let Some([left, right]) = self.single_initial_overlap(&decision.entries, remaining)? else {
            return Ok(None);
        };
        self.recursive_full_predicate_for_overlap(decision, [left, right], remaining)
    }

    fn recursive_full_predicate_for_overlap(
        &self,
        decision: &Decision,
        [left, right]: [usize; 2],
        remaining: &mut usize,
    ) -> Result<Option<RecursiveFullPredicate>, String> {
        let guard = |entry: usize| self.states[entry].edges.as_slice();
        let (guard, fallback, guard_precedes_fallback) = match (guard(left), guard(right)) {
            ([Edge::Full { .. }], [Edge::First { .. } | Edge::Full { .. }])
            | ([Edge::First { .. }], [Edge::Full { .. }]) => return Ok(None),
            ([Edge::Full { stop, .. }], _) if self.states[*stop].rule_stop => (left, right, true),
            ([Edge::Full { .. }], _)
                if self.states[decision.entries[0]].lookahead.is_none()
                    && self.full_predicate_before_shared_suffix(left, right, remaining)? =>
            {
                (left, right, true)
            }
            (_, [Edge::Full { stop, .. }]) if self.states[*stop].rule_stop => (right, left, false),
            _ => return Ok(None),
        };
        // A later predicate is shadowed when both branches have the same
        // prediction graph through their shared calls and differ at the end.
        if !guard_precedes_fallback
            && !self.has_shared_call_with_distinct_final_tokens(guard, fallback, remaining)?
        {
            return Ok(None);
        }
        Ok(Some(RecursiveFullPredicate {
            guard,
            guard_precedes_fallback,
        }))
    }

    // Match the shared syntax after the full predicate's exact operand
    // boundary. Separately authored continuations must have the same
    // transitions in declaration order until they rejoin.
    fn full_predicate_before_shared_suffix(
        &self,
        guarded: usize,
        fallback: usize,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let Some(stop) = self.full_predicate_suffix_start(guarded) else {
            return Ok(false);
        };
        self.suffixes_have_same_shape(stop, fallback, None, remaining)
    }

    fn full_predicate_suffix_start(&self, entry: usize) -> Option<usize> {
        let [
            Edge::Full {
                stop, scope: None, ..
            },
        ] = self.states[entry].edges.as_slice()
        else {
            return None;
        };
        Some(*stop)
    }

    // Fully guarded alternatives may end in different required token sequences.
    // After the first difference, both suffix graphs must stay within the
    // same choice boundary. Calls must return through their compiled exits.
    fn suffixes_have_same_shape(
        &self,
        left: usize,
        right: usize,
        distinct_suffix: Option<backtracking::BacktrackingChoiceBoundary<'_>>,
        remaining: &mut usize,
    ) -> Result<bool, String> {
        let start = match (
            self.states[left].edges.as_slice(),
            self.states[right].edges.as_slice(),
        ) {
            (
                [Edge::Call { target, follow }],
                [
                    Edge::Call {
                        target: other,
                        follow: next,
                    },
                ],
            ) if target == other => (*follow, *next),
            _ => (left, right),
        };
        if start.0 == start.1 {
            return Ok(true);
        }
        let mut pending = vec![(start.0, start.1, None)];
        let mut visited = BTreeSet::new();
        let mut joined = false;
        while let Some((left, right, boundary)) = pending.pop() {
            analysis_charge(remaining)?;
            if let Some((left_stop, right_stop)) = boundary {
                if left == left_stop || right == right_stop {
                    if left != left_stop || right != right_stop {
                        return Ok(false);
                    }
                    continue;
                }
                if left == right && left_stop == right_stop {
                    continue;
                }
            } else if left == right {
                joined = true;
                continue;
            }
            if !visited.insert((left, right, boundary)) {
                continue;
            }
            let (a, b) = (&self.states[left], &self.states[right]);
            if a.rule_stop
                || b.rule_stop
                || a.accepting
                || b.accepting
                || a.edges.is_empty()
                || a.edges.len() != b.edges.len()
            {
                return Ok(false);
            }
            for (first, second) in a.edges.iter().zip(&b.edges) {
                analysis_charge(remaining)?;
                let pair = match (first, second) {
                    (Edge::Epsilon(next), Edge::Epsilon(other)) => (*next, *other),
                    (Edge::Token(token, next), Edge::Token(other, follow)) if token == other => {
                        (*next, *follow)
                    }
                    (Edge::Token(token, next), Edge::Token(other, follow)) => {
                        if boundary.is_none()
                            && *token != PredictionSymbol::End
                            && *other != PredictionSymbol::End
                            && let Some(backtracking::BacktrackingChoiceBoundary { exit, .. }) =
                                distinct_suffix
                            && self.backtracking_suffix_reaches_exit(*next, exit, remaining)?
                            && self.backtracking_suffix_reaches_exit(*follow, exit, remaining)?
                        {
                            (exit, exit)
                        } else {
                            return Ok(false);
                        }
                    }
                    (
                        Edge::Call { target, follow },
                        Edge::Call {
                            target: other,
                            follow: next,
                        },
                    ) if target == other => (*follow, *next),
                    (Edge::Call { .. }, Edge::Call { .. } | Edge::Token(..))
                    | (Edge::Token(..), Edge::Call { .. }) => {
                        if boundary.is_none()
                            && let Some(choice) = distinct_suffix
                            && self.backtracking_suffixes_have_distinct_openings(
                                left, right, choice, remaining,
                            )?
                        {
                            (choice.exit, choice.exit)
                        } else {
                            return Ok(false);
                        }
                    }
                    (
                        Edge::Full {
                            target,
                            stop,
                            scope: None,
                        },
                        Edge::Full {
                            target: other,
                            stop: other_stop,
                            scope: None,
                        },
                    ) => {
                        // Check the operand independently. Equal continuations
                        // alone do not establish an equal speculation extent.
                        pending.push((*target, *other, Some((*stop, *other_stop))));
                        (*stop, *other_stop)
                    }
                    _ => return Ok(false),
                };
                pending.push((pair.0, pair.1, boundary));
            }
        }
        Ok(joined)
    }

    fn allows_unbounded_predicate_replay(&self) -> bool {
        self.ordered_guard_choices && !self.requires_runtime_capability()
    }

    fn predicate_proof_work<'work>(
        &self,
        remaining: &'work mut Option<usize>,
        analysis: &'work mut usize,
        missing_budget: &'static str,
    ) -> Result<&'work mut usize, String> {
        match remaining {
            Some(work) => Ok(work),
            None if self.allows_unbounded_predicate_replay() => Ok(analysis),
            None => Err(missing_budget.into()),
        }
    }

    fn verify_completion_scope<'program>(
        &'program self,
        start: usize,
        stop: usize,
        remaining: &mut usize,
    ) -> Result<CompletionScope<'program>, String> {
        self.verify_completion_scope_with_verification(
            start,
            stop,
            remaining,
            CompletionVerification::Legacy,
        )
    }

    fn full_predicate_is_epsilon(&self, state: usize) -> bool {
        matches!(self.states[state].edges.as_slice(), [Edge::Full { target, stop, .. }]
            if matches!(self.states[*target].edges.as_slice(), [Edge::Epsilon(end)] if end == stop))
    }

    fn verify_completion_scope_with_verification<'program>(
        &'program self,
        start: usize,
        stop: usize,
        remaining: &mut usize,
        verification: CompletionVerification,
    ) -> Result<CompletionScope<'program>, String> {
        self.verify_completion_scope_with_local_decision(start, stop, remaining, verification, None)
    }

    fn verify_completion_scope_with_local_decision<'program>(
        &'program self,
        start: usize,
        stop: usize,
        remaining: &mut usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
    ) -> Result<CompletionScope<'program>, String> {
        self.verify_completion_scope_with_reach(start, stop, remaining, verification, local)
            .map(|(scope, _)| scope)
    }

    // Return the SAME already-built reach set on complete success only. No
    // clone, second traversal, new allowance or retained runtime fact is made.
    fn verify_completion_scope_with_reach<'program>(
        &'program self,
        start: usize,
        stop: usize,
        remaining: &mut usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
    ) -> Result<(CompletionScope<'program>, BTreeSet<usize>), String> {
        // This is carved out of the caller's allowance and never refunded.
        let allowance = *remaining;
        let mut proof_remaining = allowance;
        let result = self.verify_completion_scope_inner_with_local_decision(
            start,
            stop,
            &mut proof_remaining,
            verification,
            local,
            None,
        );
        *remaining -= allowance - proof_remaining;
        result
    }

    fn verify_completion_scope_inner_with_local_decision<'program>(
        &'program self,
        start: usize,
        stop: usize,
        remaining: &mut usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
        scoped_predicate: Option<&'program ScopedPredicate>,
    ) -> Result<(CompletionScope<'program>, BTreeSet<usize>), String> {
        self.verify_completion_scope_graph(
            (start, stop),
            remaining,
            verification,
            local,
            scoped_predicate,
            false,
        )
    }

    fn verify_completion_scope_graph<'program>(
        &'program self,
        (start, stop): (usize, usize),
        remaining: &mut usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
        scoped_predicate: Option<&'program ScopedPredicate>,
        backtracking: bool,
    ) -> Result<(CompletionScope<'program>, BTreeSet<usize>), String> {
        if self.states.len() > 10_000 {
            return Err("Grammar prediction budget exceeded".into());
        }
        let mut pending = vec![start];
        let mut reached = BTreeSet::new();
        let mut guard_states = BTreeMap::new();
        while let Some(index) = pending.pop() {
            analysis_charge(remaining)?;
            if !reached.insert(index) {
                continue;
            }
            let state = self.states.get(index).ok_or("Dangling completion state")?;
            if index == stop || state.rule_stop {
                continue;
            }
            if state.accepting {
                return Err("Completion scope escapes its exact rule boundary".into());
            }
            for edge in &state.edges {
                analysis_charge(remaining)?;
                match edge {
                    Edge::Epsilon(target) | Edge::Action(target) | Edge::Token(_, target) => {
                        pending.push(*target)
                    }
                    Edge::Call { target, follow } => {
                        pending.push(*follow);
                        pending.push(*target);
                    }
                    Edge::Full { target, stop, .. } => {
                        if self.states.get(*stop).is_none() {
                            return Err("Dangling full-predicate operand boundary".into());
                        }
                        guard_states.insert(index, CompletionGuard::Full);
                        pending.push(*target);
                    }
                    Edge::First { path, target } => {
                        if self
                            .first_guards
                            .get(path)
                            .is_none_or(|symbols| symbols.is_empty())
                        {
                            return Err(format!("Unbound completion first-token guard at {path}"));
                        }
                        guard_states.insert(index, CompletionGuard::First(path.as_str()));
                        pending.push(*target);
                    }
                }
            }
        }
        // Match a real decision's ordered entries against actual epsilon
        // fan-out. No rule owner/path is guessed from a state number.
        let mut fanouts: BTreeMap<Vec<usize>, Vec<usize>> = BTreeMap::new();
        for &index in &reached {
            analysis_charge(remaining)?;
            let state = self.states.get(index).ok_or("Dangling completion state")?;
            if index == stop || state.rule_stop || state.edges.is_empty() {
                continue;
            }
            let mut targets = Vec::new();
            for edge in &state.edges {
                analysis_charge(remaining)?;
                if let Edge::Epsilon(target) = edge {
                    targets.push(*target);
                } else {
                    targets.clear();
                    break;
                }
            }
            if state.edges.len() > 1 && targets.is_empty() {
                return Err("Completion contains an unbound branch state".into());
            }
            if !targets.is_empty() {
                fanouts.entry(targets).or_default().push(index);
            }
        }
        let lexical_scope = if backtracking {
            let full_guards = guard_states
                .iter()
                .filter_map(|(&state, guard)| (*guard == CompletionGuard::Full).then_some(state));
            self.backtracking_hidden_scope(&reached, full_guards, remaining)?
                .map(std::borrow::Cow::Owned)
        } else {
            scoped_predicate.map(std::borrow::Cow::Borrowed)
        };
        let scoped_predicate = lexical_scope.as_deref();
        let mut scope = CompletionScope {
            decisions: BTreeMap::new(),
            guards: BTreeMap::new(),
            scoped_predicate: None,
            direct_call_follow: None,
        };
        for (path, decision) in &self.decisions {
            analysis_charge(remaining)?;
            // These source-checked entries describe error recovery, not a
            // choice or repetition executed by the model parser.
            if path == "@document-recovery" || path.ends_with("/recovery") {
                continue;
            }
            if decision.entries.is_empty()
                || !decision.entries.iter().all(|entry| reached.contains(entry))
            {
                continue;
            }
            let points = fanouts
                .get(&decision.entries)
                .ok_or_else(|| format!("Completion cannot bind prediction decision {path}"))?;
            if let Some(plan) = scoped_predicate {
                let mut bound = true;
                for point in points {
                    analysis_charge(remaining)?;
                    bound &= plan.scoped_decisions.contains_key(point);
                }
                if bound {
                    // The bound scoped token table selects this fan-out
                    // directly in completion, before ordinary prediction.
                    if let ([body, _], Some(1)) = (decision.entries.as_slice(), decision.exit)
                        && self.states[*body].continuation_guard == Some(ContinuationGuard::Leading)
                        && let Some(&guard @ CompletionGuard::First(_)) = guard_states.get(body)
                    {
                        scope.guards.insert(*body, guard);
                    }
                    continue;
                }
            }
            let priority = decision
                .entries
                .first()
                .is_some_and(|&first| self.has_guarded_token_extension(first))
                || self.completion_entry_priority(decision, remaining)?
                || (verification == CompletionVerification::GuardedKeywordAlternatives
                    && (decision.entries.first().is_some_and(|&entry| {
                        let state = &self.states[entry];
                        // Completion replays the same source-qualified token
                        // partition used by the ordinary decision.
                        state.continuation_guard == Some(ContinuationGuard::SingleTokenChoice)
                            || state
                                .lookahead
                                .is_some_and(|limit| limit.recursive_guard_cutoff)
                    }) || self.guarded_keyword_alternatives(decision, remaining)?
                        || (self.recursive_decisions.contains(path)
                            && self
                                .recursive_full_predicate_pair(decision, remaining)?
                                .is_some())));
            let local_bound = if let Some(local) = local {
                analysis_charge(remaining)?;
                if path == local.path {
                    analysis_charge(remaining)?;
                    if !std::ptr::eq(decision, local.decision)
                        || self.recursive_decisions.contains(path)
                    {
                        return Err(
                            "Rule-local completion choice differs from its qualified decision"
                                .into(),
                        );
                    }
                    let mut actual_entry = false;
                    for point in points {
                        analysis_charge(remaining)?;
                        if *point == local.entry {
                            actual_entry = true;
                        }
                    }
                    if !actual_entry {
                        return Err(
                            "Rule-local completion choice lacks its actual source fan-out".into(),
                        );
                    }
                    true
                } else {
                    false
                }
            } else {
                false
            };
            // InputChecked can prove an asymmetric entry-guard shape without
            // declaring its earlier unguarded alternatives committed. Runtime
            // selection still has to decide on the actual input and live tail.
            let input_checked_guarded = !local_bound
                && !priority
                && verification == CompletionVerification::InputCheckedCompletion
                && (self.input_checked_asymmetric_guarded_choice(
                    path, decision, &reached, remaining,
                )? || self
                    .input_checked_multiway_choice(path, decision, &reached, remaining)?);
            if local_bound {
                // Exact action + one optional keyword was bound at its own
                // real rule stop. This is a deterministic local decision, not
                // a manufactured guard or a claim of caller-language disjointness.
            } else if priority || input_checked_guarded {
                // Register only actual visible entry guards. The priority
                // branch retains its existing commitment proof; the asymmetric
                // branch grants ONLY the exact per-input replay obligation.
                // Both use the same Decision evaluator, never NFA membership.
                for &entry in &decision.entries {
                    analysis_charge(remaining)?;
                    if let Some(&guard) = guard_states.get(&entry) {
                        scope.guards.insert(entry, guard);
                    }
                }
            } else {
                if self.recursive_decisions.contains(path) {
                    return Err(format!("Unqualified completion commitment at {path}"));
                }
                // Selection is before the static proof, never a retry after a
                // budget/error. All other choices retain the existing proof.
                let input_checked = verification == CompletionVerification::InputCheckedCompletion
                    && (self.input_checked_literal_repeat(path, decision, points, remaining)?
                        || self
                            .input_checked_call_suffix_repeat(path, decision, points, remaining)?
                        || self.input_checked_ordinary_choice(path, decision, remaining)?
                        || self
                            .input_checked_one_shot_optional(path, decision, points, remaining)?);
                if !input_checked {
                    // An ordered choice already has a winning witness for each
                    // branch. Completion binds the same decision and runs its
                    // ordered selection when traversing the actual call.
                    let ordered = verification
                        == CompletionVerification::GuardedKeywordAlternatives
                        && decision
                            .entries
                            .first()
                            .is_some_and(|entry| self.states[*entry].ordered_choice);
                    // A scoped optional reuses its checked starter table at
                    // the actual call boundary as well as in the parser.
                    let scoped_optional = verification
                        == CompletionVerification::GuardedKeywordAlternatives
                        && self.scoped_optional_body(decision).is_some();
                    let backtracking = verification
                        == CompletionVerification::GuardedKeywordAlternatives
                        && decision.entries.first().is_some_and(|&entry| {
                            self.states[entry]
                                .continuation_guard
                                .is_some_and(ContinuationGuard::is_backtracking_choice)
                                && self.backtracking_boundary(entry).is_some()
                        });
                    if !ordered && !scoped_optional && !backtracking {
                        self.verify_completion_decision_with_verification(
                            path,
                            remaining,
                            verification,
                        )
                        .map_err(|message| {
                            format!("Completion static verification failed at {path}: {message}")
                        })?;
                    }
                    if verification == CompletionVerification::InputCheckedCompletion
                        || self.ordered_guard_choices
                    {
                        // This exact decision has now passed the existing static
                        // proof. Its real entry guards still execute in the same
                        // nested Decision predictor before completion traverses
                        // the selected body. This does not expose hidden guards
                        // or grant an unproved alternative early commitment.
                        for &entry in &decision.entries {
                            analysis_charge(remaining)?;
                            if let Some(&guard) = guard_states.get(&entry) {
                                scope.guards.insert(entry, guard);
                            }
                        }
                    }
                }
            }
            for &point in points {
                analysis_charge(remaining)?;
                let bound = BoundCompletionDecision {
                    path,
                    decision,
                    recursive_first: self.recursive_decisions.contains(path),
                };
                if let Some(old) = scope.decisions.insert(point, bound)
                    && old.path != path.as_str()
                {
                    return Err("Conflicting completion decision bindings".into());
                }
            }
        }
        for (state, guard) in guard_states {
            analysis_charge(remaining)?;
            if scope.guards.get(&state) != Some(&guard) {
                if (self.ordered_guard_choices
                    && match guard {
                        CompletionGuard::First(_) => {
                            self.first_guard_has_required_frontier(state, remaining)?
                        }
                        CompletionGuard::Full => {
                            self.full_predicate_is_epsilon(state)
                                || self.full_guard_has_required_token_path(
                                    state,
                                    (start, stop),
                                    scoped_predicate,
                                    backtracking,
                                    remaining,
                                )?
                                || self.full_guard_has_delimited_operand(state, remaining)?
                        }
                    })
                    || (!backtracking
                        && scoped_predicate.is_some()
                        && self.required_suffix_guard(state, (start, stop), &reached, remaining)?)
                    || (verification == CompletionVerification::GuardedKeywordAlternatives
                        && self.is_forwarding_guard(state, remaining)?)
                {
                    scope.guards.insert(state, guard);
                    continue;
                }
                return Err(match guard {
                    CompletionGuard::First(path) => {
                        format!("Completion guard visibility remains unsupported at {path}")
                    }
                    CompletionGuard::Full => {
                        format!("Completion guard visibility remains unsupported at state {state}")
                    }
                });
            }
        }
        for (targets, points) in fanouts {
            if targets.len() > 1 {
                for point in points {
                    analysis_charge(remaining)?;
                    if !scope.decisions.contains_key(&point)
                        && !scoped_predicate
                            .is_some_and(|plan| plan.scoped_decisions.contains_key(&point))
                    {
                        return Err("Completion contains an unbound branch state".into());
                    }
                }
            }
        }
        scope.scoped_predicate = lexical_scope;
        Ok((scope, reached))
    }

    // One evaluator owns decision and completion traversal. Decision mode keeps
    // its old early commitment, callback sequence and every charge in place.
    fn run_prediction(
        &self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
    ) -> Result<PredictionOutcome, String> {
        self.run_prediction_at_depth(goal, input, remaining, 0)
    }

    fn run_prediction_at_depth(
        &self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        base_depth: usize,
    ) -> Result<PredictionOutcome, String> {
        self.run_prediction_at_depth_with_completion_verification(
            goal,
            input,
            remaining,
            base_depth,
            CompletionVerification::Legacy,
        )
    }

    fn run_prediction_at_depth_with_completion_verification(
        &self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        base_depth: usize,
        verification: CompletionVerification,
    ) -> Result<PredictionOutcome, String> {
        self.run_prediction_at_depth_with_local_decision(
            goal,
            input,
            remaining,
            base_depth,
            verification,
            None,
        )
    }

    fn run_prediction_at_depth_with_local_decision(
        &self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        base_depth: usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
    ) -> Result<PredictionOutcome, String> {
        if !input.runtime_work_diagnostics() {
            return self
                .run_prediction_with_return_storage::<ordinary_returns::OrdinaryReturns, _>(
                    goal,
                    input,
                    remaining,
                    base_depth,
                    verification,
                    local,
                    &mut runtime_source::NoInitialSource,
                    None,
                );
        }
        self.run_prediction_at_depth_with_local_decision_and_source(
            goal,
            input,
            remaining,
            base_depth,
            verification,
            local,
            &mut runtime_source::NoInitialSource,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn run_prediction_at_depth_with_local_decision_and_source<
        'program,
        S: runtime_source::InitialSource<'program>,
    >(
        &'program self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        base_depth: usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
        sources: &mut S,
    ) -> Result<PredictionOutcome, String> {
        self.run_prediction_with_live_seed(
            goal,
            input,
            remaining,
            base_depth,
            verification,
            local,
            sources,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn run_prediction_with_live_seed<'program, S: runtime_source::InitialSource<'program>>(
        &'program self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        base_depth: usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
        sources: &mut S,
        live: Option<&live_callers::LiveSeed<'_, 'program>>,
    ) -> Result<PredictionOutcome, String> {
        self.run_prediction_with_return_storage::<Vec<usize>, S>(
            goal,
            input,
            remaining,
            base_depth,
            verification,
            local,
            sources,
            live,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn run_prediction_with_return_storage<
        'program,
        R: shared_returns::Returns,
        S: runtime_source::InitialSource<'program, R>,
    >(
        &'program self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        base_depth: usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
        sources: &mut S,
        live: Option<&live_callers::LiveSeed<'_, 'program>>,
    ) -> Result<PredictionOutcome, String> {
        self.run_prediction_with_return_storage_seeded::<R, S>(
            goal,
            input,
            remaining,
            base_depth,
            verification,
            local,
            sources,
            live,
            None,
        )
    }

    /// The completion scope of the grammar's root rule, verified once for the
    /// live decisions of one parse.
    fn live_root_scope(
        &self,
        root_stop: usize,
        work: &mut usize,
        verification: CompletionVerification,
    ) -> Result<CompletionScope<'_>, String> {
        let mut root_start = None;
        for &(start, stop) in self.rules.values() {
            analysis_charge(work)?;
            if stop == root_stop && root_start.replace(start).is_some() {
                return Err("Live root scope has an ambiguous root endpoint".into());
            }
        }
        let root_start = root_start.ok_or("Live root scope has no exact root")?;
        self.verify_completion_scope_with_verification(root_start, root_stop, work, verification)
    }

    /// Predicts a deferred nested decision from a shallow stack and retains its
    /// selection, so the retried outer prediction reuses it.
    fn resolve_deferred_nested_decision<'program>(
        &'program self,
        deferred: DeferredNestedDecision,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        verification: CompletionVerification,
        seed: &live_callers::LiveSeed<'_, 'program>,
    ) -> Result<(), String> {
        let DeferredNestedDecision { key, state } = deferred;
        if key.root != Some((seed.root_stop, seed.eof))
            || key.verification != verification
            || key.local.is_some()
        {
            return Err("Deferred nested decision differs from its live root".into());
        }
        let verified;
        let scope = if let Some(scope) = seed.scope {
            scope
        } else {
            let work = remaining
                .as_mut()
                .ok_or("Deferred nested decision requires finite original work")?;
            verified = self.live_root_scope(seed.root_stop, work, verification)?;
            &verified
        };
        let bound = scope
            .decisions
            .get(&state)
            .ok_or("Deferred nested decision lost its binding")?;
        if std::ptr::from_ref(bound.decision) as usize != key.decision {
            return Err("Deferred nested decision differs from its binding".into());
        }
        let goal = PredictionGoal::Decision {
            decision: bound.decision,
            recursive_first: bound.recursive_first,
            boundary: Some(DecisionBoundary {
                live: key.live,
                stop: key.stop,
                returns: &key.returns,
            }),
            scoped_predicate: None,
        };
        let nested = live_callers::LiveSeed {
            returns: &key.returns,
            root_stop: seed.root_stop,
            eof: seed.eof,
            scope: Some(scope),
            scopes: seed.scopes,
        };
        loop {
            input.rewind(key.start)?;
            let outcome = if key.nested_live {
                self.run_prediction_with_live_seed(
                    goal,
                    input,
                    remaining,
                    0,
                    verification,
                    None,
                    &mut runtime_source::NoInitialSource,
                    Some(&nested),
                )
            } else {
                self.run_prediction_at_depth_with_local_decision(
                    goal,
                    input,
                    remaining,
                    0,
                    verification,
                    None,
                )
            };
            match outcome {
                Err(error) if error == NESTED_DECISION_DEFERRED => {
                    let chain = input.take_deferred_nested_decisions();
                    if chain.is_empty() {
                        return Err("Deferred nested decision disappeared".into());
                    }
                    for inner in chain {
                        self.resolve_deferred_nested_decision(
                            inner,
                            input,
                            remaining,
                            verification,
                            seed,
                        )?;
                    }
                }
                Err(error) => return Err(error),
                Ok(PredictionOutcome::Selected(selected)) => {
                    let selected = selected.or(bound.decision.exit);
                    input.record_nested_decision_outcome(key, selected);
                    return Ok(());
                }
                Ok(PredictionOutcome::Completed(_) | PredictionOutcome::InitialPrepared(_)) => {
                    return Err("Nested decision returned completion".into());
                }
            }
        }
    }

    fn is_input_checked_live_choice(
        &self,
        path: &str,
        remaining: &mut Option<usize>,
    ) -> Result<bool, String> {
        charge(remaining)?;
        if !path.ends_with("/choice") {
            return Ok(false);
        }
        let Some(runtime_guarded::Requirement::InputCheckedCompletionScopes { decisions }) =
            self.runtime_requirement.as_deref()
        else {
            return Ok(false);
        };
        let levels = usize::BITS as usize - decisions.len().max(1).leading_zeros() as usize;
        let units = levels
            .checked_mul(2)
            .and_then(|n| n.checked_mul(1 + path.len().div_ceil(64)))
            .and_then(|n| n.checked_add(1))
            .ok_or("Nested live obligation lookup overflow")?;
        for _ in 0..units {
            charge(remaining)?;
        }
        Ok(decisions.contains(path))
    }

    #[allow(clippy::too_many_arguments)]
    fn run_prediction_with_return_storage_seeded<
        'program,
        R: shared_returns::Returns,
        S: runtime_source::InitialSource<'program, R>,
    >(
        &'program self,
        goal: PredictionGoal<'_>,
        input: &mut impl PredictionInput,
        remaining: &mut Option<usize>,
        base_depth: usize,
        verification: CompletionVerification,
        local: Option<RuleLocalCompletionDecision<'_>>,
        sources: &mut S,
        live: Option<&live_callers::LiveSeed<'_, 'program>>,
        mut shared_seed: Option<R>,
    ) -> Result<PredictionOutcome, String> {
        runtime_work_snapshot(input, "enter", remaining);
        runtime_work_geometry(
            input,
            R::SHARED,
            if matches!(goal, PredictionGoal::Completion { .. }) {
                "completion_enter"
            } else {
                "decision_enter"
            },
            base_depth,
            0,
            1,
        );
        // Row sets a live decision passed through with one surviving
        // alternative; they learn this scan's verdict.
        let mut viability_trail: Vec<ViabilityKey> = Vec::new();
        let scoped_predicate = match goal {
            PredictionGoal::Completion { scope, .. } => scope.scoped_predicate.as_deref(),
            _ => None,
        };
        let inherited_predicate = match goal {
            PredictionGoal::Decision {
                scoped_predicate, ..
            } => scoped_predicate,
            _ => None,
        };
        let parsed_decision = matches!(goal, PredictionGoal::Decision { boundary: None, .. })
            && inherited_predicate.is_none();
        let mut scoped_returns = Vec::new();
        let mut lookahead_mismatch = None;
        let outcome: Result<PredictionOutcome, String> = (|| {
            if goal.live_boundary() {
                for _ in 0..8 {
                    sources.charge(remaining)?;
                }
                if verification != CompletionVerification::InputCheckedCompletion {
                    return Err("Live completion boundary requires its input-checked choice".into());
                }
                let seed = live.ok_or("Live completion boundary has no actual caller seed")?;
                let bound = goal
                    .boundary()
                    .ok_or("Live completion boundary disappeared")?;
                sources.charge(remaining)?;
                if !std::ptr::eq(bound.returns, seed.returns) {
                    return Err("Live completion boundary differs from actual return tail".into());
                }
                sources.charge(remaining)?;
                let eof = self
                    .states
                    .get(seed.eof)
                    .ok_or("Dangling live completion EOF")?;
                let [Edge::Token(PredictionSymbol::End, accepted)] = eof.edges.as_slice() else {
                    return Err("Live completion boundary lacks canonical EOF edge".into());
                };
                sources.charge(remaining)?;
                if *accepted != bound.stop
                    || !self.states.get(bound.stop).is_some_and(|state| {
                        state.accepting && !state.rule_stop && state.edges.is_empty()
                    })
                {
                    return Err(
                        "Live completion boundary differs from actual EOF acceptance".into(),
                    );
                }
            }
            // A LIVE decision must not use unselected nested NFA branches as
            // evidence for outer viability. Reuse the canonical completion
            // decision bindings once for this exact actual-root invocation.
            // This is fresh paid scratch, never retained prediction authority.
            // A nested live decision shares the scope its outermost live caller
            // verified for the same root; it is static for the parse.
            let verified_scope;
            let live_completion_scope = if let Some(scope) = live
                .and_then(|seed| seed.scope)
                .filter(|_| goal.live_boundary())
            {
                let seed = live.ok_or("Live nested commitments have no actual caller seed")?;
                sources.charge(remaining)?;
                Some((scope, seed.root_stop))
            } else if goal.live_boundary() {
                let seed = live.ok_or("Live nested commitments have no actual caller seed")?;
                let work = remaining
                    .as_mut()
                    .ok_or("Live nested commitments require finite original work")?;
                let mut root_start = None;
                for &(start, stop) in self.rules.values() {
                    analysis_charge(work)?;
                    analysis_charge(work)?;
                    if stop == seed.root_stop && root_start.replace(start).is_some() {
                        return Err(
                            "Live nested commitments have an ambiguous root endpoint".into()
                        );
                    }
                }
                let root_start = root_start.ok_or("Live nested commitments have no exact root")?;
                analysis_charge(work)?;
                let root_state = self
                    .states
                    .get(seed.root_stop)
                    .ok_or("Live nested commitments have a dangling root")?;
                if !root_state.rule_stop {
                    return Err("Live nested commitments have a non-root endpoint".into());
                }
                let mut exact_eof = false;
                for &follow in &root_state.follow {
                    analysis_charge(work)?;
                    exact_eof |= follow == seed.eof;
                }
                if !exact_eof {
                    return Err(
                        "Live nested commitments have a foreign root EOF continuation".into(),
                    );
                }
                verified_scope = self.verify_completion_scope_with_verification(
                    root_start,
                    seed.root_stop,
                    work,
                    verification,
                )?;
                Some((&verified_scope, seed.root_stop))
            } else {
                None
            };
            if R::SHARED
                && (live.is_none()
                    || (S::ENABLED && !S::CALLER_NEUTRAL)
                    || (!matches!(goal, PredictionGoal::Decision { boundary: None, .. })
                        && !goal.live_boundary()))
            {
                return Err("Shared returns require the exact uncached outer live decision".into());
            }
            if S::PREPARE_ONLY
                && (live.is_some()
                    || base_depth != 0
                    || local.is_some()
                    || !matches!(goal, PredictionGoal::Decision { boundary: None, .. }))
            {
                return Err("Initial preparation requires an exact outer decision".into());
            }
            // Keep the historical cache destruction point inside this outcome
            // closure; the outer parameter becomes empty before any seeding.
            let mut shared_seed = shared_seed.take();
            let mut pending: VecDeque<_> = match goal {
                PredictionGoal::Decision { decision, .. } => decision
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(alternative, &state)| {
                        let returns = match live {
                            Some(seed) => R::seed(seed.returns, &mut shared_seed, remaining)?,
                            None => R::from_owned(goal.initial_returns())?,
                        };
                        runtime_work_geometry(
                            input,
                            R::SHARED,
                            "initial_row",
                            base_depth,
                            returns.len(),
                            returns.len(),
                        );
                        Ok(PredictionConfiguration {
                            state,
                            returns,
                            alternative,
                            visible: true,
                            guarded: false,
                            full_guard: false,
                        })
                    })
                    .collect::<Result<VecDeque<_>, String>>()?,
                PredictionGoal::Completion { start, .. } => {
                    VecDeque::from([PredictionConfiguration {
                        state: start,
                        returns: R::empty(),
                        alternative: 0,
                        visible: true,
                        guarded: false,
                        full_guard: false,
                    }])
                }
            };
            let mut matched_source_token = false;
            let decision_start = input.replay_position();
            let mut initial = None;
            let mut initial_read = false;
            let mut initial_consumed = false;
            let mut first_closure = true;
            // Full guards break accepting ties with an unguarded exit. A
            // qualified caller walk may establish the guard with its own
            // operand path; otherwise the eager operand probe remains in use.
            let mut full_predicate_conflict = false;
            let guarded_alternatives = match goal.decision() {
                Some(decision) => {
                    self.ordered_guard_alternatives(decision, || charge(remaining))?
                }
                None => BTreeSet::new(),
            };
            let has_full_guard = goal.decision().is_some_and(|decision| {
                guarded_alternatives.iter().any(|&alternative| {
                    let entry = decision.entries[alternative];
                    matches!(self.states[entry].edges.as_slice(), [Edge::Full { .. }])
                })
            });
            let recursive_full = if has_full_guard
                && goal.recursive_first()
                && verification == CompletionVerification::GuardedKeywordAlternatives
                && let Some(decision) = goal.decision()
            {
                let mut analysis = super::GrammarAnalysisWorkBudget::default().units();
                let work = self.predicate_proof_work(
                    remaining,
                    &mut analysis,
                    "Recursive predicate requires a finite shared prediction work budget",
                )?;
                self.recursive_full_predicate_pair(decision, work)?
            } else {
                None
            };
            let first_entry = goal
                .decision()
                .and_then(|decision| decision.entries.first().copied());
            let choice_state = first_entry.and_then(|entry| self.states.get(entry));
            if let Some(first) = first_entry
                && goal
                    .decision()
                    .is_some_and(|decision| decision.exit == Some(1))
                && choice_state.is_some_and(|state| {
                    matches!(state.edges.as_slice(), [Edge::Full { scope: None, .. }])
                })
                && let Some(tail) = self.leading_keyword_tail(first)
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                return goal
                    .selected(self.predict_leading_keyword_tail(first, tail, input, remaining)?);
            }
            let lookahead = choice_state.and_then(|state| state.lookahead);
            let bounded_recursive_guard = lookahead
                .is_some_and(|limit| limit.recursive_guard_cutoff && limit.tokens.get() > 1);
            let mut tokens_left = lookahead.map(|limit| limit.tokens.get());
            let limited_repeat_guard = tokens_left == Some(1)
                && goal
                    .decision()
                    .is_some_and(|decision| decision.exit.is_some());
            let repeat_predicate_entry = lookahead
                .and_then(|_| goal.decision().filter(|decision| decision.exit.is_some()))
                .and_then(|decision| decision.entries.first())
                .and_then(|&entry| self.entry_predicate(entry))
                .map(|(state, _)| state);
            let lookahead_start = lookahead
                .and_then(LookaheadLimit::operand_stop)
                .map(|_| input.checkpoint())
                .transpose()?;
            if let Some(body) = goal
                .decision()
                .and_then(|decision| self.scoped_optional_body(decision))
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                let symbol = runtime_work_read(input, remaining, "scoped_optional")?;
                let take =
                    self.matches_continuation_guard_token(body, symbol.as_ref(), remaining)?;
                return goal.selected(usize::from(!take));
            }
            if choice_state.is_some_and(|state| {
                matches!(
                    state.continuation_guard,
                    Some(
                        ContinuationGuard::CalledFirstChoice | ContinuationGuard::SingleTokenChoice
                    )
                )
            }) && let Some(decision) = goal.decision()
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                let trailing_guard = (choice_state.is_some_and(|state| {
                    state.continuation_guard == Some(ContinuationGuard::SingleTokenChoice)
                }) && decision.exit.is_none())
                .then(|| self.final_arm_full_predicate(decision))
                .flatten();
                let opening = trailing_guard.map(|_| input.checkpoint()).transpose()?;
                let symbol = runtime_work_read(input, remaining, "called_first_choice")?;
                for (alternative, &entry) in decision.entries.iter().enumerate() {
                    if self.matches_continuation_guard_token(entry, symbol.as_ref(), remaining)? {
                        if let Some(((guard, stop), opening)) = trailing_guard.zip(opening)
                            && guard == entry
                        {
                            let depth = base_depth
                                .checked_add(1)
                                .filter(|depth| *depth <= self.call_depth())
                                .ok_or("Parser prediction call depth exceeded")?;
                            input.rewind(opening)?;
                            if !self.probe_backtracking_operand(
                                (entry, stop),
                                CompletionProductivity::Any,
                                input,
                                remaining,
                                depth,
                            )? {
                                return Ok(goal.no_match());
                            }
                        }
                        return goal.selected(alternative);
                    }
                }
                return Ok(goal.no_match());
            }
            if let Some(root) = first_entry.and_then(|body| self.mixed_optional_body_root(body))
                && let Some(exit) = goal.decision().and_then(|decision| decision.exit)
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                return goal.selected(
                    if self.matches_mixed_optional_body(root, input, remaining, base_depth)? {
                        0
                    } else {
                        exit
                    },
                );
            }
            if let Some(stop) = first_entry.and_then(|first| self.mixed_optional_choice_stop(first))
                && let Some(decision) = goal.decision()
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                return match self.select_mixed_optional_choice(
                    decision.entries.iter().copied(),
                    stop,
                    input,
                    remaining,
                    base_depth,
                )? {
                    Some(selected) => goal.selected(selected),
                    None => Ok(goal.no_match()),
                };
            }
            if let Some(first) = first_entry
                && self.has_guarded_token_extension(first)
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                return match self.select_guarded_token_extension(first, input, remaining)? {
                    Some(selected) => goal.selected(selected),
                    None => Ok(goal.no_match()),
                };
            }
            if choice_state.is_some_and(|state| state.unordered_member_selection)
                && let Some(first) = first_entry
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                if let Some(selected) =
                    self.select_unordered_member(first, base_depth, input, remaining)?
                {
                    return goal.selected(selected);
                }
                return Ok(goal.no_match());
            }
            if (has_full_guard || !guarded_alternatives.is_empty())
                && let (Some(first), Some(decision)) = (first_entry, goal.decision())
                && let Some(boundary) = self.backtracking_prefix_boundary(first)
            {
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                match self.select_backtracking_prefix(decision, boundary, input, remaining)? {
                    disjoint::BacktrackingPrefixSelection::Selected { alternative, token } => {
                        // A shared prefix may identify the final arm before
                        // its authored predicate has finished.
                        if let Some((entry, stop)) = self.final_arm_full_predicate(decision)
                            && decision.entries[alternative] == entry
                        {
                            let depth = base_depth
                                .checked_add(1)
                                .filter(|depth| *depth <= self.call_depth())
                                .ok_or("Parser prediction call depth exceeded")?;
                            if !self.probe_backtracking_operand(
                                (entry, stop),
                                CompletionProductivity::Any,
                                input,
                                remaining,
                                depth,
                            )? {
                                lookahead_mismatch = token;
                                return Ok(goal.no_match());
                            }
                        }
                        return goal.selected(alternative);
                    }
                    disjoint::BacktrackingPrefixSelection::Mismatch(position) => {
                        lookahead_mismatch = Some(position);
                    }
                    disjoint::BacktrackingPrefixSelection::GuardedJoin { stop, candidates } => {
                        let depth = base_depth
                            .checked_add(1)
                            .filter(|depth| *depth <= self.call_depth())
                            .ok_or("Parser prediction call depth exceeded")?;
                        return self.probe_backtracking_candidates(
                            goal, stop, candidates, input, remaining, depth,
                        );
                    }
                    disjoint::BacktrackingPrefixSelection::Inconclusive => {}
                }
            }
            if let (Some(first), Some(decision)) = (first_entry, goal.decision())
                && self.uses_local_backtracking_choice(first)
            {
                let boundary = self
                    .backtracking_boundary(first)
                    .ok_or("Missing recursive choice speculation boundary")?;
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(
                        runtime_source::InitialPreparation::Ineligible,
                    ));
                }
                let depth = base_depth
                    .checked_add(1)
                    .filter(|depth| *depth <= self.call_depth())
                    .ok_or("Parser prediction call depth exceeded")?;
                return self
                    .select_backtracking_choice(decision, boundary, goal, input, remaining, depth);
            }
            let ordered_choice = choice_state.is_some_and(|state| state.ordered_choice);
            let ordered_choice_end = if ordered_choice {
                first_entry
                    .and_then(|entry| self.decisions.get(&ordered_choice_boundary_path(entry)))
                    .and_then(|boundary| boundary.entries.first().copied())
            } else {
                None
            };
            let guarded_local_exit = ordered_choice_end.is_some()
                && goal.decision().is_some_and(|decision| {
                    decision.exit.is_some_and(|exit| {
                        matches!(
                            self.states[decision.entries[exit]].edges.as_slice(),
                            [Edge::Full { scope: None, .. }]
                        )
                    })
                });
            let guarded_whole_call = goal
                .decision()
                .filter(|decision| decision.exit.is_none())
                .and(first_entry)
                .is_some_and(|first| {
                    let [Edge::Full { target, stop, scope: None }] = self.states[first].edges.as_slice()
                    else {
                        return false;
                    };
                    let ends_choice = ordered_choice_end == Some(*stop)
                        || recursive_full.as_ref().is_some_and(|pair| {
                            pair.guard == first
                                && pair.guard_precedes_fallback
                                && self.states[*stop].rule_stop
                        });
                    ends_choice
                        && matches!(self.states[*target].edges.as_slice(), [Edge::Call { follow, .. }] if follow == stop)
                });
            // A prepared token frontier does not retain paths that already
            // reached the decision boundary.
            if S::PREPARE_ONLY && ordered_choice_end.is_some() {
                return Ok(PredictionOutcome::InitialPrepared(
                    runtime_source::InitialPreparation::Ineligible,
                ));
            }
            let decision_return_depth =
                goal.boundary().map_or(0, |boundary| boundary.returns.len());
            let mut required_unordered_exits = BTreeMap::new();
            if has_full_guard {
                // Full predicates leave the first required unordered member
                // available to distinguish the branch from its continuation.
                for (path, entry) in self.decisions.range("@unordered-entry/".to_owned()..) {
                    if !path.starts_with("@unordered-entry/") {
                        break;
                    }
                    charge(remaining)?;
                    if let [start, end] = entry.entries.as_slice() {
                        required_unordered_exits.insert(*start, *end);
                    }
                }
            }
            // A failed Full predicate removes the alternative from selection,
            // while its syntax still participates in finding the lookahead
            // token that separates it from the other alternatives.
            let mut failed_guards = BTreeSet::new();
            // The latest alternative that reached a bounded (non-live) stop
            // while longer continuations were still alive; see the greedy
            // bounded acceptance below.
            let mut bounded_fallback: Option<usize> = None;
            loop {
                runtime_work_snapshot(input, "outer", remaining);
                runtime_work_geometry(input, R::SHARED, "pending", base_depth, 0, pending.len());
                sources.charge(remaining)?;
                if pending.is_empty() {
                    if S::PREPARE_ONLY {
                        return Ok(PredictionOutcome::InitialPrepared(
                            runtime_source::InitialPreparation::Ineligible,
                        ));
                    }
                    return Ok(goal.no_match());
                }
                // A live decision reads to the end of input. Once one alternative
                // remains, its verdict depends only on these rows at this
                // position, so a row set an earlier decision already carried to
                // the end is not read again.
                if live_completion_scope.is_some()
                    && !first_closure
                    && local.is_none()
                    && let (Some(position), Some(boundary), Some(first)) =
                        (input.replay_position(), goal.boundary(), pending.front())
                    && Some(first.alternative) != goal.decision().and_then(|d| d.exit)
                    && pending
                        .iter()
                        .all(|row| row.alternative == first.alternative)
                {
                    let alternative = first.alternative;
                    if failed_guards.contains(&alternative) {
                        return Ok(goal.no_match());
                    }
                    let mut rows = Vec::with_capacity(pending.len());
                    for row in &pending {
                        rows.push((
                            row.state,
                            row.returns.materialized(remaining)?.into_owned(),
                            row.visible,
                            row.guarded,
                        ));
                    }
                    rows.sort_unstable();
                    rows.dedup();
                    let key = ViabilityKey {
                        position,
                        stop: boundary.stop,
                        rows,
                    };
                    if let Some(accepted) = input.viability(&key) {
                        return if accepted {
                            goal.selected(alternative)
                        } else {
                            Ok(goal.no_match())
                        };
                    }
                    viability_trail.push(key);
                }
                // Entry First guards may prefetch the current token during
                // THIS closure without consuming its logical frontier. Nested
                // decisions must begin at the pre-closure cursor, then restore
                // the physical cursor holding that still-unconsumed prefetch.
                let logical_frontier = if live_completion_scope.is_some() {
                    sources.charge(remaining)?;
                    Some(input.checkpoint()?)
                } else {
                    None
                };
                if goal.decision().is_some() && !goal.live_boundary() {
                    let first = pending
                        .front()
                        .ok_or("Missing parser prediction alternative")?;
                    let (selected, last) = pending.iter().fold(
                        (first.alternative, first.alternative),
                        |(low, high), row| (low.min(row.alternative), high.max(row.alternative)),
                    );
                    if selected == last {
                        if failed_guards.contains(&selected) {
                            let branching_full_guard = goal.decision().is_some_and(|decision| {
                                let [
                                    Edge::Full {
                                        target,
                                        scope: None,
                                        ..
                                    },
                                ] = self.states[decision.entries[selected]].edges.as_slice()
                                else {
                                    return false;
                                };
                                matches!(
                                    self.states[*target].edges.as_slice(),
                                    [Edge::Epsilon(_), Edge::Epsilon(_), ..]
                                )
                            });
                            if initial_consumed
                                && (guarded_whole_call
                                    || bounded_recursive_guard
                                    || branching_full_guard)
                            {
                                // The last matched token left only the rejected
                                // branch, so it is where selection failed.
                                lookahead_mismatch = input
                                    .replay_position()
                                    .and_then(|position| position.checked_sub(1));
                            }
                            return Ok(goal.no_match());
                        }
                        if S::PREPARE_ONLY {
                            return Ok(PredictionOutcome::InitialPrepared(
                                runtime_source::InitialPreparation::Ineligible,
                            ));
                        }
                        return goal.selected(selected);
                    }
                    if failed_guards.is_empty()
                        && pending
                            .iter()
                            .all(|row| row.state == first.state && row.returns == first.returns)
                        && pending
                            .iter()
                            .all(|row| row.alternative == last || row.guarded)
                    {
                        if S::PREPARE_ONLY {
                            return Ok(PredictionOutcome::InitialPrepared(
                                runtime_source::InitialPreparation::Ineligible,
                            ));
                        }
                        return goal.selected(selected);
                    }
                }
                runtime_work_snapshot(input, "frontier_decision", remaining);
                let mut frontier = Vec::new();
                let mut accepting = BTreeMap::new();
                let mut completed_alternatives = BTreeSet::new();
                let mut continuations = BTreeMap::<_, BTreeMap<usize, bool>>::new();
                let replayed = if S::ENABLED && first_closure && ordered_choice_end.is_none() {
                    runtime_work_snapshot(input, "source_replay", remaining);
                    sources.replay(&mut frontier, &mut accepting, remaining)?
                } else {
                    false
                };
                runtime_work_snapshot(input, "frontier_decision", remaining);
                // Mirror the drained cold deque. The normal loop also replaces it
                // after matching; this explicit cleanup is not a behavior fix.
                if replayed {
                    pending.clear();
                }
                if S::BORROWED_FRONTIER && replayed {
                    sources.charge(remaining)?;
                    if !matches!(goal, PredictionGoal::Decision { boundary: None, .. }) {
                        return Err(
                            "Borrowed runtime frontier requires an unbounded decision".into()
                        );
                    }
                }
                let mut cacheable = true;
                if !replayed {
                    let mut visited = <R::Visited as Default>::default();
                    while let Some(row) = pending.pop_front() {
                        runtime_work_snapshot(input, "closure_visit", remaining);
                        runtime_work_geometry(
                            input,
                            R::SHARED,
                            "pending",
                            base_depth,
                            row.returns.len(),
                            pending.len().saturating_add(1),
                        );
                        sources.charge(remaining)?;
                        if live.is_some() {
                            row.returns.copy_fee(remaining)?;
                        }
                        runtime_work_geometry(
                            input,
                            R::SHARED,
                            "row",
                            base_depth,
                            row.returns.len(),
                            1,
                        );
                        let inserted =
                            shared_returns::VisitedRows::insert(&mut visited, row.clone());
                        runtime_work_geometry(
                            input,
                            R::SHARED,
                            "copy_visited",
                            base_depth,
                            row.returns.len(),
                            row.returns.len(),
                        );
                        runtime_work_geometry(
                            input,
                            R::SHARED,
                            if inserted {
                                "visited_unique"
                            } else {
                                "visited_duplicate"
                            },
                            base_depth,
                            row.returns.len(),
                            shared_returns::VisitedRows::len(&visited),
                        );
                        if !inserted {
                            runtime_work_snapshot(input, "visited_duplicate", remaining);
                            continue;
                        }
                        runtime_work_snapshot(input, "source_ports", remaining);
                        // Explicit eager pure-graph macrosteps only. No default or
                        // completion path acquires this policy; actual effects stay
                        // below in the SAME canonical runtime worker.
                        if S::PORTS
                            && ordered_choice_end.is_none()
                            && matches!(goal, PredictionGoal::Decision { boundary: None, .. })
                            && sources.expand_ports(&row, &mut pending, remaining)?
                        {
                            continue;
                        }
                        runtime_work_snapshot(input, "state_goal", remaining);
                        let state = self
                            .states
                            .get(row.state)
                            .ok_or("Dangling parser prediction state")?;
                        if ordered_choice_end == Some(row.state)
                            && row.returns.len() == decision_return_depth
                            && !failed_guards.contains(&row.alternative)
                        {
                            sources.charge(remaining)?;
                            completed_alternatives.insert(row.alternative);
                        }
                        // Record the state before the token edge. Alternatives
                        // that spell the same token separately can have the
                        // same destination without sharing a continuation yet.
                        // A rejected full predicate still supplies its syntax
                        // until the branches join. Its branch cannot win.
                        if (ordered_choice || !guarded_alternatives.is_empty())
                            && (self.ordered_guard_choices
                                || !failed_guards.contains(&row.alternative))
                            && !goal.live_boundary()
                            && state.edges.iter().any(|edge| {
                                matches!(edge, Edge::Token(symbol, _)
                                    if !guarded_alternatives.is_empty()
                                        || (ordered_choice && *symbol != PredictionSymbol::End))
                            })
                        {
                            sources.charge(remaining)?;
                            continuations
                                .entry((row.state, row.returns.clone()))
                                .or_default()
                                .entry(row.alternative)
                                .and_modify(|guarded| *guarded |= row.guarded)
                                .or_insert(row.guarded);
                        }
                        if S::PREPARE_ONLY
                            && S::CALLER_NEUTRAL
                            && (state.accepting || state.rule_stop || state.edges.is_empty())
                        {
                            return Ok(PredictionOutcome::InitialPrepared(
                                runtime_source::InitialPreparation::Ineligible,
                            ));
                        }
                        if let Some(stop) = goal.root_stop() {
                            if row.state == stop && row.returns.is_empty() {
                                if matches!(goal, PredictionGoal::Completion { .. }) {
                                    return Ok(PredictionOutcome::Completed(
                                        !matches!(
                                            goal,
                                            PredictionGoal::Completion {
                                                productivity:
                                                    CompletionProductivity::MustConsumeSourceToken,
                                                ..
                                            }
                                        ) || matched_source_token,
                                    ));
                                }
                                if !failed_guards.contains(&row.alternative) {
                                    accepting
                                        .entry(row.alternative)
                                        .and_modify(|guarded: &mut bool| *guarded &= row.guarded)
                                        .or_insert(row.guarded);
                                }
                                continue;
                            }
                            if state.accepting {
                                return Err("Completion escaped its exact rule boundary".into());
                            }
                        }
                        let completion_context =
                            if let PredictionGoal::Completion { scope, stop, .. } = goal {
                                Some((scope, stop))
                            } else {
                                live_completion_scope
                            };
                        if let Some(decision) =
                            scoped_predicate.and_then(|plan| plan.scoped_decisions.get(&row.state))
                        {
                            let checkpoint = input.checkpoint()?;
                            sources.charge(remaining)?;
                            let token = runtime_work_read(input, remaining, "scoped_decision");
                            input.rewind(checkpoint)?;
                            let token = token?;
                            let target = token
                                .as_ref()
                                .and_then(|token| decision.tokens.get(token))
                                .copied()
                                .unwrap_or(decision.fallback);
                            pending.push_back(PredictionConfiguration {
                                state: target,
                                ..row
                            });
                            continue;
                        }
                        if live_completion_scope.is_some()
                            && let Some((scope, _)) = completion_context
                        {
                            let levels = usize::BITS as usize
                                - scope.decisions.len().max(1).leading_zeros() as usize;
                            for _ in 0..1 + 2 * levels {
                                sources.charge(remaining)?;
                            }
                        }
                        if let Some((scope, stop)) = completion_context
                            && let Some(bound) = scope.decisions.get(&row.state)
                        {
                            let materialized;
                            let (boundary, nested_depth, local_boundary) = if let Some(local) =
                                local
                            {
                                sources.charge(remaining)?;
                                if bound.path == local.path {
                                    sources.charge(remaining)?;
                                    if !std::ptr::eq(bound.decision, local.decision)
                                        || row.state != local.entry
                                    {
                                        return Err(
                                        "Runtime rule-local choice differs from its qualified fan-out"
                                            .into(),
                                    );
                                    }
                                    // The local decision starts at its own rule boundary,
                                    // but outstanding real outer Calls still count.
                                    let depth = base_depth
                                        .checked_add(row.returns.len())
                                        .ok_or("Parser prediction call depth exceeded")?;
                                    if depth > self.call_depth() {
                                        return Err("Parser prediction call depth exceeded".into());
                                    }
                                    (
                                        DecisionBoundary {
                                            live: false,
                                            stop: local.stop,
                                            returns: &[],
                                        },
                                        depth,
                                        true,
                                    )
                                } else {
                                    materialized = row.returns.materialized(remaining)?;
                                    (
                                        DecisionBoundary {
                                            live: false,
                                            stop,
                                            returns: materialized.as_ref(),
                                        },
                                        base_depth,
                                        false,
                                    )
                                }
                            } else {
                                materialized = row.returns.materialized(remaining)?;
                                (
                                    DecisionBoundary {
                                        live: false,
                                        stop,
                                        returns: materialized.as_ref(),
                                    },
                                    base_depth,
                                    false,
                                )
                            };
                            // Each NEW live interception makes a real recursive
                            // worker invocation, including across sibling loop
                            // iterations with no grammar Call. Debit one probe
                            // depth slot before child seeding/checkpoint/read;
                            // never infer Rust recursion safety from return depth.
                            // Keep the existing combined128 envelope unchanged.
                            let mut at_depth_cap = false;
                            let nested_depth = if live_completion_scope.is_some() {
                                sources.charge(remaining)?;
                                let depth = nested_depth
                                    .checked_add(1)
                                    .ok_or("Parser prediction invocation depth overflow")?;
                                let combined = depth
                                    .checked_add(boundary.returns.len())
                                    .ok_or("Parser prediction invocation depth overflow")?;
                                // The invocation depth bounds real Rust recursion
                                // and stays at the default; the combined stack
                                // follows the configured call depth.
                                if combined > self.call_depth() {
                                    return Err(DEPTH_EXCEEDED.into());
                                }
                                // At the recursion cap the decision is deferred to
                                // the outermost live caller unless it was already
                                // predicted.
                                at_depth_cap = depth >= DEFAULT_CALL_DEPTH;
                                depth
                            } else {
                                nested_depth
                            };
                            // An actual conditional choice keeps its exact LIVE
                            // root/EOF uniqueness obligation when reached inside
                            // another live decision. Ordinary source priority
                            // uses the existing canonical nested worker unchanged.
                            let nested_live = live_completion_scope.is_some()
                                && self.is_input_checked_live_choice(bound.path, remaining)?;
                            let boundary = if nested_live {
                                let seed =
                                    live.ok_or("Nested live choice lost actual caller seed")?;
                                sources.charge(remaining)?;
                                let eof = self
                                    .states
                                    .get(seed.eof)
                                    .ok_or("Nested live choice has dangling EOF")?;
                                let [Edge::Token(PredictionSymbol::End, accepted)] =
                                    eof.edges.as_slice()
                                else {
                                    return Err(
                                        "Nested live choice has no exact EOF acceptance".into()
                                    );
                                };
                                DecisionBoundary {
                                    live: true,
                                    stop: *accepted,
                                    returns: boundary.returns,
                                }
                            } else {
                                boundary
                            };
                            let nested_seed = if nested_live {
                                let seed = live.ok_or("Nested live choice lost original root")?;
                                Some(live_callers::LiveSeed {
                                    returns: boundary.returns,
                                    root_stop: seed.root_stop,
                                    eof: seed.eof,
                                    scope: live_completion_scope.map(|(scope, _)| scope),
                                    scopes: seed.scopes,
                                })
                            } else {
                                None
                            };
                            if local_boundary {
                                sources.charge(remaining)?;
                            }
                            runtime_work_snapshot(input, "nested_decision", remaining);
                            let checkpoint = input.checkpoint()?;
                            let rewind_frontier =
                                logical_frontier.filter(|position| *position != checkpoint);
                            if rewind_frontier.is_some() {
                                // Prepay both adapter moves BEFORE any cursor
                                // mutation. A failed/denied nested probe still
                                // restores the parent's physical prefetch state.
                                sources.charge(remaining)?;
                                sources.charge(remaining)?;
                            }
                            let authored_follow = scoped_predicate.is_some_and(|plan| {
                                plan.scoped_follow_decisions.contains(&row.state)
                            }) || (scope.direct_call_follow
                                == Some(row.state)
                                && row.returns.len() == 1);
                            let nested_goal = PredictionGoal::Decision {
                                decision: bound.decision,
                                recursive_first: bound.recursive_first,
                                boundary: if authored_follow {
                                    None
                                } else {
                                    Some(boundary)
                                },
                                scoped_predicate,
                            };
                            let nested_depth = if authored_follow {
                                nested_depth
                                    .checked_add(row.returns.len())
                                    .ok_or("Parser prediction call depth exceeded")?
                            } else {
                                nested_depth
                            };
                            // Sibling members with bodies reach the same nested
                            // decision at the same input position under the same
                            // boundary many times; its selection depends only on
                            // that key, so it is predicted once. Errors are not
                            // retained.
                            let memo_key = NestedDecisionKey {
                                decision: std::ptr::from_ref(bound.decision) as usize,
                                start: rewind_frontier.unwrap_or(checkpoint),
                                live: boundary.live,
                                stop: boundary.stop,
                                returns: boundary.returns.to_vec(),
                                authored_follow,
                                scoped_predicate: scoped_predicate
                                    .map(|plan| std::ptr::from_ref(plan) as usize),
                                nested_live,
                                local: local
                                    .map(|local| std::ptr::from_ref(local.decision) as usize),
                                verification,
                                root: live.map(|seed| (seed.root_stop, seed.eof)),
                            };
                            let selected = if let Some(selected) =
                                input.nested_decision_outcome(&memo_key)
                            {
                                selected
                            } else {
                                if at_depth_cap {
                                    if local.is_none()
                                        && input.defer_nested_decision(DeferredNestedDecision {
                                            key: memo_key,
                                            state: row.state,
                                        })
                                    {
                                        return Err(NESTED_DECISION_DEFERRED.into());
                                    }
                                    return Err(DEPTH_EXCEEDED.into());
                                }
                                let selection = (|| {
                                    if let Some(position) = rewind_frontier {
                                        input.rewind(position)?;
                                    }
                                    if nested_live {
                                        self.run_prediction_with_live_seed(
                                            nested_goal,
                                            input,
                                            remaining,
                                            nested_depth,
                                            verification,
                                            local,
                                            &mut runtime_source::NoInitialSource,
                                            nested_seed.as_ref(),
                                        )
                                    } else {
                                        self.run_prediction_at_depth_with_local_decision(
                                            nested_goal,
                                            input,
                                            remaining,
                                            nested_depth,
                                            verification,
                                            local,
                                        )
                                    }
                                })();
                                runtime_work_snapshot(input, "cleanup", remaining);
                                let selection = if local_boundary || rewind_frontier.is_some() {
                                    // Restoration was prepaid. Keep the semantic failure
                                    // if the explicit adapter's restoration also fails.
                                    match (selection, input.rewind(checkpoint)) {
                                        (Err(original), Err(cleanup)) => {
                                            return Err(if local_boundary {
                                                format!(
                                                    "{original}; local nullable rewind failed: {cleanup}"
                                                )
                                            } else {
                                                format!(
                                                    "{original}; live frontier rewind failed: {cleanup}"
                                                )
                                            });
                                        }
                                        (_, Err(cleanup)) => return Err(cleanup),
                                        (result, Ok(())) => result,
                                    }
                                } else {
                                    input.rewind(checkpoint)?;
                                    selection
                                };
                                // A deferral below records this decision too, so
                                // the whole interrupted chain is resolved deepest
                                // first before the outer prediction restarts.
                                if local.is_none()
                                    && matches!(&selection, Err(error) if error == NESTED_DECISION_DEFERRED)
                                {
                                    input.defer_nested_decision(DeferredNestedDecision {
                                        key: memo_key.clone(),
                                        state: row.state,
                                    });
                                }
                                let selected = match selection? {
                                    PredictionOutcome::Selected(selected) => {
                                        selected.or(bound.decision.exit)
                                    }
                                    PredictionOutcome::Completed(_)
                                    | PredictionOutcome::InitialPrepared(_) => {
                                        return Err("Nested decision returned completion".into());
                                    }
                                };
                                input.record_nested_decision_outcome(memo_key, selected);
                                selected
                            };
                            let Some(selected) = selected else {
                                if live_completion_scope.is_some() {
                                    // Only THIS actual outer owner/context failed;
                                    // other alternatives keep their FIFO position.
                                    continue;
                                }
                                return Ok(PredictionOutcome::Completed(false));
                            };
                            let target = *bound
                                .decision
                                .entries
                                .get(selected)
                                .ok_or("Invalid completion decision alternative")?;
                            pending.push_back(PredictionConfiguration {
                                state: target,
                                ..row
                            });
                            continue;
                        }
                        let called_arm =
                            state.continuation_guard == Some(ContinuationGuard::CalledChoiceArm);
                        let quantified_follow =
                            state.continuation_guard == Some(ContinuationGuard::QuantifiedFollow);
                        if (called_arm
                            || quantified_follow
                            || state.continuation_guard == Some(ContinuationGuard::Preferred)
                            || (state.continuation_guard
                                == Some(ContinuationGuard::ParsedFirstChoice)
                                && parsed_decision))
                            && row.visible
                            && goal.decision().is_some_and(|decision| {
                                decision.entries.get(row.alternative) == Some(&row.state)
                            })
                        {
                            if S::PREPARE_ONLY {
                                return Ok(PredictionOutcome::InitialPrepared(
                                    runtime_source::InitialPreparation::Ineligible,
                                ));
                            }
                            if S::ENABLED {
                                cacheable = false;
                            }
                            if !initial_read {
                                initial =
                                    runtime_work_read(input, remaining, "preferred_continuation")?;
                                initial_read = true;
                            }
                            if self.matches_continuation_guard_token(
                                row.state,
                                initial.as_ref(),
                                remaining,
                            )? {
                                return goal.selected(row.alternative);
                            }
                            if quantified_follow {
                                match self.predict_quantified_follow(
                                    row.state,
                                    initial.as_ref(),
                                    input,
                                    remaining,
                                    |earlier, remaining| {
                                        let decision = goal
                                            .decision()
                                            .ok_or("Missing quantified choice decision")?;
                                        let mut failed = 0;
                                        for index in &failed_guards {
                                            charge(remaining)?;
                                            if decision.entries.get(*index).is_some_and(|entry| {
                                                earlier.binary_search(entry).is_ok()
                                            }) {
                                                failed += 1;
                                            }
                                        }
                                        Ok(failed == earlier.len())
                                    },
                                )? {
                                    FollowSelection::Continuation => {
                                        return goal.selected(row.alternative);
                                    }
                                    FollowSelection::NoMatch => return Ok(goal.no_match()),
                                    FollowSelection::Ordinary => {}
                                }
                            }
                            if called_arm {
                                continue;
                            }
                        }
                        if state.accepting && !failed_guards.contains(&row.alternative) {
                            accepting
                                .entry(row.alternative)
                                .and_modify(|guarded: &mut bool| *guarded &= row.guarded)
                                .or_insert(row.guarded);
                            runtime_work_geometry(
                                input,
                                R::SHARED,
                                "accepting",
                                base_depth,
                                row.returns.len(),
                                accepting.len(),
                            );
                        }
                        if state.rule_stop {
                            runtime_work_snapshot(
                                input,
                                if row.returns.len() == 0 {
                                    "follow"
                                } else {
                                    "return"
                                },
                                remaining,
                            );
                            if let Some((target, rest)) =
                                row.returns.popped(remaining, live.is_some())?
                            {
                                if scoped_returns.last() == Some(&row.returns.len()) {
                                    sources.charge(remaining)?;
                                    input.return_predicate_hidden(remaining)?;
                                    scoped_returns.pop();
                                }
                                runtime_work_geometry(
                                    input,
                                    R::SHARED,
                                    "pop",
                                    base_depth,
                                    rest.len(),
                                    1,
                                );
                                runtime_work_geometry(
                                    input,
                                    R::SHARED,
                                    "copy_pop",
                                    base_depth,
                                    rest.len(),
                                    rest.len(),
                                );
                                pending.push_back(PredictionConfiguration {
                                    state: target,
                                    returns: rest,
                                    alternative: row.alternative,
                                    visible: row.visible,
                                    guarded: row.guarded,
                                    full_guard: row.full_guard,
                                });
                            } else {
                                if goal.root_stop().is_some() && !goal.live_boundary() {
                                    return Err(
                                        "Completion requires an exact rule return context".into()
                                    );
                                }
                                if let Some(seed) = live {
                                    if row.state != seed.root_stop {
                                        return Err(
                                            "Live prediction escaped its actual entry return"
                                                .into(),
                                        );
                                    }
                                    sources.charge(remaining)?;
                                    pending.push_back(PredictionConfiguration {
                                        state: seed.eof,
                                        ..row
                                    });
                                    continue;
                                }
                                if state.follow.is_empty() {
                                    return Err("Caller FOLLOW context required".into());
                                }
                                runtime_work_geometry(
                                    input,
                                    R::SHARED,
                                    "follow_fanout",
                                    base_depth,
                                    row.returns.len(),
                                    state.follow.len(),
                                );
                                for &target in &state.follow {
                                    sources.charge(remaining)?;
                                    pending.push_back(PredictionConfiguration {
                                        state: target,
                                        ..row.clone()
                                    });
                                    runtime_work_geometry(
                                        input,
                                        R::SHARED,
                                        "follow_step",
                                        base_depth,
                                        row.returns.len(),
                                        1,
                                    );
                                    runtime_work_geometry(
                                        input,
                                        R::SHARED,
                                        "copy_follow",
                                        base_depth,
                                        row.returns.len(),
                                        row.returns.len(),
                                    );
                                }
                            }
                            continue;
                        }
                        // The visited set already owns its exact full-key copy.
                        // Earlier siblings clone this row; the last edge can
                        // consume the owned original without another clone.
                        let move_single = R::MOVE_SINGLE_EDGE && state.edges.len() == 1;
                        let last_edge = state.edges.len().saturating_sub(1);
                        let mut edge_row = Some(row);
                        for (edge_index, edge) in state.edges.iter().enumerate() {
                            let move_edge =
                                move_single || (R::MOVE_LAST_EDGE && edge_index == last_edge);
                            let row = edge_row
                                .as_ref()
                                .ok_or("Missing runtime prediction edge row")?;
                            runtime_work_snapshot(
                                input,
                                match edge {
                                    Edge::Epsilon(_) | Edge::Action(_) => "epsilon_action",
                                    Edge::Call { .. } => "call",
                                    Edge::First { .. } => "first_edge",
                                    Edge::Full { .. } => "full_edge",
                                    Edge::Token(..) => "token_edge",
                                },
                                remaining,
                            );
                            sources.charge(remaining)?;
                            if !move_edge && live.is_some() {
                                row.returns.copy_fee(remaining)?;
                            }
                            let mut next = if move_edge {
                                edge_row
                                    .take()
                                    .ok_or("Missing owned runtime prediction edge row")?
                            } else {
                                row.clone()
                            };
                            if !move_edge {
                                runtime_work_geometry(
                                    input,
                                    R::SHARED,
                                    "copy_edge",
                                    base_depth,
                                    next.returns.len(),
                                    next.returns.len(),
                                );
                            }
                            if S::PREPARE_ONLY
                                && S::CALLER_NEUTRAL
                                && matches!(
                                    edge,
                                    Edge::Action(_) | Edge::First { .. } | Edge::Full { .. }
                                )
                            {
                                return Ok(PredictionOutcome::InitialPrepared(
                                    runtime_source::InitialPreparation::Ineligible,
                                ));
                            }
                            match edge {
                                Edge::Epsilon(target) => {
                                    if required_unordered_exits.get(&next.state) == Some(target) {
                                        continue;
                                    }
                                    next.state = *target;
                                }
                                Edge::Action(target) => {
                                    next.state = *target;
                                    next.visible = false;
                                }
                                Edge::First { path, target } => {
                                    if let PredictionGoal::Completion { scope, .. } = goal {
                                        if scope.guards.get(&next.state)
                                            != Some(&CompletionGuard::First(path.as_str()))
                                        {
                                            return Err(format!(
                                                "Unbound completion guard at {path}"
                                            ));
                                        }
                                        // The enclosing nested decision has already
                                        // committed. Actual body traversal executes no
                                        // second predicate or semantic callback.
                                        next.state = *target;
                                    } else {
                                        let decision = goal.decision().ok_or_else(|| {
                                        format!(
                                            "Completion requires nested commitment support at {path}"
                                        )
                                    })?;
                                        if next.visible
                                            && (decision.entries.get(next.alternative)
                                                == Some(&next.state)
                                                || (next.alternative == 0
                                                    && repeat_predicate_entry == Some(next.state)))
                                        {
                                            if S::PREPARE_ONLY {
                                                return Ok(PredictionOutcome::InitialPrepared(
                                                    runtime_source::InitialPreparation::Ineligible,
                                                ));
                                            }
                                            if S::ENABLED {
                                                cacheable = false;
                                            }
                                            if !initial_read {
                                                initial = runtime_work_read(
                                                    input,
                                                    remaining,
                                                    "first_edge",
                                                )?;
                                                initial_read = true;
                                            }
                                            let guard = self
                                                .first_guards
                                                .get(path)
                                                .ok_or("Unbound first-token predicate")?;
                                            if state.continuation_guard
                                                == Some(ContinuationGuard::Shadowed)
                                                && self.matches_continuation_guard_token(
                                                    next.state,
                                                    initial.as_ref(),
                                                    remaining,
                                                )?
                                            {
                                                continue;
                                            }
                                            if !initial
                                                .as_ref()
                                                .is_some_and(|symbol| guard.contains(symbol))
                                            {
                                                continue;
                                            }
                                            let speculative_optional = state.continuation_guard
                                                == Some(ContinuationGuard::SpeculativeOptional);
                                            if speculative_optional
                                                && let Some(boundary) = goal.boundary()
                                                && self.matches_continuation_guard_token(
                                                    next.state,
                                                    initial.as_ref(),
                                                    remaining,
                                                )?
                                            {
                                                let path =
                                                    speculative_optional_choice_path(next.state);
                                                let choice = self
                                                    .decisions
                                                    .get(&path)
                                                    .ok_or("Missing speculative optional choice")?;
                                                let start = decision_start.ok_or(
                                                    "Speculative optional choice requires replayable input",
                                                )?;
                                                let depth = base_depth
                                                    .checked_add(1)
                                                    .filter(|&depth| depth <= self.call_depth())
                                                    .ok_or(
                                                        "Parser prediction call depth exceeded",
                                                    )?;
                                                let checkpoint = input.checkpoint()?;
                                                sources.charge(remaining)?;
                                                sources.charge(remaining)?;
                                                input.rewind(start)?;
                                                let selected = self
                                                    .run_prediction_at_depth_with_local_decision(
                                                        PredictionGoal::Decision {
                                                            decision: choice,
                                                            recursive_first: self
                                                                .recursive_decisions
                                                                .contains(&path),
                                                            boundary: Some(boundary),
                                                            scoped_predicate: inherited_predicate,
                                                        },
                                                        input,
                                                        remaining,
                                                        depth,
                                                        verification,
                                                        local,
                                                    );
                                                input.rewind(checkpoint)?;
                                                return match selected? {
                                                    PredictionOutcome::Selected(Some(_)) => goal.selected(next.alternative),
                                                    PredictionOutcome::Selected(None) => Ok(goal.no_match()),
                                                    _ => Err("Unexpected speculative optional choice outcome".into()),
                                                };
                                            }
                                            if state.continuation_guard
                                                == Some(ContinuationGuard::Leading)
                                                || speculative_optional
                                                || limited_repeat_guard
                                            {
                                                return goal.selected(next.alternative);
                                            }
                                            next.guarded = true;
                                        }
                                        next.state = *target;
                                    }
                                }
                                Edge::Full {
                                    target,
                                    stop,
                                    scope,
                                } => {
                                    if let PredictionGoal::Completion { scope, .. } = goal {
                                        if scope.guards.get(&next.state)
                                            != Some(&CompletionGuard::Full)
                                        {
                                            return Err("Unbound completion full predicate".into());
                                        }
                                    } else if let Some(decision) = goal.decision()
                                        && next.visible
                                        && (decision.entries.get(next.alternative)
                                            == Some(&next.state)
                                            || (next.alternative == 0
                                                && repeat_predicate_entry == Some(next.state)))
                                    {
                                        if S::PREPARE_ONLY {
                                            return Ok(PredictionOutcome::InitialPrepared(
                                                runtime_source::InitialPreparation::Ineligible,
                                            ));
                                        }
                                        if S::ENABLED {
                                            cacheable = false;
                                        }
                                        if matches!(
                                            state.continuation_guard,
                                            Some(
                                                ContinuationGuard::LeadingFull
                                                    | ContinuationGuard::LeadingFullWithFollow
                                                    | ContinuationGuard::CalledFull
                                            )
                                        ) {
                                            if !initial_read {
                                                initial = runtime_work_read(
                                                    input,
                                                    remaining,
                                                    "full_edge_first",
                                                )?;
                                                initial_read = true;
                                            }
                                            if !self.matches_continuation_guard_token(
                                                next.state,
                                                initial.as_ref(),
                                                remaining,
                                            )? {
                                                continue;
                                            }
                                        }
                                        let scoped_exit = scope
                                            .as_ref()
                                            .and(decision.exit)
                                            .filter(|&exit| exit != next.alternative);
                                        if let Some(scope) = scope
                                            && (!scope.nullable || scope.entire_empty_repeat)
                                        {
                                            if !initial_read {
                                                initial = runtime_work_read(
                                                    input,
                                                    remaining,
                                                    "full_edge_first",
                                                )?;
                                                initial_read = true;
                                            }
                                            if !initial
                                                .as_ref()
                                                .is_some_and(|symbol| scope.first.contains(symbol))
                                            {
                                                if let Some(exit) = scoped_exit {
                                                    return goal.selected(exit);
                                                }
                                                continue;
                                            }
                                        }
                                        if state.continuation_guard
                                            == Some(ContinuationGuard::Shadowed)
                                        {
                                            if !initial_read {
                                                initial = runtime_work_read(
                                                    input,
                                                    remaining,
                                                    "full_edge_first",
                                                )?;
                                                initial_read = true;
                                            }
                                            if self.matches_continuation_guard_token(
                                                next.state,
                                                initial.as_ref(),
                                                remaining,
                                            )? {
                                                continue;
                                            }
                                        }
                                        if recursive_full.as_ref().is_some_and(|pair| {
                                            !pair.guard_precedes_fallback
                                                && pair.guard == next.state
                                        }) {
                                            // The earlier unguarded branch owns this prefix.
                                            continue;
                                        }
                                        if self.runtime_requirement.is_some()
                                            && (goal.boundary().is_some()
                                                || live
                                                    .is_some_and(|seed| !seed.returns.is_empty()))
                                            && decision
                                                .exit
                                                .is_some_and(|exit| exit != next.alternative)
                                        {
                                            // A qualified runtime enter/exit decision walks the guarded
                                            // operand to its exact caller boundary. An accepted
                                            // enter path itself witnesses the full predicate;
                                            // probing only the operand can be ambiguous at a
                                            // shorter valid prefix (a in a.b). Keep both paths
                                            // alive and use the guard only at acceptance.
                                            if remaining.is_none() {
                                                return Err("Full syntactic predicate requires a finite shared prediction work budget".into());
                                            }
                                            next.guarded = true;
                                            next.full_guard = true;
                                            full_predicate_conflict = true;
                                            next.state = *target;
                                            pending.push_back(next);
                                            continue;
                                        }
                                        let start = decision_start.ok_or(
                                            "Full syntactic predicate requires replayable input",
                                        )?;
                                        let checkpoint = input.checkpoint()?;
                                        let scope_lookahead = scope
                                            .as_deref()
                                            .or(inherited_predicate)
                                            .and_then(|_| input.lookahead_mark());
                                        // Every speculative read uses this same charged input;
                                        // restoration also occurs after a failed or exhausted probe.
                                        if remaining.is_none()
                                            && !self.allows_unbounded_predicate_replay()
                                        {
                                            return Err("Full syntactic predicate requires a finite shared prediction work budget".into());
                                        }
                                        // Reserve cleanup before any speculative cursor change.
                                        // Exhaustion cannot deny restoration or refund this unit.
                                        runtime_work_snapshot(input, "cleanup", remaining);
                                        sources.charge(remaining)?;
                                        runtime_work_snapshot(input, "full_edge", remaining);
                                        let keyword_check = verification
                                            == CompletionVerification::GuardedKeywordAlternatives;
                                        let mut keyword_mismatch = false;
                                        let mut scoped = false;
                                        let mut projected_choice = false;
                                        let mut projected_commit = false;
                                        let probe = (|| {
                                            sources.charge(remaining)?;
                                            input.rewind(start)?;
                                            if let Some(scope) = scope
                                                && scope.scoped_calls.is_empty()
                                                && !scope.entire_empty_repeat
                                            {
                                                for _ in &scope.hidden {
                                                    sources.charge(remaining)?;
                                                }
                                                input.enter_predicate_hidden(
                                                    &scope.hidden,
                                                    remaining,
                                                )?;
                                                scoped = true;
                                            }
                                            let scoped_predicate = match scope.as_deref() {
                                                Some(plan) => (plan.entire_empty_repeat
                                                    || !plan.scoped_calls.is_empty())
                                                .then_some(plan),
                                                None => inherited_predicate,
                                            };
                                            if keyword_check
                                                && scoped_predicate.is_none()
                                                && self.keyword_input_excludes(
                                                    *target, *stop, input, remaining,
                                                )?
                                            {
                                                keyword_mismatch = true;
                                                return Ok(PredictionOutcome::Completed(false));
                                            }
                                            let depth = base_depth
                                                .checked_add(next.returns.len())
                                                .and_then(|value| value.checked_add(1))
                                                .ok_or("Parser prediction call depth exceeded")?;
                                            if depth > self.call_depth() {
                                                return Err(
                                                    "Parser prediction call depth exceeded".into(),
                                                );
                                            }
                                            // Without a host step ceiling, only the
                                            // grammar proof has its own finite grant.
                                            let mut analysis =
                                                super::GrammarAnalysisWorkBudget::default().units();
                                            let work = self.predicate_proof_work(
                                                remaining,
                                                &mut analysis,
                                                "Full syntactic predicate requires a finite shared prediction work budget",
                                            )?;
                                            if self.ordered_guard_choices
                                                && local.is_none()
                                                && scope.as_ref().is_none_or(|plan| {
                                                    !plan.entire_empty_repeat
                                                        && !plan.productive_repeat
                                                })
                                                && scoped_predicate.is_none_or(|plan| {
                                                    !plan.entire_empty_repeat
                                                        && !plan.productive_repeat
                                                })
                                                && let Some(probe) =
                                                    self.trailing_probe(*target, *stop, work)?
                                            {
                                                if let Some(prefix_stop) = probe.prefix_stop {
                                                    let (prefix, _) = self
                                                        .verify_completion_scope_inner_with_local_decision(
                                                            *target,
                                                            prefix_stop,
                                                            work,
                                                            verification,
                                                            None,
                                                            scoped_predicate,
                                                        )?;
                                                    let matched = self
                                                        .run_prediction_at_depth_with_local_decision(
                                                            PredictionGoal::Completion {
                                                                start: *target,
                                                                stop: prefix_stop,
                                                                scope: &prefix,
                                                                productivity: CompletionProductivity::Any,
                                                            },
                                                            input,
                                                            remaining,
                                                            depth,
                                                            verification,
                                                            None,
                                                        )?;
                                                    if !matches!(
                                                        matched,
                                                        PredictionOutcome::Completed(true)
                                                    ) {
                                                        projected_choice = true;
                                                        return Ok(PredictionOutcome::Completed(
                                                            false,
                                                        ));
                                                    }
                                                }
                                                projected_choice = true;
                                                projected_commit = decision.exit.is_some()
                                                    || probe.has_distinct_start(
                                                        self,
                                                        *target,
                                                        decision,
                                                        next.alternative,
                                                        remaining,
                                                    )?;
                                                return probe
                                                    .matches(input, remaining, scoped_predicate)
                                                    .map(PredictionOutcome::Completed);
                                            }
                                            let productivity = if scope
                                                .as_ref()
                                                .is_some_and(|plan| plan.productive_repeat)
                                            {
                                                CompletionProductivity::MustConsumeSourceToken
                                            } else {
                                                CompletionProductivity::Any
                                            };
                                            // The same graph fact, charged the same
                                            // work, when this source verified it before.
                                            let scope = if let Some(plan) = scoped_predicate {
                                                let (scope, _) = self
                                                    .verify_completion_scope_inner_with_local_decision(
                                                        *target,
                                                        *stop,
                                                        work,
                                                        verification,
                                                        local,
                                                        Some(plan),
                                                    )?;
                                                std::rc::Rc::new(scope)
                                            } else if let Some(scopes) =
                                                live.and_then(|seed| seed.scopes)
                                            {
                                                scopes.verified(
                                                    self,
                                                    (*target, *stop),
                                                    work,
                                                    verification,
                                                    local,
                                                )?
                                            } else if local.is_none()
                                                && !guarded_local_exit
                                                && let Some(scopes) = sources.ordinary_scopes()
                                            {
                                                scopes.verified_ordinary(
                                                    self,
                                                    (*target, *stop),
                                                    work,
                                                    verification,
                                                )?
                                            } else {
                                                let mut verified = self
                                                    .verify_completion_scope_with_local_decision(
                                                        *target,
                                                        *stop,
                                                        work,
                                                        verification,
                                                        local,
                                                    )?;
                                                // The optional's exit probes the required call to
                                                // its exact end. A choice that uses caller tokens
                                                // still needs them for selection within that call.
                                                if guarded_local_exit
                                                    && decision.exit == Some(next.alternative)
                                                    && let [Edge::Call { target: call, follow }] = self.states[*target].edges.as_slice()
                                                    && follow == stop
                                                    && let Some(bound) = verified.decisions.get(call)
                                                    && bound.decision.entries.first().is_some_and(|&first| {
                                                        self.states[first].continuation_guard
                                                            == Some(ContinuationGuard::LeadingFullWithFollow)
                                                    })
                                                {
                                                    verified.direct_call_follow = Some(*call);
                                                }
                                                std::rc::Rc::new(verified)
                                            };
                                            self.run_prediction_at_depth_with_local_decision(
                                                PredictionGoal::Completion {
                                                    start: *target,
                                                    stop: *stop,
                                                    scope: &scope,
                                                    productivity,
                                                },
                                                input,
                                                remaining,
                                                depth,
                                                verification,
                                                local,
                                            )
                                        })();
                                        // Cleanup was prepaid. Preserve the actual probe
                                        // failure when its allowance is exhausted.
                                        runtime_work_snapshot(input, "cleanup", remaining);
                                        if scoped {
                                            input.leave_predicate_hidden();
                                        }
                                        input.rewind(checkpoint)?;
                                        let qualified_recursive_guard = matches!(
                                            state.continuation_guard,
                                            Some(
                                                ContinuationGuard::Leading
                                                    | ContinuationGuard::LeadingFull
                                                    | ContinuationGuard::LeadingFullWithFollow
                                                    | ContinuationGuard::CalledFull
                                            )
                                        ) || (scope.is_some()
                                            && state.continuation_guard
                                                == Some(ContinuationGuard::Shadowed))
                                            || recursive_full
                                                .as_ref()
                                                .is_some_and(|pair| pair.guard == next.state);
                                        match probe? {
                                            PredictionOutcome::Completed(true) => {
                                                // A nullable operand that guards only a prefix
                                                // still needs the rest of the iteration to match.
                                                let scoped_commit = scoped_exit.is_some()
                                                    && scope.as_ref().is_some_and(|plan| {
                                                        !plan.nullable || plan.entire_empty_repeat
                                                    });
                                                if qualified_recursive_guard || scoped_commit || projected_commit || limited_repeat_guard {
                                                    return goal.selected(next.alternative);
                                                }
                                                next.guarded = true;
                                                next.full_guard = true;
                                            }
                                            PredictionOutcome::Completed(false) => {
                                                // A local optional exit may itself be guarded by
                                                // the following required operand. A failed exit
                                                // is distinct from an ordinary skip if the body
                                                // cannot be selected either.
                                                if guarded_local_exit
                                                    && decision.exit == Some(next.alternative)
                                                {
                                                    lookahead_mismatch = decision_start;
                                                }
                                                // A rejected scoped predicate
                                                // does not own error recovery.
                                                if let Some(mark) = scope_lookahead {
                                                    input.restore_lookahead(mark);
                                                }
                                                if let Some(exit) = scoped_exit {
                                                    return goal.selected(exit);
                                                }
                                                if limited_repeat_guard
                                                    && let Some(exit) = decision.exit
                                                {
                                                    return goal.selected(exit);
                                                }
                                                if (keyword_mismatch || projected_choice)
                                                    && decision.entries.len() == 2
                                                    && let Some(exit) = decision.exit
                                                    && exit != next.alternative
                                                {
                                                    return goal.selected(exit);
                                                }
                                                if qualified_recursive_guard && !guarded_whole_call {
                                                    // A prefix guard can leave recovery to the
                                                    // fallback. A whole call's syntax still helps
                                                    // locate the token that separates the arms.
                                                    continue;
                                                }
                                                if !guarded_alternatives.contains(&next.alternative) {
                                                    continue;
                                                }
                                                failed_guards.insert(next.alternative);
                                            }
                                            PredictionOutcome::InitialPrepared(_) => return Err("Unexpected initial preparation outcome in Full predicate".into()),
                                            PredictionOutcome::Selected(_) => {
                                                return Err("Full predicate returned a decision".into());
                                            }
                                        }
                                    }
                                    next.state = *target;
                                }
                                Edge::Call { target, follow } => {
                                    if next.returns.len().saturating_add(base_depth)
                                        >= self.call_depth()
                                    {
                                        return Err("Parser prediction call depth exceeded".into());
                                    }
                                    next.state = *target;
                                    next.returns.push_return(*follow, remaining)?;
                                    if let Some(hidden) = scoped_predicate
                                        .and_then(|plan| plan.scoped_calls.get(target))
                                    {
                                        for _ in hidden {
                                            sources.charge(remaining)?;
                                        }
                                        input.enter_predicate_hidden(hidden, remaining)?;
                                        scoped_returns.push(next.returns.len());
                                    }
                                    if S::PREPARE_ONLY && S::CALLER_NEUTRAL {
                                        sources.prefix_depth(next.returns.len(), remaining)?;
                                    }
                                    runtime_work_geometry(
                                        input,
                                        R::SHARED,
                                        "push",
                                        base_depth,
                                        next.returns.len(),
                                        1,
                                    );
                                }
                                Edge::Token(symbol, target) => {
                                    next.state = *target;
                                    next.visible = false;
                                    let return_len = next.returns.len();
                                    frontier.push((symbol, next));
                                    runtime_work_geometry(
                                        input,
                                        R::SHARED,
                                        "frontier",
                                        base_depth,
                                        return_len,
                                        frontier.len(),
                                    );
                                    continue;
                                }
                            }
                            pending.push_back(next);
                        }
                    }
                }
                if S::ENABLED
                    && first_closure
                    && ordered_choice_end.is_none()
                    && !replayed
                    && cacheable
                {
                    runtime_work_snapshot(input, "source_publish", remaining);
                    sources.remember(&frontier, &accepting, remaining)?;
                }
                runtime_work_snapshot(input, "frontier_decision", remaining);
                runtime_work_geometry(input, R::SHARED, "frontier", base_depth, 0, frontier.len());
                runtime_work_geometry(
                    input,
                    R::SHARED,
                    "accepting",
                    base_depth,
                    0,
                    accepting.len(),
                );
                if S::PREPARE_ONLY {
                    return Ok(PredictionOutcome::InitialPrepared(if cacheable {
                        runtime_source::InitialPreparation::Prepared
                    } else {
                        runtime_source::InitialPreparation::Ineligible
                    }));
                }
                // Shared completion at entry leaves each alternative's
                // consuming tokens eligible, but does not recover on an
                // unmatched first token by inventing a continuation.
                let shared_at_entry = first_closure && completed_alternatives.len() > 1;
                first_closure = false;
                if !shared_at_entry
                    && completed_alternatives.len() > 1
                    && let Some(&preferred) = completed_alternatives.first()
                {
                    let allowed = |alternative| {
                        alternative == preferred || !completed_alternatives.contains(&alternative)
                    };
                    bounded_fallback = bounded_fallback.filter(|&alternative| allowed(alternative));
                    accepting.retain(|&alternative, _| allowed(alternative));
                    frontier.retain(|(_, row)| allowed(row.alternative));
                    for alternatives in continuations.values_mut() {
                        alternatives.retain(|&alternative, _| allowed(alternative));
                    }
                    if frontier.iter().all(|(_, row)| row.alternative == preferred)
                        && accepting
                            .keys()
                            .all(|&alternative| alternative == preferred)
                    {
                        return goal.selected(preferred);
                    }
                }
                if matches!(goal, PredictionGoal::Completion { .. }) && frontier.is_empty() {
                    return Ok(PredictionOutcome::Completed(false));
                }
                if accepting.len() > 1 {
                    // A bounded nested choice can converge at its stop
                    // without ever crossing a shared token edge.
                    let ordered = !goal.live_boundary()
                        && !guarded_alternatives.is_empty()
                        && accepting
                            .iter()
                            .filter(|&(alternative, passed)| {
                                !(*passed && guarded_alternatives.contains(alternative))
                            })
                            .take(2)
                            .count()
                            <= 1;
                    let last = *accepting
                        .last_key_value()
                        .ok_or("Missing accepting alternative")?
                        .0;
                    // A full syntactic predicate also resolves an accepted
                    // guarded/fallback tie at an exact live caller boundary.
                    // Keep ordinary live ambiguity and early commitment unchanged.
                    if ordered_choice
                        || ordered
                        || ((!goal.live_boundary() || full_predicate_conflict)
                            && accepting
                                .iter()
                                .all(|(alternative, guarded)| *alternative == last || *guarded))
                    {
                        let selected = *accepting
                            .first_key_value()
                            .ok_or("Missing accepting alternative")?
                            .0;
                        if S::PREPARE_ONLY {
                            return Ok(PredictionOutcome::InitialPrepared(
                                runtime_source::InitialPreparation::Ineligible,
                            ));
                        }
                        return goal.selected(selected);
                    }
                    return Err("Ambiguous parser prediction requires predicate resolution".into());
                }
                if goal.boundary().is_some() && frontier.is_empty() {
                    return match accepting
                        .first_key_value()
                        .map(|(alternative, _)| *alternative)
                        .or(bounded_fallback)
                    {
                        Some(selected) => goal.selected(selected),
                        None => Ok(goal.no_match()),
                    };
                }
                let matched_prefix = initial_consumed;
                let symbol = if !initial_consumed {
                    initial_consumed = true;
                    if !initial_read {
                        initial = runtime_work_read(input, remaining, "frontier_decision")?;
                        initial_read = true;
                    }
                    initial.clone()
                } else {
                    runtime_work_read(input, remaining, "frontier_decision")?
                };
                let mut preferred_continuation = None;
                for alternatives in continuations.into_values() {
                    sources.charge(remaining)?;
                    if alternatives.len() < 2 {
                        continue;
                    }
                    let mut preferred = None;
                    let mut ordinary = 0;
                    for (alternative, guarded) in &alternatives {
                        sources.charge(remaining)?;
                        if failed_guards.contains(alternative) {
                            continue;
                        }
                        preferred.get_or_insert(*alternative);
                        if !(*guarded && guarded_alternatives.contains(alternative)) {
                            ordinary += 1;
                        }
                    }
                    if (ordered_choice || ordinary <= 1)
                        && let Some(selected) = preferred
                    {
                        preferred_continuation = Some(
                            preferred_continuation
                                .map_or(selected, |earlier: usize| earlier.min(selected)),
                        );
                    }
                }
                let mut end_alternatives = BTreeSet::new();
                if !shared_at_entry
                    && choice_state.is_some_and(|state| state.ordered_choice_shared_end)
                {
                    for (symbol, row) in &frontier {
                        sources.charge(remaining)?;
                        if matches!(symbol, PredictionSymbol::End) {
                            end_alternatives.insert(row.alternative);
                        }
                    }
                }
                let next = if S::BORROWED_FRONTIER && replayed {
                    if S::CALLER_NEUTRAL {
                        sources.match_live_borrowed(
                            &symbol,
                            live.ok_or("Caller-neutral replay requires actual live returns")?,
                            &mut shared_seed,
                            remaining,
                        )?
                    } else {
                        sources.match_borrowed(&symbol, remaining)?
                    }
                } else {
                    runtime_source::match_frontier(frontier, &symbol, remaining, |row, _| Ok(row))?
                };
                if choice_state.is_some_and(|state| state.nullable_unordered_member)
                    && let Some(selected) = next.iter().map(|row| row.alternative).min()
                {
                    // A zero-width member takes its place in declaration order
                    // before the next member consumes the shared token.
                    if S::PREPARE_ONLY {
                        return Ok(PredictionOutcome::InitialPrepared(
                            runtime_source::InitialPreparation::Ineligible,
                        ));
                    }
                    return goal.selected(selected);
                }
                if !shared_at_entry
                    && let Some(preferred) = preferred_continuation
                    && (!ordered_choice || next.is_empty())
                    && next.iter().all(|row| {
                        row.alternative >= preferred || failed_guards.contains(&row.alternative)
                    })
                {
                    // Alternatives that reach the same continuation can
                    // commit before the parser executes the selected branch.
                    if S::PREPARE_ONLY {
                        return Ok(PredictionOutcome::InitialPrepared(
                            runtime_source::InitialPreparation::Ineligible,
                        ));
                    }
                    return goal.selected(preferred);
                }
                if next.is_empty() {
                    if matches!(goal, PredictionGoal::Completion { .. }) {
                        return Ok(PredictionOutcome::Completed(false));
                    }
                    return match accepting
                        .first_key_value()
                        .map(|(alternative, _)| *alternative)
                        .or(bounded_fallback)
                        .or_else(|| {
                            // A shared EOF continuation already fixes the
                            // branch for recovery at an invalid suffix.
                            (end_alternatives.len() > 1)
                                .then(|| end_alternatives.first().copied())
                                .flatten()
                        }) {
                        Some(selected) => goal.selected(selected),
                        None => {
                            let failed_scoped_call = lookahead
                                .is_some_and(|limit| limit.tokens.get() > 1)
                                && goal.decision().is_some_and(|decision| {
                                    failed_guards.iter().any(|&alternative| {
                                        let [
                                            Edge::Full {
                                                target,
                                                stop,
                                                scope: Some(_),
                                            },
                                        ] = self.states[decision.entries[alternative]]
                                            .edges
                                            .as_slice()
                                        else {
                                            return false;
                                        };
                                        matches!(
                                            self.states[*target].edges.as_slice(),
                                            [Edge::Call { follow, .. }] if follow == stop
                                        )
                                    })
                                });
                            if matched_prefix
                                && lookahead_mismatch.is_none()
                                && symbol.is_some()
                                && (guarded_local_exit
                                    || guarded_whole_call
                                    || bounded_recursive_guard
                                    || failed_scoped_call
                                    || first_entry
                                        .is_some_and(|entry| self.has_cyclic_choice(entry)))
                            {
                                // Both paths shared the prefix. Report the token that
                                // ruled them out while recovery stays at the decision entry.
                                lookahead_mismatch = input
                                    .replay_position()
                                    .and_then(|position| position.checked_sub(1));
                            }
                            Ok(goal.no_match())
                        }
                    };
                }
                if let Some(tokens) = &mut tokens_left {
                    *tokens -= 1;
                    if *tokens == 0 {
                        let mut candidates = BTreeSet::new();
                        for row in &next {
                            charge(remaining)?;
                            candidates.insert(row.alternative);
                        }
                        let shared_cutoff = candidates.len() > 1;
                        if shared_cutoff
                            && let Some((checkpoint, stop)) = lookahead_start
                                .zip(lookahead.and_then(LookaheadLimit::operand_stop))
                        {
                            let cutoff = (parsed_decision
                                && base_depth == 0
                                && goal.decision().is_some_and(|decision| {
                                    decision.exit.is_none()
                                        || self.trailing_backtracking_predicate(decision).is_some()
                                }))
                            .then(|| input.replay_position())
                            .flatten();
                            let depth = base_depth
                                .checked_add(1)
                                .filter(|depth| *depth <= self.call_depth())
                                .ok_or("Parser prediction call depth exceeded")?;
                            charge(remaining)?;
                            input.rewind(checkpoint)?;
                            let outcome = self.probe_backtracking_candidates(
                                goal, stop, candidates, input, remaining, depth,
                            )?;
                            if matches!(outcome, PredictionOutcome::Selected(None))
                                && let Some(cutoff) = cutoff
                            {
                                // The bounded prefix matched. The probes ran
                                // from the decision entry, but a failure here
                                // belongs to the token after that prefix.
                                input.rewind(cutoff)?;
                                lookahead_mismatch =
                                    read_fixed_cutoff_rejection(input, remaining, checkpoint)?
                                        .or(lookahead_mismatch);
                            }
                            return Ok(outcome);
                        }
                        if guarded_cutoff_resolves(&candidates, &guarded_alternatives) {
                            candidates.retain(|alternative| !failed_guards.contains(alternative));
                            if shared_cutoff
                                && candidates.is_empty()
                                && parsed_decision
                                && base_depth == 0
                                && goal.decision().is_some_and(|decision| {
                                    decision.exit.is_none()
                                        && decision.entries.iter().all(|&entry| {
                                            matches!(
                                                self.states[entry].edges.as_slice(),
                                                [Edge::Full { scope: Some(_), .. }]
                                            )
                                        })
                                })
                                && let Some(cutoff) = input.replay_position()
                            {
                                // The shared prefix matched, but all scoped
                                // guards rejected. The decision failed at the
                                // next token, after the consumed prefix.
                                lookahead_mismatch =
                                    read_fixed_cutoff_rejection(input, remaining, cutoff)?
                                        .or(lookahead_mismatch);
                            }
                        }
                        return match candidates.first() {
                            Some(&selected) => goal.selected(selected),
                            None => Ok(goal.no_match()),
                        };
                    }
                }
                if matches!(
                    goal,
                    PredictionGoal::Completion {
                        productivity: CompletionProductivity::MustConsumeSourceToken,
                        ..
                    }
                ) && symbol
                    .as_ref()
                    .is_some_and(|value| *value != PredictionSymbol::End)
                {
                    // Only this invocation's successful actual token frontier counts.
                    // Nested speculative decisions/probes rewind before this traversal.
                    matched_source_token = true;
                }
                // At an exact operand boundary a repetition exit is a zero-width
                // fallback. A viable enter prefix wins; no unrelated caller suffix
                // is read merely to supply FOLLOW for that exit.
                if goal.boundary().is_some()
                    && let Some(exit) = goal.decision().and_then(|decision| decision.exit)
                {
                    accepting.remove(&exit);
                }
                if !accepting.is_empty() {
                    // Both a predicated alternative and another accept: the
                    // predicate resolves the conflict in favour of its own.
                    if goal.recursive_first()
                        && full_predicate_conflict
                        && let Some((&selected, _)) =
                            accepting.iter().find(|(_, guarded)| **guarded)
                    {
                        return goal.selected(selected);
                    }
                    // Greedy bounded acceptance (docs/library-probe.md,
                    // "greedy bounded acceptance"): an alternative
                    // that reached the bounded caller stop while others
                    // still match the next token is only a fallback. The
                    // stop is where this prediction's scope ends (a nested
                    // decision in a syntactic-predicate probe ends at the
                    // predicate), not where the real parse must end, so the
                    // longer match is read on: a single surviving
                    // alternative is selected at the top of the loop, and
                    // if every continuation dies the latest fallback (its
                    // lowest alternative, ordered choice) is selected.
                    if goal.decision().is_some()
                        && !goal.live_boundary()
                        && goal.boundary().is_some()
                    {
                        bounded_fallback = accepting
                            .first_key_value()
                            .map(|(alternative, _)| *alternative);
                    } else {
                        return Err("Ambiguous accepting parser continuation".into());
                    }
                }
                // A checked cutoff can resolve the surviving alternatives
                // without the default recursive decision's early commitment.
                if goal.recursive_first() && tokens_left.is_none() && failed_guards.is_empty() {
                    let alternatives: BTreeSet<_> =
                        next.iter().map(|row| row.alternative).collect();
                    let last = *alternatives
                        .last()
                        .ok_or("Missing recursive prediction alternative")?;
                    // A full predicate's unguarded fallback remains viable
                    // until input distinguishes the branches or they converge.
                    // First-token predicates keep their recursive-entry commitment.
                    let full_conflict = next.iter().any(|row| row.full_guard)
                        && next
                            .iter()
                            .any(|row| row.alternative == last && !row.guarded);
                    full_predicate_conflict |= full_conflict;
                    if !goal.live_boundary()
                        && next
                            .iter()
                            .all(|row| row.alternative == last || row.guarded)
                        && !full_conflict
                    {
                        let selected = *alternatives
                            .first()
                            .ok_or("Missing recursive prediction alternative")?;
                        if S::PREPARE_ONLY {
                            return Ok(PredictionOutcome::InitialPrepared(
                                runtime_source::InitialPreparation::Ineligible,
                            ));
                        }
                        return goal.selected(selected);
                    }
                    // While a full-predicate conflict is open, read on; once its
                    // predicated side died, the next step commits to the rest.
                    let reading_on =
                        full_conflict || (full_predicate_conflict && alternatives.len() == 1);
                    if !reading_on
                        && (verification != CompletionVerification::InputCheckedCompletion
                            || goal.boundary().is_none())
                    {
                        return Err(
                            "Recursive prediction requires visible predicate resolution".into()
                        );
                    }
                    if remaining.is_none() && !self.allows_unbounded_predicate_replay() {
                        return Err("Input-checked nested commitment requires a finite shared prediction work budget".into());
                    }
                    // No commitment was proved. Continue THIS canonical frontier
                    // with its exact caller returns, stop, guards and original
                    // work; uniqueness/ambiguity must be decided on actual input.
                }
                pending = next.into_iter().collect();
            }
        })();
        for _ in scoped_returns {
            input.leave_predicate_hidden();
        }
        if !viability_trail.is_empty()
            && let Ok(PredictionOutcome::Selected(selected)) = &outcome
        {
            input.record_viability(viability_trail, selected.is_some());
        }
        if parsed_decision
            && base_depth == 0
            && matches!(outcome, Ok(PredictionOutcome::Selected(None)))
            && let Some(position) = lookahead_mismatch
        {
            input.record_fixed_lookahead_mismatch(position);
        }
        runtime_work_snapshot(input, "exit", remaining);
        outcome
    }
}
#[derive(Clone, Copy)]
enum PredictionGoal<'a> {
    Decision {
        decision: &'a Decision,
        recursive_first: bool,
        boundary: Option<DecisionBoundary<'a>>,
        scoped_predicate: Option<&'a ScopedPredicate>,
    },
    Completion {
        start: usize,
        stop: usize,
        scope: &'a CompletionScope<'a>,
        productivity: CompletionProductivity,
    },
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum CompletionProductivity {
    Any,
    MustConsumeSourceToken,
}

#[derive(Clone, Copy)]
struct DecisionBoundary<'a> {
    live: bool,
    stop: usize,
    returns: &'a [usize],
}
#[derive(Clone, Copy)]
struct RuleLocalCompletionDecision<'a> {
    path: &'a str,
    decision: &'a Decision,
    entry: usize,
    stop: usize,
}
#[derive(Clone, Copy)]
struct BoundCompletionDecision<'a> {
    path: &'a str,
    decision: &'a Decision,
    recursive_first: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompletionGuard<'a> {
    First(&'a str),
    Full,
}
struct CompletionScope<'a> {
    decisions: BTreeMap<usize, BoundCompletionDecision<'a>>,
    guards: BTreeMap<usize, CompletionGuard<'a>>,
    scoped_predicate: Option<std::borrow::Cow<'a, ScopedPredicate>>,
    direct_call_follow: Option<usize>,
}
#[derive(Debug)]
enum PredictionOutcome {
    Selected(Option<usize>),
    Completed(bool),
    InitialPrepared(runtime_source::InitialPreparation),
}
impl<'a> PredictionGoal<'a> {
    fn live_boundary(self) -> bool {
        self.boundary().is_some_and(|boundary| boundary.live)
    }
    fn boundary(self) -> Option<DecisionBoundary<'a>> {
        match self {
            Self::Decision { boundary, .. } => boundary,
            Self::Completion { .. } => None,
        }
    }
    fn root_stop(self) -> Option<usize> {
        match self {
            Self::Decision { boundary, .. } => boundary.map(|boundary| boundary.stop),
            Self::Completion { stop, .. } => Some(stop),
        }
    }
    fn initial_returns(self) -> Vec<usize> {
        match self.boundary() {
            Some(boundary) => boundary.returns.to_vec(),
            None => Vec::new(),
        }
    }
    fn decision(self) -> Option<&'a Decision> {
        match self {
            Self::Decision { decision, .. } => Some(decision),
            Self::Completion { .. } => None,
        }
    }
    fn recursive_first(self) -> bool {
        matches!(
            self,
            Self::Decision {
                recursive_first: true,
                ..
            }
        )
    }
    fn no_match(self) -> PredictionOutcome {
        match self {
            Self::Decision { .. } => PredictionOutcome::Selected(None),
            Self::Completion { .. } => PredictionOutcome::Completed(false),
        }
    }
    fn selected(self, selected: usize) -> Result<PredictionOutcome, String> {
        match self {
            Self::Decision { decision, .. } => Ok(PredictionOutcome::Selected(
                (Some(selected) != decision.exit).then_some(selected),
            )),
            Self::Completion { .. } => Err("Completion cannot select a decision branch".into()),
        }
    }
}

/// Passive geometry of an operation already performed by the canonical worker.
/// Counts are diagnostics, not semantic debit, allocator bytes or comparison CPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeWorkGeometry {
    pub kind: &'static str,
    pub shared_storage: bool,
    pub base_depth: usize,
    pub return_depth: usize,
    pub amount: usize,
}

/// One nested decision prediction: the decision, where its input starts and
/// the exact boundary it is resolved against. Inputs that replay a fixed token
/// sequence may retain the selection for this key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NestedDecisionKey {
    decision: usize,
    start: usize,
    live: bool,
    stop: usize,
    returns: Vec<usize>,
    authored_follow: bool,
    scoped_predicate: Option<usize>,
    nested_live: bool,
    local: Option<usize>,
    verification: CompletionVerification,
    root: Option<(usize, usize)>,
}

/// The rows of a live decision with one surviving alternative at an input
/// position, against the decision's end-of-input stop. Whether they reach that
/// stop does not depend on which decision carries them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ViabilityKey {
    position: usize,
    stop: usize,
    rows: Vec<(usize, Vec<usize>, bool, bool)>,
}

/// A nested decision that reached the recursion cap, resolved later from the
/// outermost live caller.
#[derive(Debug)]
pub struct DeferredNestedDecision {
    key: NestedDecisionKey,
    state: usize,
}

const DEPTH_EXCEEDED: &str =
    "Parser prediction invocation depth exceeded during live nested commitment";
const NESTED_DECISION_DEFERRED: &str = "Parser prediction nested decision deferred";

pub trait PredictionInput {
    /// Explicit passive runtime-debit diagnostics only. Existing adapters retain
    /// the literal false default; no work, input or predicate callback is added.
    /// A method keeps this trait dyn-compatible. Implementations opting in own
    /// bounded capture and must not mutate the work pool or reenter prediction.
    #[inline(always)]
    fn runtime_work_diagnostics(&self) -> bool {
        false
    }
    /// One chronological scalar sample from the SAME runtime worker. Static
    /// phase labels are diagnostics, not source/model/recognition authority.
    /// Callback CPU and export storage are outside semantic work accounting.
    #[inline(always)]
    fn runtime_work_snapshot(&mut self, _phase: &'static str, _remaining: Option<usize>) {}
    /// Same passive opt-in as phase samples. No input/work/model authority escapes.
    #[inline(always)]
    fn runtime_work_geometry(&mut self, _event: RuntimeWorkGeometry) {}

    /// Return the actual retained input position without reading or allocating.
    /// Forward-only adapters keep the established default and cannot probe `=>`.
    fn replay_position(&self) -> Option<usize> {
        None
    }
    /// The adapter's lookahead bookkeeping (for example the furthest position
    /// read), so a runtime prediction memo can probe its lookahead and restore
    /// it before an uncached prediction. Adapters without such bookkeeping
    /// keep `None`, which disables the memo for them.
    fn lookahead_mark(&self) -> Option<usize> {
        None
    }
    /// Restore the bookkeeping returned by `lookahead_mark`.
    fn restore_lookahead(&mut self, _mark: usize) {}
    /// Unexpected token in syntax lookahead for a rejected decision.
    /// The caller's cursor remains at the recovery site.
    fn record_fixed_lookahead_mismatch(&mut self, _position: usize) {}
    /// A selection already predicted for this nested decision over the same
    /// retained input. Inputs without a fixed token sequence keep `None`.
    fn nested_decision_outcome(&self, _key: &NestedDecisionKey) -> Option<Option<usize>> {
        None
    }
    fn record_nested_decision_outcome(
        &mut self,
        _key: NestedDecisionKey,
        _selected: Option<usize>,
    ) {
    }
    /// Starts a live prediction that resolves deferred nested decisions; inputs
    /// that cannot retain them return false and keep the depth error.
    /// Whether these rows were already carried to the end of the same input.
    fn viability(&self, _key: &ViabilityKey) -> Option<bool> {
        None
    }
    fn record_viability(&mut self, _keys: Vec<ViabilityKey>, _accepted: bool) {}
    fn begin_nested_deferral(&mut self) -> bool {
        false
    }
    fn end_nested_deferral(&mut self) {}
    fn defer_nested_decision(&mut self, _deferred: DeferredNestedDecision) -> bool {
        false
    }
    /// The interrupted chain of deferred nested decisions, deepest first.
    fn take_deferred_nested_decisions(&mut self) -> Vec<DeferredNestedDecision> {
        Vec::new()
    }
    /// Observe the next token under the caller policy and then enter the
    /// predicate's hidden-token scope. A failed entry leaves the policy intact.
    fn enter_predicate_hidden(
        &mut self,
        _hidden: &[String],
        _remaining: &mut Option<usize>,
    ) -> Result<(), String> {
        Err("Scoped syntactic predicate requires retained source tokens".into())
    }
    fn leave_predicate_hidden(&mut self) {}
    /// Finish the callee's hidden run before restoring the caller policy.
    fn return_predicate_hidden(&mut self, _remaining: &mut Option<usize>) -> Result<(), String> {
        Err("Scoped syntactic predicate requires retained source tokens".into())
    }
    fn read(&mut self, remaining: &mut Option<usize>) -> Result<Option<PredictionSymbol>, String>;
    fn checkpoint(&self) -> Result<usize, String>;
    fn rewind(&mut self, checkpoint: usize) -> Result<(), String>;
}
// The established host callback remains forward-only and has no replay storage,
// new read charge or counter. Legacy Decision mode never asks it to rewind.
struct ForwardInput<F>(F);
impl<F> PredictionInput for ForwardInput<F>
where
    F: FnMut(&mut Option<usize>) -> Result<Option<PredictionSymbol>, String>,
{
    fn read(&mut self, remaining: &mut Option<usize>) -> Result<Option<PredictionSymbol>, String> {
        (self.0)(remaining)
    }
    fn checkpoint(&self) -> Result<usize, String> {
        Err("Prediction input is not replayable".into())
    }
    fn rewind(&mut self, _checkpoint: usize) -> Result<(), String> {
        Err("Prediction input is not replayable".into())
    }
}

/// Borrowed immutable syntax tokens, not a second tokenizer or model parser.
/// Core allocates no token tape; the caller owns the already classified input.
/// Replayed reads use the same work stream and never refund failed lookahead.
struct ReplayTokens<'a> {
    symbols: &'a [PredictionSymbol],
    position: usize,
}
impl<'a> ReplayTokens<'a> {
    fn new(symbols: &'a [PredictionSymbol]) -> Self {
        Self {
            symbols,
            position: 0,
        }
    }
}
impl PredictionInput for ReplayTokens<'_> {
    fn replay_position(&self) -> Option<usize> {
        Some(self.position)
    }
    fn checkpoint(&self) -> Result<usize, String> {
        Ok(self.position)
    }
    fn rewind(&mut self, checkpoint: usize) -> Result<(), String> {
        if checkpoint > self.symbols.len() {
            return Err("Prediction input checkpoint escapes its retained tokens".into());
        }
        self.position = checkpoint;
        Ok(())
    }
    fn read(&mut self, remaining: &mut Option<usize>) -> Result<Option<PredictionSymbol>, String> {
        charge(remaining)?;
        let result = self.symbols.get(self.position).cloned();
        if self.position < self.symbols.len() {
            self.position += 1;
        }
        Ok(result)
    }
}

fn observe_parser_phase<T, E>(
    result: Result<T, E>,
    grammar: &Grammar,
    context: Option<super::AnalysisObservation<'_>>,
    phase: super::admission_observation::Phase,
    (owner, decision): (Option<&str>, Option<&str>),
    (work, states): (Option<usize>, Option<usize>),
) -> Result<T, E> {
    let fresh = result.is_err()
        && context.is_some_and(|context| context.observation.first_failure().is_none());
    let result = super::observe_phase(result, grammar, context, phase, owner, decision);
    if fresh && let Some(context) = context {
        context.observation.parser_measurements(phase, work, states);
    }
    result
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PredictionConfiguration<R> {
    state: usize,
    returns: R,
    alternative: usize,
    visible: bool,
    guarded: bool,
    /// Guarded by a full syntactic predicate (`=> Rule`), which an LL(*)
    /// parser evaluates only to resolve a conflict lookahead cannot.
    full_guard: bool,
}
type Configuration = PredictionConfiguration<Vec<usize>>;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct AnalysisConfiguration<C = analysis_calls::VecCalls> {
    state: usize,
    alternative: usize,
    calls: C,
}
// V73 reserves the same row-processing unit before retaining a new exact key.
// The FIFO therefore visits the same first occurrences as legacy pop/dedup.
// Early returns retain the cost of reserved, unprocessed rows; no refunds.
fn schedule_analysis<C: analysis_calls::Calls>(
    row: AnalysisConfiguration<C>,
    closure: &mut VecDeque<AnalysisConfiguration<C>>,
    scheduled: &mut BTreeSet<AnalysisConfiguration<C>>,
    remaining: &mut usize,
    (unique, site, measured): (bool, ScheduleSite, Option<&RecursiveAnalysisCounters>),
) -> Result<(), String> {
    schedule_analysis_with_queue(row, closure, scheduled, remaining, (unique, site, measured))
}

fn schedule_analysis_with_queue<
    'graph,
    C: analysis_calls::Calls,
    Q: adjacent::ClosureQueue<'graph, C>,
>(
    row: AnalysisConfiguration<C>,
    closure: &mut Q,
    scheduled: &mut BTreeSet<AnalysisConfiguration<C>>,
    remaining: &mut usize,
    (unique, site, measured): (bool, ScheduleSite, Option<&RecursiveAnalysisCounters>),
) -> Result<(), String> {
    schedule_analysis_with_queue_observed(
        row,
        closure,
        scheduled,
        remaining,
        (unique, site, measured),
        None,
    )
}

fn schedule_analysis_with_queue_observed<
    'graph,
    C: analysis_calls::Calls,
    Q: adjacent::ClosureQueue<'graph, C>,
>(
    row: AnalysisConfiguration<C>,
    closure: &mut Q,
    scheduled: &mut BTreeSet<AnalysisConfiguration<C>>,
    remaining: &mut usize,
    (unique, site, measured): (bool, ScheduleSite, Option<&RecursiveAnalysisCounters>),
    exact: Option<&AdjacentWorkObservation>,
) -> Result<(), String> {
    schedule_analysis_with_keys_observed(
        row,
        closure,
        scheduled,
        remaining,
        (unique, site, measured),
        exact,
    )
}

fn schedule_analysis_with_keys_observed<
    'graph,
    C: analysis_calls::Calls,
    Q: adjacent::ClosureQueue<'graph, C>,
    K: frontier::ClosureKeys<C>,
>(
    row: AnalysisConfiguration<C>,
    closure: &mut Q,
    scheduled: &mut K,
    remaining: &mut usize,
    (unique, site, measured): (bool, ScheduleSite, Option<&RecursiveAnalysisCounters>),
    exact: Option<&AdjacentWorkObservation>,
) -> Result<(), String> {
    if let Some(work) = exact {
        work.key_context(
            row.state,
            row.alternative,
            row.calls.len(),
            closure.observed_shape(),
        );
    }
    if unique {
        if scheduled.contains_observed(&row, remaining)? {
            if let Some(work) = exact {
                work.key(site, ScheduleEvent::Duplicate);
            }
            if let Some(work) = measured {
                work.scheduling(site, ScheduleEvent::Duplicate);
            }
            return Ok(());
        }
        if let Some(work) = exact {
            work.key(site, ScheduleEvent::Absent);
        }
        if let Some(work) = measured {
            work.scheduling(site, ScheduleEvent::Absent);
        }
        let category = match site {
            ScheduleSite::Seed => AdjacentCharge::KeySeed,
            ScheduleSite::Return => AdjacentCharge::KeyReturn,
            ScheduleSite::Follow => AdjacentCharge::KeyFollow,
            ScheduleSite::Successor => AdjacentCharge::KeySuccessor,
        };
        observed_recursive_charge(
            remaining,
            Work::ClosureReservation,
            measured,
            exact,
            category,
        )?;
        closure.reserve_placement_observed(&row, remaining, exact)?;
        return closure.publish_reserved(row, scheduled, site, measured, exact);
    }
    closure.push_reserved(row)?;
    Ok(())
}

#[cfg(test)]
mod closure_tests;

#[cfg(test)]
#[path = "parser_prediction/shared_analysis_call_tests.rs"]
mod shared_analysis_call_tests;

fn recursive_charge(
    remaining: &mut usize,
    category: Work,
    measured: Option<&RecursiveAnalysisCounters>,
) -> Result<(), String> {
    let result = analysis_charge(remaining);
    if let Some(work) = measured {
        work.charge(category, result.is_ok());
    }
    result
}
fn observed_recursive_charge(
    remaining: &mut usize,
    category: Work,
    measured: Option<&RecursiveAnalysisCounters>,
    exact: Option<&AdjacentWorkObservation>,
    actual: AdjacentCharge,
) -> Result<(), String> {
    let result = recursive_charge(remaining, category, measured);
    if let Some(work) = exact {
        work.charge(actual, result.is_ok());
    }
    result
}
fn observed_analysis_charge(
    remaining: &mut usize,
    exact: Option<&AdjacentWorkObservation>,
    category: AdjacentCharge,
) -> Result<(), String> {
    let result = analysis_charge(remaining);
    if let Some(work) = exact {
        work.charge(category, result.is_ok());
    }
    result
}
fn observed_edge(edge: &Edge) -> ObservedEdge {
    match edge {
        Edge::Epsilon(_) => ObservedEdge::Epsilon,
        Edge::Action(_) => ObservedEdge::Action,
        Edge::First { .. } => ObservedEdge::First,
        Edge::Full { .. } => ObservedEdge::Full,
        Edge::Token(..) => ObservedEdge::Token,
        Edge::Call { .. } => ObservedEdge::Call,
    }
}
fn measured_condition(
    value: bool,
    repeated: bool,
    measured: Option<&RecursiveAnalysisCounters>,
) -> bool {
    if value && let Some(work) = measured {
        work.frontier_skip(repeated);
    }
    value
}
fn analysis_charge(remaining: &mut usize) -> Result<(), String> {
    if *remaining == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *remaining -= 1;
    Ok(())
}
fn charge(remaining: &mut Option<usize>) -> Result<(), String> {
    if let Some(value) = remaining {
        if *value == 0 {
            return Err("Execution step budget exceeded during parser prediction".into());
        }
        *value -= 1;
    }
    Ok(())
}

fn prediction_symbol_from_first(symbol: &str) -> Result<PredictionSymbol, String> {
    if let Some(keyword) = symbol.strip_prefix("literal:") {
        Ok(PredictionSymbol::Keyword(keyword.into()))
    } else if let Some(terminal) = symbol.strip_prefix("terminal:") {
        Ok(PredictionSymbol::Terminal(terminal.into()))
    } else if let Some(units) = symbol.strip_prefix("keyword-units:") {
        let (raw, rest) = units.as_bytes().as_chunks::<4>();
        if raw.is_empty() || !rest.is_empty() {
            return Err("Invalid UTF-16 keyword prediction symbol".into());
        }
        let units = raw
            .iter()
            .map(|chunk| {
                std::str::from_utf8(chunk)
                    .ok()
                    .and_then(|text| u16::from_str_radix(text, 16).ok())
                    .ok_or("Invalid UTF-16 keyword prediction symbol")
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PredictionSymbol::UnitKeyword(units))
    } else {
        Err("Unsupported first-token prediction symbol".into())
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn collect_guards_with_facts<'g>(
    expr: &'g Expr,
    grammar: &'g Grammar,
    path: &str,
    unresolved: &mut BTreeSet<String>,
    guards: &mut BTreeMap<String, BTreeSet<PredictionSymbol>>,
    budget: &mut usize,
    (depth, recursive): (usize, bool),
    prepared: Option<(
        &mut guard_facts::GuardFacts<'g>,
        &mut RuntimeGuardedAdmission,
    )>,
) -> Result<(), String> {
    collect_guards_with_facts_and_budget(
        expr,
        grammar,
        path,
        unresolved,
        guards,
        budget,
        (
            depth,
            recursive,
            super::GrammarAnalysisWorkBudget::LEGACY_10K,
        ),
        prepared,
    )
}

fn collect_guards(
    expr: &Expr,
    grammar: &Grammar,
    path: &str,
    unresolved: &mut BTreeSet<String>,
    guards: &mut BTreeMap<String, BTreeSet<PredictionSymbol>>,
    budget: &mut usize,
    state: (usize, bool, super::GrammarAnalysisWorkBudget),
) -> Result<(), String> {
    collect_guards_with_facts_and_budget(
        expr, grammar, path, unresolved, guards, budget, state, None,
    )
}

#[allow(clippy::too_many_arguments)] // Only one compiler-local borrowed output sibling.
fn collect_guards_with_facts_and_budget<'g>(
    expr: &'g Expr,
    grammar: &'g Grammar,
    path: &str,
    unresolved: &mut BTreeSet<String>,
    guards: &mut BTreeMap<String, BTreeSet<PredictionSymbol>>,
    budget: &mut usize,
    (depth, recursive, work_budget): (usize, bool, super::GrammarAnalysisWorkBudget),
    mut prepared: Option<(
        &mut guard_facts::GuardFacts<'g>,
        &mut RuntimeGuardedAdmission,
    )>,
) -> Result<(), String> {
    if depth > 64 || *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    if unresolved.remove(path) {
        if !recursive {
            ensure_predicate_calls_acyclic(expr, grammar, &mut BTreeSet::new(), budget)?;
        }
        // FIRST is independent of the occurrence cardinality; nullability
        // never substitutes for a matching first token.
        let (mut first, nullable) = if grammar.profile == super::Profile::NativeV82 {
            super::first_sets::analyze_predicate(expr, grammar, &mut work_budget.units())?
        } else {
            super::first_with_work_budget(expr, grammar, 0, work_budget)?
        };
        if let Some((prepared, admission)) = prepared.as_mut() {
            let nullable = if grammar.profile == super::Profile::NativeV82 {
                super::first_with_work_budget(expr, grammar, 0, work_budget)?.1
            } else {
                nullable
            };
            prepared.record(expr, nullable, admission, budget)?;
        }
        if first.is_empty() {
            if grammar.profile != super::Profile::NativeV82 {
                return Err("Empty first-token predicate is unsupported".into());
            }
            let ((body_first, _), facts) =
                super::first_sets::analyze_occurrence(expr, grammar, 0, work_budget.units())?;
            if facts.body_nullable != Some(true) {
                if body_first.is_empty() {
                    return Err("Empty first-token predicate is unsupported".into());
                }
                // Specialization can leave a zero-width guard before required
                // syntax. The body's starters still drive the entry decision.
                first = body_first;
            }
        }
        let mut symbols = BTreeSet::new();
        for symbol in first {
            symbols.insert(prediction_symbol_from_first(&symbol)?);
        }
        guards.insert(path.into(), symbols);
    }
    match &expr.kind {
        Kind::Sequence(items) | Kind::Alternative(items) => {
            let prefix = if matches!(expr.kind, Kind::Sequence(_)) {
                's'
            } else {
                'a'
            };
            for (index, item) in items.iter().enumerate() {
                collect_guards_with_facts_and_budget(
                    item,
                    grammar,
                    &format!("{path}/{prefix}{index}"),
                    unresolved,
                    guards,
                    budget,
                    (depth + 1, recursive, work_budget),
                    prepared
                        .as_mut()
                        .map(|(facts, admission)| (&mut **facts, &mut **admission)),
                )?;
            }
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => collect_guards_with_facts_and_budget(
            value,
            grammar,
            &format!("{path}/value"),
            unresolved,
            guards,
            budget,
            (depth + 1, recursive, work_budget),
            prepared
                .as_mut()
                .map(|(facts, admission)| (&mut **facts, &mut **admission)),
        )?,
        _ => {}
    }
    Ok(())
}
fn ensure_predicate_calls_acyclic(
    expr: &Expr,
    grammar: &Grammar,
    active: &mut BTreeSet<String>,
    budget: &mut usize,
) -> Result<(), String> {
    if active.len() >= 64 {
        return Err("Grammar prediction budget exceeded".into());
    }
    let mut calls = BTreeSet::new();
    super::follow::calls(expr, &mut calls, budget)?;
    for call in calls {
        if let Some(rule) = grammar.rules.get(&call) {
            if !active.insert(call.clone()) {
                return Err("Recursive first-token predicate decision requires additional prediction support".into());
            }
            ensure_predicate_calls_acyclic(&rule.body, grammar, active, budget)?;
            active.remove(&call);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Profile;
    use crate::grammar::Rule;
    mod selected_static_tests {
        use super::*;
        use crate::grammar::admission_observation::PredictionObservation;
        use crate::grammar::admission_observation::RecursiveCounterSnapshot;
        use crate::grammar::admission_observation::RunStage;
        use crate::grammar::admission_observation::SelectedStaticSnapshot;
        use intersect_model::definitions::bundle::DefinitionSource;
        use intersect_model::definitions::bundle::SourceKind;
        use intersect_model::definitions::bundle::SourceSpan;

        // Manufactured canonical AST fixture, not original grammar admission.
        // Both entry alternatives need the nullable wrapper and real child.
        fn fixture() -> (Grammar, DefinitionSource) {
            let mut wrapper = call("Leaf");
            wrapper.cardinality = '?';
            let mut grammar = grammar(
                choice(vec![
                    sequence(vec![call("Wrapper"), keyword("left")]),
                    sequence(vec![
                        expr(Kind::SyntacticPredicate(Box::new(call("Wrapper")))),
                        keyword("right"),
                    ]),
                ]),
                vec![
                    ("Wrapper", wrapper),
                    ("Leaf", choice(vec![keyword("public"), keyword("private")])),
                ],
            );
            grammar.profile = Profile::NativeV80;
            let source = DefinitionSource::new(
                "memory:selected-static.xtext",
                SourceKind::Xtext,
                "Entry: Wrapper 'left' | =>Wrapper 'right'; Leaf: 'public' | 'private'; Wrapper: Leaf?;",
            );
            for name in grammar.rules.keys() {
                grammar.declaration_sources.insert(
                    name.clone(),
                    SourceSpan {
                        source: source.id.clone(),
                        start: 0,
                        end: source.text.len(),
                    },
                );
            }
            (grammar, source)
        }
        fn compile(
            grammar: &Grammar,
            source: &DefinitionSource,
            phases: &PredictionObservation,
            work: &RecursiveAnalysisCounters,
        ) -> Result<ParserPrediction, String> {
            ParserPrediction::compile_with_recursive_frontier_order_pool(
                grammar,
                &BTreeSet::new(),
                true,
                Some(super::super::super::AnalysisObservation {
                    observation: phases,
                    recursive_work: Some(work),
                    adjacent_work: None,
                    entry: &source.id,
                    stage: RunStage::Executable,
                }),
                None,
                RecursiveFrontierOrder::Historical,
                None,
            )
        }
        fn selected() -> RecursiveAnalysisCounters {
            RecursiveAnalysisCounters::with_selected_static("rule/Entry/choice", "Wrapper", "Leaf")
                .unwrap()
        }
        #[test]
        fn selected_static_observation_preserves_whole_program_and_old_reports() {
            let (grammar, source) = fixture();
            let plain = RecursiveAnalysisCounters::new();
            let measured = selected();
            let off = PredictionObservation::new();
            let on = PredictionObservation::new();
            let a = compile(&grammar, &source, &off, &plain);
            let b = compile(&grammar, &source, &on, &measured);
            println!(
                "SELECTED_STATIC_WHOLE_PARITY {:?}",
                measured.selected_static_snapshot()
            );
            assert_eq!(
                serde_json::to_value(&a).unwrap(),
                serde_json::to_value(&b).unwrap()
            );
            assert!(a.is_ok(), "real canonical fixture must compile: {a:?}");
            assert_eq!(plain.snapshot(), measured.snapshot());
            assert_eq!(off.coverage(), on.coverage());
            assert_eq!(off.first_failure(), on.first_failure());
            assert_eq!(off.first_reuse_work(), on.first_reuse_work());
            let snapshot = measured.selected_static_snapshot().unwrap();
            assert!(snapshot.finished && !snapshot.returned_error);
            assert_eq!(
                snapshot.source.unwrap().sha256.as_str().unwrap(),
                source.id.sha256
            );
            assert_eq!(
                snapshot.entry_remaining.unwrap() - snapshot.exit_remaining.unwrap(),
                snapshot.decision_work.unwrap()
            );
            assert!(snapshot.wrapper_call_attempts >= 2);
            assert!(snapshot.wrapper_uncached_entries >= 2);
            assert!(snapshot.wrapper_rows > 0 && snapshot.child_build_lookups > 0);
            assert!(snapshot.child_ready_lookups > 0 && snapshot.child_replays > 0);
            assert_eq!(
                snapshot.residual_wrapper_upper_bound,
                snapshot
                    .wrapper_row_work
                    .checked_sub(snapshot.required_call_work)
                    .and_then(|n| n.checked_sub(snapshot.required_return_work))
                    .and_then(|n| n.checked_sub(snapshot.child_template_work))
            );
            assert!(!snapshot.overflowed && !snapshot.inconsistent && !snapshot.unsupported_route);
            measured.reset();
            assert_eq!(
                measured.snapshot(),
                RecursiveAnalysisCounters::new().snapshot()
            );
            assert!(!measured.selected_static_snapshot().unwrap().finished);
        }

        struct Run {
            result: Result<bool, String>,
            remaining: usize,
            witnesses: BTreeMap<(usize, usize), bool>,
            old: RecursiveCounterSnapshot,
            selected: Option<SelectedStaticSnapshot>,
        }
        fn run(
            program: &ParserPrediction,
            decision: &Decision,
            grammar: &Grammar,
            source: &DefinitionSource,
            ids: SelectedStaticSnapshot,
            grant: usize,
            observe: bool,
        ) -> Run {
            let work = if observe {
                selected()
            } else {
                RecursiveAnalysisCounters::new()
            };
            let mut remaining = grant;
            let mut candidates = CallFreeCandidates::default();
            // The actual fixture leaf is call-free; retain via the same paid worker.
            let (start, stop) = program.rules["Leaf"];
            let prepared = candidates.record_rule(start, stop, false, &mut remaining);
            let mut witnesses = BTreeMap::new();
            let result = prepared.and_then(|()| {
                work.selected_static_prepare(true);
                work.selected_static_rule("Wrapper", ids.wrapper_states.unwrap());
                work.selected_static_rule("Leaf", ids.child_states.unwrap());
                work.begin_program(RunStage::Executable, remaining);
                work.begin_decision(grammar, &source.id, "rule/Entry/choice");
                work.selected_static_begin("rule/Entry/choice", remaining);
                let mut templates = candidates.freeze(&program.states);
                let result = program.multiple_recursive_alternatives_with_frontiers_pool::<
                    adjacent::GeometricAdjacentQueue<'_>, frontier::AdoptFrontiers, true>(
                    decision, &mut remaining, true, &mut witnesses, true,
                    (true, Some(&work), Some(&mut templates), None), None);
                work.selected_static_end(remaining, result.is_err());
                work.end_decision(&result);
                work.end_program(remaining, result.is_ok());
                result
            });
            Run {
                result,
                remaining,
                witnesses,
                old: work.snapshot(),
                selected: work.selected_static_snapshot(),
            }
        }
        fn parity(a: &Run, b: &Run) {
            assert_eq!(a.result, b.result);
            assert_eq!(a.remaining, b.remaining);
            assert_eq!(a.witnesses, b.witnesses);
            assert_eq!(a.old, b.old);
        }
        #[test]
        fn selected_static_observation_preserves_short_partial_and_malformed_outcomes() {
            let (grammar, source) = fixture();
            let counter = selected();
            let program =
                compile(&grammar, &source, &PredictionObservation::new(), &counter).unwrap();
            let ids = counter.selected_static_snapshot().unwrap();
            let decision = &program.decisions["rule/Entry/choice"];
            let ample = run(&program, decision, &grammar, &source, ids, 10_000, false);
            assert!(ample.result.is_ok());
            let exact = 10_000 - ample.remaining;
            assert!(exact > 2);
            for grant in [0, 2, exact - 1, exact] {
                let off = run(&program, decision, &grammar, &source, ids, grant, false);
                let on = run(&program, decision, &grammar, &source, ids, grant, true);
                println!(
                    "SELECTED_STATIC_PARTIAL grant={grant} result={:?} snapshot={:?}",
                    on.result, on.selected
                );
                parity(&off, &on);
                assert_eq!(on.result.is_ok(), grant == exact);
                let s = on.selected.unwrap();
                if grant == 0 {
                    assert!(!s.finished);
                } else {
                    assert!(s.finished);
                    assert_eq!(s.returned_error, on.result.is_err());
                    assert_eq!(
                        s.decision_work,
                        s.entry_remaining.unwrap().checked_sub(on.remaining)
                    );
                    assert!(!s.overflowed && !s.inconsistent);
                }
            }
            let mut malformed = decision.clone();
            malformed.entries[0] = program.states.len();
            let off = run(&program, &malformed, &grammar, &source, ids, 10_000, false);
            let on = run(&program, &malformed, &grammar, &source, ids, 10_000, true);
            parity(&off, &on);
            assert!(on.result.is_err());
            assert!(on.selected.unwrap().returned_error);
            assert!(
                RecursiveAnalysisCounters::with_selected_static(
                    &"x".repeat(257),
                    "Wrapper",
                    "Leaf"
                )
                .is_err()
            );
            let unknown = RecursiveAnalysisCounters::with_selected_static(
                "rule/Entry/choice",
                "missing",
                "missing",
            )
            .unwrap();
            let result =
                compile(&grammar, &source, &PredictionObservation::new(), &unknown).unwrap();
            assert_eq!(
                serde_json::to_value(result).unwrap(),
                serde_json::to_value(program).unwrap()
            );
            assert_eq!(
                unknown
                    .selected_static_snapshot()
                    .unwrap()
                    .residual_wrapper_upper_bound,
                None
            );
        }
    }
    fn expr(kind: Kind) -> Expr {
        Expr {
            kind,
            first_set_predicated: false,
            original_range: None,
            prediction_path: None,
            cardinality: '1',
        }
    }
    #[test]
    fn observed_parser_leaf_success_keeps_entire_program() {
        let grammar = grammar(sequence(vec![keyword("a"), keyword("b")]), vec![]);
        let source = intersect_model::definitions::bundle::DefinitionSource::new(
            "memory:leaf-control.xtext",
            intersect_model::definitions::bundle::SourceKind::Xtext,
            "Entry: 'a' 'b';",
        );
        let observation = super::super::admission_observation::PredictionObservation::new();
        let context = super::super::AnalysisObservation {
            observation: &observation,
            recursive_work: None,
            adjacent_work: None,
            entry: &source.id,
            stage: super::super::admission_observation::RunStage::Executable,
        };
        let ordinary = ParserPrediction::compile(&grammar).unwrap();
        let observed =
            ParserPrediction::compile_observed(&grammar, &BTreeSet::new(), false, context).unwrap();
        assert_eq!(
            serde_json::to_value(ordinary).unwrap(),
            serde_json::to_value(observed).unwrap()
        );
        assert!(observation.first_failure().is_none());
    }
    #[test]
    fn observed_parser_leaf_separates_rule_state_and_body_state_ceilings() {
        use super::super::admission_observation::{Phase, PredictionObservation, RunStage};
        use intersect_model::definitions::bundle::DefinitionSource;
        use intersect_model::definitions::bundle::SourceKind;
        use intersect_model::definitions::bundle::SourceSpan;
        let rows: Vec<_> = (0..5001).map(|index| format!("R{index:05}")).collect();
        let mut allocation = grammar(keyword("x"), vec![]);
        let template = allocation.rules.remove("Entry").unwrap();
        let mut raw = String::new();
        let mut spans = Vec::new();
        for name in &rows {
            let start = raw.len();
            raw.push_str(&format!("{name}: 'x';\n"));
            spans.push((name, start, raw.len()));
            allocation.rules.insert(name.clone(), template.clone());
        }
        allocation.entry = rows[0].clone();
        let source = DefinitionSource::new("memory:leaf-rule-states.xtext", SourceKind::Xtext, raw);
        for (name, start, end) in spans {
            allocation.declaration_sources.insert(
                name.clone(),
                SourceSpan {
                    source: source.id.clone(),
                    start,
                    end,
                },
            );
        }
        let body_source = DefinitionSource::new(
            "memory:leaf-body-states.xtext",
            SourceKind::Xtext,
            format!("Entry: {};", vec!["'x'"; 10002].join(" ")),
        );
        let mut body = grammar(sequence((0..10002).map(|_| keyword("x")).collect()), vec![]);
        body.declaration_sources.insert(
            "Entry".into(),
            SourceSpan {
                source: body_source.id.clone(),
                start: 0,
                end: body_source.text.len(),
            },
        );
        for (grammar, source, phase, owner) in [
            (&allocation, &source, Phase::ParserRuleStates, "R05000"),
            (&body, &body_source, Phase::ParserRuleGraph, "Entry"),
        ] {
            let observation = PredictionObservation::new();
            let ordinary = ParserPrediction::compile(grammar).err().unwrap();
            let observed = ParserPrediction::compile_observed(
                grammar,
                &BTreeSet::new(),
                false,
                super::super::AnalysisObservation {
                    observation: &observation,
                    recursive_work: None,
                    adjacent_work: None,
                    entry: &source.id,
                    stage: RunStage::Executable,
                },
            )
            .err()
            .unwrap();
            assert_eq!(ordinary, "Grammar prediction budget exceeded");
            assert_eq!(observed, ordinary);
            let failure = observation.first_failure().unwrap();
            assert_eq!(failure.phase, phase);
            assert_eq!(failure.owner_rule.unwrap().as_str().unwrap(), owner);
            assert_eq!(failure.state_count, Some(10000));
            assert_eq!(failure.charged_work, None);
            assert_eq!(
                failure.source.unwrap().sha256.as_str().unwrap(),
                source.id.sha256
            );
            assert_eq!(
                failure.declaration_span,
                Some((
                    grammar.declaration_sources[owner].start,
                    grammar.declaration_sources[owner].end
                ))
            );
            assert_eq!(failure.decision, None);
            assert_eq!(failure.syntax_depth, None);
            assert_eq!(failure.call_depth, None);
        }
    }
    fn keyword(value: &str) -> Expr {
        expr(Kind::Literal(value.into()))
    }
    fn sequence(items: Vec<Expr>) -> Expr {
        expr(Kind::Sequence(items))
    }
    fn choice(items: Vec<Expr>) -> Expr {
        expr(Kind::Alternative(items))
    }
    fn call(name: &str) -> Expr {
        expr(Kind::Call(name.into()))
    }

    #[test]
    fn nested_operand_inherits_and_restores_hidden_policy() {
        let grammar = grammar(
            sequence(vec![call("Visible"), call("ID")]),
            vec![
                (
                    "Visible",
                    expr(Kind::SyntacticPredicate(Box::new(call("ID")))),
                ),
                ("Bridge", call("Visible")),
            ],
        );
        let prediction = ParserPrediction::compile(&grammar).unwrap();
        let scope = ScopedPredicate {
            hidden: vec!["ID".to_owned()],
            scoped_calls: BTreeMap::from([(prediction.rules["Visible"].0, Vec::new())]),
            ..ScopedPredicate::default()
        };
        let (start, end) = prediction.rules["Bridge"];
        assert_eq!(
            prediction.full_operand_has_witness(start, end, Some(&scope), &mut Some(100)),
            Ok(true),
        );
        let (start, end) = prediction.rules["Entry"];
        assert_eq!(
            prediction.full_operand_has_witness(start, end, Some(&scope), &mut Some(100)),
            Ok(false),
        );
    }

    #[test]
    fn scoped_operand_empty_path_requires_nullable_plan() {
        let mut optional = call("ID");
        optional.cardinality = '?';
        let prediction = ParserPrediction::compile(&grammar(optional, Vec::new())).unwrap();
        let (start, end) = prediction.rules["Entry"];
        let mut scope = ScopedPredicate::default();
        assert_eq!(
            prediction.full_operand_has_witness(start, end, Some(&scope), &mut Some(100)),
            Ok(false),
        );
        scope.nullable = true;
        assert_eq!(
            prediction.full_operand_has_witness(start, end, Some(&scope), &mut Some(100)),
            Ok(true),
        );
    }

    fn grammar(body: Expr, rules: Vec<(&str, Expr)>) -> Grammar {
        let mut rules: BTreeMap<_, _> = rules
            .into_iter()
            .map(|(name, body)| {
                (
                    name.into(),
                    Rule {
                        hidden: None,
                        enum_literals: BTreeMap::new(),
                        enum_unit_literals: Vec::new(),
                        specialized_entry: false,
                        specialized_converter: None,
                        nominal_return: None,
                        inferred_return: false,
                        exported: false,
                        override_declared: false,
                        datatype: None,
                        fragment: false,
                        wildcard: false,
                        class: String::new(),
                        body,
                    },
                )
            })
            .collect();
        rules.insert(
            "Entry".into(),
            Rule {
                hidden: None,
                enum_literals: BTreeMap::new(),
                enum_unit_literals: Vec::new(),
                specialized_entry: false,
                specialized_converter: None,
                nominal_return: None,
                inferred_return: false,
                exported: false,
                override_declared: false,
                datatype: None,
                fragment: false,
                wildcard: false,
                class: String::new(),
                body,
            },
        );
        Grammar {
            call_depth: None,
            analysis_work_budget: Default::default(),
            parameterized_rules: Default::default(),
            final_rules: Default::default(),
            computed_settings: Vec::new(),
            assignment_conversions: Default::default(),
            profile: Profile::NativeV5,
            name: "PredictionTest".into(),
            entry: "Entry".into(),
            rules,
            terminals: BTreeMap::new(),
            hidden: None,
            lexical_prediction: None,
            parser_prediction: None,
            declaration_sources: BTreeMap::new(),
            terminal_order: Vec::new(),
            keyword_aliases: Default::default(),
            case_insensitive_keywords: false,
            parser_backtracking: false,
            parser_lookahead: None,
            shadowed_declarations: BTreeMap::new(),
        }
    }
    fn symbols(text: &str) -> Vec<PredictionSymbol> {
        text.split_whitespace()
            .map(|word| PredictionSymbol::Keyword(word.into()))
            .chain([PredictionSymbol::End])
            .collect()
    }
    fn selected(
        program: &ParserPrediction,
        decision: &str,
        text: &str,
        remaining: &mut Option<usize>,
    ) -> Result<Option<usize>, String> {
        let mut input = symbols(text).into_iter();
        program.predict(decision, || Ok(input.next()), remaining)
    }
    #[test]
    fn shared_suffix_proof_compares_nested_predicate_boundaries() {
        let predicate = |operand| expr(Kind::SyntacticPredicate(Box::new(operand)));
        let suffix = || predicate(sequence(vec![keyword("seal"), keyword("tight")]));
        let leading = || sequence(vec![predicate(keyword("left")), suffix()]);
        for (fallback, equivalent) in [
            (suffix(), true),
            (
                sequence(vec![predicate(keyword("seal")), keyword("tight")]),
                false,
            ),
        ] {
            let program =
                ParserPrediction::compile(&grammar(choice(vec![leading(), fallback]), vec![]))
                    .unwrap();
            let entries = &program.decisions["rule/Entry/choice"].entries;
            assert_eq!(
                program
                    .full_predicate_before_shared_suffix(entries[0], entries[1], &mut 100)
                    .unwrap(),
                equivalent,
            );
        }
    }

    #[test]
    fn optional_token_sequence_requires_exact_completion_exit() {
        let mut tail = sequence(vec![keyword("tight"), keyword("locked")]);
        tail.cardinality = '?';
        let operand = sequence(vec![keyword("seal"), tail]);
        let predicate = expr(Kind::SyntacticPredicate(Box::new(operand)));
        let program = ParserPrediction::compile(&grammar(
            choice(vec![
                sequence(vec![predicate, keyword("end")]),
                sequence(vec![keyword("again"), call("Entry")]),
            ]),
            vec![],
        ))
        .unwrap();
        let (entry, rule_stop) = program.rules["Entry"];
        let guard = program.decisions["rule/Entry/choice"].entries[0];
        let [Edge::Full { stop, .. }] = program.states[guard].edges.as_slice() else {
            panic!("Missing full predicate at the first arm");
        };
        assert!(
            program
                .full_guard_has_required_token_path(guard, (guard, *stop), None, false, &mut 100)
                .unwrap()
        );
        assert!(
            !program
                .full_guard_has_required_token_path(
                    guard,
                    (guard, rule_stop),
                    None,
                    false,
                    &mut 100
                )
                .unwrap()
        );
        assert!(
            !program
                .full_guard_has_required_token_path(guard, (entry, *stop), None, false, &mut 100)
                .unwrap()
        );
    }

    #[test]
    fn decisions_consume_only_the_distinguishing_prefix_and_replay_exactly() {
        let g = grammar(
            choice(vec![
                sequence(vec![keyword("a"), keyword("b")]),
                sequence(vec![keyword("a"), keyword("c")]),
            ]),
            vec![],
        );
        let program = ParserPrediction::compile(&g).unwrap();
        let mut input = symbols("a c").into_iter();
        let mut reads = 0;
        let result = program
            .predict(
                "rule/Entry/choice",
                || {
                    reads += 1;
                    if reads > 2 {
                        return Err("Unrelated suffix was inspected".into());
                    }
                    Ok(input.next())
                },
                &mut Some(1000),
            )
            .unwrap();
        assert_eq!(result, Some(1));
        assert_eq!(reads, 2);
        assert_eq!(
            selected(&program, "rule/Entry/choice", "a b extra", &mut None).unwrap(),
            Some(0)
        );
        assert_eq!(
            selected(&program, "rule/Entry/choice", "a", &mut None).unwrap(),
            None
        );
        let replay: ParserPrediction =
            serde_json::from_value(serde_json::to_value(&program).unwrap()).unwrap();
        assert_eq!(
            selected(&replay, "rule/Entry/choice", "a c", &mut None).unwrap(),
            Some(1)
        );
    }
    #[test]
    fn optional_and_repeat_decisions_use_caller_continuations() {
        for cardinality in ['?', '*', '+'] {
            let mut repeated = sequence(vec![keyword("a"), keyword("b")]);
            repeated.cardinality = cardinality;
            let g = grammar(
                sequence(vec![call("Body"), keyword("a"), keyword("c")]),
                vec![("Body", repeated)],
            );
            let program = ParserPrediction::compile(&g).unwrap();
            program
                .verify_disjoint_decision("rule/Body/repeat")
                .unwrap();
            assert_eq!(
                selected(&program, "rule/Body/repeat", "a c", &mut None).unwrap(),
                None
            );
            assert_eq!(
                selected(&program, "rule/Body/repeat", "a b a c", &mut None).unwrap(),
                Some(0)
            );
            assert_eq!(
                selected(&program, "rule/Body/repeat", "a", &mut None).unwrap(),
                None
            );
        }
    }
    #[test]
    fn recursive_calls_return_to_their_exact_suffix_and_work_is_not_refunded() {
        let mut inner = sequence(vec![keyword("a"), call("Inner"), keyword("b")]);
        inner.cardinality = '?';
        let g = grammar(
            choice(vec![
                sequence(vec![keyword("a"), call("Inner"), keyword("b")]),
                sequence(vec![keyword("a"), call("Inner"), keyword("c")]),
            ]),
            vec![("Inner", inner)],
        );
        let program = ParserPrediction::compile(&g).unwrap();
        for (text, expected) in [
            ("a b", 0),
            ("a c", 1),
            ("a a b b", 0),
            ("a a b c", 1),
            ("a a a b b c", 1),
        ] {
            let mut remaining = Some(10_000);
            assert_eq!(
                selected(&program, "rule/Entry/choice", text, &mut remaining).unwrap(),
                Some(expected)
            );
            let used = 10_000 - remaining.unwrap();
            assert!(used > 1);
            let mut exact = Some(used);
            assert_eq!(
                selected(&program, "rule/Entry/choice", text, &mut exact).unwrap(),
                Some(expected)
            );
            assert_eq!(exact, Some(0));
            let mut short = Some(used - 1);
            assert!(
                selected(&program, "rule/Entry/choice", text, &mut short)
                    .unwrap_err()
                    .contains("step budget")
            );
            assert_eq!(short, Some(0));
        }
    }
    #[test]
    fn actions_and_assignments_are_syntax_only_and_unresolved_ambiguity_rejects() {
        let syntax = sequence(vec![
            expr(Kind::Action("NotConstructed".into())),
            expr(Kind::Assign {
                feature: "notWritten".into(),
                many: false,
                value: Box::new(call("ID")),
            }),
        ]);
        let g = grammar(
            choice(vec![
                sequence(vec![syntax.clone(), keyword("b")]),
                sequence(vec![syntax, keyword("c")]),
            ]),
            vec![],
        );
        let program = ParserPrediction::compile(&g).unwrap();
        let mut input = [
            PredictionSymbol::Terminal("ID".into()),
            PredictionSymbol::Keyword("c".into()),
        ]
        .into_iter();
        assert_eq!(
            program
                .predict("rule/Entry/choice", || Ok(input.next()), &mut None)
                .unwrap(),
            Some(1)
        );
        let ambiguous =
            ParserPrediction::compile(&grammar(choice(vec![keyword("a"), keyword("a")]), vec![]))
                .unwrap();
        assert!(
            selected(&ambiguous, "rule/Entry/choice", "a", &mut None)
                .unwrap_err()
                .contains("Ambiguous")
        );
    }
    #[test]
    fn regular_decisions_match_independent_accepted_oracle_branches() {
        let observations: serde_json::Value = serde_json::from_str(include_str!(
            "../../assets/fixtures/xtext/first-token-predicates/decision-observations.json"
        ))
        .unwrap();
        let mut compared = 0;
        for row in observations["decisions"].as_array().unwrap() {
            let parser = row["parser"].as_str().unwrap();
            if !row["accepted"].as_bool().unwrap() || parser.ends_with("Recursive") {
                continue;
            }
            let guarded = sequence(vec![keyword("a"), keyword("b")]);
            let (g, decision) = if parser.ends_with("Choice") {
                (
                    grammar(
                        choice(vec![guarded, sequence(vec![keyword("a"), keyword("c")])]),
                        vec![],
                    ),
                    "rule/Entry/choice",
                )
            } else {
                let mut repeated = guarded;
                repeated.cardinality = if parser.ends_with("Optional") {
                    '?'
                } else {
                    '*'
                };
                (
                    grammar(sequence(vec![repeated, keyword("a"), keyword("c")]), vec![]),
                    "rule/Entry/s0/repeat",
                )
            };
            let program = ParserPrediction::compile(&g).unwrap();
            program.verify_disjoint_decision(decision).unwrap();
            let expected = if row["branch"].as_str().unwrap().starts_with('g') {
                Some(0)
            } else if parser.ends_with("Choice") {
                Some(1)
            } else {
                None
            };
            assert_eq!(
                selected(
                    &program,
                    decision,
                    row["text"].as_str().unwrap(),
                    &mut Some(10_000)
                )
                .unwrap(),
                expected,
                "{row}"
            );
            compared += 1;
        }
        assert_eq!(compared, 14);
        // Malformed-input recovery and recursive predicate commitment are not
        // claimed by this unpredicated graph comparison.
    }
    #[test]
    fn compiled_teaching_grammar_produces_a_readonly_prediction_program() {
        let source = intersect_model::definitions::bundle::DefinitionSource::new(
            "memory:oracle.ecore",
            intersect_model::definitions::bundle::SourceKind::Ecore,
            include_str!("../../assets/fixtures/xtext/boolean-keywords/model.ecore"),
        );
        let converted = intersect_model::migration::migrate_ecore(source, "memory:fixture.rcore")
            .unwrap()
            .converted
            .unwrap();
        let entry = converted.id.clone();
        let namespace =
            intersect_model::definitions::rcore::declared_namespace(&converted).unwrap();
        let bundle = intersect_model::definitions::bundle::DefinitionBundle {
            version: 1,
            sources: vec![converted],
            namespaces: vec![],
        };
        let mut schema = intersect_model::definitions::compiler::compile_structure_bundle(
            &bundle, &entry, &namespace,
        )
        .unwrap();
        let grammar = super::super::compile_with_reference_context_and_profile(
            include_str!("../../assets/fixtures/xtext/boolean-keywords/model.xtext"),
            &mut schema,
            Profile::NativeV1,
        )
        .unwrap();
        let retained = serde_json::to_value(&grammar).unwrap();
        let program = ParserPrediction::compile(&grammar).unwrap();
        assert!(
            program
                .decisions()
                .any(|name| name == "rule/Model/s3/repeat")
        );
        for text in ["abstract type", "type"] {
            assert_eq!(
                selected(&program, "rule/Model/s3/repeat", text, &mut Some(1000)).unwrap(),
                Some(0)
            );
        }
        assert_eq!(
            selected(&program, "rule/Model/s3/repeat", "}", &mut Some(1000)).unwrap(),
            None
        );
        assert_eq!(serde_json::to_value(&grammar).unwrap(), retained);
    }
    #[test]
    fn visible_guards_resolve_shared_continuations_without_backtracking() {
        let repeated = sequence(vec![keyword("a"), keyword("b")]);
        let g = grammar(choice(vec![repeated.clone(), repeated]), vec![]);
        let program =
            ParserPrediction::compile_with_first_predicates(&g, &["rule/Entry/a0".into()].into())
                .unwrap();
        let observations: serde_json::Value = serde_json::from_str(include_str!(
            "../../assets/fixtures/xtext/first-token-predicates/visibility-observations.json"
        ))
        .unwrap();
        let mut compared = 0;
        for row in observations["decisions"].as_array().unwrap() {
            if row["parser"] != "EntryCommit" {
                continue;
            }
            let expected = match row["branch"].as_str().unwrap() {
                "g" => Some(0),
                "f" => Some(1),
                "" => None,
                _ => panic!("Unexpected oracle branch"),
            };
            assert_eq!(
                selected(
                    &program,
                    "rule/Entry/choice",
                    row["text"].as_str().unwrap(),
                    &mut Some(10_000)
                )
                .unwrap(),
                expected,
                "{row}"
            );
            compared += 1;
        }
        assert_eq!(compared, 11);
        let mut budget = Some(10_000);
        assert_eq!(
            selected(&program, "rule/Entry/choice", "a b", &mut budget).unwrap(),
            Some(0)
        );
        let used = 10_000 - budget.unwrap();
        assert_eq!(
            selected(&program, "rule/Entry/choice", "a b", &mut Some(used)).unwrap(),
            Some(0)
        );
        assert!(
            selected(&program, "rule/Entry/choice", "a b", &mut Some(used - 1))
                .unwrap_err()
                .contains("step budget")
        );
        assert_eq!(
            selected(&program, "rule/Entry/choice", "b", &mut None).unwrap(),
            None
        );
        let replay: ParserPrediction =
            serde_json::from_value(serde_json::to_value(program).unwrap()).unwrap();
        assert_eq!(
            selected(&replay, "rule/Entry/choice", "a b", &mut None).unwrap(),
            Some(0)
        );
    }
    #[test]
    fn actions_tokens_and_called_rule_boundaries_hide_enclosing_guards() {
        let ordinary = sequence(vec![keyword("a"), keyword("b")]);
        let action = sequence(vec![
            expr(Kind::Action("NoModelEffect".into())),
            ordinary.clone(),
        ]);
        let cases = [
            (
                grammar(choice(vec![action, ordinary.clone()]), vec![]),
                "rule/Entry/a0/s1",
            ),
            (
                grammar(choice(vec![ordinary.clone(), ordinary.clone()]), vec![]),
                "rule/Entry/a0/s1",
            ),
            (
                grammar(
                    choice(vec![call("One"), call("Two")]),
                    vec![("One", ordinary.clone()), ("Two", ordinary)],
                ),
                "rule/One",
            ),
        ];
        for (g, path) in cases {
            let program =
                ParserPrediction::compile_with_first_predicates(&g, &[path.into()].into()).unwrap();
            assert!(
                selected(&program, "rule/Entry/choice", "a b", &mut None)
                    .unwrap_err()
                    .contains("Ambiguous"),
                "{path}"
            );
        }
    }
    #[test]
    fn guard_binding_preserves_regular_oracle_choices_and_rejects_unverified_recursion() {
        let observations: serde_json::Value = serde_json::from_str(include_str!(
            "../../assets/fixtures/xtext/first-token-predicates/decision-observations.json"
        ))
        .unwrap();
        let mut compared = 0;
        for row in observations["decisions"].as_array().unwrap() {
            let parser = row["parser"].as_str().unwrap();
            if !parser.starts_with("First")
                || !row["accepted"].as_bool().unwrap()
                || parser.ends_with("Recursive")
            {
                continue;
            }
            let guarded = sequence(vec![keyword("a"), keyword("b")]);
            let (g, decision, path) = if parser.ends_with("Choice") {
                (
                    grammar(
                        choice(vec![guarded, sequence(vec![keyword("a"), keyword("c")])]),
                        vec![],
                    ),
                    "rule/Entry/choice",
                    "rule/Entry/a0",
                )
            } else {
                let mut repeated = guarded;
                repeated.cardinality = if parser.ends_with("Optional") {
                    '?'
                } else {
                    '*'
                };
                (
                    grammar(sequence(vec![repeated, keyword("a"), keyword("c")]), vec![]),
                    "rule/Entry/s0/repeat",
                    "rule/Entry/s0",
                )
            };
            let program =
                ParserPrediction::compile_with_first_predicates(&g, &[path.into()].into()).unwrap();
            let expected = if row["branch"].as_str().unwrap().starts_with('g') {
                Some(0)
            } else if parser.ends_with("Choice") {
                Some(1)
            } else {
                None
            };
            assert_eq!(
                selected(
                    &program,
                    decision,
                    row["text"].as_str().unwrap(),
                    &mut Some(10_000)
                )
                .unwrap(),
                expected,
                "{row}"
            );
            compared += 1;
        }
        assert_eq!(compared, 7);
        let mut inner = sequence(vec![keyword("a"), call("Inner"), keyword("b")]);
        inner.cardinality = '?';
        let recursive = grammar(
            choice(vec![
                sequence(vec![keyword("a"), call("Inner"), keyword("b")]),
                sequence(vec![keyword("a"), call("Inner"), keyword("c")]),
            ]),
            vec![("Inner", inner)],
        );
        assert!(
            ParserPrediction::compile_with_first_predicates(
                &recursive,
                &["rule/Entry/a0".into()].into()
            )
            .unwrap_err()
            .contains("Recursive first-token")
        );
        assert!(
            ParserPrediction::compile_with_first_predicates(
                &recursive,
                &["rule/missing".into()].into()
            )
            .unwrap_err()
            .contains("Unknown first-token")
        );
        let empty = grammar(expr(Kind::Action("NoToken".into())), vec![]);
        assert!(
            ParserPrediction::compile_with_first_predicates(&empty, &["rule/Entry".into()].into())
                .unwrap_err()
                .contains("Empty first-token")
        );
    }
    #[test]
    fn guarded_specialization_repetition_resolves_the_pinned_continuation_shape() {
        let mut first = call("Specialization");
        first.cardinality = '+';
        let mut multiplicity = sequence(vec![keyword("["), call("INT"), keyword("]")]);
        multiplicity.cardinality = '?';
        let mut tail = call("Specialization");
        tail.cardinality = '*';
        let part = sequence(vec![first, multiplicity, tail]);
        let specialization = choice(vec![
            sequence(vec![keyword("typed"), call("ID")]),
            sequence(vec![keyword(":"), call("ID")]),
        ]);
        let g = grammar(
            sequence(vec![call("Part"), keyword(";")]),
            vec![("Part", part), ("Specialization", specialization)],
        );
        let program =
            ParserPrediction::compile_with_first_predicates(&g, &["rule/Part/s0".into()].into())
                .unwrap();
        for (tokens, expected) in [
            (
                vec![
                    PredictionSymbol::Keyword("typed".into()),
                    PredictionSymbol::Terminal("ID".into()),
                    PredictionSymbol::Keyword(";".into()),
                    PredictionSymbol::End,
                ],
                Some(0),
            ),
            (
                vec![
                    PredictionSymbol::Keyword(":".into()),
                    PredictionSymbol::Terminal("ID".into()),
                    PredictionSymbol::Keyword(";".into()),
                    PredictionSymbol::End,
                ],
                Some(0),
            ),
            (
                vec![
                    PredictionSymbol::Keyword("[".into()),
                    PredictionSymbol::Terminal("INT".into()),
                    PredictionSymbol::Keyword("]".into()),
                    PredictionSymbol::Keyword(";".into()),
                    PredictionSymbol::End,
                ],
                None,
            ),
            (
                vec![PredictionSymbol::Keyword(";".into()), PredictionSymbol::End],
                None,
            ),
        ] {
            let mut input = tokens.into_iter();
            assert_eq!(
                program
                    .predict(
                        "rule/Part/s0/repeat",
                        || Ok(input.next()),
                        &mut Some(10_000)
                    )
                    .unwrap(),
                expected
            );
        }
    }
    #[test]
    fn guard_binding_enforces_structural_depth_before_walking_called_rules() {
        let mut nested = keyword("a");
        for _ in 0..66 {
            nested = sequence(vec![nested]);
        }
        let g = grammar(call("Deep"), vec![("Deep", nested)]);
        assert!(
            ParserPrediction::compile_with_first_predicates(&g, &["rule/Entry".into()].into())
                .unwrap_err()
                .contains("budget")
        );
    }
    #[test]
    fn graph_and_context_errors_stay_explicit() {
        let g = grammar(
            keyword("entry"),
            vec![("Unused", choice(vec![keyword("a"), keyword("a")]))],
        );
        let program = ParserPrediction::compile(&g).unwrap();
        assert!(
            selected(&program, "missing", "a", &mut None)
                .unwrap_err()
                .contains("Unknown")
        );
        assert!(
            selected(&program, "rule/Unused/choice", "a", &mut None)
                .unwrap_err()
                .contains("FOLLOW")
        );
        let recursive = grammar(
            choice(vec![call("Loop"), keyword("a")]),
            vec![("Loop", call("Loop"))],
        );
        let program = ParserPrediction::compile(&recursive).unwrap();
        assert!(
            selected(&program, "rule/Entry/choice", "a", &mut Some(10_000))
                .unwrap_err()
                .contains("call depth")
        );
        let huge = grammar(choice((0..5001).map(|_| keyword("a")).collect()), vec![]);
        // A second large rule forces the unchanged 10,000-state admission ceiling.
        let mut huge = huge;
        huge.rules
            .insert("Other".into(), huge.rules["Entry"].clone());
        assert!(
            ParserPrediction::compile(&huge)
                .unwrap_err()
                .contains("budget")
        );
    }
    #[test]
    fn recursive_first_commit_matches_independent_branch_entry_and_preserves_old_admission() {
        let mut inner = sequence(vec![keyword("a"), call("Inner"), keyword("b")]);
        inner.cardinality = '?';
        let g = grammar(
            choice(vec![
                sequence(vec![keyword("a"), call("Inner"), keyword("b")]),
                sequence(vec![keyword("a"), call("Inner"), keyword("c")]),
            ]),
            vec![("Inner", inner)],
        );
        let guards = ["rule/Entry/a0".into()].into();
        assert!(
            ParserPrediction::compile_with_first_predicates(&g, &guards)
                .unwrap_err()
                .contains("Recursive first-token")
        );
        let program =
            ParserPrediction::compile_with_recursive_first_predicates(&g, &guards).unwrap();
        assert!(program.recursive_decisions.contains("rule/Entry/choice"));
        let rows: serde_json::Value = serde_json::from_str(include_str!(
            "../../assets/fixtures/xtext/recursive-predicates/observations.json"
        ))
        .unwrap();
        let mut compared = 0;
        for row in rows
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["parser"] == "RecursiveEntryFirst")
        {
            let expected = match row["branch"].as_str().unwrap() {
                "g" => Some(0),
                "f" => Some(1),
                "" => None,
                _ => panic!("Unexpected oracle branch"),
            };
            assert_eq!(
                selected(
                    &program,
                    "rule/Entry/choice",
                    row["text"].as_str().unwrap(),
                    &mut Some(10_000)
                )
                .unwrap(),
                expected,
                "{row}"
            );
            compared += 1;
        }
        assert_eq!(compared, 11);
        let encoded = serde_json::to_string(&program).unwrap();
        let replay: ParserPrediction = serde_json::from_str(&encoded).unwrap();
        let mut remaining = Some(10_000);
        assert_eq!(
            selected(&replay, "rule/Entry/choice", "a c", &mut remaining).unwrap(),
            Some(0)
        );
        let used = 10_000 - remaining.unwrap();
        assert_eq!(
            selected(&replay, "rule/Entry/choice", "a c", &mut Some(used)).unwrap(),
            Some(0)
        );
        assert!(
            selected(&replay, "rule/Entry/choice", "a c", &mut Some(used - 1))
                .unwrap_err()
                .contains("budget")
        );
        let mut reads = 0;
        assert_eq!(
            program
                .predict(
                    "rule/Entry/choice",
                    || {
                        reads += 1;
                        assert_eq!(reads, 1);
                        Ok(Some(PredictionSymbol::Keyword("a".into())))
                    },
                    &mut Some(10_000)
                )
                .unwrap(),
            Some(0)
        );
    }
    #[test]
    fn recursion_outside_conflicting_prefixes_does_not_force_commit() {
        for profile in [Profile::NativeV5, Profile::NativeV38, Profile::NativeV39] {
            let mut inner = sequence(vec![keyword("a"), call("Inner"), keyword("b")]);
            inner.cardinality = '?';
            for branches in [
                vec![
                    sequence(vec![keyword("a"), call("Inner"), keyword("b")]),
                    sequence(vec![keyword("a"), keyword("c")]),
                ],
                vec![
                    sequence(vec![keyword("a"), keyword("b"), call("Inner")]),
                    sequence(vec![keyword("a"), keyword("c"), call("Inner")]),
                ],
                vec![
                    sequence(vec![keyword("a"), call("Inner")]),
                    sequence(vec![keyword("c"), call("Inner")]),
                ],
            ] {
                let mut g = grammar(choice(branches), vec![("Inner", inner.clone())]);
                g.profile = profile;
                let program = ParserPrediction::compile_with_recursive_first_predicates(
                    &g,
                    &["rule/Entry/a0".into()].into(),
                )
                .unwrap();
                assert!(program.recursive_decisions.is_empty());
                let input = if matches!(&g.rules["Entry"].body.kind, Kind::Alternative(items) if matches!(&items[1].kind, Kind::Sequence(parts) if matches!(&parts[0].kind, Kind::Literal(s) if s == "c")))
                {
                    "c"
                } else {
                    "a c"
                };
                assert_eq!(
                    selected(&program, "rule/Entry/choice", input, &mut Some(10_000)).unwrap(),
                    Some(1)
                );
            }
        }
    }
    #[test]
    fn shared_callee_witness_preserves_budget_and_caller_boundary() {
        let mut recursive = sequence(vec![keyword("("), call("Inner"), keyword(")")]);
        recursive.cardinality = '?';
        let mut body = vec![keyword("p"); 2500];
        body.push(recursive);
        let mut g = grammar(
            choice(vec![
                sequence(vec![call("Inner"), keyword("left")]),
                sequence(vec![call("Inner"), keyword("right")]),
            ]),
            vec![("Inner", sequence(body))],
        );
        let guards = ["rule/Entry/a0".into()].into();
        g.profile = Profile::NativeV37;
        let old = ParserPrediction::compile_with_recursive_first_predicates(&g, &guards).unwrap();
        let (result, remaining) = bounded_recursive_decision(
            &old,
            "rule/Entry/choice",
            super::super::GrammarAnalysisWorkBudget::LEGACY_10K.units(),
            false,
            false,
        );
        assert_eq!(result, Err("Grammar prediction budget exceeded".into()));
        assert_eq!(remaining, 0);
        g.profile = Profile::NativeV38;
        let program =
            ParserPrediction::compile_with_recursive_first_predicates(&g, &guards).unwrap();
        assert!(program.recursive_decisions.contains("rule/Entry/choice"));
        let (result, remaining) = bounded_recursive_decision(
            &program,
            "rule/Entry/choice",
            super::super::GrammarAnalysisWorkBudget::LEGACY_10K.units(),
            true,
            false,
        );
        assert_eq!(result, Ok(true));
        assert!(remaining > 0);

        assert_eq!(
            selected(&program, "rule/Entry/choice", "p", &mut Some(100)),
            Ok(Some(0))
        );
        let entry = program.rules["Inner"].0;
        assert!(!program.recursion_witness(entry, 1, &mut 10_000).unwrap());
        assert!(program.recursion_witness(entry, 128, &mut 1).is_err());
        let mut tail = sequence(vec![keyword("a"), call("Tail"), keyword("b")]);
        tail.cardinality = '?';
        let mut g = grammar(
            choice(vec![
                sequence(vec![call("Inner"), keyword("left"), call("Tail")]),
                sequence(vec![call("Inner"), keyword("right"), call("Tail")]),
            ]),
            vec![("Inner", keyword("p")), ("Tail", tail)],
        );
        g.profile = Profile::NativeV38;
        let program =
            ParserPrediction::compile_with_recursive_first_predicates(&g, &guards).unwrap();
        assert!(program.recursive_decisions.is_empty());
        assert_eq!(
            selected(&program, "rule/Entry/choice", "p right", &mut Some(100)),
            Ok(Some(1))
        );
    }
    #[test]
    fn called_suffix_starter_must_stay_visible_under_both_policies() -> Result<(), String> {
        let mut grammar = grammar(
            call("Tail"),
            vec![("Tail", keyword("tail")), ("Outside", keyword("outside"))],
        );
        let mut program =
            ParserPrediction::compile_with_first_predicates(&grammar, &BTreeSet::new())?;
        let (left, exit) = program.rules["Entry"];
        let (tail, tail_exit) = program.rules["Tail"];
        program.states[tail].edges = vec![Edge::Token(
            PredictionSymbol::Terminal("TAIL".into()),
            tail_exit,
        )];
        let right = program.states.len();
        program.states.push(State {
            edges: vec![Edge::Token(
                PredictionSymbol::Terminal("OTHER".into()),
                exit,
            )],
            ..State::default()
        });
        program.decisions.insert(
            "rule/Entry/recovery".into(),
            Decision {
                entries: vec![left, exit],
                exit: None,
            },
        );
        let qualifies = |program: &ParserPrediction, grammar: &Grammar, earlier, later| {
            let boundary = program
                .backtracking_choice_boundary("rule/Entry/choice", grammar)
                .ok_or("Missing root choice boundary")?;
            program
                .backtracking_suffixes_have_distinct_openings(earlier, later, boundary, &mut 1000)
        };
        assert!(qualifies(&program, &grammar, left, right)?);
        grammar.rules.get_mut("Outside").unwrap().hidden =
            Some(vec!["TAIL".into(), "OTHER".into()]);
        assert!(qualifies(&program, &grammar, left, right)?);

        grammar.hidden = Some(vec!["TAIL".into()]);
        assert!(!qualifies(&program, &grammar, left, right)?);
        grammar.rules.get_mut("Entry").unwrap().hidden = Some(vec![]);
        assert!(qualifies(&program, &grammar, left, right)?);
        grammar.rules.get_mut("Entry").unwrap().hidden = Some(vec!["TAIL".into()]);
        assert!(!qualifies(&program, &grammar, left, right)?);
        grammar.rules.get_mut("Entry").unwrap().hidden = None;
        grammar.hidden = None;
        grammar.rules.get_mut("Tail").unwrap().hidden = Some(vec!["TAIL".into()]);
        assert!(!qualifies(&program, &grammar, left, right)?);
        grammar.rules.get_mut("Tail").unwrap().hidden = Some(vec!["OTHER".into()]);
        assert!(!qualifies(&program, &grammar, left, right)?);
        assert!(qualifies(&program, &grammar, right, left)?);

        let additional_hidden_token = program.states.len();
        let blocker = additional_hidden_token + 1;
        program.states[right].edges = vec![Edge::Token(
            PredictionSymbol::Terminal("OTHER".into()),
            additional_hidden_token,
        )];
        program.states.push(State {
            edges: vec![Edge::Token(
                PredictionSymbol::Terminal("OTHER".into()),
                blocker,
            )],
            ..State::default()
        });
        program.states.push(State {
            edges: vec![Edge::Token(
                PredictionSymbol::Keyword("blocked".into()),
                exit,
            )],
            ..State::default()
        });
        assert!(qualifies(&program, &grammar, left, right)?);
        program.states[blocker].edges =
            vec![Edge::Token(PredictionSymbol::Terminal("TAIL".into()), exit)];
        assert!(!qualifies(&program, &grammar, left, right)?);

        let reentry = program.states.len();
        program.states[tail].edges = vec![Edge::Token(
            PredictionSymbol::Terminal("TAIL".into()),
            reentry,
        )];
        program.states.push(State {
            edges: vec![Edge::Call {
                target: left,
                follow: tail_exit,
            }],
            ..State::default()
        });
        assert!(!qualifies(&program, &grammar, right, left)?);
        Ok(())
    }

    include!("parser_prediction/recursive_counter_tests.rs");
    include!("parser_prediction/completion_tests.rs");
    include!("parser_prediction/nested_completion_tests.rs");
    include!("parser_prediction/executable_decisions_tests.rs");
    include!("parser_prediction/full_predicate_tests.rs");
    include!("parser_prediction/completion_policy_tests.rs");
    include!("parser_prediction/nullable_repeat_tests.rs");
    include!("parser_prediction/runtime_source_tests.rs");
    include!("parser_prediction/runtime_prepared_tests.rs");
    include!("parser_prediction/runtime_live_prepared_tests.rs");
    include!("parser_prediction/live_caller_tests.rs");
    include!("parser_prediction/shared_return_tests.rs");
    include!("parser_prediction/ordinary_return_tests.rs");
    include!("parser_prediction/runtime_geometry_tests.rs");
    include!("parser_prediction/runtime_ports_tests.rs");
    mod full_layout_tests {
        include!("parser_prediction/full_layout_tests.rs");
    }
}

#[cfg(test)]
#[path = "parser_prediction/breadth_first_tests.rs"]
mod breadth_first_tests;

#[cfg(test)]
#[path = "parser_prediction/partial_token_probe_tests.rs"]
mod partial_token_probe_tests;

#[cfg(test)]
#[path = "parser_prediction/pool_attribution_tests.rs"]
mod pool_attribution_tests;

#[cfg(test)]
#[path = "parser_prediction/pool_protocol_tests.rs"]
mod pool_protocol_tests;

// Inline, default-inert adaptation. Existing concrete PredictionInput adapters
// inherit false, so monomorphized optimized workers have no snapshot callbacks.
// No observer reads input, changes a fee, supplies a budget or interprets graph.
#[inline(always)]
fn runtime_work_geometry<I: PredictionInput>(
    input: &mut I,
    shared_storage: bool,
    kind: &'static str,
    base_depth: usize,
    return_depth: usize,
    amount: usize,
) {
    if input.runtime_work_diagnostics() {
        input.runtime_work_geometry(RuntimeWorkGeometry {
            kind,
            shared_storage,
            base_depth,
            return_depth,
            amount,
        });
    }
}

#[inline(always)]
fn runtime_work_snapshot<I: PredictionInput>(
    input: &mut I,
    phase: &'static str,
    remaining: &Option<usize>,
) {
    if input.runtime_work_diagnostics() {
        input.runtime_work_snapshot(phase, *remaining);
    }
}

#[inline(always)]
fn read_fixed_cutoff_rejection(
    input: &mut impl PredictionInput,
    remaining: &mut Option<usize>,
    resume: usize,
) -> Result<Option<usize>, String> {
    let token = runtime_work_read(input, remaining, "backtracking_cutoff");
    let position = input.replay_position().and_then(|end| end.checked_sub(1));
    input.rewind(resume)?;
    Ok(token?.and(position))
}

fn runtime_work_read<I: PredictionInput>(
    input: &mut I,
    remaining: &mut Option<usize>,
    after: &'static str,
) -> Result<Option<PredictionSymbol>, String> {
    runtime_work_snapshot(input, "input", remaining);
    let result = input.read(remaining);
    runtime_work_snapshot(input, after, remaining);
    result
}
