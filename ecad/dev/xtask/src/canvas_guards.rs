//! `ecad-canvas` is the one doorway to CADCraft. The layer rules ([`super::layers`]) keep every other crate's
//! `Cargo.toml` off the `cadcraft-*` crates; this guard keeps their sources off them too, and keeps the
//! doorway a plain list:
//!
//! - no Rust file of another ECAD crate, tests included, names a `cadcraft_*` path or builds a file from
//!   CADCraft's own folders by `#[path]`;
//! - the doorway re-exports names one by one (no glob, no whole crate), and exactly [`APPROVED_NAMES`] of them:
//!   a shorter list lowers the number, and a longer one raises it on purpose, in review.
//!
//! Textual, like the other guards, outside `//` comments. `xtask` is not read: its tests quote such lines.

use std::path::PathBuf;

use serde_json::Value;

use super::*;

/// The doorway crate.
const DOORWAY: &str = "ecad-canvas";

/// How many CADCraft names the doorway hands on.
const APPROVED_NAMES: usize = 142;

/// The lines of `text` (the source file `rel`) that reach CADCraft directly, as `rel:line: text`.
fn cadcraft_places(rel: &str, text: &str) -> Vec<String> {
    let code = strip_line_comments(text);
    let names = |line: &str| {
        line.match_indices("cadcraft_").any(|(i, _)| {
            let (before, after) = line.split_at(i);
            let starts = !before.ends_with(|c: char| c == '_' || c == '.' || c.is_ascii_alphanumeric());
            let rest = after.trim_start_matches(|c: char| c == '_' || c.is_ascii_alphanumeric());
            starts && (rest.starts_with("::") || before.trim_end().ends_with("use") || before.trim_end().ends_with("extern crate"))
        })
    };
    let borrows = |line: &str| line.contains("#[path") && (line.contains("apps/cadcraft/") || line.contains("../crates/"));
    let hits = code.lines().enumerate().filter(|(_, l)| names(l) || borrows(l)).map(|(i, _)| i);
    hits.map(|i| format!("{rel}:{}: {}", i + 1, text.lines().nth(i).unwrap_or_default().trim())).collect()
}

/// The names `text` (a source of the doorway) re-exports from CADCraft, and the re-exports that are not plain
/// names: a glob, or a whole crate.
fn handed_on(text: &str) -> (Vec<String>, Vec<String>) {
    let code = strip_line_comments(text);
    let (mut names, mut refused) = (Vec::new(), Vec::new());
    for (at, _) in code.match_indices("pub use cadcraft_") {
        let statement = code[at..].split(';').next().unwrap_or_default().trim_start_matches("pub use ");
        let list = statement.split_once('{').map_or_else(|| statement.rsplit("::").next().unwrap_or_default(), |(_, l)| l);
        let plain = statement.contains("::") && !list.contains(['*', '{']);
        if !plain {
            refused.push(statement.to_string());
            continue;
        }
        names.extend(list.trim_end().trim_end_matches('}').split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string));
    }
    (names, refused)
}

/// Sources that go round the doorway, and a doorway that is not the approved list.
pub(crate) fn canvas_violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let mut out = Vec::new();
    let mut count = 0;
    for (name, class, dir, _) in classed_packages(meta)? {
        let Some(dir) = dir else { continue };
        if class == Class::Exempt {
            continue;
        }
        let mut files = Vec::new();
        for folder in ["src", "tests", "examples", "benches"] {
            rust_files(&dir.join(folder), &mut files);
        }
        for f in files {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            if name == DOORWAY {
                let (names, refused) = handed_on(&text);
                count += names.len();
                out.extend(refused.into_iter().map(|r| format!("{rel}: `{r}` (the doorway lists each CADCraft name it hands on)")));
            } else {
                let places = cadcraft_places(&rel, &text);
                out.extend(places.into_iter().map(|p| format!("{p} (CADCraft is reached only through {DOORWAY})")));
            }
        }
    }
    if count != APPROVED_NAMES {
        out.push(format!(
            "{DOORWAY} hands on {count} CADCraft names and APPROVED_NAMES is {APPROVED_NAMES}: set it to {count} (a longer list is agreed in review)"
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_that_goes_round_the_doorway_is_found() {
        let rows: &[(&str, usize)] = &[
            ("use cadcraft_engine::doc::Handle;", 1),
            ("use cadcraft_engine as e;", 1),
            ("pub use cadcraft_io;", 1),
            ("fn f(e: &cadcraft_engine::doc::Entity) {}", 1),
            ("let v = cadcraft_ui_egui::now_ms();", 1),
            ("#[path = \"../../../../apps/cadcraft/src/system_animations.rs\"]", 1),
            ("use ecad_canvas::doc::Handle;", 0),
            ("// use cadcraft_engine::doc::Handle;", 0),
            ("fn raw_cadcraft_commands_are_refused() {}", 0),
            ("tr!(\"settings.developer.cadcraft_s_menus\")", 0),
        ];
        for (text, n) in rows {
            assert_eq!(cadcraft_places("x.rs", text).len(), *n, "{text}");
        }
    }

    #[test]
    fn the_doorway_hands_on_single_names_only() {
        let (names, refused) = handed_on("pub use cadcraft_engine::doc::{\n    Arc, Block,\n};\npub use cadcraft_engine::grips::GripMode;\n");
        assert_eq!((names, refused), (vec!["Arc".to_string(), "Block".into(), "GripMode".into()], vec![]));
        for text in ["pub use cadcraft_engine::doc::*;", "pub use cadcraft_engine;", "pub use cadcraft_engine::{doc::{Arc, Block}, geom::*};"] {
            assert_eq!(handed_on(text).1.len(), 1, "{text}");
        }
    }
}
