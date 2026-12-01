//! Non-fatal diagnostics over retained NativeV82 rule declarations.
use super::EntryDeclarations;
use crate::grammar::qualified_grammar_matches;
use crate::grammar::syntax::{Element, ElementKind, Located, RuleKind, Syntax};
use crate::package::Package;
use intersect_model::definitions::bundle::{SourceId, SourceSpan};
use serde::{Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const DEPRECATED_RULE: &str = "org.eclipse.xtext.grammar.UsageOfDeprecatedRule";
const DISCOURAGED_RULE_NAME: &str = "org.eclipse.xtext.grammar.DiscouragedName";
const DUPLICATE_ENUM_LITERAL: &str = "org.eclipse.xtext.grammar.DuplicateEnumLiteral";
const ENTRY_WITHOUT_OBJECT: &str = "ValidEntryRuleInspector.noInstantiation";
const EXPLICIT_OVERRIDE_MISSING: &str = "org.eclipse.xtext.grammar.ExplicitOverrideMissing";
const INVALID_METAMODEL_NAME: &str = "org.eclipse.xtext.grammar.InvalidMetaModelName";
const INVALID_TERMINAL_RULE_NAME: &str = "org.eclipse.xtext.grammar.InvalidTerminalRuleName";
const RULE_WITHOUT_OBJECT: &str = "RuleWithoutInstantiationInspector.noInstantiation";
const SPACES_IN_KEYWORD: &str = "org.eclipse.xtext.grammar.SpacesInKeyword";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GrammarWarning {
    /// An empty string represents a warning issued without an issue code.
    #[serde(serialize_with = "serialize_issue_code")]
    pub code: &'static str,
    pub span: SourceSpan,
    pub message: String,
}

impl GrammarWarning {
    pub fn issue_code(&self) -> Option<&'static str> {
        optional_issue_code(self.code)
    }
}

fn optional_issue_code(code: &str) -> Option<&str> {
    (!code.is_empty()).then_some(code)
}

fn serialize_issue_code<S: Serializer>(code: &&str, serializer: S) -> Result<S::Ok, S::Error> {
    optional_issue_code(code).serialize(serializer)
}

fn warning<T>(
    source: &SourceId,
    site: &Located<T>,
    code: &'static str,
    message: impl Into<String>,
) -> GrammarWarning {
    GrammarWarning {
        code,
        span: SourceSpan {
            source: source.clone(),
            start: site.start,
            end: site.end,
        },
        message: message.into(),
    }
}

pub(super) fn collect(
    declarations: &EntryDeclarations,
    package: &Package,
    output: &mut Vec<GrammarWarning>,
) {
    for syntax in &declarations.authored {
        namespace_warnings(syntax, output);
        metamodel_name_warnings(syntax, output);
        rule_name_warnings(syntax, output);
        generated_enum_aliases(declarations, syntax, package, output);
        spaces_in_keywords(syntax, output);
    }
    rule_instantiation(declarations, package, output);
    rule_annotation_warnings(&declarations.authored, output);
    output.sort_by(|left, right| {
        (&left.span.source, left.span.start).cmp(&(&right.span.source, right.span.start))
    });
}

fn namespace_warnings(syntax: &Syntax, output: &mut Vec<GrammarWarning>) {
    let Some((namespace, _)) = syntax.name.value.rsplit_once('.') else {
        return;
    };
    for _ in namespace
        .split('.')
        .filter(|segment| segment.starts_with(char::is_uppercase))
    {
        output.push(warning(
            &syntax.source,
            &syntax.name,
            "",
            "Namespace elements should start with a lower case letter.",
        ));
    }
}

fn metamodel_name_warnings(syntax: &Syntax, output: &mut Vec<GrammarWarning>) {
    for name in syntax
        .metamodels
        .iter()
        .filter_map(|metamodel| metamodel.value.generated_name.as_ref())
        .filter(|name| name.value.starts_with(char::is_uppercase))
    {
        output.push(warning(
            &syntax.source,
            name,
            INVALID_METAMODEL_NAME,
            "Metamodel names should start with a lower case letter.",
        ));
    }
}

fn rule_name_warnings(syntax: &Syntax, output: &mut Vec<GrammarWarning>) {
    for rule in &syntax.rules {
        let name = &rule.value.name;
        if matches!(
            rule.value.kind,
            RuleKind::Terminal | RuleKind::TerminalFragment
        ) && name.value.bytes().any(|byte| byte.is_ascii_lowercase())
        {
            output.push(warning(
                &syntax.source,
                name,
                INVALID_TERMINAL_RULE_NAME,
                "TerminalRule must be written in uppercase.",
            ));
        }
        if name.value == "super" {
            output.push(warning(
                &syntax.source,
                name,
                DISCOURAGED_RULE_NAME,
                "Discouraged rule name 'super'",
            ));
        }
    }
}

fn spaces_in_keywords(syntax: &Syntax, output: &mut Vec<GrammarWarning>) {
    let mut pending = Vec::new();
    for rule in &syntax.rules {
        if !matches!(rule.value.kind, RuleKind::Parser | RuleKind::Fragment) {
            continue;
        }
        pending.push(&rule.value.body);
        while let Some(element) = pending.pop() {
            if let ElementKind::Keyword(spelling) = &element.value
                && spelling
                    .0
                    .iter()
                    .any(|&unit| unit == u16::from(b' ') || unit == u16::from(b'\t'))
            {
                output.push(warning(
                    &syntax.source,
                    element,
                    SPACES_IN_KEYWORD,
                    "A keyword should not contain spaces.",
                ));
            }
            pending.extend(element.children());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum InstantiationEffect {
    ConsumesWithoutObject,
    // For example, an optional assignment can leave the input and model empty.
    Valid,
    CreatesObject,
}

fn instantiation_effect(
    element: &Element,
    optional: bool,
    object_call: &impl Fn(&str) -> Option<bool>,
) -> Option<InstantiationEffect> {
    use InstantiationEffect::*;
    let effect = match &element.value {
        ElementKind::Sequence(elements)
        | ElementKind::Unordered(elements)
        | ElementKind::Guard { elements, .. } => {
            elements.iter().try_fold(Valid, |effect, item| {
                let item = instantiation_effect(item, false, object_call)?;
                Some(if effect == CreatesObject || item == CreatesObject {
                    CreatesObject
                } else {
                    effect.min(item)
                })
            })?
        }
        ElementKind::Alternatives(elements) => {
            elements.iter().try_fold(CreatesObject, |effect, item| {
                Some(effect.min(instantiation_effect(item, false, object_call)?))
            })?
        }
        ElementKind::Group(inner) | ElementKind::Predicate { element: inner, .. } => {
            return instantiation_effect(inner, optional, object_call);
        }
        ElementKind::Cardinality { element, operator } => {
            return instantiation_effect(
                element,
                optional || matches!(operator, '?' | '*'),
                object_call,
            );
        }
        ElementKind::Action { .. } => return Some(CreatesObject),
        ElementKind::Assignment { .. } => CreatesObject,
        ElementKind::Call { rule, .. } => {
            return Some(if !optional && object_call(&rule.value)? {
                CreatesObject
            } else {
                ConsumesWithoutObject
            });
        }
        _ => ConsumesWithoutObject,
    };
    Some(if optional && effect == CreatesObject {
        Valid
    } else {
        effect
    })
}

fn compiled_rule<'a>(
    grammar: &'a crate::grammar::Grammar,
    declarations: &EntryDeclarations,
    syntax: &Syntax,
    name: &str,
) -> Option<&'a crate::grammar::Rule> {
    let symbol = format!("@{}::{name}", syntax.name.value);
    grammar.rules.get(&symbol).or_else(|| {
        // The entry catalog retains the effective authored declaration even
        // when parameter lowering gives its compiled rule a generated source.
        declarations
            .by_symbol
            .get(name)
            .filter(|(_, span)| span.source == syntax.source)
            .and_then(|_| grammar.rules.get(name))
    })
}

fn rule_instantiation(
    declarations: &EntryDeclarations,
    package: &Package,
    output: &mut Vec<GrammarWarning>,
) {
    let Some(grammar) = package.grammar.as_ref() else {
        return;
    };
    let returns_object = |syntax: &Syntax, name: &str| {
        compiled_rule(grammar, declarations, syntax, name)
            // The composer checks that overrides preserve whether a rule
            // returns an object. An uncalled ancestor may have no own program.
            .or_else(|| grammar.rules.get(name))
            .map(|rule| rule.datatype.is_none())
            .or_else(|| grammar.terminals.contains_key(name).then_some(false))
    };
    let sources = &declarations.authored;
    let rules: Vec<BTreeMap<_, _>> = sources
        .iter()
        .map(|syntax| {
            syntax
                .rules
                .iter()
                .map(|rule| (rule.value.name.value.as_str(), rule.value.kind))
                .collect()
        })
        .collect();
    for (index, syntax) in sources.iter().enumerate() {
        for (position, rule) in syntax.rules.iter().enumerate() {
            if rule.value.kind != RuleKind::Parser {
                continue;
            }
            let name = &rule.value.name;
            if returns_object(syntax, &name.value) != Some(true) {
                continue;
            }
            let object_call = |call: &str| {
                let (qualifier, local) = call.rsplit_once("::").unwrap_or(("", call));
                let implicit_super = call == "super"
                    && !rules[..=index]
                        .iter()
                        .any(|scope| scope.contains_key("super"));
                let local = if implicit_super {
                    name.value.as_str()
                } else {
                    local
                };
                let declared = (0..=index)
                    .rev()
                    .filter(|&owner| {
                        if qualifier == "super" || implicit_super {
                            owner < index
                        } else {
                            qualifier.is_empty()
                                || qualified_grammar_matches(qualifier, &sources[owner].name.value)
                        }
                    })
                    .find_map(|owner| rules[owner].get(local).map(|kind| (owner, kind)));
                match declared {
                    Some((owner, RuleKind::Parser | RuleKind::Fragment)) => {
                        returns_object(&sources[owner], local)
                    }
                    Some(_) => Some(false),
                    None => grammar.is_terminal_call(call).then_some(false),
                }
            };
            let Some(effect) = instantiation_effect(&rule.value.body, false, &object_call) else {
                continue;
            };
            let ty = rule.value.return_type.as_ref().unwrap_or(name);
            let (code, problem) = match (position, effect) {
                (0, InstantiationEffect::ConsumesWithoutObject) => (
                    ENTRY_WITHOUT_OBJECT,
                    format!(
                        "The entry rule '{}' may consume non empty input",
                        name.value
                    ),
                ),
                (1.., InstantiationEffect::ConsumesWithoutObject | InstantiationEffect::Valid) => (
                    RULE_WITHOUT_OBJECT,
                    format!("The rule '{}' may be consumed", name.value),
                ),
                _ => continue,
            };
            let message = format!(
                "{problem} without object instantiation. Add an action to ensure object creation, e.g. '{{{}}}'.",
                ty.value
            );
            output.push(warning(&syntax.source, name, code, message));
        }
    }
}

fn rule_annotation_warnings(sources: &[Syntax], output: &mut Vec<GrammarWarning>) {
    let has_deprecated = sources
        .iter()
        .flat_map(|syntax| &syntax.rules)
        .any(|rule| is_deprecated(&rule.value));
    let scopes: Vec<_> = sources
        .iter()
        .map(|syntax| {
            let declared: BTreeMap<_, _> = syntax
                .rules
                .iter()
                .map(|rule| (rule.value.name.value.as_str(), is_deprecated(&rule.value)))
                .collect();
            (syntax, declared)
        })
        .collect();
    // Unqualified calls follow the effective override in the composed language.
    let effective: BTreeMap<_, _> = scopes
        .iter()
        .flat_map(|(_, rules)| rules.iter().map(|(&name, &deprecated)| (name, deprecated)))
        .collect();
    let mut inherited = BTreeMap::new();
    let mut inherited_super = false;
    for (index, (syntax, declared)) in scopes.iter().enumerate() {
        let ordinary_super = inherited_super || declared.contains_key("super");
        let inherits_deprecated = |name: &str| {
            inherited
                .get(name)
                .is_some_and(|&(_, deprecated)| deprecated)
        };
        for rule in &syntax.rules {
            let name = &rule.value.name;
            if let Some(&(parent, deprecated)) = inherited.get(name.value.as_str()) {
                if deprecated {
                    output.push(warning(
                        &syntax.source,
                        name,
                        DEPRECATED_RULE,
                        format!(
                            "This rule overrides {} in {parent} which is deprecated.",
                            name.value
                        ),
                    ));
                }
                if !rule.value.annotations.iter().any(|a| a.value == "Override") {
                    output.push(warning(
                        &syntax.source,
                        name,
                        EXPLICIT_OVERRIDE_MISSING,
                        format!(
                            "This rule overrides {} in {parent} and thus should be annotated with @Override.",
                            name.value
                        ),
                    ));
                }
            }
            if !has_deprecated {
                continue;
            }
            visit_calls(&rule.value.body, |call, range| {
                let deprecated = match call.rsplit_once("::") {
                    Some(("super", local)) => inherits_deprecated(local),
                    Some((qualifier, local)) => scopes[..=index]
                        .iter()
                        .rev()
                        .filter(|(scope, _)| {
                            qualified_grammar_matches(qualifier, &scope.name.value)
                        })
                        .find_map(|(_, rules)| rules.get(local))
                        .copied()
                        .unwrap_or(false),
                    None if call == "super" && !ordinary_super => {
                        inherits_deprecated(name.value.as_str())
                    }
                    None => effective.get(call).copied().unwrap_or(false),
                };
                if deprecated {
                    output.push(deprecated_call(&syntax.source, range));
                }
            });
        }
        for (&name, &deprecated) in declared {
            inherited.insert(name, (syntax.name.value.as_str(), deprecated));
        }
        inherited_super = ordinary_super;
    }
}

fn is_deprecated(rule: &crate::grammar::syntax::Rule) -> bool {
    rule.annotations
        .iter()
        .any(|annotation| annotation.value == "Deprecated")
}

fn deprecated_call(source: &SourceId, range: Range<usize>) -> GrammarWarning {
    warning(
        source,
        &Located {
            value: (),
            start: range.start,
            end: range.end,
        },
        DEPRECATED_RULE,
        "The called rule is marked as deprecated.",
    )
}

fn generated_enum_aliases(
    declarations: &EntryDeclarations,
    syntax: &Syntax,
    package: &Package,
    output: &mut Vec<GrammarWarning>,
) {
    let Some(grammar) = package.grammar.as_ref() else {
        return;
    };
    let generated: BTreeSet<_> = syntax
        .metamodels
        .iter()
        .filter(|declaration| declaration.value.generated_name.is_some())
        .filter_map(|declaration| declaration.value.uri.value.to_scalar_string().ok())
        .collect();
    if generated.is_empty() {
        return;
    }
    for rule in syntax
        .rules
        .iter()
        .filter(|rule| rule.value.kind == RuleKind::Enum)
    {
        let name = &rule.value.name.value;
        let program = compiled_rule(grammar, declarations, syntax, name);
        let Some(program) = program else {
            continue;
        };
        if !package
            .schema
            .declarations
            .get(&program.class)
            .is_some_and(|declaration| generated.contains(&declaration.namespace))
        {
            continue;
        }
        let Some(enumeration) = package.schema.enumerations.get(&program.class) else {
            continue;
        };
        let body = &rule.value.body;
        let alternatives = match &body.value {
            ElementKind::Alternatives(items) => items.as_slice(),
            _ => std::slice::from_ref(body),
        };
        if alternatives.len() == enumeration.literals().len() {
            continue;
        }
        let mut seen = BTreeSet::new();
        for item in alternatives {
            let ElementKind::EnumLiteral { name, keyword } = &item.value else {
                continue;
            };
            if seen.insert(name.value.as_str()) {
                continue;
            }
            let Some(literal) = enumeration.by_name(&name.value) else {
                continue;
            };
            if let Some(keyword) = keyword
                && let ElementKind::Keyword(spelling) = &keyword.value
                && !spelling
                    .0
                    .iter()
                    .copied()
                    .eq(literal.spelling().encode_utf16())
            {
                output.push(warning(
                    &syntax.source,
                    name,
                    DUPLICATE_ENUM_LITERAL,
                    format!(
                        "Enum literal '{}' has already been defined with literal '{}'.",
                        name.value,
                        literal.spelling()
                    ),
                ));
            }
        }
    }
}

fn visit_calls(body: &Element, mut visit: impl FnMut(&str, Range<usize>)) {
    let mut pending = vec![body];
    while let Some(element) = pending.pop() {
        match &element.value {
            ElementKind::Call { rule, .. } => visit(&rule.value, rule.start..rule.end),
            ElementKind::CrossReference { spelling: None, .. } => {
                // The implicit spelling call has no identifier in the source.
                visit("ID", element.start..element.start + 1);
            }
            ElementKind::Sequence(elements)
            | ElementKind::Alternatives(elements)
            | ElementKind::Unordered(elements)
            | ElementKind::Guard { elements, .. } => pending.extend(elements.iter().rev()),
            ElementKind::Group(element)
            | ElementKind::Cardinality { element, .. }
            | ElementKind::Predicate { element, .. }
            | ElementKind::Assignment { value: element, .. }
            | ElementKind::CrossReference {
                spelling: Some(element),
                ..
            }
            | ElementKind::Negated(element)
            | ElementKind::Until(element) => pending.push(element),
            _ => {}
        }
    }
}
