//! No `unsafe` anywhere in the repository's Rust, with one exception: the WebAssembly glue wit-bindgen generates
//! for the SolidCraft plugin ([`GENERATED_GLUE`]), a crate outside ECAD's workspace. ECAD's workspace forbids
//! `unsafe_code`, so the compiler already refuses it there; this guard covers every other Rust file the
//! repository tracks (CADCraft's, the plugins'), and refuses a lint allowance for it as well as the code itself.
//! Third-party code vendored under a `vendor/` folder (CADCraft's patched `wgpu-hal`, which arrives with the
//! upstream sync) is not ours to change and is skipped.
//!
//! Textual, like the other guards: every tracked or new `.rs` file (`git ls-files`), outside `//` comments. It looks
//! for an allowance of the `unsafe_code` lint and for the keyword opening a block, function, impl, trait or extern
//! block, or an unsafe attribute.

use std::path::Path;
use std::process::Command;

/// The one file allowed `unsafe`: generated Component Model glue, no hand-written code.
pub(crate) const GENERATED_GLUE: &str = "ecad/plugins/solidcraft/plugin/src/bindings.rs";

/// Whether `rel` (a path from the repository's root) is third-party code vendored under a `vendor/` folder.
fn vendored(rel: &str) -> bool {
    rel.starts_with("vendor/") || rel.contains("/vendor/")
}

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
    for rel in String::from_utf8_lossy(&out.stdout).lines().filter(|p| *p != GENERATED_GLUE && !vendored(p)) {
        let Ok(text) = std::fs::read_to_string(repo.join(rel)) else { continue };
        for (n, line) in text.lines().enumerate() {
            if let Some(what) = finding(line) {
                problems.push(format!("{rel}:{}: {what}; the only unsafe allowed is the generated glue in {GENERATED_GLUE}", n + 1));
            }
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::{finding, vendored};

    /// Vendored third-party code is skipped; ours, with `vendor` only in a file's name, is not.
    #[test]
    fn only_vendored_folders_are_skipped() {
        assert!(vendored("vendor/wgpu-hal/src/lib.rs") && vendored("crates/x/vendor/y.rs"));
        assert!(!vendored("crates/vendors.rs") && !vendored("ecad/crates/ecad-app/src/vendor_list.rs"));
    }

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
}
