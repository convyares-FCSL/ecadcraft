//! Project files have one ending, `ecad_file::binding::ENDING`: no source or current document names a project file by the
//! bare program name after a dot, in its text or as a file's own name.
//!
//! Textual, over every text file git tracks or would add. The history is left out, as it is kept as written:
//! `docs/archive/` and the briefs in `docs/briefs/`. [`OTHER_USES`] are the names that hold the same letters and are no
//! project file.

use std::path::Path;
use std::process::Command;

/// The refused ending, written so this file does not match itself.
const REFUSED: &str = concat!(".", "ecad");

/// Names that hold [`REFUSED`] and are no project file, as what stands before it and after it.
const OTHER_USES: &[(&str, &str)] = &[
    // The media type of a part's view in 3D.
    ("vnd", ".part-view+json"),
    // The id of a message in the catalogs.
    ("\"inspector", "\""),
    // A field of the SolidCraft plugin's end-to-end test.
    ("self", ","),
    // The mark of a release being written.
    ("\"", "-release-staging\""),
];

/// Folders whose files are kept as they were written.
const HISTORY: &[&str] = &["docs/archive/", "docs/briefs/"];

/// Whether `line` names a file with the refused ending.
fn names_it(line: &str) -> bool {
    // Letters keep their length, so a place in `low` is the same place in the text it was made from.
    let low = line.to_ascii_lowercase();
    let suffix = low.match_indices(REFUSED).any(|(i, _)| {
        let (before, after) = (&low[..i], &low[i + REFUSED.len()..]);
        // `..ecad`, the rest of a struct taken from a variable.
        if before.ends_with('.') {
            return false;
        }
        // A longer ending, or the path of a function, a field or a crate.
        let goes_on = after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '(');
        !goes_on && !OTHER_USES.iter().any(|(b, a)| before.ends_with(b) && after.starts_with(a))
    });
    // The ending without its dot, where a file's extension is compared.
    let quoted = format!("\"{}\"", &REFUSED[1..]);
    suffix || low.contains(&quoted) && low.contains("extension")
}

/// The guard's problems, if any, over the repository at `repo`.
pub(crate) fn violations(repo: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["-c", "core.quotepath=off", "ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!("git ls-files failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let mut problems = Vec::new();
    for rel in String::from_utf8_lossy(&out.stdout).lines().filter(|p| !HISTORY.iter().any(|h| p.starts_with(h))) {
        let file = repo.join(rel);
        if !file.is_file() {
            continue;
        }
        if names_it(rel) {
            problems.push(format!("{rel}: a project file ends in .ecadproj; rename it"));
        }
        // A picture or another file that is no text has no words to check.
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        for (n, _) in text.lines().enumerate().filter(|(_, l)| names_it(l)) {
            problems.push(format!("{rel}:{}: a project file ends in .ecadproj (`ecad_file::binding::ENDING`)", n + 1));
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refused_ending_is_found_and_other_names_are_not() {
        let r = REFUSED;
        for found in [
            format!("one `{r}` file"),
            format!("dir.join(\"demo{r}\")"),
            format!("panel{r}.lock"),
            format!("eine {r}-Datei"),
            format!("*{r}"),
            format!("PLAN{}", r.to_ascii_uppercase()),
            format!("p.extension() == Some(\"{}\")", &r[1..]),
        ] {
            assert!(names_it(&found), "{found}");
        }
        for not in [
            format!("demo{r}proj"),
            format!("parts{r}lib"),
            format!("self{r}(line)"),
            format!("x{r}_style"),
            format!("application/vnd{r}.part-view+json"),
            format!("\"{r}-release-staging\""),
            format!(".{r}.doc()"),
            format!("claude mcp add {}", &r[1..]),
        ] {
            assert!(!names_it(&not), "{not}");
        }
    }

    /// The checkout this program was built from keeps the rule.
    #[test]
    fn no_source_or_current_document_names_the_refused_ending() {
        assert_eq!(violations(&crate::ecad_root().unwrap()).unwrap(), Vec::<String>::new());
    }
}
