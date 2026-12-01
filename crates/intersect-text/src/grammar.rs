//! Handwritten grammar contracts, native Xtext compilation and prediction backend.
//! Source-bound admission is separate from serializable inspection data.
mod analysis_work_budget;
pub use analysis_work_budget::GrammarAnalysisWorkBudget;

pub(crate) mod actions;
mod explicit_calls;
pub(crate) use explicit_calls::qualified_grammar_matches;
mod first_sets;
mod follow_prefix_diagnostic;
pub use first_sets::prefix_capture::{PrefixCallFact, PrefixSeparation, SourcePrefixInspection};
pub use follow_prefix_diagnostic::{
    PrefixDiagnosticAbsence, PrefixDiagnosticSource, PrefixDiagnosticState, PrefixDiagnosticText,
    SourcePrefixDiagnostic, SourcePrefixDiagnosticRecord,
};
mod sources;
pub(crate) use sources::{
    SourceAdmissionFailure, compile_sources_with_package_imports_prediction_policy,
};
pub use sources::{
    compile_sources_with_package_imports_prefix_inspected,
    compile_sources_with_package_imports_prefix_inspected_frontier_selected_pool,
};
pub mod admission_observation;
pub mod syntax;
pub use sources::{
    SourceLimits, compile_sources, compile_sources_with_limits,
    compile_sources_with_settings_and_limits, source_reference_context_requirement,
};
mod guarded_repeat;
mod unordered;
pub(crate) use unordered::required_state as is_required_unordered_state;
pub(crate) use unordered::{
    compact_member_optional, compact_member_prefix, compact_rule as is_compact_unordered_rule,
    compact_uses_branching,
};
/// Naming observation over freshly source-rebuilt scaffolding, never authority.
pub(crate) fn is_generated_unordered_rule(name: &str) -> bool {
    unordered::generated(name)
}
mod datatype;
mod enum_rules;
pub mod first_rule;
mod follow;
#[cfg(test)]
mod fragment_call_observation_tests;
#[cfg(test)]
mod fragment_call_summaries_tests;
mod nullable_repetition;
pub use nullable_repetition::{
    QualifiedNullableDecision, QualifiedNullableFullRepeat, QualifiedNullableKeywordOptional,
};
mod keyword_case;
mod keywords;
mod lexer_prediction;
mod parser_prediction;
pub(crate) mod token_cursor;
pub mod type_names;
pub use parser_prediction::{
    CompletionVerification, DEFAULT_CALL_DEPTH, MAX_CALL_DEPTH, ParserPrediction, PredictionSymbol,
};
pub use parser_prediction::{
    DeferredNestedDecision, InitialPreparation, LiveCallerPrediction, NestedDecisionKey,
    PortRuntimePredictionSource, PredictionInput, PreparedLiveRuntimePredictionContext,
    PreparedRuntimePredictionContext, RecursiveFrontierOrder, RepeatedRuntimePredictionSource,
    RuntimeAdmissionLoadMode, RuntimeGuardedAdmission, RuntimeGuardedPolicy, RuntimePredictionMemo,
    RuntimePredictionMemoMode, RuntimePredictionMemoStats, RuntimePredictionSource,
    RuntimeWorkGeometry, SavedRuntimeAdmission, ViabilityKey,
};
pub(crate) use parser_prediction::{NullableCallChoice, ScopeCache};
mod terminals;
use intersect_model::definitions::model_definition::ReferenceContextTransaction;
use intersect_model::definitions::model_definition::StructureContext;
use intersect_model::definitions::scalars::Builtin;
use intersect_model::definitions::schema::Diagnostic;
use intersect_model::definitions::schema::Schema;
pub use keywords::PunctuationKeywords;
pub use lexer_prediction::PreparedLexicalInitial;
pub use lexer_prediction::{Alternative as LexicalAlternative, LexerPrediction};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
/// Runtime parser-generator options for explicitly configured NativeV82 source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeneratorOptions {
    pub case_insensitive_keywords: bool,
    pub parser_backtracking: bool,
    /// Maximum tokens read to distinguish alternatives. Zero uses the default.
    pub parser_lookahead: Option<u32>,
}

/// Checked compiler context; never reconstructed from a reduced runtime schema.
#[derive(Default)]
pub struct PackageImports<'policy> {
    /// Explicit generated-source frontend only; ordinary profiles keep rejecting generate.
    pub(crate) inferred_headers: bool,
    pub(crate) case_insensitive_keywords: bool,
    pub(crate) parser_backtracking: bool,
    pub(crate) parser_lookahead: Option<u32>,
    /// Fresh language inference supplied by exact grammar source, never a reduced schema.
    pub(crate) inferred_rules: BTreeMap<String, BTreeMap<String, (String, String)>>,
    /// Exact producer identities checked by the in-process source-program bridge.
    pub(crate) setting_sources: BTreeMap<
        intersect_model::definitions::bundle::SourceId,
        intersect_model::definitions::bundle::SourceId,
    >,
    pub declarations: intersect_model::definitions::declarations::DeclarationInventory,
    pub collect_classifiers: bool,
    /// Fresh native language policy; never serialized as an approval.
    pub validate_authored: Option<&'policy AuthoredSourceValidator<'policy>>,
    /// Independent admitted source-world bound; executable grammar limits stay exact.
    pub authored_source_limits: Option<SourceLimits>,
    /// Explicit grammar-analysis work grant copied onto every parsed grammar.
    /// Defaults to `GrammarAnalysisWorkBudget::default()`.
    pub work_budget: GrammarAnalysisWorkBudget,
    pub(crate) scalar_conversions:
        Option<&'policy intersect_model::definitions::conversion::ConversionRegistry<'policy>>,
}
#[cfg(test)]
#[path = "grammar/backend_test_support.rs"]
pub(crate) mod backend_test_support;
pub(crate) use terminals::TerminalFailure;
pub use terminals::{
    ExpectedSet as LexicalExpectedSet, Expression as TerminalExpression,
    Operation as TerminalOperation, Terminal,
};

/// Explicit language-capability contract. Retained grammars require this field.
/// New compilation requests default to the bounded workbench capability policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Profile {
    #[default]
    #[serde(rename = "intersect.workbench.v1")]
    WorkbenchV1,
    #[serde(rename = "intersect.xtext.native.v1")]
    NativeV1,
    #[serde(rename = "intersect.xtext.native.v2")]
    NativeV2,
    #[serde(rename = "intersect.xtext.native.v3")]
    NativeV3,
    #[serde(rename = "intersect.xtext.native.v4")]
    NativeV4,
    #[serde(rename = "intersect.xtext.native.v5")]
    NativeV5,
    #[serde(rename = "intersect.xtext.native.v6")]
    NativeV6,
    #[serde(rename = "intersect.xtext.native.v7")]
    NativeV7,
    #[serde(rename = "intersect.xtext.native.v8")]
    NativeV8,
    #[serde(rename = "intersect.xtext.native.v9")]
    NativeV9,
    #[serde(rename = "intersect.xtext.native.v10")]
    NativeV10,
    #[serde(rename = "intersect.xtext.native.v11")]
    NativeV11,
    #[serde(rename = "intersect.xtext.native.v12")]
    NativeV12,
    #[serde(rename = "intersect.xtext.native.v13")]
    NativeV13,
    #[serde(rename = "intersect.xtext.native.v14")]
    NativeV14,
    #[serde(rename = "intersect.xtext.native.v15")]
    NativeV15,
    #[serde(rename = "intersect.xtext.native.v16")]
    NativeV16,
    #[serde(rename = "intersect.xtext.native.v17")]
    NativeV17,
    #[serde(rename = "intersect.xtext.native.v18")]
    NativeV18,
    #[serde(rename = "intersect.xtext.native.v19")]
    NativeV19,
    #[serde(rename = "intersect.xtext.native.v20")]
    NativeV20,
    #[serde(rename = "intersect.xtext.native.v21")]
    NativeV21,
    #[serde(rename = "intersect.xtext.native.v22")]
    NativeV22,
    #[serde(rename = "intersect.xtext.native.v23")]
    NativeV23,
    #[serde(rename = "intersect.xtext.native.v24")]
    NativeV24,
    #[serde(rename = "intersect.xtext.native.v25")]
    NativeV25,
    #[serde(rename = "intersect.xtext.native.v26")]
    NativeV26,
    #[serde(rename = "intersect.xtext.native.v27")]
    NativeV27,
    #[serde(rename = "intersect.xtext.native.v28")]
    NativeV28,
    #[serde(rename = "intersect.xtext.native.v29")]
    NativeV29,
    #[serde(rename = "intersect.xtext.native.v30")]
    NativeV30,
    #[serde(rename = "intersect.xtext.native.v31")]
    NativeV31,
    #[serde(rename = "intersect.xtext.native.v32")]
    NativeV32,
    #[serde(rename = "intersect.xtext.native.v33")]
    NativeV33,
    #[serde(rename = "intersect.xtext.native.v34")]
    NativeV34,
    #[serde(rename = "intersect.xtext.native.v35")]
    NativeV35,
    #[serde(rename = "intersect.xtext.native.v36")]
    NativeV36,
    #[serde(rename = "intersect.xtext.native.v37")]
    NativeV37,
    #[serde(rename = "intersect.xtext.native.v38")]
    NativeV38,
    #[serde(rename = "intersect.xtext.native.v39")]
    NativeV39,
    #[serde(rename = "intersect.xtext.native.v40")]
    NativeV40,
    #[serde(rename = "intersect.xtext.native.v41")]
    NativeV41,
    #[serde(rename = "intersect.xtext.native.v42")]
    NativeV42,
    #[serde(rename = "intersect.xtext.native.v43")]
    NativeV43,
    #[serde(rename = "intersect.xtext.native.v44")]
    NativeV44,
    #[serde(rename = "intersect.xtext.native.v45")]
    NativeV45,
    #[serde(rename = "intersect.xtext.native.v46")]
    NativeV46,
    #[serde(rename = "intersect.xtext.native.v47")]
    NativeV47,
    #[serde(rename = "intersect.xtext.native.v48")]
    NativeV48,
    #[serde(rename = "intersect.xtext.native.v49")]
    NativeV49,
    #[serde(rename = "intersect.xtext.native.v50")]
    NativeV50,
    #[serde(rename = "intersect.xtext.native.v51")]
    NativeV51,
    #[serde(rename = "intersect.xtext.native.v52")]
    NativeV52,
    #[serde(rename = "intersect.xtext.native.v53")]
    NativeV53,
    /// Retained pair certificates for n-ary significant-token prediction.
    #[serde(rename = "intersect.xtext.native.v54")]
    NativeV54,
    /// Conservative FIRST filters over exact grouped caller continuations.
    #[serde(rename = "intersect.xtext.native.v55")]
    NativeV55,
    /// Bounded initial binary FIRST discovery preserves exact fallback work.
    #[serde(rename = "intersect.xtext.native.v56")]
    NativeV56,
    /// Constant-guard programs emitted by native parameter specialization.
    #[serde(rename = "intersect.xtext.native.v57")]
    NativeV57,
    /// Resolved one-UTF-16-unit terminal-negation operands.
    #[serde(rename = "intersect.xtext.native.v58")]
    NativeV58,
    /// Pinned full-generated semantics for direct multi-unit literal negation.
    #[serde(rename = "intersect.xtext.native.v59")]
    NativeV59,
    /// Rule-local finite Until operands and nongreedy lexer decisions.
    #[serde(rename = "intersect.xtext.native.v60")]
    NativeV60,
    /// Contextual authored first-rule validation over resolved used grammars.
    #[serde(rename = "intersect.xtext.native.v61")]
    NativeV61,
    /// Pinned lexer-set projection for grouped and literal-fragment negation.
    #[serde(rename = "intersect.xtext.native.v62")]
    NativeV62,
    #[serde(rename = "intersect.xtext.native.v63")]
    NativeV63,
    #[serde(rename = "intersect.xtext.native.v64")]
    NativeV64,
    #[serde(rename = "intersect.xtext.native.v65")]
    NativeV65,
    /// Source-authoritative imported assignment compatibility.
    #[serde(rename = "intersect.xtext.native.v66")]
    NativeV66,
    /// Analyze recursive commitment only at executable choice/repeat decisions.
    #[serde(rename = "intersect.xtext.native.v67")]
    NativeV67,
    /// Full authored syntactic predicates over the shared bounded predictor.
    #[serde(rename = "intersect.xtext.native.v68")]
    NativeV68,
    /// Exact computed Set contracts for writable derived Boolean assignments.
    #[serde(rename = "intersect.xtext.native.v69")]
    NativeV69,
    /// Lazy class-independent fragment call summaries under unchanged limits.
    #[serde(rename = "intersect.xtext.native.v70")]
    NativeV70,
    /// Required nullable object calls remain pending until graph certification.
    #[serde(rename = "intersect.xtext.native.v71")]
    NativeV71,
    /// Reuse symbolic FOLLOW frontiers under the unchanged shared work ceiling.
    #[serde(rename = "intersect.xtext.native.v72")]
    NativeV72,
    /// Reserve unique FIFO closure rows once during recursive classification.
    #[serde(rename = "intersect.xtext.native.v73")]
    NativeV73,
    #[serde(rename = "intersect.xtext.native.v74")]
    NativeV74,
    #[serde(rename = "intersect.xtext.native.v75")]
    NativeV75,
    #[serde(rename = "intersect.xtext.native.v76")]
    NativeV76,
    /// Qualified productive nullable whole-Full iteration, explicit only.
    #[serde(rename = "intersect.xtext.native.v77")]
    NativeV77,
    /// Geometric overflow capacity in the same adjacent-context FIFO.
    /// Includes productive nullable whole-Full iteration from V77.
    #[serde(rename = "intersect.xtext.native.v78")]
    NativeV78,
    /// Resolve one immutable source occurrence for both nullable qualifiers.
    #[serde(rename = "intersect.xtext.native.v79")]
    NativeV79,
    /// Reuse completed same-callee witness facts across compatible depth bounds.
    #[serde(rename = "intersect.xtext.native.v80")]
    NativeV80,
    /// Uniform shared builtin scalar returns for ordinary source languages.
    #[serde(rename = "intersect.xtext.native.v81")]
    NativeV81,
    /// Bounded unordered groups lowered into shared parser/serializer operations.
    #[serde(rename = "intersect.xtext.native.v82")]
    NativeV82,
}
impl Profile {
    pub(crate) fn supports_guarded_runtime(self) -> bool {
        matches!(self, Self::NativeV80 | Self::NativeV82)
    }

    pub fn has_builtin_scalar_returns(self) -> bool {
        matches!(self, Self::NativeV81 | Self::NativeV82)
    }
    pub fn has_unordered_groups(self) -> bool {
        matches!(self, Self::NativeV82)
    }
    pub fn has_symbolic_follow_validation(self) -> bool {
        matches!(
            self,
            Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_required_object_call_certificates(self) -> bool {
        matches!(
            self,
            Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_fragment_call_summaries(self) -> bool {
        matches!(
            self,
            Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_computed_boolean_settings(self) -> bool {
        matches!(
            self,
            Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_full_syntactic_predicates(self) -> bool {
        matches!(
            self,
            Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_executable_recursive_analysis(self) -> bool {
        matches!(
            self,
            Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_imported_assignment_compatibility(self) -> bool {
        matches!(
            self,
            Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_durable_documents(self) -> bool {
        matches!(
            self,
            Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_scoped_hidden_tokens(self) -> bool {
        matches!(
            self,
            Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_terminal_cardinality_decisions(self) -> bool {
        matches!(
            self,
            Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_contextual_first_rule(self) -> bool {
        matches!(
            self,
            Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_projected_terminal_negation(self) -> bool {
        matches!(
            self,
            Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_until_operands(self) -> bool {
        matches!(
            self,
            Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_multi_unit_literal_negation(self) -> bool {
        matches!(
            self,
            Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_terminal_operand_negation(self) -> bool {
        matches!(
            self,
            Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_constant_guards(self) -> bool {
        matches!(
            self,
            Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn is_workbench(&self) -> bool {
        *self == Self::WorkbenchV1
    }
    pub fn has_lexical_prediction(self) -> bool {
        matches!(
            self,
            Self::NativeV2
                | Self::NativeV3
                | Self::NativeV4
                | Self::NativeV5
                | Self::NativeV6
                | Self::NativeV7
                | Self::NativeV8
                | Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_parser_overrides(self) -> bool {
        matches!(
            self,
            Self::NativeV3
                | Self::NativeV4
                | Self::NativeV5
                | Self::NativeV6
                | Self::NativeV7
                | Self::NativeV8
                | Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_return_inference(self) -> bool {
        matches!(
            self,
            Self::NativeV4
                | Self::NativeV5
                | Self::NativeV6
                | Self::NativeV7
                | Self::NativeV8
                | Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_current_actions(self) -> bool {
        matches!(
            self,
            Self::NativeV5
                | Self::NativeV6
                | Self::NativeV7
                | Self::NativeV8
                | Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_parser_prediction(self) -> bool {
        matches!(
            self,
            Self::NativeV6
                | Self::NativeV7
                | Self::NativeV8
                | Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_enum_rules(self) -> bool {
        matches!(
            self,
            Self::NativeV7
                | Self::NativeV8
                | Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_rule_conversions(self) -> bool {
        matches!(
            self,
            Self::NativeV8
                | Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_recursive_predicates(self) -> bool {
        matches!(
            self,
            Self::NativeV9
                | Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_double_rules(self) -> bool {
        matches!(
            self,
            Self::NativeV10
                | Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_recursive_fragments(self) -> bool {
        matches!(
            self,
            Self::NativeV11
                | Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_computed_settings(self) -> bool {
        matches!(
            self,
            Self::NativeV12
                | Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_terminal_decisions(self) -> bool {
        matches!(
            self,
            Self::NativeV13
                | Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_validated_syntax(self) -> bool {
        matches!(
            self,
            Self::NativeV14
                | Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_terminal_overrides(self) -> bool {
        matches!(
            self,
            Self::NativeV15
                | Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_explicit_terminal_calls(self) -> bool {
        matches!(
            self,
            Self::NativeV16
                | Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_explicit_parser_calls(self) -> bool {
        matches!(
            self,
            Self::NativeV17
                | Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn has_typed_overrides(self) -> bool {
        matches!(
            self,
            Self::NativeV18
                | Self::NativeV19
                | Self::NativeV20
                | Self::NativeV21
                | Self::NativeV22
                | Self::NativeV23
                | Self::NativeV24
                | Self::NativeV25
                | Self::NativeV26
                | Self::NativeV27
                | Self::NativeV28
                | Self::NativeV29
                | Self::NativeV30
                | Self::NativeV31
                | Self::NativeV32
                | Self::NativeV33
                | Self::NativeV34
                | Self::NativeV35
                | Self::NativeV36
                | Self::NativeV37
                | Self::NativeV38
                | Self::NativeV39
                | Self::NativeV40
                | Self::NativeV41
                | Self::NativeV42
                | Self::NativeV43
                | Self::NativeV44
                | Self::NativeV45
                | Self::NativeV46
                | Self::NativeV47
                | Self::NativeV48
                | Self::NativeV49
                | Self::NativeV50
                | Self::NativeV51
                | Self::NativeV52
                | Self::NativeV53
                | Self::NativeV54
                | Self::NativeV55
                | Self::NativeV56
                | Self::NativeV57
                | Self::NativeV58
                | Self::NativeV59
                | Self::NativeV60
                | Self::NativeV61
                | Self::NativeV62
                | Self::NativeV63
                | Self::NativeV64
                | Self::NativeV65
                | Self::NativeV66
                | Self::NativeV67
                | Self::NativeV68
                | Self::NativeV69
                | Self::NativeV70
                | Self::NativeV71
                | Self::NativeV72
                | Self::NativeV73
                | Self::NativeV74
                | Self::NativeV75
                | Self::NativeV76
                | Self::NativeV77
                | Self::NativeV78
                | Self::NativeV79
                | Self::NativeV80
                | Self::NativeV81
                | Self::NativeV82
        )
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WorkbenchV1 => "intersect.workbench.v1",
            Self::NativeV1 => "intersect.xtext.native.v1",
            Self::NativeV2 => "intersect.xtext.native.v2",
            Self::NativeV3 => "intersect.xtext.native.v3",
            Self::NativeV4 => "intersect.xtext.native.v4",
            Self::NativeV5 => "intersect.xtext.native.v5",
            Self::NativeV6 => "intersect.xtext.native.v6",
            Self::NativeV7 => "intersect.xtext.native.v7",
            Self::NativeV8 => "intersect.xtext.native.v8",
            Self::NativeV9 => "intersect.xtext.native.v9",
            Self::NativeV10 => "intersect.xtext.native.v10",
            Self::NativeV11 => "intersect.xtext.native.v11",
            Self::NativeV12 => "intersect.xtext.native.v12",
            Self::NativeV13 => "intersect.xtext.native.v13",
            Self::NativeV14 => "intersect.xtext.native.v14",
            Self::NativeV15 => "intersect.xtext.native.v15",
            Self::NativeV16 => "intersect.xtext.native.v16",
            Self::NativeV17 => "intersect.xtext.native.v17",
            Self::NativeV18 => "intersect.xtext.native.v18",
            Self::NativeV19 => "intersect.xtext.native.v19",
            Self::NativeV20 => "intersect.xtext.native.v20",
            Self::NativeV21 => "intersect.xtext.native.v21",
            Self::NativeV22 => "intersect.xtext.native.v22",
            Self::NativeV23 => "intersect.xtext.native.v23",
            Self::NativeV24 => "intersect.xtext.native.v24",
            Self::NativeV25 => "intersect.xtext.native.v25",
            Self::NativeV26 => "intersect.xtext.native.v26",
            Self::NativeV27 => "intersect.xtext.native.v27",
            Self::NativeV28 => "intersect.xtext.native.v28",
            Self::NativeV29 => "intersect.xtext.native.v29",
            Self::NativeV30 => "intersect.xtext.native.v30",
            Self::NativeV31 => "intersect.xtext.native.v31",
            Self::NativeV32 => "intersect.xtext.native.v32",
            Self::NativeV33 => "intersect.xtext.native.v33",
            Self::NativeV34 => "intersect.xtext.native.v34",
            Self::NativeV35 => "intersect.xtext.native.v35",
            Self::NativeV36 => "intersect.xtext.native.v36",
            Self::NativeV37 => "intersect.xtext.native.v37",
            Self::NativeV38 => "intersect.xtext.native.v38",
            Self::NativeV39 => "intersect.xtext.native.v39",
            Self::NativeV40 => "intersect.xtext.native.v40",
            Self::NativeV41 => "intersect.xtext.native.v41",
            Self::NativeV42 => "intersect.xtext.native.v42",
            Self::NativeV43 => "intersect.xtext.native.v43",
            Self::NativeV44 => "intersect.xtext.native.v44",
            Self::NativeV45 => "intersect.xtext.native.v45",
            Self::NativeV46 => "intersect.xtext.native.v46",
            Self::NativeV47 => "intersect.xtext.native.v47",
            Self::NativeV48 => "intersect.xtext.native.v48",
            Self::NativeV49 => "intersect.xtext.native.v49",
            Self::NativeV50 => "intersect.xtext.native.v50",
            Self::NativeV51 => "intersect.xtext.native.v51",
            Self::NativeV52 => "intersect.xtext.native.v52",
            Self::NativeV53 => "intersect.xtext.native.v53",
            Self::NativeV54 => "intersect.xtext.native.v54",
            Self::NativeV55 => "intersect.xtext.native.v55",
            Self::NativeV56 => "intersect.xtext.native.v56",
            Self::NativeV57 => "intersect.xtext.native.v57",
            Self::NativeV58 => "intersect.xtext.native.v58",
            Self::NativeV59 => "intersect.xtext.native.v59",
            Self::NativeV60 => "intersect.xtext.native.v60",
            Self::NativeV61 => "intersect.xtext.native.v61",
            Self::NativeV62 => "intersect.xtext.native.v62",
            Self::NativeV63 => "intersect.xtext.native.v63",
            Self::NativeV64 => "intersect.xtext.native.v64",
            Self::NativeV65 => "intersect.xtext.native.v65",
            Self::NativeV66 => "intersect.xtext.native.v66",
            Self::NativeV67 => "intersect.xtext.native.v67",
            Self::NativeV68 => "intersect.xtext.native.v68",
            Self::NativeV69 => "intersect.xtext.native.v69",
            Self::NativeV70 => "intersect.xtext.native.v70",
            Self::NativeV71 => "intersect.xtext.native.v71",
            Self::NativeV72 => "intersect.xtext.native.v72",
            Self::NativeV73 => "intersect.xtext.native.v73",
            Self::NativeV74 => "intersect.xtext.native.v74",
            Self::NativeV75 => "intersect.xtext.native.v75",
            Self::NativeV76 => "intersect.xtext.native.v76",
            Self::NativeV77 => "intersect.xtext.native.v77",
            Self::NativeV78 => "intersect.xtext.native.v78",
            Self::NativeV79 => "intersect.xtext.native.v79",
            Self::NativeV80 => "intersect.xtext.native.v80",
            Self::NativeV81 => "intersect.xtext.native.v81",
            Self::NativeV82 => "intersect.xtext.native.v82",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grammar {
    /// Call depth for the prediction program compiled from this grammar,
    /// when a guarded runtime admission asks for one; the compiled program
    /// carries it. Not part of the grammar's own data.
    #[serde(skip)]
    pub(crate) call_depth: Option<usize>,
    /// Grammar-analysis work grant for the compilation that built this grammar
    /// when no guarded runtime admission supplies one. Handwritten transient
    /// compiler context like `call_depth`; not part of the grammar's own data.
    #[serde(skip)]
    pub(crate) analysis_work_budget: GrammarAnalysisWorkBudget,
    /// Generator option for source-authoritative replay, like the profile.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) case_insensitive_keywords: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) parser_backtracking: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parser_lookahead: Option<u32>,
    /// Original parameterized declarations; named no-argument entries stay explicit.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub parameterized_rules: BTreeSet<String>,
    /// Effective final declarations; exact identities remain in declaration_sources.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub final_rules: BTreeSet<String>,
    /// Required executable contracts; serialization does not install providers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub computed_settings: Vec<intersect_model::definitions::setting::ComputedSettingContract>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) assignment_conversions: BTreeMap<String, AssignmentConversion>,
    pub profile: Profile,
    pub name: String,
    pub entry: String,
    pub rules: BTreeMap<String, Rule>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub terminals: BTreeMap<String, Terminal>,
    /// Explicit grammar-defined lexical policy; None preserves the inherited contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lexical_prediction: Option<LexerPrediction>,
    /// Token identities shared by parser keywords and literal terminal rules.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) keyword_aliases: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parser_prediction: Option<ParserPrediction>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub declaration_sources: BTreeMap<String, intersect_model::definitions::bundle::SourceSpan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminal_order: Vec<String>,
    /// Replaced declarations retain exact identities and count toward admission limits.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shadowed_declarations:
        BTreeMap<String, Vec<intersect_model::definitions::bundle::SourceSpan>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct AssignmentConversion {
    pub contract: intersect_model::definitions::conversion::ConversionContract,
    pub sources: Vec<Builtin>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Datatype {
    EString,
    EInt,
    EBoolean,
    EDouble,
    Enum,
    /// Explicit converted datatype; exact identity is retained independently.
    Nominal,
    /// NativeV81: one of the already-shared Ecore scalar codecs.
    Builtin(intersect_model::definitions::scalars::Builtin),
}

impl Datatype {
    pub(crate) fn is_builtin_character(self) -> bool {
        use intersect_model::definitions::scalars::Builtin;
        matches!(
            self,
            Self::Builtin(Builtin::EChar | Builtin::ECharacterObject)
        )
    }
}

/// Standard conversion selected by the authored name of a datatype parser rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandardDatatypeConverter {
    Identifier,
    QuotedString,
    Integer,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    /// Explicit contextual hidden terminals; None inherits the actual caller policy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Vec<String>>,
    /// Keyword spellings bound to exact imported enum literal identities.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub enum_literals: BTreeMap<String, intersect_model::definitions::enums::EnumValue>,
    /// Exact keyword bindings whose spelling is not a Unicode scalar string.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enum_unit_literals: Vec<(Vec<u16>, intersect_model::definitions::enums::EnumValue)>,
    /// Return type omitted in a profile that performs upstream-style inference.
    #[serde(default, skip_serializing_if = "is_false")]
    pub inferred_return: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub override_declared: bool,
    /// Rebuilt from qualified calls in authored Boolean parameter contexts.
    #[serde(skip)]
    pub specialized_entry: bool,
    /// Authored request to include this rule's object type in a resource index.
    #[serde(default, skip_serializing_if = "is_false")]
    pub exported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datatype: Option<Datatype>,
    /// Named conversion retained when parameter lowering renames this rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specialized_converter: Option<StandardDatatypeConverter>,
    /// Retained checked nominal return; observation alone is never provider authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nominal_return: Option<intersect_model::definitions::resources::DeclarationId>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fragment: bool,
    /// A caller-owned fragment with no declared return classifier.
    #[serde(default, skip_serializing_if = "is_false")]
    pub wildcard: bool,
    /// The fixed runtime key, when present. An empty key on a nominal rule
    /// leaves selection of a closed application to the assignment.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub class: String,
    pub body: Expr,
}
pub(crate) fn is_false(value: &bool) -> bool {
    !value
}
impl Rule {
    pub(crate) fn uses_destination_datatype(&self) -> bool {
        self.datatype == Some(Datatype::Nominal) && self.class.is_empty()
    }

    pub(crate) fn is_enum_declaration(&self) -> bool {
        !self.enum_literals.is_empty() || !self.enum_unit_literals.is_empty()
    }

    pub(crate) fn enum_values(
        &self,
    ) -> impl Iterator<Item = &intersect_model::definitions::enums::EnumValue> {
        self.enum_literals
            .values()
            .chain(self.enum_unit_literals.iter().map(|(_, value)| value))
    }
    pub(crate) fn is_authored_datatype_fragment(&self, profile: Profile, name: &str) -> bool {
        profile == Profile::NativeV82
            && self.fragment
            && self.datatype.is_some()
            && !unordered::generated(name)
    }

    pub fn has_current_actions(&self) -> bool {
        actions::has_capture(&self.body)
    }
    /// Rules whose alternatives construct or forward the current object lazily.
    pub(crate) fn uses_current_flow(&self, grammar: &Grammar) -> bool {
        self.has_current_actions()
            || (matches!(
                grammar.profile,
                Profile::NativeV35
                    | Profile::NativeV36
                    | Profile::NativeV37
                    | Profile::NativeV38
                    | Profile::NativeV39
                    | Profile::NativeV40
                    | Profile::NativeV41
                    | Profile::NativeV42
                    | Profile::NativeV43
                    | Profile::NativeV44
                    | Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) && !self.fragment
                && self.datatype.is_none()
                && !self.is_dispatch(grammar)
                && actions::has_unassigned_object_call(&self.body, grammar))
            || (matches!(
                grammar.profile,
                Profile::NativeV26
                    | Profile::NativeV27
                    | Profile::NativeV28
                    | Profile::NativeV29
                    | Profile::NativeV30
                    | Profile::NativeV31
                    | Profile::NativeV32
                    | Profile::NativeV33
                    | Profile::NativeV34
                    | Profile::NativeV35
                    | Profile::NativeV36
                    | Profile::NativeV37
                    | Profile::NativeV38
                    | Profile::NativeV39
                    | Profile::NativeV40
                    | Profile::NativeV41
                    | Profile::NativeV42
                    | Profile::NativeV43
                    | Profile::NativeV44
                    | Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) && actions::simple_count(&self.body) > 0
                && actions::leading(&self.body).is_none())
    }
    /// Construction class selected by an admitted leading simple action.
    /// Both assignment admission and execution use this same selection.
    pub fn construction_class(&self) -> &str {
        actions::leading(&self.body).unwrap_or(&self.class)
    }

    /// Pure unassigned parser dispatch, derived from the retained grammar body.
    /// Compilation separately checks target types, nullability and prediction.
    pub(crate) fn is_dispatch(&self, grammar: &Grammar) -> bool {
        !self.fragment && self.datatype.is_none() && dispatch_shape(&self.body, grammar)
    }
}
fn dispatch_shape(expr: &Expr, grammar: &Grammar) -> bool {
    if matches!(
        grammar.profile,
        Profile::NativeV25
            | Profile::NativeV26
            | Profile::NativeV27
            | Profile::NativeV28
            | Profile::NativeV29
            | Profile::NativeV30
            | Profile::NativeV31
            | Profile::NativeV32
            | Profile::NativeV33
            | Profile::NativeV34
            | Profile::NativeV35
            | Profile::NativeV36
            | Profile::NativeV37
            | Profile::NativeV38
            | Profile::NativeV39
            | Profile::NativeV40
            | Profile::NativeV41
            | Profile::NativeV42
            | Profile::NativeV43
            | Profile::NativeV44
            | Profile::NativeV45
            | Profile::NativeV46
            | Profile::NativeV47
            | Profile::NativeV48
            | Profile::NativeV49
            | Profile::NativeV50
            | Profile::NativeV51
            | Profile::NativeV52
            | Profile::NativeV53
            | Profile::NativeV54
            | Profile::NativeV55
            | Profile::NativeV56
            | Profile::NativeV57
            | Profile::NativeV58
            | Profile::NativeV59
            | Profile::NativeV60
            | Profile::NativeV61
            | Profile::NativeV62
            | Profile::NativeV63
            | Profile::NativeV64
            | Profile::NativeV65
            | Profile::NativeV66
            | Profile::NativeV67
            | Profile::NativeV68
            | Profile::NativeV69
            | Profile::NativeV70
            | Profile::NativeV71
            | Profile::NativeV72
            | Profile::NativeV73
            | Profile::NativeV74
            | Profile::NativeV75
            | Profile::NativeV76
            | Profile::NativeV77
            | Profile::NativeV78
            | Profile::NativeV79
            | Profile::NativeV80
            | Profile::NativeV81
            | Profile::NativeV82
    ) {
        return forwarding_count(expr, grammar) == Some(1);
    }
    if expr.cardinality != '1' {
        return false;
    }
    match &expr.kind {
        Kind::SyntacticPredicate(value) => dispatch_shape(value, grammar),
        Kind::Call(name) => grammar
            .rules
            .get(name)
            .is_some_and(|rule| !rule.fragment && rule.datatype.is_none()),
        Kind::Sequence(items) => items.len() == 1 && dispatch_shape(&items[0], grammar),
        Kind::Alternative(items) => {
            !items.is_empty() && items.iter().all(|item| dispatch_shape(item, grammar))
        }
        _ => false,
    }
}
// Exactly one object-producing call on every path; surrounding keywords do
// not create an owner. Optional/repeated forwarding and writes remain excluded.
fn forwarding_count(expr: &Expr, grammar: &Grammar) -> Option<usize> {
    if expr.cardinality != '1' {
        return None;
    }
    match &expr.kind {
        Kind::SyntacticPredicate(value) => forwarding_count(value, grammar),
        Kind::Literal(_) | Kind::UnitLiteral(_) => Some(0),
        Kind::Call(name)
            if grammar.profile == Profile::NativeV82
                && is_unassigned_scalar_call(name, grammar) =>
        {
            Some(0)
        }
        Kind::Call(name) => grammar
            .rules
            .get(name)
            .filter(|rule| !rule.fragment && rule.datatype.is_none())
            .map(|_| 1),
        Kind::Sequence(items) => {
            let mut count = 0;
            for item in items {
                count += forwarding_count(item, grammar)?;
                if count > 1 {
                    return None;
                }
            }
            Some(count)
        }
        Kind::Alternative(items) => {
            let count = forwarding_count(items.first()?, grammar)?;
            items
                .iter()
                .all(|item| forwarding_count(item, grammar) == Some(count))
                .then_some(count)
        }
        _ => None,
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Expr {
    /// Exact original parser input bytes for this lowered expression. Source
    /// identity comes from its retained declaration, including generated sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_range: Option<std::ops::Range<usize>>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub first_set_predicated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prediction_path: Option<String>,
    pub kind: Kind,
    pub cardinality: char,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Kind {
    /// Explicit simple action, bound to the exact imported schema class key.
    Action(String),
    /// Construct a new current object and capture the previous current value.
    Capture {
        class: String,
        feature: String,
        many: bool,
    },
    Literal(String),
    /// A parser keyword whose UTF-16 spelling includes an isolated unit.
    UnitLiteral(Vec<u16>),
    Call(String),
    Reference(String),
    KeywordReference {
        target: String,
        text: String,
    },
    UnitKeywordReference {
        target: String,
        units: Vec<u16>,
    },
    ScalarReference {
        target: String,
        rule: String,
    },
    Assign {
        feature: String,
        many: bool,
        value: Box<Expr>,
    },
    /// Presence of a matched keyword sets a single Boolean attribute to true.
    BooleanAssign {
        feature: String,
        value: Box<Expr>,
    },
    Sequence(Vec<Expr>),
    Alternative(Vec<Expr>),
    /// Authored `=>` operand boundary. Cardinality belongs to the outer Expr.
    /// Prediction probes this one shared operand graph; normal parsing consumes
    /// the same operand exactly once after the enclosing decision commits.
    SyntacticPredicate(Box<Expr>),
}
#[derive(Clone, Debug)]
pub struct Token<T = String> {
    pub text: T,
    pub start: usize,
    pub end: usize,
    pub quoted: bool,
    /// Selected alternative in the grammar-owned prediction program, when present.
    pub lexical_alternative: Option<usize>,
}

pub fn lex(source: &str) -> Result<Vec<Token>, (usize, String)> {
    lex_with_limit(source, Some(50_000))
}

/// Shared lexer with a caller-selected token ceiling; `None` disables the ceiling.
/// Definition compilation continues to use the bounded `lex` entry point.
pub fn lex_with_limit(
    source: &str,
    token_limit: Option<usize>,
) -> Result<Vec<Token>, (usize, String)> {
    lex_borrowed(source, token_limit).map(|tokens| {
        tokens
            .into_iter()
            .map(|t| Token {
                text: t.text.into_owned(),
                start: t.start,
                end: t.end,
                quoted: t.quoted,
                lexical_alternative: t.lexical_alternative,
            })
            .collect()
    })
}

/// Source-backed tokens; only escaped strings allocate decoded text.
/// The owning lexer is a compatibility adapter over this implementation.
pub fn lex_borrowed(
    source: &str,
    token_limit: Option<usize>,
) -> Result<Vec<Token<Cow<'_, str>>>, (usize, String)> {
    lex_borrowed_with_keywords(source, token_limit, None)
}

/// Shared lexer with optional native punctuation matching. Definition and legacy
/// consumers pass no keyword matcher and retain their existing lexical contract.
pub fn lex_borrowed_with_keywords<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    keywords: Option<&PunctuationKeywords>,
) -> Result<Vec<Token<Cow<'a, str>>>, (usize, String)> {
    lex_borrowed_with_terminals(source, token_limit, keywords, None)
}

/// Model lexer with admitted native terminal programs. Existing consumers pass
/// no programs and retain the exact inherited lexer contract.
pub fn lex_borrowed_with_terminals<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    keywords: Option<&PunctuationKeywords>,
    terminals: Option<&BTreeMap<String, Terminal>>,
) -> Result<Vec<Token<Cow<'a, str>>>, (usize, String)> {
    lex_borrowed_with_policy(source, token_limit, keywords, terminals, None)
}

/// One scanner for inherited and explicit grammar-defined lexical policies.
fn lex_borrowed_with_policy<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    keywords: Option<&PunctuationKeywords>,
    terminals: Option<&BTreeMap<String, Terminal>>,
    hidden: Option<&[String]>,
) -> Result<Vec<Token<Cow<'a, str>>>, (usize, String)> {
    lex_borrowed_with_prediction(
        source,
        token_limit,
        keywords,
        terminals,
        hidden,
        None,
        &mut None,
    )
}

/// Shared scanner with grammar-generated prediction and the caller's remaining
/// execution budget. The selected alternative stays attached to each token.
pub fn lex_borrowed_with_prediction<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    keywords: Option<&PunctuationKeywords>,
    terminals: Option<&BTreeMap<String, Terminal>>,
    hidden: Option<&[String]>,
    prediction: Option<&LexerPrediction>,
    work: &mut Option<usize>,
) -> Result<Vec<Token<Cow<'a, str>>>, (usize, String)> {
    scan(
        source,
        token_limit,
        LexicalPolicy {
            keywords,
            terminals,
            hidden,
            prediction,
            syntax: false,
            native_v82: false,
        },
        None,
        work,
    )
    .map(|scanned| scanned.tokens)
}

pub(crate) type LexicalDiagnostic = (std::ops::Range<usize>, String);

pub(crate) fn lex_borrowed_for_grammar<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    keywords: Option<&PunctuationKeywords>,
    grammar: &Grammar,
    diagnostics: &mut Vec<LexicalDiagnostic>,
    work: &mut Option<usize>,
) -> Result<Vec<Token<Cow<'a, str>>>, LexicalDiagnostic> {
    scan(
        source,
        token_limit,
        LexicalPolicy {
            keywords,
            terminals: Some(&grammar.terminals),
            hidden: if grammar.profile.has_scoped_hidden_tokens() {
                Some(&[])
            } else {
                grammar.hidden.as_deref()
            },
            prediction: grammar.lexical_prediction.as_ref(),
            syntax: false,
            native_v82: grammar.profile == Profile::NativeV82,
        },
        Some(diagnostics),
        work,
    )
    .map_err(|(at, error)| (at..at + 1, error))
    .map(|scanned| scanned.tokens)
}

/// Scan-local outcomes of unbudgeted lexeme selections, keyed by the exact
/// ASCII source prefix that alone determined them. Prediction and terminal
/// recognition read their input left to right and are functions of what they
/// read, so the same prefix elsewhere selects the same alternative and end.
#[derive(Default)]
struct LexemeMemo {
    by_first: BTreeMap<u8, Vec<MemoizedLexeme>>,
}
struct MemoizedLexeme {
    prefix: Box<[u8]>,
    alternative: usize,
    length: usize,
    hits: usize,
}
impl LexemeMemo {
    const MAX_PREFIX: usize = 24;
    const MAX_PER_FIRST: usize = 16;
    fn get(&mut self, rest: &[u8]) -> Option<(usize, usize)> {
        let known = self.by_first.get_mut(rest.first()?)?;
        let found = known
            .iter_mut()
            .find(|lexeme| rest.starts_with(&lexeme.prefix))?;
        found.hits = found.hits.saturating_add(1);
        Some((found.alternative, found.length))
    }
    fn insert(&mut self, prefix: &[u8], alternative: usize, length: usize) {
        let Some(first) = prefix.first() else {
            return;
        };
        if prefix.len() > Self::MAX_PREFIX || length == 0 || length > prefix.len() {
            return;
        }
        let known = self.by_first.entry(*first).or_default();
        let lexeme = MemoizedLexeme {
            prefix: prefix.into(),
            alternative,
            length,
            hits: 0,
        };
        if known.len() < Self::MAX_PER_FIRST {
            known.push(lexeme);
        } else if let Some(unused) = known.iter_mut().rev().find(|known| known.hits == 0) {
            // Keep outcomes that recur; unique spellings give way.
            *unused = lexeme;
        }
    }
}

enum PredictedLexeme {
    Matched {
        index: usize,
        length: usize,
    },
    Rejected {
        length: usize,
        failure: TerminalFailure,
    },
}

#[allow(clippy::type_complexity)] // Shares the document lexer's token and failure result shape.
fn match_keyword_units(
    prediction: &LexerPrediction,
    mut input: impl Iterator<Item = u16>,
    keyword: impl Iterator<Item = u16> + Clone,
    index: usize,
) -> (
    Option<usize>,
    usize,
    Option<(terminals::TerminalFailure, Option<usize>)>,
) {
    for (offset, expected) in keyword.clone().enumerate() {
        let actual = input.next();
        let (lower, upper) = prediction.keyword_unit_variants(expected);
        if !matches!(actual, Some(unit) if unit == lower || unit == upper) {
            return (
                None,
                offset + usize::from(actual.is_some()),
                Some((
                    terminals::TerminalFailure {
                        utf16_offset: offset,
                        expected: (lower == upper).then_some(lower),
                        expected_set: (lower != upper).then_some(LexicalExpectedSet::Alternatives),
                        expected_eof: false,
                        early_exit: false,
                        actual,
                    },
                    Some(index),
                )),
            );
        }
    }
    (Some(index), keyword.count(), None)
}

fn predicted_lexeme<'program>(
    input: &str,
    terminals: Option<&'program BTreeMap<String, Terminal>>,
    initial: &mut lexer_prediction::ReusableLexicalInitial<'_>,
    terminal_initials: &terminals::ReusableTerminalPredictions<'program>,
    memo: &mut LexemeMemo,
    work: &mut Option<usize>,
    compact_diagnostics: bool,
) -> Result<PredictedLexeme, String> {
    let prediction = initial.program();
    // A step budget must receive every canonical debit.
    let memoizable = work.is_none();
    if memoizable && let Some((index, length)) = memo.get(input.as_bytes()) {
        return Ok(PredictedLexeme::Matched { index, length });
    }
    let (selected, predicted) = initial.predict_document_observed(input, work)?;
    let index = match selected {
        lexer_prediction::LexicalDecision::Selected(index) => index,
        lexer_prediction::LexicalDecision::Unselected {
            utf16_lookahead,
            unit,
        } if compact_diagnostics => {
            return Ok(PredictedLexeme::Rejected {
                length: input.chars().next().map_or(0, char::len_utf8),
                failure: TerminalFailure {
                    utf16_offset: utf16_lookahead,
                    actual: unit,
                    expected: None,
                    expected_set: None,
                    expected_eof: false,
                    early_exit: false,
                },
            });
        }
        lexer_prediction::LexicalDecision::Unselected { .. } => {
            return Err("No viable lexical alternative".into());
        }
    };
    let (length, matched) = match prediction.alternative(index)? {
        LexicalAlternative::Terminal(name) => {
            let terminal = terminals
                .and_then(|v| v.get(name))
                .ok_or("Missing predicted terminal")?;
            let (length, observed) =
                match terminal.match_len_reusing_observed(input, terminal_initials, work) {
                    Ok(matched) => matched,
                    Err(error) => {
                        // Observe the committed failure with the remaining allowance.
                        if compact_diagnostics
                            && (error.starts_with("Incomplete or invalid terminal ")
                                || error == "No viable lexical alternative")
                            && let Ok(terminals::DocumentMatch::Failed {
                                consumed_bytes,
                                failure,
                            }) = terminal.match_document(input, work)
                        {
                            return Ok(PredictedLexeme::Rejected {
                                length: consumed_bytes,
                                failure,
                            });
                        }
                        return Err(error);
                    }
                };
            if length == 0 {
                return Err("Terminal matched without consuming input".into());
            }
            (length, observed)
        }
        LexicalAlternative::Keyword(text) => match prediction.keyword_prefix_bytes(input, text) {
            Some(length) => (length, Some(length)),
            None if compact_diagnostics => {
                let (_, consumed, failure) = match_keyword_units(
                    prediction,
                    input.encode_utf16(),
                    text.encode_utf16(),
                    index,
                );
                let (failure, _) = failure.ok_or("Keyword byte and unit matches disagree")?;
                let mut remaining = consumed;
                let mut length = 0;
                for ch in input.chars() {
                    if remaining == 0 {
                        break;
                    }
                    remaining = remaining.saturating_sub(ch.len_utf16());
                    length += ch.len_utf8();
                }
                return Ok(PredictedLexeme::Rejected { length, failure });
            }
            None => return Err(format!("Expected keyword {text}")),
        },
        LexicalAlternative::UnitKeyword(_) => {
            return Err("A UTF-16 keyword requires code-unit input".into());
        }
    };
    if memoizable && let (Some(predicted), Some(matched)) = (predicted, matched) {
        let observed = predicted.max(matched).max(length);
        if let Some(prefix) = input.as_bytes().get(..observed)
            && prefix.is_ascii()
        {
            memo.insert(prefix, index, length);
        }
    }
    Ok(PredictedLexeme::Matched { index, length })
}
#[derive(Debug, Serialize)]
pub struct LexicalIssue {
    pub token: usize,
    pub utf16_start: usize,
    pub utf16_end: usize,
    pub utf16_lookahead: usize,
    pub unit: Option<u16>,
    pub expected: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_set: Option<LexicalExpectedSet>,
    #[serde(skip_serializing_if = "is_false")]
    pub expected_eof: bool,
    pub selected_alternative: Option<usize>,
    #[serde(skip_serializing_if = "is_false")]
    pub early_exit: bool,
}
impl LexicalIssue {
    pub(crate) fn failure(&self) -> TerminalFailure {
        TerminalFailure {
            utf16_offset: self.utf16_lookahead,
            actual: self.unit,
            expected: self.expected,
            expected_set: self.expected_set,
            expected_eof: self.expected_eof,
            early_exit: self.early_exit,
        }
    }
}
#[derive(Debug, Serialize)]
pub struct DocumentTokenRange {
    pub utf16_start: usize,
    pub utf16_end: usize,
    pub utf8: Option<std::ops::Range<usize>>,
}
/// Same lexical predictor and committed terminal recognizer over the actual
/// source units. Interior scalar boundaries remain source-unit observations.
#[allow(clippy::type_complexity)]
pub(crate) fn lex_document<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    terminals: &BTreeMap<String, Terminal>,
    prediction: &LexerPrediction,
    paid_initial: bool,
    compact_diagnostics: Option<&mut Vec<LexicalDiagnostic>>,
    work: &mut Option<usize>,
) -> Result<
    (
        Vec<Token<Cow<'a, str>>>,
        Vec<LexicalIssue>,
        Vec<DocumentTokenRange>,
    ),
    (usize, String),
> {
    lex_document_mode::<false, false>(
        source,
        token_limit,
        terminals,
        prediction,
        None,
        DocumentLexicalPolicy {
            paid_initial,
            compact_diagnostics,
        },
        work,
    )
}

#[allow(clippy::type_complexity)]
pub(crate) fn lex_document_lowercase<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    terminals: &BTreeMap<String, Terminal>,
    prediction: &LexerPrediction,
    paid_initial: bool,
    compact_diagnostics: Option<&mut Vec<LexicalDiagnostic>>,
    work: &mut Option<usize>,
) -> Result<
    (
        Vec<Token<Cow<'a, str>>>,
        Vec<LexicalIssue>,
        Vec<DocumentTokenRange>,
    ),
    (usize, String),
> {
    lex_document_mode::<false, true>(
        source,
        token_limit,
        terminals,
        prediction,
        None,
        DocumentLexicalPolicy {
            paid_initial,
            compact_diagnostics,
        },
        work,
    )
}

/// Same lexical/document worker, using explicitly paid immutable first facts.
#[allow(clippy::type_complexity)]
pub(crate) fn lex_document_with_prepared_initial<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    terminals: &BTreeMap<String, Terminal>,
    prediction: &LexerPrediction,
    prepared: &PreparedLexicalInitial<'_>,
    compact_diagnostics: Option<&mut Vec<LexicalDiagnostic>>,
    work: &mut Option<usize>,
) -> Result<
    (
        Vec<Token<Cow<'a, str>>>,
        Vec<LexicalIssue>,
        Vec<DocumentTokenRange>,
    ),
    (usize, String),
> {
    prepared
        .check(prediction, work)
        .map_err(|error| (0, error))?;
    prepared
        .check_terminals(terminals, work)
        .map_err(|error| (0, error))?;
    lex_document_mode::<true, false>(
        source,
        token_limit,
        terminals,
        prediction,
        Some(prepared),
        DocumentLexicalPolicy {
            paid_initial: false,
            compact_diagnostics,
        },
        work,
    )
}

struct DocumentLexicalPolicy<'a> {
    paid_initial: bool,
    compact_diagnostics: Option<&'a mut Vec<LexicalDiagnostic>>,
}

#[allow(clippy::type_complexity)]
fn lex_document_mode<'a, const PREPARED: bool, const LOWERCASE: bool>(
    source: &'a str,
    token_limit: Option<usize>,
    terminals: &BTreeMap<String, Terminal>,
    prediction: &LexerPrediction,
    prepared: Option<&PreparedLexicalInitial<'_>>,
    mut policy: DocumentLexicalPolicy<'_>,
    work: &mut Option<usize>,
) -> Result<
    (
        Vec<Token<Cow<'a, str>>>,
        Vec<LexicalIssue>,
        Vec<DocumentTokenRange>,
    ),
    (usize, String),
> {
    let mut tokens = Vec::new();
    let mut issues = Vec::new();
    let mut ranges = Vec::new();
    let mut input = source.encode_utf16();
    let mut initial = policy
        .paid_initial
        .then(|| lexer_prediction::ReusableLexicalInitial::with_paid_initial(prediction));
    let mut unit_at = 0usize;
    let mut byte_at = 0usize;
    let mut interior = false;
    let mut token_count = 0;
    while input.clone().next().is_some() {
        if token_limit.is_some_and(|limit| token_count >= limit) {
            return Err((byte_at, "Token budget exceeded".into()));
        }
        token_count += 1;
        let lookahead = || {
            input.clone().map(|unit| {
                if LOWERCASE {
                    char::from_u32(u32::from(unit))
                        .and_then(|ch| ch.to_lowercase().next())
                        .and_then(|ch| u16::try_from(u32::from(ch)).ok())
                        .unwrap_or(unit)
                } else {
                    unit
                }
            })
        };
        let decision = if PREPARED {
            prediction.predict_document_units_with_prepared_initial(
                lookahead(),
                prepared.ok_or_else(|| {
                    (byte_at, "Missing prepared lexical document frontier".into())
                })?,
                work,
            )
        } else if let Some(initial) = &mut initial {
            initial.predict_units(lookahead(), work, false)
        } else {
            prediction.predict_document_units(lookahead(), work)
        }
        .map_err(|e| (byte_at, e))?;
        let (index, consumed, failure) = match decision {
            lexer_prediction::LexicalDecision::Selected(index) => {
                match prediction.alternative(index).map_err(|e| (byte_at, e))? {
                    LexicalAlternative::Keyword(text) => {
                        match_keyword_units(prediction, lookahead(), text.encode_utf16(), index)
                    }
                    LexicalAlternative::UnitKeyword(units) => {
                        match_keyword_units(prediction, lookahead(), units.iter().copied(), index)
                    }
                    LexicalAlternative::Terminal(name) => match terminals
                        .get(name)
                        .ok_or_else(|| (byte_at, "Missing predicted terminal".into()))?
                        .match_document_units_prepared(
                            lookahead(),
                            if PREPARED {
                                prepared.and_then(PreparedLexicalInitial::terminal_registry)
                            } else {
                                None
                            },
                            work,
                        )
                        .map_err(|e| (byte_at, e))?
                    {
                        terminals::DocumentUnitMatch::Matched(0) => (
                            None,
                            1,
                            Some((
                                terminals::TerminalFailure {
                                    utf16_offset: 0,
                                    expected: None,
                                    expected_set: None,
                                    expected_eof: false,
                                    early_exit: false,
                                    actual: lookahead().next(),
                                },
                                Some(index),
                            )),
                        ),
                        terminals::DocumentUnitMatch::Matched(end) => (Some(index), end, None),
                        terminals::DocumentUnitMatch::Failed {
                            consumed_units,
                            failure,
                        } => (None, consumed_units, Some((failure, Some(index)))),
                    },
                }
            }
            lexer_prediction::LexicalDecision::Unselected {
                utf16_lookahead,
                unit,
            } => (
                None,
                1,
                Some((
                    terminals::TerminalFailure {
                        utf16_offset: utf16_lookahead,
                        expected: None,
                        expected_set: None,
                        expected_eof: false,
                        early_exit: false,
                        actual: unit,
                    },
                    None,
                )),
            ),
        };
        if consumed == 0 {
            return Err((byte_at, "Non-consuming document lexical record".into()));
        }
        let unit_start = unit_at;
        let byte_start = byte_at;
        let start_interior = interior;
        let source_units = input.clone().take(consumed);
        for _ in 0..consumed {
            input.next().ok_or_else(|| {
                (
                    byte_at,
                    "Document lexical result escapes source units".into(),
                )
            })?;
            let ch = source
                .get(byte_at..)
                .and_then(|s| s.chars().next())
                .ok_or_else(|| (byte_at, "Missing original source scalar".into()))?;
            if interior {
                byte_at += ch.len_utf8();
                interior = false
            } else if ch.len_utf16() == 2 {
                interior = true
            } else {
                byte_at += ch.len_utf8()
            }
            unit_at = unit_at
                .checked_add(1)
                .ok_or_else(|| (byte_at, "Document source position overflow".into()))?;
        }
        let end_cover = if interior {
            byte_at
                + source[byte_at..]
                    .chars()
                    .next()
                    .ok_or_else(|| (byte_at, "Missing interior scalar".into()))?
                    .len_utf8()
        } else {
            byte_at
        };
        if let Some((failure, _)) = failure
            && let Some(diagnostics) = policy.compact_diagnostics.as_deref_mut()
        {
            diagnostics.push((
                byte_start..end_cover,
                crate::document::lexical_message(failure, true).0,
            ));
            continue;
        }
        let exact_bytes = (!start_interior && !interior).then_some(byte_start..byte_at);
        let text = if let Some(range) = &exact_bytes {
            Cow::Borrowed(&source[range.clone()])
        } else {
            // Display only. The exact units are retained by the source range;
            // this escaped rendering cannot authorize a scalar semantic value.
            Cow::Owned(
                source_units
                    .map(|u| format!("\\u{u:04X}"))
                    .collect::<String>(),
            )
        };
        if let Some((failure, selected_alternative)) = failure {
            issues.push(LexicalIssue {
                token: tokens.len(),
                utf16_start: unit_start,
                utf16_end: unit_at,
                utf16_lookahead: failure.utf16_offset,
                unit: failure.actual,
                expected: failure.expected,
                expected_set: failure.expected_set,
                expected_eof: failure.expected_eof,
                selected_alternative,
                early_exit: failure.early_exit,
            });
        }
        tokens.push(Token {
            text,
            start: byte_start,
            end: end_cover,
            quoted: false,
            lexical_alternative: index,
        });
        ranges.push(DocumentTokenRange {
            utf16_start: unit_start,
            utf16_end: unit_at,
            utf8: exact_bytes,
        });
    }
    Ok((tokens, issues, ranges))
}

struct Scanned<'a> {
    tokens: Vec<Token<Cow<'a, str>>>,
    strings: BTreeMap<usize, Vec<u16>>,
    trailing_syntax_trivia: Option<(usize, usize)>,
}
struct SyntaxTokens {
    tokens: Vec<Token>,
    strings: BTreeMap<usize, Vec<u16>>,
    final_syntax_token: Option<(usize, usize)>,
}
/// Decoded grammar and legacy lexer strings.
enum DecodedString {
    Scalar(String),
    Units(Vec<u16>),
}
impl DecodedString {
    fn push_str(&mut self, text: &str) {
        match self {
            Self::Scalar(s) => s.push_str(text),
            Self::Units(s) => s.extend(text.encode_utf16()),
        }
    }
    fn push(&mut self, value: char) {
        match self {
            Self::Scalar(s) => s.push(value),
            Self::Units(s) => {
                let mut units = [0; 2];
                s.extend_from_slice(value.encode_utf16(&mut units));
            }
        }
    }
}

struct LexicalPolicy<'a> {
    keywords: Option<&'a PunctuationKeywords>,
    terminals: Option<&'a BTreeMap<String, Terminal>>,
    hidden: Option<&'a [String]>,
    prediction: Option<&'a LexerPrediction>,
    syntax: bool,
    native_v82: bool,
}

/// Definition syntax uses the pinned STRING escapes and ASCII hidden whitespace.
/// Legacy/model callers keep their explicit existing lexical policy.
fn lex_syntax(source: &str) -> Result<SyntaxTokens, (usize, String)> {
    scan(
        source,
        Some(50_000),
        LexicalPolicy {
            keywords: None,
            terminals: None,
            hidden: None,
            prediction: None,
            syntax: true,
            native_v82: false,
        },
        None,
        &mut None,
    )
    .map(|scanned| {
        let final_syntax_token = scanned.trailing_syntax_trivia.or_else(|| {
            let (last, earlier) = scanned.tokens.split_last()?;
            let start = earlier.last().map_or(last.start, |previous| {
                if !previous.quoted && previous.text == "^" && previous.end == last.start {
                    previous.start
                } else {
                    last.start
                }
            });
            Some((start, last.end))
        });
        SyntaxTokens {
            final_syntax_token,
            strings: scanned.strings,
            tokens: scanned
                .tokens
                .into_iter()
                .map(|t| Token {
                    text: t.text.into_owned(),
                    start: t.start,
                    end: t.end,
                    quoted: t.quoted,
                    lexical_alternative: t.lexical_alternative,
                })
                .collect(),
        }
    })
}

/// Compatibility bridge: validate the complete syntax tree, then feed decoded
/// tokens to the existing bounded semantic compiler. Syntax import never enables
/// an unimplemented runtime construct. Older profiles retain their frozen lexer.
fn definition_tokens(
    source: &str,
    profile: Profile,
    declarations: usize,
    inherited: Option<&Grammar>,
) -> Result<SyntaxTokens, Diagnostic> {
    let error = |(at, message)| Diagnostic::new("xtext", at, at + 1, message);
    if !profile.has_validated_syntax() {
        return Ok(SyntaxTokens {
            tokens: lex(source).map_err(error)?,
            strings: BTreeMap::new(),
            final_syntax_token: None,
        });
    }
    let input = intersect_model::definitions::bundle::DefinitionSource::new(
        "xtext",
        intersect_model::definitions::bundle::SourceKind::Xtext,
        source,
    );
    let syntax = syntax::parse(
        &input,
        SourceLimits {
            source_bytes: source.len(),
            declarations,
        },
    )?;
    if profile == Profile::NativeV82 {
        syntax.validate_parent_count()?;
        syntax.validate_rule_names(inherited.into_iter().flat_map(|grammar| {
            grammar
                .rules
                .keys()
                .chain(grammar.terminals.keys())
                .map(String::as_str)
        }))?;
        if let Some(error) = syntax.parser_annotation_diagnostics().into_iter().next() {
            return Err(error);
        }
        if (inherited.is_some() || syntax.parents.is_empty())
            && let Some(error) = syntax
                .override_annotation_diagnostics(
                    |name| {
                        inherited.is_some_and(|grammar| {
                            grammar.rules.contains_key(name) || grammar.terminals.contains_key(name)
                        })
                    },
                    !syntax.parents.is_empty(),
                )
                .into_iter()
                .next()
        {
            return Err(error);
        }
    }
    let mut scanned = lex_syntax(source).map_err(error)?;
    let mut quoted_units = BTreeMap::new();
    for token in &mut scanned.tokens {
        if token.quoted {
            let units = scanned.strings.remove(&token.start).ok_or_else(|| {
                Diagnostic::new(
                    "xtext",
                    token.start,
                    token.end,
                    "Missing syntax string value",
                )
            })?;
            if let Ok(text) = String::from_utf16(&units) {
                token.text = text;
                continue;
            }
            let rule = syntax.rules.partition_point(|rule| rule.end <= token.start);
            if profile == Profile::NativeV82
                && syntax.rules.get(rule).is_some_and(|rule| {
                    matches!(
                        rule.value.kind,
                        syntax::RuleKind::Terminal
                            | syntax::RuleKind::TerminalFragment
                            | syntax::RuleKind::Parser
                            | syntax::RuleKind::Fragment
                            | syntax::RuleKind::Enum
                    ) && rule.value.body.start <= token.start
                        && token.end <= rule.value.body.end
                })
            {
                quoted_units.insert(token.start, units);
            } else {
                return Err(Diagnostic::new(
                    "xtext",
                    token.start,
                    token.end,
                    "Executable grammar strings cannot contain unpaired UTF-16 surrogates",
                ));
            }
        }
    }
    Ok(SyntaxTokens {
        tokens: scanned.tokens,
        strings: quoted_units,
        final_syntax_token: scanned.final_syntax_token,
    })
}

fn unicode_escape(
    iter: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    at: usize,
) -> Result<(u16, usize), (usize, String)> {
    let mut value = 0u16;
    let mut end = at;
    for _ in 0..4 {
        let (i, c) = iter
            .next()
            .ok_or((at, "Incomplete Unicode escape".into()))?;
        value = value * 16 + c.to_digit(16).ok_or((i, "Invalid Unicode escape".into()))? as u16;
        end = i + c.len_utf8();
    }
    Ok((value, end))
}

fn quoted_escape(escaped: char, syntax: bool) -> Option<char> {
    Some(match escaped {
        'b' if syntax => '\u{0008}',
        'f' if syntax => '\u{000c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        '\\' => '\\',
        '\'' => '\'',
        '"' => '"',
        _ => return None,
    })
}

// The grammar lexer stops at the first unescaped delimiter.
fn scan_quoted(
    source: &str,
    iter: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    start: usize,
    quote: char,
    syntax: bool,
) -> Result<(usize, Option<DecodedString>), (usize, String)> {
    let mut decoded = syntax.then(|| DecodedString::Units(Vec::new()));
    let mut segment = start + quote.len_utf8();
    while let Some((i, c)) = iter.next() {
        if c == quote {
            if let Some(text) = &mut decoded {
                text.push_str(&source[segment..i]);
            }
            return Ok((i + c.len_utf8(), decoded));
        }
        if c != '\\' {
            continue;
        }
        let (j, escaped) = iter.next().ok_or((i, "Incomplete escape".into()))?;
        let text = decoded.get_or_insert_with(|| DecodedString::Scalar(String::new()));
        text.push_str(&source[segment..i]);
        segment = j + escaped.len_utf8();
        if syntax && escaped == 'u' {
            let (value, end) = unicode_escape(iter, j)?;
            if let DecodedString::Units(units) = text {
                units.push(value);
            }
            segment = end;
            continue;
        }
        text.push(quoted_escape(escaped, syntax).ok_or((j, "Unsupported escape".into()))?);
    }
    Err((start, "Unclosed string".into()))
}

fn scan<'a>(
    source: &'a str,
    token_limit: Option<usize>,
    policy: LexicalPolicy<'_>,
    mut compact_diagnostics: Option<&mut Vec<LexicalDiagnostic>>,
    work: &mut Option<usize>,
) -> Result<Scanned<'a>, (usize, String)> {
    let LexicalPolicy {
        keywords,
        terminals,
        hidden,
        prediction,
        syntax,
        native_v82,
    } = policy;
    // Bounded first allocation: large sources otherwise regrow and copy the
    // token vector many times. The token ceiling still decides admission.
    let mut tokens = Vec::with_capacity(
        (source.len() / 4)
            .min(1 << 20)
            .min(token_limit.map_or(usize::MAX, |limit| limit.saturating_add(1))),
    );
    let mut strings = BTreeMap::new();
    let mut trailing_syntax_trivia = None;
    let mut iter = source.char_indices().peekable();
    let mut initial = prediction.map(|program| {
        if native_v82 {
            lexer_prediction::ReusableLexicalInitial::with_paid_initial(program)
        } else {
            lexer_prediction::ReusableLexicalInitial::new(program)
        }
    });
    let terminal_initials = terminals::ReusableTerminalPredictions::default();
    let mut lexemes = LexemeMemo::default();
    let mut token_count = 0;
    let identifier_part = |ch: char| {
        ch == '_'
            || if syntax {
                ch.is_ascii_alphanumeric()
            } else {
                ch.is_alphanumeric()
            }
    };
    let syntax_whitespace = |ch| matches!(ch, ' ' | '\t' | '\r' | '\n');
    while let Some((start, ch)) = iter.next() {
        if hidden.is_none()
            && if syntax {
                syntax_whitespace(ch)
            } else {
                ch.is_whitespace()
            }
        {
            if syntax {
                while iter.next_if(|(_, ch)| syntax_whitespace(*ch)).is_some() {}
                let end = iter.peek().map_or(source.len(), |&(offset, _)| offset);
                trailing_syntax_trivia = Some((start, end));
            }
            continue;
        }
        if hidden.is_none() && ch == '/' && iter.peek().is_some_and(|(_, c)| *c == '/') {
            while let Some((offset, c)) = iter.next() {
                if c == '\n' {
                    break;
                }
                if syntax && c == '\r' {
                    if !matches!(iter.next(), Some((_, '\n'))) {
                        return Err((
                            offset,
                            "Syntax line-comment CR must be followed by LF".into(),
                        ));
                    }
                    break;
                }
            }
            if syntax {
                let end = iter.peek().map_or(source.len(), |&(offset, _)| offset);
                trailing_syntax_trivia = Some((start, end));
            }
            continue;
        }
        if hidden.is_none() && ch == '/' && iter.peek().is_some_and(|(_, c)| *c == '*') {
            iter.next();
            let mut closed = false;
            while let Some((_, c)) = iter.next() {
                if c == '*' && iter.peek().is_some_and(|(_, n)| *n == '/') {
                    iter.next();
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err((start, "Unclosed comment".into()));
            }
            if syntax {
                let end = iter.peek().map_or(source.len(), |&(offset, _)| offset);
                trailing_syntax_trivia = Some((start, end));
            }
            continue;
        }
        let mut decoded: Option<DecodedString> = None;
        let mut end = start + ch.len_utf8();
        let quoted = hidden.is_none() && (ch == '\'' || ch == '"');
        let mut predicted_end = None;
        let predicted = if let Some(initial) = &mut initial {
            let prediction = initial.program();
            let lexeme = predicted_lexeme(
                &source[start..],
                terminals,
                initial,
                &terminal_initials,
                &mut lexemes,
                work,
                native_v82 && compact_diagnostics.is_some(),
            )
            .map_err(|e| (start, e))?;
            let (index, length) = match lexeme {
                PredictedLexeme::Matched { index, length } => (index, length),
                PredictedLexeme::Rejected { length, failure } => {
                    let diagnostics = compact_diagnostics
                        .as_deref_mut()
                        .ok_or_else(|| (start, "Missing lexical diagnostic sink".into()))?;
                    token_count += 1;
                    if token_limit.is_some_and(|limit| token_count > limit) {
                        return Err((start, "Token budget exceeded".into()));
                    }
                    end = start + length;
                    diagnostics.push((
                        start..end,
                        crate::document::lexical_message(failure, true).0,
                    ));
                    while iter.peek().is_some_and(|(offset, _)| *offset < end) {
                        iter.next();
                    }
                    continue;
                }
            };
            predicted_end = Some(start + length);
            Some((
                index,
                prediction
                    .alternative(index)
                    .map_err(|error| (start, error))?,
            ))
        } else {
            None
        };
        let selected_terminal = match predicted.as_ref().map(|(_, alternative)| *alternative) {
            Some(LexicalAlternative::Terminal(name)) => Some(
                terminals
                    .and_then(|programs| programs.get_key_value(name))
                    .ok_or_else(|| (start, "Missing predicted terminal".into()))?,
            ),
            Some(LexicalAlternative::Keyword(_) | LexicalAlternative::UnitKeyword(_)) => None,
            None => terminals.and_then(|programs| terminals::selected(programs, &source[start..])),
        };
        let keyword_length = match predicted.as_ref().map(|(_, alternative)| *alternative) {
            Some(LexicalAlternative::Keyword(_)) => predicted_end.map(|end| end - start),
            Some(LexicalAlternative::Terminal(_)) => None,
            Some(LexicalAlternative::UnitKeyword(_)) => {
                return Err((start, "A UTF-16 keyword requires code-unit input".into()));
            }
            None => keywords.and_then(|matcher| matcher.match_len(&source[start..])),
        };
        if let Some((name, terminal)) = selected_terminal {
            end = if let Some(end) = predicted_end {
                end
            } else {
                start
                    + terminal
                        .match_len_reusing(&source[start..], &terminal_initials, work)
                        .map_err(|error| (start, error))?
            };
            while iter.peek().is_some_and(|(offset, _)| *offset < end) {
                iter.next();
            }
            if hidden.is_some_and(|hidden| hidden.contains(name)) {
                continue;
            }
        } else if let Some(length) = keyword_length {
            end = start + length;
            while iter.peek().is_some_and(|(offset, _)| *offset < end) {
                iter.next();
            }
        } else if hidden.is_some() {
            return Err((
                start,
                "No declared terminal or keyword accepts this character".into(),
            ));
        } else if quoted {
            (end, decoded) = scan_quoted(source, &mut iter, start, ch, syntax)?;
        } else if identifier_part(ch) {
            while let Some((i, c)) = iter.peek().copied() {
                if !identifier_part(c) {
                    break;
                }
                iter.next();
                end = i + c.len_utf8();
            }
        }
        let text = decoded.map_or_else(
            || {
                Cow::Borrowed(if quoted {
                    &source[start + ch.len_utf8()..end - ch.len_utf8()]
                } else {
                    &source[start..end]
                })
            },
            |decoded| match decoded {
                DecodedString::Scalar(text) => Cow::Owned(text),
                DecodedString::Units(units) => {
                    strings.insert(start, units);
                    Cow::Borrowed(&source[start + ch.len_utf8()..end - ch.len_utf8()])
                }
            },
        );
        tokens.push(Token {
            text,
            start,
            end,
            quoted,
            lexical_alternative: predicted.map(|(index, _)| index),
        });
        token_count += 1;
        if token_limit.is_some_and(|limit| token_count > limit) {
            return Err((start, "Token budget exceeded".into()));
        }
    }
    Ok(Scanned {
        tokens,
        strings,
        trailing_syntax_trivia: trailing_syntax_trivia.filter(|&(_, end)| end == source.len()),
    })
}

struct SourceHeader {
    name: String,
    parent: Option<String>,
    parent_span: Option<std::ops::Range<usize>>,
}

fn compose_cardinalities(outer: char, inner: char) -> char {
    match (outer, inner) {
        ('1', inner) => inner,
        (outer, '1') => outer,
        (outer, inner) if outer == inner => outer,
        _ => '*',
    }
}

fn compose_parser_group_cardinalities(expr: &mut Expr) {
    // Singleton parentheses preserve their authored spans. Their cardinalities
    // combine until a group introduces a predicate or a compound expression.
    let mut cardinality = expr.cardinality;
    let mut operand = &mut *expr;
    while !operand.first_set_predicated
        && let Kind::Sequence(items) = &mut operand.kind
    {
        let [item] = items.as_mut_slice() else {
            break;
        };
        cardinality =
            compose_cardinalities(cardinality, std::mem::replace(&mut item.cardinality, '1'));
        operand = item;
    }
    expr.cardinality = cardinality;
}

// Predicates that wrap the same expression through unquantified parentheses
// share one decision. Retain the group nodes for source binding and prefer a
// full probe if any of the wrappers requests one.
fn merge_grouped_predicates(mut expr: &mut Expr) -> bool {
    let mut full = false;
    while expr.cardinality == '1' {
        expr.first_set_predicated = false;
        if matches!(expr.kind, Kind::SyntacticPredicate(_))
            && let Kind::SyntacticPredicate(operand) =
                std::mem::replace(&mut expr.kind, Kind::Sequence(Vec::new()))
        {
            full = true;
            expr.kind = Kind::Sequence(vec![*operand]);
        }
        let Kind::Sequence(items) = &mut expr.kind else {
            break;
        };
        let [item] = items.as_mut_slice() else {
            break;
        };
        expr = item;
    }
    full
}

struct Parser<'policy> {
    capture_origins: bool,
    unordered: Option<Box<unordered::ParserState>>,
    explicit_local_scope: bool,
    authored_type_alias_spelling: bool,
    package_imports: std::rc::Rc<PackageImports<'policy>>,
    allow_first_predicates: bool,
    allow_keyword_references: bool,
    allow_constant_guards: bool,
    compose_group_cardinalities: bool,
    tokens: Vec<Token>,
    quoted_units: BTreeMap<usize, Vec<u16>>,
    pos: usize,
    depth: usize,
    aliases: BTreeMap<String, Vec<String>>,
    metamodel_imports: bool,
    hidden: Option<Vec<String>>,
}
impl Parser<'_> {
    fn peek(&self, text: &str) -> bool {
        self.tokens
            .get(self.pos)
            .is_some_and(|t| !t.quoted && t.text == text)
    }
    fn peek_pair(&self, first: &str, second: &str) -> bool {
        self.peek(first)
            && self.tokens.get(self.pos + 1).is_some_and(|next| {
                !next.quoted && next.text == second && self.tokens[self.pos].end == next.start
            })
    }
    fn peek_full_predicate(&self) -> bool {
        self.peek_pair("=", ">")
    }
    fn eat(&mut self, text: &str) -> bool {
        if self.peek(text) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn take(&mut self) -> Result<Token, String> {
        let token = self
            .tokens
            .get(self.pos)
            .cloned()
            .ok_or("Unexpected end of grammar")?;
        self.pos += 1;
        Ok(token)
    }
    fn require(&mut self, text: &str) -> Result<(), String> {
        if self.eat(text) {
            Ok(())
        } else {
            Err(format!("Expected '{text}'"))
        }
    }
    /// Decode an escaped definition identifier while retaining its full byte span.
    /// Model lexing remains governed by the language's own terminals/converters.
    fn identifier_token(&mut self, token: Token) -> Result<Token, String> {
        if token.quoted || token.text != "^" {
            return Ok(token);
        }
        let mut identifier = self.take()?;
        let mut chars = identifier.text.chars();
        if identifier.quoted
            || token.end != identifier.start
            || !chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err("Escaped identifier requires an adjacent ASCII identifier".into());
        }
        identifier.start = token.start;
        Ok(identifier)
    }
    fn name(&mut self) -> Result<String, String> {
        let token = self.take()?;
        let t = self.identifier_token(token)?;
        if t.quoted
            || !t
                .text
                .chars()
                .next()
                .is_some_and(|c| c.is_alphabetic() || c == '_')
        {
            return Err("Expected identifier".into());
        }
        Ok(t.text)
    }
    fn rule_id_segment(&mut self) -> Result<String, String> {
        let escaped = self.peek("^");
        Ok(rule_id_segment(self.name()?, escaped))
    }
    fn rule_name_tail(&mut self, mut name: String) -> Result<String, String> {
        while self.peek_pair(":", ":") {
            self.pos += 2;
            name.push_str("::");
            name.push_str(&self.rule_id_segment()?);
        }
        Ok(name)
    }
    fn qualified(&mut self) -> Result<String, String> {
        let mut name = self.name()?;
        while self.eat(".") {
            name.push('.');
            name.push_str(&self.name()?);
        }
        Ok(name)
    }
    fn type_name(&mut self) -> Result<String, String> {
        let escaped_alias = self.peek("^");
        let name = self.name()?;
        // A single colon belongs to the rule declaration. Qualification starts
        // only with the complete double-colon token pair.
        if self.peek_pair(":", ":") {
            self.pos += 2;
            if self.authored_type_alias_spelling && escaped_alias {
                return Err(format!("Unknown metamodel alias ^{name}"));
            }
            if !self.aliases.contains_key(&name) {
                return Err(format!("Unknown metamodel alias {name}"));
            }
            Ok(format!("{name}::{}", self.name()?))
        } else {
            Ok(name)
        }
    }
    fn header(&mut self, schema: &Schema) -> Result<String, String> {
        self.source_header(schema, false).map(|header| header.name)
    }
    fn source_header(
        &mut self,
        schema: &Schema,
        composition: bool,
    ) -> Result<SourceHeader, String> {
        if self.metamodel_imports {
            self.aliases.entry(String::new()).or_default();
        }
        self.require("grammar")?;
        let name = self.qualified()?;
        let inherited = self.eat("with");
        let mut parent_span = None;
        let parent = if inherited {
            let start = self.tokens.get(self.pos).map_or(0, |token| token.start);
            let name = self.qualified()?;
            let end = self
                .tokens
                .get(self.pos.saturating_sub(1))
                .ok_or("Missing parent grammar name")?
                .end;
            parent_span = Some(start..end);
            Some(name)
        } else {
            None
        };
        if composition && self.peek(",") {
            return Err("Multiple grammar inheritance is unsupported".into());
        }
        if !composition
            && parent
                .as_deref()
                .is_some_and(|name| name != "org.eclipse.xtext.common.Terminals")
        {
            return Err("Only common.Terminals inheritance is supported".into());
        }
        if self.eat("hidden") {
            if inherited && !composition {
                return Err(
                    "Explicit hidden policy with grammar inheritance is not yet supported".into(),
                );
            }
            self.require("(")?;
            let mut hidden = Vec::new();
            if !self.peek(")") {
                loop {
                    if hidden.len() >= 128 {
                        return Err("Hidden terminal budget exceeded".into());
                    }
                    let token = self.name()?;
                    if hidden.contains(&token) {
                        return Err(format!("Duplicate hidden terminal {token}"));
                    }
                    hidden.push(token);
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            self.require(")")?;
            self.hidden = Some(hidden);
        }
        while self.peek("import")
            || (self.package_imports.inferred_headers && self.peek("generate"))
        {
            if self.eat("generate") {
                self.name()?;
            } else {
                self.require("import")?;
            }
            if self.aliases.values().map(Vec::len).sum::<usize>() >= 128 {
                return Err("Grammar import budget exceeded".into());
            }
            let uri = self.take()?;
            if !uri.quoted
                || (uri.text != schema.uri
                    && uri.text != intersect_model::definitions::ecore::ECORE
                    && !self
                        .package_imports
                        .declarations
                        .packages()
                        .contains_key(&uri.text)
                    && !(self.metamodel_imports
                        && schema
                            .declarations
                            .values()
                            .any(|d| d.namespace == uri.text)))
            {
                return Err(
                    "Grammar import must match the selected EPackage or pinned Ecore nsURI".into(),
                );
            }
            let alias = if self.eat("as") {
                self.name()?
            } else if self.metamodel_imports {
                String::new()
            } else {
                return Err("Expected as".into());
            };
            if self.metamodel_imports {
                if self.aliases.values().flatten().any(|v| v == &uri.text) {
                    return Err(format!("Duplicate metamodel namespace {}", uri.text));
                }
                self.aliases.entry(alias).or_default().push(uri.text);
            } else if self.aliases.insert(alias.clone(), vec![uri.text]).is_some() {
                return Err(format!("Duplicate metamodel alias {alias}"));
            }
        }
        if !self.explicit_local_scope
            && !self
                .aliases
                .values()
                .flatten()
                .any(|namespace| namespace == &schema.uri)
        {
            return Err("Grammar requires an explicit selected EPackage import".into());
        }
        Ok(SourceHeader {
            name,
            parent,
            parent_span,
        })
    }
    // None is structural omission during constant-guard specialization, not an
    // executable epsilon branch. Keep it private to parsing; serialized grammar
    // programs continue to use the existing expression representation.
    fn original_range(&self, start: usize) -> Option<std::ops::Range<usize>> {
        if !self.capture_origins || self.pos <= start {
            return None;
        }
        self.tokens
            .get(start)
            .zip(self.tokens.get(self.pos - 1))
            .map(|(first, last)| first.start..last.end)
    }
    fn expression(&mut self, full_predicates: bool) -> Result<Option<Expr>, String> {
        let start = self.pos;
        let mut expression = self.expression_body(full_predicates)?;
        if let Some(expression) = &mut expression
            && expression.original_range.is_none()
        {
            expression.original_range = self.original_range(start);
        }
        Ok(expression)
    }
    fn expression_body(&mut self, full_predicates: bool) -> Result<Option<Expr>, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("Grammar nesting budget exceeded".into());
        }
        let mut alternatives = vec![self.unordered(full_predicates)?];
        while self.eat("|") {
            alternatives.push(self.unordered(full_predicates)?);
        }
        self.depth -= 1;
        if alternatives.len() == 1 {
            return Ok(alternatives.remove(0));
        }
        let alternatives = alternatives.into_iter().flatten().collect::<Vec<_>>();
        Ok(Some(Expr {
            // An existing compound whose children were all removed remains an
            // empty compound. An inactive branch in a mixed choice disappears.
            kind: if alternatives.is_empty() {
                Kind::Sequence(vec![])
            } else {
                Kind::Alternative(alternatives)
            },
            first_set_predicated: false,
            original_range: None,
            prediction_path: None,
            cardinality: '1',
        }))
    }
    fn unordered(&mut self, full_predicates: bool) -> Result<Option<Expr>, String> {
        let start = self.pos;
        let first = self.sequence(full_predicates)?;
        if self.unordered.is_none() || !self.eat("&") {
            return Ok(first);
        }
        let mut members = vec![first];
        loop {
            members.push(self.sequence(full_predicates)?);
            if !self.eat("&") {
                break;
            }
        }
        let mut members: Vec<_> = members.into_iter().flatten().collect();
        if members.is_empty() {
            return Ok(None);
        }
        let group_range = self.original_range(start);
        let unordered = self
            .unordered
            .as_mut()
            .ok_or("Missing unordered parser context")?;
        if members.len() == 1 && unordered.simplify_single_member {
            let member = members.pop().ok_or("Missing unordered member")?;
            let range = member
                .original_range
                .as_ref()
                .ok_or("Unordered lowering needs exact source ranges")?;
            unordered.singleton_ranges.insert((range.start, range.end));
            return Ok(Some(member));
        }
        let range = group_range.ok_or("Unordered lowering needs exact source ranges")?;
        let pending = unordered::Pending::new(&unordered.namespace, range, members);
        let call = pending.entry();
        unordered.pending.push(pending);
        Ok(Some(call))
    }
    fn sequence(&mut self, full_predicates: bool) -> Result<Option<Expr>, String> {
        let start = self.pos;
        let mut expression = self.sequence_body(full_predicates)?;
        if let Some(expression) = &mut expression
            && expression.original_range.is_none()
        {
            expression.original_range = self.original_range(start);
        }
        Ok(expression)
    }
    fn sequence_body(&mut self, full_predicates: bool) -> Result<Option<Expr>, String> {
        let condition = if self.allow_constant_guards && self.eat("<") {
            let token = self.take()?;
            let value = match (token.quoted, token.text.as_str()) {
                (false, "true") => true,
                (false, "false") => false,
                _ => return Err("Expected a specialized boolean guard".into()),
            };
            self.require(">")?;
            Some(value)
        } else {
            None
        };
        let mut items = Vec::new();
        let mut authored_items = 0;
        while self.pos < self.tokens.len()
            && !self.peek("|")
            && !self.peek(")")
            && !self.peek(";")
            && (self.unordered.is_none() || !self.peek("&"))
        {
            // Parse the complete body even when its guard is false. Source
            // validation and language-owned argument binding must not be bypassed.
            let mut atom = self.atom(full_predicates)?;
            authored_items += 1;
            for c in ['?', '*', '+'] {
                if self.eat(&c.to_string()) {
                    if let Some(atom) = &mut atom {
                        atom.cardinality = c;
                        if self.compose_group_cardinalities {
                            compose_parser_group_cardinalities(atom);
                        }
                        if let Some(range) = &mut atom.original_range
                            && self.capture_origins
                        {
                            range.end = self.tokens[self.pos - 1].end;
                        }
                    }
                    break;
                }
            }
            items.extend(atom);
        }
        if authored_items == 0 {
            return Err("Empty grammar branch is unsupported".into());
        }
        if condition == Some(false)
            || (condition.is_none() && authored_items == 1 && items.is_empty())
        {
            return Ok(None);
        }
        Ok(Some(if items.len() == 1 {
            items.remove(0)
        } else {
            Expr {
                kind: Kind::Sequence(items),
                first_set_predicated: false,
                original_range: None,
                prediction_path: None,
                cardinality: '1',
            }
        }))
    }
    fn atom(&mut self, full_predicates: bool) -> Result<Option<Expr>, String> {
        let start = self.pos;
        let mut expression = self.atom_body(full_predicates)?;
        if let Some(expression) = &mut expression
            && expression.original_range.is_none()
        {
            expression.original_range = self.original_range(start);
        }
        Ok(expression)
    }
    fn atom_body(&mut self, full_predicates: bool) -> Result<Option<Expr>, String> {
        let token = self.take()?;
        let escaped = !token.quoted && token.text == "^";
        let token = self.identifier_token(token)?;
        if !token.quoted && token.text == "=" && full_predicates {
            let arrow = self.take()?;
            if arrow.quoted || arrow.text != ">" || token.end != arrow.start {
                return Err("Syntactic predicate requires contiguous '=>'".into());
            }
            if self.peek("=") || self.peek("-") {
                return Err("Repeated predicate prefixes are unsupported".into());
            }
            let operand_start = self.pos;
            let value = self.atom(full_predicates)?.or_else(|| {
                // NativeV82 retains the full predicate boundary if specialization
                // erased its grouped operand.
                self.compose_group_cardinalities.then(|| Expr {
                    kind: Kind::Sequence(Vec::new()),
                    first_set_predicated: false,
                    original_range: self.original_range(operand_start),
                    prediction_path: None,
                    cardinality: '1',
                })
            });
            return Ok(value.map(|mut value| {
                if self.compose_group_cardinalities {
                    merge_grouped_predicates(&mut value);
                }
                Expr {
                    kind: Kind::SyntacticPredicate(Box::new(value)),
                    first_set_predicated: false,
                    original_range: None,
                    prediction_path: None,
                    cardinality: '1',
                }
            }));
        }
        if !token.quoted && token.text == "-" && self.allow_first_predicates {
            let arrow = self.take()?;
            if arrow.quoted || arrow.text != ">" || token.end != arrow.start {
                return Err("First-token predicate requires contiguous '->'".into());
            }
            if self.peek_pair("-", ">") || self.peek_pair("=", ">") {
                return Err("Repeated first-token predicate prefixes are unsupported".into());
            }
            let mut value = self.atom(full_predicates)?;
            if let Some(value) = &mut value {
                if self.compose_group_cardinalities && merge_grouped_predicates(value) {
                    let operand = Expr {
                        kind: std::mem::replace(&mut value.kind, Kind::Sequence(Vec::new())),
                        first_set_predicated: false,
                        original_range: value.original_range.clone(),
                        prediction_path: value.prediction_path.clone(),
                        cardinality: '1',
                    };
                    value.kind = Kind::SyntacticPredicate(Box::new(operand));
                } else {
                    value.first_set_predicated = true;
                }
            }
            return Ok(value);
        }
        let kind = if token.quoted {
            self.quoted_units
                .remove(&token.start)
                .map_or(Kind::Literal(token.text), Kind::UnitLiteral)
        } else if token.text == "(" {
            let value = self.expression(full_predicates)?;
            self.require(")")?;
            return Ok(value.map(|value| Expr {
                kind: Kind::Sequence(vec![value]),
                first_set_predicated: false,
                original_range: None,
                prediction_path: None,
                cardinality: '1',
            }));
        } else if token.text == "{" {
            let class = self.type_name()?;
            if self.eat(".") {
                let feature = self.name()?;
                let many = self.eat("+");
                self.require("=")?;
                if self.name()? != "current" {
                    return Err("Assigned actions require current".into());
                }
                self.require("}")?;
                Kind::Capture {
                    class,
                    feature,
                    many,
                }
            } else {
                self.require("}")?;
                Kind::Action(class)
            }
        } else if token.text == "[" {
            let target = self.type_name()?;
            let spelling = if self.eat("|") {
                if self.allow_keyword_references
                    && self.tokens.get(self.pos).is_some_and(|token| token.quoted)
                {
                    let keyword = self.take()?;
                    if let Some(units) = self.quoted_units.remove(&keyword.start) {
                        Kind::UnitKeywordReference { target, units }
                    } else {
                        Kind::KeywordReference {
                            target,
                            text: keyword.text,
                        }
                    }
                } else {
                    let name = self.rule_id_segment()?;
                    let rule = self.rule_name_tail(name)?;
                    if rule == "ID" {
                        Kind::Reference(target)
                    } else {
                        Kind::ScalarReference { target, rule }
                    }
                }
            } else {
                Kind::Reference(target)
            };
            self.require("]")?;
            spelling
        } else if token
            .text
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
        {
            let many = self.peek_pair("+", "=")
                || (!full_predicates
                    && self.peek("+")
                    && self.tokens.get(self.pos + 1).is_some_and(|t| t.text == "="));
            let boolean = self.peek_pair("?", "=");
            if boolean {
                self.pos += 1;
                self.require("=")?;
                Kind::BooleanAssign {
                    feature: token.text,
                    value: Box::new(self.atom(full_predicates)?.ok_or_else(|| {
                        "Assignment to an omitted guarded group is unsupported".to_string()
                    })?),
                }
            } else if many || (self.peek("=") && !(full_predicates && self.peek_full_predicate())) {
                if many {
                    self.pos += 1;
                }
                self.require("=")?;
                Kind::Assign {
                    feature: token.text,
                    many,
                    value: Box::new(self.atom(full_predicates)?.ok_or_else(|| {
                        "Assignment to an omitted guarded group is unsupported".to_string()
                    })?),
                }
            } else {
                Kind::Call(self.rule_name_tail(rule_id_segment(token.text, escaped))?)
            }
        } else {
            return Err(format!("Unsupported Xtext construct '{}'", token.text));
        };
        Ok(Some(Expr {
            kind,
            first_set_predicated: false,
            original_range: None,
            prediction_path: None,
            cardinality: '1',
        }))
    }
}

fn rule_id_segment(name: String, escaped: bool) -> String {
    // RuleID treats keyword leaves as separators. Escaped Boolean spellings
    // remain identifier segments, as do Boolean names used outside RuleID.
    if !escaped && matches!(name.as_str(), "true" | "false") {
        ".".into()
    } else {
        name
    }
}

/// Resolve retained imported identity through the authoritative runtime type path.
fn imported_class_key<'a>(
    schema: &'a Schema,
    namespace: &str,
    name: &str,
) -> Result<&'a str, String> {
    if namespace == schema.uri || namespace == intersect_model::definitions::ecore::ECORE {
        return type_names::rule_class_key(schema, namespace, name);
    }
    let mut declarations = schema.declarations.iter().filter(|(key, d)| {
        schema.classes.contains_key(*key) && d.namespace == namespace && d.name == name
    });
    let (key, _) = declarations
        .next()
        .ok_or_else(|| format!("Unknown imported classifier {namespace}::{name}"))?;
    if declarations.next().is_some() {
        return type_names::raw_class_key(schema, namespace, name)
            .ok_or_else(|| format!("Ambiguous imported classifier {namespace}::{name}"));
    }
    Ok(key)
}

fn nominal_return<'a>(
    schema: &'a Schema,
    imports: &PackageImports<'_>,
    namespace: &str,
    name: &str,
    profile: Profile,
    remaining: &mut usize,
    records: &mut usize,
) -> Result<
    Option<(
        Option<&'a str>,
        intersect_model::definitions::resources::DeclarationId,
    )>,
    String,
> {
    if !imports.collect_classifiers || imports.validate_authored.is_none() {
        return Ok(None);
    }
    let mut selected = None;
    for (key, datatype) in &schema.datatypes {
        if datatype.name() != name || (!datatype.serializable() && profile != Profile::NativeV82) {
            continue;
        }
        let declaration = datatype.declaration();
        let exact = if namespace == intersect_model::definitions::ecore::ECORE {
            let source = intersect_model::definitions::compiler::standard_datatype_source();
            if declaration.source != source.id {
                false
            } else {
                let bundle = intersect_model::definitions::bundle::DefinitionBundle {
                    version: 1,
                    sources: vec![source.clone()],
                    namespaces: vec![],
                };
                let resources =
                    intersect_model::definitions::resources::ResourceSet::new_with_limits(
                        &bundle,
                        intersect_model::definitions::ecore::ParseLimits {
                            source_bytes: imports
                                .authored_source_limits
                                .unwrap_or_default()
                                .source_bytes,
                        },
                    )
                    .map_err(|error| error.to_string())?;
                resources.resolve(&source.id, &format!("#//{name}"))? == *declaration
            }
        } else {
            imports
                .declarations
                .classifiers()
                .get(namespace)
                .and_then(|items| items.get(name))
                == Some(declaration)
        };
        if exact {
            // A terminal retains the declaration even when the destination
            // must choose between several runtime applications.
            match &mut selected {
                None => selected = Some((Some(key.as_str()), declaration)),
                Some((key, _)) if profile == Profile::NativeV82 => *key = None,
                Some(_) => return Err("Ambiguous exact nominal return datatype".into()),
            }
        }
    }
    let Some((key, declaration)) = selected else {
        return Ok(None);
    };
    if *records == 0 {
        return Err("Nominal return identity declaration budget exceeded".into());
    }
    let bytes = intersect_model::definitions::metadata_limits::serialized_size(
        &(key, declaration),
        *remaining,
    )?;
    *remaining = remaining
        .checked_sub(bytes)
        .ok_or("Nominal return identity byte budget exceeded")?;
    *records -= 1;
    Ok(Some((key, declaration.clone())))
}

fn pinned_ecore_classifiers() -> Result<&'static BTreeSet<String>, String> {
    static NAMES: std::sync::OnceLock<Result<BTreeSet<String>, String>> =
        std::sync::OnceLock::new();
    NAMES
        .get_or_init(|| {
            let document = intersect_model::definitions::ecore::Document::parse(
                intersect_model::definitions::compiler::standard_datatype_source(),
            )
            .map_err(|e| e.to_string())?;
            Ok(document
                .root
                .children
                .iter()
                .filter(|n| n.name.local == "eClassifiers")
                .flat_map(|n| {
                    n.attributes
                        .iter()
                        .filter(|a| a.name.namespace.is_none() && a.name.local == "name")
                        .map(|a| a.value.clone())
                })
                .collect())
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn imported_type<'a>(
    name: &'a str,
    aliases: &'a BTreeMap<String, Vec<String>>,
    schema: &'a Schema,
    profile: Profile,
    imports: &PackageImports,
) -> Result<(&'a str, &'a str), String> {
    // NativeV82 looks up an unqualified TypeRef among this grammar's
    // unaliased metamodel declarations. Older profiles search all local imports.
    if matches!(
        profile,
        Profile::NativeV45
            | Profile::NativeV46
            | Profile::NativeV47
            | Profile::NativeV48
            | Profile::NativeV49
            | Profile::NativeV50
            | Profile::NativeV51
            | Profile::NativeV52
            | Profile::NativeV53
            | Profile::NativeV54
            | Profile::NativeV55
            | Profile::NativeV56
            | Profile::NativeV57
            | Profile::NativeV58
            | Profile::NativeV59
            | Profile::NativeV60
            | Profile::NativeV61
            | Profile::NativeV62
            | Profile::NativeV63
            | Profile::NativeV64
            | Profile::NativeV65
            | Profile::NativeV66
            | Profile::NativeV67
            | Profile::NativeV68
            | Profile::NativeV69
            | Profile::NativeV70
            | Profile::NativeV71
            | Profile::NativeV72
            | Profile::NativeV73
            | Profile::NativeV74
            | Profile::NativeV75
            | Profile::NativeV76
            | Profile::NativeV77
            | Profile::NativeV78
            | Profile::NativeV79
            | Profile::NativeV80
            | Profile::NativeV81
            | Profile::NativeV82
    ) && !name.contains("::")
    {
        let namespaces = aliases
            .iter()
            .filter(|(alias, _)| profile != Profile::NativeV82 || alias.is_empty())
            .flat_map(|(_, namespaces)| namespaces);
        let pinned = if namespaces
            .clone()
            .any(|uri| uri == intersect_model::definitions::ecore::ECORE)
        {
            Some(pinned_ecore_classifiers()?)
        } else {
            None
        };
        let mut candidates = namespaces.filter(|namespace| {
            (namespace.as_str() == intersect_model::definitions::ecore::ECORE
                && pinned.is_some_and(|names| names.contains(name)))
                || imports
                    .declarations
                    .classifiers()
                    .get(namespace.as_str())
                    .is_some_and(|names| names.contains_key(name))
                || (!imports.collect_classifiers
                    && schema.declarations.values().any(|declaration| {
                        declaration.namespace == **namespace && declaration.name == name
                    }))
        });
        let namespace = candidates
            .next()
            .ok_or_else(|| format!("Unknown unqualified classifier {name}"))?;
        if candidates.next().is_some() {
            return Err(format!("Ambiguous unqualified classifier {name}"));
        }
        return Ok((namespace, name));
    }
    let (alias, local) = match name.split_once("::") {
        Some(parts) => parts,
        None if aliases.contains_key("") => ("", name),
        None => return Ok((&schema.uri, name)),
    };
    let namespaces = aliases
        .get(alias)
        .ok_or_else(|| format!("Unknown metamodel alias {alias}"))?;
    if namespaces.len() == 1 {
        return Ok((&namespaces[0], local));
    }
    let pinned = if namespaces
        .iter()
        .any(|n| n == intersect_model::definitions::ecore::ECORE)
    {
        Some(pinned_ecore_classifiers()?)
    } else {
        None
    };
    let mut found = namespaces.iter().filter(|namespace| {
        (namespace.as_str() == intersect_model::definitions::ecore::ECORE
            && pinned.is_some_and(|names| names.contains(local)))
            || (matches!(
                profile,
                Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) && imports
                .declarations
                .classifiers()
                .get(namespace.as_str())
                .is_some_and(|names| names.contains_key(local)))
            || (!(matches!(
                profile,
                Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) && imports.collect_classifiers)
                && schema
                    .declarations
                    .values()
                    .any(|d| d.namespace == **namespace && d.name == local))
    });
    let namespace = found
        .next()
        .ok_or_else(|| format!("Unknown classifier {alias}::{local}"))?;
    if found.next().is_some() {
        return Err(format!("Ambiguous classifier {alias}::{local}"));
    }
    Ok((namespace, local))
}

/// Compile syntax over an explicitly inferred, canonical source world. This
/// binds generated declarations to already materialized definitions; it does
/// not infer a metamodel or authorize serialized schema data. The language
/// frontend owns inference and source replay. Ordinary profile entry points
/// retain their original header contract.
pub fn compile_with_generated_metamodels(
    source: &intersect_model::definitions::bundle::DefinitionSource,
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
) -> Result<Grammar, Diagnostic> {
    let imports =
        generated_package_imports(bundle, schema.schema(), limits, &[source], &BTreeMap::new())?;
    let mut grammar = compile_with_reference_context_and_package_imports(
        &source.text,
        schema,
        profile,
        limits.declarations,
        imports,
    )
    .map_err(|mut error| {
        error.source = source.id.uri.clone();
        error.with_source(&source.id)
    })?;
    for span in grammar.declaration_sources.values_mut() {
        span.source = source.id.clone();
    }
    Ok(grammar)
}
/// Source-bound classifications supplied by the language inference frontend.
/// These inputs bind shared executable composition; they are not a validation
/// certificate for serialized definitions or a replacement inference algorithm.
pub struct GeneratedRuleTypes {
    pub source: intersect_model::definitions::bundle::SourceId,
    pub types: BTreeMap<String, (String, String)>,
}
/// Compile exact generated/imported sources through the ordinary source composer.
pub fn compile_generated_sources(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    bindings: &[GeneratedRuleTypes],
) -> Result<Grammar, Diagnostic> {
    compile_generated_source_programs(
        bundle,
        entry,
        schema,
        profile,
        limits,
        bindings,
        &BTreeMap::new(),
    )
}
/// Compile native-derived programs whose exact authored producer context is
/// retained as a dependency. This checked in-process bridge authorizes no
/// serialized metadata and leaves ordinary source compilation unchanged.
pub fn compile_generated_source_programs(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    bindings: &[GeneratedRuleTypes],
    producers: &BTreeMap<
        intersect_model::definitions::bundle::SourceId,
        intersect_model::definitions::bundle::SourceId,
    >,
) -> Result<Grammar, Diagnostic> {
    compile_source_program(
        bundle,
        entry,
        schema,
        profile,
        limits,
        &[],
        &SourceProgram {
            bindings,
            producers,
        },
    )
}

/// Checked in-process grammar program context. Original producer dependencies
/// remain mandatory; this is never a serialized admission certificate.
pub struct SourceProgram<'a> {
    pub bindings: &'a [GeneratedRuleTypes],
    pub producers: &'a BTreeMap<
        intersect_model::definitions::bundle::SourceId,
        intersect_model::definitions::bundle::SourceId,
    >,
}

/// Consume a language-owned program through the same source composer, retaining
/// explicit computed-setting requirements and exact producer validation.
pub fn compile_source_program(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    program: &SourceProgram<'_>,
) -> Result<Grammar, Diagnostic> {
    compile_source_program_context(
        bundle,
        entry,
        schema,
        profile,
        limits,
        settings,
        SourceProgramContext {
            program,
            validate_authored: None,
            authored_source_limits: limits,
            conversions: None,
            options: GeneratorOptions::default(),
            work_budget: GrammarAnalysisWorkBudget::default(),
        },
    )
    .map_err(SourceAdmissionFailure::primary)
}
/// Trusted in-process language adapter. Native code installs this callback;
/// serialized sources, archives and cached metadata cannot select one.
pub type AuthoredSourceValidation = fn(
    &intersect_model::definitions::bundle::DefinitionBundle,
    &intersect_model::definitions::bundle::SourceId,
    SourceLimits,
) -> Result<(), Diagnostic>;
/// Borrowed trusted native policy. Captured adapters remain caller-owned and
/// cannot enter a compiled package or be reconstructed from serialized data.
pub type AuthoredSourceValidator<'policy> = dyn Fn(
        &intersect_model::definitions::bundle::DefinitionBundle,
        &intersect_model::definitions::bundle::SourceId,
        SourceLimits,
    ) -> Result<(), Diagnostic>
    + 'policy;
pub struct BorrowedAuthoredSourceProgramAdapter<'program, 'definitions, 'policy> {
    pub program: &'program SourceProgram<'definitions>,
    pub validate_authored: &'policy AuthoredSourceValidator<'policy>,
}

pub struct AuthoredSourceProgramAdapter<'a, 'b> {
    pub program: &'a SourceProgram<'b>,
    pub validate_authored: AuthoredSourceValidation,
}
pub(crate) struct SourceProgramContext<'a, 'b> {
    pub program: &'a SourceProgram<'b>,
    pub validate_authored: Option<&'a AuthoredSourceValidator<'a>>,
    pub conversions: Option<&'a intersect_model::definitions::conversion::ConversionRegistry<'a>>,
    pub authored_source_limits: SourceLimits,
    pub options: GeneratorOptions,
    pub work_budget: GrammarAnalysisWorkBudget,
}
/// Compile a native-derived program with fresh original-source validation.
/// The callback is executable trusted native policy, not an admission certificate.
pub fn compile_source_program_with_authored_validation(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    adapter: &AuthoredSourceProgramAdapter<'_, '_>,
) -> Result<Grammar, Diagnostic> {
    compile_source_program_with_admitted_authored_limits(
        bundle, entry, schema, profile, limits, settings, adapter, limits,
    )
}
/// Borrow an executable source validator without storing it in grammar metadata.
pub fn compile_source_program_with_borrowed_authored_validation(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    adapter: &BorrowedAuthoredSourceProgramAdapter<'_, '_, '_>,
) -> Result<Grammar, Diagnostic> {
    compile_source_program_with_borrowed_authored_limits(
        bundle, entry, schema, profile, limits, settings, adapter, limits,
    )
}
/// Compiler-owned source policy keeps Rcore and grammar admission independent.
#[allow(clippy::too_many_arguments)] // Preserve the established bridge plus the distinct admitted source-world bound.
pub(crate) fn compile_source_program_with_admitted_authored_limits(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    adapter: &AuthoredSourceProgramAdapter<'_, '_>,
    authored_source_limits: SourceLimits,
) -> Result<Grammar, Diagnostic> {
    compile_source_program_context(
        bundle,
        entry,
        schema,
        profile,
        limits,
        settings,
        SourceProgramContext {
            program: adapter.program,
            validate_authored: Some(&adapter.validate_authored),
            authored_source_limits,
            conversions: None,
            options: GeneratorOptions::default(),
            work_budget: GrammarAnalysisWorkBudget::default(),
        },
    )
    .map_err(SourceAdmissionFailure::primary)
}
#[allow(clippy::too_many_arguments)] // Existing compiler bridge plus its borrowed trusted callback.
pub fn compile_source_program_with_borrowed_authored_limits(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    adapter: &BorrowedAuthoredSourceProgramAdapter<'_, '_, '_>,
    authored_source_limits: SourceLimits,
) -> Result<Grammar, Diagnostic> {
    compile_source_program_context(
        bundle,
        entry,
        schema,
        profile,
        limits,
        settings,
        SourceProgramContext {
            program: adapter.program,
            validate_authored: Some(adapter.validate_authored),
            authored_source_limits,
            conversions: None,
            options: GeneratorOptions::default(),
            work_budget: GrammarAnalysisWorkBudget::default(),
        },
    )
    .map_err(SourceAdmissionFailure::primary)
}

pub(crate) fn compile_source_program_context(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    schema: &mut impl StructureContext,
    profile: Profile,
    limits: SourceLimits,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    context: SourceProgramContext<'_, '_>,
) -> Result<Grammar, SourceAdmissionFailure> {
    let program = context.program;
    let bindings = program.bindings;
    let producers = program.producers;
    let fail = |message| Diagnostic::new(&entry.uri, 0, 1, message).with_context(entry);
    let sources = bindings
        .iter()
        .map(|binding| bundle.source(&binding.source).map_err(fail))
        .collect::<Result<Vec<_>, _>>()?;
    for program in producers.keys() {
        if !bindings.iter().any(|binding| binding.source == *program) {
            return Err(fail("Unconsumed generated program producer context".into()).into());
        }
    }
    if profile.has_contextual_first_rule()
        && !profile.has_terminal_cardinality_decisions()
        && !producers.is_empty()
    {
        bundle.validate().map_err(fail)?;
        let original = producers
            .get(entry)
            .ok_or_else(|| fail("Missing exact authored producer for V61 program entry".into()))?;
        bundle.source(original).map_err(fail)?;
        let validate = context.validate_authored.ok_or_else(|| {
            Diagnostic::at_source(
                original,
                0,
                1,
                "V61 source programs require a fresh authored-source validator",
            )
        })?;
        validate(bundle, original, limits)?;
    }
    let mut imports: PackageImports<'_> =
        generated_package_imports(bundle, schema.schema(), limits, &sources, producers)?;
    imports.validate_authored = context.validate_authored;
    imports.scalar_conversions = context.conversions;
    imports.authored_source_limits = Some(context.authored_source_limits);
    imports.case_insensitive_keywords = context.options.case_insensitive_keywords;
    imports.parser_backtracking = context.options.parser_backtracking;
    imports.parser_lookahead = context.options.parser_lookahead;
    imports.work_budget = context.work_budget;
    for (binding, source) in bindings.iter().zip(sources) {
        let syntax = syntax::parse(source, limits)?;
        for name in binding.types.keys() {
            if !syntax
                .rules
                .iter()
                .any(|rule| rule.value.name.value == *name)
            {
                return Err(fail("Inferred return names a missing source rule".into()).into());
            }
        }
        if imports
            .inferred_rules
            .insert(syntax.name.value, binding.types.clone())
            .is_some()
        {
            return Err(fail("Duplicate inferred grammar identity".into()).into());
        }
    }
    compile_sources_with_package_imports_prediction_policy(
        bundle,
        entry,
        schema,
        profile,
        limits,
        settings,
        imports,
        None,
        None,
        RecursiveFrontierOrder::Historical,
        None,
        None,
    )
}
fn generated_package_imports<'policy>(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    schema: &Schema,
    limits: SourceLimits,
    sources: &[&intersect_model::definitions::bundle::DefinitionSource],
    producers: &BTreeMap<
        intersect_model::definitions::bundle::SourceId,
        intersect_model::definitions::bundle::SourceId,
    >,
) -> Result<PackageImports<'policy>, Diagnostic> {
    let resources = intersect_model::definitions::resources::ResourceSet::new_with_limits(
        bundle,
        intersect_model::definitions::ecore::ParseLimits {
            source_bytes: limits.source_bytes,
        },
    )
    .map_err(|e| Diagnostic::new("xtext", 0, 1, e.to_string()).with_span(e.span.clone()))?;
    let mut imports = PackageImports {
        inferred_headers: true,
        collect_classifiers: true,
        ..Default::default()
    };
    for source in sources {
        let fail = |message| Diagnostic::at_source(&source.id, 0, source.text.len(), message);
        if bundle.source(&source.id).map_err(fail)? != *source {
            return Err(fail("Missing exact inferred grammar source".into()));
        }
        let syntax = syntax::parse(source, limits)?;
        let producer = producers.get(&source.id).unwrap_or(&source.id);
        if producer != &source.id {
            if !source.dependencies.contains(producer) {
                return Err(fail(
                    "Derived grammar must retain its exact authored producer dependency".into(),
                ));
            }
            let original = bundle.source(producer).map_err(fail)?;
            let original = syntax::parse(original, limits)?;
            let declarations = |syntax: &syntax::Syntax| {
                syntax
                    .metamodels
                    .iter()
                    .map(|entry| {
                        (
                            entry
                                .value
                                .generated_name
                                .as_ref()
                                .map(|name| name.value.clone()),
                            entry.value.uri.value.clone(),
                            entry.value.alias.as_ref().map(|alias| alias.value.clone()),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            if syntax.name.value != original.name.value
                || syntax
                    .parents
                    .iter()
                    .map(|p| &p.value)
                    .ne(original.parents.iter().map(|p| &p.value))
                || declarations(&syntax) != declarations(&original)
            {
                return Err(fail(
                    "Derived grammar changed its authored producer header context".into(),
                ));
            }
            imports
                .setting_sources
                .insert(source.id.clone(), producer.clone());
        }
        for entry in &syntax.metamodels {
            if entry.value.generated_name.is_none() {
                continue;
            }
            let namespace = entry.value.uri.value.to_scalar_string().map_err(fail)?;
            let declaration = resources
                .namespace_binding(&namespace)
                .ok_or_else(|| fail("Unbound generated package".into()))?;
            let generated = bundle.source(&declaration.source).map_err(fail)?;
            if generated.kind != intersect_model::definitions::bundle::SourceKind::Rcore
                || !generated.dependencies.contains(producer)
            {
                return Err(fail(
                    "Generated package must retain its exact grammar dependency".into(),
                ));
            }
        }
    }
    imports.declarations = resources
        .inspect_schema_declarations(
            bundle
                .sources
                .iter()
                .filter(|input| {
                    input.kind == intersect_model::definitions::bundle::SourceKind::Rcore
                })
                .map(|input| &input.id),
            schema,
        )
        .map_err(|error| Diagnostic::at_source(&error.span.source, 0, 1, error.message))?;
    Ok(imports)
}
/// Prepare only explicitly imported pinned reference context. Failed compilation
/// restores the caller's context; repeated compilation never hashes it twice.
pub fn compile_with_reference_context(
    source: &str,
    schema: &mut impl StructureContext,
) -> Result<Grammar, Diagnostic> {
    compile_with_reference_context_and_profile(source, schema, Profile::default())
}

pub fn compile_with_reference_context_and_profile(
    source: &str,
    schema: &mut impl StructureContext,
    profile: Profile,
) -> Result<Grammar, Diagnostic> {
    compile_with_reference_context_and_declaration_limit(source, schema, profile, 128)
}
pub(crate) fn compile_with_reference_context_and_declaration_limit(
    source: &str,
    schema: &mut impl StructureContext,
    profile: Profile,
    declaration_limit: usize,
) -> Result<Grammar, Diagnostic> {
    compile_with_reference_context_and_package_imports(
        source,
        schema,
        profile,
        declaration_limit,
        PackageImports::default(),
    )
}

pub fn compile_with_reference_context_and_package_imports(
    source: &str,
    schema: &mut impl StructureContext,
    profile: Profile,
    declaration_limit: usize,
    package_imports: PackageImports,
) -> Result<Grammar, Diagnostic> {
    if profile.has_terminal_cardinality_decisions() {
        return Err(Diagnostic::new(
            "xtext",
            0,
            1,
            "NativeV63 requires an exact source bundle and language-owned authored-source validation",
        ));
    }
    let tokens = definition_tokens(source, profile, declaration_limit, None)?;
    let mut parser = Parser {
        capture_origins: false,
        authored_type_alias_spelling: profile == Profile::NativeV82,
        allow_keyword_references: false,
        unordered: None,
        explicit_local_scope: matches!(
            profile,
            Profile::NativeV45
                | Profile::NativeV46
                | Profile::NativeV47
                | Profile::NativeV48
                | Profile::NativeV49
                | Profile::NativeV50
                | Profile::NativeV51
                | Profile::NativeV52
                | Profile::NativeV53
                | Profile::NativeV54
                | Profile::NativeV55
                | Profile::NativeV56
                | Profile::NativeV57
                | Profile::NativeV58
                | Profile::NativeV59
                | Profile::NativeV60
                | Profile::NativeV61
                | Profile::NativeV62
                | Profile::NativeV63
                | Profile::NativeV64
                | Profile::NativeV65
                | Profile::NativeV66
                | Profile::NativeV67
                | Profile::NativeV68
                | Profile::NativeV69
                | Profile::NativeV70
                | Profile::NativeV71
                | Profile::NativeV72
                | Profile::NativeV73
                | Profile::NativeV74
                | Profile::NativeV75
                | Profile::NativeV76
                | Profile::NativeV77
                | Profile::NativeV78
                | Profile::NativeV79
                | Profile::NativeV80
                | Profile::NativeV81
                | Profile::NativeV82
        ),
        package_imports: std::rc::Rc::new(package_imports),
        allow_first_predicates: profile.has_parser_prediction(),
        allow_constant_guards: profile.has_constant_guards(),
        compose_group_cardinalities: profile == Profile::NativeV82,
        tokens: tokens.tokens,
        quoted_units: tokens.strings,
        pos: 0,
        depth: 0,
        aliases: BTreeMap::new(),
        metamodel_imports: matches!(
            profile,
            Profile::NativeV20
                | Profile::NativeV21
                | Profile::NativeV22
                | Profile::NativeV23
                | Profile::NativeV24
                | Profile::NativeV25
                | Profile::NativeV26
                | Profile::NativeV27
                | Profile::NativeV28
                | Profile::NativeV29
                | Profile::NativeV30
                | Profile::NativeV31
                | Profile::NativeV32
                | Profile::NativeV33
                | Profile::NativeV34
                | Profile::NativeV35
                | Profile::NativeV36
                | Profile::NativeV37
                | Profile::NativeV38
                | Profile::NativeV39
                | Profile::NativeV40
                | Profile::NativeV41
                | Profile::NativeV42
                | Profile::NativeV43
                | Profile::NativeV44
                | Profile::NativeV45
                | Profile::NativeV46
                | Profile::NativeV47
                | Profile::NativeV48
                | Profile::NativeV49
                | Profile::NativeV50
                | Profile::NativeV51
                | Profile::NativeV52
                | Profile::NativeV53
                | Profile::NativeV54
                | Profile::NativeV55
                | Profile::NativeV56
                | Profile::NativeV57
                | Profile::NativeV58
                | Profile::NativeV59
                | Profile::NativeV60
                | Profile::NativeV61
                | Profile::NativeV62
                | Profile::NativeV63
                | Profile::NativeV64
                | Profile::NativeV65
                | Profile::NativeV66
                | Profile::NativeV67
                | Profile::NativeV68
                | Profile::NativeV69
                | Profile::NativeV70
                | Profile::NativeV71
                | Profile::NativeV72
                | Profile::NativeV73
                | Profile::NativeV74
                | Profile::NativeV75
                | Profile::NativeV76
                | Profile::NativeV77
                | Profile::NativeV78
                | Profile::NativeV79
                | Profile::NativeV80
                | Profile::NativeV81
                | Profile::NativeV82
        ),
        hidden: None,
    };
    parser.header(schema.schema()).map_err(|error| {
        let at = parser
            .tokens
            .get(parser.pos.saturating_sub(1))
            .map_or(0, |token| token.start);
        Diagnostic::new("xtext", at, at + 1, error)
    })?;
    let mut context = schema.reference_context();
    let schema = &mut context;
    let result = (|| {
        if parser
            .aliases
            .values()
            .flatten()
            .any(|namespace| namespace == intersect_model::definitions::ecore::ECORE)
        {
            install_reference_top(schema).map_err(|error| Diagnostic::new("xtext", 0, 1, error))?;
        }
        schema
            .validate_reference_top()
            .map_err(|error| Diagnostic::new("xtext", 0, 1, error))?;
        compile_with_setting_declarations(
            source,
            schema,
            profile,
            declaration_limit,
            Vec::new(),
            std::rc::Rc::clone(&parser.package_imports),
        )
    })();
    if result.is_ok() {
        context.commit();
    }
    result
}

/// Prepare the canonical Ecore EObject reference context before binding exact
/// provider contracts for a grammar that imports Ecore. This changes the schema
/// revision once; ordinary grammar compilation uses the same idempotent operation.
/// It neither admits grammar constructs nor installs providers.
pub fn prepare_ecore_reference_context(schema: &mut impl StructureContext) -> Result<(), String> {
    let mut context = schema.reference_context();
    context.enable_eobject_references()?;
    context.commit();
    Ok(())
}

fn install_reference_top(schema: &mut ReferenceContextTransaction<'_>) -> Result<(), String> {
    schema.enable_eobject_references()
}

pub fn compile(source: &str, schema: &Schema) -> Result<Grammar, Diagnostic> {
    compile_with_profile(source, schema, Profile::default())
}

pub fn compile_with_profile(
    source: &str,
    schema: &Schema,
    profile: Profile,
) -> Result<Grammar, Diagnostic> {
    if profile.has_terminal_cardinality_decisions() {
        return Err(Diagnostic::new(
            "xtext",
            0,
            1,
            "NativeV63 requires an exact source bundle and language-owned authored-source validation",
        ));
    }
    compile_with_declaration_limit(source, schema, profile, 128)
}
fn compile_with_declaration_limit(
    source: &str,
    schema: &Schema,
    profile: Profile,
    declaration_limit: usize,
) -> Result<Grammar, Diagnostic> {
    compile_with_setting_declarations(
        source,
        schema,
        profile,
        declaration_limit,
        Vec::new(),
        Default::default(),
    )
}

/// Analyze one exact Xtext source with explicit computed-setting requirements.
/// This admits grammar structure only; a language host must install matching
/// providers and preserve these requirements during source/archive replay.
pub fn compile_with_settings(
    source: &intersect_model::definitions::bundle::DefinitionSource,
    schema: &Schema,
    profile: Profile,
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    contracts: &[intersect_model::definitions::setting::ComputedSettingContract],
) -> Result<Grammar, Diagnostic> {
    if profile.has_terminal_cardinality_decisions() {
        return Err(Diagnostic::at_source(
            &source.id,
            0,
            1,
            "NativeV63 requires language-owned authored-source validation",
        ));
    }
    validate_setting_contracts(source, schema, profile, bundle, contracts)?;
    let mut grammar = compile_with_setting_declarations(
        &source.text,
        schema,
        profile,
        128,
        contracts.to_vec(),
        Default::default(),
    )
    .map_err(|mut diagnostic| {
        diagnostic.source = source.id.uri.clone();
        if profile.has_contextual_first_rule() {
            diagnostic.with_source(&source.id)
        } else {
            diagnostic
        }
    })?;
    for span in grammar.declaration_sources.values_mut() {
        span.source = source.id.clone();
    }
    Ok(grammar)
}
pub(crate) fn validate_setting_contracts(
    source: &intersect_model::definitions::bundle::DefinitionSource,
    schema: &Schema,
    profile: Profile,
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    contracts: &[intersect_model::definitions::setting::ComputedSettingContract],
) -> Result<(), Diagnostic> {
    let error =
        |message: String| Diagnostic::new(&source.id.uri, 0, 1, message).with_context(&source.id);
    if !profile.has_computed_settings() {
        return Err(error(
            "Computed setting admission requires NativeV12".into(),
        ));
    }
    bundle.validate().map_err(error)?;
    if source.kind != intersect_model::definitions::bundle::SourceKind::Xtext
        || !bundle.sources.contains(source)
    {
        return Err(error(
            "Missing exact Xtext source for computed settings".into(),
        ));
    }
    let mut members = BTreeSet::new();
    for contract in contracts {
        contract.validate(schema, bundle).map_err(error)?;
        if !contract.sources.contains(&source.id) {
            return Err(error(
                "Computed setting contract omits the Xtext source".into(),
            ));
        }
        if !members.insert((&contract.class, &contract.feature)) {
            return Err(error(
                "Duplicate computed setting receiver/member contract".into(),
            ));
        }
    }
    Ok(())
}
fn compile_with_setting_declarations(
    source: &str,
    schema: &Schema,
    profile: Profile,
    declaration_limit: usize,
    contracts: Vec<intersect_model::definitions::setting::ComputedSettingContract>,
    package_imports: std::rc::Rc<PackageImports<'_>>,
) -> Result<Grammar, Diagnostic> {
    let registry = package_imports.scalar_conversions;
    let (mut grammar, _, spans, at, singleton_ranges) = parse_declarations_with_singletons(
        source,
        schema,
        profile,
        (false, false),
        None,
        declaration_limit,
        package_imports,
    )?;
    grammar.computed_settings = contracts;
    grammar.admit_assignment_conversions(schema, registry);
    if profile.has_rule_conversions() {
        let source = intersect_model::definitions::bundle::DefinitionSource::new(
            "xtext",
            intersect_model::definitions::bundle::SourceKind::Xtext,
            source,
        );
        grammar.declaration_sources = spans
            .into_iter()
            .map(|(name, span)| {
                (
                    name,
                    intersect_model::definitions::bundle::SourceSpan {
                        source: source.id.clone(),
                        start: span.start,
                        end: span.end,
                    },
                )
            })
            .collect();
    }
    if profile.has_contextual_first_rule() {
        let authored = intersect_model::definitions::bundle::DefinitionSource::new(
            "xtext",
            intersect_model::definitions::bundle::SourceKind::Xtext,
            source,
        );
        let syntax = syntax::parse(
            &authored,
            SourceLimits {
                source_bytes: source.len(),
                declarations: declaration_limit,
            },
        )?;
        first_rule::validate_compiled(
            &syntax,
            (profile == Profile::NativeV82).then_some(source),
            &grammar,
            schema,
            Default::default(),
        )?;
    }
    let mut singleton_sources = unordered::SingletonSources::new();
    if !singleton_ranges.is_empty() {
        let digest =
            intersect_model::definitions::bundle::SourceId::for_text("xtext", source).sha256;
        singleton_sources.insert(digest, singleton_ranges);
    }
    analyze_declarations_prediction_policy(
        &mut grammar,
        schema,
        true,
        None,
        None,
        RecursiveFrontierOrder::Historical,
        None,
        None,
        &LexicalAdditions::default(),
        &singleton_sources,
    )
    .map_err(|error| Diagnostic::new("xtext", at, at + 1, error.message))?;
    Ok(grammar)
}

#[cfg(test)]
type ParsedDeclarations = (
    Grammar,
    Option<String>,
    BTreeMap<String, std::ops::Range<usize>>,
    usize,
);
#[cfg(test)]
fn parse_declarations(
    source: &str,
    schema: &Schema,
    profile: Profile,
    composition: bool,
    inherited_grammar: Option<&Grammar>,
    declaration_limit: usize,
    package_imports: std::rc::Rc<PackageImports<'_>>,
) -> Result<ParsedDeclarations, Diagnostic> {
    let (grammar, parent, spans, at, _) = parse_declarations_with_singletons(
        source,
        schema,
        profile,
        (composition, false),
        inherited_grammar,
        declaration_limit,
        package_imports,
    )?;
    Ok((grammar, parent, spans, at))
}

type ParsedDeclarationsWithSingletons = (
    Grammar,
    Option<String>,
    BTreeMap<String, std::ops::Range<usize>>,
    usize,
    unordered::SingletonRanges,
);
fn parse_declarations_with_singletons(
    source: &str,
    schema: &Schema,
    profile: Profile,
    (composition, prefer_compact_unordered): (bool, bool),
    inherited_grammar: Option<&Grammar>,
    declaration_limit: usize,
    package_imports: std::rc::Rc<PackageImports<'_>>,
) -> Result<ParsedDeclarationsWithSingletons, Diagnostic> {
    let tokens = definition_tokens(source, profile, declaration_limit, inherited_grammar)?;
    let mut p = Parser {
        capture_origins: profile.has_durable_documents(),
        authored_type_alias_spelling: profile == Profile::NativeV82,
        allow_keyword_references: profile == Profile::NativeV82,
        unordered: profile.has_unordered_groups().then(|| {
            Box::new(unordered::ParserState {
                simplify_single_member: profile == Profile::NativeV82,
                ..Default::default()
            })
        }),
        explicit_local_scope: matches!(
            profile,
            Profile::NativeV45
                | Profile::NativeV46
                | Profile::NativeV47
                | Profile::NativeV48
                | Profile::NativeV49
                | Profile::NativeV50
                | Profile::NativeV51
                | Profile::NativeV52
                | Profile::NativeV53
                | Profile::NativeV54
                | Profile::NativeV55
                | Profile::NativeV56
                | Profile::NativeV57
                | Profile::NativeV58
                | Profile::NativeV59
                | Profile::NativeV60
                | Profile::NativeV61
                | Profile::NativeV62
                | Profile::NativeV63
                | Profile::NativeV64
                | Profile::NativeV65
                | Profile::NativeV66
                | Profile::NativeV67
                | Profile::NativeV68
                | Profile::NativeV69
                | Profile::NativeV70
                | Profile::NativeV71
                | Profile::NativeV72
                | Profile::NativeV73
                | Profile::NativeV74
                | Profile::NativeV75
                | Profile::NativeV76
                | Profile::NativeV77
                | Profile::NativeV78
                | Profile::NativeV79
                | Profile::NativeV80
                | Profile::NativeV81
                | Profile::NativeV82
        ),
        package_imports,
        allow_first_predicates: profile.has_parser_prediction(),
        allow_constant_guards: profile.has_constant_guards(),
        compose_group_cardinalities: profile == Profile::NativeV82,
        tokens: tokens.tokens,
        quoted_units: tokens.strings,
        pos: 0,
        depth: 0,
        aliases: BTreeMap::new(),
        metamodel_imports: matches!(
            profile,
            Profile::NativeV20
                | Profile::NativeV21
                | Profile::NativeV22
                | Profile::NativeV23
                | Profile::NativeV24
                | Profile::NativeV25
                | Profile::NativeV26
                | Profile::NativeV27
                | Profile::NativeV28
                | Profile::NativeV29
                | Profile::NativeV30
                | Profile::NativeV31
                | Profile::NativeV32
                | Profile::NativeV33
                | Profile::NativeV34
                | Profile::NativeV35
                | Profile::NativeV36
                | Profile::NativeV37
                | Profile::NativeV38
                | Profile::NativeV39
                | Profile::NativeV40
                | Profile::NativeV41
                | Profile::NativeV42
                | Profile::NativeV43
                | Profile::NativeV44
                | Profile::NativeV45
                | Profile::NativeV46
                | Profile::NativeV47
                | Profile::NativeV48
                | Profile::NativeV49
                | Profile::NativeV50
                | Profile::NativeV51
                | Profile::NativeV52
                | Profile::NativeV53
                | Profile::NativeV54
                | Profile::NativeV55
                | Profile::NativeV56
                | Profile::NativeV57
                | Profile::NativeV58
                | Profile::NativeV59
                | Profile::NativeV60
                | Profile::NativeV61
                | Profile::NativeV62
                | Profile::NativeV63
                | Profile::NativeV64
                | Profile::NativeV65
                | Profile::NativeV66
                | Profile::NativeV67
                | Profile::NativeV68
                | Profile::NativeV69
                | Profile::NativeV70
                | Profile::NativeV71
                | Profile::NativeV72
                | Profile::NativeV73
                | Profile::NativeV74
                | Profile::NativeV75
                | Profile::NativeV76
                | Profile::NativeV77
                | Profile::NativeV78
                | Profile::NativeV79
                | Profile::NativeV80
                | Profile::NativeV81
                | Profile::NativeV82
        ),
        hidden: None,
    };
    let mut error_span = None;
    let result = (|| {
        let SourceHeader { name, parent, .. } = p.source_header(schema, composition)?;
        let grammar_name = name.clone();
        if let Some(unordered) = &mut p.unordered {
            unordered.namespace = unordered::namespace(&name);
        }
        if p.hidden.is_none() {
            p.hidden = inherited_grammar.and_then(|grammar| grammar.hidden.clone());
        }
        // Xtext flattening gives a parentless grammar an empty policy. Exact
        // composition has already resolved any parent and its effective policy.
        // The single-source common.Terminals shortcut has no retained parent:
        // do not invent its hidden tokens or silently treat it as parentless.
        if matches!(
            profile,
            Profile::NativeV49
                | Profile::NativeV50
                | Profile::NativeV51
                | Profile::NativeV52
                | Profile::NativeV53
                | Profile::NativeV54
                | Profile::NativeV55
                | Profile::NativeV56
                | Profile::NativeV57
                | Profile::NativeV58
                | Profile::NativeV59
                | Profile::NativeV60
                | Profile::NativeV61
                | Profile::NativeV62
                | Profile::NativeV63
                | Profile::NativeV64
                | Profile::NativeV65
                | Profile::NativeV66
                | Profile::NativeV67
                | Profile::NativeV68
                | Profile::NativeV69
                | Profile::NativeV70
                | Profile::NativeV71
                | Profile::NativeV72
                | Profile::NativeV73
                | Profile::NativeV74
                | Profile::NativeV75
                | Profile::NativeV76
                | Profile::NativeV77
                | Profile::NativeV78
                | Profile::NativeV79
                | Profile::NativeV80
                | Profile::NativeV81
                | Profile::NativeV82
        ) && p.hidden.is_none()
            && (composition || parent.is_none())
        {
            p.hidden = Some(Vec::new());
        }
        if profile.has_lexical_prediction() && p.hidden.is_none() {
            return Err("Predictive lexical profile requires an explicit hidden policy".into());
        }
        if p.hidden.is_some() && profile.is_workbench() {
            return Err("Explicit lexical policy requires the native Xtext profile".into());
        }
        let mut nominal_return_bytes = p
            .package_imports
            .authored_source_limits
            .unwrap_or_default()
            .source_bytes;
        let mut nominal_return_records = declaration_limit;
        let mut rules = BTreeMap::new();
        let mut terminals = BTreeMap::new();
        let mut pending_unordered = Vec::new();
        let mut entry = String::new();
        let mut spans = BTreeMap::new();
        let mut final_rules = BTreeSet::new();
        while p.pos < p.tokens.len() {
            let declaration_start = p.tokens[p.pos].start;
            let mut override_declared = false;
            let mut final_declared = false;
            let mut exported = false;
            while p.eat("@") {
                if !profile.has_parser_overrides() {
                    return Err("Rule annotations require the contextual native profile".into());
                }
                let annotation = p.name()?;
                match annotation.as_str() {
                    "Override" => {
                        if !composition {
                            return Err(
                                "@Override requires an exact inherited parser declaration".into()
                            );
                        }
                        override_declared = true;
                    }
                    "Final"
                        if matches!(
                            profile,
                            Profile::NativeV19
                                | Profile::NativeV20
                                | Profile::NativeV21
                                | Profile::NativeV22
                                | Profile::NativeV23
                                | Profile::NativeV24
                                | Profile::NativeV25
                                | Profile::NativeV26
                                | Profile::NativeV27
                                | Profile::NativeV28
                                | Profile::NativeV29
                                | Profile::NativeV30
                                | Profile::NativeV31
                                | Profile::NativeV32
                                | Profile::NativeV33
                                | Profile::NativeV34
                                | Profile::NativeV35
                                | Profile::NativeV36
                                | Profile::NativeV37
                                | Profile::NativeV38
                                | Profile::NativeV39
                                | Profile::NativeV40
                                | Profile::NativeV41
                                | Profile::NativeV42
                                | Profile::NativeV43
                                | Profile::NativeV44
                                | Profile::NativeV45
                                | Profile::NativeV46
                                | Profile::NativeV47
                                | Profile::NativeV48
                                | Profile::NativeV49
                                | Profile::NativeV50
                                | Profile::NativeV51
                                | Profile::NativeV52
                                | Profile::NativeV53
                                | Profile::NativeV54
                                | Profile::NativeV55
                                | Profile::NativeV56
                                | Profile::NativeV57
                                | Profile::NativeV58
                                | Profile::NativeV59
                                | Profile::NativeV60
                                | Profile::NativeV61
                                | Profile::NativeV62
                                | Profile::NativeV63
                                | Profile::NativeV64
                                | Profile::NativeV65
                                | Profile::NativeV66
                                | Profile::NativeV67
                                | Profile::NativeV68
                                | Profile::NativeV69
                                | Profile::NativeV70
                                | Profile::NativeV71
                                | Profile::NativeV72
                                | Profile::NativeV73
                                | Profile::NativeV74
                                | Profile::NativeV75
                                | Profile::NativeV76
                                | Profile::NativeV77
                                | Profile::NativeV78
                                | Profile::NativeV79
                                | Profile::NativeV80
                                | Profile::NativeV81
                                | Profile::NativeV82
                        ) =>
                    {
                        final_declared = true
                    }
                    "Exported" if profile == Profile::NativeV82 => exported = true,
                    // The authored syntax retains extension annotations and
                    // their locations. They do not change the parser program.
                    _ if profile == Profile::NativeV82 => {}
                    _ => return Err(format!("Unsupported rule annotation {annotation}")),
                }
                if !matches!(
                    profile,
                    Profile::NativeV19
                        | Profile::NativeV20
                        | Profile::NativeV21
                        | Profile::NativeV22
                        | Profile::NativeV23
                        | Profile::NativeV24
                        | Profile::NativeV25
                        | Profile::NativeV26
                        | Profile::NativeV27
                        | Profile::NativeV28
                        | Profile::NativeV29
                        | Profile::NativeV30
                        | Profile::NativeV31
                        | Profile::NativeV32
                        | Profile::NativeV33
                        | Profile::NativeV34
                        | Profile::NativeV35
                        | Profile::NativeV36
                        | Profile::NativeV37
                        | Profile::NativeV38
                        | Profile::NativeV39
                        | Profile::NativeV40
                        | Profile::NativeV41
                        | Profile::NativeV42
                        | Profile::NativeV43
                        | Profile::NativeV44
                        | Profile::NativeV45
                        | Profile::NativeV46
                        | Profile::NativeV47
                        | Profile::NativeV48
                        | Profile::NativeV49
                        | Profile::NativeV50
                        | Profile::NativeV51
                        | Profile::NativeV52
                        | Profile::NativeV53
                        | Profile::NativeV54
                        | Profile::NativeV55
                        | Profile::NativeV56
                        | Profile::NativeV57
                        | Profile::NativeV58
                        | Profile::NativeV59
                        | Profile::NativeV60
                        | Profile::NativeV61
                        | Profile::NativeV62
                        | Profile::NativeV63
                        | Profile::NativeV64
                        | Profile::NativeV65
                        | Profile::NativeV66
                        | Profile::NativeV67
                        | Profile::NativeV68
                        | Profile::NativeV69
                        | Profile::NativeV70
                        | Profile::NativeV71
                        | Profile::NativeV72
                        | Profile::NativeV73
                        | Profile::NativeV74
                        | Profile::NativeV75
                        | Profile::NativeV76
                        | Profile::NativeV77
                        | Profile::NativeV78
                        | Profile::NativeV79
                        | Profile::NativeV80
                        | Profile::NativeV81
                        | Profile::NativeV82
                ) {
                    break;
                }
            }
            if p.eat("terminal") {
                if override_declared && !profile.has_terminal_overrides() {
                    return Err("Terminal overrides are unsupported".into());
                }
                if profile.is_workbench() {
                    return Err("Terminal declarations require the native Xtext profile".into());
                }
                let start = p.tokens[p.pos - 1].start;
                let fragment = p.eat("fragment");
                if fragment && p.hidden.is_none() {
                    return Err("Terminal fragments require explicit lexical policy".into());
                }
                let terminal = p.name()?;
                if final_declared {
                    final_rules.insert(terminal.clone());
                }
                if p.hidden.is_none()
                    && [
                        "ID",
                        "STRING",
                        "INT",
                        "WS",
                        "ML_COMMENT",
                        "SL_COMMENT",
                        "ANY_OTHER",
                    ]
                    .contains(&terminal.as_str())
                {
                    return Err(
                        "Overriding inherited terminals requires unsupported lexical prediction"
                            .into(),
                    );
                }
                let mut datatype = Datatype::EString;
                let mut nominal_return = None;
                let mut enumeration = None;
                if p.eat("returns") {
                    let name = p.type_name()?;
                    let (namespace, local) =
                        imported_type(&name, &p.aliases, schema, profile, &p.package_imports)?;
                    if namespace == intersect_model::definitions::ecore::ECORE
                        && local == "EInt"
                        && profile.has_lexical_prediction()
                    {
                        datatype = Datatype::EInt;
                    } else if profile.has_builtin_scalar_returns()
                        && namespace == intersect_model::definitions::ecore::ECORE
                        && let Some(codec) =
                            intersect_model::definitions::scalars::Builtin::named(local)
                    {
                        // Explicit and implicit EString are the same terminal return type.
                        datatype = if profile == Profile::NativeV82
                            && codec == intersect_model::definitions::scalars::Builtin::EString
                        {
                            Datatype::EString
                        } else {
                            Datatype::Builtin(codec)
                        };
                    } else if matches!(
                        profile,
                        Profile::NativeV47
                            | Profile::NativeV48
                            | Profile::NativeV49
                            | Profile::NativeV50
                            | Profile::NativeV51
                            | Profile::NativeV52
                            | Profile::NativeV53
                            | Profile::NativeV54
                            | Profile::NativeV55
                            | Profile::NativeV56
                            | Profile::NativeV57
                            | Profile::NativeV58
                            | Profile::NativeV59
                            | Profile::NativeV60
                            | Profile::NativeV61
                            | Profile::NativeV62
                            | Profile::NativeV63
                            | Profile::NativeV64
                            | Profile::NativeV65
                            | Profile::NativeV66
                            | Profile::NativeV67
                            | Profile::NativeV68
                            | Profile::NativeV69
                            | Profile::NativeV70
                            | Profile::NativeV71
                            | Profile::NativeV72
                            | Profile::NativeV73
                            | Profile::NativeV74
                            | Profile::NativeV75
                            | Profile::NativeV76
                            | Profile::NativeV77
                            | Profile::NativeV78
                            | Profile::NativeV79
                            | Profile::NativeV80
                            | Profile::NativeV81
                            | Profile::NativeV82
                    ) && enum_rules::key(schema, namespace, local).is_ok()
                    {
                        datatype = Datatype::Enum;
                        enumeration = Some(enum_rules::key(schema, namespace, local)?.to_owned());
                    } else if profile.has_durable_documents()
                        && let Some((_, declaration)) = self::nominal_return(
                            schema,
                            &p.package_imports,
                            namespace,
                            local,
                            profile,
                            &mut nominal_return_bytes,
                            &mut nominal_return_records,
                        )?
                    {
                        datatype = Datatype::Nominal;
                        nominal_return = Some(declaration);
                    } else if namespace != intersect_model::definitions::ecore::ECORE
                        || local != "EString"
                    {
                        return Err(
                            "Custom terminals currently require EString return types".into()
                        );
                    }
                }
                p.require(":")?;
                let mut program = terminals::parse(
                    &mut p,
                    format!("{name}::{terminal}"),
                    start,
                    fragment,
                    profile,
                )?;
                spans.insert(terminal.clone(), declaration_start..program.end);
                program.datatype = datatype;
                program.nominal_return = nominal_return;
                program.enumeration = enumeration;
                program.override_declared = override_declared;
                if rules.len() + terminals.len() >= declaration_limit {
                    return Err("Grammar rule budget exceeded".into());
                }
                if rules.contains_key(&terminal)
                    || terminals.insert(terminal.clone(), program).is_some()
                {
                    return Err(format!("Duplicate rule {terminal}"));
                }
                continue;
            }
            if p.eat("enum") {
                if !profile.has_enum_rules() {
                    return Err("Unsupported Xtext declaration enum".into());
                }
                if override_declared && !profile.has_typed_overrides() {
                    return Err("Enum rule annotations are unsupported".into());
                }
                let name = p.name()?;
                if profile != Profile::NativeV82 && ["ID", "STRING", "INT"].contains(&name.as_str())
                {
                    return Err("Enum rules shadowing common terminals are unsupported".into());
                }
                if final_declared {
                    final_rules.insert(name.clone());
                }
                let inferred_name = p.package_imports.inferred_headers.then_some(name.as_str());
                let bound = p
                    .package_imports
                    .inferred_rules
                    .get(&grammar_name)
                    .and_then(|rules| rules.get(&name))
                    .cloned();
                let mut rule = enum_rules::parse(
                    &mut p,
                    schema,
                    profile,
                    inferred_name,
                    bound.as_ref(),
                    &mut error_span,
                )?;
                rule.override_declared = override_declared;
                if rules.len() + terminals.len() >= declaration_limit {
                    return Err("Grammar rule budget exceeded".into());
                }
                if terminals.contains_key(&name) || rules.contains_key(&name) {
                    return Err(format!("Duplicate rule {name}"));
                }
                spans.insert(name.clone(), declaration_start..p.tokens[p.pos - 1].end);
                rules.insert(name, rule);
                continue;
            }
            let fragment = p.eat("fragment");
            if fragment && profile.is_workbench() {
                return Err("Parser fragments require the native Xtext profile".into());
            }
            let escaped_rule = p.peek("^");
            let rule = p.name()?;
            if final_declared {
                final_rules.insert(rule.clone());
            }
            if !escaped_rule
                && ["terminal", "enum", "fragment", "generate", "import"].contains(&rule.as_str())
            {
                return Err(format!("Unsupported Xtext declaration {rule}"));
            }
            let wildcard = fragment && p.eat("*");
            let inferred_source = p.package_imports.inferred_rules.contains_key(&grammar_name);
            // Ordinary NativeV82 also validates the fragment against the
            // authored caller types before compiling the source.
            if wildcard
                && !inferred_source
                && !(profile == Profile::NativeV82 && p.package_imports.validate_authored.is_some())
            {
                return Err("Wildcard fragments require source-bound native inference".into());
            }
            let explicit_return = !wildcard && p.eat("returns");
            let bound = p
                .package_imports
                .inferred_rules
                .get(&grammar_name)
                .and_then(|rules| rules.get(&rule))
                .cloned();
            let inferred_return = !explicit_return
                && !wildcard
                && bound.is_none()
                && (!fragment || profile == Profile::NativeV82)
                && profile.has_return_inference();
            // Relaxing the header requirement for explicit local TypeRefs must
            // not invent a default package for the separate inference path.
            if inferred_return
                && matches!(
                    profile,
                    Profile::NativeV45
                        | Profile::NativeV46
                        | Profile::NativeV47
                        | Profile::NativeV48
                        | Profile::NativeV49
                        | Profile::NativeV50
                        | Profile::NativeV51
                        | Profile::NativeV52
                        | Profile::NativeV53
                        | Profile::NativeV54
                        | Profile::NativeV55
                        | Profile::NativeV56
                        | Profile::NativeV57
                        | Profile::NativeV58
                        | Profile::NativeV59
                        | Profile::NativeV60
                        | Profile::NativeV61
                        | Profile::NativeV62
                        | Profile::NativeV63
                        | Profile::NativeV64
                        | Profile::NativeV65
                        | Profile::NativeV66
                        | Profile::NativeV67
                        | Profile::NativeV68
                        | Profile::NativeV69
                        | Profile::NativeV70
                        | Profile::NativeV71
                        | Profile::NativeV72
                        | Profile::NativeV73
                        | Profile::NativeV74
                        | Profile::NativeV75
                        | Profile::NativeV76
                        | Profile::NativeV77
                        | Profile::NativeV78
                        | Profile::NativeV79
                        | Profile::NativeV80
                        | Profile::NativeV81
                        | Profile::NativeV82
                )
                && !p
                    .aliases
                    .values()
                    .flatten()
                    .any(|namespace| namespace == &schema.uri)
            {
                return Err("Inferred returns require an explicit selected EPackage import".into());
            }
            let class = if wildcard {
                String::new()
            } else if explicit_return {
                p.type_name()?
            } else if fragment && bound.is_none() && !inferred_return {
                return Err("Parser fragments currently require explicit returns".into());
            } else {
                rule.clone()
            };
            let (namespace, name) = if wildcard {
                ("", "")
            } else if !explicit_return && bound.is_some() {
                let (namespace, name) = bound.as_ref().ok_or("Missing checked inferred return")?;
                (namespace.as_str(), name.as_str())
            } else if inferred_return {
                (schema.uri.as_str(), class.as_str())
            } else {
                imported_type(&class, &p.aliases, schema, profile, &p.package_imports)?
            };
            let mut nominal_return = None;
            let (class, datatype) = if wildcard {
                (String::new(), None)
            } else if inferred_return && fragment {
                // The complete call graph can still classify the body as scalar.
                // Keep an object fallback only from an unaliased authored import.
                let mut classes = p
                    .aliases
                    .get("")
                    .into_iter()
                    .flatten()
                    .filter_map(|ns| imported_class_key(schema, ns, &rule).ok());
                let class = match (classes.next(), classes.next()) {
                    (Some(key), None) => key.to_owned(),
                    _ => String::new(),
                };
                (class, None)
            } else if inferred_return {
                (rule.clone(), None)
            } else if namespace == intersect_model::definitions::ecore::ECORE
                && name == "EBoolean"
                && profile.has_rule_conversions()
            {
                if fragment && !inferred_source && profile != Profile::NativeV82 {
                    return Err("Datatype parser fragments are unsupported".into());
                }
                (String::new(), Some(Datatype::EBoolean))
            } else if namespace == intersect_model::definitions::ecore::ECORE
                && name == "EDouble"
                && profile.has_double_rules()
            {
                if fragment && !inferred_source && profile != Profile::NativeV82 {
                    return Err("Datatype parser fragments are unsupported".into());
                }
                (String::new(), Some(Datatype::EDouble))
            } else if namespace == intersect_model::definitions::ecore::ECORE && name == "EString" {
                if profile.is_workbench() {
                    return Err("Datatype parser rules require the native Xtext profile".into());
                }
                if fragment && !inferred_source && profile != Profile::NativeV82 {
                    return Err("Datatype parser fragments are unsupported".into());
                }
                (String::new(), Some(Datatype::EString))
            } else if profile.has_builtin_scalar_returns()
                && namespace == intersect_model::definitions::ecore::ECORE
                && let Some(codec) = intersect_model::definitions::scalars::Builtin::named(name)
            {
                if fragment && !inferred_source && profile != Profile::NativeV82 {
                    return Err("Datatype parser fragments are unsupported".into());
                }
                (String::new(), Some(Datatype::Builtin(codec)))
            } else if matches!(
                profile,
                Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) && enum_rules::key(schema, namespace, name).is_ok()
            {
                if fragment && !inferred_source && profile != Profile::NativeV82 {
                    return Err("Datatype parser fragments are unsupported".into());
                }
                (
                    enum_rules::key(schema, namespace, name)?.to_owned(),
                    Some(Datatype::Enum),
                )
            } else if profile.has_durable_documents()
                && let Some((key, declaration)) = self::nominal_return(
                    schema,
                    &p.package_imports,
                    namespace,
                    name,
                    profile,
                    &mut nominal_return_bytes,
                    &mut nominal_return_records,
                )?
            {
                if fragment && profile != Profile::NativeV82 {
                    return Err("Nominal datatype parser fragments are unsupported".into());
                }
                nominal_return = Some(declaration);
                // A declared classifier may have several closed applications.
                // In that case the assignment selects the runtime datatype.
                (key.unwrap_or_default().to_owned(), Some(Datatype::Nominal))
            } else {
                (
                    imported_class_key(schema, namespace, name)?.to_owned(),
                    None,
                )
            };
            if profile != Profile::NativeV82
                && datatype.is_some()
                && ["ID", "STRING", "INT"].contains(&rule.as_str())
            {
                return Err("Datatype rules shadowing common terminals are unsupported".into());
            }
            let hidden = if profile.has_scoped_hidden_tokens() && p.eat("hidden") {
                p.require("(")?;
                let mut hidden = Vec::new();
                if !p.peek(")") {
                    loop {
                        if hidden.len() >= 128 {
                            return Err("Hidden terminal budget exceeded".into());
                        }
                        let name = p.name()?;
                        if hidden.contains(&name) {
                            return Err(format!("Duplicate hidden terminal {name}"));
                        }
                        hidden.push(name);
                        if !p.eat(",") {
                            break;
                        }
                    }
                }
                p.require(")")?;
                Some(hidden)
            } else {
                None
            };
            p.require(":")?;
            let mut body = match p.expression(profile.has_full_syntactic_predicates())? {
                Some(body) => body,
                // A whole rule with no retained body is non-executable. Keep the
                // existing failure primitive for false-only specialization seeds;
                // do not turn it into an epsilon parser. Upstream whole-rule
                // generation obstructions remain separately unqualified evidence.
                None => Expr {
                    kind: Kind::Alternative(vec![]),
                    first_set_predicated: false,
                    original_range: None,
                    prediction_path: None,
                    cardinality: '1',
                },
            };
            bind_reference_types(&mut body, schema, &p.aliases, profile, &p.package_imports)?;
            if let Some(unordered) = &mut p.unordered {
                for pending in &mut unordered.pending {
                    for member in &mut pending.members {
                        bind_reference_types(
                            member,
                            schema,
                            &p.aliases,
                            profile,
                            &p.package_imports,
                        )?;
                    }
                }
            }
            p.require(";")?;
            spans.insert(rule.clone(), declaration_start..p.tokens[p.pos - 1].end);
            if entry.is_empty() && !fragment {
                entry = rule.clone();
            }
            if terminals.contains_key(&rule) {
                return Err(format!("Duplicate rule {rule}"));
            }
            if rules.len() + terminals.len() >= declaration_limit {
                return Err("Grammar rule budget exceeded".into());
            }
            if rules
                .insert(
                    rule.clone(),
                    Rule {
                        hidden,
                        enum_literals: BTreeMap::new(),
                        enum_unit_literals: Vec::new(),
                        inferred_return,
                        override_declared,
                        exported,
                        datatype,
                        specialized_entry: false,
                        specialized_converter: None,
                        nominal_return,
                        fragment,
                        wildcard,
                        class,
                        body,
                    },
                )
                .is_some()
            {
                return Err(format!("Duplicate rule {rule}"));
            }
            if let Some(state) = &mut p.unordered
                && !state.pending.is_empty()
            {
                pending_unordered.push((rule, p.pos, std::mem::take(&mut state.pending)));
            }
        }
        // A member can call a later terminal or inherit it. Local declarations
        // take precedence, matching the effective grammar after composition.
        let inherited_terminals = inherited_grammar
            .into_iter()
            .flat_map(|grammar| &grammar.terminals)
            .filter(|(name, _)| !rules.contains_key(*name) && !terminals.contains_key(*name));
        let terminal_tokens = if pending_unordered.is_empty() {
            BTreeSet::new()
        } else {
            terminals
                .iter()
                .chain(inherited_terminals)
                .filter(|(_, terminal)| !terminal.fragment)
                .map(|(name, _)| name.as_str())
                .collect()
        };
        let mut unordered_reserve = 0;
        let native_v82 = profile == Profile::NativeV82;
        if native_v82 {
            // The composition check also counts retained parent declarations,
            // including shadowed rules. Give them room before expanding subsets.
            unordered_reserve = inherited_grammar.map_or(0, sources::retained_count)
                + pending_unordered
                    .iter()
                    .flat_map(|(_, _, groups)| groups)
                    .map(unordered::Pending::compact_declaration_cost)
                    .sum::<usize>();
        }
        for (rule, end, pending) in pending_unordered {
            if native_v82 {
                unordered_reserve -= pending
                    .iter()
                    .map(unordered::Pending::compact_declaration_cost)
                    .sum::<usize>();
            }
            let remaining = declaration_limit.saturating_sub(rules.len() + terminals.len());
            let mut parent = rules
                .remove(&rule)
                .ok_or("Missing unordered parent declaration")?;
            let lowered = unordered::lower(
                pending,
                &mut parent,
                &terminal_tokens,
                |name| {
                    if name == rule || terminals.contains_key(name) || unordered::generated(name) {
                        return None;
                    }
                    rules
                        .get(name)
                        .or_else(|| inherited_grammar.and_then(|grammar| grammar.rules.get(name)))
                        .and_then(unordered::opening_fragment_body)
                },
                (remaining, unordered_reserve),
                p.package_imports.work_budget.units(),
                (
                    native_v82,
                    p.package_imports
                        .parser_lookahead
                        .is_some_and(|limit| limit > 0),
                    prefer_compact_unordered,
                ),
            )
            .inspect_err(|_| p.pos = end)?;
            rules.insert(rule.clone(), parent);
            let span = spans
                .get(&rule)
                .ok_or("Missing unordered declaration span")?
                .clone();
            for (name, generated) in lowered {
                spans.insert(name.clone(), span.clone());
                if rules.insert(name, generated).is_some() {
                    return Err("Generated unordered rule collision".into());
                }
            }
        }
        if entry.is_empty()
            && (!composition
                || !matches!(
                    profile,
                    Profile::NativeV51
                        | Profile::NativeV52
                        | Profile::NativeV53
                        | Profile::NativeV54
                        | Profile::NativeV55
                        | Profile::NativeV56
                        | Profile::NativeV57
                        | Profile::NativeV58
                        | Profile::NativeV59
                        | Profile::NativeV60
                        | Profile::NativeV61
                        | Profile::NativeV62
                        | Profile::NativeV63
                        | Profile::NativeV64
                        | Profile::NativeV65
                        | Profile::NativeV66
                        | Profile::NativeV67
                        | Profile::NativeV68
                        | Profile::NativeV69
                        | Profile::NativeV70
                        | Profile::NativeV71
                        | Profile::NativeV72
                        | Profile::NativeV73
                        | Profile::NativeV74
                        | Profile::NativeV75
                        | Profile::NativeV76
                        | Profile::NativeV77
                        | Profile::NativeV78
                        | Profile::NativeV79
                        | Profile::NativeV80
                        | Profile::NativeV81
                        | Profile::NativeV82
                )
                || (rules.is_empty() && terminals.is_empty()))
            && !(composition
                && matches!(
                    profile,
                    Profile::NativeV50
                        | Profile::NativeV51
                        | Profile::NativeV52
                        | Profile::NativeV53
                        | Profile::NativeV54
                        | Profile::NativeV55
                        | Profile::NativeV56
                        | Profile::NativeV57
                        | Profile::NativeV58
                        | Profile::NativeV59
                        | Profile::NativeV60
                        | Profile::NativeV61
                        | Profile::NativeV62
                        | Profile::NativeV63
                        | Profile::NativeV64
                        | Profile::NativeV65
                        | Profile::NativeV66
                        | Profile::NativeV67
                        | Profile::NativeV68
                        | Profile::NativeV69
                        | Profile::NativeV70
                        | Profile::NativeV71
                        | Profile::NativeV72
                        | Profile::NativeV73
                        | Profile::NativeV74
                        | Profile::NativeV75
                        | Profile::NativeV76
                        | Profile::NativeV77
                        | Profile::NativeV78
                        | Profile::NativeV79
                        | Profile::NativeV80
                        | Profile::NativeV81
                        | Profile::NativeV82
                )
                && rules.is_empty()
                && !terminals.is_empty())
            && !(composition
                && parent.is_some()
                && matches!(
                    profile,
                    Profile::NativeV43
                        | Profile::NativeV44
                        | Profile::NativeV45
                        | Profile::NativeV46
                        | Profile::NativeV47
                        | Profile::NativeV48
                        | Profile::NativeV49
                        | Profile::NativeV50
                        | Profile::NativeV51
                        | Profile::NativeV52
                        | Profile::NativeV53
                        | Profile::NativeV54
                        | Profile::NativeV55
                        | Profile::NativeV56
                        | Profile::NativeV57
                        | Profile::NativeV58
                        | Profile::NativeV59
                        | Profile::NativeV60
                        | Profile::NativeV61
                        | Profile::NativeV62
                        | Profile::NativeV63
                        | Profile::NativeV64
                        | Profile::NativeV65
                        | Profile::NativeV66
                        | Profile::NativeV67
                        | Profile::NativeV68
                        | Profile::NativeV69
                        | Profile::NativeV70
                        | Profile::NativeV71
                        | Profile::NativeV72
                        | Profile::NativeV73
                        | Profile::NativeV74
                        | Profile::NativeV75
                        | Profile::NativeV76
                        | Profile::NativeV77
                        | Profile::NativeV78
                        | Profile::NativeV79
                        | Profile::NativeV80
                        | Profile::NativeV81
                        | Profile::NativeV82
                ))
        {
            return Err("Grammar requires a parser rule".into());
        }
        let singleton_ranges = p
            .unordered
            .as_mut()
            .map(|state| std::mem::take(&mut state.singleton_ranges))
            .unwrap_or_default();
        let grammar = Grammar {
            call_depth: None,
            analysis_work_budget: p.package_imports.work_budget,
            case_insensitive_keywords: p.package_imports.case_insensitive_keywords,
            parser_backtracking: p.package_imports.parser_backtracking,
            parser_lookahead: p.package_imports.parser_lookahead,
            parameterized_rules: BTreeSet::new(),
            final_rules,
            computed_settings: Vec::new(),
            assignment_conversions: BTreeMap::new(),
            profile,
            name,
            entry,
            rules,
            terminals,
            hidden: p.hidden.clone(),
            lexical_prediction: None,
            parser_prediction: None,
            declaration_sources: BTreeMap::new(),
            terminal_order: Vec::new(),
            keyword_aliases: BTreeMap::new(),
            shadowed_declarations: BTreeMap::new(),
        };
        let at = p.tokens.get(p.pos.saturating_sub(1)).map_or(0, |t| t.start);
        Ok((grammar, parent, spans, at, singleton_ranges))
    })();
    result.map_err(|e| {
        let span = error_span.unwrap_or_else(|| {
            let at = p.tokens.get(p.pos.saturating_sub(1)).map_or(0, |t| t.start);
            at..at + 1
        });
        Diagnostic::new("xtext", span.start, span.end, e)
    })
}
/// Analyze a complete effective grammar after all source declarations are known.
/// Keeping this shared stage separate allows inherited calls to resolve only
/// after composition, without validating a parent as an independent language.
struct RelatedAdmissionDiagnostic {
    declaration: Option<String>,
    range: std::ops::Range<usize>,
    message: String,
}

struct AnalysisError {
    declaration: Option<String>,
    // Producer ownership is independent of legacy diagnostic range selection.
    producer_declaration: Option<String>,
    // An authored expression range within the source of the declaration.
    range: Option<std::ops::Range<usize>>,
    message: String,
    related: Option<Vec<RelatedAdmissionDiagnostic>>,
}
impl From<String> for AnalysisError {
    fn from(message: String) -> Self {
        Self {
            related: None,
            declaration: None,
            producer_declaration: None,
            range: None,
            message,
        }
    }
}
impl From<&str> for AnalysisError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}
#[derive(Clone, Copy)]
struct AnalysisObservation<'a> {
    observation: &'a admission_observation::PredictionObservation,
    recursive_work: Option<&'a admission_observation::RecursiveAnalysisCounters>,
    // Stack-only optional sidecar; never retained by Grammar/ParserPrediction.
    adjacent_work: Option<&'a admission_observation::AdjacentWorkObservation>,
    entry: &'a intersect_model::definitions::bundle::SourceId,
    stage: admission_observation::RunStage,
}
fn observe_phase<T, E>(
    result: Result<T, E>,
    grammar: &Grammar,
    context: Option<AnalysisObservation<'_>>,
    phase: admission_observation::Phase,
    owner: Option<&str>,
    decision: Option<&str>,
) -> Result<T, E> {
    if result.is_err()
        && let Some(context) = context
    {
        // Resolve only a real effective declaration. Never infer an origin from
        // byte offsets, an error string or a parser-state number.
        let owner = owner.and_then(|name| {
            grammar
                .declaration_sources
                .get(name)
                .map(|span| (name, span))
        });
        context
            .observation
            .returned_error(context.entry, context.stage, phase, owner, decision);
    }
    result
}
fn analyze_terminal_parent(grammar: &mut Grammar) -> Result<(), AnalysisError> {
    analyze_terminal_parent_observed(grammar, None)
}
fn analyze_terminal_parent_observed(
    grammar: &mut Grammar,
    observation: Option<AnalysisObservation<'_>>,
) -> Result<(), AnalysisError> {
    let prepared = terminals::prepare_for_grammar(grammar, &LexicalAdditions::default());
    observe_phase(
        prepared,
        grammar,
        observation,
        admission_observation::Phase::TerminalPreparation,
        None,
        None,
    )?;
    observe_phase(
        terminals::check(grammar),
        grammar,
        observation,
        admission_observation::Phase::TerminalCheck,
        None,
        None,
    )?;
    analyze_lexical_prediction(grammar, observation, &LexicalAdditions::default())
}

/// Extra lexer input derived from satisfiable authored Boolean contexts.
#[derive(Default)]
struct LexicalAdditions {
    keywords: BTreeSet<String>,
    unit_keywords: BTreeSet<Vec<u16>>,
    parser_terminals: BTreeSet<String>,
}

fn analyze_lexical_prediction(
    grammar: &mut Grammar,
    observation: Option<AnalysisObservation<'_>>,
    lexical: &LexicalAdditions,
) -> Result<(), AnalysisError> {
    if grammar.profile.has_lexical_prediction() {
        let prediction = observe_phase(
            LexerPrediction::compile(grammar, lexical),
            grammar,
            observation,
            admission_observation::Phase::LexicalProgram,
            None,
            None,
        )?;
        // NativeV82 keeps shadowed declarations in the executable grammar.
        // Token prediction still gives earlier alternatives priority.
        if matches!(
            grammar.profile,
            Profile::NativeV48
                | Profile::NativeV49
                | Profile::NativeV50
                | Profile::NativeV51
                | Profile::NativeV52
                | Profile::NativeV53
                | Profile::NativeV54
                | Profile::NativeV55
                | Profile::NativeV56
                | Profile::NativeV57
                | Profile::NativeV58
                | Profile::NativeV59
                | Profile::NativeV60
                | Profile::NativeV61
                | Profile::NativeV62
                | Profile::NativeV63
                | Profile::NativeV64
                | Profile::NativeV65
                | Profile::NativeV66
                | Profile::NativeV67
                | Profile::NativeV68
                | Profile::NativeV69
                | Profile::NativeV70
                | Profile::NativeV71
                | Profile::NativeV72
                | Profile::NativeV73
                | Profile::NativeV74
                | Profile::NativeV75
                | Profile::NativeV76
                | Profile::NativeV77
                | Profile::NativeV78
                | Profile::NativeV79
                | Profile::NativeV80
                | Profile::NativeV81
        ) && let Some(name) = observe_phase(
            prediction.unreachable_terminal(),
            grammar,
            observation,
            admission_observation::Phase::LexicalReachability,
            None,
            None,
        )? {
            return observe_phase(
                Err(AnalysisError {
                    related: None,
                    declaration: Some(name.into()),
                    producer_declaration: None,
                    range: None,
                    message: format!(
                        "Unreachable terminal {name}: lexical prediction always selects an earlier alternative"
                    ),
                }),
                grammar,
                observation,
                admission_observation::Phase::LexicalReachability,
                Some(name),
                None,
            );
        }
        grammar.lexical_prediction = Some(prediction);
    }
    Ok(())
}
fn analyze_grammar(grammar: &mut Grammar, schema: &Schema) -> Result<(), AnalysisError> {
    analyze_declarations(grammar, schema, true)
}
fn analyze_parent(grammar: &mut Grammar, schema: &Schema) -> Result<(), AnalysisError> {
    analyze_declarations(grammar, schema, false)
}
fn analyze_declarations(
    grammar: &mut Grammar,
    schema: &Schema,
    executable: bool,
) -> Result<(), AnalysisError> {
    analyze_declarations_observed(grammar, schema, executable, None)
}
fn analyze_declarations_observed(
    grammar: &mut Grammar,
    schema: &Schema,
    executable: bool,
    observation: Option<AnalysisObservation<'_>>,
) -> Result<(), AnalysisError> {
    analyze_declarations_prefix_inspected(grammar, schema, executable, observation, None)
}

#[allow(clippy::too_many_arguments)] // Explicit transient diagnostic; old facades pass None.
fn analyze_declarations_prefix_inspected(
    grammar: &mut Grammar,
    schema: &Schema,
    executable: bool,
    observation: Option<AnalysisObservation<'_>>,
    prefix: Option<&SourcePrefixDiagnostic<'_>>,
) -> Result<(), AnalysisError> {
    analyze_declarations_prefix_inspected_frontier_selected(
        grammar,
        schema,
        executable,
        observation,
        prefix,
        RecursiveFrontierOrder::Historical,
    )
}
#[allow(clippy::too_many_arguments)] // Same worker plus explicit transient search order.
fn analyze_declarations_prefix_inspected_frontier_selected(
    grammar: &mut Grammar,
    schema: &Schema,
    executable: bool,
    observation: Option<AnalysisObservation<'_>>,
    prefix: Option<&SourcePrefixDiagnostic<'_>>,
    order: RecursiveFrontierOrder,
) -> Result<(), AnalysisError> {
    analyze_declarations_prefix_inspected_frontier_selected_pool(
        grammar,
        schema,
        executable,
        observation,
        prefix,
        order,
        None,
    )
}
#[allow(clippy::too_many_arguments)] // One transient caller-owned diagnostic; same worker.
fn analyze_declarations_prefix_inspected_frontier_selected_pool(
    grammar: &mut Grammar,
    schema: &Schema,
    executable: bool,
    observation: Option<AnalysisObservation<'_>>,
    prefix: Option<&SourcePrefixDiagnostic<'_>>,
    order: RecursiveFrontierOrder,
    pool: Option<&admission_observation::pool_blocks::CompilerPoolDiagnostic>,
) -> Result<(), AnalysisError> {
    analyze_declarations_prediction_policy(
        grammar,
        schema,
        executable,
        observation,
        prefix,
        order,
        pool,
        None,
        &LexicalAdditions::default(),
        &unordered::SingletonSources::default(),
    )
}
#[allow(clippy::too_many_arguments)]
fn analyze_declarations_prediction_policy(
    grammar: &mut Grammar,
    schema: &Schema,
    executable: bool,
    observation: Option<AnalysisObservation<'_>>,
    prefix: Option<&SourcePrefixDiagnostic<'_>>,
    order: RecursiveFrontierOrder,
    pool: Option<&admission_observation::pool_blocks::CompilerPoolDiagnostic>,
    mut runtime: Option<&mut RuntimeGuardedAdmission>,
    lexical: &LexicalAdditions,
    singleton_sources: &unordered::SingletonSources,
) -> Result<(), AnalysisError> {
    let work_budget = runtime
        .as_ref()
        .map_or(grammar.analysis_work_budget, |a| a.work_budget());
    grammar.call_depth = runtime.as_ref().map(|a| a.call_depth());
    if grammar.profile == Profile::NativeV82 && !grammar.is_terminal_call("ID") {
        for rule in grammar.rules.values_mut() {
            lower_parser_id_references(&mut rule.body);
        }
    }
    let inferred = datatype::infer(grammar, schema);
    observe_phase(
        inferred,
        grammar,
        observation,
        admission_observation::Phase::DatatypeInference,
        None,
        None,
    )?;
    let prepared = terminals::prepare_for_grammar(grammar, lexical);
    observe_phase(
        prepared,
        grammar,
        observation,
        admission_observation::Phase::TerminalPreparation,
        None,
        None,
    )?;
    observe_phase(
        terminals::check(grammar),
        grammar,
        observation,
        admission_observation::Phase::TerminalCheck,
        None,
        None,
    )?;
    // FIRST/FOLLOW and deferred choice discovery need the same token identity
    // as runtime when authored keywords differ only by case.
    if grammar.case_insensitive_keywords {
        analyze_lexical_prediction(grammar, observation, lexical)?;
    }
    let mut guarded_optionals = BTreeMap::new();
    let guarded_repeats = if grammar.profile == Profile::NativeV82 {
        let prepared = guarded_repeat::prepare(grammar, runtime.is_none(), work_budget.units())?;
        for (name, rule) in &mut grammar.rules {
            require_guarded_optional_bodies(
                &mut rule.body,
                &format!("rule/{name}"),
                &prepared,
                &mut guarded_optionals,
            );
        }
        prepared
    } else {
        guarded_repeat::Prepared::default()
    };
    let entry_checked = (|| -> Result<(), AnalysisError> {
        if executable
            && grammar
                .rules
                .get(&grammar.entry)
                .ok_or("Missing parser entry")?
                .datatype
                .is_some()
        {
            return Err("Scalar parser entry execution is unsupported".into());
        }
        Ok(())
    })();
    observe_phase(
        entry_checked,
        grammar,
        observation,
        admission_observation::Phase::EntryCategory,
        Some(&grammar.entry),
        None,
    )?;
    if grammar.profile.has_unordered_groups() {
        observe_phase(
            unordered::check(grammar, work_budget.units()),
            grammar,
            observation,
            admission_observation::Phase::FragmentCycles,
            None,
            None,
        )?;
    }
    observe_phase(
        follow::check_fragment_cycles(grammar, work_budget),
        grammar,
        observation,
        admission_observation::Phase::FragmentCycles,
        None,
        None,
    )?;
    let emitted_rules =
        (grammar.profile == Profile::NativeV82).then(|| emitted_parser_rules(grammar));
    if let Some(emitted_rules) = &emitted_rules {
        let quantified = unordered::quantified::check(
            grammar,
            singleton_sources,
            emitted_rules,
            work_budget.units(),
        );
        let owner = quantified
            .as_ref()
            .err()
            .and_then(|error| error.producer_declaration.as_deref());
        let _ = observe_phase(
            quantified.as_ref().map(|_| ()),
            grammar,
            observation,
            admission_observation::Phase::PredictionCheck,
            owner,
            None,
        );
        quantified?;
        for &name in emitted_rules {
            if name == grammar.entry || unordered::generated(name) {
                continue;
            }
            let Some(rule) = grammar.rules.get(name) else {
                continue;
            };
            // A datatype specialization can lower to an empty alternative
            // list. A surviving nullable branch still has a parser body.
            let erased_datatype = rule.datatype.is_some()
                && matches!(&rule.body.kind, Kind::Alternative(arms) if arms.is_empty());
            if erased_datatype || erased_parser_body(&rule.body) {
                return observe_phase(
                    Err(AnalysisError {
                        related: None,
                        declaration: Some(name.into()),
                        producer_declaration: Some(name.into()),
                        range: rule.body.original_range.clone(),
                        message:
                            "A called parser rule has an empty body after guard specialization"
                                .into(),
                    }),
                    grammar,
                    observation,
                    admission_observation::Phase::PredictionCheck,
                    Some(name),
                    None,
                );
            }
        }
    }
    let check_left_recursion = |name: &str, body: &Expr| {
        let mut seen = [name.to_owned()].into();
        observe_phase(
            check_left(body, grammar, &mut seen, work_budget),
            grammar,
            observation,
            admission_observation::Phase::LeftRecursion,
            Some(name),
            None,
        )
    };
    if grammar.profile == Profile::NativeV82 {
        // Check scalar cycles before a caller tries to compute its FIRST set.
        for (name, rule) in &grammar.rules {
            if rule.datatype.is_some() {
                check_left_recursion(name, &rule.body)?;
            }
        }
    }

    let mut deferred_predictions = BTreeSet::new();
    let mut scoped_empty_repeats =
        (runtime.is_none() && grammar.profile == Profile::NativeV82).then(BTreeSet::new);
    let mut required_calls = None;
    let mut repeat_certificates = None;
    let mut replacement_failure: Option<AnalysisError> = None;
    for (name, rule) in &grammar.rules {
        let checked = (|| -> Result<(), AnalysisError> {
            if rule.exported && (rule.wildcard || rule.datatype.is_some()) {
                return Err("@Exported requires a parser rule with an object return type".into());
            }
            if grammar.profile.is_workbench() {
                check_legacy_profile(&rule.body)?;
            }
            actions::check(rule, schema, grammar)?;
            if replacement_failure.is_some() {
                return Ok(());
            }
            if rule.datatype.is_some() {
                datatype::check(&rule.body, schema, grammar)?;
                if grammar.profile != Profile::NativeV82 && first(&rule.body, grammar, 0)?.1 {
                    return Err("Nullable datatype parser rules are unsupported".into());
                }
            } else if rule.wildcard {
                // No declared classifier exists. Caller contexts below validate
                // every reachable body through the same assignment admission.
            } else if rule.uses_current_flow(grammar) {
                // Current-object flow and assignments were checked together above.
            } else if rule.is_dispatch(grammar) {
                if grammar.profile.is_workbench() {
                    return Err(
                        "Unassigned parser dispatch requires the native Xtext profile".into(),
                    );
                }
                check_dispatch(&rule.body, &rule.class, schema, grammar)?;
            } else {
                check_expr(
                    &rule.body,
                    rule.construction_class(),
                    schema,
                    grammar,
                    false,
                )?;
            }
            if grammar.profile != Profile::NativeV82 || rule.datatype.is_none() {
                check_left_recursion(name, &rule.body)?;
            }
            if emitted_rules
                .as_ref()
                .is_none_or(|rules| rules.contains(name.as_str()))
            {
                observe_phase(
                    check_prediction(
                        &rule.body,
                        grammar,
                        &format!("rule/{name}"),
                        &mut deferred_predictions,
                        &mut scoped_empty_repeats,
                        &guarded_repeats,
                        work_budget,
                    ),
                    grammar,
                    observation,
                    admission_observation::Phase::PredictionCheck,
                    Some(name),
                    None,
                )?;
            }
            Ok(())
        })();
        let checked = observe_phase(
            checked,
            grammar,
            observation,
            admission_observation::Phase::RuleConstruction,
            Some(name),
            None,
        )
        .map_err(|mut failure| {
            failure.declaration = Some(name.clone());
            failure
        });
        if let Err(mut failure) = checked {
            let Some(related) = failure.related.take() else {
                return Err(replacement_failure.unwrap_or(failure));
            };
            if let Some(first) = &mut replacement_failure {
                let extras = first.related.get_or_insert_with(Vec::new);
                if let Some(range) = failure.range {
                    extras.push(RelatedAdmissionDiagnostic {
                        declaration: Some(name.clone()),
                        range,
                        message: failure.message,
                    });
                }
                extras.extend(related.into_iter().map(|mut issue| {
                    issue.declaration = Some(name.clone());
                    issue
                }));
            } else {
                failure.related = Some(related);
                replacement_failure = Some(failure);
            }
        }
    }
    if let Some(failure) = replacement_failure {
        return Err(failure);
    }
    if grammar.rules.values().any(|rule| rule.fragment) {
        observe_phase(
            check_fragment_callers(grammar, schema, observation, work_budget),
            grammar,
            observation,
            admission_observation::Phase::FragmentCallers,
            None,
            None,
        )?;
    }
    if matches!(
        grammar.profile,
        Profile::NativeV34
            | Profile::NativeV35
            | Profile::NativeV36
            | Profile::NativeV37
            | Profile::NativeV38
            | Profile::NativeV39
            | Profile::NativeV40
            | Profile::NativeV41
            | Profile::NativeV42
            | Profile::NativeV43
            | Profile::NativeV44
            | Profile::NativeV45
            | Profile::NativeV46
            | Profile::NativeV47
            | Profile::NativeV48
            | Profile::NativeV49
            | Profile::NativeV50
            | Profile::NativeV51
            | Profile::NativeV52
            | Profile::NativeV53
            | Profile::NativeV54
            | Profile::NativeV55
            | Profile::NativeV56
            | Profile::NativeV57
            | Profile::NativeV58
            | Profile::NativeV59
            | Profile::NativeV60
            | Profile::NativeV61
            | Profile::NativeV62
            | Profile::NativeV63
            | Profile::NativeV64
            | Profile::NativeV65
            | Profile::NativeV66
            | Profile::NativeV67
            | Profile::NativeV68
            | Profile::NativeV69
            | Profile::NativeV70
            | Profile::NativeV71
            | Profile::NativeV72
            | Profile::NativeV73
            | Profile::NativeV74
            | Profile::NativeV75
            | Profile::NativeV76
            | Profile::NativeV77
            | Profile::NativeV78
            | Profile::NativeV79
            | Profile::NativeV80
            | Profile::NativeV81
            | Profile::NativeV82
    ) || grammar
        .rules
        .values()
        .any(|rule| rule.fragment || rule.datatype.is_some())
    {
        observe_phase(
            if matches!(
                grammar.profile,
                Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) {
                (if let Some(runtime) = runtime.as_deref_mut() {
                    follow::check_required_calls_certified_runtime(
                        grammar,
                        &mut deferred_predictions,
                        observation,
                        prefix,
                        Some(runtime),
                    )
                } else if let Some(prefix) = prefix {
                    follow::check_required_calls_certified_prefix_inspected(
                        grammar,
                        &mut deferred_predictions,
                        observation,
                        Some(prefix),
                    )
                } else {
                    follow::check_required_calls_certified(
                        grammar,
                        &mut deferred_predictions,
                        observation,
                    )
                })
                .map(|(calls, remaining, repeats)| {
                    required_calls = Some((calls, remaining));
                    repeat_certificates = Some(repeats);
                })
            } else if grammar.profile.has_required_object_call_certificates() {
                follow::check_required_calls(grammar, &mut deferred_predictions, observation)
                    .map(|pending| required_calls = Some(pending))
            } else if observation.is_some() {
                follow::check_observed(grammar, &mut deferred_predictions, observation)
            } else {
                follow::check(grammar, &mut deferred_predictions)
            },
            grammar,
            observation,
            admission_observation::Phase::Follow,
            None,
            None,
        )?;
    }
    if !grammar.case_insensitive_keywords {
        analyze_lexical_prediction(grammar, observation, lexical)?;
    }
    if grammar.profile.has_parser_prediction() {
        let mut predicates = BTreeSet::new();
        let capture_recovery = grammar.profile.has_durable_documents();
        for (name, rule) in &mut grammar.rules {
            if unordered::required_state(name, &rule.body) {
                predicates.insert(format!("rule/{name}"));
            }
            bind_prediction_paths(
                &mut rule.body,
                &format!("rule/{name}"),
                &mut predicates,
                capture_recovery,
            );
        }
        let prediction = if let Some(admission) = runtime.as_deref_mut() {
            ParserPrediction::compile_runtime_guarded_linear_repeats(
                grammar,
                &predicates,
                observation,
                repeat_certificates.as_mut(),
                admission,
            )
        } else if order != RecursiveFrontierOrder::Historical || pool.is_some() {
            ParserPrediction::compile_with_recursive_frontier_order_pool(
                grammar,
                &predicates,
                grammar.profile.has_recursive_predicates(),
                observation,
                repeat_certificates.as_mut(),
                order,
                pool,
            )
        } else if let Some(certificates) = repeat_certificates.as_mut() {
            ParserPrediction::compile_certified_repeats(
                grammar,
                &predicates,
                grammar.profile.has_recursive_predicates(),
                observation,
                certificates,
            )
        } else if let Some(context) = observation {
            ParserPrediction::compile_observed(
                grammar,
                &predicates,
                grammar.profile.has_recursive_predicates(),
                context,
            )
        } else if grammar.profile.has_recursive_predicates() {
            ParserPrediction::compile_with_recursive_first_predicates(grammar, &predicates)
        } else {
            ParserPrediction::compile_with_first_predicates(grammar, &predicates)
        };
        let mut prediction = observe_phase(
            prediction,
            grammar,
            observation,
            admission_observation::Phase::ParserProgram,
            None,
            None,
        )?;
        // One selected finite pool covers this complete deferred-decision
        // phase, including admitted-record revalidation. It is separate from
        // the earlier parser/static pool and the required_calls pool below.
        // Source qualification and fallback never reset it per decision.
        let mut deferred_remaining = work_budget.units();
        let emitted_rules =
            (grammar.profile == Profile::NativeV82).then(|| emitted_parser_rules(grammar));
        prediction.bind_nullable_call_choices(
            grammar,
            &guarded_repeats.nullable_choices,
            &mut deferred_remaining,
        )?;
        let mut bound_choices = BTreeSet::new();
        for (path, may_shadow_exit) in guarded_optionals {
            if !emitted_decision(emitted_rules.as_ref(), &path) {
                continue;
            }
            let owner = path.split('/').nth(1);
            let choice = observe_phase(
                prediction.bind_guarded_optional_exit(
                    &path,
                    grammar,
                    may_shadow_exit,
                    guarded_repeats.ordered_repeat_choice(&path),
                    &mut deferred_remaining,
                ),
                grammar,
                observation,
                admission_observation::Phase::PredictionCheck,
                owner,
                Some(&path),
            )
            .map_err(|message| AnalysisError {
                related: None,
                declaration: owner.map(str::to_owned),
                producer_declaration: None,
                range: None,
                message,
            })?;
            if let Some(choice) = choice {
                bound_choices.insert(choice);
            }
        }
        prediction.bind_guarded_repeat_rules(
            grammar,
            &guarded_repeats.rules,
            &mut deferred_remaining,
        )?;
        let scoped_local_optionals = if let Some(repeats) = scoped_empty_repeats {
            prediction.bind_scoped_empty_repeats(grammar, &repeats, &mut deferred_remaining)?
        } else {
            BTreeSet::new()
        };
        let lookahead = grammar.parser_lookahead.and_then(std::num::NonZeroU32::new);
        if grammar.profile == Profile::NativeV82
            && runtime.is_none()
            && lookahead.is_none()
            && !grammar.parser_backtracking
        {
            prediction.bind_guarded_recursive_optional_joins(grammar, &mut deferred_remaining)?;
            for path in &deferred_predictions {
                if emitted_decision(emitted_rules.as_ref(), path)
                    && !bound_choices.contains(path)
                    && prediction.bind_guarded_token_extension(
                        path,
                        grammar,
                        &mut deferred_remaining,
                    )?
                {
                    bound_choices.insert(path.clone());
                }
            }
        }
        let extra_lookahead_decisions = if lookahead.is_some() || grammar.parser_backtracking {
            prediction
                .decisions()
                .filter(|path| {
                    if lookahead == Some(std::num::NonZeroU32::MIN) {
                        path.ends_with("/choice") || path.ends_with("/repeat")
                    } else {
                        (grammar.parser_backtracking && path.ends_with("/choice"))
                            || (lookahead.is_some()
                                && path.ends_with("/repeat")
                                && prediction.has_repeat_entry_predicate(path))
                    }
                })
                .map(str::to_owned)
                .collect()
        } else {
            BTreeSet::new()
        };
        for path in deferred_predictions.union(&extra_lookahead_decisions) {
            if !emitted_decision(emitted_rules.as_ref(), path)
                || prediction.is_ordered_unordered_decision(path)
                || scoped_local_optionals.contains(path)
                || bound_choices.contains(path)
                || prediction.is_bound_nullable_choice(path)
            {
                continue;
            }
            // The unordered group selects the member. The selected member
            // repeats on its opening token or probes its local operand.
            if grammar.profile == Profile::NativeV82
                && path.strip_suffix("/repeat").is_some_and(|occurrence| {
                    prediction.unordered_repeat_opening(occurrence).is_some()
                })
                && (!grammar.parser_backtracking
                    || prediction.admit_backtracking_recursive_choice(
                        path,
                        grammar,
                        &mut deferred_remaining,
                    )?)
            {
                continue;
            }
            let deferred = deferred_predictions.contains(path);
            if grammar.parser_backtracking
                && lookahead != Some(std::num::NonZeroU32::MIN)
                && prediction.bind_decision_from_starters(
                    path,
                    grammar,
                    lookahead,
                    true,
                    &mut deferred_remaining,
                )?
            {
                continue;
            }
            if !deferred
                && path.ends_with("/choice")
                && lookahead != Some(std::num::NonZeroU32::MIN)
            {
                continue;
            }
            if let Some(limit) = lookahead {
                let binding = if deferred || limit.get() > 1 {
                    prediction.bind_limited_lookahead(
                        path,
                        grammar,
                        limit,
                        grammar.parser_backtracking,
                        &mut deferred_remaining,
                    )
                } else {
                    prediction.bind_decision_from_starters(
                        path,
                        grammar,
                        lookahead,
                        grammar.parser_backtracking,
                        &mut deferred_remaining,
                    )
                };
                let bound = binding.map_err(|message| AnalysisError {
                    related: None,
                    declaration: path.split('/').nth(1).map(str::to_owned),
                    producer_declaration: None,
                    range: None,
                    message,
                })?;
                if bound || !deferred {
                    continue;
                }
            }
            let recursive_prefix = if grammar.profile == Profile::NativeV82 {
                prediction.check_shared_recursive_prefix(path, grammar, &mut deferred_remaining)
            } else {
                Ok(())
            };
            (if let Err(error) = recursive_prefix {
                if grammar.parser_backtracking
                    && error == parser_prediction::RECURSIVE_PREFIX_CONFLICT
                {
                    prediction
                        .admit_backtracking_recursive_choice(path, grammar, &mut deferred_remaining)
                        .and_then(|admitted| if admitted { Ok(()) } else { Err(error) })
                } else {
                    Err(error)
                }
            } else if let Some(admission) = runtime
                .as_deref_mut()
                .filter(|admission| admission.contains(path))
            {
                admission.validate_decision_with_remaining(
                    grammar,
                    &prediction,
                    path,
                    &mut deferred_remaining,
                )
            } else if matches!(
                grammar.profile,
                Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) {
                if runtime.as_deref().is_some_and(|admission| {
                    admission.policy() == RuntimeGuardedPolicy::InputCheckedCompletionScopes
                }) {
                    runtime
                        .as_deref_mut()
                        .ok_or_else(|| "Missing actual input-checked companion".to_string())
                        .and_then(|admission| {
                            admission.verify_deferred_with_live_choices(
                                grammar,
                                &mut prediction,
                                path,
                                &mut deferred_remaining,
                            )
                        })
                } else if runtime.is_none() && grammar.profile == Profile::NativeV82 {
                    prediction.verify_deferred_decision_with_callee_predicate(
                        path,
                        grammar,
                        &mut deferred_remaining,
                    )
                } else {
                    prediction.verify_nullable_deferred_decision_with_remaining(
                        path,
                        grammar,
                        &mut deferred_remaining,
                    )
                }
            } else if matches!(
                grammar.profile,
                Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) {
                prediction
                    .verify_disjoint_with_bounded_discovery_remaining(path, &mut deferred_remaining)
            } else if grammar.profile == Profile::NativeV55 {
                prediction.verify_disjoint_with_filtered_closures(path)
            } else if grammar.profile == Profile::NativeV54 {
                prediction.verify_disjoint_with_certificates(path)
            } else if grammar.profile == Profile::NativeV53 {
                prediction.verify_disjoint_with_projection(path)
            } else if matches!(
                grammar.profile,
                Profile::NativeV42
                    | Profile::NativeV43
                    | Profile::NativeV44
                    | Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) {
                prediction.verify_disjoint_with_relative_closures(path)
            } else if grammar.profile == Profile::NativeV41 {
                prediction.verify_disjoint_with_cached_closures(path)
            } else if grammar.profile == Profile::NativeV40 {
                prediction.verify_disjoint_with_guard_overapproximation(path)
            } else {
                prediction.verify_disjoint_decision(path)
            })
            .and_then(|()| {
                if runtime.is_none() && grammar.profile == Profile::NativeV82 {
                    prediction.bind_required_repeat_lookahead(path, &mut deferred_remaining)?;
                }
                Ok(())
            })
            .map_err(|message| {
                if let Some(context) = observation {
                    let owner = path.split('/').nth(1).and_then(|name| {
                        grammar
                            .declaration_sources
                            .get(name)
                            .map(|span| (name, span))
                    });
                    context.observation.returned_error(
                        context.entry,
                        context.stage,
                        admission_observation::Phase::DeferredProof,
                        owner,
                        Some(path),
                    );
                    context.observation.parser_measurements(
                        admission_observation::Phase::DeferredProof,
                        work_budget.units().checked_sub(deferred_remaining),
                        None,
                    );
                }
                AnalysisError {
                    related: None,
                    declaration: path.split('/').nth(1).map(str::to_owned),
                    producer_declaration: None,
                    range: None,
                    message,
                }
            })?;
        }
        if grammar.profile == Profile::NativeV82 {
            prediction.bind_full_call_boundaries(grammar, &mut deferred_remaining)?;
        }
        if runtime.is_none() && grammar.profile == Profile::NativeV82 {
            if lookahead.is_none() && !grammar.parser_backtracking {
                prediction.bind_leading_keyword_predicates(grammar, &mut deferred_remaining)?;
            }
            prediction.bind_quantified_choice_continuations(
                grammar,
                &guarded_repeats.quantified_choices,
                &bound_choices,
                &mut deferred_remaining,
            )?;
            prediction
                .bind_scoped_decision_predicates(grammar, &mut deferred_remaining)
                .map_err(|message| AnalysisError {
                    related: None,
                    declaration: None,
                    producer_declaration: None,
                    range: None,
                    message,
                })?;
        }
        if let Some((required, mut remaining)) = required_calls {
            for call in required {
                (if guarded_repeats.rules.contains(&call.callee) {
                    prediction.verify_required_guarded_object_call(
                        &call.path,
                        &call.callee,
                        &mut remaining,
                    )
                } else if matches!(
                    grammar.profile,
                    Profile::NativeV77
                        | Profile::NativeV78
                        | Profile::NativeV79
                        | Profile::NativeV80
                        | Profile::NativeV81
                        | Profile::NativeV82
                ) {
                    if let Some(admission) = runtime.as_deref_mut().filter(|admission| {
                        admission.policy() == RuntimeGuardedPolicy::InputCheckedCompletionScopes
                    }) {
                        prediction.verify_required_object_call_with_source_companion(
                            grammar,
                            &call.owner,
                            &call.path,
                            &call.callee,
                            &mut remaining,
                            Some(admission),
                        )
                    } else {
                        prediction.verify_required_object_call_with_nullable_full_source(
                            grammar,
                            &call.owner,
                            &call.path,
                            &call.callee,
                            &mut remaining,
                        )
                    }
                } else {
                    prediction.verify_required_object_call(&call.path, &call.callee, &mut remaining)
                })
                .map_err(|message| {
                    if let Some(context) = observation {
                        let owner = grammar
                            .declaration_sources
                            .get(&call.owner)
                            .map(|span| (call.owner.as_str(), span));
                        context.observation.returned_error(
                            context.entry,
                            context.stage,
                            admission_observation::Phase::DeferredProof,
                            owner,
                            Some(&call.path),
                        );
                    }
                    AnalysisError {
                        related: None,
                        declaration: Some(call.owner),
                        producer_declaration: None,
                        range: None,
                        message,
                    }
                })?;
            }
        }
        if grammar.parser_backtracking {
            prediction.bind_backtracking_hidden_policies(grammar, &mut deferred_remaining)?;
            prediction.verify_backtracking_operands(&mut deferred_remaining)?;
            prediction.discard_unused_backtracking_operands();
        }
        if runtime.is_none()
            && grammar.profile == Profile::NativeV82
            && lookahead.is_none()
            && !grammar.parser_backtracking
        {
            prediction.bind_cyclic_choices(grammar, &mut deferred_remaining)?;
        }
        grammar.parser_prediction = Some(prediction);
    }
    Ok(())
}

fn check_legacy_profile(expr: &Expr) -> Result<(), String> {
    match &expr.kind {
        Kind::SyntacticPredicate(_) => Err("Full syntactic predicates require NativeV68".into()),
        Kind::Capture { .. } => Err("Assigned-current actions require NativeV5".into()),
        Kind::Action(_) => Err("Simple actions require the native Xtext profile".into()),
        Kind::BooleanAssign { .. } => {
            Err("Boolean assignment requires the native Xtext profile".into())
        }
        Kind::ScalarReference { .. } => {
            Err("Datatype reference spelling requires the native Xtext profile".into())
        }
        Kind::Assign { value, .. } => check_legacy_profile(value),
        Kind::Sequence(items) | Kind::Alternative(items) => {
            for item in items {
                check_legacy_profile(item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

// A fragment's declared return type is a contract, but inherited/generic caller
// features may carry stricter constraints. Reuse assignment admission per actual
// caller class, caching pairs instead of exponentially expanding fragment bodies.
enum FragmentCallMode<'g> {
    Legacy,
    Summaries(follow::RuleCallSummaries<'g>),
}
struct FragmentCallContext<'g, 'o> {
    observation: Option<AnalysisObservation<'o>>,
    initial_work: usize,
    mode: FragmentCallMode<'g>,
}
fn check_fragment_callers(
    grammar: &Grammar,
    schema: &Schema,
    observation: Option<AnalysisObservation<'_>>,
    work_budget: GrammarAnalysisWorkBudget,
) -> Result<(), String> {
    let mut checked = BTreeSet::new();
    let mut budget = work_budget.units();
    let mut context = FragmentCallContext {
        observation,
        initial_work: work_budget.units(),
        mode: if grammar.profile.has_fragment_call_summaries() {
            FragmentCallMode::Summaries(follow::RuleCallSummaries::new(grammar))
        } else {
            FragmentCallMode::Legacy
        },
    };
    for (name, rule) in &grammar.rules {
        if rule.uses_current_flow(grammar) || rule.wildcard || rule.datatype.is_some() {
            continue;
        }
        check_fragment_context_observed(
            &rule.body,
            (Some(name), rule.construction_class()),
            grammar,
            schema,
            &mut checked,
            &mut budget,
            &mut context,
        )?;
    }
    Ok(())
}
fn check_fragment_context(
    body: &Expr,
    class: &str,
    grammar: &Grammar,
    schema: &Schema,
    checked: &mut BTreeSet<(String, String)>,
    budget: &mut usize,
) -> Result<(), String> {
    // This original actions.rs facade never opts into the new global analysis.
    let mut context = FragmentCallContext {
        observation: None,
        initial_work: *budget,
        mode: FragmentCallMode::Legacy,
    };
    check_fragment_context_observed(
        body,
        (None, class),
        grammar,
        schema,
        checked,
        budget,
        &mut context,
    )
}
fn check_fragment_context_observed(
    body: &Expr,
    (owner, class): (Option<&str>, &str),
    grammar: &Grammar,
    schema: &Schema,
    checked: &mut BTreeSet<(String, String)>,
    budget: &mut usize,
    context: &mut FragmentCallContext<'_, '_>,
) -> Result<(), String> {
    let mut pending = BTreeSet::new();
    check_fragment_calls(body, (owner, true), grammar, &mut pending, budget, context)?;
    while let Some(name) = pending.pop_first() {
        let Some((owner, fragment)) = grammar
            .rules
            .get_key_value(&name)
            .filter(|(_, target)| target.fragment)
        else {
            continue;
        };
        // A wildcard body is caller-generic, including any nested typed fragment
        // calls. Actual feature existence and value types are admitted by the
        // shared checked model writes during execution, without inventing caller
        // supertypes or changing sealed inherited schemas.
        // Datatype fragments were checked in the scalar rule pass and do
        // not read or write the calling object's features.
        if fragment.wildcard || fragment.is_authored_datatype_fragment(grammar.profile, owner) {
            continue;
        }
        if !checked.insert((class.to_owned(), name)) {
            continue;
        }
        check_expr(&fragment.body, class, schema, grammar, false)?;
        check_fragment_calls(
            &fragment.body,
            (Some(owner), false),
            grammar,
            &mut pending,
            budget,
            context,
        )?;
    }
    Ok(())
}
fn check_fragment_calls(
    body: &Expr,
    (owner, root): (Option<&str>, bool),
    grammar: &Grammar,
    pending: &mut BTreeSet<String>,
    budget: &mut usize,
    context: &mut FragmentCallContext<'_, '_>,
) -> Result<(), String> {
    let initial_work = context.initial_work;
    let observation = context.observation;
    if let FragmentCallMode::Summaries(cache) = &mut context.mode {
        let mut failure = None;
        let sink = if observation.is_some() {
            Some(&mut failure)
        } else {
            None
        };
        let result = cache.extend(owner, pending, budget, sink);
        if let Some(failure) = failure {
            use follow::{CallWalkLimit, SummaryFailure};
            let (remaining, depth) = match failure {
                SummaryFailure::Body(failure) => {
                    (failure.remaining_work, Some(failure.syntax_depth))
                }
                SummaryFailure::Lookup { remaining_work }
                | SummaryFailure::Edge { remaining_work }
                | SummaryFailure::Retention { remaining_work } => (remaining_work, None),
            };
            let decision = match (root, failure) {
                (
                    true,
                    SummaryFailure::Body(follow::CallWalkFailure {
                        reason: CallWalkLimit::Work,
                        ..
                    }),
                ) => "root-body-calls/work-limit",
                (true, SummaryFailure::Body(_)) => "root-body-calls/syntax-depth-limit",
                (
                    false,
                    SummaryFailure::Body(follow::CallWalkFailure {
                        reason: CallWalkLimit::Work,
                        ..
                    }),
                ) => "fragment-body-calls/work-limit",
                (false, SummaryFailure::Body(_)) => "fragment-body-calls/syntax-depth-limit",
                (true, SummaryFailure::Lookup { .. }) => "root-body-calls/cache-lookup-work-limit",
                (false, SummaryFailure::Lookup { .. }) => {
                    "fragment-body-calls/cache-lookup-work-limit"
                }
                (true, SummaryFailure::Edge { .. }) => "root-body-calls/cache-edge-work-limit",
                (false, SummaryFailure::Edge { .. }) => "fragment-body-calls/cache-edge-work-limit",
                (true, SummaryFailure::Retention { .. }) => {
                    "root-body-calls/cache-retention-work-limit"
                }
                (false, SummaryFailure::Retention { .. }) => {
                    "fragment-body-calls/cache-retention-work-limit"
                }
            };
            let result = observe_phase(
                result,
                grammar,
                observation,
                admission_observation::Phase::FragmentCallScan,
                owner,
                Some(decision),
            );
            if let Some(observation) = observation {
                observation
                    .observation
                    .fragment_call_measurements(initial_work - remaining, depth);
            }
            return result;
        }
        return result;
    }
    let Some(context) = observation else {
        return follow::calls(body, pending, budget);
    };
    let mut failure = None;
    let result = follow::calls_with_failure(body, pending, budget, Some(&mut failure));
    if let Some(failure) = failure {
        use follow::CallWalkLimit::{SyntaxDepth, Work};
        let decision = match (root, failure.reason) {
            (true, Work) => "root-body-calls/work-limit",
            (true, SyntaxDepth) => "root-body-calls/syntax-depth-limit",
            (false, Work) => "fragment-body-calls/work-limit",
            (false, SyntaxDepth) => "fragment-body-calls/syntax-depth-limit",
        };
        let result = observe_phase(
            result,
            grammar,
            observation,
            admission_observation::Phase::FragmentCallScan,
            owner,
            Some(decision),
        );
        context.observation.fragment_call_measurements(
            initial_work - failure.remaining_work,
            Some(failure.syntax_depth),
        );
        return result;
    }
    result
}
fn check_dispatch(
    expr: &Expr,
    class: &str,
    schema: &Schema,
    grammar: &Grammar,
) -> Result<(), String> {
    match &expr.kind {
        Kind::UnitLiteral(_) => {}
        Kind::SyntacticPredicate(value) => check_dispatch(value, class, schema, grammar)?,
        Kind::Call(name) => {
            if grammar.profile == Profile::NativeV82 && is_unassigned_scalar_call(name, grammar) {
                return Ok(());
            }
            if grammar.is_implicit_terminal_call(name) {
                return Err("Unassigned terminal calls are unsupported".into());
            }
            let target = grammar
                .rules
                .get(name)
                .ok_or_else(|| format!("Unknown rule {name}"))?;
            if !schema.conforms(&target.class, class) {
                return Err(format!(
                    "Dispatch return type mismatch: {} does not conform to {class}",
                    target.class
                ));
            }
            if grammar.profile != Profile::NativeV82 && first(&target.body, grammar, 0)?.1 {
                return Err(format!("Nullable dispatch target {name} is unsupported"));
            }
        }
        Kind::Sequence(items) | Kind::Alternative(items) => {
            for item in items {
                check_dispatch(item, class, schema, grammar)?;
            }
        }
        Kind::Literal(_)
            if matches!(
                grammar.profile,
                Profile::NativeV25
                    | Profile::NativeV26
                    | Profile::NativeV27
                    | Profile::NativeV28
                    | Profile::NativeV29
                    | Profile::NativeV30
                    | Profile::NativeV31
                    | Profile::NativeV32
                    | Profile::NativeV33
                    | Profile::NativeV34
                    | Profile::NativeV35
                    | Profile::NativeV36
                    | Profile::NativeV37
                    | Profile::NativeV38
                    | Profile::NativeV39
                    | Profile::NativeV40
                    | Profile::NativeV41
                    | Profile::NativeV42
                    | Profile::NativeV43
                    | Profile::NativeV44
                    | Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) =>
        {
            check_expr(expr, "", schema, grammar, false)?;
        }
        _ => return Err("Unsupported dispatch shape".into()),
    }
    Ok(())
}
pub(crate) fn assignment_class_view<'a>(
    schema: &'a Schema,
    profile: Profile,
    actual: &str,
    expected: &str,
) -> Option<&'a str> {
    use intersect_model::definitions::generic_types::Type;
    if profile != Profile::NativeV82 || schema.conforms(actual, expected) {
        return None;
    }
    let declaration = schema.declarations.get(expected)?;
    if !matches!(schema.instantiations.get(expected).map(|ty| ty.expression()),
        Some(Type::Classifier { arguments, raw: false, .. }) if !arguments.is_empty())
    {
        return None;
    }
    type_names::raw_class_key(schema, &declaration.namespace, &declaration.name)
        .filter(|raw| schema.conforms(actual, raw))
}

fn assignment_conforms(schema: &Schema, profile: Profile, actual: &str, expected: &str) -> bool {
    schema.conforms(actual, expected)
        || assignment_class_view(schema, profile, actual, expected).is_some()
}
// Every branch produces exactly one object value. Prediction and runtime value
// propagation remain shared with direct calls and single-child grouping.
fn check_object_assignment_rhs(
    expr: &Expr,
    grammar: &Grammar,
    schema: &Schema,
    target: &str,
) -> Result<(), String> {
    if expr.cardinality != '1' {
        return Err("Grouped object assignment requires exactly one value per branch".into());
    }
    match &expr.kind {
        Kind::Call(name) => {
            let rule = grammar
                .rules
                .get(name)
                .filter(|rule| !rule.fragment && rule.datatype.is_none())
                .ok_or("Grouped object assignment requires object parser rules")?;
            if !assignment_conforms(schema, grammar.profile, &rule.class, target) {
                return Err("Grouped object assignment containment type mismatch".into());
            }
        }
        Kind::Alternative(items) if !items.is_empty() => {
            for item in items {
                check_object_assignment_rhs(item, grammar, schema, target)?;
            }
        }
        Kind::Sequence(items) if items.len() == 1 => {
            check_object_assignment_rhs(&items[0], grammar, schema, target)?;
        }
        _ => {
            return Err(
                "Grouped object assignment requires a single object call in every branch".into(),
            );
        }
    }
    Ok(())
}
fn keyword_assignment(expr: &Expr) -> bool {
    assignment_branches(expr, &|kind| {
        matches!(kind, Kind::Literal(_) | Kind::UnitLiteral(_))
    })
}
fn assignment_branches(expr: &Expr, accepts: &impl Fn(&Kind) -> bool) -> bool {
    expr.cardinality == '1'
        && match &expr.kind {
            Kind::Alternative(items) => {
                !items.is_empty() && items.iter().all(|item| assignment_branches(item, accepts))
            }
            Kind::Sequence(items) if items.len() == 1 => assignment_branches(&items[0], accepts),
            kind => accepts(kind),
        }
}
fn is_reference_operand(expr: &Expr) -> bool {
    expr.cardinality == '1'
        && match &expr.kind {
            Kind::Sequence(items) if items.len() == 1 => is_reference_operand(&items[0]),
            Kind::Reference(_)
            | Kind::ScalarReference { .. }
            | Kind::KeywordReference { .. }
            | Kind::UnitKeywordReference { .. } => true,
            _ => false,
        }
}
fn writable_feature(
    schema: &Schema,
    class: &str,
    feature: &str,
    many: bool,
    grammar: &Grammar,
) -> Result<intersect_model::definitions::schema::Feature, String> {
    let field = schema
        .features(class)?
        .remove(feature)
        .ok_or_else(|| format!("Unknown feature {class}.{feature}"))?;
    if field.derived {
        let operation = if many {
            intersect_model::definitions::setting::SettingOperation::Append
        } else {
            intersect_model::definitions::setting::SettingOperation::Set
        };
        let member = schema.effective_feature(class, feature)?.identity;
        let admitted = grammar.profile.has_computed_settings()
            && grammar.computed_settings.iter().any(|contract| {
                contract.schema_revision == schema.revision
                    && contract.class == class
                    && contract.class_identity == schema.identity(class)
                    && contract.feature == feature
                    && contract.member == member
                    && contract.operations.contains(&operation)
            });
        if !admitted {
            return Err(format!("Cannot assign derived feature {class}.{feature}"));
        }
    }
    if !field.changeable {
        return Err(format!(
            "Cannot assign non-changeable feature {class}.{feature}"
        ));
    }
    if many != (field.upper != 1) {
        return Err(format!(
            "Assignment cardinality differs from {class}.{feature}"
        ));
    }
    Ok(field)
}
// Unassigned EString helpers consume syntax without constructing or replacing an object.
fn is_unassigned_scalar_call(name: &str, grammar: &Grammar) -> bool {
    if grammar.profile == Profile::NativeV82 {
        return grammar.is_terminal_call(name)
            || grammar
                .rules
                .get(name)
                .is_some_and(|rule| rule.datatype.is_some());
    }
    if grammar.profile.has_scoped_hidden_tokens()
        && grammar
            .terminals
            .get(name)
            .is_some_and(|terminal| !terminal.fragment && terminal.datatype == Datatype::EString)
    {
        return true;
    }
    matches!(
        grammar.profile,
        Profile::NativeV33
            | Profile::NativeV34
            | Profile::NativeV35
            | Profile::NativeV36
            | Profile::NativeV37
            | Profile::NativeV38
            | Profile::NativeV39
            | Profile::NativeV40
            | Profile::NativeV41
            | Profile::NativeV42
            | Profile::NativeV43
            | Profile::NativeV44
            | Profile::NativeV45
            | Profile::NativeV46
            | Profile::NativeV47
            | Profile::NativeV48
            | Profile::NativeV49
            | Profile::NativeV50
            | Profile::NativeV51
            | Profile::NativeV52
            | Profile::NativeV53
            | Profile::NativeV54
            | Profile::NativeV55
            | Profile::NativeV56
            | Profile::NativeV57
            | Profile::NativeV58
            | Profile::NativeV59
            | Profile::NativeV60
            | Profile::NativeV61
            | Profile::NativeV62
            | Profile::NativeV63
            | Profile::NativeV64
            | Profile::NativeV65
            | Profile::NativeV66
            | Profile::NativeV67
            | Profile::NativeV68
            | Profile::NativeV69
            | Profile::NativeV70
            | Profile::NativeV71
            | Profile::NativeV72
            | Profile::NativeV73
            | Profile::NativeV74
            | Profile::NativeV75
            | Profile::NativeV76
            | Profile::NativeV77
            | Profile::NativeV78
            | Profile::NativeV79
            | Profile::NativeV80
            | Profile::NativeV81
            | Profile::NativeV82
    ) && grammar
        .rules
        .get(name)
        .is_some_and(|rule| rule.datatype == Some(Datatype::EString))
}
fn check_expr(
    expr: &Expr,
    class: &str,
    schema: &Schema,
    grammar: &Grammar,
    assigned: bool,
) -> Result<(), String> {
    match &expr.kind {
        Kind::SyntacticPredicate(value) => {
            if !grammar.profile.has_full_syntactic_predicates() {
                return Err("Full syntactic predicates require NativeV68".into());
            }
            check_expr(value, class, schema, grammar, assigned)?;
        }
        Kind::Capture { .. } => {
            return Err("Assigned-current action requires a current-object rule context".into());
        }
        Kind::Action(target) => {
            if assigned || target != class {
                return Err("Action does not match the selected construction class".into());
            }
        }
        Kind::Call(name) => {
            if !grammar.rules.contains_key(name) && !grammar.is_terminal_call(name) {
                return Err(format!("Unknown rule {name}"));
            }
            if let Some(target) = grammar.rules.get(name).filter(|rule| rule.fragment) {
                if assigned {
                    return Err("Parser fragments cannot be assigned as values".into());
                }
                if !target.wildcard
                    && target.datatype.is_none()
                    && !schema.conforms(class, &target.class)
                {
                    return Err(format!(
                        "Fragment caller type mismatch: {class} does not conform to {}",
                        target.class
                    ));
                }
            } else if !assigned && !is_unassigned_scalar_call(name, grammar) {
                return Err(
                    "Unassigned rule calls are unsupported; use a feature assignment".into(),
                );
            }
        }
        Kind::Reference(target)
        | Kind::ScalarReference { target, .. }
        | Kind::KeywordReference { target, .. }
        | Kind::UnitKeywordReference { target, .. } => {
            if !assigned || !schema.is_reference_target(target) {
                return Err(format!("Invalid cross-reference {target}"));
            }
            if let Kind::KeywordReference { text, .. } = &expr.kind {
                check_keyword(text, grammar.profile)?;
            }
            if let Kind::ScalarReference { rule, .. } = &expr.kind
                && !grammar.has_terminal_reference_spelling(rule)
                && !grammar.rules.get(rule).is_some_and(|spelling| {
                    spelling.datatype == Some(Datatype::EString)
                        && (grammar.profile != Profile::NativeV82
                            || !spelling.fragment
                            || spelling.is_authored_datatype_fragment(grammar.profile, rule))
                })
            {
                return Err(if grammar.profile == Profile::NativeV82 {
                    "Cross-reference spelling requires an EString terminal or datatype parser rule"
                        .into()
                } else {
                    "Cross-reference spelling requires an EString datatype parser rule".into()
                });
            }
        }
        Kind::Assign {
            feature,
            many,
            value,
        } => {
            let field = writable_feature(schema, class, feature, *many, grammar)?;
            check_assignment_rhs(value, class, feature, &field, schema, grammar)?;
            check_expr(value, class, schema, grammar, true)?;
        }
        Kind::BooleanAssign { feature, value } => {
            let fields = schema.features(class)?;
            let field = fields
                .get(feature)
                .ok_or_else(|| format!("Unknown feature {class}.{feature}"))?;
            if field.reference
                || field.upper != 1
                || (field.derived
                    && !(grammar.profile.has_computed_boolean_settings()
                        && grammar.computed_settings.iter().any(|contract| {
                            contract.schema_revision == schema.revision
                                && contract.class == class
                                && contract.class_identity == schema.identity(class)
                                && contract.feature == *feature
                                && schema
                                    .effective_feature(class, feature)
                                    .is_ok_and(|member| contract.member == member.identity)
                                && contract.operations.contains(
                                    &intersect_model::definitions::setting::SettingOperation::Set,
                                )
                        })))
                || !field.changeable
                || !((schema.feature_domains(class, feature).is_empty()
                    && grammar.converts_assignment(field, Builtin::EBoolean))
                    || schema
                        .runtime_attribute_lexical_target(class, feature)?
                        .and_then(|target| {
                            assignment_target_codec(schema, field, target, grammar.profile)
                        })
                        .is_some_and(|target| {
                            crate::rule_conversion::scalar_assignment_matches(
                                grammar.profile,
                                target,
                                intersect_model::definitions::scalars::Builtin::EBoolean,
                            )
                        }))
            {
                return Err(format!(
                    "Boolean assignment requires a writable single EBoolean attribute: {class}.{feature}"
                ));
            }
            if grammar.profile == Profile::NativeV82 {
                let allowed = assignment_branches(value, &|kind| {
                    matches!(
                        kind,
                        Kind::Literal(_)
                            | Kind::UnitLiteral(_)
                            | Kind::Call(_)
                            | Kind::Reference(_)
                            | Kind::ScalarReference { .. }
                            | Kind::KeywordReference { .. }
                            | Kind::UnitKeywordReference { .. }
                    )
                });
                if !allowed {
                    return Err("Boolean assignments require one keyword, rule call or cross-reference per branch".into());
                }
            } else if !matches!(value.kind, Kind::Literal(_)) {
                return Err("Boolean assignments currently require a keyword RHS".into());
            }
            check_expr(value, class, schema, grammar, true)?;
        }
        Kind::Sequence(items) | Kind::Alternative(items) => {
            if grammar.profile == Profile::NativeV82
                && assigned
                && matches!(expr.kind, Kind::Alternative(_))
                && items
                    .iter()
                    .filter(|item| is_reference_operand(item))
                    .take(2)
                    .count()
                    == 2
            {
                return Err("Multiple cross-references in one assigned alternative".into());
            }
            for item in items {
                check_expr(item, class, schema, grammar, assigned)?;
            }
        }
        Kind::Literal(text) => check_keyword(text, grammar.profile)?,
        Kind::UnitLiteral(_) => {}
    }
    Ok(())
}

impl Grammar {
    fn admit_assignment_conversions(
        &mut self,
        schema: &Schema,
        registry: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
    ) {
        let Some(registry) = registry.filter(|_| self.profile == Profile::NativeV82) else {
            return;
        };
        use Builtin::*;
        const SCALARS: &[Builtin] = &[
            EDate,
            EByteArray,
            EChar,
            ECharacterObject,
            EBigDecimal,
            EBigInteger,
            EString,
            EBoolean,
            EByte,
            EShort,
            EInt,
            ELong,
            EBooleanObject,
            EByteObject,
            EShortObject,
            EIntegerObject,
            ELongObject,
            EFloat,
            EDouble,
            EFloatObject,
            EDoubleObject,
        ];
        for (key, target) in &schema.datatypes {
            if target.codec().is_ok() {
                continue;
            }
            let Ok(contract) = registry.require(target) else {
                continue;
            };
            let inputs: Vec<_> = SCALARS
                .iter()
                .copied()
                .filter(|source| registry.supports_scalar_conversion(target, *source) == Ok(true))
                .collect();
            if !inputs.is_empty() {
                self.assignment_conversions.insert(
                    key.clone(),
                    AssignmentConversion {
                        contract: contract.clone(),
                        sources: inputs,
                    },
                );
            }
        }
    }

    fn converts_assignment(
        &self,
        field: &intersect_model::definitions::schema::Feature,
        source: Builtin,
    ) -> bool {
        self.profile == Profile::NativeV82
            && field.datatype.is_some()
            && self
                .assignment_conversions
                .get(&field.target)
                .is_some_and(|binding| binding.sources.contains(&source))
    }

    pub(crate) fn assignment_source_codec(&self, schema: &Schema, name: &str) -> Option<Builtin> {
        let declared = self
            .rules
            .get(name)
            .map(|rule| (rule.datatype, rule.nominal_return.as_ref()))
            .or_else(|| {
                self.terminals
                    .get(name)
                    .map(|terminal| (Some(terminal.datatype), terminal.nominal_return.as_ref()))
            });
        match declared {
            Some((Some(Datatype::Nominal), Some(id))) => schema
                .datatypes
                .values()
                .find(|datatype| datatype.declaration() == id)?
                .codec()
                .ok(),
            Some((Some(Datatype::Builtin(codec)), _)) => Some(codec),
            Some((Some(Datatype::EInt), _)) => Some(Builtin::EInt),
            Some((Some(Datatype::EString), _)) => Some(Builtin::EString),
            Some((Some(Datatype::EBoolean), _)) => Some(Builtin::EBoolean),
            Some((Some(Datatype::EDouble), _)) => Some(Builtin::EDouble),
            None if self.is_terminal_call(name) => Some(if name == "INT" {
                Builtin::EInt
            } else {
                Builtin::EString
            }),
            _ => None,
        }
    }
}

fn assignment_target_codec(
    schema: &Schema,
    field: &intersect_model::definitions::schema::Feature,
    lexical_target: &str,
    profile: Profile,
) -> Option<intersect_model::definitions::scalars::Builtin> {
    if let Some(declaration) = &field.datatype {
        let datatype = schema.datatypes.get(lexical_target)?;
        if profile != Profile::NativeV82 || datatype.declaration() != declaration {
            return None;
        }
        datatype.codec().ok()
    } else {
        intersect_model::definitions::scalars::Builtin::named(lexical_target)
    }
}

fn check_assignment_rhs(
    value: &Expr,
    class: &str,
    feature: &str,
    field: &intersect_model::definitions::schema::Feature,
    schema: &Schema,
    grammar: &Grammar,
) -> Result<(), String> {
    use intersect_model::definitions::scalars::Builtin;
    let builtin_matches = |target, source| {
        crate::rule_conversion::builtin_assignment_matches(grammar.profile, target, source)
    };
    let nominal_codec = |declaration: &intersect_model::definitions::resources::DeclarationId| {
        let datatype = schema
            .datatypes
            .values()
            .find(|datatype| datatype.declaration() == declaration)?;
        datatype.codec().ok()
    };
    let scalar_matches = |source| {
        (schema.feature_domains(class, feature).is_empty()
            && grammar.converts_assignment(field, source))
            || assignment_target_codec(schema, field, &field.target, grammar.profile).is_some_and(
                |target| {
                    crate::rule_conversion::scalar_assignment_matches(
                        grammar.profile,
                        target,
                        source,
                    )
                },
            )
    };
    let compatible_nominal =
        |source: Option<&intersect_model::definitions::resources::DeclarationId>| {
            grammar.profile == Profile::NativeV82
                && schema.feature_domains(class, feature).is_empty()
                && source.and_then(nominal_codec).is_some_and(scalar_matches)
        };
    match &value.kind {
        Kind::Sequence(items)
            if grammar.profile == Profile::NativeV82
                && field.reference
                && !field.containment
                && value.cardinality == '1'
                && items.len() == 1 =>
        {
            check_assignment_rhs(&items[0], class, feature, field, schema, grammar)?;
        }
        Kind::Literal(_) | Kind::UnitLiteral(_) | Kind::Alternative(_) | Kind::Sequence(_)
            if matches!(
                grammar.profile,
                Profile::NativeV27
                    | Profile::NativeV28
                    | Profile::NativeV29
                    | Profile::NativeV30
                    | Profile::NativeV31
                    | Profile::NativeV32
                    | Profile::NativeV33
                    | Profile::NativeV34
                    | Profile::NativeV35
                    | Profile::NativeV36
                    | Profile::NativeV37
                    | Profile::NativeV38
                    | Profile::NativeV39
                    | Profile::NativeV40
                    | Profile::NativeV41
                    | Profile::NativeV42
                    | Profile::NativeV43
                    | Profile::NativeV44
                    | Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) && keyword_assignment(value) =>
        {
            if field.reference
                || !scalar_matches(Builtin::EString)
                || !schema.feature_domains(class, feature).is_empty()
            {
                return Err(format!(
                    "Keyword assignment requires an unconstrained EString attribute: {class}.{feature}"
                ));
            }
            // The selected assignment checks whether the store can represent
            // its exact value when the rule runs.
        }
        Kind::Alternative(_) | Kind::Sequence(_)
            if grammar.profile == Profile::NativeV82 && !field.reference =>
        {
            check_scalar_assignment_rhs(value, class, feature, field, schema, grammar)?;
        }
        Kind::Alternative(_) | Kind::Sequence(_)
            if matches!(
                grammar.profile,
                Profile::NativeV36
                    | Profile::NativeV37
                    | Profile::NativeV38
                    | Profile::NativeV39
                    | Profile::NativeV40
                    | Profile::NativeV41
                    | Profile::NativeV42
                    | Profile::NativeV43
                    | Profile::NativeV44
                    | Profile::NativeV45
                    | Profile::NativeV46
                    | Profile::NativeV47
                    | Profile::NativeV48
                    | Profile::NativeV49
                    | Profile::NativeV50
                    | Profile::NativeV51
                    | Profile::NativeV52
                    | Profile::NativeV53
                    | Profile::NativeV54
                    | Profile::NativeV55
                    | Profile::NativeV56
                    | Profile::NativeV57
                    | Profile::NativeV58
                    | Profile::NativeV59
                    | Profile::NativeV60
                    | Profile::NativeV61
                    | Profile::NativeV62
                    | Profile::NativeV63
                    | Profile::NativeV64
                    | Profile::NativeV65
                    | Profile::NativeV66
                    | Profile::NativeV67
                    | Profile::NativeV68
                    | Profile::NativeV69
                    | Profile::NativeV70
                    | Profile::NativeV71
                    | Profile::NativeV72
                    | Profile::NativeV73
                    | Profile::NativeV74
                    | Profile::NativeV75
                    | Profile::NativeV76
                    | Profile::NativeV77
                    | Profile::NativeV78
                    | Profile::NativeV79
                    | Profile::NativeV80
                    | Profile::NativeV81
                    | Profile::NativeV82
            ) =>
        {
            if !field.reference || !field.containment {
                return Err(format!(
                    "Grouped object assignment requires containment: {class}.{feature}"
                ));
            }
            check_object_assignment_rhs(value, grammar, schema, &field.target)?;
        }
        Kind::Call(n)
            if grammar
                .rules
                .get(n)
                .is_some_and(|rule| rule.datatype.is_some()) =>
        {
            let target = &grammar.rules[n];
            if grammar.profile == Profile::NativeV82 && target.fragment {
                return Err("Fragments cannot supply assigned parser values".into());
            }
            if target.datatype == Some(Datatype::Nominal) {
                let exact_return = if target.uses_destination_datatype() {
                    schema.datatypes.get(&field.target).is_some_and(|datatype| {
                        datatype.application().is_some()
                            && Some(datatype.declaration()) == target.nominal_return.as_ref()
                    })
                } else {
                    schema.datatypes.get(&target.class).is_some_and(|datatype| {
                        Some(datatype.declaration()) == target.nominal_return.as_ref()
                    })
                };
                if !grammar.profile.has_durable_documents()
                    || field.reference
                    || (target.nominal_return.as_ref() != field.datatype.as_ref()
                        && !compatible_nominal(target.nominal_return.as_ref()))
                    || !exact_return
                {
                    return Err(format!(
                        "Nominal datatype parser assignment identity mismatch for {class}.{feature}"
                    ));
                }
            } else if let Some(Datatype::Builtin(codec)) = target.datatype {
                if !grammar.profile.has_builtin_scalar_returns()
                    || field.reference
                    || !schema.feature_domains(class, feature).is_empty()
                    || !scalar_matches(codec)
                {
                    return Err(format!(
                        "Builtin datatype rule assignment mismatch for {class}.{feature}: {codec:?}"
                    ));
                }
            } else if target.datatype == Some(Datatype::Enum) {
                enum_rules::check_assignment(schema, class, feature, target, field)?;
            } else if target.datatype == Some(Datatype::EBoolean) {
                if field.reference
                    || !scalar_matches(Builtin::EBoolean)
                    || !schema.feature_domains(class, feature).is_empty()
                {
                    return Err(format!(
                        "Boolean datatype parser assignment requires an unconstrained EBoolean attribute: {class}.{feature}"
                    ));
                }
            } else if target.datatype == Some(Datatype::EDouble) {
                if field.reference
                    || !scalar_matches(Builtin::EDouble)
                    || !schema.feature_domains(class, feature).is_empty()
                {
                    return Err(format!(
                        "Double datatype parser assignment requires an unconstrained EDouble attribute: {class}.{feature}"
                    ));
                }
            } else if field.reference
                || !scalar_matches(Builtin::EString)
                || !schema.feature_domains(class, feature).is_empty()
            {
                return Err(format!(
                    "Datatype parser assignment requires an unconstrained EString attribute: {class}.{feature}"
                ));
            }
        }
        Kind::Call(n) if grammar.rules.contains_key(n) => {
            let target = &grammar.rules[n].class;
            if !field.reference
                || !field.containment
                || !assignment_conforms(schema, grammar.profile, target, &field.target)
            {
                return Err(format!("Containment type mismatch for {class}.{feature}"));
            }
        }
        Kind::Reference(target)
        | Kind::ScalarReference { target, .. }
        | Kind::KeywordReference { target, .. }
        | Kind::UnitKeywordReference { target, .. } => {
            if !field.reference
                || field.containment
                || (target != intersect_model::definitions::schema::EOBJECT_REFERENCE_TOP
                    && !assignment_conforms(schema, grammar.profile, target, &field.target))
            {
                return Err(format!("Reference type mismatch for {class}.{feature}"));
            }
        }
        Kind::Call(n) => {
            if let Some(terminal) = grammar.terminals.get(n)
                && terminal.datatype == Datatype::Nominal
            {
                if !grammar.profile.has_durable_documents()
                    || field.reference
                    || (terminal.nominal_return.as_ref() != field.datatype.as_ref()
                        && !compatible_nominal(terminal.nominal_return.as_ref()))
                {
                    return Err(format!(
                        "Nominal terminal assignment identity mismatch for {class}.{feature}"
                    ));
                }
                return Ok(());
            }
            if let Some(enumeration) = grammar
                .terminals
                .get(n)
                .and_then(|terminal| terminal.enumeration.as_deref())
            {
                if field.reference
                    || schema.runtime_attribute_lexical_target(class, feature)? != Some(enumeration)
                {
                    return Err(format!("Enum terminal type mismatch for {class}.{feature}"));
                }
                return Ok(());
            }
            if let Some(Datatype::Builtin(codec)) =
                grammar.terminals.get(n).map(|terminal| terminal.datatype)
            {
                let lexical_target = schema
                    .runtime_attribute_lexical_target(class, feature)?
                    .unwrap_or(&field.target);
                if !grammar.profile.has_builtin_scalar_returns()
                    || field.reference
                    || !(builtin_matches(lexical_target, codec)
                        || (schema.feature_domains(class, feature).is_empty()
                            && scalar_matches(codec)))
                {
                    return Err(format!(
                        "Builtin terminal type mismatch for {class}.{feature}: {codec:?}"
                    ));
                }
                return Ok(());
            }
            let expected = if grammar
                .terminals
                .get(n)
                .map_or(n == "INT", |terminal| terminal.datatype == Datatype::EInt)
            {
                Builtin::EInt
            } else {
                Builtin::EString
            };
            let lexical_target = if schema.feature_domains(class, feature).is_empty() {
                field.target.as_str()
            } else {
                schema
                    .runtime_attribute_lexical_target(class, feature)?
                    .ok_or_else(|| {
                        format!("No exact lexical codec for constrained feature {class}.{feature}")
                    })?
            };
            let lexical_datatype = schema
                .datatypes
                .get(lexical_target)
                .is_some_and(|datatype| datatype.serializable());
            if field.reference
                || !(lexical_datatype
                    || (field.datatype.is_none() && builtin_matches(lexical_target, expected))
                    || (schema.feature_domains(class, feature).is_empty()
                        && scalar_matches(expected)))
            {
                return Err(format!("Terminal type mismatch for {class}.{feature}"));
            }
        }
        _ => {
            return Err("Assignments require a terminal, parser rule or cross-reference".into());
        }
    }
    Ok(())
}

// Each branch supplies one operand to the ordinary assignment evaluator.
fn check_scalar_assignment_rhs(
    value: &Expr,
    class: &str,
    feature: &str,
    field: &intersect_model::definitions::schema::Feature,
    schema: &Schema,
    grammar: &Grammar,
) -> Result<(), String> {
    if value.cardinality == '1' {
        match &value.kind {
            Kind::Literal(_) | Kind::UnitLiteral(_) => {
                return check_assignment_rhs(value, class, feature, field, schema, grammar);
            }
            Kind::Call(name)
                if grammar.rules.get(name).map_or_else(
                    || grammar.is_terminal_call(name),
                    |rule| rule.datatype.is_some(),
                ) =>
            {
                return check_assignment_rhs(value, class, feature, field, schema, grammar);
            }
            Kind::Alternative(items) if !items.is_empty() => {
                for item in items {
                    check_scalar_assignment_rhs(item, class, feature, field, schema, grammar)?;
                }
                return Ok(());
            }
            Kind::Sequence(items) if items.len() == 1 => {
                return check_scalar_assignment_rhs(
                    &items[0], class, feature, field, schema, grammar,
                );
            }
            _ => {}
        }
    }
    Err(format!(
        "Grouped scalar assignment requires one keyword, terminal or datatype parser call per branch: {class}.{feature}"
    ))
}

fn check_keyword(text: &str, profile: Profile) -> Result<(), String> {
    if text.is_empty() {
        return Err("Empty keywords are unsupported".into());
    }
    // The predictive lexer compiles these strings as complete literals.
    if profile == Profile::NativeV82 {
        return Ok(());
    }
    if !profile.is_workbench() && keywords::is_punctuation_keyword(text) {
        return Ok(());
    }
    let tokens = lex(text).map_err(|(_, error)| error)?;
    if tokens.len() != 1 || tokens[0].quoted || tokens[0].text != text {
        return Err(
            "Keywords must be a single identifier or punctuation character in this profile".into(),
        );
    }
    Ok(())
}

// Disjoint prediction is required instead of silently substituting PEG choice.
fn first(expr: &Expr, grammar: &Grammar, depth: usize) -> Result<(BTreeSet<String>, bool), String> {
    first_with_work_budget(expr, grammar, depth, grammar.analysis_work_budget)
}
fn first_with_work_budget(
    expr: &Expr,
    grammar: &Grammar,
    depth: usize,
    work_budget: GrammarAnalysisWorkBudget,
) -> Result<(BTreeSet<String>, bool), String> {
    if matches!(
        grammar.profile,
        Profile::NativeV23
            | Profile::NativeV24
            | Profile::NativeV25
            | Profile::NativeV26
            | Profile::NativeV27
            | Profile::NativeV28
            | Profile::NativeV29
            | Profile::NativeV30
            | Profile::NativeV31
            | Profile::NativeV32
            | Profile::NativeV33
            | Profile::NativeV34
            | Profile::NativeV35
            | Profile::NativeV36
            | Profile::NativeV37
            | Profile::NativeV38
            | Profile::NativeV39
            | Profile::NativeV40
            | Profile::NativeV41
            | Profile::NativeV42
            | Profile::NativeV43
            | Profile::NativeV44
            | Profile::NativeV45
            | Profile::NativeV46
            | Profile::NativeV47
            | Profile::NativeV48
            | Profile::NativeV49
            | Profile::NativeV50
            | Profile::NativeV51
            | Profile::NativeV52
            | Profile::NativeV53
            | Profile::NativeV54
            | Profile::NativeV55
            | Profile::NativeV56
            | Profile::NativeV57
            | Profile::NativeV58
            | Profile::NativeV59
            | Profile::NativeV60
            | Profile::NativeV61
            | Profile::NativeV62
            | Profile::NativeV63
            | Profile::NativeV64
            | Profile::NativeV65
            | Profile::NativeV66
            | Profile::NativeV67
            | Profile::NativeV68
            | Profile::NativeV69
            | Profile::NativeV70
            | Profile::NativeV71
            | Profile::NativeV72
            | Profile::NativeV73
            | Profile::NativeV74
            | Profile::NativeV75
            | Profile::NativeV76
            | Profile::NativeV77
            | Profile::NativeV78
            | Profile::NativeV79
            | Profile::NativeV80
            | Profile::NativeV81
            | Profile::NativeV82
    ) {
        first_sets::analyze(expr, grammar, depth, work_budget.units())
    } else {
        first_inner(expr, grammar, depth, &mut work_budget.units())
    }
}
fn first_inner(
    expr: &Expr,
    grammar: &Grammar,
    depth: usize,
    budget: &mut usize,
) -> Result<(BTreeSet<String>, bool), String> {
    if depth > 64 || *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    let (set, nullable) = match &expr.kind {
        Kind::Action(_) | Kind::Capture { .. } => (BTreeSet::new(), true),
        Kind::Literal(s) | Kind::KeywordReference { text: s, .. } => {
            ([grammar.keyword_first(s)].into(), false)
        }
        Kind::UnitLiteral(units) | Kind::UnitKeywordReference { units, .. } => (
            [unit_keyword_first(grammar.unit_keyword_spelling(units))].into(),
            false,
        ),
        Kind::Reference(_) => (["terminal:ID".into()].into(), false),
        Kind::ScalarReference { rule, .. } => {
            let rule = grammar
                .rules
                .get(rule)
                .ok_or_else(|| "Unknown datatype reference rule".to_string())?;
            first_inner(&rule.body, grammar, depth + 1, budget)?
        }
        Kind::Call(name) => match grammar.rules.get(name) {
            Some(rule) => first_inner(&rule.body, grammar, depth + 1, budget)?,
            None => ([format!("terminal:{name}")].into(), false),
        },
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => first_inner(value, grammar, depth + 1, budget)?,
        Kind::Sequence(items) => {
            let mut set = BTreeSet::new();
            let mut nullable = true;
            for item in items {
                let (next, empty) = first_inner(item, grammar, depth + 1, budget)?;
                set.extend(next);
                if !empty {
                    nullable = false;
                    break;
                }
            }
            (set, nullable)
        }
        Kind::Alternative(items) => {
            let mut set = BTreeSet::new();
            let mut nullable = false;
            for item in items {
                let (next, empty) = first_inner(item, grammar, depth + 1, budget)?;
                set.extend(next);
                nullable |= empty;
            }
            (set, nullable)
        }
    };
    Ok((set, nullable || ['?', '*'].contains(&expr.cardinality)))
}
fn overlaps(left: &BTreeSet<String>, right: &BTreeSet<String>) -> bool {
    if !left.is_disjoint(right) {
        return true;
    }
    let numeric = |set: &BTreeSet<String>| {
        set.iter().any(|s| {
            s.strip_prefix("literal:")
                .is_some_and(|s| s.chars().all(|c| c.is_ascii_digit()))
        })
    };
    (left.contains("terminal:INT") && numeric(right))
        || (right.contains("terminal:INT") && numeric(left))
}
// Only a guard on every entry path can resolve an enclosing decision.
fn visible_entry_guard(expr: &Expr) -> bool {
    visible_entry_guard_expression(expr).is_some()
}
// Same existing source predicate, retaining its exact witness for a private
// native binder. No additional alternative or nullable path is recognized.
fn visible_entry_guard_expression(expr: &Expr) -> Option<&Expr> {
    if expr.first_set_predicated || matches!(expr.kind, Kind::SyntacticPredicate(_)) {
        return Some(expr);
    }
    match &expr.kind {
        Kind::Sequence(items) => items
            .first()
            .filter(|item| item.cardinality == '1')
            .and_then(visible_entry_guard_expression),
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => visible_entry_guard_expression(value),
        _ => None,
    }
}
fn bind_prediction_paths(
    expr: &mut Expr,
    path: &str,
    predicates: &mut BTreeSet<String>,
    all: bool,
) {
    if expr.first_set_predicated {
        predicates.insert(path.into());
    }
    if all
        || matches!(&expr.kind, Kind::Alternative(items) if !items.is_empty())
        || matches!(expr.cardinality, '?' | '*' | '+')
    {
        expr.prediction_path = Some(path.into());
    }
    match &mut expr.kind {
        Kind::Sequence(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                bind_prediction_paths(item, &format!("{path}/s{index}"), predicates, all);
            }
        }
        Kind::Alternative(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                bind_prediction_paths(item, &format!("{path}/a{index}"), predicates, all);
            }
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => {
            bind_prediction_paths(value, &format!("{path}/value"), predicates, all)
        }
        _ => {}
    }
}

fn require_guarded_optional_bodies(
    expr: &mut Expr,
    path: &str,
    prepared: &guarded_repeat::Prepared,
    occurrences: &mut BTreeMap<String, bool>,
) {
    if expr.first_set_predicated && matches!(expr.cardinality, '*' | '+') {
        if let Some(may_shadow_exit) = prepared.call_may_shadow_exit(&expr.kind) {
            occurrences.insert(path.into(), may_shadow_exit);
        } else if let Kind::Sequence(items) = &mut expr.kind
            && let [item] = items.as_mut_slice()
            && item.cardinality == '?'
            && !item.first_set_predicated
            && !matches!(item.kind, Kind::SyntacticPredicate(_))
        {
            // The entry predicate requires the optional body's first token.
            item.cardinality = '1';
            occurrences.insert(path.into(), false);
        } else if let Some(may_shadow_exit) = prepared.prepare_inline(path, &mut expr.kind) {
            occurrences.insert(path.into(), may_shadow_exit);
        } else if erase_guarded_fallback(&mut expr.kind) {
            occurrences.insert(path.into(), false);
        }
    }
    let segment = if matches!(expr.kind, Kind::Sequence(_)) {
        's'
    } else {
        'a'
    };
    match &mut expr.kind {
        Kind::Sequence(items) | Kind::Alternative(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                require_guarded_optional_bodies(
                    item,
                    &format!("{path}/{segment}{index}"),
                    prepared,
                    occurrences,
                );
            }
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => {
            require_guarded_optional_bodies(value, &format!("{path}/value"), prepared, occurrences);
        }
        _ => {}
    }
}

fn erase_guarded_fallback(kind: &mut Kind) -> bool {
    match kind {
        Kind::Sequence(items) => {
            if let [item] = items.as_mut_slice()
                && item.cardinality == '1'
                && !item.first_set_predicated
            {
                return erase_guarded_fallback(&mut item.kind);
            }
        }
        Kind::Alternative(items) => {
            let prefix = items
                .iter()
                .take_while(|item| !erased_parser_body(item))
                .count();
            if prefix > 0
                && prefix < items.len()
                && items[prefix..].iter().all(erased_unquantified_group)
            {
                // The entry guard excludes the zero-width fallback. Leave
                // earlier consuming alternatives in their authored order.
                items.truncate(prefix);
                return true;
            }
        }
        _ => {}
    }
    false
}

fn erased_unquantified_group(expr: &Expr) -> bool {
    expr.cardinality == '1'
        && !expr.first_set_predicated
        && matches!(&expr.kind, Kind::Sequence(items) if items.iter().all(erased_unquantified_group))
}

// Unquantified nullable wrappers introduce no skip decision of their own.
// The called fragment's FOLLOW and nested decision proofs remain mandatory.
fn is_structural_nullable_continuation(expr: &Expr, grammar: &Grammar) -> bool {
    matches!(
        grammar.profile,
        Profile::NativeV34
            | Profile::NativeV35
            | Profile::NativeV36
            | Profile::NativeV37
            | Profile::NativeV38
            | Profile::NativeV39
            | Profile::NativeV40
            | Profile::NativeV41
            | Profile::NativeV42
            | Profile::NativeV43
            | Profile::NativeV44
            | Profile::NativeV45
            | Profile::NativeV46
            | Profile::NativeV47
            | Profile::NativeV48
            | Profile::NativeV49
            | Profile::NativeV50
            | Profile::NativeV51
            | Profile::NativeV52
            | Profile::NativeV53
            | Profile::NativeV54
            | Profile::NativeV55
            | Profile::NativeV56
            | Profile::NativeV57
            | Profile::NativeV58
            | Profile::NativeV59
            | Profile::NativeV60
            | Profile::NativeV61
            | Profile::NativeV62
            | Profile::NativeV63
            | Profile::NativeV64
            | Profile::NativeV65
            | Profile::NativeV66
            | Profile::NativeV67
            | Profile::NativeV68
            | Profile::NativeV69
            | Profile::NativeV70
            | Profile::NativeV71
            | Profile::NativeV72
            | Profile::NativeV73
            | Profile::NativeV74
            | Profile::NativeV75
            | Profile::NativeV76
            | Profile::NativeV77
            | Profile::NativeV78
            | Profile::NativeV79
            | Profile::NativeV80
            | Profile::NativeV81
            | Profile::NativeV82
    ) && expr.cardinality == '1'
        && match &expr.kind {
            Kind::Sequence(_)
            | Kind::Alternative(_)
            | Kind::Assign { .. }
            | Kind::BooleanAssign { .. }
            | Kind::SyntacticPredicate(_) => true,
            Kind::Call(name) => grammar.rules.get(name).is_some_and(|rule| {
                rule.fragment || (grammar.profile == Profile::NativeV82 && rule.datatype.is_some())
            }),
            _ => false,
        }
}
// A local entry predicate resolves the take/skip choice. A predicate after a
// nullable prefix or inside a called rule cannot resolve that outer choice.
fn unguarded_nullable_entry(
    expr: &Expr,
    grammar: &Grammar,
    include_cardinality: bool,
    work: &mut usize,
) -> Result<bool, String> {
    *work = work
        .checked_sub(1)
        .ok_or("Optional entry analysis work budget exceeded")?;
    if include_cardinality && matches!(expr.cardinality, '?' | '*') {
        return Ok(true);
    }
    if expr.first_set_predicated {
        return Ok(false);
    }
    match &expr.kind {
        Kind::Action(_) | Kind::Capture { .. } => Ok(true),
        Kind::Call(name) | Kind::ScalarReference { rule: name, .. } => {
            let Some(callee) = grammar.rules.get(name) else {
                return Ok(false);
            };
            Ok(first_sets::analyze_with_remaining(&callee.body, grammar, 0, work)?.1)
        }
        Kind::Sequence(items) => {
            let Some((first, rest)) = items.split_first() else {
                return Ok(true);
            };
            if !unguarded_nullable_entry(first, grammar, true, work)? {
                return Ok(false);
            }
            for item in rest {
                if !first_sets::analyze_with_remaining(item, grammar, 0, work)?.1 {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Kind::Alternative(items) => {
            for item in items {
                if unguarded_nullable_entry(item, grammar, true, work)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Kind::Assign { value, .. } | Kind::BooleanAssign { value, .. } => {
            unguarded_nullable_entry(value, grammar, true, work)
        }
        _ => Ok(false),
    }
}

fn check_prediction(
    expr: &Expr,
    grammar: &Grammar,
    path: &str,
    deferred: &mut BTreeSet<String>,
    scoped_empty_repeats: &mut Option<BTreeSet<String>>,
    guarded_repeats: &guarded_repeat::Prepared,
    work_budget: GrammarAnalysisWorkBudget,
) -> Result<(), String> {
    if grammar.profile == Profile::NativeV82
        && expr.cardinality == '?'
        && unguarded_nullable_entry(expr, grammar, false, &mut work_budget.units())?
    {
        return Err("An optional parser body has an unguarded empty prediction path".into());
    }
    if ['*', '+'].contains(&expr.cardinality)
        && !path
            .strip_prefix("rule/")
            .is_some_and(unordered::compact_uses_branching)
    {
        let mut once = expr.clone();
        once.cardinality = '1';
        if matches!(
            grammar.profile,
            Profile::NativeV77
                | Profile::NativeV78
                | Profile::NativeV79
                | Profile::NativeV80
                | Profile::NativeV81
                | Profile::NativeV82
        ) {
            // Eligibility consumes the remaining work of THIS original FIRST
            // invocation; it does not initialize another analysis allowance.
            let mut remaining = work_budget.units();
            if first_sets::analyze_with_remaining(&once, grammar, 0, &mut remaining)?.1
                && !(expr.first_set_predicated
                    && guarded_repeats.qualifies_nullable_repeat(path, &expr.kind))
            {
                let proof = grammar.qualified_nullable_full_repeat_with_work(
                    &format!("{path}/repeat"),
                    &mut remaining,
                )?;
                if !proof.is_some_and(|proof| std::ptr::eq(proof.expression(), expr)) {
                    match scoped_empty_repeats {
                        Some(repeats)
                            if whole_full_predicate(expr)
                                || (expr.first_set_predicated
                                    && first_sets::analyze_predicate(
                                        expr,
                                        grammar,
                                        &mut remaining,
                                    )?
                                    .0
                                    .is_empty()) =>
                        {
                            repeats.insert(format!("{path}/repeat"));
                        }
                        _ => return Err("Nullable repetitions are unsupported".into()),
                    }
                }
            }
        } else if first_with_work_budget(&once, grammar, 0, work_budget)?.1 {
            return Err("Nullable repetitions are unsupported".into());
        }
    }
    match &expr.kind {
        Kind::Alternative(items) => {
            let mut previous: Vec<(&Expr, BTreeSet<String>)> = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let (next, nullable) = first_with_work_budget(item, grammar, 0, work_budget)?;
                if nullable
                    && !matches!(
                        grammar.profile,
                        Profile::NativeV24
                            | Profile::NativeV25
                            | Profile::NativeV26
                            | Profile::NativeV27
                            | Profile::NativeV28
                            | Profile::NativeV29
                            | Profile::NativeV30
                            | Profile::NativeV31
                            | Profile::NativeV32
                            | Profile::NativeV33
                            | Profile::NativeV34
                            | Profile::NativeV35
                            | Profile::NativeV36
                            | Profile::NativeV37
                            | Profile::NativeV38
                            | Profile::NativeV39
                            | Profile::NativeV40
                            | Profile::NativeV41
                            | Profile::NativeV42
                            | Profile::NativeV43
                            | Profile::NativeV44
                            | Profile::NativeV45
                            | Profile::NativeV46
                            | Profile::NativeV47
                            | Profile::NativeV48
                            | Profile::NativeV49
                            | Profile::NativeV50
                            | Profile::NativeV51
                            | Profile::NativeV52
                            | Profile::NativeV53
                            | Profile::NativeV54
                            | Profile::NativeV55
                            | Profile::NativeV56
                            | Profile::NativeV57
                            | Profile::NativeV58
                            | Profile::NativeV59
                            | Profile::NativeV60
                            | Profile::NativeV61
                            | Profile::NativeV62
                            | Profile::NativeV63
                            | Profile::NativeV64
                            | Profile::NativeV65
                            | Profile::NativeV66
                            | Profile::NativeV67
                            | Profile::NativeV68
                            | Profile::NativeV69
                            | Profile::NativeV70
                            | Profile::NativeV71
                            | Profile::NativeV72
                            | Profile::NativeV73
                            | Profile::NativeV74
                            | Profile::NativeV75
                            | Profile::NativeV76
                            | Profile::NativeV77
                            | Profile::NativeV78
                            | Profile::NativeV79
                            | Profile::NativeV80
                            | Profile::NativeV81
                            | Profile::NativeV82
                    )
                {
                    return Err(
                        "Overlapping or nullable alternatives require unsupported Xtext prediction"
                            .into(),
                    );
                }
                if nullable {
                    deferred.insert(format!("{path}/choice"));
                }
                for (earlier, head) in &previous {
                    if overlaps(head, &next)
                        && (grammar.parser_lookahead.is_some_and(|limit| limit > 0)
                            || !(grammar.profile.has_parser_prediction()
                                && visible_entry_guard(earlier)
                                && earlier.cardinality == '1'))
                    {
                        if matches!(
                            grammar.profile,
                            Profile::NativeV24
                                | Profile::NativeV25
                                | Profile::NativeV26
                                | Profile::NativeV27
                                | Profile::NativeV28
                                | Profile::NativeV29
                                | Profile::NativeV30
                                | Profile::NativeV31
                                | Profile::NativeV32
                                | Profile::NativeV33
                                | Profile::NativeV34
                                | Profile::NativeV35
                                | Profile::NativeV36
                                | Profile::NativeV37
                                | Profile::NativeV38
                                | Profile::NativeV39
                                | Profile::NativeV40
                                | Profile::NativeV41
                                | Profile::NativeV42
                                | Profile::NativeV43
                                | Profile::NativeV44
                                | Profile::NativeV45
                                | Profile::NativeV46
                                | Profile::NativeV47
                                | Profile::NativeV48
                                | Profile::NativeV49
                                | Profile::NativeV50
                                | Profile::NativeV51
                                | Profile::NativeV52
                                | Profile::NativeV53
                                | Profile::NativeV54
                                | Profile::NativeV55
                                | Profile::NativeV56
                                | Profile::NativeV57
                                | Profile::NativeV58
                                | Profile::NativeV59
                                | Profile::NativeV60
                                | Profile::NativeV61
                                | Profile::NativeV62
                                | Profile::NativeV63
                                | Profile::NativeV64
                                | Profile::NativeV65
                                | Profile::NativeV66
                                | Profile::NativeV67
                                | Profile::NativeV68
                                | Profile::NativeV69
                                | Profile::NativeV70
                                | Profile::NativeV71
                                | Profile::NativeV72
                                | Profile::NativeV73
                                | Profile::NativeV74
                                | Profile::NativeV75
                                | Profile::NativeV76
                                | Profile::NativeV77
                                | Profile::NativeV78
                                | Profile::NativeV79
                                | Profile::NativeV80
                                | Profile::NativeV81
                                | Profile::NativeV82
                        ) {
                            deferred.insert(format!("{path}/choice"));
                        } else {
                            return Err("Overlapping or nullable alternatives require unsupported Xtext prediction".into());
                        }
                    }
                }
                previous.push((item, next));
                check_prediction(
                    item,
                    grammar,
                    &format!("{path}/a{index}"),
                    deferred,
                    scoped_empty_repeats,
                    guarded_repeats,
                    work_budget,
                )?;
            }
        }
        Kind::Sequence(items) => {
            for (index, item) in items.iter().enumerate() {
                check_prediction(
                    item,
                    grammar,
                    &format!("{path}/s{index}"),
                    deferred,
                    scoped_empty_repeats,
                    guarded_repeats,
                    work_budget,
                )?;
                if ['?', '*', '+'].contains(&item.cardinality)
                    || first_with_work_budget(item, grammar, 0, work_budget)?.1
                {
                    let (head, _) = first_with_work_budget(item, grammar, 0, work_budget)?;
                    for following in &items[index + 1..] {
                        let (tail, nullable) =
                            first_with_work_budget(following, grammar, 0, work_budget)?;
                        if overlaps(&head, &tail)
                            && !(grammar.profile.has_parser_prediction()
                                && visible_entry_guard(item))
                        {
                            if matches!(
                                grammar.profile,
                                Profile::NativeV30
                                    | Profile::NativeV31
                                    | Profile::NativeV32
                                    | Profile::NativeV33
                                    | Profile::NativeV34
                                    | Profile::NativeV35
                                    | Profile::NativeV36
                                    | Profile::NativeV37
                                    | Profile::NativeV38
                                    | Profile::NativeV39
                                    | Profile::NativeV40
                                    | Profile::NativeV41
                                    | Profile::NativeV42
                                    | Profile::NativeV43
                                    | Profile::NativeV44
                                    | Profile::NativeV45
                                    | Profile::NativeV46
                                    | Profile::NativeV47
                                    | Profile::NativeV48
                                    | Profile::NativeV49
                                    | Profile::NativeV50
                                    | Profile::NativeV51
                                    | Profile::NativeV52
                                    | Profile::NativeV53
                                    | Profile::NativeV54
                                    | Profile::NativeV55
                                    | Profile::NativeV56
                                    | Profile::NativeV57
                                    | Profile::NativeV58
                                    | Profile::NativeV59
                                    | Profile::NativeV60
                                    | Profile::NativeV61
                                    | Profile::NativeV62
                                    | Profile::NativeV63
                                    | Profile::NativeV64
                                    | Profile::NativeV65
                                    | Profile::NativeV66
                                    | Profile::NativeV67
                                    | Profile::NativeV68
                                    | Profile::NativeV69
                                    | Profile::NativeV70
                                    | Profile::NativeV71
                                    | Profile::NativeV72
                                    | Profile::NativeV73
                                    | Profile::NativeV74
                                    | Profile::NativeV75
                                    | Profile::NativeV76
                                    | Profile::NativeV77
                                    | Profile::NativeV78
                                    | Profile::NativeV79
                                    | Profile::NativeV80
                                    | Profile::NativeV81
                                    | Profile::NativeV82
                            ) && ['?', '*', '+'].contains(&item.cardinality)
                            {
                                deferred.insert(format!("{path}/s{index}/repeat"));
                            } else if is_structural_nullable_continuation(item, grammar)
                                || (grammar.profile == Profile::NativeV82
                                    && item.cardinality == '1'
                                    && matches!(&item.kind, Kind::Call(name)
                                        if grammar.rules.contains_key(name)))
                            {
                                // FOLLOW validates nested repeats and certifies the
                                // actual return of each required object call.
                            } else {
                                return Err("Repetition/optional follow conflict requires unsupported Xtext prediction".into());
                            }
                        }
                        if !nullable {
                            break;
                        }
                    }
                }
            }
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => check_prediction(
            value,
            grammar,
            &format!("{path}/value"),
            deferred,
            scoped_empty_repeats,
            guarded_repeats,
            work_budget,
        )?,
        _ => {}
    }
    Ok(())
}

fn whole_full_predicate(mut expr: &Expr) -> bool {
    while !expr.first_set_predicated {
        match &expr.kind {
            Kind::SyntacticPredicate(_) => return true,
            Kind::Sequence(items) => {
                let [item] = items.as_slice() else {
                    return false;
                };
                if item.cardinality != '1' {
                    return false;
                }
                expr = item;
            }
            _ => break,
        }
    }
    false
}

fn check_left(
    expr: &Expr,
    grammar: &Grammar,
    seen: &mut BTreeSet<String>,
    work_budget: GrammarAnalysisWorkBudget,
) -> Result<(), String> {
    check_left_inner(expr, grammar, seen, &mut work_budget.units(), work_budget)
}
fn check_left_inner(
    expr: &Expr,
    grammar: &Grammar,
    seen: &mut BTreeSet<String>,
    budget: &mut usize,
    work_budget: GrammarAnalysisWorkBudget,
) -> Result<(), String> {
    if *budget == 0 || seen.len() > 64 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    match &expr.kind {
        Kind::Call(name) | Kind::ScalarReference { rule: name, .. } => {
            if let Some(rule) = grammar.rules.get(name) {
                if !seen.insert(name.clone()) {
                    return Err(format!("Left recursion through {name}"));
                }
                check_left_inner(&rule.body, grammar, seen, budget, work_budget)?;
                seen.remove(name);
            }
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => {
            check_left_inner(value, grammar, seen, budget, work_budget)?
        }
        Kind::Alternative(items) => {
            for item in items {
                check_left_inner(item, grammar, &mut seen.clone(), budget, work_budget)?;
            }
        }
        Kind::Sequence(items) => {
            for item in items {
                check_left_inner(item, grammar, seen, budget, work_budget)?;
                if !first_with_work_budget(item, grammar, 0, work_budget)?.1 {
                    break;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn bind_reference_types(
    expression: &mut Expr,
    schema: &Schema,
    aliases: &BTreeMap<String, Vec<String>>,
    profile: Profile,
    imports: &PackageImports,
) -> Result<(), String> {
    match &mut expression.kind {
        Kind::Action(name) | Kind::Capture { class: name, .. } => {
            let (namespace, local) = imported_type(name, aliases, schema, profile, imports)?;
            *name = imported_class_key(schema, namespace, local)?.to_owned();
        }
        Kind::Reference(name)
        | Kind::ScalarReference { target: name, .. }
        | Kind::KeywordReference { target: name, .. }
        | Kind::UnitKeywordReference { target: name, .. } => {
            let (namespace, local) = imported_type(name, aliases, schema, profile, imports)?;
            if namespace == intersect_model::definitions::ecore::ECORE
                && local != "EObject"
                && profile != Profile::NativeV82
            {
                return Err(
                    "Only pinned Ecore EObject is supported as an imported grammar reference target"
                        .into(),
                );
            }
            *name = if namespace == schema.uri
                || namespace == intersect_model::definitions::ecore::ECORE
            {
                type_names::reference_key(schema, namespace, local)?
            } else {
                imported_class_key(schema, namespace, local)?
            }
            .to_owned();
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => {
            bind_reference_types(value, schema, aliases, profile, imports)?
        }
        Kind::Sequence(items) | Kind::Alternative(items) => {
            for item in items {
                bind_reference_types(item, schema, aliases, profile, imports)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn visit_rule_calls<'a>(body: &'a Expr, mut visit: impl FnMut(&'a str)) {
    let mut pending = vec![body];
    while let Some(expr) = pending.pop() {
        match &expr.kind {
            Kind::Call(name) | Kind::ScalarReference { rule: name, .. } => visit(name),
            Kind::Assign { value, .. }
            | Kind::BooleanAssign { value, .. }
            | Kind::SyntacticPredicate(value) => pending.push(value),
            Kind::Sequence(items) | Kind::Alternative(items) => pending.extend(items),
            Kind::Action(_)
            | Kind::Capture { .. }
            | Kind::Literal(_)
            | Kind::UnitLiteral(_)
            | Kind::Reference(_)
            | Kind::UnitKeywordReference { .. }
            | Kind::KeywordReference { .. } => {}
        }
    }
}

fn erased_parser_body(body: &Expr) -> bool {
    matches!(&body.kind, Kind::Sequence(items) if items.iter().all(erased_parser_body))
}

fn emitted_parser_rules(grammar: &Grammar) -> BTreeSet<&str> {
    let mut pending = vec![grammar.entry.as_str()];
    for (name, rule) in &grammar.rules {
        if rule.specialized_entry {
            pending.push(name);
        }
        // A surviving call makes its target eligible for generation even
        // when the caller has no entry. Internal unordered transitions are
        // emitted only with their containing parser body.
        visit_rule_calls(&rule.body, |target| {
            if !unordered::generated(target) {
                pending.push(target);
            }
        });
    }
    let mut emitted = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if let Some(rule) = grammar.rules.get(name)
            && emitted.insert(name)
        {
            visit_rule_calls(&rule.body, |target| pending.push(target));
        }
    }
    emitted
}

fn emitted_decision(rules: Option<&BTreeSet<&str>>, path: &str) -> bool {
    let owner = path
        .strip_prefix("rule/")
        .and_then(|path| path.split('/').next());
    owner
        .zip(rules)
        .is_none_or(|(owner, rules)| rules.contains(owner))
}

impl Grammar {
    pub(crate) fn generator_options(&self) -> GeneratorOptions {
        GeneratorOptions {
            case_insensitive_keywords: self.case_insensitive_keywords,
            parser_backtracking: self.parser_backtracking,
            parser_lookahead: self.parser_lookahead,
        }
    }

    fn is_implicit_terminal_call(&self, name: &str) -> bool {
        matches!(name, "ID" | "STRING" | "INT")
            && (self.profile != Profile::NativeV82 || !self.rules.contains_key(name))
    }

    pub(crate) fn is_terminal_call(&self, name: &str) -> bool {
        self.terminals.contains_key(name) || self.is_implicit_terminal_call(name)
    }

    pub(crate) fn has_terminal_reference_spelling(&self, name: &str) -> bool {
        self.profile == Profile::NativeV82
            && self.terminals.get(name).is_some_and(|terminal| {
                !terminal.fragment
                    && matches!(
                        terminal.datatype,
                        Datatype::EString
                            | Datatype::Builtin(
                                intersect_model::definitions::scalars::Builtin::EString
                            )
                    )
            })
    }
}

fn lower_parser_id_references(expr: &mut Expr) {
    match &mut expr.kind {
        Kind::Reference(target) => {
            expr.kind = Kind::ScalarReference {
                target: std::mem::take(target),
                rule: "ID".into(),
            };
        }
        Kind::Sequence(items) | Kind::Alternative(items) => {
            for item in items {
                lower_parser_id_references(item);
            }
        }
        Kind::Assign { value, .. }
        | Kind::BooleanAssign { value, .. }
        | Kind::SyntacticPredicate(value) => lower_parser_id_references(value),
        _ => {}
    }
}

impl Grammar {
    /// Call depth for the prediction program compiled from this grammar.
    pub(crate) fn prediction_call_depth(&self) -> usize {
        self.call_depth.unwrap_or(DEFAULT_CALL_DEPTH)
    }
}
impl Grammar {
    fn keyword_first(&self, text: &str) -> String {
        match self.keyword_aliases.get(text) {
            Some(terminal) => format!("terminal:{terminal}"),
            None => format!("literal:{}", self.keyword_spelling(text)),
        }
    }

    pub(crate) fn keyword_symbol(&self, text: &str) -> PredictionSymbol {
        match self.keyword_aliases.get(text) {
            Some(terminal) => PredictionSymbol::Terminal(terminal.clone()),
            None => PredictionSymbol::Keyword(self.keyword_spelling(text).into()),
        }
    }

    pub(crate) fn unit_keyword_symbol(&self, units: &[u16]) -> PredictionSymbol {
        PredictionSymbol::UnitKeyword(self.unit_keyword_spelling(units).into())
    }

    pub(crate) fn keyword_spelling<'a>(&'a self, authored: &'a str) -> &'a str {
        self.lexical_prediction
            .as_ref()
            .map_or(authored, |lexer| lexer.keyword_spelling(authored))
    }

    fn unit_keyword_spelling<'a>(&'a self, authored: &'a [u16]) -> &'a [u16] {
        self.lexical_prediction
            .as_ref()
            .map_or(authored, |lexer| lexer.unit_keyword_spelling(authored))
    }

    /// Shared sorted keyword inventory for prediction, runtime and tooling.
    pub fn keywords(&self) -> Vec<String> {
        if let Some(program) = &self.lexical_prediction
            && self.profile == Profile::NativeV82
        {
            return program.compiled_keywords(self);
        }
        self.declared_keywords()
    }

    fn declared_keywords(&self) -> Vec<String> {
        self.declared_literal_keywords().0
    }

    fn declared_literal_keywords(&self) -> (Vec<String>, BTreeSet<Vec<u16>>) {
        fn visit(expr: &Expr, out: &mut Vec<String>, units: &mut BTreeSet<Vec<u16>>) {
            match &expr.kind {
                Kind::Literal(s) | Kind::KeywordReference { text: s, .. } => {
                    if !out.contains(s) {
                        out.push(s.clone());
                    }
                }
                Kind::UnitLiteral(s) | Kind::UnitKeywordReference { units: s, .. } => {
                    units.insert(s.clone());
                }
                Kind::Assign { value, .. }
                | Kind::BooleanAssign { value, .. }
                | Kind::SyntacticPredicate(value) => visit(value, out, units),
                Kind::Sequence(items) | Kind::Alternative(items) => {
                    for item in items {
                        visit(item, out, units);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        let mut units = BTreeSet::new();
        let emitted = (self.profile == Profile::NativeV82).then(|| emitted_parser_rules(self));
        for (name, rule) in &self.rules {
            if emitted
                .as_ref()
                .is_none_or(|rules| rules.contains(name.as_str()))
            {
                visit(&rule.body, &mut out, &mut units);
            }
        }
        out.sort();
        (out, units)
    }
}

fn unit_keyword_first(units: &[u16]) -> String {
    use std::fmt::Write;
    let mut first = String::from("keyword-units:");
    for unit in units {
        let _ = write!(first, "{unit:04x}");
    }
    first
}

#[cfg(test)]
#[test]
fn authored_context_layout_after_grammar() {
    println!(
        "authored_context_grammar_layout={{\"imports\":{},\"parser\":{},\"source_context\":{}}}",
        std::mem::size_of::<PackageImports>(),
        std::mem::size_of::<Parser>(),
        std::mem::size_of::<SourceProgramContext<'_, '_>>()
    );
}

// Transitional backend publication guard. It stays private to the backend while
// the Xtext owner migrates; no external schema/grammar binding factory exposes it.
pub(crate) struct RuntimeOwnerPublicationPermit {
    _private: (),
}

pub(crate) trait RuntimeGrammarContext {
    fn runtime_grammar(&self) -> Option<&Grammar>;
}
impl RuntimeGrammarContext for Grammar {
    fn runtime_grammar(&self) -> Option<&Grammar> {
        Some(self)
    }
}

/// Requested compiler limits and proof policy; this data carries no admission.
#[derive(Clone, Copy)]
pub struct RuntimeGrammarRequest {
    pub policy: RuntimeGuardedPolicy,
    pub work_budget: GrammarAnalysisWorkBudget,
    pub call_depth: usize,
}

pub enum RuntimeGrammarError {
    Diagnostic(Diagnostic),
    NoObligations,
    Publication(String),
}

/// Immutable result of fresh grammar compilation and private owner binding.
/// There is no constructor from a grammar/admission tuple or approval flag.
///
/// ```compile_fail
/// use intersect_text::grammar::CompiledRuntimeGrammar;
/// fn load(input: &str) -> Result<CompiledRuntimeGrammar, serde_json::Error> {
///     serde_json::from_str(input)
/// }
/// ```
pub struct CompiledRuntimeGrammar {
    grammar: Box<Grammar>,
    admission: RuntimeGuardedAdmission,
}
impl CompiledRuntimeGrammar {
    pub fn grammar(&self) -> &Grammar {
        &self.grammar
    }
    pub fn admission(&self) -> &RuntimeGuardedAdmission {
        &self.admission
    }
    /// Consume the owner into ordinary export data, discarding admission.
    pub fn into_metadata(self) -> Grammar {
        *self.grammar
    }
    pub fn save(&self) -> Result<SavedRuntimeGrammar, String> {
        Ok(SavedRuntimeGrammar {
            compiler_identity: crate::compiler_identity().to_owned(),
            grammar: (*self.grammar).clone(),
            admission: self.admission.save()?,
        })
    }
    /// Restore only this native host's previous compiler output, matched by its
    /// compiler identity and section digests. This is the existing trusted host
    /// cache exception, never an untrusted model/network/browser load. Both
    /// modes trust the saved requirement set; recompilation remains the oracle.
    /// Optional model preparation caches are not restored by this operation.
    pub fn load_host_cache(
        saved: SavedRuntimeGrammar,
        mode: RuntimeAdmissionLoadMode,
    ) -> Result<Self, String> {
        let SavedRuntimeGrammar {
            compiler_identity,
            mut grammar,
            admission,
        } = saved;
        if compiler_identity != crate::compiler_identity() {
            return Err("Saved grammar compiler identity differs; rebuild from sources".into());
        }
        if !grammar.profile.supports_guarded_runtime() {
            return Err("Saved draft package requires NativeV80 or NativeV82".into());
        }
        grammar.call_depth = Some(admission.call_depth());
        grammar
            .parser_prediction
            .as_mut()
            .ok_or("Saved draft package has no prediction program")?
            .restore_host_cache_transients(grammar.profile);
        let grammar = Box::new(grammar);
        let permit = RuntimeOwnerPublicationPermit { _private: () };
        let admission =
            RuntimeGuardedAdmission::load_host_cache(admission, &permit, grammar.as_ref(), mode)?;
        Ok(Self { grammar, admission })
    }
}

/// Saved native-host data, not executable authority. Deserialization alone
/// grants nothing; only the explicit trusted-host loader above publishes it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedRuntimeGrammar {
    compiler_identity: String,
    grammar: Grammar,
    admission: SavedRuntimeAdmission,
}

/// Compile and bind one actual grammar using the canonical backend. The model
/// context is checked source output; the private publication guard never escapes.
#[allow(clippy::too_many_arguments)]
pub fn compile_runtime_sources_with_package_imports(
    bundle: &intersect_model::definitions::bundle::DefinitionBundle,
    entry: &intersect_model::definitions::bundle::SourceId,
    model: &mut intersect_model::definitions::model_definition::CheckedModelCompilation<'_>,
    profile: Profile,
    limits: SourceLimits,
    settings: &[intersect_model::definitions::setting::ComputedSettingContract],
    mut imports: PackageImports<'_>,
    observation: Option<admission_observation::AnalysisWorkObservers<'_>>,
    prefix: Option<&SourcePrefixDiagnostic<'_>>,
    order: RecursiveFrontierOrder,
    pool: Option<&admission_observation::pool_blocks::CompilerPoolDiagnostic>,
    request: RuntimeGrammarRequest,
) -> Result<CompiledRuntimeGrammar, RuntimeGrammarError> {
    if !profile.supports_guarded_runtime() {
        return Err(RuntimeGrammarError::Publication(
            "Runtime guarded admission requires explicit NativeV80 or NativeV82 ordinary sources"
                .into(),
        ));
    }
    if !std::ptr::eq(bundle, model.sources()) {
        return Err(RuntimeGrammarError::Publication(
            "Runtime grammar requires its actual checked model source world".into(),
        ));
    }
    // Runtime correspondence uses the checked model's actual inventory, never
    // declaration data supplied from another compilation by a native caller.
    imports.declarations = model.take_declarations();
    let mut admission =
        RuntimeGuardedAdmission::new_with_policy_and_budget(request.policy, request.work_budget)
            .with_call_depth(request.call_depth)
            .map_err(RuntimeGrammarError::Publication)?;
    let grammar = compile_sources_with_package_imports_prediction_policy(
        bundle,
        entry,
        model,
        profile,
        limits,
        settings,
        imports,
        observation,
        prefix,
        order,
        pool,
        Some(&mut admission),
    )
    .map_err(|error| RuntimeGrammarError::Diagnostic(error.primary()))?;
    if admission.decision_count() == 0 {
        return Err(RuntimeGrammarError::NoObligations);
    }
    if !admission.owner_allocation_reserved() {
        return Err(RuntimeGrammarError::Publication(
            "Runtime owner allocation was not reserved by successful sealing".into(),
        ));
    }
    // Sealing prepaid the original owner reservation and fixed publication.
    // Its grammar is placed exactly once before any owner address is retained.
    let grammar = Box::new(grammar);
    let permit = RuntimeOwnerPublicationPermit { _private: () };
    admission
        .bind_owner(&permit, grammar.as_ref())
        .map_err(RuntimeGrammarError::Publication)?;
    Ok(CompiledRuntimeGrammar { grammar, admission })
}
