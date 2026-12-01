//! Candidate binding for the completed-model redefinition lookup replay.
//! The Pilot pack's construction and validation use their original bindings.

use intersect_kerml::kerml_bindings::{RESOLUTION_URI, SOURCE_LIMITS, compile_limits};
use intersect_model::definitions::{
    bundle::{DefinitionBundle, DefinitionSource},
    rcore_scope::{VerifiedScope, compile_scope_with_source_limits, source_scope_bindings},
};

const DIRECT_BINARY_LOOKUP: &str =
    "let binary = binary_library(t).flatMap(|g| visible(g, name, Sequence([ns]), skip));";

const COMPLETED_BINARY_LOOKUP: &str = "let binary = binary_library(t)
        .reject(|g| reaches_binary_default(t, g, Sequence([ns])))
        .flatMap(|g| visible(g, name, Sequence([ns]), skip));";

const REACHES_BINARY_DEFAULT: &str = "
fn reaches_binary_default(t:k.Type, target:k.Namespace, visited:Sequence<k.Namespace>)->Bool {
  let next = Sequence(implied_generals(t).reject(|g| visited.contains(g)));
  next.contains(target) || next.selectByKind::<k.Type>().exists(|g|
    binary_library(g).contains(target) || reaches_binary_default(g, target, visited.concat(Sequence([g]))))
}
";

pub fn compile(bundle: &DefinitionBundle) -> Result<(DefinitionBundle, VerifiedScope), String> {
    let base = bundle
        .sources
        .iter()
        .find(|source| source.id.uri == RESOLUTION_URI)
        .ok_or("Missing KerML name-resolution source")?;
    let selector = "bind scope k.Redefinition.redefinedFeature = redefined_feature;";
    let index = base
        .text
        .lines()
        .filter(|line| line.starts_with("bind scope "))
        .position(|line| line == selector)
        .ok_or("Missing redefinition scope selector")?;
    if base.text.matches(DIRECT_BINARY_LOOKUP).count() != 1 {
        return Err("KerML direct binary lookup differs from the recorded candidate".into());
    }
    let mut text = base
        .text
        .replace(DIRECT_BINARY_LOOKUP, COMPLETED_BINARY_LOOKUP);
    text.push_str(REACHES_BINARY_DEFAULT);
    let mut source = DefinitionSource::new("probe:/completed-kerml-scope.rcore", base.kind, text);
    source.dependencies = base.dependencies.clone();
    let selectors = source_scope_bindings(&source, SOURCE_LIMITS)
        .map_err(|errors| format!("Read completed scope selectors: {errors:?}"))?;
    let declaration = selectors
        .get(index)
        .ok_or("Missing completed scope declaration")?
        .declaration;

    let id = source.id.clone();
    let mut candidate = bundle.clone();
    candidate.sources.push(source);
    let binding = compile_scope_with_source_limits(
        &candidate,
        &id,
        declaration,
        &compile_limits(),
        SOURCE_LIMITS,
    )
    .map_err(|errors| format!("Compile completed scope: {errors:?}"))?;
    Ok((candidate, binding))
}
