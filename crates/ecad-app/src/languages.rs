//! The interface languages ECAD offers: a per-computer choice, [`Language`], kept in the shell
//! state. On-screen text goes through the page view's display-time lookup (`ecad_canvas::view::i18n`) in
//! the language shown; the app draws everything inside that language's scope.
//!
//! Only English, French and German are offered, the languages ECAD is translated into.
//!
//! This module holds no UI: the choice is drawn in Settings ▸ Appearance and set by `ui.language`.

use ecad_canvas::view::i18n::Preference;
use ecad_text_macros::tr;
use serde::{Deserialize, Serialize};

/// The interface language a person chose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "fr")]
    French,
    #[serde(rename = "de")]
    German,
    /// The computer's language when ECAD has it, else English. An unknown stored value reads
    /// as this.
    #[default]
    #[serde(rename = "auto", other)]
    Auto,
}

impl Language {
    /// Every choice, in the order the Language list shows them.
    pub const ALL: [Language; 4] = [Language::Auto, Language::English, Language::French, Language::German];

    /// The code `ui.language` takes and the shell state stores.
    pub fn code(self) -> &'static str {
        match self {
            Language::Auto => "auto",
            Language::English => "en",
            Language::French => "fr",
            Language::German => "de",
        }
    }

    /// The choice for `code` (any case), if ECAD offers it.
    pub fn parse(code: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code))
    }

    /// The name the Language list shows: each language in its own words, so a person who can't
    /// read the current one still finds theirs.
    pub fn name(self) -> &'static str {
        match self.native_name() {
            Some(name) => name,
            None => tr!("languages.auto_system_language"),
        }
    }

    /// The app's choice that is drawing language `l`.
    pub const fn of_drawing(l: ecad_model::Language) -> Language {
        match l {
            ecad_model::Language::English => Language::English,
            ecad_model::Language::German => Language::German,
            ecad_model::Language::French => Language::French,
        }
    }

    /// The language's name in its own words, never translated; `None` for Auto.
    pub const fn native_name(self) -> Option<&'static str> {
        match self {
            Language::Auto => None,
            Language::English => Some("English"),
            Language::French => Some("Français"),
            Language::German => Some("Deutsch"),
        }
    }

    /// The language shown for this choice on a computer whose languages are `locales` (BCP 47 or
    /// POSIX tags, most preferred first): Auto takes the first one ECAD has a catalog for.
    pub fn resolve(self, locales: &[String]) -> Language {
        match self {
            Language::Auto => locales
                .iter()
                .find_map(|tag| {
                    let primary = tag.trim().split(['-', '_', '.', '@']).next().unwrap_or_default();
                    [Language::English, Language::French, Language::German].into_iter().find(|l| l.code().eq_ignore_ascii_case(primary))
                })
                .unwrap_or(Language::English),
            other => other,
        }
    }

    /// The page view's preference for a resolved language, so the words it draws follow it.
    pub fn preference(self) -> Preference {
        match self {
            Language::Auto => Preference::Auto,
            Language::English => Preference::English,
            Language::French => Preference::French,
            Language::German => Preference::German,
        }
    }
}
