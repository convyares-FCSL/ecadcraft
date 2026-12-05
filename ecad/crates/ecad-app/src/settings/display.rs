//! Settings ▸ Appearance: the interface language, chosen here (through `ui.language`), and where
//! the interface theme and the sheet colour are set, read from the shell's state so the page never
//! contradicts the controls. Those two are changed where they live: the theme with the top bar's
//! switch, the sheet colour with the bottom bar's sheet colour menu. Under it, the developer switch
//! ([`crate::settings::developer`]).

use cadcraft_ui_egui::i18n;
use ecad_widgets::control::Select;
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::languages::Language;

use crate::settings::{card, row};
use crate::shell::app::App;

/// Where the two are changed.
pub(crate) const WHERE: &str = "The theme is switched in the top bar; the sheet colour in the bottom bar's sheet colour menu (it changes the screen only: PDFs and prints use paper colours).";

/// The command that sets the interface language.
pub(crate) const LANGUAGE_COMMAND: &str = "ui.language";

/// Under the Language list.
pub(crate) const LANGUAGE_NOTE: &str = "Auto follows this computer's language when ECAD has it, else English.";

/// Whether `line` is the `ui.language` command.
pub(crate) fn is_language_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(LANGUAGE_COMMAND))
}

impl App {
    /// `ui.language [auto|en|fr|de]`: the interface language, saved for this computer; without a
    /// code, the reply says which is chosen and which is shown.
    pub fn language_command(&mut self, line: &str) {
        let arg = line.split_whitespace().nth(1);
        if let Some(code) = arg {
            match Language::parse(code) {
                Some(l) => {
                    self.shell.state.language = l;
                    self.sync_language();
                }
                None => {
                    self.developer.reply =
                        vec![i18n::format("ui.language takes auto, en, fr or de, not {other}.", &[("other", format!("{code:?}"))])];
                    return;
                }
            }
        }
        let chosen = self.shell.state.language;
        let shown = chosen.resolve(&self.cad.system_languages);
        // The reply is in the language just chosen.
        self.developer.reply = vec![i18n::with_language(self.cad.language(), || {
            i18n::format(
                "Interface language: {chosen} (showing {shown}).",
                &[("chosen", chosen.name().to_string()), ("shown", shown.name().to_string())],
            )
        })];
    }
}

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ui.set_max_width(760.0);
    // Every sheet colour the shell knows, by its own name (a new one must be named here).
    let sheet = match t.shell.state.sheet {
        crate::canvas::Sheet::Paper => i18n::t("Paper"),
        crate::canvas::Sheet::Follow => i18n::t("Follow the theme"),
        crate::canvas::Sheet::Dark => i18n::t("Dark"),
    };
    let theme = match t.shell.state.theme {
        crate::shell::state::Theme::Dark => i18n::t("Dark"),
        crate::shell::state::Theme::Light => i18n::t("Light"),
    };
    let grey = |s: &str| egui::RichText::new(s).color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
    let names: Vec<&str> = Language::ALL.iter().map(|l| l.name()).collect();
    let mut at = Language::ALL.iter().position(|l| *l == t.shell.state.language).unwrap_or(0);
    let before = at;
    card(
        ui,
        i18n::t("Language"),
        |_| {},
        |ui| {
            row(ui, i18n::t("Interface language"), |ui| Select::new(&mut at, &names, i18n::t("Interface language")).show(ui));
            ui.label(egui::RichText::new(i18n::t(LANGUAGE_NOTE)).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
    );
    if at != before
        && let Some(l) = Language::ALL.get(at)
    {
        t.language_command(&format!("{LANGUAGE_COMMAND} {}", l.code()));
    }
    ui.add_space(space::L);
    card(
        ui,
        i18n::t("Appearance"),
        |_| {},
        |ui| {
            row(ui, i18n::t("Theme"), |ui| ui.label(grey(theme)));
            row(ui, i18n::t("Sheet colour"), |ui| ui.label(grey(sheet)));
            ui.label(egui::RichText::new(i18n::t(WHERE)).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
    );
    ui.add_space(space::L);
    card(ui, i18n::t("Developer"), |_| {}, |ui| crate::settings::developer::show(t, ui));
}
