//! Grammar/definition-derived defaults. Domain conversion and inverse scoping
//! remain explicit extension points; defaults never invent language names.
use super::{TerminalSpelling, *};
use crate::grammar::{Profile, StandardDatatypeConverter};
use intersect_model::definitions::{
    datatypes::borrowed_value_with_work, enums::EnumValue, scalars::Builtin,
};
use std::fmt::Write;

pub fn default_spelling(
    package: &crate::package::Package,
    spelling: TerminalSpelling<'_>,
) -> Result<String, String> {
    default_spelling_with_conversions(package, spelling, None)
}

pub(crate) fn default_spelling_with_conversions(
    package: &crate::package::Package,
    spelling: TerminalSpelling<'_>,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<String, String> {
    default_spelling_choices(package, spelling, conversions)?
        .scalar
        .ok_or_else(|| "Enum keyword spelling contains isolated UTF-16 units".into())
}

pub(super) fn default_spelling_choices(
    package: &crate::package::Package,
    spelling: TerminalSpelling<'_>,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<SpellingChoices, String> {
    let grammar = package
        .grammar
        .as_ref()
        .ok_or("Spelling requires a grammar")?;
    let value = if let Some(target) = spelling.target {
        if package.semantics.scope != "unique_names" {
            return Err("This scope requires an explicit inverse reference spelling policy".into());
        }
        target
            .values
            .get("name")
            .ok_or("Unique-name reference target has no name")?
    } else {
        spelling.value
    };
    if let Some(rule) = grammar.rules.get(spelling.terminal) {
        if rule.is_enum_declaration() {
            let enumeration: EnumValue = serde_json::from_value(value.clone())
                .map_err(|e| format!("Invalid enum serialization value: {e}"))?;
            let scalar = rule
                .enum_literals
                .iter()
                .find(|(_, value)| **value == enumeration)
                .map(|(text, _)| text.clone());
            let units: Vec<_> = rule
                .enum_unit_literals
                .iter()
                .filter(|(_, value)| *value == enumeration)
                .map(|(units, _)| units.clone())
                .collect();
            if scalar.is_none() && units.is_empty() {
                return Err("Enum value is absent from the selected grammar rule".into());
            }
            return Ok(SpellingChoices { scalar, units });
        }
        if let Some(binding) = package
            .semantics
            .rule_conversions
            .iter()
            .find(|b| b.rule == spelling.terminal)
        {
            return binding
                .keywords
                .iter()
                .find(|(_, v)| Some(**v) == value.as_bool())
                .map(|(text, _)| text.clone())
                .map(SpellingChoices::scalar)
                .ok_or_else(|| "No inverse Boolean rule spelling".into());
        }
    }
    scalar_spelling(package, grammar, spelling, value, conversions).map(SpellingChoices::scalar)
}

fn scalar_spelling(
    package: &crate::package::Package,
    grammar: &Grammar,
    spelling: TerminalSpelling<'_>,
    value: &Value,
    conversions: Option<&intersect_model::definitions::conversion::ConversionRegistry<'_>>,
) -> Result<String, String> {
    let field = package
        .schema
        .effective_feature(&spelling.owner.class, spelling.feature)?
        .feature;
    if grammar.profile == Profile::NativeV82
        && (value["kind"] == "utf16_string" || value["value"]["kind"] == "utf16_string")
        && let Some(StandardDatatypeConverter::QuotedString) =
            match grammar.rules.get(spelling.terminal) {
                Some(rule) => rule
                    .specialized_converter
                    .or_else(|| StandardDatatypeConverter::for_rule_name(spelling.terminal)),
                None => StandardDatatypeConverter::for_terminal_name(spelling.terminal),
            }
    {
        let string_field = match spelling.target {
            Some(target) => {
                package
                    .schema
                    .effective_feature(&target.class, "name")?
                    .feature
            }
            None => field,
        };
        if let Some(datatype) = package.schema.datatypes.get(&string_field.target) {
            if datatype.serializable() && datatype.codec() == Ok(Builtin::EString) {
                let value = borrowed_value_with_work(value, &|_| Ok(()))?;
                return quote_exact_string(datatype.validate_borrowed_value(&value)?);
            }
        } else if Builtin::named(&string_field.target) == Some(Builtin::EString) {
            return quote_exact_string(value);
        }
    }
    if !field.reference
        && let Some(enumeration) = package.schema.enumerations.get(&field.target)
    {
        let value = serde_json::from_value(value.clone())
            .map_err(|e| format!("Invalid enum value: {e}"))?;
        return enumeration.format(&value).map(str::to_owned);
    }
    let raw = if !field.reference
        && let Some(datatype) = package.schema.datatypes.get(&field.target)
    {
        datatype.format_json(value, conversions)?
    } else {
        match value {
            Value::String(text) => text.clone(),
            Value::Number(_) | Value::Bool(_) => value.to_string(),
            _ => Builtin::named(&field.target)
                .ok_or("Structured value requires a serialization codec")?
                .format(value)?
                .ok_or("Null values have no terminal spelling")?,
        }
    };
    if spelling.terminal == "STRING" {
        return quote(&raw);
    }
    if (spelling.terminal == "ID"
        || crate::rule_conversion::uses_default_id(grammar.profile, spelling.terminal))
        && keyword(grammar, &raw)
    {
        return Ok(format!("^{raw}"));
    }
    if let Some(terminal) = grammar.terminals.get(spelling.terminal) {
        if terminal.match_len(&raw).is_ok_and(|n| n == raw.len()) && !raw.is_empty() {
            return Ok(raw);
        }
        let quoted = quote(&raw)?;
        if terminal.match_len(&quoted).is_ok_and(|n| n == quoted.len()) {
            return Ok(quoted);
        }
        return Err(format!(
            "Value has no default spelling for terminal {}",
            spelling.terminal
        ));
    }
    Ok(raw)
}

fn quote(text: &str) -> Result<String, String> {
    serde_json::to_string(text).map_err(|e| e.to_string())
}

fn quote_exact_string(value: &Value) -> Result<String, String> {
    Builtin::EString.validate(value)?;
    let units = value["units"]
        .as_array()
        .ok_or("Invalid exact EString units")?;
    let units = units
        .iter()
        .filter_map(|unit| u16::try_from(unit.as_u64()?).ok());
    let mut spelling = String::from("\"");
    let mut scalars = String::new();
    for unit in char::decode_utf16(units) {
        match unit {
            Ok(character) => scalars.push(character),
            Err(unit) => {
                let segment = quote(&scalars)?;
                spelling.push_str(&segment[1..segment.len() - 1]);
                scalars.clear();
                write!(spelling, "\\u{:04x}", unit.unpaired_surrogate())
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    let segment = quote(&scalars)?;
    spelling.push_str(&segment[1..]);
    Ok(spelling)
}

fn keyword(grammar: &Grammar, text: &str) -> bool {
    fn contains(expr: &Expr, text: &str) -> bool {
        match &expr.kind {
            Kind::Literal(value) | Kind::KeywordReference { text: value, .. } => value == text,
            Kind::Sequence(items) | Kind::Alternative(items) => {
                items.iter().any(|e| contains(e, text))
            }
            Kind::Assign { value, .. }
            | Kind::BooleanAssign { value, .. }
            | Kind::SyntacticPredicate(value) => contains(value, text),
            _ => false,
        }
    }
    grammar.rules.values().any(|r| contains(&r.body, text))
}
