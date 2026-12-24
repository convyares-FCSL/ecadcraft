//! ECAD's messages in every language it has, read once: one catalog for the words the app shows and the words a page or a
//! report prints.
//!
//! The files are the app's (`ecad-app/locales/`: `en.json`, id → English; `de.json` and `fr.json`, id → translation; and
//! the pending files, folded by `build.rs`). Which language to read is always an argument here: the app passes the one it
//! shows, a page the one its project prints in ([`super::Language`]).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

/// One message.
#[derive(Debug)]
pub enum Message {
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
const SOURCES: [(&str, &str); 3] = [
    ("en", include_str!("../../../ecad-app/locales/en.json")),
    ("fr", include_str!("../../../ecad-app/locales/fr.json")),
    ("de", include_str!("../../../ecad-app/locales/de.json")),
];
const PENDING: &str = include_str!(concat!(env!("OUT_DIR"), "/pending.json"));
/// The English each id was made from by the re-key tool: which id English-keyed reads take where two
/// ids share an English text (a word with two meanings).
const REKEY_MAP: &str = include_str!("../../../ecad-app/locales/rekey-map.json");

pub struct Catalogs {
    pub languages: Vec<(&'static str, HashMap<String, Message>)>,
    /// English text → its id: the one id that carries it, else the re-key map's.
    pub by_english: HashMap<String, String>,
    /// A plural's English for one → its id, likewise.
    pub by_one: HashMap<String, String>,
    /// The English of a [`PRINTED`] message → its id.
    pub printed: HashMap<String, String>,
}

/// The ids of messages worded for a page or a report. A page takes its words there first, so that `Size` over a sheet
/// and `Size` in a list of wires can read differently; the app shows one only where it has no message of its own.
const PRINTED: &str = "printed.";

/// The catalogs, read on first use.
pub fn catalogs() -> &'static Catalogs {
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
        for (id, m) in en.into_iter().flatten().filter(|(id, _)| !id.starts_with(PRINTED)) {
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
        let mut printed = HashMap::new();
        for (id, m) in en.into_iter().flatten().filter(|(id, _)| id.starts_with(PRINTED)) {
            if let Message::Text(t) = m {
                by_english.entry(t.clone()).or_insert_with(|| id.clone());
                printed.insert(t.clone(), id.clone());
            }
        }
        Catalogs { languages, by_english, by_one, printed }
    })
}

/// The message `id` in `language` (`en`, `de`, `fr`), if its catalog has it.
pub fn message(language: &str, id: &str) -> Option<&'static Message> {
    catalogs().languages.iter().find(|(c, _)| *c == language).and_then(|(_, m)| m.get(id))
}

/// `text` with each `{name}` replaced by its value once; an unknown `{name}` and an unclosed `{` stay.
pub fn fill(text: &str, values: &[(&str, String)]) -> String {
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

/// The id of the word or heading a page writes as `english`.
pub fn word_id(english: &str) -> Option<&'static str> {
    let c = catalogs();
    c.printed.get(english).or_else(|| c.by_english.get(english)).map(String::as_str)
}

/// The ids of the sentences checks say, by their English template: the `checks.which.*` messages.
fn which_ids() -> &'static HashMap<&'static str, &'static str> {
    static IDS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    IDS.get_or_init(|| {
        let en = catalogs().languages.first().into_iter().flat_map(|(_, m)| m);
        en.filter(|(id, _)| id.starts_with("checks.which."))
            .filter_map(|(id, m)| match m {
                Message::Text(t) => Some((t.as_str(), id.as_str())),
                Message::Plural { .. } => None,
            })
            .collect()
    })
}

/// The message id that carries sentence template `template` (English): a `checks.which.*` message, else the one
/// message with that English.
pub fn template_id(template: &str) -> Option<&'static str> {
    which_ids().get(template).copied().or_else(|| word_id(template))
}

/// The message id a page takes for sentence template `template` (English): its wording for a page, else [`template_id`]'s.
pub fn printed_id(template: &str) -> Option<&'static str> {
    catalogs().printed.get(template).map(String::as_str).or_else(|| template_id(template))
}
