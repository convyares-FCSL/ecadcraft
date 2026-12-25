//! Library crates return typed errors: no `Result<_, String>` and no `Err(format!(` in any of them, so a
//! caller matches on why something failed instead of reading words, and none in the engine's command files.
//! It stops errors that a caller can only show, never act on. A hard zero with no allowed count; only
//! Programs and Dev crates are exempt (a program or tool may return text from `main`, or use `anyhow`).

use super::*;

/// The engine's session command files and folders: they report errors as `CmdError`, never as text.
pub(crate) const ENGINE_COMMAND_FILES: &[&str] = &[
    "crates/ecad-engine/src/cables/commands.rs",
    "crates/ecad-engine/src/commands",
    "crates/ecad-engine/src/connectors/commands.rs",
    "crates/ecad-engine/src/devices/commands.rs",
    "crates/ecad-engine/src/pages/commands",
    "crates/ecad-engine/src/plc/commands",
    "crates/ecad-engine/src/references/commands",
    "crates/ecad-engine/src/releases/commands.rs",
    "crates/ecad-engine/src/reports/commands.rs",
    "crates/ecad-engine/src/styles/commands.rs",
    "crates/ecad-engine/src/symbols/commands.rs",
    "crates/ecad-engine/src/terminal_strips/commands.rs",
    "crates/ecad-engine/src/title_blocks/commands.rs",
    "crates/ecad-engine/src/wires/commands.rs",
    "crates/ecad-engine/src/generic.rs",
];

/// The lines of `text` (outside `//` comments) with a `Result<_, String>`, and with an
/// `Err(format!(`.
pub(crate) fn string_error_counts(text: &str) -> (usize, usize) {
    let code = strip_line_comments(text);
    let results = code.lines().filter(|l| l.contains("Result<") && (l.contains(", String>") || l.contains(",String>"))).count();
    let formats = code.lines().filter(|l| l.contains("Err(format!(")).count();
    (results, formats)
}

/// The text errors of every crate outside the Programs and Dev layers, of the engine's command files, and of
/// the `CmdError` bridges from text: all must be none.
pub(crate) fn string_error_violations(meta: &Value) -> Result<Vec<String>, String> {
    const FIX: &str = "return a typed error: the crate's thiserror enum";
    let mut out = Vec::new();
    let packages = classed_packages(meta)?;
    for (name, class, dir, _) in &packages {
        let Some(dir) = dir else { continue };
        if matches!(class, Class::Programs | Class::Dev | Class::Exempt) {
            continue;
        }
        let mut files = Vec::new();
        rust_files(&dir.join("src"), &mut files);
        let (mut results, mut formats) = (0, 0);
        for f in files {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let (r, e) = string_error_counts(&text);
            (results, formats) = (results + r, formats + e);
        }
        if results + formats > 0 {
            out.push(format!("{name}: {results} lines with `Result<_, String>` and {formats} with `Err(format!(`; {FIX}"));
        }
    }
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let count_in = |dir: &Path, f: &dyn Fn(&str) -> (usize, usize)| -> Result<(usize, usize), String> {
        let mut files = Vec::new();
        rust_files(dir, &mut files);
        let mut sum = (0, 0);
        for p in files {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            let (a, b) = f(&text);
            sum = (sum.0 + a, sum.1 + b);
        }
        Ok(sum)
    };
    let cmd = "ecad-engine command files";
    let (mut r, mut e) = (0, 0);
    for p in ENGINE_COMMAND_FILES {
        let path = root.join(p);
        let (a, b) = if path.is_file() {
            let text = std::fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
            string_error_counts(&text)
        } else {
            count_in(&path, &string_error_counts)?
        };
        r += a;
        e += b;
    }
    if r + e > 0 {
        out.push(format!("{cmd}: {r} lines with `Result<_, String>` and {e} with `Err(format!(`; return CmdError"));
    }
    let bridges = |t: &str| {
        let code = strip_line_comments(t);
        (code.lines().filter(|l| l.contains("impl From<String> for CmdError") || l.contains("impl From<&'static str> for CmdError")).count(), 0)
    };
    let (b, _) = count_in(&root.join("crates/ecad-electrical/src"), &bridges)?;
    if b > 0 {
        out.push(format!("ecad-electrical: {b} CmdError bridges from text; return a CmdError variant"));
    }
    Ok(out)
}
