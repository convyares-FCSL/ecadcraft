//! On-screen text in ECAD's UI crates is translated where it is shown (`docs/developer/localization.md`).
//! In the app (`ecad-app`) a message is read by its id, `tr!("area.name")`, so English never stands in
//! its code: a const or a table field that keeps English (which tests name) is read through
//! `text::label`, `text::format_label` or `text::count_label`. The UI kit (`ecad-widgets`) keeps its
//! English-keyed lookup (`i18n::t(ui.ctx(), "Search")`, `format`, `count`), translated by the app.
//!
//! The guard reads string literals that look like English (a capital-led word, or two words with a
//! space). In the app it refuses every one outside the places below; in the UI kit, those not handed
//! straight to its lookup. It is a plain ban, at zero, with no allowlist: English on screen that skips
//! the catalogs would stay English in every language. It also reads the uses of a `const` that holds
//! such text, which must reach the screen through those calls.
//!
//! Not on screen, so not read: `const` and `static` items themselves (they keep the English key,
//! which tests name); ids and command text (no capital, no space: `ecad.page.next`); a literal
//! compared or looked up (`==`, `starts_with(`, `get(`, a match pattern, `Id::new(`); JSON for agents
//! (`json!`), a refusal sent to an agent (`not_run(`, `failed(`); error
//! text (`Err(`, `map_err`, `ok_or`, `#[error(`, `write!(f`, printing), which the error lane owns
//! and whose translation is decided with the first catalog; attributes; raw and byte strings.

use std::collections::BTreeSet;

/// The UI kit's calls that look on-screen text up: a literal or a const handed straight to one passes.
pub(crate) const LOOKUP_CALLS: &[&str] = &["i18n::t(", "i18n::format(", "i18n::count(", "i18n::menu("];

/// The app's calls that read English kept in a const or a field: a const handed straight to one passes.
/// A literal never does: the app reads a message by its id (`tr!`).
pub(crate) const APP_LABEL_CALLS: &[&str] = &["text::label(", "text::format_label(", "text::count_label("];

/// Text on the line before a literal that makes it error text: errors are left to their own lane.
const ERROR_CONTEXT: &[&str] =
    &["Err(", "map_err(", "ok_or(", "ok_or_else(", "#[error(", "write!(f", "writeln!(f", "eprintln!(", "println!(", "log::", "tracing::"];

/// Calls whose argument is compared or looked up, not shown: a literal handed straight to one passes.
const DATA_CALLS: &[&str] = &[
    "starts_with(",
    "ends_with(",
    "strip_prefix(",
    "strip_suffix(",
    "contains(",
    "split(",
    "split_once(",
    "find(",
    "rfind(",
    "replace(",
    "get(",
    "insert(",
    "remove(",
    "contains_key(",
    "eq_ignore_ascii_case(",
    "Id::new(",
    "Id::unique(",
    "id_salt(",
    "push_id(",
    "not_run(",
    "failed(",
];

/// A string literal: byte offsets of its opening and closing quote, and its contents.
pub(crate) struct Literal {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) text: String,
}

/// Whether `s` reads as English: a capital-led word (`Search`, not `GridRows`), or two words with a
/// space (`not drawn`).
pub(crate) fn reads_as_english(s: &str) -> bool {
    let words: Vec<(usize, &str)> = word_spans(s);
    let capital = words.iter().any(|(_, w)| {
        let mut c = w.chars();
        c.next().is_some_and(|f| f.is_ascii_uppercase()) && w.len() > 1 && c.all(|x| x.is_ascii_lowercase() || x == '\'')
    });
    let pair = words.windows(2).any(|p| {
        let (a, wa) = p[0];
        let (b, wb) = p[1];
        let gap = &s[a + wa.len()..b];
        wa.len() > 1 && wb.len() > 1 && !gap.is_empty() && gap.chars().all(|c| c == ' ')
    });
    capital || pair
}

/// The runs of ASCII letters and `'` in `s`, with their byte offsets.
fn word_spans(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in s.char_indices() {
        let letter = c.is_ascii_alphabetic() || (c == '\'' && start.is_some());
        match (letter, start) {
            (true, None) => start = Some(i),
            (false, Some(b)) => {
                out.push((b, &s[b..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(b) = start {
        out.push((b, &s[b..]));
    }
    // A word next to a digit or `_` is part of a name or a number (`x2`, `rating_table`), not a word.
    out.retain(|(b, w)| {
        let before = s[..*b].chars().next_back();
        let after = s[b + w.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_digit() || c == '_') && !after.is_some_and(|c| c.is_ascii_digit() || c == '_')
    });
    out
}

/// `text` with comments blanked to spaces (offsets and lines kept), and its plain string literals;
/// raw and byte strings are blanked too.
pub(crate) fn lex(text: &str) -> (String, Vec<Literal>) {
    let b = text.as_bytes();
    let mut code = b.to_vec();
    let mut lits = Vec::new();
    let mut i = 0;
    let blank = |code: &mut Vec<u8>, from: usize, to: usize| {
        for c in code.iter_mut().take(to).skip(from) {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    while i < b.len() {
        let c = b[i];
        let prev_ident = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            let end = text[i..].find('\n').map_or(b.len(), |n| i + n);
            blank(&mut code, i, end);
            i = end;
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let end = text[i + 2..].find("*/").map_or(b.len(), |n| i + 2 + n + 2);
            blank(&mut code, i, end);
            i = end;
        } else if (c == b'r' || c == b'b') && !prev_ident && matches!(b.get(i + 1), Some(b'"' | b'#' | b'r')) {
            // r"…", r#"…"#, b"…", br"…": skipped whole.
            let mut j = i + 1;
            if c == b'b' && b.get(j) == Some(&b'r') {
                j += 1;
            }
            let hashes = b[j..].iter().take_while(|x| **x == b'#').count();
            j += hashes;
            if b.get(j) != Some(&b'"') {
                i += 1;
                continue;
            }
            let close = format!("\"{}", "#".repeat(hashes));
            let raw = c == b'r' || b.get(i + 1) == Some(&b'r');
            let end = if raw {
                text[j + 1..].find(&close).map_or(b.len(), |n| j + 1 + n + close.len())
            } else {
                string_end(b, j).map_or(b.len(), |e| e + 1)
            };
            blank(&mut code, i, end);
            i = end;
        } else if c == b'\'' {
            // A char literal ('"', '\'', '\u{b7}'), else a lifetime.
            let end = if b.get(i + 1) == Some(&b'\\') {
                text[i + 2..].find('\'').map(|n| i + 2 + n + 1)
            } else {
                text[i + 1..].chars().next().and_then(|ch| (b.get(i + 1 + ch.len_utf8()) == Some(&b'\'')).then(|| i + 1 + ch.len_utf8() + 1))
            };
            i = end.unwrap_or(i + 1);
        } else if c == b'"' {
            let end = string_end(b, i).unwrap_or(b.len().saturating_sub(1));
            lits.push(Literal { start: i, end, text: text.get(i + 1..end).unwrap_or_default().to_string() });
            i = end + 1;
        } else {
            i += 1;
        }
    }
    (String::from_utf8(code).unwrap_or_default(), lits)
}

/// The offset of the quote closing the string opened at `open`.
fn string_end(b: &[u8], open: usize) -> Option<usize> {
    let mut j = open + 1;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            b'"' => return Some(j),
            _ => j += 1,
        }
    }
    None
}

/// The byte ranges of `const` and `static` items in `code`, from the keyword to their `;`.
pub(crate) fn const_items(code: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut offset = 0;
    for line in code.split_inclusive('\n') {
        let t = line.trim_start();
        let t = t.strip_prefix("pub(crate) ").or_else(|| t.strip_prefix("pub ")).unwrap_or(t);
        if (t.starts_with("const ") || t.starts_with("static ")) && !t.starts_with("const fn ") && t.contains(':') {
            let end = item_end(code, offset).unwrap_or(code.len());
            out.push((offset, end));
        }
        offset += line.len();
    }
    out
}

/// The offset just past the `;` that ends the item starting at `from` (brackets balanced).
fn item_end(code: &str, from: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in code[from..].char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth == 0 => return Some(from + i + 1),
            _ => {}
        }
    }
    None
}

/// The byte ranges of the macro calls `name!(…)` in `code`.
fn macro_spans(code: &str, name: &str) -> Vec<(usize, usize)> {
    let pat = format!("{name}!(");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = code[from..].find(&pat).map(|n| from + n) {
        let open = at + pat.len() - 1;
        out.push((at, close_of(code, open).unwrap_or(code.len())));
        from = open + 1;
    }
    out
}

/// The offset of the bracket closing the one at `open`.
pub(crate) fn close_of(code: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in code[open..].char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The byte ranges of `const fn` bodies in `code`: a const fn cannot call the lookup, so its words are
/// keys like a const's, looked up where they are shown.
pub(crate) fn const_fn_spans(code: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = code[from..].find("const fn ").map(|n| from + n) {
        from = at + 1;
        if let Some(open) = code[at..].find('{').map(|b| at + b) {
            out.push((at, close_of(code, open).unwrap_or(code.len())));
        }
    }
    out
}

/// The text from the start of the line holding `at` to `at`, and from just after `end` to the end of the line.
fn around(code: &str, at: usize, end: usize) -> (&str, &str) {
    let line_start = code[..at].rfind('\n').map_or(0, |n| n + 1);
    let line_end = code[end..].find('\n').map_or(code.len(), |n| end + n);
    (&code[line_start..at], code.get(end + 1..line_end).unwrap_or_default())
}

/// Whether the item at `at..=end` is shown without a lookup: not handed to one of `lookups`, and not in
/// a place the module docs exempt.
fn unlooked(code: &str, at: usize, end: usize, skip: &[(usize, usize)], lookups: &[&str]) -> bool {
    if skip.iter().any(|(a, b)| *a <= at && at < *b) {
        return false;
    }
    let (before, after) = around(code, at, end);
    // A const's path (`cp::JOIN`) is part of the item: the context is what comes before it.
    let mut b = before.trim_end();
    let mut segment = "";
    while let Some(head) = b.strip_suffix("::") {
        let cut = head.rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |n| n + 1);
        segment = &head[cut..];
        b = head[..cut].trim_end();
    }
    let a = after.trim_start();
    if before.trim_start().starts_with("#[") || before.trim_start().starts_with("use ") {
        return false;
    }
    if ERROR_CONTEXT.iter().any(|k| before.contains(k)) {
        return false;
    }
    // `Rect::NOTHING`: a type's own constant, not one of ECAD's words.
    if segment.starts_with(|c: char| c.is_ascii_uppercase()) && segment.chars().any(|c| c.is_ascii_lowercase()) {
        return false;
    }
    let compared = b.ends_with("==") || b.ends_with("!=") || a.starts_with("==") || a.starts_with("!=");
    let pattern = (a.starts_with('|') && !a.starts_with("||")) || (a.contains("=>") && !before.contains("=>"));
    if compared || pattern || DATA_CALLS.iter().any(|k| b.ends_with(k)) {
        return false;
    }
    !handed_to_lookup(code, at, lookups)
}

/// Whether the const use at `at` is a struct field's value (`empty: NOTHING`): the key is carried, and
/// the code that draws the field looks it up.
fn carried_in_field(code: &str, at: usize) -> bool {
    let line_start = code[..at].rfind('\n').map_or(0, |n| n + 1);
    let mut b = code[line_start..at].trim_end();
    while let Some(head) = b.strip_suffix("::") {
        b = head.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    }
    let Some(head) = b.trim_end().strip_suffix(':') else { return false };
    !head.ends_with(':') && head.ends_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Whether the item at `at` is an argument of the call it sits in directly, and that call is one of
/// `lookups`.
pub(crate) fn handed_to_lookup(code: &str, at: usize, lookups: &[&str]) -> bool {
    let mut depth = 0i32;
    for (i, c) in code[..at].char_indices().rev() {
        match c {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '(' => return lookups.iter().any(|k| code[..=i].ends_with(k)),
            '[' | '{' | ';' => return false,
            _ => {}
        }
    }
    false
}

/// The names of the `const`/`static` items in `text`, each with whether it holds on-screen English.
/// A name that some other item also uses for something else (`radius::FIELD`) cannot be told apart by
/// name, so the caller drops it.
pub(crate) fn english_consts(text: &str) -> Vec<(String, bool)> {
    let text = crate::types_guards::product_part(text);
    let (code, lits) = lex(text);
    let mut out = Vec::new();
    for (a, b) in const_items(&code) {
        let head = code[a..b].trim_start();
        let head = head.strip_prefix("pub(crate) ").or_else(|| head.strip_prefix("pub ")).unwrap_or(head);
        let Some(rest) = head.strip_prefix("const ").or_else(|| head.strip_prefix("static ")) else { continue };
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let ty = rest.split_once(':').map(|(_, t)| t.split_once('=').map_or(t, |(t, _)| t)).unwrap_or_default();
        let one_str = ty.trim().trim_start_matches('&').trim_start_matches("'static").trim() == "str";
        if one_str && lits.iter().any(|l| a <= l.start && l.start < b && reads_as_english(&l.text)) {
            out.push((name, true));
        } else {
            out.push((name, false));
        }
    }
    out
}

/// The places in one ECAD UI source file (`rel`, `/` separated) that show English without the lookup:
/// a literal, or a use of one of `names` (consts holding English, from every UI crate), as
/// `rel:line: text`. A file of the app (`crates/ecad-app/`) is held to the app's rule. The trailing
/// `#[cfg(test)]` module is skipped.
pub(crate) fn screen_text_places(rel: &str, text: &str, names: &BTreeSet<String>) -> Vec<String> {
    let app = rel.starts_with("crates/ecad-app/");
    let (literal_lookups, const_lookups): (&[&str], &[&str]) = if app { (&[], APP_LABEL_CALLS) } else { (LOOKUP_CALLS, LOOKUP_CALLS) };
    let text = crate::types_guards::product_part(text);
    let (code, lits) = lex(text);
    let mut skip = const_items(&code);
    skip.extend(macro_spans(&code, "json"));
    skip.extend(const_fn_spans(&code));
    let mut lines = BTreeSet::new();
    for l in &lits {
        if reads_as_english(&l.text) && unlooked(&code, l.start, l.end, &skip, literal_lookups) {
            lines.insert(code[..l.start].matches('\n').count());
        }
    }
    let mut bare = code.clone().into_bytes();
    for l in &lits {
        for c in bare.iter_mut().take(l.end).skip(l.start + 1) {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    }
    let bare = String::from_utf8(bare).unwrap_or_default();
    for (at, word) in identifiers(&bare) {
        if names.contains(word) && !carried_in_field(&code, at) && unlooked(&code, at, at + word.len() - 1, &skip, const_lookups) {
            lines.insert(code[..at].matches('\n').count());
        }
    }
    lines.into_iter().map(|i| format!("{rel}:{}: {}", i + 1, text.lines().nth(i).unwrap_or_default().trim())).collect()
}

/// The upper-case identifiers in `code` (const names), with their offsets; a path's last segment counts.
fn identifiers(code: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let b = code.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let start_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        if start_ok && b[i].is_ascii_uppercase() {
            let end = code[i..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(code.len(), |n| i + n);
            let word = &code[i..end];
            if word.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') && word.len() > 1 {
                out.push((i, word));
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_screen_english_must_go_through_the_lookup() {
        let names: BTreeSet<String> = ["SAVE".to_string()].into_iter().collect();
        // (source line, refused)
        let cases: &[(&str, bool)] = &[
            (r#"ui.label("Search");"#, true),
            (r#"ui.label("not drawn");"#, true),
            (r#"ui.label(i18n::t("Search"));"#, false),
            (r#"ui.label(crate::i18n::t(ui.ctx(), "Search"));"#, false),
            (r#"ui.label(i18n::format("Page {n}", &[("n", n.to_string())]));"#, false),
            (r#"ui.label(i18n::count(n, "{n} page", "{n} pages"));"#, false),
            (r#"ui.label(format!("Page {n}"));"#, true),
            (r#"ui.label("ecad.page.next");"#, false),
            (r#"ui.label("GridRows");"#, false),
            (r#"if s == "Saved" { }"#, false),
            (r#"if s.starts_with("Command: ") { }"#, false),
            (r#"Some("Socket") => 1,"#, false),
            (r#"return Err(format!("No such page {p}"));"#, false),
            (r#"let v = json!({"description": "Start a session."});"#, false),
            (r#"return not_run("the window cannot answer this just now");"#, false),
            (r##"let r = r#"{"note": "Not shown"}"#;"##, false),
            (r#"x.unwrap_or_else(|| "No project".into());"#, true),
            (r#"ui.button(SAVE);"#, true),
            (r#"ui.button(i18n::t(SAVE));"#, false),
            (r#"if x == SAVE { }"#, false),
            (r#"Table { empty: SAVE, }"#, false),
            (r#"let r = Rect::SAVE;"#, false),
        ];
        for (line, refused) in cases {
            let text = format!("fn f() {{\n    {line}\n}}\n");
            let found = !screen_text_places("crates/ecad-widgets/src/a.rs", &text, &names).is_empty();
            assert_eq!(found, *refused, "{line}");
        }
    }

    #[test]
    fn the_app_reads_messages_by_id_and_kept_english_through_label() {
        let names: BTreeSet<String> = ["SAVE".to_string()].into_iter().collect();
        // (source line, refused)
        let cases: &[(&str, bool)] = &[
            (r#"ui.label(tr!("pages.list.search"));"#, false),
            (r#"ui.label(tr!("pages.list.page_n", n = n));"#, false),
            (r#"ui.label(i18n::t("Search"));"#, true),
            (r#"ui.label(crate::text::label("Search"));"#, true),
            (r#"ui.label(tr!("pages.list.of", what = "Search"));"#, true),
            (r#"ui.button(crate::text::label(SAVE));"#, false),
            (r#"ui.button(i18n::t(SAVE));"#, true),
            (r#"ui.button(SAVE);"#, true),
            (r#"Table { empty: SAVE, }"#, false),
        ];
        for (line, refused) in cases {
            let text = format!("fn f() {{\n    {line}\n}}\n");
            let found = !screen_text_places("crates/ecad-app/src/a.rs", &text, &names).is_empty();
            assert_eq!(found, *refused, "{line}");
        }
    }

    #[test]
    fn consts_and_const_fns_keep_their_english() {
        let names = BTreeSet::new();
        let text = r#"
pub const SAVE: &str = "Save project";
const fn name(i: u8) -> &'static str {
    match i { 0 => "Select", _ => "Wire" }
}
#[cfg(test)]
mod tests {
    fn t() { ui.label("Test only"); }
}
"#;
        assert_eq!(screen_text_places("a.rs", text, &names), Vec::<String>::new());
        assert_eq!(english_consts(text), vec![("SAVE".to_string(), true)]);
    }
}
