//! Host-only admission probe for the original Pilot grammar and metamodel sources.
use intersect_model::definitions::bundle::DefinitionBundle;
use intersect_model::definitions::bundle::DefinitionSource;
use intersect_model::definitions::bundle::SourceKind;
use intersect_model::definitions::ecore::ParseLimits;
use intersect_text::grammar::Profile;
use intersect_text::ordinary;
use intersect_text::package::{BundleCompilation, CompilationSourcePolicy};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Usage: inspect_pinned_kerml PILOT_ROOT [--sysml] [PROFILE]")?,
    );
    let mut profile = None;
    let mut sysml = false;
    for option in std::env::args().skip(2) {
        match option.as_str() {
            "--sysml" if !sysml => sysml = true,
            "--validated-syntax" if profile.is_none() => profile = Some(Profile::NativeV14),
            "--native-v21" if profile.is_none() => profile = Some(Profile::NativeV21),
            "--native-v82" if profile.is_none() => profile = Some(Profile::NativeV82),
            _ => return Err(format!("Unknown or duplicate pinned probe option: {option}").into()),
        }
    }
    let profile = profile.unwrap_or(Profile::NativeV11);
    let read = |path: &str, kind, expected: &str| -> Result<DefinitionSource, std::io::Error> {
        let source = DefinitionSource::new(path, kind, std::fs::read_to_string(root.join(path))?);
        if source.id.sha256 != expected {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Pinned source digest mismatch: {path}"),
            ));
        }
        Ok(source)
    };
    let ecore = read(
        "org.omg.sysml/model/SysML.ecore",
        SourceKind::Ecore,
        "22719934c65588180fc19658f8a7c891cb209458e4027bf90ddf005c80ddc17f",
    )?;
    let mut base = read(
        "org.omg.kerml.expressions.xtext/src/org/omg/kerml/expressions/xtext/KerMLExpressions.xtext",
        SourceKind::Xtext,
        "7bea42879a913f7613ac5e32779174db01e8fd4fe75694f0845c495aa0191aa8",
    )?;
    let mut grammar = if sysml {
        read(
            "org.omg.sysml.xtext/src/org/omg/sysml/xtext/SysML.xtext",
            SourceKind::Xtext,
            "7d9142742c454f5810fe4db61a089abef5e0b8d61ad8bf552631d9136b04f298",
        )?
    } else {
        read(
            "org.omg.kerml.xtext/src/org/omg/kerml/xtext/KerML.xtext",
            SourceKind::Xtext,
            "cc02be703955603d2daa91f878f299f950195fcd2e3c59563ae17643ba91dfaa",
        )?
    };
    base.dependencies = vec![ecore.id.clone()];
    grammar.dependencies = vec![ecore.id.clone(), base.id.clone()];
    let mut semantics = DefinitionSource::new(
        "probe-behavior.rcore",
        SourceKind::RcoreBehavior,
        r#"rcore 1; package emptyRules version "1";"#,
    );
    semantics.dependencies = vec![ecore.id.clone()];
    let mut policy = CompilationSourcePolicy {
        structure_bytes: ecore.text.len(),
        xtext_bytes: grammar.text.len().max(base.text.len()),
        // Grants cover the original declarations before inherited rules are shadowed.
        xtext_declarations: if sysml { 551 } else { 284 },
    };
    let source_identities = [&ecore.id, &base.id, &grammar.id].map(Clone::clone);
    let compilation = BundleCompilation {
        ecore: ecore.id.clone(),
        materialized_types: vec![],
        xtext: Some(grammar.id.clone()),
        rcore_behavior: semantics.id.clone(),
        namespace: "https://www.omg.org/spec/SysML/20250201".into(),
        bundle: DefinitionBundle {
            version: 1,
            sources: vec![ecore, base, grammar, semantics],
            namespaces: vec![],
        },
    };
    let targets = [(
        compilation.ecore.clone(),
        format!("{}.rcore", compilation.ecore.uri),
    )]
    .into();
    let migration = intersect_model::migration::migrate_ecore_bundle_with_limits(
        compilation.bundle.clone(),
        &targets,
        ParseLimits {
            source_bytes: policy.structure_bytes,
        },
    )?;
    let compiled_input = intersect_text::migration::remap_compilation(&migration, &compilation)?;
    if compiled_input.xtext != compilation.xtext
        || !compiled_input
            .bundle
            .sources
            .iter()
            .any(|source| source.id == source_identities[1])
    {
        return Err("Migration changed an original grammar source identity".into());
    }
    let migrated_structure = compiled_input
        .bundle
        .sources
        .iter()
        .find(|source| source.id == compiled_input.ecore)
        .ok_or("Migrated structure missing from source bundle")?;
    policy.structure_bytes = policy.structure_bytes.max(migrated_structure.text.len());
    match ordinary::compile_with_source_policy(compiled_input, profile, policy, policy) {
        Ok(package) => println!(
            "{}",
            serde_json::json!({"ok":true,"classes":package.schema.classes.len(),"sources":source_identities,"profile":profile.as_str(),"domain_semantics_verified":false})
        ),
        Err(diagnostics) => println!(
            "{}",
            serde_json::json!({"ok":false,"diagnostics":diagnostics,"sources":source_identities,"profile":profile.as_str(),"domain_semantics_verified":false})
        ),
    }
    Ok(())
}
