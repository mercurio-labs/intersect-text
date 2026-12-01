//! Handwritten source-authoritative named entries over the shared interpreter.
//! Entry selection is invocation state, never serialized executable authority.
use super::*;
use crate::grammar::SourceLimits;
use crate::grammar::syntax;
use crate::grammar::syntax::RuleKind;
use crate::grammar::visit_rule_calls;
use crate::package::CompilationSourcePolicy;
use intersect_model::definitions::bundle::DefinitionBundle;
use intersect_model::definitions::bundle::SourceId;
use intersect_model::definitions::bundle::SourceKind;
use intersect_model::definitions::bundle::SourceSpan;

#[path = "entry_warnings.rs"]
mod warnings;
pub use warnings::GrammarWarning;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum EntryValue {
    Object(String),
    /// The generated datatype parser's raw token text, before AST conversion.
    Datatype(String),
    /// Raw token text containing an isolated UTF-16 code unit.
    DatatypeUtf16(Vec<u16>),
    /// The rule produced no object or datatype token text.
    Empty,
}
impl EntryValue {
    pub(crate) fn from_parse_value(value: &Value, datatype: bool) -> Result<Self, String> {
        match value {
            Value::Null => Ok(Self::Empty),
            Value::String(text) if datatype => Ok(Self::Datatype(text.clone())),
            Value::String(id) => Ok(Self::Object(id.clone())),
            Value::Array(units) if datatype => units
                .iter()
                .map(|unit| {
                    unit.as_u64()
                        .and_then(|unit| u16::try_from(unit).ok())
                        .ok_or_else(|| "Invalid datatype entry code unit".to_owned())
                })
                .collect::<Result<_, _>>()
                .map(Self::DatatypeUtf16),
            _ => Err("Invalid parser entry result".into()),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EntryEvaluation {
    pub evaluation: Evaluation,
    pub values: BTreeMap<String, EntryValue>,
}
#[derive(Clone, Debug)]
pub struct EntryRule {
    pub declaration: SourceSpan,
    pub datatype: bool,
}
/// A rebuilt package and its actual public entry catalog. Existing Package DTOs,
/// compiler profiles and archive payloads retain their original contracts.
pub struct EntryLanguage {
    package: Package,
    entries: BTreeMap<String, EntryRule>,
    qualified_symbols: BTreeMap<String, String>,
    grammar_warnings: Vec<GrammarWarning>,
}
impl EntryLanguage {
    pub fn prepare(
        package: &Package,
        host: CompilationSourcePolicy,
    ) -> Result<Self, Vec<Diagnostic>> {
        Self::prepare_with_context(package, &[], None, host)
    }
    pub fn prepare_with_context(
        package: &Package,
        settings: &[intersect_model::definitions::setting::ComputedSettingContract],
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
        host: CompilationSourcePolicy,
    ) -> Result<Self, Vec<Diagnostic>> {
        let package = crate::recompile_with_context(package, settings, conversions, host)?;
        let failure = |message: &str| vec![Diagnostic::new("entry", 0, 0, message)];
        let (bundle, source) = if let Some(inputs) = &package.xtext_inference {
            (&inputs.bundle, &inputs.grammar)
        } else if let Some(inputs) = &package.compilation {
            (
                &inputs.bundle,
                inputs
                    .xtext
                    .as_ref()
                    .ok_or_else(|| failure("Named entries require authoritative grammar inputs"))?,
            )
        } else {
            return Err(failure("Named entries require original compilation inputs"));
        };
        let grammar = package
            .grammar
            .as_ref()
            .ok_or_else(|| failure("Package has no text grammar"))?;
        let retained_entries = grammar.profile == grammar::Profile::NativeV82;
        let policy = package.source_policy.unwrap_or_default();
        let declarations = declarations(
            bundle,
            source,
            SourceLimits {
                source_bytes: policy.xtext_bytes,
                declarations: policy.xtext_declarations,
            },
            retained_entries,
        )?;
        let mut grammar_warnings = Vec::new();
        warnings::collect(&declarations, &package, &mut grammar_warnings);
        let EntryDeclarations {
            by_symbol,
            authored,
        } = declarations;
        let mut available = BTreeSet::new();
        if retained_entries {
            // A named entry needs an incoming call from a viable rule body.
            // An explicit ancestor call contributes its exact resolved target.
            available.insert(grammar.entry.as_str());
            for (symbol, rule) in &grammar.rules {
                if rule.specialized_entry {
                    available.insert(symbol.as_str());
                }
                visit_rule_calls(&rule.body, |name| {
                    available.insert(name);
                });
            }
        } else {
            let mut pending = vec![grammar.entry.as_str()];
            while let Some(name) = pending.pop() {
                if available.insert(name)
                    && let Some(rule) = grammar.rules.get(name)
                {
                    visit_rule_calls(&rule.body, |name| pending.push(name));
                }
            }
        }
        if retained_entries && !grammar.parameterized_rules.is_empty() {
            let candidates = by_symbol
                .iter()
                .filter(|(symbol, (kind, _))| {
                    *kind == RuleKind::Parser
                        && retained_name(symbol).is_none()
                        && grammar.rules.contains_key(*symbol)
                        && !available.contains(symbol.as_str())
                })
                .map(|(symbol, _)| symbol.as_str())
                .collect();
            available.extend(
                crate::inference::called_default_parameter_entries(
                    &authored,
                    candidates,
                    grammar.analysis_work_budget.units(),
                )
                .map_err(|diagnostic| vec![diagnostic])?,
            );
        }
        let mut entries = BTreeMap::new();
        let mut qualified_symbols = BTreeMap::new();
        for (symbol, (kind, span)) in &by_symbol {
            let Some(rule) = grammar.rules.get(symbol) else {
                continue;
            };
            if *kind != RuleKind::Parser || rule.fragment || !available.contains(symbol.as_str()) {
                continue;
            }
            let name = match retained_name(symbol) {
                Some((grammar_name, rule)) => {
                    let name = format!("{}::{rule}", grammar_name.replace('.', "::"));
                    qualified_symbols.insert(name.clone(), symbol.clone());
                    name
                }
                None => symbol.clone(),
            };
            entries.insert(
                name,
                EntryRule {
                    declaration: span.clone(),
                    datatype: rule.datatype.is_some(),
                },
            );
        }
        Ok(Self {
            package,
            entries,
            qualified_symbols,
            grammar_warnings,
        })
    }
    pub fn package(&self) -> &Package {
        &self.package
    }
    /// NativeV82 exposes retained parent entries under their fully qualified
    /// source names, such as `example::Base::Value`.
    pub fn entries(&self) -> &BTreeMap<String, EntryRule> {
        &self.entries
    }
    /// Non-fatal NativeV82 grammar warnings from the retained authored sources.
    pub fn grammar_warnings(&self) -> &[GrammarWarning] {
        &self.grammar_warnings
    }
    pub(crate) fn entry_symbol<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        self.entries.get(name).map(|_| {
            self.qualified_symbols
                .get(name)
                .map_or(name, String::as_str)
        })
    }
    pub fn evaluate(
        &self,
        entry: &str,
        sources: &[Source],
        limits: EvaluationLimits,
    ) -> Result<EntryEvaluation, String> {
        self.evaluate_with_context(
            entry,
            sources,
            limits,
            None,
            None,
            &query::PackageDerived(&self.package),
        )
    }
    pub fn evaluate_with_context(
        &self,
        entry: &str,
        sources: &[Source],
        limits: EvaluationLimits,
        conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
        settings: Option<&setting::TextSettings<'_>>,
        derived: &dyn query::DerivedValues,
    ) -> Result<EntryEvaluation, String> {
        let Some(symbol) = self.entry_symbol(entry) else {
            if sources.is_empty() {
                return Err(format!("No emitted no-argument parser entry for {entry}"));
            }
            return Ok(EntryEvaluation {
                evaluation: Evaluation {
                    model: Model {
                        schema_revision: self.package.schema.revision.clone(),
                        ..Model::default()
                    },
                    diagnostics: sources
                        .iter()
                        .map(|s| {
                            Diagnostic::new(
                                &s.uri,
                                0,
                                0,
                                format!("No emitted no-argument parser entry for {entry}"),
                            )
                        })
                        .collect(),
                    references: vec![],
                    derived: BTreeMap::new(),
                },
                values: BTreeMap::new(),
            });
        };
        let mut store = new_evaluation_store(&self.package)?;
        let mut values = BTreeMap::new();
        let result = storage::atomic(&mut store, |store| {
            evaluate_staged(
                &self.package,
                sources,
                Invocation {
                    limits,
                    entry: Some(symbol),
                    values: Some(&mut values),
                    documents: None,
                },
                store,
                conversions,
                settings,
                derived,
            )
        })?;
        Ok(EntryEvaluation {
            evaluation: Evaluation {
                model: store.into_model()?,
                diagnostics: result.diagnostics,
                references: result.references,
                derived: result.derived,
            },
            values,
        })
    }
}

fn retained_name(symbol: &str) -> Option<(&str, &str)> {
    symbol.strip_prefix('@')?.rsplit_once("::")
}

struct EntryDeclarations {
    by_symbol: BTreeMap<String, (RuleKind, SourceSpan)>,
    authored: Vec<syntax::Syntax>,
}

fn declarations(
    bundle: &DefinitionBundle,
    entry: &SourceId,
    limits: SourceLimits,
    retained_entries: bool,
) -> Result<EntryDeclarations, Vec<Diagnostic>> {
    let mut pending = vec![(entry.clone(), false)];
    let mut seen = BTreeSet::new();
    let mut parsed = BTreeMap::new();
    let mut declarations = BTreeMap::new();
    let mut authored = Vec::new();
    while let Some((id, complete)) = pending.pop() {
        let fail = |message: String| vec![Diagnostic::at_source(&id, 0, 1, message)];
        if complete {
            let syntax = parsed
                .remove(&id)
                .ok_or_else(|| fail("Missing prepared entry grammar".into()))?;
            let syntax: syntax::Syntax = syntax;
            for rule in &syntax.rules {
                let name = &rule.value.name.value;
                let span = SourceSpan {
                    source: id.clone(),
                    start: rule.start,
                    end: rule.end,
                };
                if retained_entries {
                    let symbol = format!("@{}::{name}", syntax.name.value);
                    declarations.insert(symbol, (rule.value.kind, span.clone()));
                }
                declarations.insert(name.clone(), (rule.value.kind, span));
            }
            if retained_entries {
                authored.push(syntax);
            }
            continue;
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        let source = bundle.source(&id).map_err(fail)?;
        let syntax = syntax::parse(source, limits).map_err(|e| vec![e])?;
        pending.push((id.clone(), true));
        for parent in &syntax.parents {
            let mut selected = None;
            for dependency in &source.dependencies {
                let candidate = bundle.source(dependency).map_err(fail)?;
                if candidate.kind == SourceKind::Xtext
                    && syntax::grammar_name(candidate, limits)
                        .map_err(|e| vec![e])?
                        .value
                        == parent.value
                    && selected.replace(candidate.id.clone()).is_some()
                {
                    return Err(fail("Ambiguous exact parent grammar".into()));
                }
            }
            match selected {
                Some(id) => pending.push((id, false)),
                None if parent.value == "org.eclipse.xtext.common.Terminals" => {}
                None => return Err(fail("Missing exact parent grammar".into())),
            }
        }
        parsed.insert(id, syntax);
    }
    Ok(EntryDeclarations {
        by_symbol: declarations,
        authored,
    })
}
