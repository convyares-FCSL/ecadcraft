//! No `unsafe` anywhere in the repository's Rust, but in two files ([`ALLOWED`]): the WebAssembly glue wit-bindgen generates
//! for the SolidCraft plugin, a crate outside ECAD's workspace, and the module of `twincat-ads` that calls TwinCAT's own library.
//! ECAD's workspace forbids `unsafe_code`, so the compiler already refuses it there; `twincat-ads` denies it, which a module could
//! lift. This guard covers every other Rust file the repository tracks, the other files of `twincat-ads` and the plugins included, and
//! refuses a lint allowance for it as well as the code itself.
//!
//! Textual, like the other guards: every tracked or new `.rs` file (`git ls-files`), outside `//` comments. It looks
//! for an allowance of the `unsafe_code` lint and for the keyword opening a block, function, impl, trait or extern
//! block, or an unsafe attribute.

use std::path::Path;
use std::process::Command;

/// The files allowed `unsafe`: the generated Component Model glue, with no hand-written code, and the calls into TwinCAT's library.
/// Each is one file by its full path; a module beside it or below it is not allowed.
const ALLOWED: [&str; 2] = ["plugins/solidcraft/plugin/src/bindings.rs", "crates/twincat-ads/src/dll.rs"];

/// The keyword, written so this file does not match itself.
const KEYWORD: &str = concat!("un", "safe");

/// What `line` (one line of Rust) does with `unsafe`, if anything: the words of the problem.
fn finding(line: &str) -> Option<&'static str> {
    let code = line.split("//").next().unwrap_or_default();
    if code.replace(' ', "").contains(&format!("allow({KEYWORD}_code")) {
        return Some("allows the unsafe_code lint");
    }
    if code.contains(&format!("#[{KEYWORD}(")) {
        return Some("uses an unsafe attribute");
    }
    let mut rest = code;
    while let Some(i) = rest.find(KEYWORD) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + KEYWORD.len()..].trim_start();
        let word = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let opens = after.starts_with('{') || ["fn ", "impl", "trait ", "extern "].iter().any(|w| after.starts_with(w));
        if word && opens {
            return Some("uses unsafe code");
        }
        rest = &rest[i + KEYWORD.len()..];
    }
    None
}

/// The guard's problems, if any, over the repository at `repo`.
pub(crate) fn violations(repo: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "--", "*.rs"])
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!("git ls-files failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let mut problems = Vec::new();
    for rel in String::from_utf8_lossy(&out.stdout).lines() {
        let Ok(text) = std::fs::read_to_string(repo.join(rel)) else { continue };
        problems.extend(file_problems(rel, &text));
    }
    Ok(problems)
}

/// The problems of one file, `rel` being its path from the repository's root.
fn file_problems(rel: &str, text: &str) -> Vec<String> {
    if ALLOWED.contains(&rel) {
        return Vec::new();
    }
    let found = text.lines().enumerate().filter_map(|(n, line)| finding(line).map(|what| (n + 1, what)));
    found.map(|(n, what)| format!("{rel}:{n}: {what}; it is allowed only in {}", ALLOWED.join(" and "))).collect()
}

#[cfg(test)]
mod tests {
    use super::{file_problems, finding};

    /// Blocks, functions, impls and allowances are found; the word in a comment, a name or a forbid is not.
    #[test]
    fn unsafe_code_is_found_and_its_mentions_are_not() {
        let k = super::KEYWORD;
        for found in [
            format!("    {k} {{ x() }}"),
            format!("pub {k} fn f() {{}}"),
            format!("{k} impl Send for X {{}}"),
            format!("#[allow({k}_code)]"),
            format!("#[{k}(no_mangle)]"),
        ] {
            assert!(finding(&found).is_some(), "{found}");
        }
        for not in [format!("// {k} {{ }}"), format!("#![forbid({k}_code)]"), format!("let {k}_count = 1;"), format!("deny({k}_code)")] {
            assert!(finding(&not).is_none(), "{not}");
        }
    }

    /// The two files are allowed by their full path, and nothing else is: no second file, no second module of the same crate.
    #[test]
    fn unsafe_code_is_allowed_in_two_files_only() {
        let k = super::KEYWORD;
        let text = format!("#![allow({k}_code)]\nfn f() {{ {k} {{ x() }} }}\n");
        for allowed in ["plugins/solidcraft/plugin/src/bindings.rs", "crates/twincat-ads/src/dll.rs"] {
            assert!(file_problems(allowed, &text).is_empty(), "{allowed}");
        }
        for refused in [
            "crates/twincat-ads/src/lib.rs",
            "crates/twincat-ads/src/connection.rs",
            "crates/twincat-ads/src/dll/more.rs",
            "crates/twincat-ads/src/dll2.rs",
            "crates/twincat-ads/tests/all/dll.rs",
            "crates/ecad-plc-link/src/dll.rs",
            "apps/ecad-desktop/src/twincat.rs",
            "plugins/other/crates/twincat-ads/src/dll.rs",
        ] {
            assert_eq!(file_problems(refused, &text).len(), 2, "{refused}");
        }
    }
}
