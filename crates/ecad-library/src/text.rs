//! What a library says, as the text of its source folder, in the one order the program has.
//!
//! # Semantics
//! - The words of a file stand in the order the rules list them, the rest by the alphabet, so the same thing always gives the same text.
//! - A whole number that was written with a point (`5.0`) is written without it, and the number of a symbol in hex.
//! - Comments are not here: the program does not keep them.
//! - What is written here reads back as the same thing. It is made of values that were read, or of a file nobody has checked: then the
//!   reader of a folder finds what is wrong in it.

use std::fmt::Write;

use toml::{Table, Value};

use crate::contents::Cells;
use crate::rules::{HEADER_WORDS, SOURCE_WORDS, SYMBOL_WORDS};

/// The words of an entry of `terminals`, `drawing` and `texts` that come before the others.
const ENTRY_WORDS: &[&str] = &[
    "key", "label", "line", "dashed", "circle", "arc", "point", "path", "shape", "bulges", "text", "at", "dash", "gap", "height", "width",
    "rotation", "h", "v", "more",
];

/// The keys of `t`: those of `first` in its order, then the others by the alphabet.
fn ordered<'t>(t: &'t Table, first: &[&str]) -> Vec<(&'t String, &'t Value)> {
    let mut all: Vec<_> = t.iter().collect();
    all.sort_by_key(|(k, _)| (first.iter().position(|w| w == k).unwrap_or(first.len()), *k));
    all
}

/// `text` between quotation marks.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A key as TOML writes it: in quotation marks when it has anything but letters, digits, `_` and `-`.
pub(crate) fn key(text: &str) -> String {
    let bare = !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    if bare { text.to_string() } else { quoted(text) }
}

fn value(v: &Value, first: &[&str]) -> String {
    match v {
        Value::String(s) => quoted(s),
        // A long row of digits would be read as a whole number that is too large, and one of noughts is hard to read.
        Value::Float(x) if x.abs() >= 1e15 || (*x != 0.0 && x.abs() < 1e-5) => format!("{x:e}"),
        Value::Float(x) => x.to_string(),
        Value::Array(a) => format!("[{}]", a.iter().map(|v| value(v, first)).collect::<Vec<_>>().join(", ")),
        Value::Table(t) if t.is_empty() => "{}".into(),
        Value::Table(t) => {
            let fields: Vec<String> = ordered(t, first).into_iter().map(|(k, v)| format!("{} = {}", key(k), value(v, first))).collect();
            format!("{{ {} }}", fields.join(", "))
        }
        Value::Integer(n) => n.to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::Datetime(d) => d.to_string(),
    }
}

/// A table with a heading, after a blank line.
fn section(out: &mut String, name: &str, t: &Table, first: &[&str]) {
    let _ = writeln!(out, "\n[{name}]");
    for (k, v) in ordered(t, first) {
        let _ = writeln!(out, "{} = {}", key(k), value(v, &[]));
    }
}

/// `library.toml`.
pub(crate) fn header(t: &Table) -> String {
    let mut out = String::new();
    let (tables, words): (Vec<_>, Vec<_>) = ordered(t, HEADER_WORDS).into_iter().partition(|(_, v)| v.is_table());
    for (k, v) in words {
        let _ = writeln!(out, "{} = {}", key(k), value(v, &[]));
    }
    for (k, v) in tables {
        section(&mut out, &key(k), v.as_table().unwrap_or(&Table::new()), SOURCE_WORDS);
    }
    out
}

/// The file of the symbol that says `t`.
pub(crate) fn symbol(t: &Table) -> String {
    let mut out = String::new();
    for (k, v) in ordered(t, SYMBOL_WORDS) {
        match (k.as_str(), v) {
            ("number", Value::Integer(n)) if *n >= 0 => {
                let _ = writeln!(out, "number = {n:#x}");
            }
            ("terminals" | "drawing" | "texts", Value::Array(entries)) if !entries.is_empty() => {
                let _ = writeln!(out, "\n{k} = [");
                for e in entries {
                    let _ = writeln!(out, "  {},", value(e, ENTRY_WORDS));
                }
                out.push_str("]\n");
            }
            ("works", Value::Table(t)) => section(&mut out, k, t, &[]),
            ("also_works", Value::Table(all)) if all.values().all(Value::is_table) => {
                for (name, t) in all {
                    section(&mut out, &format!("{k}.{}", key(name)), t.as_table().unwrap_or(&Table::new()), &[]);
                }
            }
            _ => {
                let _ = writeln!(out, "{} = {}", key(k), value(v, &[]));
            }
        }
    }
    out
}

/// The table a default value stands in, and its own key there, as TOML writes both.
fn place(whole: &str) -> (&str, String) {
    if !(whole.starts_with("styles.") || whole.starts_with("fields.")) {
        return ("values", quoted(whole));
    }
    let mut quote = false;
    let mut escaped = false;
    let mut dot = 0;
    for (i, c) in whole.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quote => escaped = true,
            '"' => quote = !quote,
            '.' if !quote => dot = i,
            _ => {}
        }
    }
    let (table, last) = whole.split_at(dot);
    (table, last.trim_start_matches('.').to_string())
}

/// Whether `whole` is a key that [`defaults`] can write.
pub(crate) fn is_a_value(whole: &str) -> bool {
    let in_a_table = whole.starts_with("styles.") || whole.starts_with("fields.");
    !whole.contains(char::is_control) && (!in_a_table || toml::de::DeTable::parse(&format!("{whole} = 1")).is_ok())
}

/// `defaults.toml` with `values`, each by its key.
pub(crate) fn defaults<'v>(values: impl IntoIterator<Item = (&'v str, &'v Value)>) -> String {
    let mut all: Vec<_> = values.into_iter().map(|(k, v)| (place(k), v)).collect();
    // The values first, then the fields and the styles.
    all.sort_by(|((a, _), _), ((b, _), _)| (*a != "values", a).cmp(&(*b != "values", b)));
    let mut out = String::new();
    let mut last = "";
    for ((table, k), v) in all {
        if table != last {
            let _ = writeln!(out, "{}[{table}]", if last.is_empty() { "" } else { "\n" });
            last = table;
        }
        let _ = writeln!(out, "{k} = {}", value(v, &[]));
    }
    out
}

/// A cell, between quotation marks when it would not read back without them.
fn cell(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_string() }
}

/// A table with `rows`, its columns in the order of `rank`. A column that no row fills is left out, and one in another language stands
/// after its own.
///
/// The head has the unit of the first row that fills the column, and a cell in another unit says its own. Where a cell holds more than
/// one figure (`2.5-4`) it is that cell's, as such a one is read by the unit of the head alone.
pub(crate) fn table<R: Ord>(rows: &[&Cells], rank: impl Fn(&str) -> R) -> String {
    let mut columns: Vec<(&str, Option<&str>)> = Vec::new();
    let mut seen = std::collections::BTreeMap::new();
    for (word, w) in rows.iter().flat_map(|r| r.iter()) {
        let unit = w.unit.map(|u| u.written);
        let several = w.text.parse::<f64>().is_err();
        let at = *seen.entry(word.as_str()).or_insert_with(|| {
            columns.push((word, unit));
            columns.len() - 1
        });
        if several
            && unit.is_some()
            && let Some(c) = columns.get_mut(at)
        {
            c.1 = unit;
        }
    }
    columns.sort_by_key(|(word, _)| (rank(word.split('.').next().unwrap_or(word)), *word));
    let mut out = String::new();
    let head: Vec<String> = columns.iter().map(|(w, unit)| unit.map_or_else(|| cell(w), |u| cell(&format!("{w} ({u})")))).collect();
    let _ = writeln!(out, "{}", head.join(","));
    for r in rows {
        let cells = columns.iter().map(|(word, unit)| match r.get(*word) {
            None => String::new(),
            Some(w) => match w.unit.map(|u| u.written) {
                Some(own) if Some(own) != *unit => cell(&format!("{} {own}", w.text)),
                _ => cell(&w.text),
            },
        });
        let _ = writeln!(out, "{}", cells.collect::<Vec<_>>().join(","));
    }
    out
}
