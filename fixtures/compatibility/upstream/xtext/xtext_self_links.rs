//! Explicit scope and package identities for the Xtext self-hosting comparison.

use intersect_model::{
    core::{
        frozen::{
            ClassId, DefaultItem, Defaults, FeatureId, FrozenError, FrozenStore, ImplicitObject,
            ImplicitValue, Implicits, LinkValue, LinkView, Metamodel, ModelBuilder, ObjId,
        },
        storage::ModelRead,
    },
    definitions::{
        bundle::{DefinitionBundle, SourceKind},
        compiler::standard_datatype_source_id,
        ecore::{Document, ECORE, Node, XSI},
    },
};
use intersect_text::{
    UnresolvedReference,
    grammar::syntax::RuleKind,
    inference::{ClassifierKind, GrammarInference},
};
use std::collections::{BTreeMap, BTreeSet};

struct GrammarScope {
    root: ObjId,
    name: String,
    rules: BTreeMap<String, ObjId>,
}

pub(super) struct Projection<'a> {
    pub prefix: &'a str,
    pub root: &'a str,
    pub authored: &'a [UnresolvedReference],
}

pub(super) fn link_self(
    store: FrozenStore,
    originals: &DefinitionBundle,
    inference: &[GrammarInference],
    projections: &[Projection<'_>],
) -> Result<Vec<String>, String> {
    let metamodel = store.metamodel().clone();
    let rows: BTreeMap<_, _> = store
        .page(None, 8_193)?
        .into_iter()
        .map(|(_, row)| (row.id.clone(), row))
        .collect();
    let mut builder = store.into_builder().map_err(|e| e.to_string())?;
    let mut identities = BTreeMap::new();
    let mut grammars = BTreeMap::new();
    for row in rows.values() {
        if metamodel.schema().declarations[&row.class].name != "Grammar" {
            continue;
        }
        let root = builder.lookup(&row.id).ok_or("Missing model grammar")?;
        let name = row.values["name"].as_str().ok_or("Missing grammar name")?;
        identities.insert(root, format!("grammar:{name}"));
        for (index, import) in row.values["metamodelDeclarations"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let import = import
                .as_str()
                .ok_or("Invalid metamodel declaration identity")?;
            let id = builder
                .lookup(import)
                .ok_or("Missing metamodel declaration")?;
            identities.insert(id, format!("metamodel:{name}::{index}"));
        }
        let mut rules = BTreeMap::new();
        for rule in row.values["rules"]
            .as_array()
            .ok_or("Missing grammar rules")?
        {
            let rule = rule.as_str().ok_or("Invalid rule identity")?;
            let target = rows.get(rule).ok_or("Missing model rule")?;
            let name_of_rule = target.values["name"].as_str().ok_or("Missing rule name")?;
            let id = builder.lookup(rule).ok_or("Missing builder rule")?;
            if rules.insert(name_of_rule.to_owned(), id).is_some() {
                return Err(format!("Duplicate rule {name_of_rule} in {name}"));
            }
            identities.insert(id, format!("rule:{name}::{name_of_rule}"));
        }
        grammars.insert(
            row.resource.as_str(),
            GrammarScope {
                root,
                name: name.to_owned(),
                rules,
            },
        );
    }
    let mut packages = BTreeMap::new();
    let mut classifiers = BTreeMap::new();
    let mut enum_literals = BTreeMap::new();
    for source in originals
        .sources
        .iter()
        .filter(|source| source.kind == SourceKind::Ecore)
    {
        let document = Document::parse(source.clone()).map_err(|e| e.to_string())?;
        let root = &document.root;
        let namespace = attribute(root, None, "nsURI")?;
        let fields = (
            attribute(root, None, "name")?,
            namespace,
            optional_attribute(root, None, "nsPrefix"),
        );
        let declarations: Vec<_> = root
            .children
            .iter()
            .filter(|node| node.name.local == "eClassifiers")
            .collect();
        let members = declarations
            .iter()
            .map(|node| {
                let kind = attribute(node, Some(XSI), "type")?
                    .rsplit(':')
                    .next()
                    .ok_or("Missing classifier kind")?;
                Ok((kind, attribute(node, None, "name")?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        add_package(
            &mut builder,
            fields,
            &members,
            &mut packages,
            &mut classifiers,
            &mut identities,
        )?;
        for (&(kind, name), node) in members.iter().zip(declarations) {
            if kind == "EEnum" {
                let enumeration = classifiers[namespace][name];
                let literals = node
                    .children
                    .iter()
                    .filter(|node| node.name.local == "eLiterals")
                    .map(|node| {
                        let name = attribute(node, None, "name")?;
                        let literal = optional_attribute(node, None, "literal");
                        let value = optional_attribute(node, None, "value")
                            .unwrap_or("0")
                            .parse::<i32>()
                            .map_err(|error| {
                                format!("Invalid enum literal value for {name}: {error}")
                            })?;
                        Ok((name, literal, value))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                enum_literals.insert(
                    enumeration,
                    add_enum_literals(
                        &mut builder,
                        enumeration,
                        namespace,
                        name,
                        literals,
                        &mut identities,
                    )?,
                );
            }
        }
    }
    for generated in inference.iter().flat_map(|grammar| &grammar.metamodels) {
        let members = generated
            .classifiers
            .iter()
            .map(|classifier| {
                let kind = match classifier.kind {
                    ClassifierKind::Class => "EClass",
                    ClassifierKind::Enumeration => "EEnum",
                    ClassifierKind::Datatype => "EDataType",
                };
                (kind, classifier.id.name.as_str())
            })
            .collect::<Vec<_>>();
        add_package(
            &mut builder,
            (
                &generated.name,
                &generated.namespace,
                Some(generated.alias.as_deref().unwrap_or(&generated.name)),
            ),
            &members,
            &mut packages,
            &mut classifiers,
            &mut identities,
        )?;
        for classifier in &generated.classifiers {
            if classifier.kind == ClassifierKind::Enumeration {
                let enumeration = classifiers[&generated.namespace][&classifier.id.name];
                let declared = classifier.literals.iter().map(|literal| {
                    (
                        literal.name.as_str(),
                        Some(literal.literal.as_str()),
                        literal.value,
                    )
                });
                let literals = add_enum_literals(
                    &mut builder,
                    enumeration,
                    &generated.namespace,
                    &classifier.id.name,
                    declared,
                    &mut identities,
                )?;
                enum_literals.insert(enumeration, literals);
            }
        }
    }
    let mut enum_rules = BTreeMap::new();
    for report in inference {
        let scope = grammars
            .get(report.source.uri.as_str())
            .ok_or("Missing inferred grammar")?;
        for (name, binding) in &report.rules {
            if binding.kind == RuleKind::Enum
                && let Some(target) = &binding.target
            {
                enum_rules.insert(
                    scope.rules[name],
                    classifiers[&target.namespace][&target.name],
                );
            }
        }
    }
    // The Xtext linker marks qualified calls so later overrides do not
    // retarget them. Preserve the authored qualification in the projection.
    let mut shorthand_calls = BTreeSet::new();
    for call in projections
        .iter()
        .flat_map(|projection| projection.authored)
    {
        if call.feature != "rule" || !(call.spelling.contains('.') || call.spelling == "super") {
            continue;
        }
        let owner = builder
            .lookup(&call.owner)
            .ok_or("Missing qualified rule call")?;
        if call.spelling == "super" {
            shorthand_calls.insert(owner);
            continue;
        }
        let declaration = &rows[&call.owner];
        let feature = metamodel
            .class(&declaration.class)
            .and_then(|class| metamodel.feature(class, "explicitlyCalled"))
            .ok_or("Missing qualified rule call flag")?;
        builder
            .set_attribute(owner, feature, true.into())
            .map_err(|error| error.to_string())?;
    }
    let project = |view: &LinkView<'_>, owner, field: FeatureId, spelling: &str| {
        let resource = view.resource(owner).ok_or(FrozenError::UnknownObject)?;
        let grammar = grammars.get(resource).ok_or(FrozenError::UnknownObject)?;
        match metamodel.feature_name(field) {
            "usedGrammars" => Ok(grammars
                .values()
                .find(|grammar| grammar.name == spelling)
                .map(|grammar| grammar.root)),
            "ePackage" => Ok(packages.get(spelling).copied()),
            "rule" | "hiddenTokens" => {
                if let Some((qualifier, name)) = spelling.rsplit_once('.') {
                    if qualifier == "super" {
                        let Some(parent) = grammar_parent(view, grammar.root)? else {
                            return Ok(None);
                        };
                        return visible_rule(view, parent, name);
                    }
                    return Ok(grammars
                        .values()
                        .find(|grammar| grammar.name == qualifier)
                        .and_then(|grammar| grammar.rules.get(name))
                        .copied());
                }
                let local = visible_rule(view, grammar.root, spelling)?;
                if local.is_some() || spelling != "super" || metamodel.feature_name(field) != "rule"
                {
                    return Ok(local);
                }
                let Some(parent) = grammar_parent(view, grammar.root)? else {
                    return Ok(None);
                };
                let Some(declaration) = containing_rule(view, owner, grammar.root) else {
                    return Ok(None);
                };
                visible_rule(view, parent, declaration_name(view, declaration)?)
            }
            "parameter" => {
                let class = view.class(owner).ok_or(FrozenError::UnknownClass)?;
                let declaration = &metamodel.schema().declarations[metamodel.class_key(class)];
                let target = if declaration.name == "NamedArgument" {
                    let (call, _) = view.container(owner).ok_or(FrozenError::UnknownObject)?;
                    let [callee] = targets(view, call, "rule")?[..] else {
                        return Ok(None);
                    };
                    Some(callee)
                } else {
                    containing_rule(view, owner, grammar.root)
                };
                let Some(target) = target else {
                    return Ok(None);
                };
                for parameter in targets(view, target, "parameters")? {
                    if declaration_name(view, parameter)? == spelling {
                        return Ok(Some(parameter));
                    }
                }
                Ok(None)
            }
            "metamodel" => find_import(view, grammar.root, spelling),
            "enumLiteral" => {
                let mut ancestor = owner;
                while let Some((parent, _)) = view.container(ancestor) {
                    if let Some(enumeration) = enum_rules.get(&parent) {
                        return Ok(enum_literals
                            .get(enumeration)
                            .and_then(|items| items.get(spelling))
                            .copied());
                    }
                    ancestor = parent;
                }
                Ok(None)
            }
            "classifier" => {
                let import = match targets(view, owner, "metamodel")?.as_slice() {
                    [declared] => Some(*declared),
                    [] => find_import(view, grammar.root, "")?,
                    _ => return Err(FrozenError::Ambiguous(spelling.into())),
                };
                let Some(import) = import else {
                    return Ok(None);
                };
                let [package] = targets(view, import, "ePackage")?[..] else {
                    return Ok(None);
                };
                let class = view.class(package).ok_or(FrozenError::UnknownClass)?;
                let ns_uri = metamodel
                    .feature(class, "nsURI")
                    .ok_or(FrozenError::UnknownFeature)?;
                let namespace = view
                    .str(package, ns_uri)
                    .ok_or(FrozenError::UnknownObject)?;
                Ok(classifiers
                    .get(namespace)
                    .and_then(|items| items.get(spelling))
                    .copied())
            }
            _ => Ok(None),
        }
    };
    let completion = Completion::new(
        &metamodel,
        &grammars,
        inference,
        &classifiers,
        shorthand_calls,
    )?;
    let model = builder
        .link(&project)
        .and_then(|linked| linked.complete_implicit(&completion))
        .and_then(|linked| linked.complete_defaults(&completion))
        .and_then(|linked| linked.validate())
        .map_err(|e| format!("{e:?}"))?;
    let elements = FrozenStore::from_model(model.clone())
        .into_model()?
        .elements
        .into_iter()
        .map(|element| (element.id.clone(), element))
        .collect();
    let mut rows = Vec::new();
    for projection in projections {
        project_linked(&model, &elements, &identities, projection, &mut rows)?;
    }
    Ok(rows)
}

fn project_linked(
    model: &intersect_model::core::frozen::Model,
    elements: &BTreeMap<String, intersect_model::core::model::Element>,
    identities: &BTreeMap<ObjId, String>,
    projection: &Projection<'_>,
    rows: &mut Vec<String>,
) -> Result<(), String> {
    let metamodel = model.metamodel();
    let mut paths = BTreeMap::new();
    let start = rows.len();
    super::project_containment(
        metamodel.schema(),
        elements,
        &mut paths,
        projection.root,
        "/",
        rows,
    )?;
    let root_resource = &elements[projection.root].resource;
    assert_eq!(
        paths.len(),
        elements
            .values()
            .filter(|element| &element.resource == root_resource)
            .count(),
        "Uncontained objects in {root_resource}",
    );
    let prefix = projection.prefix;
    let linked_prefix = format!("{prefix}linked-");
    for row in &mut rows[start..] {
        row.insert_str(0, &linked_prefix);
    }
    let authored: BTreeSet<_> = projection
        .authored
        .iter()
        .map(|reference| {
            (
                reference.owner.as_str(),
                reference.feature.as_str(),
                reference.index.unwrap_or(0),
            )
        })
        .collect();
    let mut references = Vec::new();
    let mut located = 0;
    for (&id, path) in &paths {
        let owner = model.lookup(id).ok_or("Missing linked reference owner")?;
        for (name, field) in metamodel.schema().features(owner.class_key())? {
            if !field.reference || field.containment || field.derived || field.transient {
                continue;
            }
            let feature = owner
                .feature(&name)
                .ok_or("Missing linked reference field")?;
            for (index, target) in owner.refs(feature).enumerate() {
                let kind = if authored.contains(&(id, name.as_str(), index)) {
                    located += 1;
                    "reference"
                } else {
                    "implicit-reference"
                };
                let identity = paths
                    .get(target.identity())
                    .or_else(|| identities.get(&target.id()))
                    .ok_or("Missing linked reference display identity")?;
                references.push(format!(
                    "{prefix}{kind}\t{path}\t{name}\t{index}\t{identity}"
                ));
            }
        }
    }
    assert_eq!(
        located,
        authored.len(),
        "Authored reference inventory differs"
    );
    references.sort();
    rows.extend(references);
    Ok(())
}

struct Completion {
    rule_type: FeatureId,
    terminal: FeatureId,
    enum_keyword: FeatureId,
    metamodel: FeatureId,
    classifier: FeatureId,
    rule: FeatureId,
    explicitly_called: FeatureId,
    argument_parameter: FeatureId,
    type_ref: ClassId,
    rule_call: ClassId,
    keyword: ClassId,
    keyword_value: FeatureId,
    inferred: BTreeMap<ObjId, ObjId>,
    shorthand_calls: BTreeSet<ObjId>,
    grammar_roots: BTreeMap<String, ObjId>,
}

impl Completion {
    fn new(
        metamodel: &Metamodel,
        grammars: &BTreeMap<&str, GrammarScope>,
        inference: &[GrammarInference],
        classifiers: &BTreeMap<String, BTreeMap<String, ObjId>>,
        shorthand_calls: BTreeSet<ObjId>,
    ) -> Result<Self, String> {
        let class = |name| {
            let declaration = metamodel
                .schema()
                .declarations
                .iter()
                .find(|(_, decl)| decl.namespace == super::XTEXT && decl.name == name)
                .ok_or_else(|| format!("Missing Xtext class {name}"))?;
            metamodel
                .class(declaration.0)
                .ok_or_else(|| format!("Missing runtime class {name}"))
        };
        let member = |class, field: &str| {
            metamodel
                .feature(class, field)
                .ok_or_else(|| format!("Missing runtime feature {field}"))
        };
        let type_ref = class("TypeRef")?;
        let rule_call = class("RuleCall")?;
        let keyword = class("Keyword")?;
        let mut inferred = BTreeMap::new();
        for grammar in inference {
            let scope = grammars
                .get(grammar.source.uri.as_str())
                .ok_or("Missing inferred grammar")?;
            for (name, binding) in &grammar.rules {
                if binding.implicit
                    && let Some(target) = &binding.target
                {
                    let rule = scope
                        .rules
                        .get(name)
                        .ok_or_else(|| format!("Missing inferred rule {name}"))?;
                    let classifier = classifiers
                        .get(&target.namespace)
                        .and_then(|types| types.get(&target.name))
                        .ok_or_else(|| format!("Missing inferred return {}", target.identity()))?;
                    inferred.insert(*rule, *classifier);
                }
            }
        }
        Ok(Self {
            rule_type: member(class("AbstractRule")?, "type")?,
            terminal: member(class("CrossReference")?, "terminal")?,
            enum_keyword: member(class("EnumLiteralDeclaration")?, "literal")?,
            metamodel: member(type_ref, "metamodel")?,
            classifier: member(type_ref, "classifier")?,
            rule: member(rule_call, "rule")?,
            explicitly_called: member(rule_call, "explicitlyCalled")?,
            argument_parameter: member(class("NamedArgument")?, "parameter")?,
            type_ref,
            rule_call,
            keyword,
            keyword_value: member(keyword, "value")?,
            inferred,
            shorthand_calls,
            grammar_roots: grammars
                .iter()
                .map(|(&uri, scope)| (uri.to_owned(), scope.root))
                .collect(),
        })
    }
}

impl Implicits for Completion {
    fn features(&self) -> Vec<FeatureId> {
        vec![self.rule_type, self.terminal, self.enum_keyword]
    }

    fn objects(
        &self,
        view: &LinkView<'_>,
        owner: ObjId,
        feature: FeatureId,
    ) -> Result<Vec<ImplicitObject>, FrozenError> {
        if feature == self.enum_keyword {
            if !targets(view, owner, "literal")?.is_empty() {
                return Ok(Vec::new());
            }
            let [target] = targets(view, owner, "enumLiteral")?[..] else {
                return Ok(Vec::new());
            };
            let class = view.class(target).ok_or(FrozenError::UnknownClass)?;
            let text = |field| {
                let field = view.metamodel().feature(class, field)?;
                view.str(target, field)
            };
            let spelling = text("literal")
                .or_else(|| text("name"))
                .ok_or(FrozenError::UnknownObject)?;
            return Ok(vec![ImplicitObject {
                class: self.keyword,
                values: vec![(
                    self.keyword_value,
                    vec![ImplicitValue::Value(spelling.into())],
                )],
            }]);
        }
        let (class, field, target) = if feature == self.rule_type {
            let Some(&target) = self.inferred.get(&owner) else {
                return Ok(Vec::new());
            };
            (self.type_ref, self.classifier, target)
        } else {
            if !targets(view, owner, "terminal")?.is_empty() {
                return Ok(Vec::new());
            }
            let uri = view.resource(owner).ok_or(FrozenError::UnknownObject)?;
            let root = *self
                .grammar_roots
                .get(uri)
                .ok_or(FrozenError::UnknownObject)?;
            let id = visible_rule(view, root, "ID")?
                .ok_or_else(|| FrozenError::Scope(format!("No visible ID rule in {uri}")))?;
            (self.rule_call, self.rule, id)
        };
        Ok(vec![ImplicitObject {
            class,
            values: vec![(field, vec![ImplicitValue::Ref(target)])],
        }])
    }
}

impl Defaults for Completion {
    fn features(&self) -> Vec<FeatureId> {
        vec![
            self.metamodel,
            self.explicitly_called,
            self.argument_parameter,
        ]
    }

    fn values(
        &self,
        view: &LinkView<'_>,
        owner: ObjId,
        feature: FeatureId,
    ) -> Result<Vec<DefaultItem>, FrozenError> {
        if feature == self.explicitly_called {
            if self.shorthand_calls.contains(&owner)
                && let [rule] = targets(view, owner, "rule")?[..]
                && declaration_name(view, rule)? != "super"
            {
                return Ok(vec![DefaultItem::Value(true.into())]);
            }
            return Ok(Vec::new());
        }
        if feature == self.argument_parameter {
            if !targets(view, owner, "parameter")?.is_empty() {
                return Ok(Vec::new());
            }
            let (call, _) = view.container(owner).ok_or(FrozenError::UnknownObject)?;
            let [callee] = targets(view, call, "rule")?[..] else {
                return Ok(Vec::new());
            };
            let index = targets(view, call, "arguments")?
                .iter()
                .position(|&argument| argument == owner)
                .ok_or(FrozenError::UnknownObject)?;
            let parameters = targets(view, callee, "parameters")?;
            return Ok(parameters
                .get(index)
                .copied()
                .map(DefaultItem::Object)
                .into_iter()
                .collect());
        }
        let [classifier] = targets(view, owner, "classifier")?[..] else {
            return Ok(Vec::new());
        };
        let (package, _) = view
            .container(classifier)
            .ok_or(FrozenError::UnknownObject)?;
        let uri = view.resource(owner).ok_or(FrozenError::UnknownObject)?;
        let root = *self
            .grammar_roots
            .get(uri)
            .ok_or(FrozenError::UnknownObject)?;
        let import = visible_declaration(view, root, |root| {
            let mut import = None;
            for declaration in targets(view, root, "metamodelDeclarations")? {
                if targets(view, declaration, "ePackage")?.as_slice() == [package]
                    && import.replace(declaration).is_some()
                {
                    return Err(FrozenError::Ambiguous("implicit TypeRef metamodel".into()));
                }
            }
            Ok(import)
        })?;
        Ok(import.into_iter().map(DefaultItem::Object).collect())
    }
}

fn grammar_parent(view: &LinkView<'_>, root: ObjId) -> Result<Option<ObjId>, FrozenError> {
    match targets(view, root, "usedGrammars")?.as_slice() {
        [] => Ok(None),
        [parent] => Ok(Some(*parent)),
        _ => Err(FrozenError::Ambiguous("parent grammar".into())),
    }
}

fn visible_declaration(
    view: &LinkView<'_>,
    mut root: ObjId,
    find_local: impl Fn(ObjId) -> Result<Option<ObjId>, FrozenError>,
) -> Result<Option<ObjId>, FrozenError> {
    let mut visited = BTreeSet::new();
    while visited.insert(root) {
        if let Some(found) = find_local(root)? {
            return Ok(Some(found));
        }
        let Some(parent) = grammar_parent(view, root)? else {
            return Ok(None);
        };
        root = parent;
    }
    Err(FrozenError::Scope("Cyclic grammar inheritance".into()))
}

fn visible_rule(
    view: &LinkView<'_>,
    root: ObjId,
    name: &str,
) -> Result<Option<ObjId>, FrozenError> {
    visible_declaration(view, root, |root| {
        for rule in targets(view, root, "rules")? {
            if declaration_name(view, rule)? == name {
                return Ok(Some(rule));
            }
        }
        Ok(None)
    })
}

fn declaration_name<'a>(view: &LinkView<'a>, rule: ObjId) -> Result<&'a str, FrozenError> {
    let class = view.class(rule).ok_or(FrozenError::UnknownClass)?;
    let field = view
        .metamodel()
        .feature(class, "name")
        .ok_or(FrozenError::UnknownFeature)?;
    view.str(rule, field).ok_or(FrozenError::UnknownObject)
}

fn containing_rule(view: &LinkView<'_>, mut object: ObjId, grammar: ObjId) -> Option<ObjId> {
    while let Some((container, _)) = view.container(object) {
        if container == grammar {
            return Some(object);
        }
        object = container;
    }
    None
}

fn targets(view: &LinkView<'_>, owner: ObjId, field: &str) -> Result<Vec<ObjId>, FrozenError> {
    let class = view.class(owner).ok_or(FrozenError::UnknownClass)?;
    let feature = view
        .metamodel()
        .feature(class, field)
        .ok_or(FrozenError::UnknownFeature)?;
    let scope_error =
        |e: intersect_model::core::frozen::LinkError| FrozenError::Scope(e.to_string());
    match view.value(owner, feature).map_err(scope_error)? {
        Some(LinkValue::Ref(target)) => Ok(vec![target]),
        Some(LinkValue::Many(count)) => (0..count)
            .map(
                |index| match view.item(owner, feature, index).map_err(scope_error)? {
                    Some(LinkValue::Ref(target)) => Ok(target),
                    _ => Err(FrozenError::UnknownObject),
                },
            )
            .collect(),
        _ => Ok(Vec::new()),
    }
}

fn find_import(
    view: &LinkView<'_>,
    root: ObjId,
    alias: &str,
) -> Result<Option<ObjId>, FrozenError> {
    let mut target = None;
    for import in targets(view, root, "metamodelDeclarations")? {
        let class = view.class(import).ok_or(FrozenError::UnknownClass)?;
        let feature = view
            .metamodel()
            .feature(class, "alias")
            .ok_or(FrozenError::UnknownFeature)?;
        if view.str(import, feature).unwrap_or_default() == alias
            && target.replace(import).is_some()
        {
            return Err(FrozenError::Ambiguous(alias.into()));
        }
    }
    Ok(target)
}

fn attribute<'a>(
    element: &'a Node,
    namespace: Option<&str>,
    name: &str,
) -> Result<&'a str, String> {
    optional_attribute(element, namespace, name)
        .ok_or_else(|| format!("Missing Ecore attribute {name}"))
}

fn optional_attribute<'a>(
    element: &'a Node,
    namespace: Option<&str>,
    name: &str,
) -> Option<&'a str> {
    element
        .attributes
        .iter()
        .find(|attr| attr.name.namespace.as_deref() == namespace && attr.name.local == name)
        .map(|attr| attr.value.as_str())
}

fn add_package(
    builder: &mut ModelBuilder,
    (name, namespace, prefix): (&str, &str, Option<&str>),
    members: &[(&str, &str)],
    packages: &mut BTreeMap<String, ObjId>,
    classifiers: &mut BTreeMap<String, BTreeMap<String, ObjId>>,
    identities: &mut BTreeMap<ObjId, String>,
) -> Result<(), String> {
    let metamodel = builder.metamodel().clone();
    let class = |name| {
        let key = metamodel
            .schema()
            .class_key(standard_datatype_source_id(), ECORE, name)?;
        metamodel
            .class(key)
            .ok_or_else(|| format!("Missing runtime class {name}"))
    };
    let field = |class: ClassId, name| {
        metamodel
            .feature(class, name)
            .ok_or_else(|| format!("Missing runtime feature {name}"))
    };
    let package_type = class("EPackage")?;
    let package_id = format!("package:{namespace}");
    let package = builder
        .create(&package_id, package_type, namespace)
        .map_err(|e| e.to_string())?;
    identities.insert(package, package_id);
    if packages.insert(namespace.to_owned(), package).is_some() {
        return Err(format!("Duplicate Ecore package {namespace}"));
    }
    for (name, value) in [
        ("name", Some(name)),
        ("nsURI", Some(namespace)),
        ("nsPrefix", prefix),
    ] {
        let Some(value) = value else {
            continue;
        };
        builder
            .set_str(package, field(package_type, name)?, value)
            .map_err(|e| e.to_string())?;
    }
    let factory = builder
        .create(
            &format!("{namespace}#factory"),
            class("EFactory")?,
            namespace,
        )
        .map_err(|e| e.to_string())?;
    builder
        .add_ref(package, field(package_type, "eFactoryInstance")?, factory)
        .map_err(|e| e.to_string())?;
    let package_classifiers = field(package_type, "eClassifiers")?;
    let inventory = classifiers.entry(namespace.to_owned()).or_default();
    for &(kind, name) in members {
        let class = class(kind)?;
        let identity = format!("{namespace}#//{name}");
        let object = builder
            .create(&identity, class, namespace)
            .map_err(|e| e.to_string())?;
        builder
            .set_str(object, field(class, "name")?, name)
            .map_err(|e| e.to_string())?;
        builder
            .add_ref(package, package_classifiers, object)
            .map_err(|e| e.to_string())?;
        inventory.insert(name.to_owned(), object);
        identities.insert(object, identity);
    }
    Ok(())
}

fn add_enum_literals<'a>(
    builder: &mut ModelBuilder,
    enumeration: ObjId,
    namespace: &str,
    enumeration_name: &str,
    declared: impl IntoIterator<Item = (&'a str, Option<&'a str>, i32)>,
    identities: &mut BTreeMap<ObjId, String>,
) -> Result<BTreeMap<String, ObjId>, String> {
    let metamodel = builder.metamodel().clone();
    let class = |name| {
        let key = metamodel
            .schema()
            .class_key(standard_datatype_source_id(), ECORE, name)?;
        metamodel
            .class(key)
            .ok_or_else(|| format!("Missing runtime class {name}"))
    };
    let field = |class, name| {
        metamodel
            .feature(class, name)
            .ok_or_else(|| format!("Missing runtime feature {name}"))
    };
    let literal_type = class("EEnumLiteral")?;
    let name_field = field(literal_type, "name")?;
    let value_field = field(literal_type, "value")?;
    let literal_field = field(literal_type, "literal")?;
    let literals_field = field(class("EEnum")?, "eLiterals")?;
    let mut literals = BTreeMap::new();
    for (name, literal, value) in declared {
        let id = format!("{namespace}#//{enumeration_name}/{name}");
        let object = builder
            .create(&id, literal_type, namespace)
            .map_err(|e| e.to_string())?;
        builder
            .set_str(object, name_field, name)
            .map_err(|e| e.to_string())?;
        builder
            .set_attribute(object, value_field, value.into())
            .map_err(|e| e.to_string())?;
        if let Some(literal) = literal {
            builder
                .set_str(object, literal_field, literal)
                .map_err(|e| e.to_string())?;
        }
        builder
            .add_ref(enumeration, literals_field, object)
            .map_err(|e| e.to_string())?;
        literals.insert(name.into(), object);
        identities.insert(object, id);
    }
    Ok(literals)
}
