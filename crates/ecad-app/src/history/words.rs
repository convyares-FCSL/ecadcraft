//! A step's label in the language shown.
//!
//! A command names its step in English, and the engine adds what it touched
//! ([`ecad_electrical::commands::step_words`]): `Set tag: -K1`, `Wire on page 101`. The command's words are looked up in the
//! catalog; a tag, a number and a name stay as they are.

use ecad_electrical::commands::step_words::{ON_PAGE, TAGGED};
use ecad_text_macros::tr;

/// `label` in the language shown.
pub(crate) fn step(label: &str) -> String {
    if crate::text::id_of(label).is_some() {
        return crate::text::label(label).to_string();
    }
    // The command's words before `by`, when the catalog has them, and what follows.
    let split = |by: &str| label.rsplit_once(by).filter(|(words, _)| crate::text::id_of(words).is_some());
    if let Some((words, page)) = split(ON_PAGE) {
        return tr!("history.step.on_page", words = crate::text::label(words).to_string(), page = page.to_string());
    }
    match split(TAGGED) {
        Some((words, what)) => format!("{}{TAGGED}{what}", crate::text::label(words)),
        None => crate::text::label(label).to_string(),
    }
}
