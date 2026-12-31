//! No test uses the **settings folder of whoever runs it**: what a test leaves there, the program finds at its next start.
//!
//! - The person's own folder is looked up (`Settings::for_user`) by the programs only ([`OWN_FOLDER`]). Every crate below them is
//!   handed the folder it uses, and uses none when it is handed none.
//! - A test that starts one of the programs, which look it up, names a folder of its own for it (`ECAD_SETTINGS_DIR`,
//!   `SETTINGS_ENV` in code) where it starts it.
//!
//! Textual, like the other guards: over every crate, app and tool, outside `//` comments.

use std::path::PathBuf;

use serde_json::Value;

/// Where the sources are.
const SOURCES: [&str; 3] = ["crates", "apps", "tools"];

/// The calls that give the person's own folder.
const LOOKUPS: [&str; 2] = ["Settings::for_user(", "ecad_desktop::host::host()"];

/// The files that may make those calls, and why. A listed file that no longer does must leave the list.
#[rustfmt::skip]
const OWN_FOLDER: &[(&str, &str)] = &[
    ("apps/ecad-desktop/src/host.rs", "the desktop program"),
    ("apps/ecad-desktop/src/main.rs", "the desktop program"),
    ("apps/ecad-desktop/src/opcua/keep.rs", "the desktop program's OPC UA certificates; its tests hand it the variables"),
    ("apps/ecad-mcp/src/main.rs", "the agent server's program"),
    ("apps/ecad-desktop/tests/all/folder.rs", "reads which folder new projects go in; the settings are not opened"),
    ("crates/ecad-app/tests/all/cables/view.rs", "a child process with every variable set to folders of the test"),
    ("crates/ecad-engine/tests/all/cables/views.rs", "a child process with every variable set to folders of the test"),
];

/// The start of a program of this workspace that looks the folder up.
const PROGRAMS: [&str; 2] = ["CARGO_BIN_EXE_ecad-mcp", "CARGO_BIN_EXE_ecad-desktop"];

/// What names a folder for it.
const NAMED: [&str; 2] = ["SETTINGS_ENV", "ECAD_SETTINGS_DIR"];

/// How many lines the start of a program has to name it in.
const WITHIN: usize = 6;

/// The lines of `text` without their `//` comments' lines.
fn code(text: &str) -> Vec<&str> {
    text.lines().map(|l| if l.trim_start().starts_with("//") { "" } else { l }).collect()
}

/// The lines (from 1) that look the person's folder up.
fn lookups(text: &str) -> Vec<usize> {
    code(text).iter().enumerate().filter(|(_, l)| LOOKUPS.iter().any(|c| l.contains(c))).map(|(i, _)| i + 1).collect()
}

/// The lines (from 1) that start a program and name no folder for it.
fn unnamed(text: &str) -> Vec<usize> {
    let lines = code(text);
    let starts = |l: &str| l.contains("Command::new(") && PROGRAMS.iter().any(|p| l.contains(p));
    let named = |from: usize| lines.iter().skip(from).take(WITHIN).any(|l| NAMED.iter().any(|n| l.contains(n)));
    lines.iter().enumerate().filter(|(i, l)| starts(l) && !named(*i)).map(|(i, _)| i + 1).collect()
}

/// The guard's problems, if any.
pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let mut paths = Vec::new();
    for dir in SOURCES {
        super::rust_files(&root.join(dir), &mut paths);
    }
    let (mut out, mut used) = (Vec::new(), Vec::new());
    for f in paths {
        let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        // This file names the calls it looks for.
        if rel == "tools/xtask/src/settings_guards.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let found = lookups(&text);
        if !found.is_empty() {
            if OWN_FOLDER.iter().any(|(p, _)| *p == rel) {
                used.push(rel.clone());
            } else {
                out.push(format!("{rel}: looks up the settings folder of whoever runs it; only the programs do (OWN_FOLDER). Take the folder to use from the caller"));
                out.extend(found.iter().map(|l| format!("    {rel}:{l}")));
            }
        }
        let found = unnamed(&text);
        if !found.is_empty() {
            out.push(format!(
                "{rel}: starts a program without a settings folder of its own, so it uses the person's; set `SETTINGS_ENV` where it is started"
            ));
            out.extend(found.iter().map(|l| format!("    {rel}:{l}")));
        }
    }
    for (rel, why) in OWN_FOLDER {
        if !used.iter().any(|u| u == rel) {
            out.push(format!("{rel}: in OWN_FOLDER ({why}) but no longer looks the folder up; remove the entry"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lookup_is_found_but_not_in_a_comment() {
        assert_eq!(lookups("fn a() {\n    let s = Settings::for_user(|k| std::env::var_os(k));\n}"), [2]);
        assert_eq!(lookups("install(ecad_desktop::host::host());"), [1]);
        assert!(lookups("/// let s = Settings::for_user(f);\nlet s = Settings::at(dir);").is_empty());
    }

    #[test]
    fn a_program_started_without_a_folder_of_its_own_is_found() {
        let start = "let c = Command::new(env!(\"CARGO_BIN_EXE_ecad-mcp\"))";
        assert_eq!(unnamed(&format!("{start}.output();")), [1]);
        assert!(unnamed(&format!("{start}\n    .args(args)\n    .env(SETTINGS_ENV, dir)\n    .spawn();")).is_empty());
        assert!(unnamed("Command::new(env!(\"CARGO_BIN_EXE_ecad-xtask\")).output();").is_empty());
        // Named too far below: that is another start's.
        assert_eq!(unnamed(&format!("{start};{}c.env(SETTINGS_ENV, dir);", "\n".repeat(WITHIN))), [1]);
    }
}
