// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The language the page's own words are shown in. English is the key; the application gives the translations
//! ([`set_overlay`]).

use std::cell::Cell;
use std::sync::OnceLock;

/// The interface language a person chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preference {
    /// The computer's language when it is one of [`LANGUAGES`], else English.
    #[default]
    Auto,
    English,
    French,
    German,
}

impl Preference {
    /// The code of the language to show on a computer whose languages are `locales`, most preferred first.
    pub fn resolve(self, locales: &[String]) -> &'static str {
        match self {
            Preference::Auto => locales
                .iter()
                .find_map(|tag| {
                    let primary = tag.trim().split(['-', '_', '.', '@']).next()?;
                    LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(primary)).map(|l| l.code)
                })
                .unwrap_or("en"),
            Preference::English => "en",
            Preference::French => "fr",
            Preference::German => "de",
        }
    }
}

/// A language the interface is shown in.
#[derive(Clone, Copy, Debug)]
pub struct Language {
    pub code: &'static str,
    /// Which form a count takes: 0 for one, 1 for more.
    pub plural: fn(u64) -> usize,
}

pub static LANGUAGES: [Language; 3] = [
    Language { code: "en", plural: |n| usize::from(n != 1) },
    Language { code: "de", plural: |n| usize::from(n != 1) },
    // French counts none as one.
    Language { code: "fr", plural: |n| usize::from(n > 1) },
];

/// A translation: the language's code, the context (`""` or `menu`) and the English in; `None` shows the English.
pub type Overlay = fn(&str, &str, &str) -> Option<&'static str>;

static OVERLAY: OnceLock<Overlay> = OnceLock::new();

/// Gives the page the application's translations, once per process: a later call changes nothing and returns `false`.
pub fn set_overlay(overlay: Overlay) -> bool {
    OVERLAY.set(overlay).is_ok()
}

thread_local! {
    static CURRENT: Cell<&'static str> = const { Cell::new("en") };
}

/// Runs `draw` with the page's words in `language`.
pub fn with_language<R>(language: &'static str, draw: impl FnOnce() -> R) -> R {
    struct Restore(&'static str);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.set(self.0);
        }
    }
    let _restore = Restore(CURRENT.replace(language));
    draw()
}

/// `english` in the language shown.
pub fn t(english: &str) -> &str {
    OVERLAY.get().and_then(|o| o(CURRENT.get(), "", english)).unwrap_or(english)
}

/// `english` in the language shown, each `{name}` replaced by its value. A value is put in as it is.
pub(super) fn fill(english: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = t(english);
    while let Some((before, tail)) = rest.split_once('{') {
        out.push_str(before);
        let Some((name, after)) = tail.split_once('}') else {
            out.push('{');
            rest = tail;
            break;
        };
        match values.iter().find(|(n, _)| *n == name) {
            Some((_, value)) => out.push_str(value),
            None => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_takes_the_first_language_of_the_computer_that_is_offered() {
        let locales = |tags: &[&str]| tags.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(Preference::Auto.resolve(&locales(&["ja-JP", "de_AT.UTF-8", "fr"])), "de");
        assert_eq!(Preference::Auto.resolve(&locales(&["ja-JP"])), "en");
        assert_eq!(Preference::French.resolve(&locales(&["de"])), "fr");
    }

    #[test]
    fn a_value_is_never_read_as_a_placeholder() {
        assert_eq!(fill("{a} and {b}", &[("a", "{b}"), ("b", "2")]), "{b} and 2");
        assert_eq!(fill("{missing} {open", &[]), "{missing} {open");
    }
}
