//! ECAD's on-screen messages, read by stable id in the language shown.
//!
//! The catalogs are JSON files in `ecad-app/locales/`: `en.json` (the source: id → English) and `fr.json`,
//! `de.json` (id → translation). A message is a text with `{placeholders}`, or a plural,
//! `{"one": …, "other": …}`, picked by the language's plural rule. A pull request adds its new messages
//! as one file in `locales/pending/` (`{locale: {id: text}}`); the build folds those in, so they work at
//! once, and `cargo xtask i18n fold-pending` later moves them into the catalogs. Whether a translation
//! has been checked by a person is kept beside it (`fr.status.json`), for the tools; it changes
//! nothing here.
//!
//! - [`tr!`](ecad_text_macros::tr) reads a message whose id is written at the call; the build checks the
//!   id and its placeholder names against `en.json`.
//! - [`by_id`] reads one whose id is built at run time (a table row); the catalog tests check those.
//! - [`label`] reads English held in a const or a table field (which tests name): its id is found by
//!   its English in `en.json`, or, where two ids share it, in `rekey-map.json`.
//! - [`overlay`] gives CADCraft's lookup the same translations by English, so ECAD's words CADCraft
//!   draws (tool prompts, command labels, the ECAD Tool Sets tab) follow the language too.
//!
//! A message missing from the language shown falls back to English, and an id missing from English
//! shows as itself. The language is this thread's, set around every frame ([`scope`]).

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

use cadcraft_ui_egui::i18n;
use ecad_electrical::checks::{Sentence, Tongue};
use serde_json::Value;

/// One message.
#[derive(Debug)]
enum Message {
    Text(String),
    Plural { one: String, other: String, joined: String },
}

impl Message {
    fn read(v: &Value) -> Option<Message> {
        match v {
            Value::String(s) => Some(Message::Text(s.clone())),
            Value::Object(m) => {
                let one = m.get("one")?.as_str()?.to_string();
                let other = m.get("other")?.as_str()?.to_string();
                let joined = format!("{one}|{other}");
                Some(Message::Plural { one, other, joined })
            }
            _ => None,
        }
    }
}

/// The catalogs' files: each language's JSON, and the pending files folded by the build.
const SOURCES: [(&str, &str); 3] =
    [("en", include_str!("../locales/en.json")), ("fr", include_str!("../locales/fr.json")), ("de", include_str!("../locales/de.json"))];
const PENDING: &str = include_str!(concat!(env!("OUT_DIR"), "/pending.json"));
/// The English each id was made from by the re-key tool: which id English-keyed reads take where two
/// ids share an English text (a word with two meanings).
const REKEY_MAP: &str = include_str!("../locales/rekey-map.json");

struct Catalogs {
    languages: Vec<(&'static str, HashMap<String, Message>)>,
    /// English text → its id: the one id that carries it, else the re-key map's.
    by_english: HashMap<String, String>,
    /// A plural's English for one → its id, likewise.
    by_one: HashMap<String, String>,
}

fn catalogs() -> &'static Catalogs {
    static CATALOGS: OnceLock<Catalogs> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        let pending: Value = serde_json::from_str(PENDING).unwrap_or(Value::Null);
        let languages: Vec<(&'static str, HashMap<String, Message>)> = SOURCES
            .iter()
            .map(|(code, text)| {
                let file: Value = serde_json::from_str(text).unwrap_or(Value::Null);
                let mut map = HashMap::new();
                for part in [file.as_object(), pending.get(code).and_then(Value::as_object)].into_iter().flatten() {
                    map.extend(part.iter().filter_map(|(id, v)| Some((id.clone(), Message::read(v)?))));
                }
                (*code, map)
            })
            .collect();
        // English only one id carries; then the re-key map's choice where two ids share it.
        let mut by_english: HashMap<String, Option<String>> = HashMap::new();
        let mut by_one: HashMap<String, Option<String>> = HashMap::new();
        let en = languages.first().map(|(_, m)| m);
        for (id, m) in en.into_iter().flatten() {
            let (into, english) = match m {
                Message::Text(t) => (&mut by_english, t),
                Message::Plural { one, .. } => (&mut by_one, one),
            };
            into.entry(english.clone()).and_modify(|e| *e = None).or_insert_with(|| Some(id.clone()));
        }
        let mut by_english: HashMap<String, String> = by_english.into_iter().filter_map(|(e, id)| Some((e, id?))).collect();
        let mut by_one: HashMap<String, String> = by_one.into_iter().filter_map(|(e, id)| Some((e, id?))).collect();
        let map: Value = serde_json::from_str(REKEY_MAP).unwrap_or(Value::Null);
        for (key, id) in map.as_object().into_iter().flatten() {
            let Some(id) = id.as_str().filter(|id| en.is_some_and(|en| en.contains_key(*id))) else { continue };
            match key.strip_prefix("@plural\t") {
                Some(forms) => {
                    let one = forms.split_once('|').map_or(forms, |(one, _)| one);
                    by_one.entry(one.to_string()).or_insert_with(|| id.to_string());
                }
                None => {
                    by_english.entry(key.clone()).or_insert_with(|| id.to_string());
                }
            }
        }
        Catalogs { languages, by_english, by_one }
    })
}

fn message(language: &str, id: &str) -> Option<&'static Message> {
    catalogs().languages.iter().find(|(c, _)| *c == language).and_then(|(_, m)| m.get(id))
}

/// The message in the language shown, else in English.
fn shown(id: &str) -> Option<&'static Message> {
    message(current(), id).or_else(|| message("en", id))
}

thread_local! {
    static CURRENT: Cell<&'static str> = const { Cell::new("en") };
}

/// The language this thread shows messages in (`"en"` outside [`scope`]).
pub fn current() -> &'static str {
    CURRENT.get()
}

/// Run `draw` with messages, and CADCraft's own lookup, in `language` (`en`, `fr`, `de`).
pub fn scope<R>(language: &'static str, draw: impl FnOnce() -> R) -> R {
    struct Restore(&'static str);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.set(self.0);
        }
    }
    let _restore = Restore(CURRENT.replace(language));
    i18n::with_language(language, draw)
}

/// The text of message `id`; `id` itself when no catalog has it. For a plural, its form for more.
pub fn by_id(id: &str) -> &str {
    match shown(id) {
        Some(Message::Text(t)) => t,
        Some(Message::Plural { other, .. }) => other,
        None => id,
    }
}

/// Message `id` with each `{name}` replaced by its value. A value is inserted as it is, never looked up
/// or replaced again; a `{name}` without a value stays as written.
pub fn format_id(id: &str, values: &[(&str, String)]) -> String {
    fill(by_id(id), values)
}

/// Plural message `id` in the form the language shown needs for `n`, its placeholders filled.
pub fn plural_id(id: &str, n: u64, values: &[(&str, String)]) -> String {
    let language = current();
    let found = message(language, id).map(|m| (language, m)).or_else(|| message("en", id).map(|m| ("en", m)));
    let text = match found {
        Some((_, Message::Text(t))) => t.as_str(),
        Some((code, Message::Plural { one, other, .. })) => {
            let rule = i18n::LANGUAGES.iter().find(|l| l.code == code).map_or(usize::from(n != 1), |l| (l.plural)(n));
            if rule == 0 { one } else { other }
        }
        None => id,
    };
    fill(text, values)
}

/// A count for [`plural_id`]: any integer; a negative one counts as 0.
pub fn count_of<T: Copy + TryInto<u64>>(n: &T) -> u64 {
    (*n).try_into().unwrap_or(0)
}

/// English held in a const or a table field, in the language shown: its id is found by its English in
/// `en.json`. English no message carries (or two carry) is returned as it is.
pub fn label(english: &str) -> &str {
    match catalogs().by_english.get(english) {
        Some(id) => match shown(id) {
            Some(Message::Text(t)) => t,
            _ => english,
        },
        None => english,
    }
}

/// The catalog id that carries English `english` ([`label`] looks it up so), if one does: without one the text
/// is shown in English in every language.
pub fn id_of(english: &str) -> Option<&'static str> {
    catalogs().by_english.get(english).map(String::as_str)
}

/// [`label`] with each `{name}` replaced by its value.
pub fn format_label(english: &str, values: &[(&str, String)]) -> String {
    fill(label(english), values)
}

/// A plural held as English (its forms for one and for more), in the form the language shown needs for
/// `n`, with `{n}` filled: its id is found by the form for one. English no plural message carries picks
/// by the English rule.
pub fn count_label(n: u64, one: &str, other: &str) -> String {
    let values = [("n", n.to_string())];
    match catalogs().by_one.get(one) {
        Some(id) => plural_id(id, n, &values),
        _ => fill(if n == 1 { one } else { other }, &values),
    }
}

/// ECAD's translation of `english` in `language` for CADCraft's lookup (context `""`, `menu` or
/// `@plural`, a plural keyed by its English for one and answered `one|other`); `None` leaves the word
/// to CADCraft's own catalog.
pub fn overlay(language: &str, context: &str, english: &str) -> Option<&'static str> {
    if language == "en" {
        return None;
    }
    let c = catalogs();
    let id = if context == "@plural" { c.by_one.get(english) } else { c.by_english.get(english) }?;
    match (context, message(language, id)?) {
        ("@plural", Message::Plural { joined, .. }) => Some(joined),
        ("" | "menu", Message::Text(t)) => Some(t),
        _ => None,
    }
}

/// Give CADCraft's lookup ECAD's translations ([`overlay`]), once per process.
pub fn install() {
    let _ = i18n::set_overlay(overlay);
}

/// `text` with each `{name}` replaced by its value once; an unknown `{name}` and an unclosed `{` stay.
fn fill(text: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, tail)) = rest.split_once('{') {
        out.push_str(before);
        match tail.split_once('}') {
            Some((name, after)) => {
                match values.iter().find(|(n, _)| *n == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = after;
            }
            None => {
                out.push('{');
                rest = tail;
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `english`, a sentence written in English by Core (a Checks row's words), in the language shown: the first
/// message under `prefix` whose English, read as a pattern with each `{name}` standing for any non-empty text,
/// matches it whole, filled with what each `{name}` stood for. `None` when no message matches.
pub fn sentence(english: &str, prefix: &str) -> Option<String> {
    let mut templates: Vec<(&str, &str)> = messages("en").into_iter().filter(|(id, _)| id.starts_with(prefix)).collect();
    // The most literal text first, so a longer sentence wins over one it starts with.
    templates.sort_by_key(|(id, t)| (std::cmp::Reverse(literal_len(t)), *id));
    templates.into_iter().find_map(|(id, t)| {
        let values = captures(t, english)?;
        let values: Vec<(&str, String)> = values.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
        Some(fill(by_id(id), &values))
    })
}

/// The ids of the sentences checks say, by their English template: the `checks.which.*` messages.
fn which_ids() -> &'static HashMap<&'static str, &'static str> {
    static IDS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    IDS.get_or_init(|| messages("en").into_iter().filter(|(id, _)| id.starts_with("checks.which.")).map(|(id, english)| (english, id)).collect())
}

/// The language shown, for a [`Sentence`]'s words and the sentences inside it.
struct Shown;

impl Tongue for Shown {
    fn word(&self, english: &str) -> String {
        label(english).to_string()
    }
    fn said(&self, sentence: &Sentence) -> String {
        said(sentence)
    }
}

/// `sentence` in the language shown: the `checks.which.*` message whose English is its template, each placeholder
/// filled with its value (a word translated); a sentence with no message of its own reads in English. A row that only
/// names its subject reads as the name in every language.
pub fn said(sentence: &Sentence) -> String {
    let template = match template_id(sentence.template()) {
        Some(id) if !sentence.is_subject() => by_id(id),
        _ => sentence.template(),
    };
    sentence.render(template, &Shown)
}

/// The message id that carries sentence template `template` (English): a `checks.which.*` message, else the one
/// message with that English.
pub fn template_id(template: &str) -> Option<&'static str> {
    which_ids().get(template).copied().or_else(|| id_of(template))
}

/// How many characters of template `t` are not placeholders.
fn literal_len(t: &str) -> usize {
    split_template(t).iter().filter_map(|p| p.strip_prefix('\0').is_none().then_some(p.len())).sum()
}

/// Template `t` as its literal parts and placeholders (a placeholder's name is marked by a leading NUL).
fn split_template(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = t;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|c| open + c) else { break };
        out.push(rest[..open].to_string());
        out.push(format!("\0{}", &rest[open + 1..close]));
        rest = &rest[close + 1..];
    }
    out.push(rest.to_string());
    out
}

/// What each placeholder of template `t` stands for in `s`, when `t` matches `s` whole.
fn captures(t: &str, s: &str) -> Option<Vec<(String, String)>> {
    let parts = split_template(t);
    let mut values = Vec::new();
    let mut at = 0;
    let mut pending: Option<String> = None;
    for (i, p) in parts.iter().enumerate() {
        if let Some(name) = p.strip_prefix('\0') {
            pending = Some(name.to_string());
            continue;
        }
        let last = i + 1 == parts.len();
        match pending.take() {
            None => {
                if !s[at..].starts_with(p.as_str()) {
                    return None;
                }
                at += p.len();
            }
            Some(name) => {
                // The placeholder runs to this literal: the last one to the end, any other to its first next match.
                let found = if last {
                    s.len().checked_sub(p.len()).filter(|e| *e > at && s[*e..] == **p)
                } else {
                    s[at..].find(p.as_str()).map(|f| at + f).filter(|e| *e > at)
                };
                let end = found?;
                values.push((name, s[at..end].to_string()));
                at = end + p.len();
            }
        }
    }
    (at == s.len()).then_some(values)
}

/// What the catalog tests read: every language's messages as (id, text) pairs, a plural as its forms
/// joined by `|`.
pub fn messages(language: &str) -> Vec<(&'static str, &'static str)> {
    let Some((_, map)) = catalogs().languages.iter().find(|(c, _)| *c == language) else { return vec![] };
    map.iter()
        .map(|(id, m)| {
            let t = match m {
                Message::Text(t) => t.as_str(),
                Message::Plural { joined, .. } => joined.as_str(),
            };
            (id.as_str(), t)
        })
        .collect()
}
