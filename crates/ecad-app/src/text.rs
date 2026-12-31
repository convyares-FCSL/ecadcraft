//! ECAD's on-screen messages, read by stable id in the language shown.
//!
//! The catalogs are JSON files in `ecad-app/locales/`: `en.json` (the source: id → English) and `fr.json`,
//! `de.json` (id → translation). A message is a text with `{placeholders}`, or a plural,
//! `{"one": …, "other": …}`, picked by the language's plural rule. A pull request adds its new messages
//! as one file in `locales/pending/` (`{locale: {id: text}}`); the build folds those in, so they work at
//! once, and `cargo xtask i18n fold-pending` later moves them into the catalogs. Whether a translation
//! has been checked by a person is kept beside it (`fr.status.json`), for the tools; it changes
//! nothing here. The files are read by `ecad_electrical::language::catalog`, which the words a page prints use too.
//!
//! - [`tr!`](ecad_text_macros::tr) reads a message whose id is written at the call; the build checks the
//!   id and its placeholder names against `en.json`.
//! - [`by_id`] reads one whose id is built at run time (a table row); the catalog tests check those.
//! - [`label`] reads English held in a const or a table field (which tests name): its id is found by
//!   its English in `en.json`, or, where two ids share it, in `rekey-map.json`. A const holds the id itself where its
//!   English has a second meaning with a word of its own in another language.
//! - [`overlay`] gives the page view's lookup the same translations by English, so ECAD's words the page view
//!   draws (tool prompts, command labels) follow the language too.
//!
//! A message missing from the language shown falls back to English, and an id missing from English
//! shows as itself. The language is this thread's, set around every frame ([`scope`]).

use std::cell::Cell;

use ecad_canvas::view::i18n;
use ecad_electrical::checks::{Sentence, Tongue};
pub use ecad_electrical::language::catalog::template_id;
use ecad_electrical::language::catalog::{Message, catalogs, fill, message};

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

/// Run `draw` with messages, and the page view's own lookup, in `language` (`en`, `fr`, `de`).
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

/// The text of message `id`, if a catalog has it.
pub(crate) fn known(id: &str) -> Option<&'static str> {
    match shown(id)? {
        Message::Text(t) => Some(t),
        Message::Plural { other, .. } => Some(other),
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
/// `en.json`. Also a message id, read as [`by_id`] does. English no message carries (or two carry) is returned as it is.
pub fn label(english: &str) -> &str {
    match catalogs().by_english.get(english) {
        Some(id) => match shown(id) {
            Some(Message::Text(t)) => t,
            _ => english,
        },
        None => by_id(english),
    }
}

/// A name as the catalog says it: the item it is named after, the name, and its unit. `End plate: Manufacturer` is an item and a name,
/// `Rated current (A)` a name and its unit, unless a message says the whole.
fn split_name(english: &str) -> (Option<&str>, &str, Option<&str>) {
    if id_of(english).is_some() {
        return (None, english, None);
    }
    if let Some((name, unit)) = english.strip_suffix(')').and_then(|s| s.rsplit_once(" ("))
        && id_of(name).is_some()
    {
        return (None, name, Some(unit));
    }
    match english.split_once(": ") {
        Some((item, name)) => (Some(item), name, None),
        None => (None, english, None),
    }
}

/// [`label`] of a field or a default that may be named after its item (`End plate: Manufacturer`, `Tag prefix: Fuse`): the item and
/// the name each in the language shown. A name with its unit (`Rated current (A)`) is the name's message and the unit, unless the
/// catalog says the whole.
pub fn item_label(english: &str) -> String {
    match split_name(english) {
        (Some(item), name, _) => format_id("checks.which.item_field", &[("item", label(item).to_string()), ("field", label(name).to_string())]),
        (None, name, Some(unit)) => format!("{} ({unit})", label(name)),
        (None, name, None) => label(name).to_string(),
    }
}

/// The name alone of a field or a default named after its item, for a row under that item's heading: `Manufacturer` of
/// `End plate: Manufacturer`, with a capital. A name with a message of its own is that message, else it is what follows the colon in
/// the message that says the whole.
pub fn name_in_item(english: &str) -> String {
    let Some((_, name)) = english.split_once(": ") else { return capital(label(english)) };
    // `two-level terminal` is a symbol's name too, which has a message with its capital.
    let head = capital(name);
    match (id_of(&head), id_of(name), id_of(english)) {
        (Some(id), ..) => by_id(id).to_string(),
        (_, None, Some(whole)) => {
            let whole = by_id(whole);
            capital(whole.split_once(':').map_or(whole, |(_, name)| name).trim())
        }
        _ => capital(label(name)),
    }
}

/// Whether messages say every word of [`item_label`]: without them it is in English in every language.
pub fn has_item_label(english: &str) -> bool {
    let (item, name, _) = split_name(english);
    item.into_iter().chain([name]).all(|words| id_of(words).is_some())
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

/// ECAD's translation of `english` in `language` for the page view's lookup (context `""`, `menu` or
/// `@plural`, a plural keyed by its English for one and answered `one|other`); `None` leaves the word in English.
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

/// Give the page view's lookup ECAD's translations ([`overlay`]), once per process.
pub fn install() {
    let _ = i18n::set_overlay(overlay);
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

/// `words` with a capital first letter, to stand at the head of a line.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// `sentence` in the language shown: the `checks.which.*` message whose English is its template, each placeholder
/// filled with its value (a word translated); a sentence with no message of its own reads in English. A row that only
/// names its subject reads as the name in every language.
pub fn said(sentence: &Sentence) -> String {
    sentence.render(template(sentence), &Shown)
}

/// The template of `sentence` in the language shown, with its placeholders; in English where that has no message of its own.
pub(crate) fn template(sentence: &Sentence) -> &'static str {
    match template_id(sentence.template()) {
        Some(id) if !sentence.is_subject() => by_id(id),
        _ => sentence.template(),
    }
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
