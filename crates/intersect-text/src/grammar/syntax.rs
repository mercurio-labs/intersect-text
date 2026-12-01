//! Source-bound syntax import. Syntax admission does not confer executable support.
//! Handwritten against the pinned Xtext 2.38 grammar; no generated/Java dependency.
use super::{Parser, SourceLimits, Token, lex_syntax, quoted_escape};
use intersect_model::definitions::bundle::DefinitionSource;
use intersect_model::definitions::bundle::SourceId;
use intersect_model::definitions::bundle::SourceKind;
use intersect_model::definitions::schema::Diagnostic;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Exact Xtext/EString UTF-16 units, including isolated surrogates.
/// Consumers requiring Unicode scalar strings must explicitly request conversion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SyntaxString(pub Vec<u16>);
impl SyntaxString {
    pub fn to_scalar_string(&self) -> Result<String, String> {
        String::from_utf16(&self.0)
            .map_err(|_| "Syntax string contains an unpaired UTF-16 surrogate".into())
    }
}

pub(crate) fn reserved_identifier(name: &str) -> bool {
    matches!(
        name,
        "grammar"
            | "with"
            | "hidden"
            | "generate"
            | "as"
            | "import"
            | "fragment"
            | "returns"
            | "terminal"
            | "enum"
            | "current"
            | "EOF"
    )
}
/// Decode exactly one complete Xtext string literal using the syntax importer's
/// existing UTF-16 escape authority. This preserves isolated surrogate units;
/// consumers must explicitly choose a compatible value representation.
pub fn decode_string_literal(literal: &str) -> Result<SyntaxString, String> {
    let mut scanned = lex_syntax(literal).map_err(|(_, message)| message)?;
    if scanned.tokens.len() != 1
        || !scanned
            .tokens
            .first()
            .is_some_and(|token| token.quoted && token.start == 0 && token.end == literal.len())
    {
        return Err("Expected one complete STRING literal".into());
    }
    scanned
        .strings
        .remove(&0)
        .map(SyntaxString)
        .ok_or_else(|| "Missing STRING literal value".into())
}

/// Decode a token already matched by the lexer. Its boundaries, including the
/// delimiter and any split supplementary character, are in source units.
pub(crate) fn decode_string_token(
    units: impl Iterator<Item = u16> + Clone,
) -> Result<(SyntaxString, Option<String>), String> {
    const ESCAPE: u16 = b'\\' as u16;
    const INVALID_ESCAPE: &str =
        r#"Invalid escape sequence (valid ones are  \b  \t  \n  \f  \r  \"  \'  \\ )"#;
    let mut input = units.peekable();
    let Some(quote) = input.next() else {
        return Err("Expected a nonempty STRING token".into());
    };
    let mut decoded = Vec::new();
    let mut issue = None;
    while let Some(unit) = input.next() {
        if input.peek().is_none() {
            if unit == quote {
                return Ok((SyntaxString(decoded), issue));
            }
            decoded.push(unit);
            if unit == ESCAPE && issue.is_none() {
                return Ok((SyntaxString(decoded), Some(INVALID_ESCAPE.into())));
            }
            break;
        }
        if unit != ESCAPE {
            decoded.push(unit);
            continue;
        }
        let escaped = input.next().ok_or(INVALID_ESCAPE)?;
        if escaped == u16::from(b'u') {
            let mut digits = input.clone();
            match string_token_hex(&mut digits) {
                Some(unit) => {
                    input = digits;
                    decoded.push(unit);
                }
                None => {
                    issue = Some("Invalid unicode".into());
                    decoded.push(escaped);
                }
            }
        } else if let Some(value) =
            char::from_u32(u32::from(escaped)).and_then(|character| quoted_escape(character, true))
        {
            decoded.push(value as u16);
        } else {
            issue.get_or_insert_with(|| INVALID_ESCAPE.into());
            decoded.push(escaped);
        }
    }
    Ok((
        SyntaxString(decoded),
        Some("String literal is not properly closed".into()),
    ))
}

fn string_token_hex(digits: &mut impl Iterator<Item = u16>) -> Option<u16> {
    let mut value = 0;
    for _ in 0..4 {
        let unit = digits.next()?;
        let digit = char::from_u32(u32::from(unit)).and_then(|character| character.to_digit(16))?;
        value = value * 16 + digit as u16;
    }
    Some(value)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Located<T> {
    pub start: usize,
    pub end: usize,
    pub value: T,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Syntax {
    /// Grammar node span, excluding leading/trailing hidden trivia.
    pub start: usize,
    pub end: usize,
    /// Full source envelope is 0..source_bytes, bound by the exact source digest.
    pub source_bytes: usize,
    pub source: SourceId,
    pub name: Located<String>,
    pub parents: Vec<Located<String>>,
    pub hidden: Option<Vec<Located<String>>>,
    pub metamodels: Vec<Located<Metamodel>>,
    pub rules: Vec<Located<Rule>>,
}
impl Syntax {
    pub(crate) fn grammar_name_diagnostics(
        &self,
    ) -> impl DoubleEndedIterator<Item = Diagnostic> + '_ {
        let tail = self.name.value.rsplit('.').next().unwrap_or_default();
        [
            (!self.name.value.contains('.'), "You must use a namespace."),
            (
                !tail.starts_with(char::is_uppercase),
                "The last element should start with an upper case letter.",
            ),
        ]
        .into_iter()
        .filter(|(invalid, _)| *invalid)
        .map(|(_, message)| {
            Diagnostic::at_source(&self.source, self.name.start, self.name.end, message)
        })
    }

    pub(crate) fn validate_rule_names<'a>(
        &'a self,
        inherited_names: impl Iterator<Item = &'a str>,
    ) -> Result<(), Diagnostic> {
        let mut visible: BTreeMap<_, _> = inherited_names
            .map(|name| (name.to_ascii_lowercase(), (name, false)))
            .collect();
        for rule in &self.rules {
            let name = &rule.value.name;
            if let Some((prior, local)) =
                visible.insert(name.value.to_ascii_lowercase(), (name.value.as_str(), true))
            {
                let message = if prior != name.value {
                    format!(
                        "Grammar rule names must be distinct ignoring ASCII case: '{}' conflicts with '{prior}'",
                        name.value,
                    )
                } else if local {
                    "A rule's name has to be unique.".into()
                } else {
                    continue;
                };
                return Err(Diagnostic::at_source(
                    &self.source,
                    name.start,
                    name.end,
                    message,
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn validate_parent_count(&self) -> Result<(), Diagnostic> {
        if let Some(extra) = self.parents.get(1) {
            return Err(Diagnostic::at_source(
                &self.source,
                extra.start,
                extra.end,
                "You may not use more than one other grammar.",
            ));
        }
        Ok(())
    }

    pub(crate) fn parser_annotation_diagnostics(&self) -> Vec<Diagnostic> {
        let mut errors = Vec::new();
        for declaration in &self.rules {
            let rule = &declaration.value;
            if matches!(rule.kind, RuleKind::Parser | RuleKind::Fragment) {
                continue;
            }
            for (annotation, message) in [
                ("Exported", "Rule cannot be exported!"),
                ("Deprecated", "Rule cannot be deprecated!"),
            ] {
                if rule.annotations.iter().any(|a| a.value == annotation) {
                    errors.push(Diagnostic::at_source(
                        &self.source,
                        rule.name.start,
                        rule.name.end,
                        message,
                    ));
                }
            }
        }
        errors
    }

    pub(crate) fn override_annotation_diagnostics(
        &self,
        has_inherited_rule: impl Fn(&str) -> bool,
        has_super_grammar: bool,
    ) -> Vec<Diagnostic> {
        let mut errors = Vec::new();
        for declaration in &self.rules {
            let rule = &declaration.value;
            if rule.annotations.iter().any(|a| a.value == "Override")
                && !has_inherited_rule(&rule.name.value)
            {
                errors.push(Diagnostic::at_source(
                    &self.source,
                    rule.name.start,
                    rule.name.end,
                    if has_super_grammar {
                        format!(
                            "The rule {} does not override a rule from a super grammar.",
                            rule.name.value
                        )
                    } else {
                        "This grammar has no super grammar and therefore cannot override any rules."
                            .into()
                    },
                ));
            }
        }
        errors
    }

    pub(crate) fn final_override_diagnostics<'a>(
        &self,
        final_owner: impl Fn(&str) -> Option<&'a str>,
    ) -> Vec<Diagnostic> {
        let mut errors = Vec::new();
        for declaration in &self.rules {
            let name = &declaration.value.name;
            if let Some(owner) = final_owner(&name.value) {
                errors.push(Diagnostic::at_source(
                    &self.source,
                    name.start,
                    name.end,
                    format!(
                        "This rule illegally overrides {} in {owner} which is final.",
                        name.value
                    ),
                ));
            }
        }
        errors
    }

    pub(crate) fn rule_body_diagnostics(&self) -> Vec<Diagnostic> {
        let mut errors = Vec::new();
        let mut pending = Vec::new();
        for rule in &self.rules {
            pending.push(&rule.value.body);
            while let Some(element) = pending.pop() {
                if matches!(&element.value, ElementKind::Keyword(text) if text.0.is_empty()) {
                    let message = if rule.value.kind == RuleKind::Enum {
                        "Empty enum keywords are unsupported"
                    } else {
                        "A keyword cannot be empty."
                    };
                    errors.push(Diagnostic::at_source(
                        &self.source,
                        element.start,
                        element.end,
                        message,
                    ));
                }
                if let ElementKind::Alternatives(items) = &element.value
                    && items
                        .iter()
                        .filter(|item| {
                            let mut branch = *item;
                            while let ElementKind::Group(inner) = &branch.value {
                                branch = inner;
                            }
                            matches!(branch.value, ElementKind::CrossReference { .. })
                        })
                        .take(2)
                        .count()
                        == 2
                {
                    errors.push(Diagnostic::at_source(
                        &self.source,
                        element.start,
                        element.end,
                        "Cross references using the pattern 'feature=([SomeClass|ID] | [SomeClass|STRING])' are not allowed. Use the pattern '(feature=[SomeClass|ID] | feature=[SomeClass|STRING])' instead.",
                    ));
                }
                pending.extend(element.children().rev());
            }
        }
        errors
    }

    pub(super) fn keyword_terminal_collisions<'a>(
        &self,
        literals: &BTreeMap<&[u16], Vec<&str>>,
        enum_spelling: impl Fn(&str, &str) -> Option<&'a str>,
    ) -> Vec<Diagnostic> {
        if literals.is_empty() {
            return Vec::new();
        }
        let mut diagnostics = Vec::new();
        let mut pending: Vec<_> = self
            .rules
            .iter()
            .rev()
            .filter(|rule| {
                !matches!(
                    rule.value.kind,
                    RuleKind::Terminal | RuleKind::TerminalFragment
                )
            })
            .map(|rule| (&rule.value.name.value, &rule.value.body))
            .collect();
        while let Some((rule, element)) = pending.pop() {
            let (units, start, end) = match &element.value {
                ElementKind::Keyword(text) => (
                    Some(std::borrow::Cow::Borrowed(text.0.as_slice())),
                    element.start,
                    element.end,
                ),
                ElementKind::EnumLiteral {
                    name,
                    keyword: None,
                } => (
                    enum_spelling(rule, &name.value)
                        .map(|spelling| std::borrow::Cow::Owned(spelling.encode_utf16().collect())),
                    name.start,
                    name.end,
                ),
                _ => (None, element.start, element.end),
            };
            if let Some(units) = units
                && let Some(names) = literals.get(units.as_ref())
            {
                let spelling = String::from_utf16_lossy(&units);
                for name in names {
                    diagnostics.push(Diagnostic::at_source(
                        &self.source,
                        start,
                        end,
                        format!("The keyword '{spelling}' hides the terminal rule {name}."),
                    ));
                }
            }
            pending.extend(element.children().rev().map(|child| (rule, child)));
        }
        diagnostics
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metamodel {
    pub generated_name: Option<Located<String>>,
    pub uri: Located<SyntaxString>,
    pub alias: Option<Located<String>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleKind {
    Parser,
    Fragment,
    Terminal,
    TerminalFragment,
    Enum,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub annotations: Vec<Located<String>>,
    pub kind: RuleKind,
    pub name: Located<String>,
    pub parameters: Option<Vec<Located<String>>>,
    pub return_type: Option<Located<String>>,
    pub wildcard: bool,
    pub hidden: Option<Vec<Located<String>>>,
    pub body: Element,
}
pub type Element = Located<ElementKind>;
impl Element {
    /// Children that participate in grammar syntax, excluding guard conditions.
    pub(crate) fn children(&self) -> impl DoubleEndedIterator<Item = &Element> {
        use ElementKind::*;
        let (children, last) = match &self.value {
            Sequence(items) | Alternatives(items) | Unordered(items) => (items.as_slice(), None),
            Guard { elements, .. } => (elements.as_slice(), None),
            Group(item)
            | Cardinality { element: item, .. }
            | Predicate { element: item, .. }
            | Assignment { value: item, .. }
            | Negated(item)
            | Until(item)
            | CrossReference {
                spelling: Some(item),
                ..
            }
            | EnumLiteral {
                keyword: Some(item),
                ..
            } => (std::slice::from_ref(item.as_ref()), None),
            Range { left, right } => (std::slice::from_ref(left.as_ref()), Some(right.as_ref())),
            _ => (&[][..], None),
        };
        children.iter().chain(last)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElementKind {
    Keyword(SyntaxString),
    Call {
        rule: Located<String>,
        arguments: Option<Vec<Located<Argument>>>,
    },
    Sequence(Vec<Element>),
    Alternatives(Vec<Element>),
    Unordered(Vec<Element>),
    Group(Box<Element>),
    Cardinality {
        element: Box<Element>,
        operator: char,
    },
    Predicate {
        first_token: bool,
        element: Box<Element>,
    },
    Guard {
        condition: Box<Element>,
        elements: Vec<Element>,
    },
    Assignment {
        feature: Located<String>,
        operator: String,
        value: Box<Element>,
    },
    Action {
        ty: Located<String>,
        feature: Option<Located<String>>,
        operator: Option<String>,
    },
    CrossReference {
        ty: Located<String>,
        spelling: Option<Box<Element>>,
    },
    Negated(Box<Element>),
    Until(Box<Element>),
    Range {
        left: Box<Element>,
        right: Box<Element>,
    },
    Wildcard,
    Eof,
    EnumLiteral {
        name: Located<String>,
        keyword: Option<Box<Element>>,
    },
    ConditionLiteral(bool),
    Parameter(String),
    ConditionNot(Box<Element>),
    ConditionAnd(Vec<Element>),
    ConditionOr(Vec<Element>),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Argument {
    pub parameter: Option<Located<String>>,
    pub value: Element,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Parser,
    Assignable,
    Terminal,
    Enum,
}
struct Reader<'a> {
    source: &'a str,
    strings: BTreeMap<usize, Vec<u16>>,
    parser: Parser<'static>,
    depth: usize,
    authored_identifier_offsets: bool,
    recover_rules: bool,
    unmarked_boundary: Option<UnmarkedBoundary>,
    body_recovery: Vec<RecoveryIssue>,
    split_opening: bool,
    final_syntax_token: Option<(usize, usize)>,
}

struct RecoveryIssue {
    span: (usize, usize),
    message: Cow<'static, str>,
}

struct UnmarkedBoundary {
    primary: RecoveryIssue,
    following: Option<RecoveryIssue>,
    continuation: BoundaryContinuation,
}

enum BoundaryContinuation {
    SkipRule,
    ResumeHeader,
    ReturnKeyword,
    ReturnColon,
}

enum RecoveredHeader {
    Normal,
    MissingColon(Diagnostic),
    MissingBody {
        name: Located<String>,
        issue: Diagnostic,
        missing_terminator: bool,
    },
}

enum MissingTerminator {
    Before(&'static str),
    AtEof,
}

impl Reader<'_> {
    fn at(&self) -> usize {
        self.parser.tokens.get(self.parser.pos).map_or_else(
            || self.parser.tokens.last().map_or(0, |t| t.end),
            |t| t.start,
        )
    }
    fn end(&self) -> usize {
        self.parser
            .tokens
            .get(self.parser.pos.saturating_sub(1))
            .map_or(0, |t| t.end)
    }
    fn located<T>(&self, start: usize, value: T) -> Located<T> {
        Located {
            start,
            end: self.end(),
            value,
        }
    }
    fn diagnostic(&self, source: &SourceId, message: String) -> Diagnostic {
        let start = self.at();
        let Some(token) = self.parser.tokens.get(self.parser.pos) else {
            let (start, end) = self.final_syntax_token.unwrap_or((start, start));
            return Diagnostic::at_source(source, start, end, message);
        };
        let compound = [
            (".", "."),
            ("-", ">"),
            ("=", ">"),
            ("+", "="),
            ("?", "="),
            (":", ":"),
        ]
        .iter()
        .any(|&(first, second)| self.parser.peek_pair(first, second));
        let end = if compound {
            self.parser.tokens[self.parser.pos + 1].end
        } else {
            token.end
        };
        Diagnostic::at_source(source, start, end, message)
    }

    fn skip_failed_rule(&mut self) {
        // A rule terminator is never part of a nested expression. The lexer
        // keeps quoted semicolons inside their STRING token.
        while self.parser.pos < self.parser.tokens.len() && !self.eat(";") {
            self.parser.pos += 1;
        }
        self.depth = 0;
    }

    fn resync_rule_header(&mut self) -> bool {
        while self.parser.pos < self.parser.tokens.len() && self.next_rule_marker().is_none() {
            if self.eat(";") {
                break;
            }
            let saved = self.parser.pos;
            let identifier = self.id().is_ok();
            self.parser.pos = saved;
            if identifier {
                return true;
            }
            self.parser.pos += 1;
        }
        false
    }
    fn peek(&self, s: &str) -> bool {
        self.parser.peek(s)
    }
    fn eat(&mut self, s: &str) -> bool {
        self.parser.eat(s)
    }
    fn require(&mut self, s: &str) -> Result<(), String> {
        self.parser.require(s)
    }
    fn token(&mut self) -> Result<Token, String> {
        self.parser.take()
    }
    fn op(&mut self, s: &str) -> bool {
        let mut end = None;
        for (offset, ch) in s.chars().enumerate() {
            let Some(t) = self.parser.tokens.get(self.parser.pos + offset) else {
                return false;
            };
            if t.quoted || t.text != ch.to_string() || end.is_some_and(|e| e != t.start) {
                return false;
            }
            end = Some(t.end);
        }
        self.parser.pos += s.chars().count();
        true
    }
    fn id(&mut self) -> Result<Located<String>, String> {
        let start = self.at();
        let position = self.parser.pos;
        if self
            .parser
            .tokens
            .get(self.parser.pos)
            .is_some_and(|token| !token.quoted && reserved_identifier(&token.text))
        {
            return Err("Reserved syntax identifier requires a caret escape".into());
        }
        let token = self.token()?;
        let token = self.parser.identifier_token(token)?;
        let mut chars = token.text.chars();
        if token.quoted
            || !chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            if self.authored_identifier_offsets {
                self.parser.pos = position;
            }
            return Err("Expected syntax identifier".into());
        }
        Ok(self.located(start, token.text))
    }
    fn qualified(&mut self, separator: &str) -> Result<Located<String>, String> {
        self.qualified_with_recovery(separator, false)
    }
    fn qualified_with_recovery(
        &mut self,
        separator: &str,
        retain_at_eof: bool,
    ) -> Result<Located<String>, String> {
        let rule_id = separator == "::";
        let mut name = self.qualification_segment(rule_id)?;
        while if rule_id {
            self.op("::")
        } else {
            self.eat(separator)
        } {
            name.value.push_str(separator);
            if retain_at_eof && self.parser.pos == self.parser.tokens.len() {
                name.end = self.end();
                break;
            }
            name.value
                .push_str(&self.qualification_segment(rule_id)?.value);
            name.end = self.end();
        }
        Ok(name)
    }
    fn qualification_segment(&mut self, rule_id: bool) -> Result<Located<String>, String> {
        let escaped = self.peek("^");
        let mut segment = self.id()?;
        if rule_id {
            segment.value = super::rule_id_segment(segment.value, escaped);
        }
        Ok(segment)
    }
    fn plain_id(&mut self) -> Result<Located<String>, String> {
        if self.peek("true") || self.peek("false") {
            return Err("Boolean keyword requires an escaped identifier here".into());
        }
        self.id()
    }
    fn ty(&mut self) -> Result<Located<String>, String> {
        let escaped_alias = self.peek("^");
        let mut name = self.plain_id()?;
        if self.op("::") {
            if escaped_alias {
                // Alias declarations normalize escaped identifiers, but the
                // alias lookup in a type reference uses the authored spelling.
                name.value.insert(0, '^');
            }
            name.value.push_str("::");
            name.value.push_str(&self.plain_id()?.value);
            name.end = self.end();
        }
        Ok(name)
    }
    fn string(&mut self) -> Result<Located<SyntaxString>, String> {
        let t = self.token()?;
        if !t.quoted {
            return Err("Expected string literal".into());
        }
        Ok(Located {
            start: t.start,
            end: t.end,
            value: SyntaxString(
                self.strings
                    .remove(&t.start)
                    .ok_or("Missing syntax string value")?,
            ),
        })
    }
    fn hidden(&mut self) -> Result<Option<Vec<Located<String>>>, String> {
        if !self.eat("hidden") {
            return Ok(None);
        }
        self.require("(")?;
        let mut names = Vec::new();
        if !self.peek(")") {
            loop {
                names.push(self.qualified("::")?);
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.require(")")?;
        Ok(Some(names))
    }
    fn expression(&mut self, mode: Mode) -> Result<Element, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("Syntax nesting budget exceeded".into());
        }
        let start = self.at();
        let mut items = vec![self.unordered(mode)?];
        while !self.split_opening && self.eat("|") {
            items.push(self.unordered(mode)?);
        }
        self.depth -= 1;
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(self.located(start, ElementKind::Alternatives(items)))
        }
    }
    fn unordered(&mut self, mode: Mode) -> Result<Element, String> {
        let start = self.at();
        if mode == Mode::Assignable && self.peek("<") {
            return Err("Parameter guards are not allowed in assignment values".into());
        }
        if mode == Mode::Parser && self.eat("<") {
            let condition = self.condition()?;
            self.require(">")?;
            let mut elements = Vec::new();
            while !self.stop() {
                elements.push(self.atom(mode)?);
            }
            if elements.is_empty() {
                return Err("Guard requires elements".into());
            }
            return Ok(self.located(
                start,
                ElementKind::Guard {
                    condition: Box::new(condition),
                    elements,
                },
            ));
        }
        let mut items = vec![self.sequence(mode)?];
        if mode == Mode::Parser {
            while !self.split_opening && self.eat("&") {
                items.push(self.sequence(mode)?);
            }
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(self.located(start, ElementKind::Unordered(items)))
        }
    }
    fn stop(&self) -> bool {
        self.parser.pos == self.parser.tokens.len()
            || self.unmarked_boundary.is_some()
            || self.split_opening
            || [";", ")", "|", "&"].iter().any(|s| self.peek(s))
            || (self.depth == 1 && self.next_rule_marker().is_some())
    }
    fn next_rule_marker(&self) -> Option<&'static str> {
        self.recover_rules.then_some(())?;
        ["@", "terminal", "enum", "fragment"]
            .into_iter()
            .find(|marker| self.peek(marker))
    }
    fn stray_body_operator(&self) -> Option<&'static str> {
        if self.peek("=") && !self.parser.peek_full_predicate() {
            Some("=")
        } else if self.peek("-") && !self.parser.peek_pair("-", ">") {
            Some("-")
        } else {
            None
        }
    }
    fn split_predicate_operator(&self) -> Option<&'static str> {
        self.stray_body_operator().filter(|_| {
            self.parser
                .tokens
                .get(self.parser.pos + 1)
                .is_some_and(|token| !token.quoted && token.text == ">")
        })
    }
    fn sequence(&mut self, mode: Mode) -> Result<Element, String> {
        let start = self.at();
        if self.recover_rules
            && mode == Mode::Parser
            && let Some(operator) = self.split_predicate_operator()
        {
            let token = &self.parser.tokens[self.parser.pos];
            self.body_recovery.push(RecoveryIssue {
                span: (token.start, token.end),
                message: format!("no viable alternative at input '{operator}'").into(),
            });
            self.parser.pos += 2;
            self.split_opening = true;
            return Ok(self.located(start, ElementKind::Sequence(Vec::new())));
        }
        let mut items = vec![self.atom(mode)?];
        if !matches!(mode, Mode::Assignable | Mode::Enum) {
            while !self.stop() {
                if self.recover_rules
                    && mode == Mode::Parser
                    && self.stray_body_operator().is_some()
                {
                    break;
                }
                match self.atom(mode) {
                    Ok(item) => items.push(item),
                    Err(_) if self.unmarked_boundary.is_some() => break,
                    Err(error) => return Err(error),
                }
            }
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(self.located(start, ElementKind::Sequence(items)))
        }
    }
    fn atom(&mut self, mode: Mode) -> Result<Element, String> {
        loop {
            let recovered = self.body_recovery.len();
            let atom = self.atom_once(mode);
            if atom.is_ok()
                || self.unmarked_boundary.is_some()
                || self.body_recovery.len() == recovered
            {
                return atom;
            }
        }
    }
    fn atom_once(&mut self, mode: Mode) -> Result<Element, String> {
        let start = self.at();
        let start_token = self.parser.pos;
        let first_token = self.op("->");
        let predicate = mode == Mode::Parser && (first_token || self.op("=>"));
        let mut element = if predicate {
            let rejected_prefix = if self.parser.peek_pair("=", ">") {
                Some("no viable alternative at input '=>'")
            } else if self.parser.peek_pair("-", ">") {
                Some("no viable alternative at input '->'")
            } else if self.peek("{") {
                Some("no viable alternative at input '{'")
            } else if self.peek(";") {
                Some("no viable alternative at input ';'")
            } else if self.peek(")") {
                Some("no viable alternative at input ')'")
            } else if self.peek("|") {
                Some("no viable alternative at input '|'")
            } else {
                None
            };
            if let Some(message) = rejected_prefix {
                if !self.recover_rules {
                    self.parser.pos = start_token;
                    return Err(message.into());
                }
                // Drop only this prefix. Retry the next predicate as a new
                // atom, or retain the action for diagnostic-only validation.
                self.body_recovery.push(RecoveryIssue {
                    span: (start, self.end()),
                    message: message.into(),
                });
                if self.peek("{") {
                    self.base(mode)?
                } else if self.stop() {
                    self.located(start, ElementKind::Sequence(Vec::new()))
                } else {
                    return Err(message.into());
                }
            } else {
                let inner = self.base(mode)?;
                self.located(
                    start,
                    ElementKind::Predicate {
                        first_token,
                        element: Box::new(inner),
                    },
                )
            }
        } else if first_token {
            if mode != Mode::Terminal {
                return Err("Predicate is not assignable".into());
            }
            let inner = self.terminal_element()?;
            self.located(start, ElementKind::Until(Box::new(inner)))
        } else {
            self.base(mode)?
        };
        if !matches!(mode, Mode::Assignable | Mode::Enum)
            && !matches!(element.value, ElementKind::Action { .. })
        {
            for operator in ['?', '*', '+'] {
                if self.eat(&operator.to_string()) {
                    element = self.located(
                        start,
                        ElementKind::Cardinality {
                            element: Box::new(element),
                            operator,
                        },
                    );
                    break;
                }
            }
        }
        Ok(element)
    }
    fn terminal_element(&mut self) -> Result<Element, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("Syntax nesting budget exceeded".into());
        }
        let result = if self.op("->") {
            let start = self.parser.tokens[self.parser.pos - 2].start;
            let inner = self.terminal_element()?;
            Ok(self.located(start, ElementKind::Until(Box::new(inner))))
        } else {
            self.base(Mode::Terminal)
        };
        self.depth -= 1;
        result
    }
    fn base(&mut self, mode: Mode) -> Result<Element, String> {
        if mode == Mode::Parser && self.peek("<") {
            return Err("Unexpected guard outside a conditional branch".into());
        }
        let start = self.at();
        if mode == Mode::Enum {
            let name = self.id()?;
            let keyword = if self.eat("=") {
                let s = self.string()?;
                Some(Box::new(Located {
                    start: s.start,
                    end: s.end,
                    value: ElementKind::Keyword(s.value),
                }))
            } else {
                None
            };
            return Ok(self.located(start, ElementKind::EnumLiteral { name, keyword }));
        }
        if self.eat("(") {
            let inner = self.expression(mode)?;
            if std::mem::take(&mut self.split_opening) {
                if !self.eat(")")
                    && let Some(token) = self.parser.tokens.get(self.parser.pos)
                {
                    let spelling = &self.source[token.start..token.end];
                    self.body_recovery.push(RecoveryIssue {
                        span: (token.start, token.end),
                        message: format!("missing ')' at '{spelling}'").into(),
                    });
                }
            } else if self.recover_rules
                && matches!(mode, Mode::Parser | Mode::Assignable)
                && let Some(operator) = self.stray_body_operator()
            {
                let token = &self.parser.tokens[self.parser.pos];
                self.body_recovery.push(RecoveryIssue {
                    span: (token.start, token.end),
                    message: if operator == "=" {
                        "mismatched input '=' expecting ')'"
                    } else {
                        "mismatched input '-' expecting ')'"
                    }
                    .into(),
                });
                // Skip complete groups in the malformed tail. Leave this
                // group's closing delimiter for the enclosing expression.
                let mut nested = 0;
                while self.parser.pos < self.parser.tokens.len() && !self.peek(";") {
                    if self.peek(")") {
                        if nested == 0 {
                            break;
                        }
                        nested -= 1;
                    } else if self.peek("(") {
                        nested += 1;
                    }
                    self.parser.pos += 1;
                }
            } else {
                self.require(")")?;
            }
            return Ok(self.located(start, ElementKind::Group(Box::new(inner))));
        }
        if mode == Mode::Terminal {
            if self.parser.peek_pair(".", ".") {
                return Err("Unexpected terminal range operator '..'".into());
            }
            if self.peek("-") {
                return Err("Terminal Until requires contiguous '->'".into());
            }
            if self.eat("!") {
                let inner = self.terminal_element()?;
                return Ok(self.located(start, ElementKind::Negated(Box::new(inner))));
            }
            if self.eat(".") {
                return Ok(self.located(start, ElementKind::Wildcard));
            }
            if self.eat("EOF") {
                return Ok(self.located(start, ElementKind::Eof));
            }
        }
        if self
            .parser
            .tokens
            .get(self.parser.pos)
            .is_some_and(|t| t.quoted)
        {
            let s = self.string()?;
            let left = self.located(start, ElementKind::Keyword(s.value));
            if mode == Mode::Terminal && self.op("..") {
                if self
                    .parser
                    .tokens
                    .get(self.parser.pos)
                    .is_none_or(|t| !t.quoted)
                {
                    return Err("Terminal range requires a quoted upper endpoint".into());
                }
                let s = self.string()?;
                let right = Located {
                    start: s.start,
                    end: s.end,
                    value: ElementKind::Keyword(s.value),
                };
                return Ok(self.located(
                    start,
                    ElementKind::Range {
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                ));
            }
            return Ok(left);
        }
        if mode == Mode::Parser && self.eat("{") {
            let ty = self.ty()?;
            let mut feature = None;
            let mut operator = None;
            if self.eat(".") {
                feature = Some(self.id()?);
                operator = Some(
                    if self.op("+=") {
                        "+="
                    } else {
                        self.require("=")?;
                        "="
                    }
                    .into(),
                );
                self.require("current")?;
            }
            self.require("}")?;
            return Ok(self.located(
                start,
                ElementKind::Action {
                    ty,
                    feature,
                    operator,
                },
            ));
        }
        if mode == Mode::Assignable && self.eat("[") {
            let ty = self.ty()?;
            let spelling = if self.eat("|") {
                let element = self.base(Mode::Assignable)?;
                if !matches!(
                    element.value,
                    ElementKind::Keyword(_) | ElementKind::Call { .. }
                ) {
                    return Err("Cross-reference spelling requires keyword or call".into());
                }
                Some(Box::new(element))
            } else {
                None
            };
            self.require("]")?;
            return Ok(self.located(start, ElementKind::CrossReference { ty, spelling }));
        }
        if matches!(mode, Mode::Parser | Mode::Assignable)
            && ["=", "-", ":"].iter().any(|token| self.peek(token))
        {
            return Err("Unexpected parser operator".into());
        }
        let rule_start = self.parser.pos;
        let mut rule = self.qualified("::")?;
        if mode == Mode::Parser {
            if self.recover_rules
                && !rule.value.contains("::")
                && self.split_predicate_operator() == Some("-")
            {
                self.body_recovery.push(RecoveryIssue {
                    span: (rule.start, rule.end),
                    message: "no viable alternative at input '-'".into(),
                });
                self.parser.pos += 2;
                return Ok(self.located(start, ElementKind::Sequence(Vec::new())));
            }
            let bare_header = self.peek(":")
                && !self
                    .parser
                    .tokens
                    .get(self.parser.pos + 1)
                    .is_some_and(|token| !token.quoted && token.text == ":");
            if self.recover_rules
                && self.depth == 1
                && !rule.value.contains("::")
                && (bare_header || self.peek("hidden") || self.peek("returns"))
            {
                // These tokens begin a declaration clause at rule scope.
                let message = if self.peek("returns") {
                    "no viable alternative at input 'returns'"
                } else if self.peek("hidden") {
                    "no viable alternative at input 'hidden'"
                } else {
                    "no viable alternative at input ':'"
                };
                let mut boundary = UnmarkedBoundary {
                    primary: RecoveryIssue {
                        span: (rule.start, rule.end),
                        message: message.into(),
                    },
                    following: None,
                    continuation: BoundaryContinuation::SkipRule,
                };
                let returns = self.eat("returns");
                if let Some(token) = self
                    .parser
                    .tokens
                    .get(self.parser.pos)
                    .filter(|token| !token.quoted && token.text == "hidden")
                {
                    boundary.following = Some(RecoveryIssue {
                        span: (token.start, token.end),
                        message: "missing ';' at 'hidden'".into(),
                    });
                }
                if returns
                    && (self.parser.pos == self.parser.tokens.len()
                        || (self.peek(":") && self.parser.pos + 1 == self.parser.tokens.len()))
                    && let Some(span) = self.final_syntax_token
                {
                    boundary.following = Some(RecoveryIssue {
                        span,
                        message: "mismatched input '<EOF>' expecting ';'".into(),
                    });
                }
                let target_start = self.parser.pos;
                if returns && let Ok(target) = self.qualified_with_recovery("::", true) {
                    if !self.peek(":")
                        && !self.peek("hidden")
                        && self.parser.pos != self.parser.tokens.len()
                    {
                        // Discard the failed header. Parse the identifier and its
                        // continuation as elements of the preceding rule body.
                        self.parser.pos = target_start;
                        self.body_recovery.push(boundary.primary);
                        return Err("Unexpected return clause in a parser rule body".into());
                    }
                    let separator = self.parser.tokens.get(self.parser.pos);
                    let hidden = self.peek("hidden");
                    let incomplete_target = target.value.ends_with("::");
                    let eof_span = self.final_syntax_token.map(|span| {
                        if incomplete_target && span.1 == target.end {
                            (target.end - "::".len(), target.end)
                        } else {
                            span
                        }
                    });
                    let separator_issue = RecoveryIssue {
                        span: separator
                            .map(|token| (token.start, token.end))
                            .or(eof_span)
                            .unwrap_or((target.start, target.end)),
                        message: if hidden {
                            "missing ';' at 'hidden'"
                        } else if incomplete_target {
                            "no viable alternative at input '<EOF>'"
                        } else if separator.is_none() {
                            "mismatched input '<EOF>' expecting ';'"
                        } else {
                            "mismatched input ':' expecting ';'"
                        }
                        .into(),
                    };
                    if target.value.contains("::") || separator.is_none() {
                        boundary.following = Some(separator_issue);
                        if !hidden && separator.is_some() {
                            boundary.continuation = BoundaryContinuation::ReturnColon;
                        }
                        self.unmarked_boundary = Some(boundary);
                        return Ok(self.located(
                            target.start,
                            ElementKind::Call {
                                rule: target,
                                arguments: None,
                            },
                        ));
                    }
                    let failed_call = RecoveryIssue {
                        span: (target.start, target.end),
                        message: if hidden {
                            "no viable alternative at input 'hidden'"
                        } else {
                            "no viable alternative at input ':'"
                        }
                        .into(),
                    };
                    if hidden {
                        self.body_recovery.push(boundary.primary);
                        boundary.primary = failed_call;
                        boundary.following = Some(separator_issue);
                        self.unmarked_boundary = Some(boundary);
                        return Err("Unexpected hidden clause in a parser rule body".into());
                    }
                    self.parser.pos += 1;
                    if self.peek(";") {
                        boundary.following = Some(failed_call);
                        self.unmarked_boundary = Some(boundary);
                        return Err("Unexpected return clause in a parser rule body".into());
                    }
                    if self.parser.pos + 1 == self.parser.tokens.len() {
                        self.eat(":");
                    }
                    if self.parser.pos == self.parser.tokens.len() {
                        let span = self.final_syntax_token.unwrap_or(separator_issue.span);
                        self.body_recovery.extend([boundary.primary, failed_call]);
                        boundary.primary = RecoveryIssue {
                            span,
                            message: "mismatched input '<EOF>' expecting ';'".into(),
                        };
                        self.unmarked_boundary = Some(boundary);
                        return Err("Unexpected end of parser rule body".into());
                    }
                    if !self.stop() {
                        // Discard the failed header and continue reading the
                        // remaining body in the same parser rule.
                        self.body_recovery.extend([boundary.primary, failed_call]);
                        return Err("Unexpected return clause in a parser rule body".into());
                    }
                }
                self.unmarked_boundary = Some(boundary);
                self.parser.pos = rule_start;
                return Err("Unexpected continuation of a bare rule call".into());
            }
            let operator = if self.op("+=") {
                Some("+=")
            } else if self.op("?=") {
                Some("?=")
            } else if !self.parser.peek_full_predicate() && self.eat("=") {
                Some("=")
            } else {
                None
            };
            if let Some(operator) = operator {
                if rule.value.contains("::") {
                    return Err("Assignment feature cannot be qualified".into());
                }
                if rule.value == "." {
                    // Assignment features use ValidID, not RuleID.
                    rule.value.clone_from(&self.parser.tokens[rule_start].text);
                }
                let invalid_value = if self.peek("=") && !self.parser.peek_full_predicate() {
                    Some("no viable alternative at input '='")
                } else if self.peek(">") {
                    Some("no viable alternative at input '>'")
                } else {
                    None
                };
                let value = if let Some(message) = invalid_value {
                    if !self.recover_rules {
                        return Err(message.into());
                    }
                    // Retain the incomplete assignment and resume the body
                    // after the unexpected token for diagnostic-only linking.
                    let invalid = self.at();
                    self.parser.pos += 1;
                    self.body_recovery.push(RecoveryIssue {
                        span: (invalid, self.end()),
                        message: message.into(),
                    });
                    self.located(invalid, ElementKind::Sequence(Vec::new()))
                } else {
                    self.atom(Mode::Assignable)?
                };
                return Ok(self.located(
                    start,
                    ElementKind::Assignment {
                        feature: rule,
                        operator: operator.into(),
                        value: Box::new(value),
                    },
                ));
            }
        }
        let arguments = if mode != Mode::Terminal && self.eat("<") {
            let mut args = Vec::new();
            loop {
                let argument_start = self.at();
                let saved = self.parser.pos;
                let parameter = if let Ok(name) = self.plain_id() {
                    if self.eat("=") {
                        Some(name)
                    } else {
                        self.parser.pos = saved;
                        None
                    }
                } else {
                    self.parser.pos = saved;
                    None
                };
                let value = self.condition()?;
                args.push(self.located(argument_start, Argument { parameter, value }));
                if !self.eat(",") {
                    break;
                }
            }
            self.require(">")?;
            Some(args)
        } else {
            None
        };
        if mode == Mode::Parser
            && self.recover_rules
            && self.depth == 1
            && (arguments.is_some() || rule.value.contains("::"))
            && let Some(token) = self
                .parser
                .tokens
                .get(self.parser.pos)
                .filter(|token| !token.quoted && token.text == "returns")
        {
            // Qualification and arguments disambiguate the call. Resume
            // declaration parsing after the unexpected return keyword.
            self.unmarked_boundary = Some(UnmarkedBoundary {
                primary: RecoveryIssue {
                    span: (token.start, token.end),
                    message: if self
                        .parser
                        .tokens
                        .get(self.parser.pos + 1)
                        .is_some_and(|next| !next.quoted && next.text == ";")
                    {
                        "extraneous input 'returns' expecting ';'"
                    } else {
                        "mismatched input 'returns' expecting ';'"
                    }
                    .into(),
                },
                following: None,
                continuation: BoundaryContinuation::ReturnKeyword,
            });
        }
        Ok(self.located(start, ElementKind::Call { rule, arguments }))
    }
    fn condition(&mut self) -> Result<Element, String> {
        let start = self.at();
        let mut items = vec![self.conjunction()?];
        while self.eat("|") {
            items.push(self.conjunction()?);
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(self.located(start, ElementKind::ConditionOr(items)))
        }
    }
    fn conjunction(&mut self) -> Result<Element, String> {
        let start = self.at();
        let mut items = vec![self.condition_atom()?];
        while self.eat("&") {
            items.push(self.condition_atom()?);
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(self.located(start, ElementKind::ConditionAnd(items)))
        }
    }
    fn condition_atom(&mut self) -> Result<Element, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("Syntax nesting budget exceeded".into());
        }
        let start = self.at();
        let value = if self.eat("!") {
            ElementKind::ConditionNot(Box::new(self.condition_atom()?))
        } else if self.eat("(") {
            let inner = self.condition()?;
            self.require(")")?;
            ElementKind::Group(Box::new(inner))
        } else if self.eat("true") {
            ElementKind::ConditionLiteral(true)
        } else if self.eat("false") {
            ElementKind::ConditionLiteral(false)
        } else {
            ElementKind::Parameter(self.id()?.value)
        };
        self.depth -= 1;
        Ok(self.located(start, value))
    }
    fn bodyless_parser_rule(name: Located<String>) -> Located<Rule> {
        Located {
            start: name.start,
            end: name.end,
            value: Rule {
                annotations: Vec::new(),
                kind: RuleKind::Parser,
                parameters: None,
                return_type: None,
                wildcard: false,
                hidden: None,
                body: Located {
                    start: name.end,
                    end: name.end,
                    value: ElementKind::Sequence(Vec::new()),
                },
                name,
            },
        }
    }

    fn recovered_header(&mut self, source: &SourceId) -> RecoveredHeader {
        let saved = self.parser.pos;
        let Ok(name) = self.id() else {
            self.parser.pos = saved;
            return RecoveredHeader::Normal;
        };
        let separator = self.parser.pos;
        let qualified = self.parser.peek_pair(":", ":");
        let separated_colons = !qualified
            && self.peek(":")
            && self
                .parser
                .tokens
                .get(separator + 1)
                .is_some_and(|token| !token.quoted && token.text == ":");
        if separated_colons {
            self.parser.pos += 1;
            let issue = self.diagnostic(source, "no viable alternative at input ':'".into());
            self.parser.pos += 1;
            return RecoveredHeader::MissingBody {
                name,
                issue,
                missing_terminator: true,
            };
        }
        if (!qualified && self.peek(":")) || self.peek("hidden") {
            self.parser.pos = saved;
            return RecoveredHeader::Normal;
        }
        let assignment = self.id().is_ok() && (self.op("+=") || self.op("?=") || self.peek("="));
        self.parser.pos = separator;
        let token = self
            .parser
            .tokens
            .get(separator)
            .map_or("<EOF>", |t| &t.text);
        if assignment {
            let issue = self.diagnostic(source, format!("missing ':' at '{token}'"));
            self.parser.pos = saved;
            return RecoveredHeader::MissingColon(issue);
        }
        let token = if qualified { "::" } else { token };
        let issue = self.diagnostic(source, format!("mismatched input '{token}' expecting ':'"));
        // Leave a terminator or rule marker for synchronization. A separator
        // cannot itself begin the next recovered declaration.
        if qualified {
            self.parser.pos += 2;
        } else if !self.peek(";") && self.next_rule_marker().is_none() {
            self.parser.pos += usize::from(separator < self.parser.tokens.len());
        }
        RecoveredHeader::MissingBody {
            name,
            issue,
            missing_terminator: false,
        }
    }

    fn rule(
        &mut self,
        recovered_header: bool,
        missing_colon: bool,
    ) -> Result<(Located<Rule>, Option<MissingTerminator>), String> {
        let start = self.at();
        let mut annotations = Vec::new();
        while self.peek("@") {
            let start = self.at();
            self.require("@")?;
            let name = self.plain_id()?;
            annotations.push(self.located(start, name.value));
        }
        let kind = if self.eat("terminal") {
            if self.eat("fragment") {
                RuleKind::TerminalFragment
            } else {
                RuleKind::Terminal
            }
        } else if self.eat("enum") {
            RuleKind::Enum
        } else if self.eat("fragment") {
            RuleKind::Fragment
        } else {
            RuleKind::Parser
        };
        let name = self.id()?;
        let parser = matches!(kind, RuleKind::Parser | RuleKind::Fragment);
        let parameters = if parser && self.eat("<") {
            let mut names = Vec::new();
            if !self.peek(">") {
                loop {
                    names.push(self.plain_id()?);
                    if !self.eat(",") {
                        break;
                    }
                }
            }
            self.require(">")?;
            Some(names)
        } else {
            None
        };
        let wildcard = kind == RuleKind::Fragment && self.eat("*");
        let return_type = if !wildcard && kind != RuleKind::TerminalFragment && self.eat("returns")
        {
            Some(self.ty()?)
        } else {
            None
        };
        let hidden = if parser { self.hidden()? } else { None };
        let incomplete_header = !missing_colon
            && self.recover_rules
            && parser
            && return_type.is_some()
            && self.parser.pos == self.parser.tokens.len();
        if !missing_colon && !incomplete_header {
            self.require(":")?;
        }
        let mode = match kind {
            RuleKind::Terminal | RuleKind::TerminalFragment => Mode::Terminal,
            RuleKind::Enum => Mode::Enum,
            _ => Mode::Parser,
        };
        let body_start = self.parser.pos;
        let recovered_empty_body = (recovered_header
            || self.recover_rules && return_type.is_some())
            && mode == Mode::Parser
            && (self.peek(";") || body_start == self.parser.tokens.len());
        let body = if recovered_empty_body {
            let (span, message) = if let Some(token) = self.parser.tokens.get(body_start) {
                (
                    (token.start, token.end),
                    "no viable alternative at input ';'",
                )
            } else {
                (
                    self.final_syntax_token.unwrap_or((self.end(), self.end())),
                    if incomplete_header {
                        "mismatched input '<EOF>' expecting ':'"
                    } else {
                        "no viable alternative at input '<EOF>'"
                    },
                )
            };
            self.body_recovery.push(RecoveryIssue {
                span,
                message: message.into(),
            });
            self.located(self.end(), ElementKind::Sequence(Vec::new()))
        } else {
            match self.expression(mode) {
                Ok(body) => body,
                Err(_) if self.unmarked_boundary.is_some() => {
                    // Keep the declaration available to diagnostic-only linking.
                    self.located(self.end(), ElementKind::Sequence(Vec::new()))
                }
                Err(error)
                    if self.recover_rules
                        && mode == Mode::Parser
                        && self.parser.pos == body_start
                        && error == "Unexpected parser operator"
                        && self.peek("=") =>
                {
                    return Err("no viable alternative at input '='".into());
                }
                Err(error) => return Err(error),
            }
        };
        if std::mem::take(&mut self.split_opening) {
            // With no opening atom, synchronize to the rule terminator,
            // an enclosing closer, or a possible next declaration.
            while !self.peek(";") && !self.peek(")") {
                let Some(token) = self.parser.tokens.get(self.parser.pos) else {
                    break;
                };
                let pos = self.parser.pos;
                let span = (token.start, token.end);
                let identifier = self.id().is_ok();
                self.parser.pos = pos;
                if identifier {
                    let spelling = &self.source[span.0..span.1];
                    self.unmarked_boundary = Some(UnmarkedBoundary {
                        primary: RecoveryIssue {
                            span,
                            message: format!("missing ';' at '{spelling}'").into(),
                        },
                        following: None,
                        continuation: BoundaryContinuation::ResumeHeader,
                    });
                    break;
                }
                self.parser.pos += 1;
            }
        }
        if self.recover_rules && mode == Mode::Parser && self.unmarked_boundary.is_none() {
            let token = self.parser.tokens.get(self.parser.pos);
            let message = match self.stray_body_operator() {
                Some("=") => Some("mismatched input '=' expecting ';'"),
                Some("-") => Some("mismatched input '-' expecting ';'"),
                _ if self.peek(")") => Some("mismatched input ')' expecting ';'"),
                _ => None,
            };
            if let (Some(token), Some(message)) = (token, message) {
                let span = (token.start, token.end);
                if self.peek(")")
                    && self
                        .parser
                        .tokens
                        .get(self.parser.pos + 1)
                        .is_some_and(|next| !next.quoted && next.text == ";")
                {
                    self.body_recovery.push(RecoveryIssue {
                        span,
                        message: "extraneous input ')' expecting ';'".into(),
                    });
                    self.parser.pos += 1;
                } else {
                    self.unmarked_boundary = Some(UnmarkedBoundary {
                        primary: RecoveryIssue {
                            span,
                            message: message.into(),
                        },
                        following: None,
                        continuation: BoundaryContinuation::ResumeHeader,
                    });
                }
            }
        }
        let missing_before =
            if self.unmarked_boundary.is_some() || self.eat(";") || recovered_empty_body {
                None
            } else if let Some(marker) = self.next_rule_marker() {
                Some(MissingTerminator::Before(marker))
            } else if self.recover_rules && self.parser.pos == self.parser.tokens.len() {
                Some(MissingTerminator::AtEof)
            } else {
                return Err("Expected ';'".into());
            };
        let rule = self.located(
            start,
            Rule {
                annotations,
                kind,
                name,
                parameters,
                return_type,
                wildcard,
                hidden,
                body,
            },
        );
        Ok((rule, missing_before))
    }
}
// One lexical reader for complete syntax import and header identity selection.
fn reader(source: &DefinitionSource, limits: SourceLimits) -> Result<Reader<'_>, Diagnostic> {
    let error = |at, message| Diagnostic::at_source(&source.id, at, at.saturating_add(1), message);
    source.validate().map_err(|e| error(0, e))?;
    if source.kind != SourceKind::Xtext {
        return Err(error(0, "Expected Xtext source".into()));
    }
    if source.text.len() > limits.source_bytes {
        return Err(error(0, "Definition size budget exceeded".into()));
    }
    let tokens = lex_syntax(&source.text).map_err(|(at, e)| error(at, e))?;
    Ok(Reader {
        source: &source.text,
        strings: tokens.strings,
        parser: Parser {
            compose_group_cardinalities: false,
            authored_type_alias_spelling: false,
            capture_origins: false,
            allow_keyword_references: false,
            unordered: None,
            explicit_local_scope: false,
            package_imports: Default::default(),
            allow_first_predicates: false,
            allow_constant_guards: false,
            tokens: tokens.tokens,
            quoted_units: Default::default(),
            pos: 0,
            depth: 0,
            aliases: BTreeMap::new(),
            metamodel_imports: false,
            hidden: None,
        },
        depth: 0,
        authored_identifier_offsets: true,
        recover_rules: false,
        unmarked_boundary: None,
        body_recovery: Vec::new(),
        split_opening: false,
        final_syntax_token: tokens.final_syntax_token,
    })
}

/// Read only the source-bound grammar identity, using the same lexical reader.
/// This does not admit or validate the grammar body.
pub fn grammar_name(
    source: &DefinitionSource,
    limits: SourceLimits,
) -> Result<Located<String>, Diagnostic> {
    let mut r = reader(source, limits)?;
    let result = (|| {
        r.require("grammar")?;
        r.qualified(".")
    })();
    result.map_err(|e| Diagnostic::at_source(&source.id, r.at(), r.at().saturating_add(1), e))
}

/// Import complete syntax with exact source identity. Runtime admission remains
/// a separate compiler contract; errors return no syntax tree.
pub fn parse(source: &DefinitionSource, limits: SourceLimits) -> Result<Syntax, Diagnostic> {
    parse_with_identifier_offsets(source, limits, true)
}

pub(crate) fn parse_with_identifier_offsets(
    source: &DefinitionSource,
    limits: SourceLimits,
    authored_identifier_offsets: bool,
) -> Result<Syntax, Diagnostic> {
    parse_source(source, limits, authored_identifier_offsets, false).map(|parsed| parsed.syntax)
}

/// Recover authored declarations around failed rules for admission diagnostics.
/// The reported failures must still reject admission.
pub(crate) fn parse_admission(
    source: &DefinitionSource,
    limits: SourceLimits,
) -> Result<AdmissionSyntax, Diagnostic> {
    parse_source(source, limits, true, true)
}

pub(crate) struct AdmissionSyntax {
    pub syntax: Syntax,
    pub diagnostics: Vec<Diagnostic>,
    pub recovered_headers: BTreeSet<usize>,
}

fn parse_source(
    source: &DefinitionSource,
    limits: SourceLimits,
    authored_identifier_offsets: bool,
    recover_rules: bool,
) -> Result<AdmissionSyntax, Diagnostic> {
    let mut r = reader(source, limits)?;
    r.authored_identifier_offsets = authored_identifier_offsets;
    r.recover_rules = recover_rules;
    let mut diagnostics = Vec::new();
    let mut recovered_headers = BTreeSet::new();
    let result = (|| -> Result<Syntax, String> {
        let grammar_start = r.at();
        r.require("grammar")?;
        let name = r.qualified(".")?;
        let mut parents = Vec::new();
        if r.eat("with") {
            loop {
                parents.push(r.qualified(".")?);
                if !r.eat(",") {
                    break;
                }
            }
        }
        let hidden = r.hidden()?;
        let mut metamodels = Vec::new();
        while r.peek("generate") || r.peek("import") {
            let start = r.at();
            let generated_name = if r.eat("generate") {
                Some(r.id()?)
            } else {
                r.require("import")?;
                None
            };
            let uri = r.string()?;
            let alias = if r.eat("as") { Some(r.id()?) } else { None };
            metamodels.push(r.located(
                start,
                Metamodel {
                    generated_name,
                    uri,
                    alias,
                },
            ));
        }
        let mut rules = Vec::new();
        let mut declarations = 0;
        let mut resume_header = false;
        while r.parser.pos < r.parser.tokens.len() {
            if declarations >= limits.declarations {
                return Err("Declaration budget exceeded".into());
            }
            declarations += 1;
            let recovered = std::mem::take(&mut resume_header);
            let missing_colon = if recovered {
                match r.recovered_header(&source.id) {
                    RecoveredHeader::Normal => false,
                    RecoveredHeader::MissingColon(issue) => {
                        diagnostics.push(issue);
                        true
                    }
                    RecoveredHeader::MissingBody {
                        name,
                        issue,
                        missing_terminator,
                    } => {
                        diagnostics.push(issue);
                        recovered_headers.insert(name.start);
                        rules.push(Reader::bodyless_parser_rule(name));
                        resume_header = r.resync_rule_header();
                        if missing_terminator && resume_header {
                            let token = &r.parser.tokens[r.parser.pos];
                            diagnostics.push(r.diagnostic(
                                &source.id,
                                format!("missing ';' at '{}'", token.text),
                            ));
                        }
                        continue;
                    }
                }
            } else {
                false
            };
            let rule = r.rule(recovered, missing_colon);
            for issue in r.body_recovery.drain(..) {
                diagnostics.push(Diagnostic::at_source(
                    &source.id,
                    issue.span.0,
                    issue.span.1,
                    issue.message,
                ));
            }
            if let Some(boundary) = r.unmarked_boundary.take() {
                for issue in std::iter::once(boundary.primary).chain(boundary.following) {
                    diagnostics.push(Diagnostic::at_source(
                        &source.id,
                        issue.span.0,
                        issue.span.1,
                        issue.message,
                    ));
                }
                if let Ok((rule, _)) = rule {
                    if recovered {
                        recovered_headers.insert(rule.start);
                    }
                    rules.push(rule);
                }
                match boundary.continuation {
                    BoundaryContinuation::SkipRule => r.skip_failed_rule(),
                    BoundaryContinuation::ResumeHeader => resume_header = r.resync_rule_header(),
                    BoundaryContinuation::ReturnKeyword => {
                        r.require("returns")?;
                        resume_header = r.resync_rule_header();
                    }
                    BoundaryContinuation::ReturnColon => {
                        r.require(":")?;
                        resume_header = r.resync_rule_header();
                    }
                }
                continue;
            }
            match rule {
                Ok((rule, missing_before)) => {
                    if recovered {
                        recovered_headers.insert(rule.start);
                    }
                    rules.push(rule);
                    match missing_before {
                        Some(MissingTerminator::Before(marker)) => diagnostics
                            .push(r.diagnostic(&source.id, format!("missing ';' at '{marker}'"))),
                        Some(MissingTerminator::AtEof) => {
                            // EOF is reported on the final authored token,
                            // including a trailing hidden token when present.
                            let (start, end) = r
                                .final_syntax_token
                                .unwrap_or_else(|| (r.at(), r.at().saturating_add(1)));
                            diagnostics.push(Diagnostic::at_source(
                                &source.id,
                                start,
                                end,
                                "mismatched input '<EOF>' expecting ';'",
                            ));
                        }
                        None => {}
                    }
                }
                Err(error) if recover_rules => {
                    diagnostics.push(r.diagnostic(&source.id, error));
                    r.skip_failed_rule();
                }
                Err(error) => return Err(error),
            }
        }
        if rules.is_empty() && diagnostics.is_empty() {
            return Err("Grammar requires a rule".into());
        }
        Ok(Syntax {
            start: grammar_start,
            end: r.end(),
            source_bytes: source.text.len(),
            source: source.id.clone(),
            name,
            parents,
            hidden,
            metamodels,
            rules,
        })
    })();
    Ok(AdmissionSyntax {
        syntax: result.map_err(|message| {
            if recover_rules {
                r.diagnostic(&source.id, message)
            } else {
                // Strict syntax readers preserve the historical one-byte
                // location used by existing archive compilation profiles.
                let start = r.at();
                Diagnostic::at_source(&source.id, start, start.saturating_add(1), message)
            }
        })?,
        diagnostics,
        recovered_headers,
    })
}
