// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every profile shipped in `profiles/` must load and validate (T0.7).

use std::path::{Path, PathBuf};

use rheo_profile::load::load;
use rheo_profile::{FilamentProfile, FlowProfile, PrinterProfile};

fn toml_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(toml_files(&path));
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
    out
}

#[test]
fn shipped_profiles_load() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles");
    let files = toml_files(&root);
    assert!(!files.is_empty(), "no profiles found under {}", root.display());
    for path in files {
        let kind = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            .unwrap_or("");
        match kind {
            "printer" => drop(load::<PrinterProfile>(&path)?),
            "filament" => drop(load::<FilamentProfile>(&path)?),
            "flow" => drop(load::<FlowProfile>(&path)?),
            other => panic!("{}: unknown profile directory `{other}`", path.display()),
        }
    }
    Ok(())
}
