//! `cargo xtask i18n`: ECAD's message catalogs (`crates/ecad-app/locales/`) and the review sheet a person
//! checks translations in.
//!
//! The catalogs: `en.json` (id → English), `fr.json` and `de.json` (id → translation). A message is a text
//! with `{placeholders}` or a plural, `{"one": …, "other": …}`. Beside each translation catalog,
//! `<lang>.status.json` holds what a person has said of a translation: `checked`, or `draft` with their note, and the
//! English they read, so a translation whose English changed since shows as stale. A translation with no
//! entry is a draft. `pending/*.json` (`{locale: {id: text}}`, one file per pull request) holds new messages
//! until they are folded in.
//!
//! - `report [--lang L] [--all]`: per language, the English messages, how many are translated, missing,
//!   draft, checked and stale, and the translations whose id English no longer has. A missing
//!   translation shows in English, so the report never fails.
//! - `export --lang L [--out PATH] [--csv]`: the review sheet, one row per English message: id, English,
//!   translation, status, checker comment, where it is used, what must be kept (placeholders, device
//!   tags, shortcuts). `.xlsx` by default (cells are text, so `-K1` or `+24 V` are never read as
//!   formulas); `--csv` writes UTF-8 CSV with a `sep=,` line for Excel. A plural shows its forms as
//!   `one|other`.
//! - `import --lang L PATH [--dry-run]`: the checked sheet back into the catalog, matched on id. A row
//!   whose translation loses a placeholder, a device tag, a shortcut, the closing ellipsis or the leading
//!   or trailing space of a piece joined to other text is refused and listed. A changed translation, or
//!   one marked `checked`, takes the sheet's status and comment; a checked or commented one records the English
//!   it was read against.
//! - `fold-pending [--dry-run]`: moves the pending files' messages into the catalogs (a translation
//!   arrives as a draft) and deletes the files. Run by hand on `dev`, never in a pull request.
//! - `rekey [--dry-run]`: gives the app's English-keyed text message ids and rewrites its lookups to
//!   read by id ([`rekey`]).
//!
//! Every file is written back with its ids sorted, so a diff stays small.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::ui_text::lex;

mod rekey;

/// The languages ECAD has a translation catalog for.
pub(crate) const LANGUAGES: &[&str] = &["fr", "de"];

/// The review sheet's columns, in order. Import finds them by these names.
const COLUMNS: [&str; 7] = ["id", "english", "translation", "status", "checker comment", "used in", "keep"];

/// A message: a text, or a plural's forms for one and for more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Text(String),
    Plural { one: String, other: String },
}

impl Message {
    fn read(v: &Value) -> Option<Message> {
        match v {
            Value::String(s) => Some(Message::Text(s.clone())),
            Value::Object(m) => Some(Message::Plural { one: m.get("one")?.as_str()?.to_string(), other: m.get("other")?.as_str()?.to_string() }),
            _ => None,
        }
    }

    fn value(&self) -> Value {
        match self {
            Message::Text(t) => Value::String(t.clone()),
            Message::Plural { one, other } => {
                let mut m = Map::new();
                m.insert("one".to_string(), Value::String(one.clone()));
                m.insert("other".to_string(), Value::String(other.clone()));
                Value::Object(m)
            }
        }
    }

    /// The message as one sheet cell: a plural as `one|other`.
    pub(crate) fn cell(&self) -> String {
        match self {
            Message::Text(t) => t.clone(),
            Message::Plural { one, other } => format!("{one}|{other}"),
        }
    }

    /// A translation cell read in the shape of `self` (the English): a plural splits at `|`.
    fn like(&self, cell: &str) -> Message {
        match (self, cell.split_once('|')) {
            (Message::Plural { .. }, Some((one, other))) => Message::Plural { one: one.to_string(), other: other.to_string() },
            _ => Message::Text(cell.to_string()),
        }
    }
}

/// What a person has said of a translation: whether it is checked, their note, and the English they read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) checked: bool,
    pub(crate) note: String,
    pub(crate) english: String,
}

/// One language's files: messages by id and (for a translation) what a person has said of them. A translation without
/// a status is a draft.
#[derive(Debug, Clone, Default)]
pub(crate) struct Catalog {
    pub(crate) messages: BTreeMap<String, Message>,
    pub(crate) status: BTreeMap<String, Status>,
}

fn locales(root: &Path) -> PathBuf {
    root.join("crates").join("ecad-app").join("locales")
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// `value` as file text: ids sorted, two-space indent, non-ASCII as written, a final newline.
fn json_text(value: BTreeMap<String, Value>) -> String {
    let map: Map<String, Value> = value.into_iter().collect();
    let mut text = serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_else(|_| "{}".to_string());
    text.push('\n');
    text
}

/// The messages in a catalog file's JSON.
pub(crate) fn parse_messages(v: &Value) -> Result<BTreeMap<String, Message>, String> {
    let map = v.as_object().ok_or("not an object of id → message")?;
    map.iter().map(|(id, m)| Message::read(m).map(|m| (id.clone(), m)).ok_or(format!("{id} is neither a text nor {{one, other}}"))).collect()
}

/// The statuses in a status file's JSON.
pub(crate) fn parse_status(v: &Value) -> Result<BTreeMap<String, Status>, String> {
    let map = v.as_object().ok_or("not an object of id → status")?;
    let mut out = BTreeMap::new();
    for (id, s) in map {
        let checked = match s["status"].as_str() {
            Some("checked") => true,
            Some("draft") => false,
            _ => return Err(format!("{id}: status is neither draft nor checked")),
        };
        let text = |k: &str| s[k].as_str().unwrap_or_default().to_string();
        out.insert(id.clone(), Status { checked, note: text("note"), english: text("en") });
    }
    Ok(out)
}

fn status_value(s: &Status) -> Value {
    let mut m = Map::new();
    m.insert("status".to_string(), Value::String(if s.checked { "checked" } else { "draft" }.to_string()));
    if !s.note.is_empty() {
        m.insert("note".to_string(), Value::String(s.note.clone()));
    }
    m.insert("en".to_string(), Value::String(s.english.clone()));
    Value::Object(m)
}

/// `lang`'s catalog as files: its messages and, for a translation, its status file.
pub(crate) fn catalog_files(lang: &str, c: &Catalog) -> Vec<(String, String)> {
    let mut out = vec![(format!("{lang}.json"), json_text(c.messages.iter().map(|(id, m)| (id.clone(), m.value())).collect()))];
    if lang != "en" {
        out.push((format!("{lang}.status.json"), json_text(c.status.iter().map(|(id, s)| (id.clone(), status_value(s))).collect())));
    }
    out
}

fn read_catalog(root: &Path, lang: &str) -> Result<Catalog, String> {
    let dir = locales(root);
    let path = dir.join(format!("{lang}.json"));
    let messages = parse_messages(&read_json(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    let status = if lang == "en" {
        BTreeMap::new()
    } else {
        let path = dir.join(format!("{lang}.status.json"));
        if path.is_file() { parse_status(&read_json(&path)?).map_err(|e| format!("{}: {e}", path.display()))? } else { BTreeMap::new() }
    };
    Ok(Catalog { messages, status })
}

fn write_catalog(root: &Path, lang: &str, c: &Catalog) -> Result<(), String> {
    for (name, text) in catalog_files(lang, c) {
        let path = locales(root).join(name);
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// The pending files, sorted, each with its `{locale: {id: message}}`.
fn read_pending(root: &Path) -> Result<Vec<(PathBuf, BTreeMap<String, BTreeMap<String, Message>>)>, String> {
    let dir = locales(root).join("pending");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let v = read_json(&f)?;
        let map = v.as_object().ok_or(format!("{}: not an object of locale → messages", f.display()))?;
        let mut by_lang = BTreeMap::new();
        for (lang, m) in map {
            by_lang.insert(lang.clone(), parse_messages(m).map_err(|e| format!("{}: {lang}: {e}", f.display()))?);
        }
        out.push((f, by_lang));
    }
    Ok(out)
}

/// The catalogs as the app sees them: each language's file with the pending messages added.
fn read_all(root: &Path) -> Result<BTreeMap<String, Catalog>, String> {
    let mut out = BTreeMap::new();
    for lang in std::iter::once("en").chain(LANGUAGES.iter().copied()) {
        out.insert(lang.to_string(), read_catalog(root, lang)?);
    }
    for (_, by_lang) in read_pending(root)? {
        for (lang, messages) in by_lang {
            out.entry(lang).or_default().messages.extend(messages);
        }
    }
    Ok(out)
}

/// The `{name}` placeholders in `text`.
fn placeholders(text: &str) -> BTreeSet<&str> {
    text.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(n, _)| n)).collect()
}

/// The device tags (`-K1`, `-X1:3`; `+24V` is a value, not a tag) and shortcuts (`Ctrl+K`) in `text`:
/// words a translation must keep as written.
fn kept_words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';' | '"' | '\u{201c}' | '\u{201d}' | '\u{ab}' | '\u{bb}'))
        .map(|w| w.trim_end_matches(['.', ':', '!', '?']))
        .filter(|w| {
            let tag = w.strip_prefix('-').is_some_and(|r| {
                let letters = r.chars().take_while(|c| c.is_ascii_uppercase()).count();
                letters > 0 && r[letters..].starts_with(|c: char| c.is_ascii_digit())
            });
            let shortcut = ["Ctrl+", "Alt+", "Shift+", "Cmd+"].iter().any(|p| w.starts_with(p));
            tag || shortcut
        })
        .map(str::to_string)
        .collect()
}

/// What a translator must keep from `english`: its placeholders, tags and shortcuts, as one cell.
fn keep(english: &Message) -> String {
    let forms = match english {
        Message::Text(t) => vec![t.as_str()],
        Message::Plural { one, other } => vec![one.as_str(), other.as_str()],
    };
    let ph: BTreeSet<&str> = forms.iter().flat_map(|f| placeholders(f)).collect();
    let mut out: Vec<String> = ph.iter().map(|p| format!("{{{p}}}")).collect();
    out.extend(forms.iter().flat_map(|f| kept_words(f)).collect::<BTreeSet<_>>());
    out.join(" ")
}

/// What is wrong with `translation` of `english`; empty when it keeps what it must.
pub(crate) fn problems(english: &Message, translation: &Message) -> Vec<String> {
    let mut out = Vec::new();
    let pairs: Vec<(&str, &str)> = match (english, translation) {
        (Message::Text(e), Message::Text(t)) => vec![(e, t)],
        (Message::Plural { one: e1, other: e2 }, Message::Plural { one: t1, other: t2 }) => vec![(e1, t1), (e2, t2)],
        (Message::Plural { .. }, Message::Text(_)) => return vec!["a plural needs two forms, one|other".to_string()],
        (Message::Text(_), Message::Plural { .. }) => return vec!["the English is not a plural".to_string()],
    };
    let plural = matches!(english, Message::Plural { .. });
    let all: BTreeSet<&str> = pairs.iter().flat_map(|(e, _)| placeholders(e)).collect();
    for (e, t) in pairs {
        if t.contains(['\t', '|']) || t.matches('\n').count() != e.matches('\n').count() {
            out.push("a tab or | in the translation, or not the English's line breaks".to_string());
        }
        let got = placeholders(t);
        // A plural's form for one may leave out `{n}` ("une page"), but takes no name the English lacks.
        let bad = if plural { !got.is_subset(&all) || placeholders(e).iter().any(|p| *p != "n" && !got.contains(p)) } else { got != placeholders(e) };
        if bad {
            out.push(format!("placeholders {got:?}, the English has {:?}", placeholders(e)));
        }
        let lost: Vec<String> = kept_words(e).into_iter().filter(|w| !t.contains(w.as_str())).collect();
        if !lost.is_empty() {
            out.push(format!("tags or shortcuts lost: {}", lost.join(" ")));
        }
        let edges = |s: &str| (s.len() > s.trim_start().len(), s.len() > s.trim_end().len());
        if edges(e) != edges(t) {
            out.push("the English's leading or trailing space (it is joined to other text) is not kept".to_string());
        }
        if e.ends_with('…') && !t.ends_with('…') {
            out.push("the closing … (a dialog follows) is lost".to_string());
        }
    }
    out
}

/// Where each id, and each English text, appears as a string literal in the App, UI-kit and engine
/// sources: `file:line`, in file order.
fn places(root: &Path) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for krate in ["ecad-app", "ecad-widgets", "ecad-engine"] {
        let mut files = Vec::new();
        crate::rust_files(&root.join("crates").join(krate).join("src"), &mut files);
        files.sort();
        for f in files {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let rel = f.strip_prefix(root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            let (code, lits) = lex(&text);
            for l in lits {
                let line = code[..l.start].matches('\n').count() + 1;
                out.entry(l.text).or_default().push(format!("{rel}:{line}"));
            }
        }
    }
    Ok(out)
}

/// One review-sheet row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SheetRow {
    pub(crate) id: String,
    pub(crate) english: String,
    pub(crate) translation: String,
    /// `missing`, `draft`, `checked` or `stale` (the English changed since).
    pub(crate) status: String,
    pub(crate) comment: String,
    pub(crate) used_in: String,
    pub(crate) keep: String,
}

impl SheetRow {
    fn cells(&self) -> [&str; 7] {
        [&self.id, &self.english, &self.translation, &self.status, &self.comment, &self.used_in, &self.keep]
    }
}

/// A translation's state against the current English.
fn state(english: &Message, translation: Option<&Message>, status: Option<&Status>) -> &'static str {
    match (translation, status) {
        (None, _) => "missing",
        (Some(_), Some(s)) if !s.english.is_empty() && s.english != english.cell() => "stale",
        (Some(_), Some(s)) if s.checked => "checked",
        (Some(_), _) => "draft",
    }
}

/// The review sheet's rows for `lang`: one per English message, in id order.
pub(crate) fn sheet_rows(english: &Catalog, lang: &Catalog, places: &BTreeMap<String, Vec<String>>) -> Vec<SheetRow> {
    english
        .messages
        .iter()
        .map(|(id, en)| {
            let t = lang.messages.get(id);
            let s = lang.status.get(id);
            let key = match en {
                Message::Text(t) => t.clone(),
                Message::Plural { one, .. } => one.clone(),
            };
            let used: Vec<String> = places.get(id).into_iter().chain(places.get(&key)).flatten().take(3).cloned().collect();
            SheetRow {
                id: id.clone(),
                english: en.cell(),
                translation: t.map(Message::cell).unwrap_or_default(),
                status: state(en, t, s).to_string(),
                comment: s.map(|s| s.note.clone()).unwrap_or_default(),
                used_in: used.join(" "),
                keep: keep(en),
            }
        })
        .collect()
}

fn write_xlsx(path: &Path, lang: &str, rows: &[SheetRow]) -> Result<(), String> {
    use rust_xlsxwriter::{Color, Format, FormatAlign, Workbook};
    let e = |e: rust_xlsxwriter::XlsxError| e.to_string();
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name(lang).map_err(e)?;
    let head = Format::new().set_bold().set_background_color(Color::RGB(0xD9_D9_D9));
    let fixed = Format::new().set_text_wrap().set_align(FormatAlign::Top).set_background_color(Color::RGB(0xF2_F2_F2));
    let open = Format::new().set_text_wrap().set_align(FormatAlign::Top);
    let widths = [28.0, 44.0, 44.0, 10.0, 32.0, 36.0, 18.0];
    for (c, (name, w)) in COLUMNS.iter().zip(widths).enumerate() {
        let c = u16::try_from(c).map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, c, *name, &head).map_err(e)?;
        ws.set_column_width(c, w).map_err(e)?;
    }
    for (r, row) in rows.iter().enumerate() {
        let r = u32::try_from(r + 1).map_err(|e| e.to_string())?;
        for (c, cell) in row.cells().iter().enumerate() {
            // The checker fills translation, status and comment; the rest is for reading.
            let f = if matches!(c, 2..=4) { &open } else { &fixed };
            let c = u16::try_from(c).map_err(|e| e.to_string())?;
            ws.write_string_with_format(r, c, *cell, f).map_err(e)?;
        }
    }
    ws.set_freeze_panes(1, 0).map_err(e)?;
    let last = u32::try_from(rows.len()).map_err(|e| e.to_string())?;
    ws.autofilter(0, 0, last, 6).map_err(e)?;
    wb.save(path).map_err(e)
}

/// `cell` quoted for CSV.
fn csv_cell(cell: &str) -> String {
    format!("\"{}\"", cell.replace('"', "\"\""))
}

/// The sheet as UTF-8 CSV for Excel: a byte-order mark, a `sep=,` line, every cell quoted, CRLF.
pub(crate) fn csv_text(rows: &[SheetRow]) -> String {
    let mut out = String::from("\u{feff}sep=,\r\n");
    out.push_str(&COLUMNS.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
    for r in rows {
        out.push_str(&r.cells().iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

/// The records of CSV `text` (the byte-order mark and a `sep=` line skipped; quoted cells may hold
/// commas, quotes and line breaks; `;` is taken as the separator when the `sep=` line names it).
pub(crate) fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut text = text.trim_start_matches('\u{feff}');
    let mut sep = ',';
    if let Some(rest) = text.strip_prefix("sep=") {
        sep = rest.chars().next().unwrap_or(',');
        text = rest.split_once('\n').map_or("", |(_, r)| r);
    }
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => cell.push(c),
            (false, '"') => quoted = true,
            (false, c) if c == sep => record.push(std::mem::take(&mut cell)),
            (false, '\r') => {}
            (false, '\n') => {
                record.push(std::mem::take(&mut cell));
                records.push(std::mem::take(&mut record));
            }
            (false, c) => cell.push(c),
        }
    }
    if !cell.is_empty() || !record.is_empty() {
        record.push(cell);
        records.push(record);
    }
    records
}

/// The sheet's records (header first) from an `.xlsx` or `.csv` file.
fn read_sheet(path: &Path) -> Result<Vec<Vec<String>>, String> {
    if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")) {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok(parse_csv(&text));
    }
    use calamine::{Reader, Xlsx, open_workbook};
    let mut wb: Xlsx<_> = open_workbook(path).map_err(|e: calamine::XlsxError| format!("{}: {e}", path.display()))?;
    let range = wb.worksheet_range_at(0).ok_or("the workbook has no sheet")?.map_err(|e| e.to_string())?;
    Ok(range.rows().map(|r| r.iter().map(|c| c.to_string()).collect()).collect())
}

/// The sheet rows of `records`, columns found by their header names.
pub(crate) fn sheet_from_records(records: &[Vec<String>]) -> Result<Vec<SheetRow>, String> {
    let Some((head, body)) = records.split_first() else { return Err("the sheet is empty".to_string()) };
    let col = |name: &str| head.iter().position(|h| h.trim().eq_ignore_ascii_case(name)).ok_or(format!("the sheet has no {name:?} column"));
    let [id, translation, status, comment] = [col("id")?, col("translation")?, col("status")?, col("checker comment")?];
    let cell = |r: &Vec<String>, i: usize| r.get(i).map(|s| s.trim_end_matches(['\r', '\n']).to_string()).unwrap_or_default();
    Ok(body
        .iter()
        .filter(|r| r.iter().any(|c| !c.is_empty()))
        .map(|r| SheetRow {
            id: cell(r, id).trim().to_string(),
            translation: cell(r, translation),
            status: cell(r, status).trim().to_lowercase(),
            comment: cell(r, comment),
            ..SheetRow::default()
        })
        .collect())
}

/// What an import did.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Imported {
    pub(crate) added: usize,
    pub(crate) changed: usize,
    pub(crate) unchanged: usize,
    /// `id: why`, for each refused row.
    pub(crate) refused: Vec<String>,
    /// Sheet ids English does not have.
    pub(crate) unknown: Vec<String>,
}

/// Merge the checked `sheet` into `lang`, against `english`.
pub(crate) fn merge(lang: &mut Catalog, english: &Catalog, sheet: &[SheetRow]) -> Imported {
    let mut out = Imported::default();
    for s in sheet {
        let Some(en) = english.messages.get(&s.id) else {
            out.unknown.push(s.id.clone());
            continue;
        };
        if s.translation.trim().is_empty() {
            out.unchanged += 1;
            continue;
        }
        let t = en.like(&s.translation);
        let why = problems(en, &t);
        if !why.is_empty() {
            out.refused.push(format!("{}: {}", s.id, why.join("; ")));
            continue;
        }
        let checked = s.status == "checked";
        let status = (checked || !s.comment.is_empty()).then(|| Status { checked, note: s.comment.clone(), english: en.cell() });
        let before = lang.messages.get(&s.id);
        if before == Some(&t) && lang.status.get(&s.id) == status.as_ref() {
            out.unchanged += 1;
            continue;
        }
        if before.is_none() {
            out.added += 1;
        } else {
            out.changed += 1;
        }
        lang.messages.insert(s.id.clone(), t);
        match status {
            Some(status) => lang.status.insert(s.id.clone(), status),
            None => lang.status.remove(&s.id),
        };
    }
    out
}

/// One language's numbers for the report.
#[derive(Debug, Default)]
pub(crate) struct Coverage {
    pub(crate) english: usize,
    pub(crate) translated: usize,
    pub(crate) draft: usize,
    pub(crate) checked: usize,
    pub(crate) missing: Vec<String>,
    /// Translations whose English changed since they were made or checked.
    pub(crate) stale: Vec<String>,
    /// Translations whose id English no longer has.
    pub(crate) orphan: Vec<String>,
}

pub(crate) fn coverage(english: &Catalog, lang: &Catalog) -> Coverage {
    let mut c = Coverage { english: english.messages.len(), ..Coverage::default() };
    for (id, en) in &english.messages {
        match state(en, lang.messages.get(id), lang.status.get(id)) {
            "missing" => c.missing.push(id.clone()),
            "stale" => c.stale.push(id.clone()),
            "checked" => c.checked += 1,
            _ => c.draft += 1,
        }
    }
    c.translated = c.english - c.missing.len();
    c.orphan = lang.messages.keys().filter(|id| !english.messages.contains_key(*id)).cloned().collect();
    c
}

/// Fold the pending messages into `catalogs` (a translation arrives as a draft, with no status);
/// the ids that were already there, which are left as they were.
pub(crate) fn fold(catalogs: &mut BTreeMap<String, Catalog>, pending: &[BTreeMap<String, BTreeMap<String, Message>>]) -> Vec<String> {
    let mut clashes = Vec::new();
    for by_lang in pending {
        for (lang, messages) in by_lang {
            let c = catalogs.entry(lang.clone()).or_default();
            for (id, m) in messages {
                if c.messages.contains_key(id) {
                    clashes.push(format!("{lang} {id}"));
                } else {
                    c.messages.insert(id.clone(), m.clone());
                }
            }
        }
    }
    clashes
}

fn langs(args: &[String]) -> Result<Vec<String>, String> {
    match flag(args, "--lang") {
        Some(l) if LANGUAGES.contains(&l.as_str()) => Ok(vec![l]),
        Some(l) => Err(format!("--lang takes {}, not {l:?}", LANGUAGES.join(" or "))),
        None => Ok(LANGUAGES.iter().map(|l| l.to_string()).collect()),
    }
}

fn one_lang(args: &[String], what: &str) -> Result<String, String> {
    let lang = flag(args, "--lang").ok_or(format!("{what} needs --lang fr or --lang de"))?;
    langs(&["--lang".to_string(), lang])?.pop().ok_or_else(|| "one language".to_string())
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn report(root: &Path, args: &[String]) -> Result<(), String> {
    let all = read_all(root)?;
    let english = all.get("en").cloned().unwrap_or_default();
    let show = if args.iter().any(|a| a == "--all") { usize::MAX } else { 20 };
    for lang in langs(args)? {
        let c = coverage(&english, all.get(&lang).unwrap_or(&Catalog::default()));
        println!(
            "{lang}: {} English messages, {} translated ({} draft, {} checked, {} stale), {} missing; {} translations English no longer has",
            c.english,
            c.translated,
            c.draft,
            c.checked,
            c.stale.len(),
            c.missing.len(),
            c.orphan.len()
        );
        for (what, ids) in [("missing", &c.missing), ("stale (the English changed)", &c.stale), ("not in English", &c.orphan)] {
            for id in ids.iter().take(show) {
                println!("  {what}: {id}");
            }
            if ids.len() > show {
                println!("  … {} more {what} (--all lists them)", ids.len() - show);
            }
        }
    }
    println!("A missing translation shows in English; this report never fails.");
    Ok(())
}

fn export(root: &Path, args: &[String]) -> Result<(), String> {
    let lang = one_lang(args, "export")?;
    let csv = args.iter().any(|a| a == "--csv");
    let all = read_all(root)?;
    let english = all.get("en").cloned().unwrap_or_default();
    let rows = sheet_rows(&english, all.get(&lang).unwrap_or(&Catalog::default()), &places(root)?);
    let out = flag(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target").join(format!("ecad-{lang}-review.{}", if csv { "csv" } else { "xlsx" })));
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if csv {
        std::fs::write(&out, csv_text(&rows)).map_err(|e| format!("{}: {e}", out.display()))?;
    } else {
        write_xlsx(&out, &lang, &rows)?;
    }
    let missing = rows.iter().filter(|r| r.status == "missing").count();
    println!("{}: {} rows ({missing} without a translation)", out.display(), rows.len());
    Ok(())
}

fn import(root: &Path, args: &[String]) -> Result<(), String> {
    let lang = one_lang(args, "import")?;
    let path = args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--lang")).map(|(_, a)| PathBuf::from(a));
    let path = path.ok_or("import needs the sheet's path")?;
    let dry = args.iter().any(|a| a == "--dry-run");
    if !read_pending(root)?.is_empty() {
        return Err("fold the pending files first (cargo xtask i18n fold-pending), so every id has one home".to_string());
    }
    let english = read_catalog(root, "en")?;
    let mut catalog = read_catalog(root, &lang)?;
    let done = merge(&mut catalog, &english, &sheet_from_records(&read_sheet(&path)?)?);
    for r in &done.refused {
        println!("refused: {r}");
    }
    for u in &done.unknown {
        println!("skipped, English has no such id: {u}");
    }
    println!(
        "{lang}: {} added, {} changed, {} unchanged, {} refused, {} skipped",
        done.added,
        done.changed,
        done.unchanged,
        done.refused.len(),
        done.unknown.len()
    );
    if dry {
        println!("--dry-run: the catalog is not written");
        return Ok(());
    }
    write_catalog(root, &lang, &catalog)
}

fn fold_pending(root: &Path, args: &[String]) -> Result<(), String> {
    let dry = args.iter().any(|a| a == "--dry-run");
    let pending = read_pending(root)?;
    if pending.is_empty() {
        println!("no pending files");
        return Ok(());
    }
    let mut catalogs = BTreeMap::new();
    for lang in std::iter::once("en").chain(LANGUAGES.iter().copied()) {
        catalogs.insert(lang.to_string(), read_catalog(root, lang)?);
    }
    let maps: Vec<_> = pending.iter().map(|(_, m)| m.clone()).collect();
    let clashes = fold(&mut catalogs, &maps);
    if !clashes.is_empty() {
        return Err(format!("ids already in the catalogs (change those in the catalog itself): {}", clashes.join(", ")));
    }
    for (f, m) in &pending {
        let n: usize = m.values().map(BTreeMap::len).sum();
        println!("{}: {n} messages", f.display());
    }
    if dry {
        println!("--dry-run: nothing written");
        return Ok(());
    }
    for (lang, c) in &catalogs {
        if lang == "en" || LANGUAGES.contains(&lang.as_str()) {
            write_catalog(root, lang, c)?;
        } else {
            return Err(format!("a pending file has messages for {lang:?}, which ECAD has no catalog for"));
        }
    }
    for (f, _) in &pending {
        std::fs::remove_file(f).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(())
}

/// `cargo xtask i18n <report|export|import|fold-pending|rekey> …`.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let root = crate::ecad_root()?;
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("report") => report(&root, rest),
        Some("export") => export(&root, rest),
        Some("import") => import(&root, rest),
        Some("fold-pending") => fold_pending(&root, rest),
        Some("rekey") => rekey::run(&root, rest),
        _ => Err(USAGE.to_string()),
    }
}

pub(crate) const USAGE: &str = "usage: cargo xtask i18n report [--lang L] [--all] | export --lang L [--out PATH] [--csv] | import --lang L PATH [--dry-run] | fold-pending [--dry-run] | rekey [--dry-run]";

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Message {
        Message::Text(s.to_string())
    }

    fn plural(one: &str, other: &str) -> Message {
        Message::Plural { one: one.to_string(), other: other.to_string() }
    }

    #[test]
    fn a_translation_that_loses_what_must_stay_is_refused() {
        assert!(problems(&text("Open -K1 (Ctrl+K)…"), &text("Ouvrir -K1 (Ctrl+K)…")).is_empty());
        assert!(!problems(&text("Page {n}"), &text("Page {num}")).is_empty(), "placeholder renamed");
        assert!(!problems(&text("Open -K1"), &text("Ouvrir K1")).is_empty(), "tag lost");
        assert!(!problems(&text("Rename…"), &text("Renommer")).is_empty(), "ellipsis lost");
        assert!(!problems(&text(" (built in)"), &text("(intégré)")).is_empty(), "leading space lost");
        assert!(problems(&plural("{n} page", "{n} pages"), &plural("une page", "{n} pages")).is_empty(), "one may drop {{n}}");
        assert!(!problems(&plural("{n} page", "{n} pages"), &text("{n} pages")).is_empty(), "one form only");
    }

    #[test]
    fn a_checked_sheet_round_trips_through_csv_into_the_catalog() {
        let mut english = Catalog::default();
        for (id, en) in [("a.search", "Search"), ("a.page", "Page {n}"), ("a.close", "Close")] {
            english.messages.insert(id.to_string(), text(en));
        }
        english.messages.insert("a.pages".to_string(), plural("{n} page", "{n} pages"));
        let mut fr = Catalog::default();
        fr.messages.insert("a.search".to_string(), text("Chercher"));
        fr.messages.insert("a.old".to_string(), text("Ancien"));
        let mut rows = sheet_rows(&english, &fr, &BTreeMap::new());
        assert_eq!(rows.iter().find(|r| r.id == "a.close").map(|r| r.status.as_str()), Some("missing"));
        for r in &mut rows {
            match r.id.as_str() {
                "a.search" => (r.translation, r.status, r.comment) = ("Rechercher".into(), "checked".into(), "\"Rechercher\", plus courant".into()),
                "a.page" => r.translation = "Page {num}".into(),
                "a.close" => r.translation = "Fermer".into(),
                "a.pages" => r.translation = "{n} page|{n} pages".into(),
                _ => {}
            }
        }
        let back = sheet_from_records(&parse_csv(&csv_text(&rows))).unwrap_or_default();
        assert_eq!(back.len(), rows.len());
        let done = merge(&mut fr, &english, &back);
        assert_eq!((done.added, done.changed, done.refused.len()), (2, 1, 1), "{done:?}");
        assert_eq!(fr.messages.get("a.pages"), Some(&plural("{n} page", "{n} pages")), "a plural comes back in two forms");
        assert!(fr.status.get("a.search").is_some_and(|s| s.checked), "checked is kept");
        assert!(!fr.status.contains_key("a.close"), "a new translation is a draft, which has no entry");
        assert_eq!(coverage(&english, &fr).draft, 2, "a translation with no entry counts as a draft");
        assert!(!fr.messages.contains_key("a.page"), "a refused row is left out");

        english.messages.insert("a.search".to_string(), text("Find"));
        let c = coverage(&english, &fr);
        assert_eq!((c.stale, c.orphan), (vec!["a.search".to_string()], vec!["a.old".to_string()]), "changed English and a dropped id show");
        let files = catalog_files("fr", &fr);
        let reread = files.iter().find(|(n, _)| n == "fr.json").and_then(|(_, t)| serde_json::from_str::<Value>(t).ok());
        assert_eq!(reread.as_ref().and_then(|v| parse_messages(v).ok()), Some(fr.messages.clone()), "the files read back as written");
    }

    /// The status file holds what a person said: a checked translation, or their note on one that is not right yet. An
    /// entry goes when the sheet takes both back.
    #[test]
    fn only_what_a_person_said_of_a_translation_has_a_status_entry() {
        let mut english = Catalog::default();
        let mut fr = Catalog::default();
        for (id, en, t) in [("a.close", "Close", "Fermer"), ("a.find", "Find", "Trouver"), ("a.open", "Open", "Ouvrir")] {
            english.messages.insert(id.to_string(), text(en));
            fr.messages.insert(id.to_string(), text(t));
        }
        let mut rows = sheet_rows(&english, &fr, &BTreeMap::new());
        assert_eq!(merge(&mut fr, &english, &rows).unchanged, 3, "a sheet nobody filled in changes nothing");
        assert_eq!(catalog_files("fr", &fr).get(1).map(|(_, t)| t.as_str()), Some("{}\n"));
        rows[0].status = "checked".into();
        rows[1].comment = "Rechercher?".into();
        assert_eq!(merge(&mut fr, &english, &rows).changed, 2);
        let written = catalog_files("fr", &fr).pop().and_then(|(_, t)| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
        let read = parse_status(&written).unwrap_or_default();
        assert_eq!(read, fr.status, "the file reads back as written");
        assert_eq!(
            read.iter().map(|(id, s)| (id.as_str(), s.checked, s.note.as_str())).collect::<Vec<_>>(),
            [("a.close", true, ""), ("a.find", false, "Rechercher?")]
        );
        rows[0].status = "draft".into();
        assert_eq!(merge(&mut fr, &english, &rows).changed, 1);
        assert!(!fr.status.contains_key("a.close"), "a check taken back leaves no entry");
    }

    #[test]
    fn folding_pending_adds_new_ids_as_drafts_and_refuses_ids_already_there() {
        let mut catalogs = BTreeMap::new();
        let mut en = Catalog::default();
        en.messages.insert("a.old".to_string(), text("Old"));
        catalogs.insert("en".to_string(), en);
        let mut file = BTreeMap::new();
        file.insert("en".to_string(), BTreeMap::from([("a.new".to_string(), text("New")), ("a.old".to_string(), text("Older"))]));
        file.insert("fr".to_string(), BTreeMap::from([("a.new".to_string(), text("Nouveau"))]));
        let clashes = fold(&mut catalogs, &[file]);
        assert_eq!(clashes, vec!["en a.old".to_string()]);
        assert_eq!(catalogs.get("en").and_then(|c| c.messages.get("a.old")), Some(&text("Old")), "an existing message is left");
        let fr = catalogs.get("fr").cloned().unwrap_or_default();
        assert_eq!(fr.messages.get("a.new"), Some(&text("Nouveau")));
        assert!(fr.status.is_empty(), "nobody has checked it yet");
    }
}
