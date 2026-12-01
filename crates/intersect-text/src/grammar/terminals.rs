//! Native terminal programs. Recognition follows Mercurio's committed FIRST-based
//! matcher contract (MIT); provenance and remaining arbitration are documented in
//! docs/xtext-day07-design.md. No language-specific names or generated Pilot tables.
use super::{Grammar, Kind, Parser, lexer_prediction::LexicalDecision};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[path = "terminal_initial_reuse.rs"]
mod initial_reuse;
pub(super) use initial_reuse::ReusableTerminalPredictions;
use initial_reuse::ReusedPrediction;
#[path = "terminal_units.rs"]
mod units;
use units::{BufferedUnits, StringUnits, UnitInput};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Terminal {
    #[serde(default, skip_serializing_if = "super::is_false")]
    pub override_declared: bool,
    #[serde(default, skip_serializing_if = "super::is_false")]
    pub fragment: bool,
    pub datatype: super::Datatype,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nominal_return: Option<intersect_model::definitions::resources::DeclarationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enumeration: Option<String>,
    pub identity: String,
    pub start: usize,
    pub end: usize,
    pub body: Expression,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Expression {
    pub kind: Operation,
    pub cardinality: char,
    pub first: Vec<(u16, u16)>,
    pub nullable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<super::LexerPrediction>,
    /// Source-regenerated enter/exit decision, independently scoped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cardinality_decision: Option<super::LexerPrediction>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Operation {
    Literal(Vec<u16>),
    Range(u16, u16),
    Wildcard,
    /// This wildcard still requires a unit in prediction. A committed match
    /// at EOF leaves the input position unchanged and continues with the suffix.
    CommittedWildcard,
    Eof,
    NotCharacters(Vec<(u16, u16)>),
    /// Authored operand retained after resolution. Older profiles prove a
    /// one-unit domain; V62 separately projects eligible source lexer sets.
    /// Neither path substitutes FIRST for the resolved operand.
    Negated {
        operand: Box<Expression>,
        excluded: Vec<(u16, u16)>,
    },
    Until(Vec<u16>),
    /// Original source operand and source-regenerated rule-local loop decision.
    /// The delimiter language is not flattened into a string or lookup table.
    UntilOperand {
        operand: Box<Expression>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decision: Option<super::LexerPrediction>,
    },
    Call {
        name: String,
        body: Option<Box<Expression>>,
    },
    RecursiveCall(String),
    NullableRecursiveCall {
        name: String,
        eof_only: bool,
    },
    RecursiveRoot {
        name: String,
        body: Box<Expression>,
    },
    Sequence(Vec<Expression>),
    Alternative(Vec<Expression>),
}
/// A recursive target's zero-width behavior before any call-site quantifier.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum EmptyMatch {
    Never,
    AtEof,
    Always,
}

fn expression(kind: Operation) -> Expression {
    Expression {
        kind,
        cardinality: '1',
        first: Vec::new(),
        nullable: false,
        decision: None,
        cardinality_decision: None,
    }
}
fn parse_expression(p: &mut Parser, profile: super::Profile) -> Result<Expression, String> {
    p.depth += 1;
    if p.depth > 64 {
        return Err("Grammar nesting budget exceeded".into());
    }
    let mut choices = vec![parse_sequence(p, profile)?];
    while p.eat("|") {
        choices.push(parse_sequence(p, profile)?);
    }
    p.depth -= 1;
    Ok(if choices.len() == 1 {
        choices.remove(0)
    } else {
        expression(Operation::Alternative(choices))
    })
}
fn parse_sequence(p: &mut Parser, profile: super::Profile) -> Result<Expression, String> {
    let mut items = Vec::new();
    while p.pos < p.tokens.len() && !p.peek("|") && !p.peek(")") && !p.peek(";") {
        let mut item = parse_element(p, profile)?;
        for cardinality in ['?', '*', '+'] {
            if p.eat(&cardinality.to_string()) {
                // Xtext emits a single Until scan through singleton groups.
                // A quantifier on a group with other elements still applies.
                if profile != super::Profile::NativeV82 || !single_until(&item) {
                    item.cardinality = cardinality;
                }
                break;
            }
        }
        items.push(item);
    }
    if items.is_empty() {
        return Err("Empty terminal branch is unsupported".into());
    }
    if profile == super::Profile::NativeV82 {
        items.retain(|item| item.cardinality != '1' || !omitted_range(item));
    }
    Ok(if items.len() == 1 {
        items.remove(0)
    } else {
        expression(Operation::Sequence(items))
    })
}
fn single_until(mut expression: &Expression) -> bool {
    while let Operation::Sequence(items) = &expression.kind {
        let [item] = items.as_slice() else {
            return false;
        };
        expression = item;
    }
    matches!(expression.kind, Operation::UntilOperand { .. })
}

fn omitted_range(expr: &Expression) -> bool {
    match &expr.kind {
        Operation::Sequence(items) => match items.as_slice() {
            [] => true,
            [only] if only.cardinality == '1' => omitted_range(only),
            _ => false,
        },
        Operation::Call {
            body: Some(body), ..
        } if body.cardinality == '1' => omitted_range(body),
        _ => false,
    }
}

fn has_inline_range_omission(expr: &Expression) -> bool {
    match &expr.kind {
        Operation::Sequence(items) => {
            items.is_empty() || items.iter().any(has_inline_range_omission)
        }
        Operation::Alternative(items) => items.iter().any(has_inline_range_omission),
        _ => false,
    }
}

fn parse_element(p: &mut Parser, profile: super::Profile) -> Result<Expression, String> {
    let native = profile == super::Profile::NativeV82;
    if native && p.peek_pair(".", ".") {
        return Err("Unexpected terminal range operator '..'".into());
    }
    if native && p.peek("-") && !p.peek_pair("-", ">") {
        return Err("Terminal Until requires contiguous '->'".into());
    }
    let token = p.take()?;
    let escaped = !token.quoted && token.text == "^";
    let token = p.identifier_token(token)?;
    let item = if token.quoted {
        let units = literal_units(p, &token);
        if p.peek_pair(".", ".")
            || (!native
                && p.peek(".")
                && p.tokens
                    .get(p.pos + 1)
                    .is_some_and(|t| !t.quoted && t.text == "."))
        {
            p.require(".")?;
            p.require(".")?;
            let right = p.take()?;
            let right: Vec<_> = if right.quoted {
                literal_units(p, &right)
            } else {
                return Err("Terminal range requires a quoted upper endpoint".into());
            };
            let kind = match (units.as_slice(), right.as_slice()) {
                ([low], [high]) if low <= high || native => Operation::Range(*low, *high),
                // Recover the surviving terminal expression from the authored
                // endpoint widths. A multi-unit lower endpoint leaves the upper
                // literal. A single-unit lower endpoint followed by a multi-unit
                // upper endpoint consumes the range syntax without a matcher.
                ([_, _, ..], [_, ..]) if native => Operation::Literal(right),
                ([_], [_, _, ..]) if native => Operation::Sequence(Vec::new()),
                _ => return Err("Invalid UTF-16 terminal character range".into()),
            };
            expression(kind)
        } else {
            expression(Operation::Literal(units))
        }
    } else if token.text == "!" && p.hidden.is_some() && profile.has_terminal_operand_negation() {
        p.depth += 1;
        if p.depth > 64 {
            return Err("Grammar nesting budget exceeded".into());
        }
        let operand = parse_element(p, profile)?;
        p.depth -= 1;
        expression(Operation::Negated {
            operand: Box::new(operand),
            excluded: Vec::new(),
        })
    } else if token.text == "!" && p.hidden.is_some() {
        let grouped = p.eat("(");
        let mut excluded = Vec::new();
        loop {
            let value = p.take()?;
            let units: Vec<_> = value.text.encode_utf16().collect();
            if !value.quoted || units.len() != 1 {
                return Err("Terminal negation requires single UTF-16 characters".into());
            }
            excluded.push((units[0], units[0]));
            if !grouped || !p.eat("|") {
                break;
            }
        }
        if grouped {
            p.require(")")?;
        }
        expression(Operation::NotCharacters(merged(excluded)))
    } else if token.text == "-" && p.hidden.is_some() {
        p.require(">")?;
        if profile.has_until_operands() {
            p.depth += 1;
            if p.depth > 64 {
                return Err("Grammar nesting budget exceeded".into());
            }
            let operand = parse_element(p, profile)?;
            p.depth -= 1;
            return Ok(expression(Operation::UntilOperand {
                operand: Box::new(operand),
                decision: None,
            }));
        }
        let value = p.take()?;
        if !value.quoted || value.text.is_empty() {
            return Err("Terminal until requires a nonempty literal delimiter".into());
        }
        expression(Operation::Until(value.text.encode_utf16().collect()))
    } else if token.text == "." && p.hidden.is_some() {
        expression(if native {
            Operation::CommittedWildcard
        } else {
            Operation::Wildcard
        })
    } else if !escaped && token.text == "EOF" && p.hidden.is_some() {
        expression(Operation::Eof)
    } else if token.text == "(" {
        let inner = parse_expression(p, profile)?;
        p.require(")")?;
        expression(Operation::Sequence(vec![inner]))
    } else if p.hidden.is_some()
        && token
            .text
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
    {
        expression(Operation::Call {
            name: p.rule_name_tail(super::rule_id_segment(token.text, escaped))?,
            body: None,
        })
    } else {
        return Err(format!("Unsupported terminal construct '{}'", token.text));
    };
    Ok(item)
}
fn literal_units(p: &mut Parser, token: &super::Token) -> Vec<u16> {
    p.quoted_units
        .remove(&token.start)
        .unwrap_or_else(|| token.text.encode_utf16().collect())
}
fn merged(mut ranges: Vec<(u16, u16)>) -> Vec<(u16, u16)> {
    ranges.sort_unstable();
    let mut result: Vec<(u16, u16)> = Vec::new();
    for (low, high) in ranges {
        if let Some(last) = result.last_mut()
            && u32::from(low) <= u32::from(last.1) + 1
        {
            last.1 = last.1.max(high);
            continue;
        }
        result.push((low, high));
    }
    result
}

fn range_domain(low: u16, high: u16) -> Vec<(u16, u16)> {
    // Keep the authored endpoints for committed diagnostics. A descending
    // range contributes no characters to FIRST sets or range unions.
    if low <= high {
        vec![(low, high)]
    } else {
        Vec::new()
    }
}

pub(super) fn requires_descending_range(expr: &Expression) -> bool {
    if matches!(expr.cardinality, '?' | '*') {
        return false;
    }
    match &expr.kind {
        Operation::Range(low, high) => low > high,
        Operation::Sequence(items) => items.iter().any(requires_descending_range),
        Operation::Alternative(items) => items.iter().all(requires_descending_range),
        Operation::Call {
            body: Some(body), ..
        }
        | Operation::RecursiveRoot { body, .. }
        | Operation::UntilOperand { operand: body, .. } => requires_descending_range(body),
        _ => false,
    }
}

/// Complement a normalized set in the UTF-16 code-unit domain. EOF is separate.
fn complement(excluded: &[(u16, u16)]) -> Vec<(u16, u16)> {
    let mut result = Vec::new();
    let mut cursor = 0u32;
    for &(low, high) in excluded {
        if cursor < u32::from(low) {
            result.push((cursor as u16, low - 1));
        }
        cursor = u32::from(high) + 1;
    }
    if cursor <= u32::from(u16::MAX) {
        result.push((cursor as u16, u16::MAX));
    }
    result
}
/// Prove the entire resolved operand language consumes exactly one code unit.
/// FIRST alone is insufficient: e.g. 'ab' has FIRST('a') but width two.
fn unit_domain(expr: &Expression, budget: &mut usize) -> Result<Vec<(u16, u16)>, String> {
    if *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    if expr.cardinality != '1' {
        return Err("Terminal negation operand must match exactly one UTF-16 unit; cardinalities are unsupported".into());
    }
    match &expr.kind {
        Operation::Literal(text) if text.len() == 1 => Ok(vec![(text[0], text[0])]),
        Operation::Range(low, high) => Ok(vec![(*low, *high)]),
        Operation::Wildcard | Operation::CommittedWildcard => Ok(vec![(0, u16::MAX)]),
        Operation::NotCharacters(excluded) | Operation::Negated { excluded, .. } => {
            Ok(complement(excluded))
        }
        Operation::Call { name, body } => unit_domain(
            body.as_ref().ok_or_else(|| format!("Unresolved terminal call {name}"))?,
            budget,
        ),
        Operation::Alternative(items) => {
            let mut domain = Vec::new();
            for item in items {
                domain.extend(unit_domain(item, budget)?);
            }
            Ok(merged(domain))
        }
        Operation::Sequence(items) if items.len() == 1 => unit_domain(&items[0], budget),
        Operation::Eof => Err("Terminal negation cannot contain EOF".into()),
        Operation::Literal(_) => Err("Terminal negation operand must match exactly one UTF-16 unit; empty and multi-unit literals are unsupported".into()),
        Operation::RecursiveCall(_) | Operation::NullableRecursiveCall { .. } | Operation::RecursiveRoot { .. } | Operation::Until(_) | Operation::UntilOperand { .. } | Operation::Sequence(_) => Err("Terminal negation operand is not a proved one-UTF-16-unit domain".into()),
    }
}
/// A source lexer-set projection is distinct from a one-unit language proof.
/// Pinned clean generated lexers ignore multi-unit keywords in a negated set.
/// Keep source structure and qualification boundaries explicit rather than
/// interpreting such a keyword as its first character.
struct NegationProjection {
    excluded: Vec<(u16, u16)>,
    // Keep source provenance even when an inner negation becomes a unit set.
    multi_keyword: bool,
    // Older profiles qualify only an unwrapped literal or literal-only
    // fragment call chain. NativeV82 also projects grouped fragments and lexer-only helpers.
    literal_chain: bool,
}
impl NegationProjection {
    fn unit(excluded: Vec<(u16, u16)>) -> Self {
        Self {
            excluded,
            multi_keyword: false,
            literal_chain: false,
        }
    }
}
#[derive(Clone, Copy)]
enum NegationCalls<'a> {
    Legacy,
    // A recursive FIRST walk can inspect the set before terminal preparation
    // checks whether the declaration is independently visible to the parser.
    Inspect,
    Scoped(&'a BTreeSet<String>),
}

fn negates_authored_eof(operand: &Expression) -> bool {
    // Validation follows containment in the authored operand. An EOF inside
    // a called rule belongs to that declaration, not to the negation site.
    match &operand.kind {
        Operation::Eof => true,
        Operation::Sequence(items) | Operation::Alternative(items) => {
            items.iter().any(negates_authored_eof)
        }
        Operation::Negated { operand, .. } | Operation::UntilOperand { operand, .. } => {
            negates_authored_eof(operand)
        }
        _ => false,
    }
}

fn inline_negation_head(operand: &Expression) -> Option<(&Expression, usize)> {
    let mut group = operand;
    let mut sequence = false;
    let mut wrappers = 0usize;
    while group.cardinality == '1'
        && let Operation::Sequence(items) = &group.kind
        && let Some(first) = items.first()
    {
        sequence |= items.len() > 1;
        group = first;
        wrappers += 1;
    }
    sequence.then_some((group, wrappers))
}

fn projected_negation_operand(
    operand: &Expression,
    budget: &mut usize,
    terminals: &BTreeMap<String, Terminal>,
    calls: NegationCalls<'_>,
) -> Result<NegationProjection, String> {
    if !matches!(calls, NegationCalls::Legacy)
        && let Some((head, wrappers)) = inline_negation_head(operand)
    {
        if negates_authored_eof(operand) {
            return Err("Terminal negation cannot contain EOF".into());
        }
        // The generated lexer retains the first set element of an inline
        // sequence after its end-of-alternative error.
        *budget = budget
            .checked_sub(wrappers)
            .ok_or("Grammar prediction budget exceeded")?;
        let mut projected = projected_negation_domain(head, budget, terminals, calls)?;
        projected.literal_chain = false;
        return Ok(projected);
    }
    projected_negation_domain(operand, budget, terminals, calls)
}

fn projected_negation_domain(
    expr: &Expression,
    budget: &mut usize,
    terminals: &BTreeMap<String, Terminal>,
    calls: NegationCalls<'_>,
) -> Result<NegationProjection, String> {
    if *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    if expr.cardinality != '1' {
        return Err("Terminal negation set projection requires cardinality one".into());
    }
    match &expr.kind {
        Operation::Literal(units) if !units.is_empty() => Ok(NegationProjection {
            excluded: if units.len() == 1 {
                vec![(units[0], units[0])]
            } else {
                Vec::new()
            },
            multi_keyword: units.len() > 1,
            literal_chain: true,
        }),
        Operation::Range(low, high) => Ok(NegationProjection::unit(range_domain(*low, *high))),
        Operation::Wildcard | Operation::CommittedWildcard => {
            Ok(NegationProjection::unit(vec![(0, u16::MAX)]))
        }
        Operation::NotCharacters(excluded) => {
            Ok(NegationProjection::unit(complement(excluded)))
        }
        Operation::Negated { operand, .. } => {
            let inner = projected_negation_domain(operand, budget, terminals, calls)?;
            Ok(NegationProjection {
                excluded: complement(&inner.excluded),
                multi_keyword: inner.multi_keyword,
                literal_chain: false,
            })
        }
        Operation::Sequence(items) if items.len() == 1 => {
            let mut result = projected_negation_domain(&items[0], budget, terminals, calls)?;
            // Operand grouping is transparent. New grouped callee bodies need
            // their own clean full-source proof before becoming call chains.
            result.literal_chain = false;
            Ok(result)
        }
        Operation::Alternative(items) if !items.is_empty() => {
            let mut result = NegationProjection::unit(Vec::new());
            for item in items {
                let child = projected_negation_domain(item, budget, terminals, calls)?;
                result.excluded.extend(child.excluded);
                result.multi_keyword |= child.multi_keyword;
            }
            result.excluded = merged(result.excluded);
            Ok(result)
        }
        Operation::Call { name, body } => {
            let body = body.as_ref().ok_or_else(|| format!("Unresolved terminal call {name}"))?;
            let result = projected_negation_domain(body, budget, terminals, calls)?;
            if result.multi_keyword {
                let target = terminals.get(name).ok_or_else(|| format!("Unknown terminal call {name}"))?;
                // A lexer-only call contributes the one-unit exclusions of
                // its resolved body. Independently visible grouped terminals
                // still need a matching recognition rule.
                let supported = match calls {
                    NegationCalls::Legacy => target.fragment && result.literal_chain,
                    NegationCalls::Inspect => true,
                    NegationCalls::Scoped(helpers) => {
                        target.fragment || result.literal_chain || helpers.contains(name)
                    }
                };
                if !supported {
                    return Err("Multi-unit terminal negation calls require literal-only fragment chains; mixed and grouped callee bodies remain unsupported".into());
                }
            }
            // Resolution already selected the actual effective or explicit-
            // parent declaration. Keep its Call/body and Terminal identity;
            // owner-name equality is not a source-scoping proof.
            Ok(result)
        }
        Operation::Eof => Err("Terminal negation cannot contain EOF".into()),
        Operation::Sequence(items) if items.is_empty() => {
            Err("Terminal negation operand is empty after range recovery".into())
        }
        Operation::Sequence(_) => Err("General multi-element terminal negation sequences remain unsupported; pinned ANTLR recovery is not a lexer-set proof".into()),
        Operation::RecursiveCall(_) | Operation::NullableRecursiveCall { .. } | Operation::RecursiveRoot { .. } | Operation::Literal(_) | Operation::Alternative(_) | Operation::Until(_) | Operation::UntilOperand { .. } => Err("Terminal negation operand is not an eligible nonempty lexer-set program".into()),
    }
}
fn overlap(left: &[(u16, u16)], right: &[(u16, u16)]) -> bool {
    left.iter()
        .any(|(a, b)| right.iter().any(|(c, d)| a <= d && c <= b))
}

// Parentheses around a single operand compose its quantifiers. Keep the
// group nodes and stop at sequences, alternatives, and rule boundaries.
fn compose_group_cardinalities(expr: &mut Expression) {
    let mut cardinality = expr.cardinality;
    let mut group = &mut expr.kind;
    while let Operation::Sequence(items) = group {
        let [item] = items.as_mut_slice() else {
            break;
        };
        cardinality = super::compose_cardinalities(
            cardinality,
            std::mem::replace(&mut item.cardinality, '1'),
        );
        group = &mut item.kind;
    }
    expr.cardinality = cardinality;
}
fn analyze(
    expr: &mut Expression,
    budget: &mut usize,
    profile: super::Profile,
    terminals: &BTreeMap<String, Terminal>,
    negation_calls: NegationCalls<'_>,
) -> Result<(), String> {
    if *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    if profile == super::Profile::NativeV82 && expr.cardinality != '1' {
        compose_group_cardinalities(expr);
        if omitted_range(expr) {
            return Err("Quantified terminal operand is empty after range recovery".into());
        }
    }
    let (first, nullable) = match &mut expr.kind {
        Operation::Literal(text) if text.is_empty() && profile == super::Profile::NativeV82 => {
            return Err("Empty terminal literals are unsupported".into());
        }
        Operation::Literal(text) => (
            text.first().map(|c| vec![(*c, *c)]).unwrap_or_default(),
            text.is_empty(),
        ),
        Operation::Range(low, high) => (range_domain(*low, *high), false),
        Operation::Wildcard | Operation::Eof if !profile.has_terminal_decisions() => {
            return Err("Terminal wildcard and EOF require NativeV13".into());
        }
        Operation::Wildcard | Operation::CommittedWildcard => (vec![(0, u16::MAX)], false),
        Operation::Eof => (Vec::new(), true),
        Operation::NotCharacters(excluded) => {
            let mut first = Vec::new();
            let mut cursor = 0u32;
            for &(low, high) in excluded.iter() {
                if cursor < u32::from(low) {
                    first.push((cursor as u16, low - 1));
                }
                cursor = u32::from(high) + 1;
            }
            if cursor <= u32::from(u16::MAX) {
                first.push((cursor as u16, u16::MAX));
            }
            (first, false)
        }
        Operation::Negated { operand, excluded } => {
            if !profile.has_terminal_operand_negation() {
                return Err("Resolved terminal-negation operands require NativeV58".into());
            }
            // For recovered inline sequences the set projector validates the
            // active element. Calls in the full operand are already resolved,
            // but the discarded suffix has no committed matcher.
            if profile != super::Profile::NativeV82 || inline_negation_head(operand).is_none() {
                analyze(operand, budget, profile, terminals, negation_calls)?;
            }
            // Pinned full generated Xtext languages lower a direct multi-unit
            // keyword under negation to an empty exclusion set. This is not
            // the one-unit operand proof. Preserve that path independently;
            // V62's explicitly eligible groups/calls use a separate projector.
            *excluded = if profile.has_multi_unit_literal_negation()
                && operand.cardinality == '1'
                && matches!(&operand.kind, Operation::Literal(units) if units.len() > 1)
            {
                // Preserve the previously supported direct-literal path.
                Vec::new()
            } else if profile.has_projected_terminal_negation() {
                let projected =
                    projected_negation_operand(operand, budget, terminals, negation_calls)?;
                if profile == super::Profile::NativeV82
                    && projected.excluded.is_empty()
                    && !projected.multi_keyword
                {
                    return Err("Terminal negation has an empty character range".into());
                }
                projected.excluded
            } else {
                unit_domain(operand, budget)?
            };
            let first = complement(excluded);
            if first.is_empty() {
                return Err("Terminal negation excludes every UTF-16 unit".into());
            }
            (first, false)
        }
        Operation::Until(_) => (vec![(0, u16::MAX)], false),
        Operation::UntilOperand { operand, .. } => {
            if !profile.has_until_operands() {
                return Err("Terminal Until operands require NativeV60".into());
            }
            analyze(operand, budget, profile, terminals, negation_calls)?;
            let regular = profile == super::Profile::NativeV82;
            let omitted = regular && operand.nullable && has_inline_range_omission(operand);
            let scans_units = regular && !omitted && !contains_eof(operand);
            let nullable_inline = scans_units && operand.nullable;
            if scans_units {
                // Inline empty alternatives can use the caller suffix. A
                // nullable fragment has its own end-of-token decision.
                if nullable_inline && nullable_delimiter_call(operand) {
                    return Err("Terminal Until requires a nonnullable operand".into());
                }
                if !operand.nullable && operand.first.is_empty() {
                    return Err("Terminal Until delimiter cannot match a character".into());
                }
            }
            check_until_operand(operand, budget, regular)?;
            (vec![(0, u16::MAX)], omitted || nullable_inline)
        }
        Operation::Call { name, body } => {
            let body = body
                .as_mut()
                .ok_or_else(|| format!("Unresolved terminal call {name}"))?;
            analyze(body, budget, profile, terminals, negation_calls)?;
            (body.first.clone(), body.nullable)
        }
        Operation::RecursiveCall(_) => (expr.first.clone(), false),
        Operation::NullableRecursiveCall { .. } => (expr.first.clone(), true),
        Operation::RecursiveRoot { .. } => return Err("Unexpected prepared recursive rule".into()),
        Operation::Alternative(items) => {
            let mut first = Vec::new();
            let mut nullable = false;
            let mut needs_decision = false;
            for item in items.iter_mut() {
                analyze(item, budget, profile, terminals, negation_calls)?;
                needs_decision |= item.nullable || overlap(&first, &item.first);
                nullable |= item.nullable;
                if !profile.has_terminal_decisions()
                    && (item.nullable || overlap(&first, &item.first))
                {
                    return Err("Overlapping or nullable terminal alternatives require unsupported prediction".into());
                }
                first.extend_from_slice(&item.first);
            }
            if needs_decision {
                expr.decision = Some(super::LexerPrediction::terminal_choices(items)?);
            }
            (merged(first), nullable)
        }
        Operation::Sequence(items) => {
            for item in items.iter_mut() {
                analyze(item, budget, profile, terminals, negation_calls)?;
            }
            for (index, item) in items.iter().enumerate() {
                if !profile.has_terminal_cardinality_decisions()
                    && (item.nullable || matches!(item.cardinality, '*' | '+'))
                {
                    for following in &items[index + 1..] {
                        if overlap(&item.first, &following.first) {
                            return Err("Terminal repetition/optional follow conflict requires unsupported prediction".into());
                        }
                        if !following.nullable {
                            break;
                        }
                    }
                }
            }
            let mut first = Vec::new();
            let mut nullable = true;
            for item in items {
                first.extend_from_slice(&item.first);
                if !item.nullable {
                    nullable = false;
                    break;
                }
            }
            (merged(first), nullable)
        }
    };
    if profile.has_until_operands()
        && !profile.has_terminal_cardinality_decisions()
        && expr.cardinality != '1'
        && contains_until(expr)
    {
        return Err(
            "Terminal Until execution repetitions and optionals are unsupported in NativeV60"
                .into(),
        );
    }
    if nullable && matches!(expr.cardinality, '*' | '+') {
        return Err("Nullable terminal repetitions are unsupported".into());
    }
    if profile == super::Profile::NativeV82
        && expr.cardinality == '?'
        && nullable
        && has_zero_width_eof(&expr.kind)
    {
        return Err("Optional terminal EOF path shadows the skip alternative".into());
    }
    if profile == super::Profile::NativeV82
        && expr.cardinality != '1'
        && first.is_empty()
        && !nullable
    {
        return Err("Quantified terminal expression cannot match a character".into());
    }
    expr.first = first;
    expr.nullable = nullable || matches!(expr.cardinality, '?' | '*');
    Ok(())
}
/// The resolved tree already has shared expansion and depth ceilings. Inspect
/// the whole wrapper, not just an Until node: cardinality may belong to a group
/// or a fragment call whose subtree contains the loop.
fn contains_until(expr: &Expression) -> bool {
    match &expr.kind {
        Operation::UntilOperand { .. } => true,
        Operation::Sequence(items) | Operation::Alternative(items) => {
            items.iter().any(contains_until)
        }
        Operation::Call {
            body: Some(body), ..
        }
        | Operation::Negated { operand: body, .. } => contains_until(body),
        _ => false,
    }
}
// Older profiles qualify finite literal delimiters. NativeV82 also uses
// prepared regular expressions whose outer operand consumes source units.
fn check_until_operand(expr: &Expression, budget: &mut usize, regular: bool) -> Result<(), String> {
    if *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    if !regular && (expr.cardinality != '1' || expr.nullable) {
        return Err(
            "Terminal Until operand requires a proved nonempty finite literal program".into(),
        );
    }
    match &expr.kind {
        Operation::Literal(units) if !units.is_empty() => Ok(()),
        Operation::Eof if regular => Ok(()),
        Operation::Sequence(items) if regular && items.is_empty() => Ok(()),
        Operation::Sequence(items) | Operation::Alternative(items) if !items.is_empty() => {
            for item in items {
                check_until_operand(item, budget, regular)?;
            }
            Ok(())
        }
        Operation::Call {
            body: Some(body), ..
        } => {
            if regular && body.nullable && contains_eof(body) {
                return Err("Terminal Until requires a nonnullable operand".into());
            }
            check_until_operand(body, budget, regular)
        }
        Operation::Range(..)
        | Operation::NotCharacters(_)
        | Operation::Negated { .. }
        | Operation::Wildcard
        | Operation::CommittedWildcard
        | Operation::UntilOperand { .. }
            if regular =>
        {
            Ok(())
        }
        _ if regular => Err("Unsupported Terminal Until delimiter expression".into()),
        _ => Err("Terminal Until operand requires a proved nonempty finite literal program".into()),
    }
}
fn contains_eof(expr: &Expression) -> bool {
    // A nested scan prepares its own prediction.
    match &expr.kind {
        Operation::Eof => true,
        Operation::Sequence(items) | Operation::Alternative(items) => {
            items.iter().any(contains_eof)
        }
        Operation::Call {
            body: Some(body), ..
        } => contains_eof(body),
        _ => false,
    }
}

fn has_zero_width_eof(kind: &Operation) -> bool {
    match kind {
        Operation::Eof => true,
        Operation::Sequence(items) => {
            items.iter().all(|item| item.nullable)
                && items.iter().any(|item| has_zero_width_eof(&item.kind))
        }
        Operation::Alternative(items) => items
            .iter()
            .any(|item| item.nullable && has_zero_width_eof(&item.kind)),
        Operation::Call {
            body: Some(body), ..
        } => has_zero_width_eof(&body.kind),
        _ => false,
    }
}
fn nullable_delimiter_call(expr: &Expression) -> bool {
    match &expr.kind {
        Operation::Call {
            body: Some(body), ..
        } => body.nullable,
        Operation::Sequence(items) | Operation::Alternative(items) => {
            items.iter().any(nullable_delimiter_call)
        }
        _ => false,
    }
}

fn unwrap_required_fragment_aliases(mut body: &Expression) -> &Expression {
    while body.cardinality == '1'
        && let Operation::Call {
            body: Some(target), ..
        } = &body.kind
    {
        body = target;
    }
    body
}

fn fragment_scan_exits<'a>(
    expr: &'a Expression,
    has_required_continuation: bool,
    exits: &mut Vec<&'a Expression>,
) {
    match &expr.kind {
        Operation::Call {
            body: Some(body), ..
        } if contains_eof(body) => {
            // A called delimiter commits on the fragment's own lookahead.
            // The caller suffix stays outside that decision.
            exits.push(body);
            exits.extend(nullable_eof_prefix(body));
        }
        Operation::Call {
            body: Some(body), ..
        } if !body.nullable => {
            let body = unwrap_required_fragment_aliases(body);
            // The call can commit the scan at its own rule boundary.
            // Its leading choice or quantifier can also make that decision
            // before the rest of the fragment has matched.
            if has_required_continuation {
                exits.push(body);
            }
            if has_inline_range_omission(body) {
                recovered_range_scan_exits(body, exits);
            }
            if body.cardinality == '1' {
                quantified_scan_exits(body, exits);
                fragment_scan_exits(body, has_required_continuation, exits);
            }
        }
        Operation::Sequence(items) => {
            let last_required = items.iter().rposition(|part| !part.nullable);
            for (index, item) in items.iter().enumerate() {
                let has_required_continuation =
                    has_required_continuation || last_required.is_some_and(|last| index < last);
                fragment_scan_exits(item, has_required_continuation, exits);
                if !item.nullable {
                    break;
                }
            }
        }
        Operation::Alternative(items) if !items.iter().all(diagnostic_character_set_member) => {
            for item in items {
                fragment_scan_exits(item, has_required_continuation, exits);
            }
        }
        _ => {}
    }
}

fn regular_scan_prefix(part: &Expression, through_calls: bool) -> bool {
    match &part.kind {
        Operation::Literal(_)
        | Operation::Range(..)
        | Operation::Wildcard
        | Operation::CommittedWildcard
        | Operation::Eof
        | Operation::NotCharacters(_)
        | Operation::Negated { .. }
        | Operation::Until(_) => true,
        Operation::UntilOperand { operand, .. } => regular_scan_prefix(operand, through_calls),
        Operation::Sequence(items) | Operation::Alternative(items) => items
            .iter()
            .all(|item| regular_scan_prefix(item, through_calls)),
        Operation::Call {
            body: Some(body), ..
        } if through_calls => regular_scan_prefix(body, true),
        _ => false,
    }
}

fn scan_prefix_can_bypass_fragment(part: &Expression) -> bool {
    part.nullable
        || match &part.kind {
            Operation::Sequence(items) => items.iter().all(scan_prefix_can_bypass_fragment),
            Operation::Alternative(items) => {
                items.iter().all(diagnostic_character_set_member)
                    || items.iter().any(scan_prefix_can_bypass_fragment)
            }
            Operation::UntilOperand { operand, .. } => scan_prefix_can_bypass_fragment(operand),
            _ => regular_scan_prefix(part, false),
        }
}

fn scan_suffix_fragment(
    suffix: &[Expression],
    required_tail: bool,
    follow_delimiter_calls: bool,
    budget: &mut usize,
) -> Result<Vec<Vec<Expression>>, String> {
    let last_required = suffix.iter().rposition(|part| !part.nullable);
    let mut paths = Vec::new();
    for (index, part) in suffix.iter().enumerate() {
        if regular_scan_prefix(part, false) {
            continue;
        }
        let has_required_continuation =
            required_tail || last_required.is_some_and(|last| index < last);
        let fragment_prefixes = match &part.kind {
            Operation::Call {
                body: Some(body), ..
            } if part.cardinality == '1' || regular_scan_prefix(body, true) => {
                let mut paths = Vec::new();
                if has_required_continuation {
                    // An entered call supplies a boundary after its first return.
                    let mut entered = part.clone();
                    entered.cardinality = '1';
                    entered.nullable = body.nullable;
                    entered.cardinality_decision = None;
                    paths.push(vec![entered]);
                }
                if follow_delimiter_calls {
                    let body = singleton_body(unwrap_required_fragment_aliases(body));
                    if matches!(
                        &body.kind,
                        Operation::Sequence(_) | Operation::Alternative(_)
                    ) {
                        paths.extend(scan_suffix_fragment(
                            std::slice::from_ref(body),
                            has_required_continuation,
                            true,
                            budget,
                        )?);
                    }
                }
                paths
            }
            Operation::UntilOperand { operand, decision } if regular_scan_prefix(operand, true) => {
                // Carry each delimiter return through the nested scan's wildcard
                // prefix. Its complete operand still governs recognition.
                scan_suffix_fragment(
                    std::slice::from_ref(operand),
                    has_required_continuation,
                    true,
                    budget,
                )?
                .into_iter()
                .map(|prefix| {
                    vec![expression(Operation::UntilOperand {
                        operand: Box::new(expression(Operation::Sequence(prefix))),
                        decision: decision.clone(),
                    })]
                })
                .collect()
            }
            Operation::Sequence(items) => scan_suffix_fragment(
                items,
                has_required_continuation,
                follow_delimiter_calls,
                budget,
            )?,
            Operation::Alternative(items) if !items.iter().all(diagnostic_character_set_member) => {
                let mut arms = Vec::new();
                for arm in items {
                    arms.extend(scan_suffix_fragment(
                        std::slice::from_ref(arm),
                        has_required_continuation,
                        follow_delimiter_calls,
                        budget,
                    )?);
                }
                arms
            }
            _ => Vec::new(),
        };
        for fragment_prefix in fragment_prefixes {
            *budget = budget
                .checked_sub(index + 1)
                .ok_or("Grammar prediction budget exceeded")?;
            let mut path = suffix[..index].to_vec();
            if matches!(part.cardinality, '*' | '+')
                && matches!(
                    &part.kind,
                    Operation::Sequence(_) | Operation::Alternative(_)
                )
                && regular_scan_prefix(part, true)
            {
                // A complete earlier iteration can reach a fragment in the
                // next iteration. The final path represents that entered iteration.
                let mut earlier_iterations = part.clone();
                earlier_iterations.cardinality = '*';
                earlier_iterations.nullable = true;
                earlier_iterations.cardinality_decision = None;
                path.push(earlier_iterations);
            }
            path.extend(fragment_prefix);
            paths.push(path);
        }
        // A branch without a fragment boundary can reach the next fragment.
        // Keep the full prefix for lookahead through its consuming branches.
        if !scan_prefix_can_bypass_fragment(part) || !regular_scan_prefix(part, true) {
            break;
        }
    }
    Ok(paths)
}

fn recovered_range_scan_exits<'a>(expr: &'a Expression, exits: &mut Vec<&'a Expression>) {
    match &expr.kind {
        Operation::Sequence(items) => {
            for item in items {
                recovered_range_scan_exits(item, exits);
                if !item.nullable {
                    break;
                }
            }
        }
        Operation::Alternative(items) if expr.nullable && has_inline_range_omission(expr) => {
            // A consuming alternative can stop the scan on its own.
            // The empty path still uses the following expression.
            for item in items {
                if item.nullable {
                    recovered_range_scan_exits(item, exits);
                } else {
                    exits.push(item);
                }
            }
        }
        _ => {}
    }
}

fn quantified_scan_exits<'a>(expr: &'a Expression, exits: &mut Vec<&'a Expression>) {
    if expr.cardinality != '1' {
        exits.push(expr);
    } else if let Operation::Sequence(items) = &expr.kind {
        for item in items {
            quantified_scan_exits(item, exits);
            if !item.nullable {
                break;
            }
        }
    } else if let Operation::Alternative(items) = &expr.kind {
        for item in items {
            quantified_scan_exits(item, exits);
        }
    }
}

fn repeat_iteration_prefix(repeated: &Expression) -> Option<&Expression> {
    let mut body = &repeated.kind;
    while let Operation::Sequence(items) = body {
        let first = items.first()?;
        if first.cardinality != '1' {
            return None;
        }
        if matches!(
            first.kind,
            Operation::Literal(_) | Operation::Negated { .. } | Operation::NotCharacters(_)
        ) || character_set_member(first)
        {
            return Some(first);
        }
        body = &first.kind;
    }
    None
}

fn repeat_exit_prefix(
    tail: &[Expression],
    boundary: usize,
    delimiter: Option<&Expression>,
) -> Option<Expression> {
    let start = repeat_iteration_prefix(tail.get(boundary)?)?;
    let parts = delimiter
        .into_iter()
        .chain(&tail[..boundary])
        .chain([start])
        .cloned()
        .collect();
    Some(expression(Operation::Sequence(parts)))
}

fn nullable_eof_prefix(expr: &Expression) -> Option<&Expression> {
    if expr.nullable && contains_eof(expr) {
        return Some(expr);
    }
    match &expr.kind {
        Operation::Sequence(items) => items.first().and_then(nullable_eof_prefix),
        Operation::Call {
            body: Some(body), ..
        } => nullable_eof_prefix(body),
        _ => None,
    }
}
fn has_decisions(expr: &Expression, profile: super::Profile) -> bool {
    (profile.has_terminal_cardinality_decisions() && expr.cardinality != '1')
        || expr.decision.is_some()
        || match &expr.kind {
            Operation::UntilOperand { .. } => true,
            Operation::Sequence(items) | Operation::Alternative(items) => {
                items.iter().any(|item| has_decisions(item, profile))
            }
            Operation::Call {
                body: Some(body), ..
            } => has_decisions(body, profile),
            _ => false,
        }
}
fn contextual_decisions(
    expr: &mut Expression,
    mut tail: Vec<Expression>,
    mut repeat_boundary: Option<usize>,
    budget: &mut usize,
    profile: super::Profile,
    recursive_targets: Option<&BTreeMap<String, Terminal>>,
) -> Result<(), String> {
    let project_eof = profile == super::Profile::NativeV82;
    let projects_eof = project_eof && contains_eof(expr);
    if !has_decisions(expr, profile) && !projects_eof {
        return Ok(());
    }
    if *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    let projects_eof_in_choice = projects_eof || project_eof && tail.iter().any(contains_eof);
    // Keep the original body and containing-rule tail. The recognizer commits
    // after this greedy enter/exit prediction; it never retries a shorter body.
    let mut once = expr.clone();
    once.cardinality = '1';
    once.cardinality_decision = None;
    let repeated = if matches!(expr.cardinality, '*' | '+') {
        let mut repeated = once.clone();
        repeated.cardinality = '*';
        Some(repeated)
    } else {
        None
    };
    if profile.has_terminal_cardinality_decisions() && expr.cardinality != '1' {
        let nongreedy = profile == super::Profile::NativeV82
            && matches!(
                singleton_body(expr).kind,
                Operation::Wildcard | Operation::CommittedWildcard
            )
            && matches!(expr.cardinality, '*' | '+');
        if nongreedy && tail.iter().all(|part| part.nullable) {
            return Err("Wildcard repetition is shadowed by a nullable continuation".into());
        }
        let repeat_exit = if nongreedy {
            repeat_boundary.and_then(|boundary| repeat_exit_prefix(&tail, boundary, None))
        } else {
            None
        };
        let mut continuation = Vec::new();
        if let Some(repeated) = &repeated {
            continuation.push(repeated.clone());
        }
        continuation.extend(tail.iter().cloned());
        let exit = expression(Operation::Sequence(tail.clone()));
        let mut decision = if profile == super::Profile::NativeV82
            && let Some(branches) = choice_branches(expr)
            && !branches.iter().all(character_set_member)
        {
            super::LexerPrediction::contextual_alternatives(
                branches,
                expression(Operation::Sequence(continuation)),
                Some((exit, expr.cardinality == '?')),
                recursive_targets,
                projects_eof_in_choice,
            )?
        } else {
            continuation.insert(0, once);
            super::LexerPrediction::contextual_terminal_choices(
                &[expression(Operation::Sequence(continuation)), exit],
                recursive_targets,
                projects_eof_in_choice,
                repeat_exit.as_ref().as_slice(),
            )?
        };
        if profile == super::Profile::NativeV82 {
            decision.configure_cardinality_recovery(nongreedy)?;
        }
        expr.cardinality_decision = Some(decision);
    }
    if let Some(repeated) = repeated {
        tail.insert(0, repeated);
        repeat_boundary = Some(0);
    }
    match &mut expr.kind {
        Operation::Alternative(items) => {
            if expr.decision.is_some() || projects_eof {
                let mut decision = if profile == super::Profile::NativeV82 {
                    super::LexerPrediction::contextual_alternatives(
                        items,
                        expression(Operation::Sequence(tail.clone())),
                        None,
                        recursive_targets,
                        projects_eof_in_choice,
                    )?
                } else {
                    let choices: Vec<_> = items
                        .iter()
                        .map(|item| {
                            let mut sequence = vec![item.clone()];
                            sequence.extend(tail.iter().cloned());
                            expression(Operation::Sequence(sequence))
                        })
                        .collect();
                    super::LexerPrediction::contextual_terminal_choices(
                        &choices,
                        recursive_targets,
                        projects_eof_in_choice,
                        &[],
                    )?
                };
                if profile == super::Profile::NativeV82 {
                    decision.configure_lookahead_recovery(false)?;
                }
                expr.decision = Some(decision);
            }
            for item in items {
                contextual_decisions(
                    item,
                    tail.clone(),
                    repeat_boundary,
                    budget,
                    profile,
                    recursive_targets,
                )?;
            }
        }
        Operation::Sequence(items) => {
            // Traverse left to right so the suffix copies have no contextual
            // decisions yet. The prediction compiler consumes only their IR.
            for index in 0..items.len() {
                if !(has_decisions(&items[index], profile)
                    || project_eof && contains_eof(&items[index]))
                {
                    continue;
                }
                let mut following = items[index + 1..].to_vec();
                let boundary = repeat_boundary.map(|offset| offset + following.len());
                following.extend(tail.iter().cloned());
                contextual_decisions(
                    &mut items[index],
                    following,
                    boundary,
                    budget,
                    profile,
                    recursive_targets,
                )?;
            }
        }
        Operation::Call {
            body: Some(body), ..
        } => {
            // A terminal fragment's own decisions end at that rule's EOT.
            // Token arbitration still expands calls in its independent NFA.
            let following = if profile.has_until_operands() {
                Vec::new()
            } else {
                tail
            };
            contextual_decisions(body, following, None, budget, profile, recursive_targets)?;
        }
        Operation::UntilOperand { operand, decision } => {
            let operand_contains_eof =
                profile == super::Profile::NativeV82 && contains_eof(operand);
            let range_omission = has_inline_range_omission(operand);
            let regular_scan = profile == super::Profile::NativeV82 && !operand_contains_eof;
            // An iteration with a required local suffix and an unrestricted
            // start can complete the scan there. An iteration with a
            // restricted start still needs the enclosing continuation.
            let local_tail = repeat_boundary.filter(|&boundary| {
                regular_scan && tail[..boundary].iter().any(|part| !part.nullable)
            });
            let scan_tail = match local_tail {
                Some(boundary) if tail[boundary].first == [(0, u16::MAX)] => &tail[..boundary],
                _ => tail.as_slice(),
            };
            // Prediction may look through EOF in either the delimiter or
            // its continuation. Committed recognition still checks EOF.
            let project_eof = operand_contains_eof
                || profile == super::Profile::NativeV82 && scan_tail.iter().any(contains_eof);
            let nullable_suffix = scan_tail.iter().all(|part| part.nullable);
            if operand.nullable && nullable_suffix && (project_eof || range_omission) {
                return Err("Terminal Until delimiter makes the scan loop unreachable".into());
            }
            if profile == super::Profile::NativeV82 && operand.nullable && nullable_suffix {
                return Err("Terminal Until requires a nonnullable operand".into());
            }
            if profile == super::Profile::NativeV82
                && operand.first == [(0, u16::MAX)]
                && nullable_suffix
            {
                // With no required suffix, a delimiter matching every source
                // unit prevents the wildcard loop from ever continuing.
                match unit_domain(operand, budget) {
                    Ok(domain) if domain == [(0, u16::MAX)] => {
                        return Err(
                            "Terminal Until delimiter makes the scan loop unreachable".into()
                        );
                    }
                    Err(error) if *budget == 0 => return Err(error),
                    _ => {}
                }
            }
            let mut repeated = expression(Operation::Wildcard);
            repeated.cardinality = '*';
            let mut continuing = vec![
                expression(Operation::Wildcard),
                repeated,
                (**operand).clone(),
            ];
            let mut exiting = vec![(**operand).clone()];
            // A completed local suffix followed by a new iteration's
            // prefix also exits the scan. The repetition then
            // owns recognition of that next iteration.
            let repeat_exit =
                local_tail.and_then(|boundary| repeat_exit_prefix(&tail, boundary, Some(operand)));
            let fragment_exits = if regular_scan && !operand.nullable {
                scan_suffix_fragment(scan_tail, false, false, budget)?
                    .into_iter()
                    .map(|prefix| {
                        // Each fragment return ends its own scan path.
                        let mut through_fragment = vec![(**operand).clone()];
                        through_fragment.extend(prefix);
                        expression(Operation::Sequence(through_fragment))
                    })
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            let delimiter_exits = if regular_scan
                && !operand.nullable
                && matches!(
                    &operand.kind,
                    Operation::Sequence(_) | Operation::Alternative(_)
                ) {
                scan_suffix_fragment(
                    std::slice::from_ref(operand),
                    !nullable_suffix,
                    true,
                    budget,
                )?
                .into_iter()
                // Leading calls are handled by fragment_scan_exits.
                .filter(|prefix| prefix.len() > 1)
                .map(|prefix| expression(Operation::Sequence(prefix)))
                .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            let mut consuming_exits = Vec::new();
            consuming_exits.extend(repeat_exit.as_ref());
            consuming_exits.extend(&fragment_exits);
            consuming_exits.extend(&delimiter_exits);
            if range_omission {
                recovered_range_scan_exits(operand, &mut consuming_exits);
            }
            if operand.nullable && (operand_contains_eof || !range_omission) {
                // A consuming delimiter commits the scan to exit. Only the
                // empty path needs lookahead through the required suffix.
                consuming_exits.push(operand.as_ref());
            }
            if regular_scan && !operand.nullable {
                // An entered quantifier can commit the scan before the
                // remainder of a required delimiter is examined.
                quantified_scan_exits(operand, &mut consuming_exits);
            }
            if profile == super::Profile::NativeV82 {
                fragment_scan_exits(operand, !nullable_suffix, &mut consuming_exits);
            }
            let mut scan = if profile == super::Profile::NativeV82 && !scan_tail.is_empty() {
                super::LexerPrediction::contextual_scan_choices(
                    &[
                        expression(Operation::Sequence(continuing)),
                        expression(Operation::Sequence(exiting)),
                    ],
                    expression(Operation::Sequence(scan_tail.to_vec())),
                    recursive_targets,
                    project_eof,
                    operand_contains_eof,
                    &consuming_exits,
                )?
            } else {
                continuing.extend(scan_tail.iter().cloned());
                exiting.extend(scan_tail.iter().cloned());
                super::LexerPrediction::contextual_terminal_choices(
                    &[
                        expression(Operation::Sequence(continuing)),
                        expression(Operation::Sequence(exiting)),
                    ],
                    recursive_targets,
                    project_eof,
                    &consuming_exits,
                )?
            };
            if profile == super::Profile::NativeV82
                && (repeat_boundary.is_none() || local_tail.is_some())
            {
                scan.configure_lookahead_recovery(true)?;
            }
            *decision = Some(scan);
            contextual_decisions(
                operand,
                tail,
                repeat_boundary,
                budget,
                profile,
                recursive_targets,
            )?;
        }
        _ => {}
    }
    Ok(())
}

fn singleton_body(mut expr: &Expression) -> &Expression {
    while let Operation::Sequence(items) = &expr.kind
        && let [item] = items.as_slice()
        && item.cardinality == '1'
    {
        expr = item;
    }
    expr
}

fn choice_branches(expr: &Expression) -> Option<&[Expression]> {
    match &singleton_body(expr).kind {
        Operation::Alternative(items) if items.len() > 1 => Some(items),
        _ => None,
    }
}
pub(super) fn parse(
    p: &mut Parser,
    identity: String,
    start: usize,
    fragment: bool,
    profile: super::Profile,
) -> Result<Terminal, String> {
    let body = parse_expression(p, profile)?;
    p.require(";")?;
    let end = p
        .tokens
        .get(p.pos.saturating_sub(1))
        .map_or(start, |token| token.end);
    Ok(Terminal {
        override_declared: false,
        fragment,
        datatype: super::Datatype::EString,
        nominal_return: None,
        enumeration: None,
        identity,
        start,
        end,
        body,
    })
}
/// Follow only zero-width prefixes. A cycle in this walk can reenter a rule
/// without consuming a source unit, even when the call is optional.
fn leading_call(
    name: &str,
    sources: &BTreeMap<String, Terminal>,
    stack: &mut Vec<String>,
    budget: &mut usize,
) -> Result<(Vec<(u16, u16)>, EmptyMatch), String> {
    if stack.iter().any(|entry| entry == name) {
        return Err(format!("Left-recursive terminal call {name}"));
    }
    if stack.len() >= 64 {
        return Err("Terminal call nesting budget exceeded".into());
    }
    let target = sources
        .get(name)
        .ok_or_else(|| format!("Unknown terminal call {name}"))?;
    stack.push(name.to_owned());
    let result = leading(&target.body, sources, stack, budget);
    stack.pop();
    result
}

fn leading(
    expr: &Expression,
    sources: &BTreeMap<String, Terminal>,
    stack: &mut Vec<String>,
    budget: &mut usize,
) -> Result<(Vec<(u16, u16)>, EmptyMatch), String> {
    if *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    let (first, empty) = match &expr.kind {
        Operation::Literal(units) => (
            units
                .first()
                .map_or_else(Vec::new, |&unit| vec![(unit, unit)]),
            if units.is_empty() {
                EmptyMatch::Always
            } else {
                EmptyMatch::Never
            },
        ),
        Operation::Range(low, high) => (range_domain(*low, *high), EmptyMatch::Never),
        Operation::Wildcard
        | Operation::CommittedWildcard
        | Operation::Until(_)
        | Operation::UntilOperand { .. } => (vec![(0, u16::MAX)], EmptyMatch::Never),
        Operation::Eof => (Vec::new(), EmptyMatch::AtEof),
        Operation::NotCharacters(excluded) => (complement(excluded), EmptyMatch::Never),
        Operation::Negated { operand, .. } => {
            let mut operand = (**operand).clone();
            // Negation needs the resolved set operand, independently of the
            // first-unit walk. A recursive call cannot describe that set.
            resolve_calls(&mut operand, sources, stack, budget, 0, None)?;
            let excluded =
                projected_negation_operand(&operand, budget, sources, NegationCalls::Inspect)?
                    .excluded;
            (complement(&excluded), EmptyMatch::Never)
        }
        Operation::Call { name, .. } => leading_call(name, sources, stack, budget)?,
        Operation::Sequence(items) => {
            let mut first = Vec::new();
            let mut empty = EmptyMatch::Always;
            for item in items {
                let (item_first, item_empty) = leading(item, sources, stack, budget)?;
                if empty == EmptyMatch::Always {
                    first.extend(item_first);
                }
                empty = empty.min(item_empty);
                if empty == EmptyMatch::Never {
                    break;
                }
            }
            (merged(first), empty)
        }
        Operation::Alternative(items) => {
            let mut first = Vec::new();
            let mut empty = EmptyMatch::Never;
            for item in items {
                let (item_first, item_empty) = leading(item, sources, stack, budget)?;
                first.extend(item_first);
                empty = empty.max(item_empty);
            }
            (merged(first), empty)
        }
        Operation::RecursiveCall(_)
        | Operation::NullableRecursiveCall { .. }
        | Operation::RecursiveRoot { .. } => {
            return Err("Unexpected prepared recursive rule".into());
        }
    };
    let empty = if matches!(expr.cardinality, '?' | '*') {
        EmptyMatch::Always
    } else {
        empty
    };
    Ok((first, empty))
}

fn resolve_calls(
    expr: &mut Expression,
    sources: &BTreeMap<String, Terminal>,
    stack: &mut Vec<String>,
    budget: &mut usize,
    depth: usize,
    mut recursive: Option<&mut bool>,
) -> Result<(), String> {
    if *budget == 0 {
        return Err("Grammar prediction budget exceeded".into());
    }
    *budget -= 1;
    if depth > 64 {
        return Err("Terminal call nesting budget exceeded".into());
    }
    match &mut expr.kind {
        Operation::Call { name, body } => {
            if stack.contains(name) {
                let Some(recursive) = recursive else {
                    return Err(format!("Cyclic terminal call {name}"));
                };
                let (first, empty) = leading_call(name, sources, &mut Vec::new(), budget)?;
                expr.first = first;
                expr.kind = match empty {
                    EmptyMatch::Never => Operation::RecursiveCall(name.clone()),
                    EmptyMatch::AtEof | EmptyMatch::Always => Operation::NullableRecursiveCall {
                        name: name.clone(),
                        eof_only: empty == EmptyMatch::AtEof,
                    },
                };
                *recursive = true;
                return Ok(());
            }
            let target = sources
                .get(name)
                .ok_or_else(|| format!("Unknown terminal call {name}"))?;
            let mut resolved = target.body.clone();
            stack.push(name.clone());
            resolve_calls(&mut resolved, sources, stack, budget, depth + 1, recursive)?;
            stack.pop();
            *body = Some(Box::new(resolved));
        }
        Operation::Sequence(items) | Operation::Alternative(items) => {
            for item in items {
                resolve_calls(
                    item,
                    sources,
                    stack,
                    budget,
                    depth + 1,
                    recursive.as_deref_mut(),
                )?;
            }
        }
        Operation::Negated { operand, .. } | Operation::UntilOperand { operand, .. } => {
            resolve_calls(operand, sources, stack, budget, depth + 1, recursive)?;
        }
        _ => {}
    }
    Ok(())
}
/// Resolve calls with a shared expansion ceiling. Retain each call name and each
/// declaration identity; never flatten source documents or introduce runtime I/O.
pub(super) fn prepare_for_grammar(
    grammar: &mut super::Grammar,
    lexical: &super::LexicalAdditions,
) -> Result<(), super::AnalysisError> {
    let profile = grammar.profile;
    let helpers: BTreeSet<String> = if profile == super::Profile::NativeV82 {
        super::lexer_prediction::terminal_helpers(grammar, &lexical.parser_terminals)
            .into_iter()
            .map(str::to_owned)
            .collect()
    } else {
        BTreeSet::new()
    };
    prepare_scoped(&mut grammar.terminals, profile, &helpers)?;
    if profile == super::Profile::NativeV82 {
        grammar.keyword_aliases = keyword_aliases(grammar, &lexical.keywords);
    }
    Ok(())
}

fn keyword_aliases(
    grammar: &Grammar,
    additional_keywords: &BTreeSet<String>,
) -> BTreeMap<String, String> {
    let keywords: BTreeSet<_> = grammar
        .declared_keywords()
        .into_iter()
        .chain(additional_keywords.iter().cloned())
        .collect();
    let mut aliases = BTreeMap::new();
    // The first literal declaration owns an equal keyword's token identity.
    // Lexer fragments participate in this binding even when they emit no token.
    for name in &grammar.terminal_order {
        let Some(terminal) = grammar.terminals.get(name) else {
            continue;
        };
        let mut body = &terminal.body;
        while body.cardinality == '1'
            && let Operation::Sequence(items) = &body.kind
            && let [only] = items.as_slice()
        {
            body = only;
        }
        if body.cardinality == '1'
            && let Operation::Literal(units) = &body.kind
            && let Ok(literal) = String::from_utf16(units)
            && keywords.contains(&literal)
        {
            aliases.entry(literal).or_insert_with(|| name.clone());
        }
    }
    aliases
}

#[cfg(test)]
pub(super) fn prepare(
    terminals: &mut BTreeMap<String, Terminal>,
    profile: super::Profile,
) -> Result<(), super::AnalysisError> {
    prepare_scoped(terminals, profile, &BTreeSet::new())
}

fn prepare_scoped(
    terminals: &mut BTreeMap<String, Terminal>,
    profile: super::Profile,
    helpers: &BTreeSet<String>,
) -> Result<(), super::AnalysisError> {
    let mut grouped_calls = helpers.clone();
    let recovery = if profile == super::Profile::NativeV82 {
        recovered_terminal_sets(terminals, &mut grouped_calls)
    } else {
        BTreeMap::new()
    };
    let negation_calls = if profile == super::Profile::NativeV82 {
        NegationCalls::Scoped(&grouped_calls)
    } else {
        NegationCalls::Legacy
    };
    let sources = terminals.clone();
    let mut budget = 10_000;
    for (name, terminal) in terminals.iter_mut() {
        let mut recursive = false;
        resolve_calls(
            &mut terminal.body,
            &sources,
            &mut vec![name.clone()],
            &mut budget,
            0,
            (profile == super::Profile::NativeV82).then_some(&mut recursive),
        )?;
        let terminal_error = |message: String| {
            if profile == super::Profile::NativeV82 {
                super::AnalysisError {
                    related: None,
                    declaration: Some(name.clone()),
                    producer_declaration: Some(name.clone()),
                    range: None,
                    message,
                }
            } else {
                message.into()
            }
        };
        analyze(
            &mut terminal.body,
            &mut 10_000,
            profile,
            &sources,
            negation_calls,
        )
        .map_err(terminal_error)?;
        if profile != super::Profile::NativeV82
            && terminal.body.nullable
            && !(profile.has_terminal_cardinality_decisions() && terminal.fragment)
        {
            return Err(super::AnalysisError {
                related: None,
                declaration: None,
                producer_declaration: Some(name.clone()),
                range: None,
                message: "Nullable terminals are unsupported".into(),
            });
        }
        if recursive {
            let body = std::mem::replace(&mut terminal.body, expression(Operation::Eof));
            terminal.body.first = body.first.clone();
            terminal.body.nullable = body.nullable;
            terminal.body.kind = Operation::RecursiveRoot {
                name: name.clone(),
                body: Box::new(body),
            };
        } else if profile.has_terminal_decisions() {
            contextual_decisions(
                &mut terminal.body,
                Vec::new(),
                None,
                &mut 10_000,
                profile,
                None,
            )
            .map_err(terminal_error)?;
        }
    }
    // A cyclic target can refer to an effective declaration later in map
    // order. Snapshot the resolved expressions before installing their local
    // decisions so finite lookahead sees the same targets for every root.
    let recursive_targets: BTreeMap<_, _> = terminals
        .iter()
        .filter(|(_, terminal)| matches!(terminal.body.kind, Operation::RecursiveRoot { .. }))
        .map(|(name, terminal)| (name.clone(), terminal.clone()))
        .collect();
    for terminal in terminals.values_mut() {
        if let Operation::RecursiveRoot { body, .. } = &mut terminal.body.kind {
            contextual_decisions(
                body,
                Vec::new(),
                None,
                &mut 10_000,
                profile,
                Some(&recursive_targets),
            )?;
        }
    }
    if profile == super::Profile::NativeV82 {
        for (name, terminal) in terminals {
            if !recovery.is_empty() {
                prepare_recovered_sets(&mut terminal.body, recovery.get(name), &recovery)?;
            }
            check_terminal_branches(&terminal.body).map_err(|message| super::AnalysisError {
                related: None,
                declaration: Some(name.clone()),
                producer_declaration: Some(name.clone()),
                range: None,
                message,
            })?;
        }
    }
    Ok(())
}

fn character_set_member(expr: &Expression) -> bool {
    if expr.cardinality != '1' {
        return false;
    }
    match &expr.kind {
        Operation::Literal(units) => units.len() == 1,
        Operation::Range(..) => true,
        Operation::Sequence(items) => {
            matches!(items.as_slice(), [only] if character_set_member(only))
        }
        Operation::Alternative(items) => items.iter().all(character_set_member),
        Operation::Call {
            body: Some(body), ..
        } => character_set_member(body),
        _ => false,
    }
}

fn diagnostic_character_set_member(expr: &Expression) -> bool {
    expr.cardinality == '1'
        && match &expr.kind {
            Operation::Literal(units) => units.len() == 1,
            Operation::Range(low, high) => low <= high,
            Operation::Sequence(items) => {
                matches!(items.as_slice(), [only] if diagnostic_character_set_member(only))
            }
            Operation::Alternative(items) => {
                !items.is_empty() && items.iter().all(diagnostic_character_set_member)
            }
            Operation::Call {
                body: Some(body), ..
            } => diagnostic_character_set_member(body),
            _ => false,
        }
}

fn check_terminal_branches(expr: &Expression) -> Result<(), String> {
    match &expr.kind {
        Operation::Alternative(items) => {
            let unreachable = match &expr.decision {
                _ if items.iter().all(character_set_member) => None,
                // Recovery can replace the committed matcher while leaving
                // the authored alternatives in the prediction graph.
                Some(decision) => decision.proven_unreachable_branch()?,
                None => items.iter().position(requires_descending_range),
            };
            if let Some(branch) = unreachable {
                return Err(format!(
                    "Terminal alternative {} can never be selected",
                    branch + 1
                ));
            }
            for item in items {
                check_terminal_branches(item)?;
            }
        }
        Operation::Sequence(items) => {
            for item in items {
                check_terminal_branches(item)?;
            }
        }
        Operation::UntilOperand { operand: body, .. } | Operation::RecursiveRoot { body, .. } => {
            check_terminal_branches(body)?;
        }
        // Calls are checked in their own declarations. A negation consumes a
        // projected set, so its operand does not execute as a local choice.
        _ => {}
    }
    Ok(())
}

type RecoveredSets = BTreeMap<String, Vec<(u16, u16)>>;

fn recovered_terminal_sets(
    terminals: &BTreeMap<String, Terminal>,
    grouped_calls: &mut BTreeSet<String>,
) -> RecoveredSets {
    // Only the part of a negation operand used as a set can change a
    // declaration's matcher. Traverse through aliases using their resolved
    // source names, and ignore tails discarded during inline recovery.
    let mut pending: Vec<_> = terminals.values().map(|rule| (&rule.body, false)).collect();
    let mut called = BTreeSet::new();
    while let Some((expr, in_set)) = pending.pop() {
        if in_set && expr.cardinality != '1' {
            continue;
        }
        match (in_set, &expr.kind) {
            (true, Operation::Call { name, .. }) if called.insert(name.as_str()) => {
                if let Some(target) = terminals.get(name) {
                    pending.push((&target.body, true));
                }
            }
            (_, Operation::Alternative(items)) | (false, Operation::Sequence(items)) => {
                pending.extend(items.iter().map(|item| (item, in_set)));
            }
            (true, Operation::Sequence(items)) if items.len() == 1 => {
                pending.push((&items[0], true));
            }
            (true, Operation::Negated { operand, .. }) => pending.push((operand, true)),
            (false, Operation::Negated { operand, .. }) => {
                let head = inline_negation_head(operand).map_or(operand.as_ref(), |(head, _)| head);
                pending.push((head, true));
            }
            (false, Operation::UntilOperand { operand, .. }) => pending.push((operand, false)),
            _ => {}
        }
    }

    let mut recovery = BTreeMap::new();
    let mut sets = BTreeMap::new();
    for name in called {
        let Some(set) = recovered_called_set(name, terminals, &mut sets, 0) else {
            continue;
        };
        if set.invalid_member {
            grouped_calls.insert(name.to_owned());
            if set.alternative {
                recovery.insert(name.to_owned(), set.ranges);
            }
        }
    }
    recovery
}

#[derive(Clone)]
struct RecoveredSet {
    ranges: Vec<(u16, u16)>,
    invalid_member: bool,
    alternative: bool,
}

fn recovered_called_set<'a>(
    name: &'a str,
    terminals: &'a BTreeMap<String, Terminal>,
    sets: &mut BTreeMap<&'a str, Option<RecoveredSet>>,
    depth: usize,
) -> Option<RecoveredSet> {
    if let Some(set) = sets.get(name) {
        return set.clone();
    }
    let target = terminals.get(name)?;
    // A recursive call cannot contribute to a finite set of literal members.
    sets.insert(name, None);
    let set = recovered_set(&target.body, terminals, sets, depth);
    sets.insert(name, set.clone());
    set
}

fn recovered_set<'a>(
    expr: &'a Expression,
    terminals: &'a BTreeMap<String, Terminal>,
    sets: &mut BTreeMap<&'a str, Option<RecoveredSet>>,
    depth: usize,
) -> Option<RecoveredSet> {
    if depth > 64 || expr.cardinality != '1' {
        return None;
    }
    let (ranges, invalid_member, alternative) = match &expr.kind {
        Operation::Literal(units) if units.len() == 1 => (vec![(units[0], units[0])], false, false),
        // An invalid character-set literal becomes unit zero in the called
        // matcher. The negation's exclusions and token prediction stay separate.
        Operation::Literal(units) if !units.is_empty() => (vec![(0, 0)], true, false),
        Operation::Range(low, high) => (range_domain(*low, *high), false, false),
        Operation::Call { name, .. } => {
            let target = recovered_called_set(name, terminals, sets, depth + 1)?;
            (target.ranges, target.invalid_member, false)
        }
        Operation::Sequence(items) if items.len() == 1 => {
            return recovered_set(&items[0], terminals, sets, depth + 1);
        }
        Operation::Alternative(items) => {
            let mut ranges = Vec::new();
            let mut invalid_member = false;
            for item in items {
                let set = recovered_set(item, terminals, sets, depth + 1)?;
                ranges.extend(set.ranges);
                invalid_member |= set.invalid_member;
            }
            (merged(ranges), invalid_member, true)
        }
        _ => return None,
    };
    Some(RecoveredSet {
        ranges,
        invalid_member,
        alternative,
    })
}

fn prepare_recovered_sets(
    expr: &mut Expression,
    current: Option<&Vec<(u16, u16)>>,
    recovery: &RecoveredSets,
) -> Result<(), String> {
    match &mut expr.kind {
        Operation::Call {
            name,
            body: Some(body),
        } => {
            prepare_recovered_sets(body, recovery.get(name), recovery)?;
        }
        Operation::Sequence(items) if current.is_some() && items.len() == 1 => {
            prepare_recovered_sets(&mut items[0], current, recovery)?;
        }
        Operation::Alternative(items) => {
            if let Some(ranges) = current {
                let mut decision = match expr.decision.take() {
                    Some(decision) => decision,
                    None => super::LexerPrediction::terminal_choices(items)?,
                };
                decision.set_recovered_set(ranges.clone())?;
                expr.decision = Some(decision);
            } else {
                for item in items {
                    prepare_recovered_sets(item, None, recovery)?;
                }
            }
        }
        Operation::Sequence(items) => {
            for item in items {
                prepare_recovered_sets(item, None, recovery)?;
            }
        }
        Operation::RecursiveRoot { body, .. } | Operation::UntilOperand { operand: body, .. } => {
            prepare_recovered_sets(body, None, recovery)?;
        }
        _ => {}
    }
    Ok(())
}
/// Token arbitration is presently admitted only for disjoint terminal starts
/// outside the inherited identifier, number, quote, whitespace and comment starts.
/// Incomplete selected bodies commit an error; no successful-shorter fallback.
pub(super) fn check(grammar: &Grammar) -> Result<(), String> {
    let mut starts = Vec::new();
    for terminal in grammar
        .terminals
        .values()
        .filter(|terminal| !terminal.fragment)
    {
        for &(low, high) in &terminal.body.first {
            if grammar.hidden.is_none()
                && (high > 127
                    || (low..=high).any(|c| {
                        char::from_u32(u32::from(c)).is_none_or(|c| {
                            c.is_alphanumeric()
                                || c.is_whitespace()
                                || matches!(c, '_' | '\'' | '"' | '/')
                        })
                    }))
            {
                return Err("Terminal start conflicts with inherited lexical policy; explicit lexical prediction is not yet supported".into());
            }
        }
        if !grammar.profile.has_lexical_prediction() && overlap(&starts, &terminal.body.first) {
            return Err(
                "Overlapping terminal starts require unsupported lexical prediction".into(),
            );
        }
        starts.extend_from_slice(&terminal.body.first);
    }
    fn keywords(expr: &super::Expr, starts: &[(u16, u16)]) -> Result<(), String> {
        match &expr.kind {
            Kind::Literal(text) | Kind::KeywordReference { text, .. } => {
                if text
                    .encode_utf16()
                    .next()
                    .is_some_and(|c| starts.iter().any(|(a, b)| *a <= c && c <= *b))
                {
                    return Err("Terminal start conflicts with a grammar keyword".into());
                }
            }
            Kind::Sequence(items) | Kind::Alternative(items) => {
                for item in items {
                    keywords(item, starts)?;
                }
            }
            Kind::Assign { value, .. }
            | Kind::BooleanAssign { value, .. }
            | Kind::SyntacticPredicate(value) => keywords(value, starts)?,
            _ => {}
        }
        Ok(())
    }
    if let Some(hidden) = &grammar.hidden {
        for name in hidden {
            if grammar.terminals.get(name).is_none_or(|t| t.fragment) {
                return Err(format!("Unknown or fragment hidden terminal {name}"));
            }
        }
        fn check_policy(
            expr: &super::Expr,
            grammar: &Grammar,
            hidden: &[String],
        ) -> Result<(), String> {
            let terminal = |name: &str| -> Result<(), String> {
                if grammar.terminals.get(name).is_none_or(|t| t.fragment)
                    || hidden.iter().any(|h| h == name)
                {
                    return Err(format!(
                        "Parser requires a visible declared terminal {name}"
                    ));
                }
                Ok(())
            };
            match &expr.kind {
                Kind::Call(name) if !grammar.rules.contains_key(name) => terminal(name)?,
                Kind::Reference(_) => terminal("ID")?,
                Kind::ScalarReference { rule, .. } if !grammar.rules.contains_key(rule) => {
                    terminal(rule)?
                }
                Kind::Literal(text) if !grammar.profile.has_lexical_prediction() => {
                    if let Some((name, target)) = selected(&grammar.terminals, text)
                        && (hidden.contains(name) || target.match_len(text)? != text.len())
                    {
                        return Err(
                            "Keyword and terminal overlap requires unsupported lexical prediction"
                                .into(),
                        );
                    }
                }
                Kind::Sequence(items) | Kind::Alternative(items) => {
                    for item in items {
                        check_policy(item, grammar, hidden)?;
                    }
                }
                Kind::Assign { value, .. }
                | Kind::BooleanAssign { value, .. }
                | Kind::SyntacticPredicate(value) => check_policy(value, grammar, hidden)?,
                _ => {}
            }
            Ok(())
        }
        for rule in grammar.rules.values() {
            if grammar.profile.has_scoped_hidden_tokens() {
                if let Some(policy) = &rule.hidden {
                    for name in policy {
                        if grammar
                            .terminals
                            .get(name)
                            .is_none_or(|terminal| terminal.fragment)
                        {
                            return Err(format!("Unknown or fragment hidden terminal {name}"));
                        }
                    }
                }
                // Visibility depends on the actual caller and nested rule scope.
                // Validate declarations here; the retained cursor owns consumption.
                check_policy(&rule.body, grammar, &[])?;
            } else {
                check_policy(&rule.body, grammar, hidden)?;
            }
        }
    } else {
        for rule in grammar.rules.values() {
            keywords(&rule.body, &starts)?;
        }
    }
    Ok(())
}
impl Terminal {
    pub fn starts(&self, input: &str) -> bool {
        input
            .encode_utf16()
            .next()
            .is_some_and(|c| self.body.first.iter().any(|(a, b)| *a <= c && c <= *b))
    }
    pub fn match_len(&self, input: &str) -> Result<usize, String> {
        self.match_len_with_work(input, &mut None)
    }
    pub fn match_len_with_work(
        &self,
        input: &str,
        work: &mut Option<usize>,
    ) -> Result<usize, String> {
        self.match_len_mode(input, work, ColdPrediction)
    }
    pub(super) fn match_len_reusing<'program>(
        &'program self,
        input: &str,
        registry: &ReusableTerminalPredictions<'program>,
        work: &mut Option<usize>,
    ) -> Result<usize, String> {
        self.match_len_mode(input, work, ReusedPrediction(registry))
    }
    fn match_len_mode<'program, P: LocalPrediction<'program>>(
        &'program self,
        input: &str,
        work: &mut Option<usize>,
        prediction: P,
    ) -> Result<usize, String> {
        self.match_len_observed(input, work, prediction, false)
            .map(|(end, _)| end)
    }
    /// The match length and, when known, the ASCII prefix of `input` that
    /// alone determined it (see `StringUnits::observed_ascii_prefix`).
    pub(super) fn match_len_reusing_observed<'program>(
        &'program self,
        input: &str,
        registry: &ReusableTerminalPredictions<'program>,
        work: &mut Option<usize>,
    ) -> Result<(usize, Option<usize>), String> {
        self.match_len_observed(input, work, ReusedPrediction(registry), true)
    }
    fn match_len_observed<'program, P: LocalPrediction<'program>>(
        &'program self,
        input: &str,
        work: &mut Option<usize>,
        prediction: P,
        report_empty_match: bool,
    ) -> Result<(usize, Option<usize>), String> {
        let mut matcher = Matcher {
            input: StringUnits::new(input),
            work: *work,
            error: None,
            observe_failure: false,
            failure: None,
            recovered_end: None,
            prediction,
            program: std::marker::PhantomData,
        };
        let result = matcher.matched(&self.body, 0);
        *work = matcher.work;
        if let Some(error) = matcher.error {
            return Err(error);
        }
        let end =
            result.ok_or_else(|| format!("Incomplete or invalid terminal {}", self.identity))?;
        let observed = matcher.input.observed_ascii_prefix();
        if end == 0 && report_empty_match {
            return Ok((0, observed));
        }
        Ok((matcher.input.byte_endpoint(end)?, observed))
    }
    /// Diagnostic observation over this exact committed recognizer. It does
    /// not retry an alternative or turn a failed body into a matched token.
    pub fn match_document(
        &self,
        input: &str,
        work: &mut Option<usize>,
    ) -> Result<DocumentMatch, String> {
        let mut matcher = Matcher {
            input: BufferedUnits::new(input.encode_utf16()),
            work: *work,
            error: None,
            observe_failure: true,
            failure: None,
            recovered_end: None,
            prediction: ColdPrediction,
            program: std::marker::PhantomData,
        };
        let result = matcher.matched(&self.body, 0);
        *work = matcher.work;
        if let Some(error) = matcher.error
            && (error != "No viable lexical alternative" || matcher.failure.is_none())
        {
            return Err(error);
        }
        if let Some(end) = result {
            return Ok(DocumentMatch::Matched(utf8_endpoint(input, end)?));
        }
        let failure = matcher.failure.ok_or_else(|| {
            format!(
                "No qualified document failure observation for terminal {}",
                self.identity
            )
        })?;
        let end = matcher
            .recovered_end
            .map_or_else(|| failure.consumed_units(), Ok)?;
        let consumed_bytes = utf8_endpoint(input, end)?;
        if consumed_bytes == 0 {
            return Err("Non-consuming committed terminal failure".into());
        }
        Ok(DocumentMatch::Failed {
            consumed_bytes,
            failure,
        })
    }
    /// Exact source-unit observation over the same committed interpreter.
    /// It does not establish scalar model String support.
    pub fn match_document_units(
        &self,
        input: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
    ) -> Result<DocumentUnitMatch, String> {
        self.match_document_units_mode(input, work, ColdPrediction)
    }
    pub(super) fn match_document_units_prepared(
        &self,
        input: impl Iterator<Item = u16>,
        registry: Option<&super::lexer_prediction::PreparedTerminalInitials<'_>>,
        work: &mut Option<usize>,
    ) -> Result<DocumentUnitMatch, String> {
        match registry {
            Some(registry) => self.match_document_units_with_initials(input, registry, work),
            None => self.match_document_units(input, work),
        }
    }
    pub(super) fn match_document_units_with_initials(
        &self,
        input: impl Iterator<Item = u16>,
        registry: &super::lexer_prediction::PreparedTerminalInitials<'_>,
        work: &mut Option<usize>,
    ) -> Result<DocumentUnitMatch, String> {
        if registry.selects(self, work)? {
            self.match_document_units_mode(input, work, PreparedPrediction(registry))
        } else {
            self.match_document_units_mode(input, work, ColdPrediction)
        }
    }
    fn match_document_units_mode<'program, P: LocalPrediction<'program>>(
        &'program self,
        input: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
        prediction: P,
    ) -> Result<DocumentUnitMatch, String> {
        let mut matcher = Matcher {
            input: BufferedUnits::new(input),
            work: *work,
            error: None,
            observe_failure: true,
            failure: None,
            recovered_end: None,
            prediction,
            program: std::marker::PhantomData,
        };
        let result = matcher.matched(&self.body, 0);
        *work = matcher.work;
        if let Some(error) = matcher.error
            && (error != "No viable lexical alternative" || matcher.failure.is_none())
        {
            return Err(error);
        }
        if let Some(end) = result {
            return Ok(DocumentUnitMatch::Matched(end));
        }
        let failure = matcher.failure.ok_or_else(|| {
            format!(
                "No qualified document failure observation for terminal {}",
                self.identity
            )
        })?;
        let consumed_units = matcher
            .recovered_end
            .map_or_else(|| failure.consumed_units(), Ok)?;
        if consumed_units == 0 {
            return Err("Non-consuming committed terminal failure".into());
        }
        Ok(DocumentUnitMatch::Failed {
            consumed_units,
            failure,
        })
    }
}
fn utf8_endpoint(input: &str, end: usize) -> Result<usize, String> {
    let mut units = 0;
    for (byte, ch) in input.char_indices() {
        units += ch.len_utf16();
        if units == end {
            return Ok(byte + ch.len_utf8());
        }
        if units > end {
            break;
        }
    }
    Err("Terminal result does not end on a complete UTF-8 character boundary".into())
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpectedSet {
    Range {
        low: u16,
        high: u16,
    },
    Negated,
    /// Multiple allowed characters from an inline lexical choice.
    Alternatives,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TerminalFailure {
    pub utf16_offset: usize,
    pub expected: Option<u16>,
    pub expected_set: Option<ExpectedSet>,
    pub expected_eof: bool,
    pub early_exit: bool,
    pub actual: Option<u16>,
}
impl TerminalFailure {
    fn consumed_units(self) -> Result<usize, String> {
        // A required loop can fail after a token prefix while leaving its
        // lookahead for the next token. Always advance on a zero-width fault.
        let consume_lookahead =
            self.actual.is_some() && (!self.early_exit || self.utf16_offset == 0);
        self.utf16_offset
            .checked_add(usize::from(consume_lookahead))
            .ok_or_else(|| "Terminal failure position overflow".into())
    }
}
pub enum DocumentMatch {
    Matched(usize),
    Failed {
        consumed_bytes: usize,
        failure: TerminalFailure,
    },
}
pub enum DocumentUnitMatch {
    Matched(usize),
    Failed {
        consumed_units: usize,
        failure: TerminalFailure,
    },
}

fn literal_entry(expr: &Expression, depth: usize) -> Option<u16> {
    if depth > 64 || expr.cardinality != '1' {
        return None;
    }
    match &expr.kind {
        Operation::Literal(units) => units.first().copied(),
        Operation::Sequence(items) if items.len() == 1 => literal_entry(&items[0], depth + 1),
        Operation::Call {
            body: Some(body), ..
        } => literal_entry(body, depth + 1),
        _ => None,
    }
}
trait LocalPrediction<'program>: Copy {
    fn predict(
        self,
        program: &'program super::LexerPrediction,
        units: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
        nongreedy: bool,
    ) -> Result<LexicalDecision, String>;
    /// Whether unbudgeted greedy selections that read exactly one unit may
    /// be recalled by that unit (`recall`/`remember`).
    const RECALLS: bool = false;
    fn recall(self, _program: &'program super::LexerPrediction, _unit: u16) -> Option<usize> {
        None
    }
    fn remember(self, _program: &'program super::LexerPrediction, _unit: u16, _selected: usize) {}
}
#[derive(Clone, Copy)]
struct ColdPrediction;
const _: () = assert!(std::mem::size_of::<ColdPrediction>() == 0);
impl<'program> LocalPrediction<'program> for ColdPrediction {
    fn predict(
        self,
        program: &'program super::LexerPrediction,
        units: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
        nongreedy: bool,
    ) -> Result<LexicalDecision, String> {
        program.predict_units_with_policy(units, work, nongreedy)
    }
}
#[derive(Clone, Copy)]
struct PreparedPrediction<'context, 'program>(
    &'context super::lexer_prediction::PreparedTerminalInitials<'program>,
);
impl<'program> LocalPrediction<'program> for PreparedPrediction<'_, '_> {
    fn predict(
        self,
        program: &'program super::LexerPrediction,
        units: impl Iterator<Item = u16>,
        work: &mut Option<usize>,
        nongreedy: bool,
    ) -> Result<LexicalDecision, String> {
        self.0.predict(program, units, work, nongreedy)
    }
}
struct Matcher<'program, I: UnitInput, P: LocalPrediction<'program> = ColdPrediction> {
    input: I,
    work: Option<usize>,
    error: Option<String>,
    observe_failure: bool,
    failure: Option<TerminalFailure>,
    recovered_end: Option<usize>,
    prediction: P,
    program: std::marker::PhantomData<&'program Expression>,
}
enum MatchFrame<'program> {
    Match(&'program Expression),
    Body(&'program Expression),
    Sequence(&'program [Expression]),
    Repeat {
        expr: &'program Expression,
        previous: Option<usize>,
    },
    Return,
}

enum GroupStep<'program> {
    Exit,
    Body,
    Branch(&'program Expression),
}

impl<'program, I: UnitInput, P: LocalPrediction<'program>> Matcher<'program, I, P> {
    fn unit(&mut self, offset: usize) -> Option<u16> {
        self.input.unit(offset)
    }
    fn starts(&mut self, expr: &Expression, offset: usize) -> bool {
        self.unit(offset)
            .is_some_and(|c| expr.first.iter().any(|(a, b)| *a <= c && c <= *b))
    }
    fn select_cardinality(
        &mut self,
        expr: &Expression,
        decision: &'program super::LexerPrediction,
        offset: usize,
    ) -> Option<usize> {
        let mut cursor = offset;
        let mut work = self.work;
        let prediction = self.prediction;
        // The selection reads its units in order and is a function of what
        // it reads: one that read a single unit selects the same alternative
        // wherever that unit recurs. A budget needs every canonical debit.
        let first = if P::RECALLS && work.is_none() {
            self.unit(offset)
        } else {
            None
        };
        if let Some(unit) = first
            && let Some(selected) = prediction.recall(decision, unit)
        {
            return Some(selected);
        }
        let mut ended = false;
        let units = std::iter::from_fn(|| {
            let unit = self.unit(cursor);
            cursor += 1;
            ended |= unit.is_none();
            unit
        });
        let selected = prediction.predict(decision, units, &mut work, decision.prefers_scan_exit());
        self.work = work;
        if let (Some(unit), Ok(LexicalDecision::Selected(selected))) = (first, &selected)
            && cursor - offset == 1
            && !ended
        {
            prediction.remember(decision, unit, *selected);
        }
        if let Ok(LexicalDecision::Unselected {
            utf16_lookahead,
            unit,
        }) = selected
            && decision.cardinality_fails_at_entry()
        {
            self.record_rewound_failure(offset, utf16_lookahead, unit);
            return None;
        }
        match selected.and_then(LexicalDecision::selected) {
            Ok(selected) => Some(selected),
            Err(error) => {
                if error == "No viable lexical alternative" {
                    if let Some(exit) = decision.cardinality_exit_on_no_match() {
                        return Some(exit);
                    }
                    if (self.observe_failure || expr.cardinality == '?')
                        && !self.starts(expr, offset)
                    {
                        // Leave an unmatched suffix to its own recognizer. A required
                        // repetition still checks its minimum iteration count.
                        return Some(1);
                    }
                }
                self.error = Some(error);
                None
            }
        }
    }
    fn group_step(
        &mut self,
        expr: &'program Expression,
        offset: usize,
    ) -> Option<GroupStep<'program>> {
        if let Some(decision) = &expr.cardinality_decision {
            let selected = self.select_cardinality(expr, decision, offset)?;
            if let Some(exit) = decision.choice_exit() {
                return if selected == exit {
                    Some(GroupStep::Exit)
                } else {
                    choice_branches(expr)?.get(selected).map(GroupStep::Branch)
                };
            }
            match selected {
                0 => Some(GroupStep::Body),
                1 => Some(GroupStep::Exit),
                _ => None,
            }
        } else if self.starts(expr, offset) {
            Some(GroupStep::Body)
        } else {
            Some(GroupStep::Exit)
        }
    }

    fn repeat_group(
        &mut self,
        expr: &'program Expression,
        offset: usize,
        repeated: bool,
    ) -> Option<GroupStep<'program>> {
        let step = self.group_step(expr, offset)?;
        if !matches!(step, GroupStep::Exit) || repeated || expr.cardinality == '*' {
            return Some(step);
        }
        if self.observe_failure && expr.cardinality_decision.is_some() {
            self.failure = Some(TerminalFailure {
                utf16_offset: offset,
                expected: None,
                expected_set: None,
                expected_eof: false,
                early_exit: true,
                actual: self.unit(offset),
            });
        }
        None
    }

    fn matched(&mut self, expr: &'program Expression, offset: usize) -> Option<usize> {
        match expr.cardinality {
            '1' => self.expression_body(expr, offset),
            '?' => match self.group_step(expr, offset)? {
                GroupStep::Exit => Some(offset),
                GroupStep::Body => self.expression_body(expr, offset),
                GroupStep::Branch(branch) => self.matched(branch, offset),
            },
            '*' | '+' => {
                let mut cursor = offset;
                loop {
                    let end = match self.repeat_group(expr, cursor, cursor > offset)? {
                        GroupStep::Exit => break,
                        GroupStep::Body => self.expression_body(expr, cursor)?,
                        GroupStep::Branch(branch) => self.matched(branch, cursor)?,
                    };
                    if end <= cursor {
                        return None;
                    }
                    cursor = end;
                }
                Some(cursor)
            }
            _ => None,
        }
    }

    fn select_alternative(
        &mut self,
        decision: Option<&'program super::LexerPrediction>,
        items: &'program [Expression],
        offset: usize,
    ) -> Option<&'program Expression> {
        let Some(decision) = decision else {
            let selected = items.iter().find(|item| self.starts(item, offset));
            if selected.is_none() {
                self.record_choice_failure(items, offset);
            }
            return selected;
        };
        let mut cursor = offset;
        let mut work = self.work;
        let prediction = self.prediction;
        let units = std::iter::from_fn(|| {
            let unit = self.unit(cursor);
            cursor += 1;
            unit
        });
        let selected = prediction.predict(decision, units, &mut work, false);
        self.work = work;
        if let Ok(LexicalDecision::Unselected {
            utf16_lookahead,
            unit,
        }) = selected
            && decision.rewinds_on_failure()
        {
            self.record_rewound_failure(offset, utf16_lookahead, unit);
            return None;
        }
        match selected.and_then(LexicalDecision::selected) {
            Ok(selected) => items.get(selected),
            Err(error) => {
                // Lookahead does not consume from the committed cursor.
                if error == "No viable lexical alternative" {
                    if !decision.projects_eof()
                        && let Some(eof) = items.iter().find(|item| item.nullable)
                        && !has_inline_range_omission(eof)
                    {
                        return Some(eof);
                    }
                    self.record_choice_failure(items, offset);
                }
                self.error = Some(error);
                None
            }
        }
    }

    fn record_choice_failure(&mut self, items: &[Expression], offset: usize) {
        if self.observe_failure {
            let set = (!items.is_empty() && items.iter().all(diagnostic_character_set_member))
                .then_some(ExpectedSet::Alternatives);
            self.record_unselected_alternative(offset, set);
        }
    }

    fn record_unselected_alternative(&mut self, offset: usize, expected_set: Option<ExpectedSet>) {
        if self.observe_failure {
            self.failure = Some(TerminalFailure {
                utf16_offset: offset,
                expected: None,
                expected_set,
                expected_eof: false,
                early_exit: false,
                actual: self.unit(offset),
            });
        }
    }

    fn record_rewound_failure(&mut self, cursor: usize, lookahead: usize, unit: Option<u16>) {
        // Prediction records the examined unit. Recovery advances from
        // the recognizer's committed cursor.
        if self.observe_failure {
            self.recovered_end = Some(cursor + usize::from(self.unit(cursor).is_some()));
            self.failure = Some(TerminalFailure {
                utf16_offset: cursor + lookahead,
                expected: None,
                expected_set: None,
                expected_eof: false,
                early_exit: false,
                actual: unit,
            });
        }
        self.error = Some("No viable lexical alternative".into());
    }

    fn expression_body(&mut self, expr: &'program Expression, offset: usize) -> Option<usize> {
        if let Some(ranges) = expr
            .decision
            .as_ref()
            .and_then(super::LexerPrediction::recovered_set)
        {
            return self.match_recovered_set(ranges, offset);
        }
        if let Operation::Alternative(items) = &expr.kind {
            let selected = self.select_alternative(expr.decision.as_ref(), items, offset)?;
            self.matched(selected, offset)
        } else {
            self.body(&expr.kind, offset)
        }
    }

    fn match_recovered_set(&mut self, ranges: &[(u16, u16)], offset: usize) -> Option<usize> {
        self.match_set(offset, ExpectedSet::Negated, |unit| {
            ranges
                .iter()
                .any(|(low, high)| *low <= unit && unit <= *high)
        })
    }

    // Rules marked recursive use explicit return frames. The same prediction
    // and primitive matchers serve both recursive and acyclic terminal rules.
    fn match_recursive(
        &mut self,
        name: &'program str,
        body: &'program Expression,
        mut cursor: usize,
    ) -> Option<usize> {
        let mut calls = vec![(name, body, cursor)];
        let mut frames = vec![MatchFrame::Match(body)];
        while let Some(frame) = frames.pop() {
            match frame {
                MatchFrame::Match(expr) => match expr.cardinality {
                    '1' => frames.push(MatchFrame::Body(expr)),
                    '?' => match self.group_step(expr, cursor)? {
                        GroupStep::Exit => {}
                        GroupStep::Body => frames.push(MatchFrame::Body(expr)),
                        GroupStep::Branch(branch) => frames.push(MatchFrame::Match(branch)),
                    },
                    '*' | '+' => frames.push(MatchFrame::Repeat {
                        expr,
                        previous: None,
                    }),
                    _ => return None,
                },
                MatchFrame::Body(expr)
                    if expr
                        .decision
                        .as_ref()
                        .and_then(super::LexerPrediction::recovered_set)
                        .is_some() =>
                {
                    let ranges = expr
                        .decision
                        .as_ref()
                        .and_then(super::LexerPrediction::recovered_set)?;
                    cursor = self.match_recovered_set(ranges, cursor)?;
                }
                MatchFrame::Body(expr) => match &expr.kind {
                    Operation::Sequence(items) => frames.push(MatchFrame::Sequence(items)),
                    Operation::Alternative(items) => {
                        let selected =
                            self.select_alternative(expr.decision.as_ref(), items, cursor)?;
                        frames.push(MatchFrame::Match(selected));
                    }
                    Operation::Call { name, body } => {
                        let target = body.as_deref()?;
                        calls.push((name, target, cursor));
                        frames.push(MatchFrame::Return);
                        frames.push(MatchFrame::Match(target));
                    }
                    Operation::RecursiveCall(name)
                    | Operation::NullableRecursiveCall { name, .. } => {
                        let Some((bound, target, start)) = calls
                            .iter()
                            .rev()
                            .find(|(bound, _, _)| *bound == name)
                            .copied()
                        else {
                            self.error = Some(format!("Unbound recursive terminal call {name}"));
                            return None;
                        };
                        if cursor <= start {
                            self.error =
                                Some(format!("Non-consuming recursive terminal call {name}"));
                            return None;
                        }
                        if let Some(work) = &mut self.work {
                            if *work == 0 {
                                self.error = Some(
                                    "Execution step budget exceeded during terminal recursion"
                                        .into(),
                                );
                                return None;
                            }
                            *work -= 1;
                        }
                        calls.push((bound, target, cursor));
                        frames.push(MatchFrame::Return);
                        frames.push(MatchFrame::Match(target));
                    }
                    _ => cursor = self.body(&expr.kind, cursor)?,
                },
                MatchFrame::Sequence(items) => {
                    if let Some((first, rest)) = items.split_first() {
                        if !rest.is_empty() {
                            frames.push(MatchFrame::Sequence(rest));
                        }
                        frames.push(MatchFrame::Match(first));
                    }
                }
                MatchFrame::Repeat { expr, previous } => {
                    if previous.is_some_and(|before| cursor <= before) {
                        return None;
                    }
                    let frame = match self.repeat_group(expr, cursor, previous.is_some())? {
                        GroupStep::Exit => continue,
                        GroupStep::Body => MatchFrame::Body(expr),
                        GroupStep::Branch(branch) => MatchFrame::Match(branch),
                    };
                    frames.push(MatchFrame::Repeat {
                        expr,
                        previous: Some(cursor),
                    });
                    frames.push(frame);
                }
                MatchFrame::Return => {
                    calls.pop();
                }
            }
        }
        Some(cursor)
    }

    fn body(&mut self, kind: &'program Operation, offset: usize) -> Option<usize> {
        match kind {
            Operation::Wildcard => self.unit(offset).map(|_| offset + 1),
            Operation::CommittedWildcard => Some(offset + usize::from(self.unit(offset).is_some())),
            Operation::Eof => {
                let actual = self.unit(offset);
                if actual.is_none() {
                    return Some(offset);
                }
                if self.observe_failure {
                    self.failure = Some(TerminalFailure {
                        utf16_offset: offset,
                        expected: None,
                        expected_set: None,
                        expected_eof: true,
                        early_exit: false,
                        actual,
                    });
                }
                None
            }
            Operation::Literal(text) => {
                for (index, expected) in text.iter().enumerate() {
                    let actual = self.unit(offset + index);
                    if actual != Some(*expected) {
                        if self.observe_failure {
                            self.failure = Some(TerminalFailure {
                                utf16_offset: offset + index,
                                expected: Some(*expected),
                                expected_set: None,
                                expected_eof: false,
                                early_exit: false,
                                actual,
                            });
                        }
                        return None;
                    }
                }
                Some(offset + text.len())
            }
            Operation::NotCharacters(excluded) | Operation::Negated { excluded, .. } => self
                .match_set(offset, ExpectedSet::Negated, |unit| {
                    !excluded
                        .iter()
                        .any(|(low, high)| *low <= unit && unit <= *high)
                }),
            Operation::Until(delimiter) => {
                // Linear delimiter search also bounds adversarial repeated prefixes.
                let mut failure = vec![0; delimiter.len()];
                for i in 1..delimiter.len() {
                    let mut matched = failure[i - 1];
                    while matched > 0 && delimiter[i] != delimiter[matched] {
                        matched = failure[matched - 1];
                    }
                    if delimiter[i] == delimiter[matched] {
                        matched += 1;
                    }
                    failure[i] = matched;
                }
                let mut cursor = offset;
                let mut matched = 0;
                while let Some(unit) = self.unit(cursor) {
                    while matched > 0 && delimiter[matched] != unit {
                        matched = failure[matched - 1];
                    }
                    if delimiter.get(matched) == Some(&unit) {
                        matched += 1;
                    }
                    cursor += 1;
                    if matched == delimiter.len() {
                        return Some(cursor);
                    }
                }
                None
            }
            Operation::UntilOperand { operand, decision } => {
                let decision = decision.as_ref()?;
                let mut cursor = offset;
                loop {
                    if operand.nullable
                        && operand.cardinality == '1'
                        && self.unit(cursor).is_none()
                        && !decision.projects_eof()
                        && choice_branches(operand).is_some()
                        && !has_inline_range_omission(operand)
                    {
                        // The scan can stop at EOF, but an inline alternative
                        // still needs a token from its arm or required suffix.
                        self.record_unselected_alternative(cursor, None);
                        return None;
                    }
                    let mut lookahead = cursor;
                    let mut work = self.work;
                    let prediction = self.prediction;
                    let units = std::iter::from_fn(|| {
                        let unit = self.unit(lookahead);
                        lookahead += 1;
                        unit
                    });
                    let selected = prediction.predict(decision, units, &mut work, true);
                    self.work = work;
                    if let Ok(LexicalDecision::Unselected {
                        utf16_lookahead,
                        unit,
                    }) = selected
                        && decision.rewinds_on_failure()
                    {
                        self.record_rewound_failure(cursor, utf16_lookahead, unit);
                        return None;
                    }
                    match selected.and_then(LexicalDecision::selected) {
                        Ok(1) => return self.matched(operand, cursor),
                        Ok(0) => {
                            self.unit(cursor)?;
                            cursor += 1;
                        }
                        Ok(_) => return None,
                        Err(error) => {
                            if self.observe_failure && error == "No viable lexical alternative" {
                                let at_end = self.unit(cursor).is_none();
                                if at_end && let Some(expected) = literal_entry(operand, 0) {
                                    self.failure = Some(TerminalFailure {
                                        utf16_offset: cursor,
                                        expected: Some(expected),
                                        expected_set: None,
                                        expected_eof: false,
                                        early_exit: false,
                                        actual: None,
                                    });
                                } else {
                                    // At an incomplete delimiter, use the operand's
                                    // committed mismatch, including required repeats.
                                    if let Some(end) = self.matched(operand, cursor) {
                                        return Some(end);
                                    }
                                    if self.failure.is_none() && at_end {
                                        self.failure = Some(TerminalFailure {
                                            utf16_offset: cursor,
                                            expected: None,
                                            expected_set: None,
                                            expected_eof: false,
                                            early_exit: false,
                                            actual: None,
                                        });
                                    }
                                    if self.error.is_some() {
                                        return None;
                                    }
                                }
                            }
                            self.error = Some(error);
                            return None;
                        }
                    }
                }
            }
            Operation::RecursiveRoot { name, body } => self.match_recursive(name, body, offset),
            Operation::Call { body, .. } => self.matched(body.as_deref()?, offset),
            Operation::RecursiveCall(name) | Operation::NullableRecursiveCall { name, .. } => {
                self.error = Some(format!("Unbound recursive terminal call {name}"));
                None
            }
            Operation::Range(low, high) => self.match_set(
                offset,
                ExpectedSet::Range {
                    low: *low,
                    high: *high,
                },
                |unit| *low <= unit && unit <= *high,
            ),
            Operation::Sequence(items) => {
                let mut cursor = offset;
                for item in items {
                    cursor = self.matched(item, cursor)?;
                }
                Some(cursor)
            }
            Operation::Alternative(_) => None,
        }
    }

    fn match_set(
        &mut self,
        offset: usize,
        expected: ExpectedSet,
        contains: impl FnOnce(u16) -> bool,
    ) -> Option<usize> {
        let actual = self.unit(offset);
        if actual.is_some_and(contains) {
            return Some(offset + 1);
        }
        if self.observe_failure {
            self.failure = Some(TerminalFailure {
                utf16_offset: offset,
                expected: None,
                expected_set: Some(expected),
                expected_eof: false,
                early_exit: false,
                actual,
            });
        }
        None
    }
}
/// Determine the one admitted terminal at a source position, never a fallback
/// among complete recognitions. The compiler proves disjoint FIRST sets.
pub(super) fn selected<'a>(
    terminals: &'a BTreeMap<String, Terminal>,
    source: &str,
) -> Option<(&'a String, &'a Terminal)> {
    terminals
        .iter()
        .find(|(_, terminal)| !terminal.fragment && terminal.starts(source))
}

#[cfg(test)]
mod source_projection_budget_tests {
    use super::*;

    #[test]
    fn universal_until_delimiter_without_required_suffix_is_unreachable() {
        let profile = super::super::Profile::NativeV82;
        let mut delimiter = expression(Operation::UntilOperand {
            operand: Box::new(expression(Operation::Wildcard)),
            decision: None,
        });
        let mut work = 32;
        analyze(
            &mut delimiter,
            &mut work,
            profile,
            &BTreeMap::new(),
            NegationCalls::Scoped(&BTreeSet::new()),
        )
        .unwrap();
        assert_eq!(
            contextual_decisions(&mut delimiter, Vec::new(), None, &mut work, profile, None)
                .unwrap_err(),
            "Terminal Until delimiter makes the scan loop unreachable"
        );
    }

    #[test]
    fn projection_budget_exact_and_one_short_cover_every_retained_operand_node() {
        // Exact shape of the clean source operand !('ab'|'x'): transparent
        // group, alternative, multi-unit keyword and singleton keyword.
        let operand = expression(Operation::Sequence(vec![expression(
            Operation::Alternative(vec![
                expression(Operation::Literal(vec![97, 98])),
                expression(Operation::Literal(vec![120])),
            ]),
        )]));
        let terminals = BTreeMap::new();
        let mut exact = 4;
        let result =
            projected_negation_domain(&operand, &mut exact, &terminals, NegationCalls::Legacy)
                .unwrap();
        assert_eq!(exact, 0);
        assert_eq!(result.excluded, vec![(120, 120)]);
        assert!(result.multi_keyword);
        let mut short = 3;
        let error =
            projected_negation_domain(&operand, &mut short, &terminals, NegationCalls::Legacy)
                .err()
                .unwrap();
        assert_eq!(error, "Grammar prediction budget exceeded");
        assert_eq!(short, 0);
    }

    #[test]
    fn empty_exclusion_prefix_cannot_skip_unsupported_suffix_or_general_sequence() {
        let terminals = BTreeMap::new();
        let first = expression(Operation::Literal(vec![97, 98]));
        let alternative = expression(Operation::Alternative(vec![
            first.clone(),
            expression(Operation::Eof),
        ]));
        let error =
            projected_negation_domain(&alternative, &mut 10, &terminals, NegationCalls::Legacy)
                .err()
                .unwrap();
        assert_eq!(error, "Terminal negation cannot contain EOF");
        let sequence = expression(Operation::Sequence(vec![
            first,
            expression(Operation::Literal(vec![120])),
        ]));
        let error =
            projected_negation_domain(&sequence, &mut 10, &terminals, NegationCalls::Legacy)
                .err()
                .unwrap();
        assert!(error.contains("General multi-element"));
    }

    fn fragment(name: &str, body: Expression) -> Terminal {
        Terminal {
            override_declared: false,
            fragment: true,
            datatype: crate::grammar::Datatype::EString,
            nominal_return: None,
            enumeration: None,
            identity: format!("audit.Projection::{name}"),
            start: 0,
            end: 0,
            body,
        }
    }

    #[test]
    fn literal_only_call_chain_has_exact_and_one_short_retained_node_budgets() {
        // Synthetic private layout/control fixture; actual source and callee
        // identities are independently checked by the full-source consumers.
        let literal = expression(Operation::Literal(vec![97, 98]));
        let inner = expression(Operation::Call {
            name: "INNER".into(),
            body: Some(Box::new(literal.clone())),
        });
        let outer = expression(Operation::Call {
            name: "PAIR".into(),
            body: Some(Box::new(inner.clone())),
        });
        let terminals = BTreeMap::from([
            ("INNER".into(), fragment("INNER", literal)),
            ("PAIR".into(), fragment("PAIR", inner)),
        ]);
        let mut exact = 3;
        let result =
            projected_negation_domain(&outer, &mut exact, &terminals, NegationCalls::Legacy)
                .unwrap();
        assert_eq!(exact, 0);
        assert!(result.excluded.is_empty());
        assert!(result.multi_keyword && result.literal_chain);
        let mut short = 2;
        let error =
            projected_negation_domain(&outer, &mut short, &terminals, NegationCalls::Legacy)
                .err()
                .unwrap();
        assert_eq!(short, 0);
        assert_eq!(error, "Grammar prediction budget exceeded");
    }

    #[test]
    fn nested_complement_visits_full_original_operand_at_exact_and_short_budget() {
        let grouped = expression(Operation::Sequence(vec![expression(
            Operation::Alternative(vec![
                expression(Operation::Literal(vec![97, 98])),
                expression(Operation::Literal(vec![120])),
            ]),
        )]));
        let inner = expression(Operation::Negated {
            operand: Box::new(grouped),
            // Deliberately stale derived data: the whole-tree projector must
            // derive this domain from the retained operand, not this cache.
            excluded: vec![(97, 97)],
        });
        let terminals = BTreeMap::new();
        let mut exact = 5;
        let result =
            projected_negation_domain(&inner, &mut exact, &terminals, NegationCalls::Legacy)
                .unwrap();
        assert_eq!(exact, 0);
        assert_eq!(result.excluded, vec![(0, 119), (121, u16::MAX)]);
        assert!(result.multi_keyword);
        assert!(!result.literal_chain);
        let mut short = 4;
        let error =
            projected_negation_domain(&inner, &mut short, &terminals, NegationCalls::Legacy)
                .err()
                .unwrap();
        assert_eq!(short, 0);
        assert_eq!(error, "Grammar prediction budget exceeded");
    }
}
