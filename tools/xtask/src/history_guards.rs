//! Comments in `src/` say what the code does and why, in domain words. Where a piece of code came from (a brief,
//! design, lane, review finding or pull request number, a section mark, who decided it and when) lives in git and `docs/`:
//! such a citation goes stale as soon as the next change lands, and the reader cannot open most of them.
//!
//! This guard reads the comment text (`//`, `///`, `//!`, and a `//` comment after code) and the string literals
//! (a `#[doc = …]` or a message carries history as easily) of every `.rs` file under the `src/` of each workspace
//! member (up to the file's `#[cfg(test)]` module), the `#` comments of its `Cargo.toml` and of the default values of
//! the libraries, and reports each line [`code_citation`] recognises. The current docs are held
//! to [`citation`], which leaves out what a doc may name on purpose (a release, a brief, a lane): every line of the
//! Markdown under `docs/` outside `archive/` (the history, kept as written) and `briefs/` (open work orders, which
//! name their own numbers), fenced code blocks left out. A hard zero: rewrite the comment or the doc to say what is
//! true now; there is no allowlist. A brief in `docs/briefs/` whose `Status:` line says it is finished (done,
//! delivered, finished, merged) is refused too: a finished brief belongs in `docs/archive/briefs/`.
//!
//! Textual and hand-written like the other guards (xtask has no regex crate). Domain text that looks similar is
//! not a citation: a jumper bar lane (`lane 0`), a jumper bar tag (`JB-10`), a PLC address (`%Q2.2`), a number
//! with a thousands space (`10 000`) or a decimal (`0.005`), a timestamp (`2026-11-12T14:30:05Z`), a date in a
//! backticked example (a revision's date). In a string literal a date is a value (a revision's date in a test or
//! an example), not a citation.

use std::path::PathBuf;

use serde_json::Value;

/// The prefixes of the old briefs' requirement ids, always written in capitals and followed by a dash and a digit.
const REQUIREMENT_IDS: &[&str] = &["DOC", "PROJ", "SAVE", "FILE", "TX", "UNDO", "LIB", "EEP"];

/// The words that follow `owner` (or `owner's`) when a comment cites a decision.
const OWNER_WORDS: &[&str] =
    &["request", "answer", "rule", "ruling", "decision", "trial", "look", "choice", "approval", "approved", "asked", "said", "check"];

/// Whether `c` continues a word.
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `rest` starts with `p`, ignoring ASCII case.
fn starts_ci(rest: &str, p: &str) -> bool {
    rest.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p))
}

/// The byte at `k` of `s` is an ASCII digit.
fn digit_at(s: &str, k: usize) -> bool {
    s.as_bytes().get(k).is_some_and(u8::is_ascii_digit)
}

/// The character at byte `k` of `s` does not continue a word (or `s` ends there).
fn ends_at(s: &str, k: usize) -> bool {
    s.get(k..).and_then(|t| t.chars().next()).is_none_or(|c| !word_char(c))
}

/// `rest` starts with one of `words` (ignoring ASCII case) followed by a space: the length up to after the space.
fn word_then_space(rest: &str, words: &[&str]) -> Option<usize> {
    words.iter().find(|w| starts_ci(rest, w) && rest.as_bytes().get(w.len()) == Some(&b' ')).map(|w| w.len() + 1)
}

/// The kind of history citation `text` (a line of a current doc) holds, if any.
pub(crate) fn citation(text: &str) -> Option<&'static str> {
    citation_in(text, false)
}

/// The kind of history citation `text` (a comment or string of the source, or a `#` comment of its data and
/// manifest) holds, if any: [`citation`]'s, and the ones only the source is held to ([`source_only`]). A doc names
/// releases, briefs and lanes on purpose; a comment that does is history.
fn code_citation(text: &str) -> Option<&'static str> {
    citation_in(text, true)
}

fn citation_in(text: &str, source: bool) -> Option<&'static str> {
    if text.contains('§') {
        return Some("a section mark");
    }
    let mut prev: Option<char> = None;
    let mut prev2: Option<char> = None;
    let mut in_code = false;
    for (i, c) in text.char_indices() {
        in_code ^= c == '`';
        let rest = &text[i..];
        if c == '(' && !in_code && (starts_ci(&rest[1..], "owner") && ends_at(rest, 6)) {
            return Some("an owner ruling");
        }
        if c == '(' && rest.as_bytes().get(1) == Some(&b'#') {
            let n = rest[2..].bytes().take_while(u8::is_ascii_digit).count();
            if n > 0 && matches!(rest.as_bytes().get(2 + n), Some(b')' | b',' | b':' | b';')) {
                return Some("an issue or pull request number");
            }
        }
        let at_word = prev.is_none_or(|p| !word_char(p)) && word_char(c);
        if at_word && let Some(kind) = at_word_start(rest, prev, prev2, in_code) {
            return Some(kind);
        }
        if source
            && at_word
            && !in_code
            && let Some(kind) = source_only(rest, prev)
        {
            return Some(kind);
        }
        prev2 = prev;
        prev = Some(c);
    }
    None
}

/// The citation starting at a word start `rest` (`prev` and `prev2` are the characters before it, `in_code` whether
/// it is inside a backticked code span), if any.
fn at_word_start(rest: &str, prev: Option<char>, prev2: Option<char>, in_code: bool) -> Option<&'static str> {
    if let Some(k) = word_then_space(rest, &["brief", "briefs", "design", "designs"])
        && digit_at(rest, k)
    {
        return Some("a brief or design number");
    }
    if let Some(k) = word_then_space(rest, &["lane", "lanes"]) {
        let upper = rest.as_bytes().get(k).is_some_and(u8::is_ascii_uppercase);
        let three = (k..k + 3).all(|j| digit_at(rest, j)) && !digit_at(rest, k + 3);
        if upper || three {
            return Some("a lane");
        }
    }
    if rest.starts_with("FP") && digit_at(rest, 2) {
        return Some("a proposal finding (FP)");
    }
    if REQUIREMENT_IDS.iter().any(|id| rest.starts_with(id) && rest[id.len()..].starts_with('-') && digit_at(rest, id.len() + 1)) {
        return Some("a requirement id");
    }
    if ["overseer", "reviewer", "tester"].iter().any(|w| starts_ci(rest, w)) {
        return Some("a role of the agent workflow");
    }
    if starts_ci(rest, "ruling") && ends_at(rest, 6) {
        return Some("a ruling");
    }
    if starts_ci(rest, "owner") {
        let after = ["'s ", "s ", " "].iter().find(|s| rest[5..].starts_with(**s)).map(|s| 5 + s.len());
        if let Some(k) = after
            && OWNER_WORDS.iter().any(|w| starts_ci(&rest[k..], w) && ends_at(rest, k + w.len()))
        {
            return Some("an owner ruling");
        }
    }
    if !in_code && rest.starts_with("20") && date_at(rest) {
        return Some("a date");
    }
    if starts_ci(rest, "ui rev") {
        return Some("a UI revision");
    }
    if rest.starts_with('0') && digit_at(rest, 1) && digit_at(rest, 2) {
        let k = 3 + usize::from(rest.as_bytes().get(3).is_some_and(u8::is_ascii_lowercase));
        let grouped = prev == Some(' ') && prev2.is_some_and(|c| c.is_ascii_digit());
        let decimal = matches!(prev, Some('.' | ','));
        if ends_at(rest, k) && !grouped && !decimal {
            return Some("a brief number");
        }
    }
    if let Some(k) = word_then_space(rest, &["finding", "findings"]) {
        let k = k + usize::from(rest.as_bytes().get(k) == Some(&b'#'));
        if digit_at(rest, k) {
            return Some("a review finding");
        }
    }
    if (rest.starts_with("PR #") && digit_at(rest, 4))
        || starts_ci(rest, "review of #")
        || starts_ci(rest, "review of pr #")
        || starts_ci(rest, "end-gate review")
        || (starts_ci(rest, "review m") && digit_at(rest, 8))
    {
        return Some("a review or pull request");
    }
    if let Some(k) = word_then_space(rest, &["cut", "slice"])
        && digit_at(rest, k)
    {
        return Some("a cut or slice of a plan");
    }
    None
}

/// Phrases that only cite the work that made the code (whole words, any case).
const PHRASES: &[&str] = &["this brief", "the brief", "both briefs", "these briefs", "that brief", "brief's", "this lane's"];

/// The first letters of short codes that are domain names: a paper size (`A3`), a gland or thread (`M20`, `PG9`),
/// an invariant (`I23`), a guard (`G14`) and a phase (`L1`).
const DOMAIN_LETTERS: [char; 6] = ['A', 'G', 'I', 'L', 'M', 'P'];

/// `rest` (just after a `(`) is a plan step tag: one or two capitals, a number, then `)` or ` to ` (`(R7)`, `(US3)`,
/// `(R1 to R3)`), not starting with one of the [`DOMAIN_LETTERS`].
fn step_tag(rest: &str) -> bool {
    let caps = rest.bytes().take_while(u8::is_ascii_uppercase).count();
    let digits = rest[caps..].bytes().take_while(u8::is_ascii_digit).count();
    let after = &rest[caps + digits..];
    (1..=2).contains(&caps) && (1..=2).contains(&digits) && !rest.starts_with(DOMAIN_LETTERS) && (after.starts_with(')') || after.starts_with(" to "))
}

/// A Rust comment that opens with a plan step tag: one or two capitals, a number and perhaps a letter, then `:` or
/// `,` (`F2a:`, `T2,`). The letters [`step_tag`] leaves out, and a phase (`L1:`), are domain names.
fn lead_tag(comment: &str) -> bool {
    let t = comment.trim_start().trim_start_matches(['/', '!']).trim_start();
    let caps = t.bytes().take_while(u8::is_ascii_uppercase).count();
    let digits = t[caps..].bytes().take_while(u8::is_ascii_digit).count();
    let after = t[caps + digits..].trim_start_matches(|c: char| c.is_ascii_lowercase());
    (1..=2).contains(&caps) && (1..=2).contains(&digits) && !t.starts_with(DOMAIN_LETTERS) && after.starts_with([':', ','])
}

/// The citations only the source is held to, at a word start `rest` outside a code span (`prev` is the character
/// before it): a phrase
/// that names the work that made the code ([`PHRASES`]), a citation cut short (`(brief` or `(design` with
/// nothing after it), a plan step tag (`(R7)`), a product version (`0.2.3`, not in an address), a pull request or a
/// scope item.
fn source_only(rest: &str, prev: Option<char>) -> Option<&'static str> {
    if PHRASES.iter().any(|p| starts_ci(rest, p) && ends_at(rest, p.len())) {
        return Some("a brief, lane or plan step");
    }
    if let Some(w) = ["brief", "design"].iter().find(|w| starts_ci(rest, w))
        && prev == Some('(')
        && matches!(rest[w.len()..].trim_end().chars().next(), None | Some(')'))
    {
        return Some("a citation cut short");
    }
    if prev == Some('(') && step_tag(rest) {
        return Some("a plan step");
    }
    if prev != Some('.')
        && rest.starts_with('0')
        && rest.as_bytes().get(1) == Some(&b'.')
        && digit_at(rest, 2)
        && rest.as_bytes().get(3) == Some(&b'.')
        && digit_at(rest, 4)
    {
        return Some("a product version");
    }
    if let Some(k) = word_then_space(rest, &["PR", "scope item"])
        && digit_at(rest, k)
    {
        return Some("a brief, lane or plan step");
    }
    None
}

/// `rest` starts with a date `20YY-MM-DD` that is not the start of a timestamp.
fn date_at(rest: &str) -> bool {
    let b = rest.as_bytes();
    let shape = [0, 1, 2, 3, 5, 6, 8, 9].iter().all(|&j| digit_at(rest, j)) && b.get(4) == Some(&b'-') && b.get(7) == Some(&b'-');
    shape && !digit_at(rest, 10) && b.get(10) != Some(&b'T')
}

/// The comment text of `line`, whose comments start with `mark` (`//` in Rust, `#` in TOML): the whole line when it
/// is a comment, else what follows `mark` outside a string.
fn comment_of<'a>(line: &'a str, mark: &str) -> Option<&'a str> {
    let t = line.trim_start();
    if t.starts_with(mark) {
        return Some(t);
    }
    let mut in_str = false;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if in_str => escaped = true,
            '"' => in_str = !in_str,
            _ if !in_str && line[i..].starts_with(mark) => return Some(&line[i..]),
            _ => {}
        }
    }
    None
}

/// The kinds a string literal may hold as a value: a date, a zero-padded number, a version, a short code in
/// brackets (`(M20)`).
const VALUE_KINDS: &[&str] = &["a date", "a brief number", "a product version", "a plan step"];

/// The citing lines of `text`, whose comments start with `mark`: (line number, kind). With `strings` (Rust) the
/// string literals are read too, up to the file's `#[cfg(test)]` module, for the kinds that are never a value.
fn places(text: &str, mark: &str, strings: bool) -> Vec<(usize, &'static str)> {
    let mut out: Vec<(usize, &'static str)> = text
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let c = comment_of(l, mark)?;
            code_citation(c).or_else(|| (mark == "//" && lead_tag(c)).then_some("a plan step")).map(|k| (i + 1, k))
        })
        .collect();
    if strings {
        // A file's own test module quotes citations on purpose.
        let tests = text.lines().position(|l| l.trim() == "#[cfg(test)]").map_or(usize::MAX, |i| i + 1);
        for (line, lit) in string_literals(text).into_iter().filter(|(l, _)| *l < tests) {
            if let Some(kind) = code_citation(&lit).filter(|k| !VALUE_KINDS.contains(k))
                && !out.iter().any(|(l, _)| *l == line)
            {
                out.push((line, kind));
            }
        }
        out.sort_unstable();
    }
    out
}

/// The string literals of the Rust `text`, one piece per line they span: (line number, text). Comments, char
/// literals and lifetimes are skipped; a raw string (`r"…"`, `r#"…"#`) ends at its own closing mark.
fn string_literals(text: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    let mut piece = String::new();
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\n' => line += 1,
            '/' if next == Some('/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if next == Some('*') => {
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    line += usize::from(chars[i] == '\n');
                    i += 1;
                }
                i += 2;
                continue;
            }
            '\'' => {
                // A char literal ('"', '\'', 'x'); a lifetime has no closing quote two or three places on.
                if next == Some('\\') {
                    i += chars.get(i + 3..).and_then(|t| t.iter().position(|&q| q == '\'')).map_or(2, |p| p + 4);
                    continue;
                }
                if chars.get(i + 2) == Some(&'\'') {
                    i += 3;
                    continue;
                }
            }
            '"' | 'r' => {
                let raw = c == 'r' && (i == 0 || !chars[i - 1].is_alphanumeric() && chars[i - 1] != '_');
                let hashes = if raw { chars[i + 1..].iter().take_while(|&&h| h == '#').count() } else { 0 };
                let open = if raw { i + 1 + hashes } else { i };
                if c == '"' || (raw && chars.get(open) == Some(&'"')) {
                    let mut j = open + 1;
                    while let Some(&d) = chars.get(j) {
                        if d == '\\' && !raw {
                            if chars.get(j + 1) == Some(&'\n') {
                                line += 1;
                            }
                            j += 2;
                            continue;
                        }
                        if d == '"' && (0..hashes).all(|h| chars.get(j + 1 + h) == Some(&'#')) {
                            j += 1 + hashes;
                            break;
                        }
                        if d == '\n' {
                            out.push((line, std::mem::take(&mut piece)));
                            line += 1;
                        } else {
                            piece.push(d);
                        }
                        j += 1;
                    }
                    out.push((line, std::mem::take(&mut piece)));
                    i = j;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out.retain(|(_, t)| !t.trim().is_empty());
    out
}

/// The `.toml` files directly in `dir`.
fn toml_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect()
}

/// The citing lines of the Markdown `text`, fenced code blocks left out: (line number, kind).
fn doc_places(text: &str) -> Vec<(usize, &'static str)> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if let Some(kind) = (!fenced).then(|| citation(line)).flatten() {
            out.push((i + 1, kind));
        }
    }
    out
}

/// The current docs: the `.md` files under `dir`, leaving out the history (`archive/`) and open briefs (`briefs/`).
fn current_docs(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if !p.file_name().is_some_and(|n| n == "archive" || n == "briefs") {
                current_docs(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
}

/// The words of a `Status:` line that say a brief is finished.
const FINISHED: &[&str] = &["done", "delivered", "finished", "merged"];

/// Whether the Markdown `text` has a `Status:` line (bold or not) whose value starts with a word of [`FINISHED`].
fn marked_finished(text: &str) -> bool {
    text.lines().any(|line| {
        let t = line.trim_start_matches(|c: char| c == '>' || c == '*' || c == '-' || c.is_whitespace());
        let Some(value) = t.get(..7).filter(|h| h.eq_ignore_ascii_case("status:")).and(t.get(7..)) else { return false };
        let value = value.trim_start_matches(|c: char| c == '*' || c.is_whitespace());
        FINISHED.iter().any(|w| starts_ci(value, w) && ends_at(value, w.len()))
    })
}

/// The `.md` files directly in `docs/briefs/` that say they are finished.
fn finished_briefs(dir: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .filter(|p| std::fs::read_to_string(p).is_ok_and(|t| marked_finished(&t)))
        .collect();
    out.sort();
    out
}

/// The guard's problems, if any.
pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let mut out = Vec::new();
    for (_, _, dir, _) in super::classed_packages(meta)? {
        let Some(dir) = dir else { continue };
        let mut paths = Vec::new();
        super::rust_files(&dir.join("src"), &mut paths);
        // xtask's own strings are the guards' word lists and messages.
        let strings = !dir.ends_with("xtask");
        let mut paths: Vec<(PathBuf, &str, bool)> = paths.into_iter().map(|p| (p, "//", strings)).collect();
        // Tests are read for their comments only: their strings are fixtures and expected words.
        let mut tests = Vec::new();
        super::rust_files(&dir.join("tests"), &mut tests);
        paths.extend(tests.into_iter().map(|p| (p, "//", false)));
        paths.extend(toml_files(&dir.join("defaults")).into_iter().map(|p| (p, "#", false)));
        paths.push((dir.join("Cargo.toml"), "#", false));
        paths.sort();
        for (f, mark, strings) in paths {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            out.extend(
                places(&text, mark, strings)
                    .into_iter()
                    .map(|(l, kind)| format!("{rel}:{l}: a comment cites history ({kind}); say what the code does now, in domain words")),
            );
        }
    }
    for rel in super::defaults_guards::value_files(meta) {
        let text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        let cited = places(&text, "#", false).into_iter();
        out.extend(cited.map(|(l, kind)| format!("{rel}:{l}: a comment cites history ({kind}); say what the value is for, in domain words")));
    }
    let mut docs = Vec::new();
    current_docs(&root.join("docs"), &mut docs);
    docs.sort();
    for f in docs {
        let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        out.extend(
            doc_places(&text)
                .into_iter()
                .map(|(l, kind)| format!("{rel}:{l}: a current doc cites history ({kind}); say what is true now, or move it to docs/archive/")),
        );
    }
    for f in finished_briefs(&root.join("docs").join("briefs")) {
        let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        out.push(format!("{rel}: the brief says it is finished; move it to docs/archive/briefs/ with its banner and index row"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_are_found_and_domain_text_is_not() {
        let hits: &[(&str, &str)] = &[
            ("/// Brief 038: the cable list.", "a brief or design number"),
            ("// (design 065 §4)", "a section mark"),
            ("//! as lane 068 writes them", "a lane"),
            ("// the end of lane R9", "a lane"),
            ("// FP2: part data", "a proposal finding (FP)"),
            ("/// Refused on a broken page (PROJ-02).", "a requirement id"),
            ("// Reviewer 029: kept as it was", "a role of the agent workflow"),
            ("// (overseer ruling, M1 review)", "a role of the agent workflow"),
            ("// the owner's decision on sizes", "an owner ruling"),
            ("/// sizes (owner, 2026-11-12)", "an owner ruling"),
            ("// a ruling on sizes", "a ruling"),
            ("// checked by hand 2026-11-21", "a date"),
            ("// UI rev 3 colours", "a UI revision"),
            ("// as 030 keeps them", "a brief number"),
            ("// the review drawer (048b)", "a brief number"),
            ("// review 2026-11, finding 8", "a review finding"),
            ("// (review of PR #57, 4)", "a review or pull request"),
            ("// Review of #108: a fuse", "a review or pull request"),
            ("// hand-rolled (#113)", "an issue or pull request number"),
            ("// embedded here (#53: the tests moved)", "an issue or pull request number"),
            ("// end-gate review", "a review or pull request"),
            ("// definition key, review M1 2.1", "a review or pull request"),
            ("// cut 12 moved it", "a cut or slice of a plan"),
            ("let x = 1; // brief 012", "a brief or design number"),
            ("// as this brief asks", "a brief, lane or plan step"),
            ("// This lane's list", "a brief, lane or plan step"),
            ("// rows are checked (R7).", "a plan step"),
            ("// (R1 to R3) hold", "a plan step"),
            ("// the default size (brief", "a citation cut short"),
            ("// kept here (design)", "a citation cut short"),
            ("// only DXF since 0.2.2", "a product version"),
            ("// as PR 88 did", "a brief, lane or plan step"),
        ];
        for (line, kind) in hits {
            assert_eq!(comment_of(line, "//").and_then(code_citation), Some(*kind), "{line}");
        }
        let clean = [
            "/// The jumper bar on lane 0 of the strip.",
            "/// A tag such as `JB-10` or `-Q01`.",
            "// PLC address %Q2.2 or Q4.",
            "// 10 000 references, 1 000 pages",
            "/// assert!((x - 3.57).abs() < 0.005);",
            "/// The route: 2 to 4,096 [x, y] points.",
            "/// Now, UTC, `2026-11-12T14:30:05Z`.",
            "/// The revision bar: `Rev A, 2026-11-08: read-only`.",
            "// ConnectionPointOwner and the owner device",
            "// the review drawer lists drafts",
            "// a design rule for the frame",
            "// file 2 of 3",
            "/// Marked `// ECAD-SEAM(owner):` in code.",
            "let s = \"brief 012 // design 065\";",
            "/// An A3 sheet (A3) by default.",
            "/// The gland (M20); a route re-checked (I23).",
            "/// Listening on 127.0.0.1:47823; the build `ECAD 0.3.0-dev`.",
            "/// A lane dot of the Changes graph, in the lane's colour.",
            "// a brief pause (a designer's call)",
            "// the lane is a jumper bar's",
            "/// 2.5 mm² (2.5) wires",
            "/// Canvas colours (design tokens, on the dark canvas).",
        ];
        for line in clean {
            assert_eq!(comment_of(line, "//").and_then(code_citation), None, "{line}");
        }
    }

    /// String literals are read, over several lines and past escapes; a date in a string is a value.
    #[test]
    fn string_literals_are_read() {
        let rs = r##"let a = '"';
let b = "plain";
let c = "one\
 (design 046 §3)";
let d = r#"brief 012"#;
let e = "2026-11-12";
"##;
        assert_eq!(places(rs, "//", true), vec![(4, "a section mark"), (5, "a brief or design number")]);
        let lits: Vec<String> = string_literals(r#"x('\'', "a\"b", 'q'); // "c""#).into_iter().map(|(_, t)| t).collect();
        assert_eq!(lits, ["ab"]);
    }

    /// A comment that opens with a step tag is history; a phase, a paper size, an invariant or a guard is not.
    #[test]
    fn a_leading_step_tag_is_found() {
        let rs = "// F2a: loose parts\n/// T2, every kind\n//! C1: one sample\n// L1: the phase\n/// A3: 420 by 297\n// I14: valid\n";
        assert_eq!(places(rs, "//", false), vec![(1, "a plan step"), (2, "a plan step"), (3, "a plan step")]);
        assert_eq!(places("# F2: same bytes\n", "#", false), vec![]);
    }

    #[test]
    fn places_names_the_lines() {
        assert_eq!(places("fn a() {}\n// Brief 038: x\nlet s = \"ok\";\n", "//", true), vec![(2, "a brief or design number")]);
        let toml = "# Brief 047: the BOM.\n\"a.b\" = 2.5   # owner, 2026-11-15\nname = \"#1 §\"\n";
        assert_eq!(places(toml, "#", false), vec![(1, "a brief or design number"), (2, "a date")]);
        let md = "# Cables\n\nAs brief 059 planned.\n```json\n{\"date\": 2026-11-12}\n```\nA cable groups wires.\n";
        assert_eq!(doc_places(md), vec![(3, "a brief or design number")]);
        // A doc names releases and briefs on purpose.
        assert_eq!(doc_places("### 0.2.4: tidy up\nWhen this brief is done, it moves.\n"), Vec::<(usize, &str)>::new());
    }

    /// A brief whose status says it is finished is found; an open one is not.
    #[test]
    fn a_finished_brief_is_found() {
        for done in ["Status: Done", "**Status:** delivered (PR 9)", "> Status: Finished", "- status: merged into dev"] {
            assert!(marked_finished(&format!("# Brief 080\n\n{done}\n")), "{done}");
        }
        for open in ["Status: Approved", "**Status:** Draft", "Status: donee", "The status: done later", "Status:"] {
            assert!(!marked_finished(&format!("# Brief 080\n\n{open}\n")), "{open}");
        }
    }

    /// The history and the open briefs are left out; every other `.md` under `docs/` is read.
    #[test]
    fn current_docs_leave_out_the_archive_and_briefs() {
        let tmp = tempfile::Builder::new().prefix("xtask-docs-").tempdir().unwrap();
        let base = tmp.path().to_path_buf();
        for d in ["user", "archive/briefs", "briefs"] {
            std::fs::create_dir_all(base.join(d)).unwrap();
        }
        for f in ["README.md", "user/wires.md", "archive/README.md", "archive/briefs/001-x.md", "briefs/080-y.md", "user/note.txt"] {
            std::fs::write(base.join(f), "x").unwrap();
        }
        let mut found = Vec::new();
        current_docs(&base, &mut found);
        let mut names: Vec<String> = found.iter().map(|p| p.strip_prefix(&base).unwrap().to_string_lossy().replace('\\', "/")).collect();
        names.sort();
        assert_eq!(names, ["README.md", "user/wires.md"]);
    }
}
