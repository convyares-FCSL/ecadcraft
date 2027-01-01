//! A wire is called by the number it shows (`wiring::wire_number`), never by the one stored on it: where two numbered nets were
//! joined, several are stored and one is shown, and a wire drawn onto a numbered net has none stored. What names a wire is
//! `wires/words.rs` of ecad-electrical.
//!
//! Textual, like the other guards: over the `src/` of every crate above ecad-model, outside `//` comments, a file's trailing
//! `#[cfg(test)]` module and the developer views (`dev/`), which show what is stored. A file that reads the stored number for another
//! reason is on [`READ_STORED`].

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

/// The files that read a stored number, and why. Any other fails, and a listed one that no longer does must leave the list.
#[rustfmt::skip]
const READ_STORED: &[(&str, &str)] = &[
    ("crates/ecad-electrical/src/checks/mod.rs", "which numbers an edit changed"),
    ("crates/ecad-electrical/src/wires/words.rs", "the wire that a typed number names"),
    ("crates/ecad-simulation/src/names.rs", "the number a core is known by, beside those shown, which are read net by net"),
];

/// Whether `line` reads the number stored on a wire.
fn reads(line: &str) -> bool {
    line.contains(".number_text()") || line.contains("own_number(")
}

/// The guard's problems, if any.
pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let mut by_file: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut paths = Vec::new();
    super::rust_files(&root.join("crates"), &mut paths);
    super::rust_files(&root.join("apps"), &mut paths);
    for f in paths {
        let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        if !rel.contains("/src/") || rel.contains("/src/dev/") || rel.starts_with("crates/ecad-model/") {
            continue;
        }
        let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let found: Vec<usize> = super::engine_guards::product_code(&text).lines().enumerate().filter(|(_, l)| reads(l)).map(|(i, _)| i + 1).collect();
        if !found.is_empty() {
            by_file.insert(rel, found);
        }
    }
    let mut out = Vec::new();
    for (rel, lines) in &by_file {
        if !READ_STORED.iter().any(|(p, _)| p == rel) {
            out.push(format!(
                "{rel}: reads the number stored on a wire, which may not be the one it shows; ask `wiring::wire_number`, or `wires/words.rs` for what it is called"
            ));
            out.extend(lines.iter().map(|l| format!("    {rel}:{l}")));
        }
    }
    for (rel, why) in READ_STORED {
        if !by_file.contains_key(*rel) {
            out.push(format!("{rel}: in READ_STORED ({why}) but no longer reads a stored number; remove the entry"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stored_number_is_told_from_the_one_shown() {
        assert!(reads("let n = doc.wires().get(&w)?.number_text();"));
        assert!(reads("wiring::own_number(doc, w)"));
        assert!(!reads("wiring::wire_number(doc, w)"));
        assert!(!reads("words::number_known(doc, w)"));
    }
}
