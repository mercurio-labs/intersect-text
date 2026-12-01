//! Project the validation stages of the unchanged Pilot library and examples.

use intersect_kerml::{frozen_load::LoadDiagnostic, sysml_host::SysmlHost};
use intersect_model::{
    core::frozen::{FrozenStore, Model},
    definitions::library_part::LibrarySource,
};
use intersect_text::Source;
use serde_json::{Value, json};
use std::{cell::Cell, collections::BTreeMap};

pub fn project(
    host: &SysmlHost<'_>,
    library: &Model,
    library_sources: &[LibrarySource],
    examples: &[Source],
) -> Result<Value, String> {
    let mut example_rows = Vec::new();
    for source in examples {
        // Pilot loads each example in isolation over the shared library.
        let checked = Cell::new(false);
        let loaded = host.load_sources(
            FrozenStore::from_model(library.clone()),
            std::slice::from_ref(source),
            &|phase| checked.set(checked.get() || phase == "check_end"),
        )?;
        example_rows.push(json!({
            "file": source.uri,
            "validation_completed": checked.get(),
            "validated": checked.get() && loaded.model.is_some(),
            "diagnostics": loaded.diagnostics,
        }));
    }

    // Reparse all original library sources in the host's normal load order.
    // A pack reopen alone would not observe the language validation rules.
    let checked = Cell::new(false);
    let (validated, load) = host.parse_library(library_sources, &|phase| {
        checked.set(checked.get() || phase == "check_end");
    })?;
    if validated.objects().len() != library.objects().len() {
        return Err("Validated library object count differs from the prepared pack".into());
    }
    let mut by_file = BTreeMap::<_, Vec<LoadDiagnostic>>::new();
    for source in library_sources {
        if by_file.insert(source.uri.as_str(), Vec::new()).is_some() {
            return Err(format!("Duplicate library resource {}", source.uri));
        }
    }
    for diagnostic in load.diagnostics {
        let file = diagnostic.resource.as_deref().unwrap_or_default();
        by_file
            .get_mut(file)
            .ok_or_else(|| format!("Unattributed library diagnostic: {diagnostic:?}"))?
            .push(diagnostic);
    }
    let library_rows: Vec<_> = by_file
        .into_iter()
        .map(|(file, diagnostics)| {
            json!({
                "file": file,
                "validated": checked.get(),
                "diagnostics": diagnostics,
            })
        })
        .collect();
    Ok(json!({"examples": example_rows, "library": library_rows}))
}
