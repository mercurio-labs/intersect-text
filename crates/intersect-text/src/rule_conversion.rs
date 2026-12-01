//! Shared language-package execution of explicit scalar rule policy.
use crate::{
    draft::StringRuleConversion,
    grammar::{Datatype, Grammar, Profile, StandardDatatypeConverter},
    package::Package,
};
pub use intersect_model::definitions::rule_conversion::RuleConversion;
use intersect_model::definitions::scalars::Builtin;
use intersect_model::{
    core::query::QueryBudget,
    definitions::{
        bundle::SourceSpan, conversion::ConversionRegistry, datatypes::Datatype as ModelDatatype,
        resources::DeclarationId,
    },
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Host opt-in to Xtext's defaults for effective `ID`, `STRING`, and `INT`
/// rules with serializable opaque returns. The language registry
/// remains responsible for the datatype domain and its lexical representation.
pub struct XtextOpaqueDefaults<'a, 'providers> {
    grammar_name: &'a str,
    registry: &'a ConversionRegistry<'providers>,
    bindings: BTreeMap<&'a str, OpaqueDefault<'a>>,
}

struct OpaqueDefault<'a> {
    source: &'a SourceSpan,
    declaration: &'a DeclarationId,
    unapplied: Option<&'a ModelDatatype>,
    converter: StandardDatatypeConverter,
}

impl<'a, 'providers> XtextOpaqueDefaults<'a, 'providers> {
    /// Select the default converters for this package's exact declarations.
    /// Missing datatype providers are reported when a selected rule is used.
    pub fn new(
        package: &'a Package,
        registry: &'a ConversionRegistry<'providers>,
    ) -> Result<Self, String> {
        let grammar = package
            .grammar
            .as_ref()
            .filter(|grammar| grammar.profile == Profile::NativeV82)
            .ok_or("Opaque Xtext defaults require a NativeV82 grammar")?;
        let parser_bindings = grammar.rules.iter().filter_map(|(name, rule)| {
            let converter = rule
                .specialized_converter
                .or_else(|| StandardDatatypeConverter::for_rule_name(name))?;
            Some((name, rule.nominal_return.as_ref()?, converter))
        });
        let terminal_bindings = grammar.terminals.iter().filter_map(|(name, terminal)| {
            let converter = StandardDatatypeConverter::for_terminal_name(name)?;
            Some((name, terminal.nominal_return.as_ref()?, converter))
        });
        let mut bindings = BTreeMap::new();
        for (name, declaration, converter) in parser_bindings.chain(terminal_bindings) {
            let mut datatypes = package.schema.datatypes.values().filter(|datatype| {
                datatype.declaration() == declaration
                    && datatype.serializable()
                    && datatype.codec().is_err()
            });
            let Some(first) = datatypes.next() else {
                continue;
            };
            let unapplied = std::iter::once(first)
                .chain(datatypes)
                .find(|datatype| datatype.application().is_none());
            let source = grammar
                .declaration_sources
                .get(name)
                .ok_or("Opaque Xtext default requires a retained rule declaration")?;
            bindings.insert(
                name.as_str(),
                OpaqueDefault {
                    source,
                    declaration,
                    unapplied,
                    converter,
                },
            );
        }
        Ok(Self {
            grammar_name: &grammar.name,
            registry,
            bindings,
        })
    }
}

impl StringRuleConversion for XtextOpaqueDefaults<'_, '_> {
    fn supports(&self, _: &Grammar, _: &str) -> bool {
        false
    }

    fn convert(
        &self,
        _: &Grammar,
        _: &str,
        _: &str,
        _: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn nominal_rule_spelling(
        &self,
        grammar: &Grammar,
        rule: &str,
        datatype: &DeclarationId,
        spelling: &str,
        budget: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        let Some(unapplied) = self
            .bindings
            .get(rule)
            .and_then(|binding| binding.unapplied)
            .filter(|unapplied| unapplied.declaration() == datatype)
        else {
            return Ok(None);
        };
        self.nominal_spelling_for_type(grammar, rule, unapplied, spelling, budget)
    }

    fn nominal_spelling_for_type(
        &self,
        grammar: &Grammar,
        rule: &str,
        datatype: &ModelDatatype,
        spelling: &str,
        budget: &mut QueryBudget,
    ) -> Result<Option<String>, String> {
        if grammar.name != self.grammar_name || grammar.profile != Profile::NativeV82 {
            return Ok(None);
        }
        let Some(binding) = self.bindings.get(rule) else {
            return Ok(None);
        };
        if grammar.declaration_sources.get(rule) != Some(binding.source)
            || datatype.declaration() != binding.declaration
            || !datatype.serializable()
            || datatype.codec().is_ok()
        {
            return Ok(None);
        }
        budget.charge_many(spelling.len().div_ceil(256).max(1))?;
        if spelling.is_empty() {
            let return_type = match binding.converter {
                StandardDatatypeConverter::Integer => Datatype::EInt,
                _ => Datatype::EString,
            };
            binding.converter.convert_empty(Some(return_type))?;
            return Ok(None);
        }
        let value = match binding.converter {
            StandardDatatypeConverter::Integer => binding
                .converter
                .convert(Some(Datatype::EInt), spelling)
                .map_err(|_| format!("For input string: \"{spelling}\""))?,
            converter => converter.convert(Some(Datatype::EString), spelling)?,
        };
        self.registry.require_datatype(datatype)?;
        if let Some(application) = datatype.application() {
            let bound = self.registry.applied().bind(application, value)?;
            self.registry.applied().format(&bound).map(Some)
        } else {
            let bound = self.registry.bind(datatype.declaration(), value)?;
            self.registry.format(&bound).map(Some)
        }
    }
}

/// Validate actual grammar identities and the language-owned keyword-Boolean policy.
pub fn validate(grammar: Option<&Grammar>, bindings: &[RuleConversion]) -> Result<(), String> {
    if bindings.is_empty() {
        return Ok(());
    }
    let grammar = grammar.ok_or("Rule conversions require a text grammar")?;
    if !grammar.profile.has_rule_conversions() {
        return Err("Rule conversions require NativeV8".into());
    }
    if bindings.len() > grammar.rules.len() {
        return Err("Too many rule conversion bindings".into());
    }
    let mut seen = BTreeSet::new();
    for binding in bindings {
        if !seen.insert(&binding.rule) {
            return Err("Duplicate rule converter binding".into());
        }
        if binding.context != grammar.name
            || grammar.declaration_sources.get(&binding.rule) != Some(&binding.declaration)
        {
            return Err("Rule converter source/context identity mismatch".into());
        }
        if grammar.rules.get(&binding.rule).and_then(|r| r.datatype) != Some(Datatype::EBoolean)
            || binding.datatype != "http://www.eclipse.org/emf/2002/Ecore#//EBoolean"
        {
            return Err("Rule converter return type mismatch".into());
        }
        if binding.provider.name != "intersect.xtext.keyword-boolean"
            || binding.provider.version != "1"
        {
            return Err("Unsupported rule conversion provider".into());
        }
        if binding.keywords.is_empty()
            || binding.keywords.len() > 128
            || binding.keywords.keys().any(|s| s.is_empty())
        {
            return Err("Keyword Boolean conversion requires 1..128 nonempty spellings".into());
        }
    }
    Ok(())
}

/// The default Xtext converter is bound to both the ordinary and retained ID.
pub(crate) fn uses_default_id(profile: Profile, terminal: &str) -> bool {
    profile == Profile::NativeV82
        && matches!(terminal, "ID" | "@org.eclipse.xtext.common.Terminals::ID")
}

/// Default Xtext STRING conversion. Lossless decoding is shared with syntax
/// import; the model's current scalar-string boundary is enforced explicitly.
pub(crate) fn string(spelling: &str) -> Result<String, String> {
    let value = crate::grammar::syntax::decode_string_literal(spelling)?;
    scalar_string(value)
}

pub(crate) fn recovering_string(
    units: impl Iterator<Item = u16> + Clone,
    reference: bool,
) -> Result<(Value, Option<String>), String> {
    let (value, issue) = crate::grammar::syntax::decode_string_token(units)?;
    let value = match value.to_scalar_string() {
        Ok(text) => Ok(Value::String(text)),
        Err(_) => string_unit_wire(&value.0, reference),
    }?;
    Ok((value, issue))
}

pub(crate) fn isolated_string_wire(units: &[u16]) -> Result<Value, String> {
    string_unit_wire(units, false)
}

fn string_unit_wire(units: &[u16], reference: bool) -> Result<Value, String> {
    let wire = serde_json::json!({"kind": "utf16_string", "units": units});
    // The reference key is consumed by a linker, independently of the
    // values admitted for storage in an EString attribute.
    if reference {
        return Ok(wire);
    }
    Builtin::EString.validate(&wire).map(|()| wire).map_err(|_| {
        "STRING contains an unpaired UTF-16 surrogate unsupported by the model string representation".into()
    })
}

pub(crate) fn unquoted_string_units(
    units: &[u16],
    converter: Option<StandardDatatypeConverter>,
    reference: bool,
) -> Result<Value, String> {
    match converter {
        None => string_unit_wire(units, reference),
        Some(StandardDatatypeConverter::Identifier) => string_unit_wire(
            units.strip_prefix(&[u16::from(b'^')]).unwrap_or(units),
            reference,
        ),
        Some(_) => Err("String converter requires Unicode scalar spelling".into()),
    }
}

fn scalar_string(value: crate::grammar::syntax::SyntaxString) -> Result<String, String> {
    value.to_scalar_string().map_err(|_| {
        "STRING contains an unpaired UTF-16 surrogate unsupported by the model string representation".into()
    })
}

pub(crate) fn integer_reference_spelling(spelling: &str) -> Result<Value, String> {
    Builtin::EInt
        .parse(spelling)
        .map(|value| Value::String(value.to_string()))
}

pub(crate) fn parse_default_integer(spelling: &str) -> Result<Value, String> {
    Builtin::EInt
        .parse(spelling)
        .map_err(|_| format!("For input string: \"{spelling}\""))
}

const ENUMERATOR_ERROR_PREFIX: &str = "The value '";
const ENUMERATOR_ERROR_SUFFIX: &str = "' is not a valid enumerator of '";

pub(crate) fn invalid_enumerator(name: &str, spelling: &str) -> String {
    format!("{ENUMERATOR_ERROR_PREFIX}{spelling}{ENUMERATOR_ERROR_SUFFIX}{name}'")
}

pub(crate) fn invalid_enumerator_units<'a>(
    name: &'a str,
    spelling: &'a [u16],
) -> impl Iterator<Item = u16> + Clone + 'a {
    ENUMERATOR_ERROR_PREFIX
        .encode_utf16()
        .chain(spelling.iter().copied())
        .chain(ENUMERATOR_ERROR_SUFFIX.encode_utf16())
        .chain(name.encode_utf16())
        .chain(std::iter::once(u16::from(b'\'')))
}

pub(crate) fn nominal_scalar_return(
    datatype: &intersect_model::definitions::datatypes::Datatype,
) -> Option<Datatype> {
    datatype.codec().ok().map(|codec| match codec {
        Builtin::EString => Datatype::EString,
        _ => Datatype::Builtin(codec),
    })
}

/// Paired primitive and nullable codecs share the same present-value domain.
/// Assignment compatibility does not replace the rule or feature declaration.
pub(crate) fn builtin_assignment_matches(profile: Profile, target: &str, source: Builtin) -> bool {
    Builtin::named(target).is_some_and(|target| scalar_assignment_matches(profile, target, source))
}

pub(crate) fn scalar_assignment_matches(
    profile: Profile,
    target: Builtin,
    source: Builtin,
) -> bool {
    let present_type = |codec| match codec {
        Builtin::EBooleanObject => Builtin::EBoolean,
        Builtin::ECharacterObject => Builtin::EChar,
        Builtin::EByteObject => Builtin::EByte,
        Builtin::EShortObject => Builtin::EShort,
        Builtin::EIntegerObject => Builtin::EInt,
        Builtin::ELongObject => Builtin::ELong,
        Builtin::EFloatObject => Builtin::EFloat,
        Builtin::EDoubleObject => Builtin::EDouble,
        _ => codec,
    };
    target == source
        || (profile == Profile::NativeV82 && present_type(target) == present_type(source))
}

impl StandardDatatypeConverter {
    pub(crate) fn for_terminal_name(symbol: &str) -> Option<Self> {
        Self::for_rule_name(
            symbol
                .strip_prefix("@org.eclipse.xtext.common.Terminals::")
                .unwrap_or(symbol),
        )
    }

    pub(crate) fn for_rule_name(symbol: &str) -> Option<Self> {
        // A shadowed ancestor has its own symbol and uses the declared
        // datatype conversion. An unshadowed call uses the effective name.
        match symbol {
            "ID" => Some(Self::Identifier),
            "STRING" => Some(Self::QuotedString),
            "INT" => Some(Self::Integer),
            _ => None,
        }
    }

    pub(crate) fn check_return(self, datatype: Option<Datatype>) -> Result<(), String> {
        match self {
            Self::Identifier if datatype == Some(Datatype::EString) => Ok(()),
            Self::Identifier => Err("ID conversion requires an EString return".into()),
            Self::QuotedString if datatype == Some(Datatype::EString) => Ok(()),
            Self::QuotedString => Err("STRING conversion requires an EString return".into()),
            Self::Integer => match datatype {
                Some(
                    Datatype::EInt | Datatype::Builtin(Builtin::EInt | Builtin::EIntegerObject),
                ) => Ok(()),
                _ => Err("INT conversion requires an integer return".into()),
            },
        }
    }

    pub(crate) fn convert(self, datatype: Option<Datatype>, text: &str) -> Result<Value, String> {
        self.check_return(datatype)?;
        match self {
            Self::Identifier => Ok(Value::String(
                text.strip_prefix('^').unwrap_or(text).to_owned(),
            )),
            Self::QuotedString => string(text).map(Value::String),
            Self::Integer => Builtin::EInt.parse(text),
        }
    }

    pub(crate) fn convert_empty(self, datatype: Option<Datatype>) -> Result<(), String> {
        self.check_return(datatype)?;
        match self {
            Self::Identifier | Self::QuotedString => Ok(()),
            Self::Integer => Err("Couldn't convert empty string to an int value.".into()),
        }
    }
}

pub(crate) fn boolean_definition(
    package: crate::package::TextPackageView<'_>,
    rule: &str,
    spelling: &str,
) -> Result<Value, String> {
    boolean_with_bindings(
        package.grammar,
        &package.semantics.rule_conversions,
        rule,
        spelling,
        true,
    )
}
fn boolean_with_bindings(
    grammar: Option<&crate::grammar::Grammar>,
    bindings: &[RuleConversion],
    rule: &str,
    spelling: &str,
    allow_builtin: bool,
) -> Result<Value, String> {
    validate(grammar, bindings)?;
    if let Some(binding) = bindings.iter().find(|b| b.rule == rule) {
        return binding
            .keywords
            .get(spelling)
            .copied()
            .map(Value::Bool)
            .ok_or_else(|| format!("Unsupported spelling for Boolean rule {rule}"));
    }
    if allow_builtin {
        Builtin::EBoolean.parse(spelling)
    } else {
        Err(format!(
            "Missing explicit draft Boolean rule conversion: {rule}"
        ))
    }
}

pub(crate) fn bound_boolean(
    grammar: Option<&crate::grammar::Grammar>,
    bindings: &[RuleConversion],
    rule: &str,
    spelling: &str,
    budget: &mut intersect_model::core::query::QueryBudget,
) -> Result<Value, String> {
    // Same binding/key/provider precharges as the existing Package path.
    // The caller has separately charged the capability accessor first.
    for binding in bindings {
        budget.charge()?;
        for _ in binding.keywords.keys() {
            budget.charge()?;
        }
    }
    budget.charge()?;
    boolean_with_bindings(grammar, bindings, rule, spelling, false)
}
