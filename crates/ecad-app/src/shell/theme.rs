//! Which theme the window is drawn in: the one a person picked, or the one Auto takes from the computer. The themes
//! themselves are one list of tables in the UI kit ([`Theme::all`]); every choice here is read from it, so a theme added
//! there is offered here with no change.
//!
//! - What is in use is a theme by name, or Auto ([`Choice`]). The bottom bar's theme button and Settings ▸ Appearance pick
//!   it, and the `ui.theme` command.
//! - A person has a light theme and a dark one, each any of the themes. The light/dark button at the top right switches
//!   between the two, and Auto uses the same two. Picking a theme does not change them.
//! - The page on screen is part of a theme. A print and a PDF are on white whatever the theme.

use ecad_text_macros::tr;
use ecad_widgets::Theme;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::shell::app::App;
use crate::shell::state::ShellState;

/// `ui.theme [auto|<theme>]` picks the theme in use; `ui.theme default <theme> [light|dark]` makes it the person's light or
/// dark theme, by its own kind without the last word; alone, the reply says what is in use.
pub(crate) const COMMAND: &str = "ui.theme";

/// Auto's word in the command and in what is kept.
const AUTO: &str = "auto";

/// Whether `line` is the `ui.theme` command.
pub(crate) fn is_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(COMMAND))
}

/// What a person picked, kept with the shell state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Follow the computer, between the default light theme and the default dark one.
    Auto,
    One(Theme),
}

impl Default for Choice {
    fn default() -> Self {
        Choice::One(Theme::DARK)
    }
}

impl Choice {
    /// Auto, then every theme, in the order they are offered.
    pub fn all() -> Vec<Choice> {
        std::iter::once(Choice::Auto).chain(Theme::all().map(Choice::One)).collect()
    }

    pub fn word(self) -> &'static str {
        match self {
            Choice::Auto => AUTO,
            Choice::One(theme) => theme.word(),
        }
    }

    /// Its name on screen.
    pub fn name(self) -> &'static str {
        match self {
            Choice::Auto => tr!("properties.auto"),
            Choice::One(theme) => name(theme),
        }
    }

    /// The choice called `word` (capitals do not matter), if there is one.
    pub fn parse(word: &str) -> Option<Choice> {
        if word.eq_ignore_ascii_case(AUTO) { Some(Choice::Auto) } else { Theme::named(word).map(Choice::One) }
    }
}

/// `theme`'s name on screen.
pub fn name(theme: Theme) -> &'static str {
    crate::text::label(theme.shell().name)
}

impl Serialize for Choice {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

/// A word that names no theme ECAD has is the choice ECAD starts with; the rest of what is kept stays.
impl<'de> Deserialize<'de> for Choice {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Choice::parse(&String::deserialize(d)?).unwrap_or_default())
    }
}

/// How the light and the dark theme are kept: by their words. One that names no theme is what ECAD starts with.
pub(crate) mod kept {
    use super::{Deserialize, Deserializer, Serializer, Theme};

    fn or<'de, D: Deserializer<'de>>(d: D, first: Theme) -> Result<Theme, D::Error> {
        Ok(Theme::named(&String::deserialize(d)?).unwrap_or(first))
    }
    pub(crate) fn light<'de, D: Deserializer<'de>>(d: D) -> Result<Theme, D::Error> {
        or(d, Theme::LIGHT)
    }
    pub(crate) fn dark<'de, D: Deserializer<'de>>(d: D) -> Result<Theme, D::Error> {
        or(d, Theme::DARK)
    }
    // serde hands the field over by reference.
    #[expect(clippy::trivially_copy_pass_by_ref)]
    pub(crate) fn word<S: Serializer>(theme: &Theme, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(theme.word())
    }
}

impl ShellState {
    /// The person's dark theme, or their light one.
    pub fn default_theme(&self, dark: bool) -> Theme {
        if dark { self.dark_theme } else { self.light_theme }
    }

    /// Make `theme` the person's dark theme, or their light one.
    pub fn set_default_theme(&mut self, theme: Theme, dark: bool) {
        if dark {
            self.dark_theme = theme;
        } else {
            self.light_theme = theme;
        }
    }

    /// As [`Self::set_default_theme`], and the window stays on the side it is on: with the light theme in use, another light
    /// theme is in use at once.
    pub(crate) fn make_default(&mut self, theme: Theme, dark: bool, computer_dark: Option<bool>) {
        let side = self.side_shown(computer_dark);
        self.set_default_theme(theme, dark);
        if self.theme != Choice::Auto && side == Some(dark) {
            self.theme = Choice::One(theme);
        }
    }

    /// Whether the person's dark theme is in use (`true`) or their light one; `None` with a theme that is neither. A theme
    /// that is both is taken by its own kind.
    pub fn side_shown(&self, computer_dark: Option<bool>) -> Option<bool> {
        let shown = self.theme_shown(computer_dark);
        match (shown == self.light_theme, shown == self.dark_theme) {
            (true, true) => Some(shown.shell().dark),
            (light, dark) => (light || dark).then_some(dark),
        }
    }

    /// What the light/dark button turns to: the dark theme (`true`) from the light one, and back. From a theme that is
    /// neither, the side it is not of.
    pub(crate) fn turns_to_dark(&self, computer_dark: Option<bool>) -> bool {
        !self.side_shown(computer_dark).unwrap_or_else(|| self.theme_shown(computer_dark).shell().dark)
    }

    /// The theme the window is drawn in. `computer_dark`: whether the computer is dark, `None` where it does not say, which
    /// Auto takes as light.
    pub fn theme_shown(&self, computer_dark: Option<bool>) -> Theme {
        match self.theme {
            Choice::Auto => self.default_theme(computer_dark.unwrap_or(false)),
            Choice::One(theme) => theme,
        }
    }
}

impl App {
    /// What Auto does now, in words: what the computer is and the theme it gives, or that the computer does not say.
    pub(crate) fn auto_words(&self) -> String {
        let theme = name(self.shell.state.default_theme(self.computer_dark.unwrap_or(false))).to_string();
        match self.computer_dark {
            Some(true) => tr!("shell.theme.computer_dark", theme = theme),
            Some(false) => tr!("shell.theme.computer_light", theme = theme),
            None => tr!("shell.theme.computer_unknown", theme = theme),
        }
    }

    /// What stands beside **Use now** in Settings: what the computer asks for, the theme that is tried, or what switches
    /// between the two.
    pub(crate) fn look_words(&self) -> String {
        let state = &self.shell.state;
        match state.theme {
            Choice::Auto => self.auto_words(),
            Choice::One(theme) if state.side_shown(self.computer_dark).is_none() => tr!("settings.look.tried", theme = name(theme).to_string()),
            Choice::One(_) => tr!("settings.look.sun_or_moon").to_string(),
        }
    }

    /// The light/dark button: from the light theme to the dark one, and back.
    pub(crate) fn switch_light_dark(&mut self) {
        let state = &mut self.shell.state;
        state.theme = Choice::One(state.default_theme(state.turns_to_dark(self.computer_dark)));
    }

    /// The [`COMMAND`] command.
    pub fn theme_command(&mut self, line: &str) {
        let refused = |other: &str| {
            let words: Vec<&str> = Choice::all().into_iter().map(Choice::word).collect();
            vec![tr!("shell.theme.refused", words = words.join(", "), other = format!("{other:?}"))]
        };
        let mut words = line.split_whitespace().skip(1);
        match words.next() {
            Some(w) if w.eq_ignore_ascii_case("default") => {
                let other = words.next().unwrap_or_default();
                let Some(theme) = Theme::named(other) else {
                    self.developer.reply = refused(other);
                    return;
                };
                let dark = match words.next() {
                    None => theme.shell().dark,
                    Some(w) if w.eq_ignore_ascii_case("light") => false,
                    Some(w) if w.eq_ignore_ascii_case("dark") => true,
                    Some(w) => {
                        self.developer.reply = vec![tr!("settings.look.side_refused", other = format!("{w:?}"))];
                        return;
                    }
                };
                self.shell.state.set_default_theme(theme, dark);
            }
            Some(w) => {
                let Some(choice) = Choice::parse(w) else {
                    self.developer.reply = refused(w);
                    return;
                };
                self.shell.state.theme = choice;
            }
            None => {}
        }
        let state = &self.shell.state;
        let (chosen, light, dark) = (state.theme.name().to_string(), name(state.light_theme).to_string(), name(state.dark_theme).to_string());
        self.developer.reply = vec![tr!("shell.theme.reply", chosen = chosen, light = light, dark = dark)];
    }
}
