// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! FIND: words in the drawing's texts, selected or replaced.

use std::ops::Range;

use serde_json::{Value, json};

use super::params::{bad, bool_or, str_param, targets};
use super::select::is_locked;
use crate::own::doc::{EntityKind, Handle};
use crate::own::session::{CommandSpec, Result, Session};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("find", "Find...", run).menu(&["Edit", "Find..."]).params(
        "{find, replace?, matchCase?: bool, wholeWord?: bool, handles?: [...] (default: every text)} → \
         {matches: [{handle, type, count, snippet, hit, hitLen}], total, message}",
    )]
}

/// Letters shown on each side of the first match.
const AROUND: usize = 24;

struct Words<'a> {
    find: &'a str,
    case: bool,
    whole: bool,
}

impl Words<'_> {
    /// Where the match that starts at `at` ends.
    fn end_at(&self, text: &str, at: usize) -> Option<usize> {
        let mut rest = text.get(at..)?.chars();
        let mut end = at;
        for wanted in self.find.chars() {
            let c = rest.next()?;
            if c != wanted && (self.case || !c.to_lowercase().eq(wanted.to_lowercase())) {
                return None;
            }
            end += c.len_utf8();
        }
        let part_of_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let cut = part_of_word(text.get(..at)?.chars().next_back()) || part_of_word(rest.next());
        (!(self.whole && cut)).then_some(end)
    }
    fn all(&self, text: &str) -> Vec<Range<usize>> {
        let mut found: Vec<Range<usize>> = Vec::new();
        for (at, _) in text.char_indices() {
            if found.last().is_none_or(|last| at >= last.end) {
                found.extend(self.end_at(text, at).map(|end| at..end));
            }
        }
        found
    }
}

fn replaced(text: &str, found: &[Range<usize>], with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for r in found {
        out.push_str(text.get(done..r.start).unwrap_or_default());
        out.push_str(with);
        done = r.end;
    }
    out + text.get(done..).unwrap_or_default()
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let find = str_param(p, "find").filter(|f| !f.is_empty()).ok_or_else(|| bad("find", "`find` is required"))?;
    let words = Words { find, case: bool_or(p, "matchCase", false), whole: bool_or(p, "wholeWord", false) };
    let with = str_param(p, "replace");
    let d = s.doc()?;
    let shapes = if p.get("handles").is_some_and(|v| !v.is_null()) { targets(s, p)? } else { d.model.iter().map(|e| e.handle).collect() };
    let (mut matches, mut changes, mut total) = (Vec::new(), Vec::new(), 0);
    for h in shapes.into_iter().filter(|h| with.is_none() || !is_locked(d, *h)) {
        let Some(e) = d.entity(h) else { continue };
        let EntityKind::Text(t) = &e.kind else { continue };
        let found = words.all(&t.value);
        let Some(first) = found.first() else { continue };
        let letters = |r: Range<usize>| t.value.get(r).unwrap_or_default().chars().count();
        let (before, length) = (letters(0..first.start), letters(first.clone()));
        let from = before.saturating_sub(AROUND);
        let snippet: String = t.value.chars().skip(from).take(before - from + length + AROUND).collect();
        total += found.len();
        matches.push(json!({
            "handle": h.hex(), "type": "Text", "count": found.len(), "snippet": snippet, "hit": before - from, "hitLen": length,
        }));
        changes.push((h, with.map(|w| replaced(&t.value, &found, w))));
    }
    let texts = changes.len();
    let message =
        if with.is_some() { format!("{total} replacement(s) in {texts} object(s)") } else { format!("{total} match(es) in {texts} object(s)") };
    if with.is_none() {
        s.set_selection(changes.iter().map(|(h, _)| *h).collect::<Vec<Handle>>());
    }
    for (h, value) in changes {
        let Some(value) = value else { continue };
        s.doc_mut()?.modify_entity(h, |e| {
            if let EntityKind::Text(t) = &mut e.kind {
                t.value = value;
            }
        })?;
    }
    Ok(json!({ "matches": matches, "total": total, "message": message }))
}
