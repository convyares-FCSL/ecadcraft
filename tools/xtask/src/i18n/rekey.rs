//! `cargo xtask i18n rekey [--dry-run]`: gives every English text the app shows a message id, and rewrites
//! the app's English-keyed lookups to read by id. Re-runnable: run it again after merging work that still
//! looks text up by its English, and only that new text changes.
//!
//! - In `ecad-app`, a lookup handed a literal (`i18n::t("Search")`, `i18n::format("Page {n}", &[…])`,
//!   `i18n::count(n, "{n} page", "{n} pages")`) becomes `tr!("area.search")` (`tr!("area.page_n", n = …)`,
//!   `tr!("area.n_page", n = n)`); when its values are not a plain list of `("name", value)` pairs matching
//!   the placeholders it becomes `crate::text::format_id("…", values)`. A lookup handed anything else
//!   (a const, a table field) becomes `crate::text::label(…)` (`format_label`, `count_label`), which finds
//!   the id by the English.
//! - English the app, the UI kit and the engine keep as data (consts, `const fn` bodies, `label: "…"`
//!   fields, the UI kit's own lookups, tool prompts) gets an id in `en.json`, so `label` and the canvas's
//!   overlay find it; that code is not changed.
//!
//! Ids are the source file's area (`cables/editor.rs` → `cables.editor`; the UI kit under `widgets.`, tool
//! prompts under `prompt.`) and a slug of the English, made unique. One English text has one id. The
//! English each id was made from is kept in `locales/rekey-map.json`, so a re-run gives the same text the
//! same id.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use super::{Catalog, Message, json_text, locales, read_catalog, read_json, write_catalog};
use crate::ui_text::{Literal, close_of, const_fn_spans, const_items, lex, reads_as_english};

/// The map file's key for a message: a text as it is, a plural as `@plural<TAB>one|other`.
fn map_key(m: &Message) -> String {
    match m {
        Message::Text(t) => t.clone(),
        Message::Plural { one, other } => format!("@plural\t{one}|{other}"),
    }
}

/// A Rust string literal's contents as the string it makes.
pub(crate) fn unescape(lit: &str) -> String {
    let mut out = String::new();
    let mut chars = lit.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('u') => {
                let hex: String = chars.by_ref().skip_while(|c| *c == '{').take_while(|c| *c != '}').collect();
                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                }
            }
            Some('\n') => {
                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// A file's area for its ids: `cables/editor.rs` → `cables.editor`, `cables/mod.rs` → `cables`, `lib.rs`
/// → `app`.
pub(crate) fn area(rel_to_src: &str) -> String {
    let path = rel_to_src.trim_end_matches(".rs").replace('\\', "/");
    let parts: Vec<&str> = path.split('/').filter(|p| *p != "mod").collect();
    let joined = parts.join(".").replace('-', "_");
    if joined.is_empty() || joined == "lib" || joined == "main" { "app".to_string() } else { joined }
}

/// The id slug of `english`: its first words, lower case, joined by `_`.
pub(crate) fn slug(english: &str) -> String {
    let lower = english.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut out = String::new();
    for w in words.iter().take(6) {
        if !out.is_empty() && out.len() + w.len() > 40 {
            break;
        }
        if !out.is_empty() {
            out.push('_');
        }
        out.push_str(w);
    }
    if out.is_empty() {
        out.push_str("text");
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'n');
    }
    out
}

/// The ids given so far: the English catalog, the map and the ids taken.
pub(crate) struct Ids {
    pub(crate) english: Catalog,
    pub(crate) map: BTreeMap<String, String>,
    taken: BTreeSet<String>,
    pub(crate) added: Vec<String>,
}

impl Ids {
    pub(crate) fn new(english: Catalog, map: BTreeMap<String, String>) -> Ids {
        let taken = english.messages.keys().chain(map.values()).cloned().collect();
        Ids { english, map, taken, added: vec![] }
    }

    /// The id of message `m` first seen in `area`: the map's, else an English message's with the same
    /// text, else a new one, which is added to the English catalog.
    pub(crate) fn id(&mut self, m: &Message, area: &str) -> String {
        let key = map_key(m);
        if let Some(id) = self.map.get(&key).filter(|id| self.english.messages.get(*id) == Some(m)) {
            return id.clone();
        }
        if let Some((id, _)) = self.english.messages.iter().find(|(_, e)| *e == m) {
            let id = id.clone();
            self.map.insert(key, id.clone());
            return id;
        }
        let text = match m {
            Message::Text(t) => t,
            Message::Plural { one, .. } => one,
        };
        let base = format!("{area}.{}", slug(text));
        let mut id = base.clone();
        let mut n = 2;
        while self.taken.contains(&id) {
            id = format!("{base}_{n}");
            n += 1;
        }
        self.taken.insert(id.clone());
        self.english.messages.insert(id.clone(), m.clone());
        self.map.insert(key, id.clone());
        self.added.push(id.clone());
        id
    }
}

/// `text` lexed, with the contents of its string literals blanked too (offsets kept), so brackets and
/// commas inside a text never count as code.
fn lex_blank(text: &str) -> (String, Vec<Literal>) {
    let (code, lits) = lex(text);
    let mut bytes = code.into_bytes();
    for l in &lits {
        for b in bytes.iter_mut().take(l.end).skip(l.start + 1) {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }
    (String::from_utf8_lossy(&bytes).into_owned(), lits)
}

/// The literal that is exactly `text[a..b]` (trimmed), if any.
fn sole_literal<'l>(text: &str, lits: &'l [Literal], a: usize, b: usize) -> Option<&'l Literal> {
    let s = text.get(a..b)?;
    let start = a + (s.len() - s.trim_start().len());
    let end = b - (s.len() - s.trim_end().len());
    lits.iter().find(|l| l.start == start && l.end + 1 == end)
}

/// The top-level comma-separated pieces of `code[a..b]`, as ranges; an empty last piece (a trailing
/// comma) is dropped.
fn split_args(code: &str, a: usize, b: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut from = a;
    for (i, c) in code[a..b].char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push((from, a + i));
                from = a + i + 1;
            }
            _ => {}
        }
    }
    out.push((from, b));
    if out.last().is_some_and(|(x, y)| code[*x..*y].trim().is_empty()) {
        out.pop();
    }
    out
}

/// A lookup call in the app: its kind, where its text starts (the path), its bracket and its close.
struct Call {
    kind: &'static str,
    start: usize,
    open: usize,
    close: usize,
}

/// The app's lookup calls in `code` (`i18n::t(`, `format(` and `count(`, bare or as
/// `ecad_canvas::view::i18n::…`; the UI kit's are left).
fn calls(code: &str) -> Vec<Call> {
    let mut out = Vec::new();
    for kind in ["t", "format", "count"] {
        let needle = format!("i18n::{kind}(");
        let mut from = 0;
        while let Some(at) = code[from..].find(&needle).map(|n| from + n) {
            from = at + needle.len();
            let start = code[..at].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':')).map_or(0, |n| n + 1);
            let path = &code[start..at];
            if !(path.is_empty() || path == "ecad_canvas::view::") {
                continue;
            }
            let open = at + needle.len() - 1;
            if let Some(close) = close_of(code, open) {
                out.push(Call { kind, start, open, close });
            }
        }
    }
    out.sort_by_key(|c| c.start);
    out
}

/// What one rewrite pass did to a file.
#[derive(Debug, Default)]
pub(crate) struct Rewrote {
    pub(crate) by_id: usize,
    pub(crate) by_english: usize,
}

/// `text` (a product source of the app, in `area`) with its innermost lookup calls rewritten, once.
fn rewrite_once(text: &str, area: &str, ids: &mut Ids, done: &mut Rewrote) -> String {
    let (code, lits) = lex_blank(text);
    let found = calls(&code);
    let innermost: Vec<&Call> = found.iter().filter(|c| !found.iter().any(|o| o.start > c.open && o.start < c.close)).collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for c in innermost {
        let args = split_args(&code, c.open + 1, c.close);
        let arg = |i: usize| args.get(i).map(|(a, b)| text[*a..*b].trim());
        let lit = |i: usize| args.get(i).and_then(|(a, b)| sole_literal(text, &lits, *a, *b)).map(|l| unescape(&l.text));
        let replacement = match (c.kind, args.len()) {
            ("t", 1) => match lit(0) {
                Some(english) => {
                    done.by_id += 1;
                    format!("tr!(\"{}\")", ids.id(&Message::Text(english), area))
                }
                None => {
                    done.by_english += 1;
                    format!("crate::text::label({})", arg(0).unwrap_or_default())
                }
            },
            ("format", 2) => {
                let values = arg(1).unwrap_or_default();
                match lit(0) {
                    Some(english) => {
                        done.by_id += 1;
                        let id = ids.id(&Message::Text(english.clone()), area);
                        match named_values(text, &code, &lits, args[1]) {
                            Some(pairs)
                                if pairs.iter().map(|(n, _)| n.as_str()).collect::<BTreeSet<_>>() == super::placeholders(&english)
                                    && unique(&pairs) =>
                            {
                                let list: Vec<String> = pairs.iter().map(|(n, v)| format!("{n} = {v}")).collect();
                                format!("tr!(\"{id}\", {})", list.join(", "))
                            }
                            _ => format!("crate::text::format_id(\"{id}\", {values})"),
                        }
                    }
                    None => {
                        done.by_english += 1;
                        format!("crate::text::format_label({}, {values})", arg(0).unwrap_or_default())
                    }
                }
            }
            ("count", 3) => {
                let n = arg(0).unwrap_or_default();
                match (lit(1), lit(2)) {
                    (Some(one), Some(other)) => {
                        done.by_id += 1;
                        let only_n = super::placeholders(&one).iter().chain(super::placeholders(&other).iter()).all(|p| *p == "n");
                        let id = ids.id(&Message::Plural { one, other }, area);
                        if only_n {
                            format!("tr!(\"{id}\", n = {n})")
                        } else {
                            format!("crate::text::plural_id(\"{id}\", crate::text::count_of(&({n})), &[(\"n\", ({n}).to_string())])")
                        }
                    }
                    _ => {
                        done.by_english += 1;
                        format!("crate::text::count_label({n}, {}, {})", arg(1).unwrap_or_default(), arg(2).unwrap_or_default())
                    }
                }
            }
            _ => continue,
        };
        out.push_str(&text[at..c.start]);
        out.push_str(&replacement);
        at = c.close + 1;
    }
    out.push_str(&text[at..]);
    out
}

fn unique(pairs: &[(String, String)]) -> bool {
    let names: BTreeSet<&str> = pairs.iter().map(|(n, _)| n.as_str()).collect();
    names.len() == pairs.len()
}

/// The `("name", value)` pairs of a values argument written as `&[("a", x), ("b", y)]`, with each value's
/// source text; `None` when it is written any other way.
fn named_values(text: &str, code: &str, lits: &[Literal], (a, b): (usize, usize)) -> Option<Vec<(String, String)>> {
    let s = code.get(a..b)?;
    let lead = s.len() - s.trim_start().len();
    let inner_open = a + lead + s.trim_start().strip_prefix("&[").map(|_| 1)?;
    let close = close_of(code, inner_open)?;
    if !code[close + 1..b].trim().is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for (x, y) in split_args(code, inner_open + 1, close) {
        let piece = &code[x..y];
        let open = x + (piece.len() - piece.trim_start().len());
        if code.as_bytes().get(open) != Some(&b'(') {
            return None;
        }
        let tuple_close = close_of(code, open)?;
        if !code[tuple_close + 1..y].trim().is_empty() {
            return None;
        }
        let parts = split_args(code, open + 1, tuple_close);
        let [(na, nb), (va, vb)] = parts.as_slice() else { return None };
        let name = sole_literal(text, lits, *na, *nb)?;
        if name.text.contains('\\') || !name.text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        out.push((name.text.clone(), text[*va..*vb].trim().to_string()));
    }
    Some(out)
}

/// `text` with every app lookup call rewritten (innermost first, until none is left), and its imports
/// fixed: `use ecad_text_macros::tr;` added where `tr!` is now used, `use ecad_canvas::view::i18n;`
/// dropped where nothing uses it any more. Test modules are rewritten too.
pub(crate) fn rewrite_file(text: &str, area: &str, ids: &mut Ids, done: &mut Rewrote) -> String {
    let mut whole = text.to_string();
    loop {
        let next = rewrite_once(&whole, area, ids, done);
        if next == whole {
            break;
        }
        whole = next;
    }
    let (code, _) = lex_blank(&whole);
    let uses_tr = code.match_indices("tr!(").any(|(i, _)| !code[..i].ends_with(|c: char| c == ':' || c == '_' || c.is_ascii_alphanumeric()));
    if uses_tr && !code.contains("use ecad_text_macros::tr;") {
        let at = code.match_indices("\nuse ").next().map(|(i, _)| i + 1).or_else(|| code.starts_with("use ").then_some(0));
        if let Some(at) = at {
            whole.insert_str(at, "use ecad_text_macros::tr;\n");
        }
    }
    let import = "use ecad_canvas::view::i18n;\n";
    let (code, _) = lex_blank(&whole);
    let bare_use = code.match_indices("i18n::").any(|(i, _)| !code[..i].ends_with(|c: char| c == ':' || c == '_' || c.is_ascii_alphanumeric()));
    if whole.contains(import) && !bare_use {
        whole = whole.replacen(import, "", 1);
    }
    whole
}

/// The English the app, the UI kit and the engine keep as data, with each one's area: const and static
/// items, `const fn` bodies and `label: "…"` fields that read as English; in the UI kit, its own lookups'
/// literals too; in the engine, literal tool prompts (`Prompt::new("…")`).
pub(crate) fn data_texts(rel_to_src: &str, text: &str, krate: &str) -> Vec<(Message, String)> {
    let product = crate::types_guards::product_part(text);
    let (code, lits) = lex_blank(product);
    let mut out = Vec::new();
    let base = area(rel_to_src);
    if krate == "ecad-engine" {
        for l in &lits {
            if code[..l.start].trim_end().ends_with("Prompt::new(") {
                out.push((Message::Text(unescape(&l.text)), format!("prompt.{base}")));
            }
        }
        return out;
    }
    let area = if krate == "ecad-widgets" { format!("widgets.{base}") } else { base };
    let mut kept = const_items(&code);
    kept.extend(const_fn_spans(&code));
    let field = |at: usize| {
        let line_start = code[..at].rfind('\n').map_or(0, |n| n + 1);
        let before = code[line_start..at].trim_end();
        before.strip_suffix(':').is_some_and(|h| !h.ends_with(':') && h.ends_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
    };
    for l in &lits {
        let held = kept.iter().any(|(a, b)| *a <= l.start && l.start < *b) || field(l.start);
        let english = unescape(&l.text);
        if held && reads_as_english(&l.text) && !english.trim().is_empty() {
            out.push((Message::Text(english), area.clone()));
        }
    }
    if krate == "ecad-widgets" {
        for c in calls(&code) {
            let args = split_args(&code, c.open + 1, c.close);
            let lit = |i: usize| args.get(i).and_then(|(a, b)| sole_literal(product, &lits, *a, *b)).map(|l| unescape(&l.text));
            match c.kind {
                "count" => {
                    if let (Some(one), Some(other)) = (lit(2), lit(3)) {
                        out.push((Message::Plural { one, other }, area.clone()));
                    }
                }
                _ => {
                    if let Some(e) = lit(1) {
                        out.push((Message::Text(e), area.clone()));
                    }
                }
            }
        }
    }
    out
}

fn sources(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    crate::rust_files(dir, &mut files);
    files.sort();
    files
}

/// `cargo xtask i18n rekey [--dry-run]`.
pub(crate) fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let dry = args.iter().any(|a| a == "--dry-run");
    let map_path = locales(root).join("rekey-map.json");
    let map: BTreeMap<String, String> = if map_path.is_file() {
        read_json(&map_path)?.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()
    } else {
        BTreeMap::new()
    };
    let mut ids = Ids::new(read_catalog(root, "en")?, map);
    let mut writes: Vec<(std::path::PathBuf, String)> = Vec::new();
    let mut total = Rewrote::default();
    for krate in ["ecad-app", "ecad-widgets", "ecad-engine"] {
        let src = root.join("crates").join(krate).join("src");
        for f in sources(&src) {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let rel = f.strip_prefix(&src).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            if krate == "ecad-app" {
                let mut done = Rewrote::default();
                let new = rewrite_file(&text, &area(&rel), &mut ids, &mut done);
                if new != text {
                    println!("{krate}/{rel}: {} by id, {} by English", done.by_id, done.by_english);
                    writes.push((f.clone(), new.clone()));
                }
                total.by_id += done.by_id;
                total.by_english += done.by_english;
                for (m, a) in data_texts(&rel, &new, krate) {
                    ids.id(&m, &a);
                }
            } else {
                for (m, a) in data_texts(&rel, &text, krate) {
                    ids.id(&m, &a);
                }
            }
        }
    }
    println!(
        "{} lookups now by id, {} by English through label; {} new ids ({} English messages in all)",
        total.by_id,
        total.by_english,
        ids.added.len(),
        ids.english.messages.len()
    );
    if dry {
        println!("--dry-run: nothing written");
        return Ok(());
    }
    for (f, text) in writes {
        std::fs::write(&f, text).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    write_catalog(root, "en", &ids.english)?;
    let map: BTreeMap<String, Value> = ids.map.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
    std::fs::write(&map_path, json_text(map)).map_err(|e| format!("{}: {e}", map_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Ids {
        Ids::new(Catalog::default(), BTreeMap::new())
    }

    #[test]
    fn lookups_with_literals_are_read_by_id_and_the_rest_by_english() {
        let src = "use ecad_canvas::view::i18n;\n\nfn f(n: usize) {\n    ui.label(i18n::t(\"Search\"));\n    ui.label(i18n::t(SAVE));\n    let s = i18n::format(\n        \"Page {n} of {total}\",\n        &[(\"n\", n.to_string()), (\"total\", i18n::count(n as u64, \"{n} page\", \"{n} pages\"))],\n    );\n    let w = i18n::format(\"Wire {w}\", &values);\n    let c = i18n::format(\"Kept, {b} (open\", &[(\"b\", b)]);\n    let e = ecad_widgets::i18n::t(ui.ctx(), \"Kept\");\n}\n";
        let mut ids = ids();
        let mut done = Rewrote::default();
        let out = rewrite_file(src, "pages.list", &mut ids, &mut done);
        assert!(out.starts_with("use ecad_text_macros::tr;\n"), "{out}");
        assert!(!out.contains("use ecad_canvas::view::i18n;"), "the old import goes once nothing uses it: {out}");
        assert!(out.contains("tr!(\"pages.list.search\")"), "{out}");
        assert!(out.contains("crate::text::label(SAVE)"), "{out}");
        assert!(out.contains("tr!(\"pages.list.page_n_of_total\", n = n.to_string(), total = tr!(\"pages.list.n_page\", n = n as u64))"), "{out}");
        assert!(out.contains("crate::text::format_id(\"pages.list.wire_w\", &values)"), "{out}");
        assert!(out.contains("tr!(\"pages.list.kept_b_open\", b = b)"), "commas and brackets inside a text are not code: {out}");
        assert!(out.contains("ecad_widgets::i18n::t(ui.ctx(), \"Kept\")"), "the UI kit's lookups stay: {out}");
        assert_eq!(ids.english.messages.get("pages.list.n_page"), Some(&Message::Plural { one: "{n} page".into(), other: "{n} pages".into() }));
        let again = rewrite_file(&out, "pages.list", &mut ids, &mut done);
        assert_eq!(again, out, "a second run changes nothing");
    }

    #[test]
    fn one_english_text_has_one_id_and_a_new_text_never_takes_a_used_id() {
        let mut ids = ids();
        let a = ids.id(&Message::Text("Save".into()), "cables");
        let b = ids.id(&Message::Text("Save".into()), "pages");
        let c = ids.id(&Message::Text("save".into()), "cables");
        assert_eq!(a, b);
        assert_ne!(a, c);
        let mut again = Ids::new(ids.english.clone(), ids.map.clone());
        assert_eq!(again.id(&Message::Text("save".into()), "x"), c, "the map gives a re-run the same id");
    }
}
