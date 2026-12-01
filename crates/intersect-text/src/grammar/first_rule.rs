//! Handwritten contextual first-rule admission shared by native source adapters.
//! Categories come from freshly resolved classifiers, never serialized approval.
use super::syntax::{Located, Rule, RuleKind, Syntax};
use intersect_model::definitions::bundle::SourceSpan;
use intersect_model::definitions::schema::Diagnostic;

/// Source-local classification retained while a used-grammar closure is composed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub contains_non_datatype_parser: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    NonParser,
    Parser { datatype: bool, fragment: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    ParserRequired,
    DatatypeFirst,
    FragmentFirst,
}
impl Issue {
    pub fn message(self) -> &'static str {
        match self {
            Self::ParserRequired => "The first rule must be a parser rule.",
            Self::DatatypeFirst => "The first rule must be a parser rule, but is a data type rule.",
            Self::FragmentFirst => "The first rule must not be a fragment",
        }
    }

    pub(crate) fn diagnostic(self, syntax: &Syntax, source: Option<&str>) -> Diagnostic {
        let (start, end) = syntax
            .rules
            .first()
            .map_or((syntax.start, syntax.end), |r| {
                if self == Self::FragmentFirst {
                    source
                        .and_then(|source| fragment_keyword_span(source, r))
                        .unwrap_or((r.start, r.value.name.start))
                } else {
                    (r.value.name.start, r.value.name.end)
                }
            });
        Diagnostic::from_span(
            SourceSpan {
                source: syntax.source.clone(),
                start,
                end,
            },
            self.message(),
        )
    }
}
/// Pinned default-validator branch order. EDataType is tested before fragment.
pub fn check(first: Option<Category>, contains_non_datatype_parser: bool) -> Result<(), Issue> {
    match first {
        Some(Category::NonParser) if contains_non_datatype_parser => Err(Issue::ParserRequired),
        Some(Category::Parser { datatype: true, .. }) if contains_non_datatype_parser => {
            Err(Issue::DatatypeFirst)
        }
        Some(Category::Parser {
            datatype: false,
            fragment: true,
        }) => Err(Issue::FragmentFirst),
        _ => Ok(()),
    }
}
/// Validate authored order with resolved local categories and exact used closure.
/// Terminal/enum declarations are not ParserRule instances, regardless of their
/// runtime representation. Null/wildcard classifiers are not datatypes.
pub fn validate(
    syntax: &Syntax,
    used: Summary,
    is_datatype: impl FnMut(&Located<Rule>) -> Result<bool, Diagnostic>,
) -> Result<Summary, Diagnostic> {
    validate_with_source(syntax, None, used, is_datatype)
}

pub(crate) fn validate_with_source(
    syntax: &Syntax,
    source: Option<&str>,
    used: Summary,
    is_datatype: impl FnMut(&Located<Rule>) -> Result<bool, Diagnostic>,
) -> Result<Summary, Diagnostic> {
    let (summary, first) = classify(syntax, used, is_datatype)?;
    check(first, summary.contains_non_datatype_parser)
        .map_err(|issue| issue.diagnostic(syntax, source))?;
    Ok(summary)
}

pub(crate) fn classify<E>(
    syntax: &Syntax,
    used: Summary,
    mut is_datatype: impl FnMut(&Located<Rule>) -> Result<bool, E>,
) -> Result<(Summary, Option<Category>), E> {
    let mut contains = used.contains_non_datatype_parser;
    let mut first = None;
    for (index, rule) in syntax.rules.iter().enumerate() {
        let category = if matches!(rule.value.kind, RuleKind::Parser | RuleKind::Fragment) {
            let datatype = is_datatype(rule)?;
            contains |= !datatype;
            Category::Parser {
                datatype,
                fragment: rule.value.kind == RuleKind::Fragment,
            }
        } else {
            Category::NonParser
        };
        if index == 0 {
            first = Some(category);
        }
    }
    Ok((
        Summary {
            contains_non_datatype_parser: contains,
        },
        first,
    ))
}

fn fragment_keyword_span(source: &str, rule: &Located<Rule>) -> Option<(usize, usize)> {
    let start = rule.value.annotations.last().map_or(rule.start, |a| a.end);
    let prefix = source.get(start..rule.value.name.start)?;
    let token = super::lex_syntax(prefix).ok()?.tokens.into_iter().next()?;
    (!token.quoted && token.text == "fragment").then_some((start + token.start, start + token.end))
}

/// The ordinary adapter consumes the existing resolved return-type analysis.
/// Local source order is retained separately from the effective runtime maps.
pub(super) fn validate_compiled(
    syntax: &Syntax,
    source: Option<&str>,
    grammar: &super::Grammar,
    schema: &intersect_model::definitions::schema::Schema,
    used: Summary,
) -> Result<Summary, Diagnostic> {
    let mut resolved = grammar.clone();
    super::datatype::infer(&mut resolved, schema).map_err(|failure| {
        Diagnostic::at_source(&syntax.source, syntax.start, syntax.end, failure.message)
    })?;
    validate_resolved(syntax, source, &resolved, used)
}

pub(super) fn validate_resolved(
    syntax: &Syntax,
    source: Option<&str>,
    resolved: &super::Grammar,
    used: Summary,
) -> Result<Summary, Diagnostic> {
    validate_with_source(syntax, source, used, |rule| {
        resolved
            .rules
            .get(&rule.value.name.value)
            .map(|resolved| resolved.datatype.is_some())
            .ok_or_else(|| {
                Diagnostic::at_source(
                    &syntax.source,
                    rule.start,
                    rule.end,
                    "Missing resolved authored parser category",
                )
            })
    })
}
