//! Settings ▸ Appearance: the interface language (through `ui.language`) and the interface theme,
//! Slate Dark or Light, both chosen here; and the sheet colour, read from the shell's state and changed
//! with the bottom bar's sheet colour menu. Under it, the developer switch
//! ([`crate::settings::developer`]).

use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::languages::Language;

use crate::settings::{card, row};
use crate::shell::app::App;

/// Where the sheet colour is changed.
pub(crate) const WHERE: &str =
    "The sheet colour is changed in the bottom bar's sheet colour menu (it changes the screen only: PDFs and prints use paper colours).";

/// The command that sets the interface language.
pub(crate) const LANGUAGE_COMMAND: &str = "ui.language";

/// The command that sets where Settings opens.
pub(crate) const SETTINGS_OPENS_COMMAND: &str = "ui.settingsopens";

/// Whether `line` is the `ui.settingsopens` command.
pub(crate) fn is_settings_opens_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(SETTINGS_OPENS_COMMAND))
}

/// Whether `line` is the `ui.language` command.
pub(crate) fn is_language_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(LANGUAGE_COMMAND))
}

impl App {
    /// `ui.settingsopens [project|last]`: where Settings opens with a project open, saved for this computer; without a
    /// word, the reply says which is chosen.
    pub fn settings_opens_command(&mut self, line: &str) {
        if let Some(w) = line.split_whitespace().nth(1) {
            match crate::shell::state::SettingsOpens::parse(w) {
                Some(o) => self.shell.state.settings_opens = o,
                None => {
                    self.developer.reply = vec![tr!("settings.appearance.opens_refused", other = format!("{w:?}"))];
                    return;
                }
            }
        }
        self.developer.reply = vec![tr!("settings.appearance.opens_reply", chosen = self.shell.state.settings_opens.name())];
    }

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
                    self.developer.reply = vec![tr!("settings.appearance.language_refused", other = format!("{code:?}"))];
                    return;
                }
            }
        }
        let chosen = self.shell.state.language;
        let shown = chosen.resolve(&self.cad.system_languages);
        // The reply is in the language just chosen.
        self.developer.reply =
            vec![crate::text::scope(self.cad.language(), || tr!("settings.appearance.language_reply", chosen = chosen.name(), shown = shown.name()))];
    }
}

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ui.set_max_width(ui.available_width().min(760.0));
    // Every sheet colour the shell knows, by its own name (a new one must be named here).
    let sheet = match t.shell.state.sheet {
        crate::canvas::Sheet::Paper => tr!("publish.paper"),
        crate::canvas::Sheet::Follow => tr!("settings.display.follow_the_theme"),
        crate::canvas::Sheet::Dark => tr!("settings.display.dark"),
    };
    let grey = |s: &str| egui::RichText::new(s).color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
    let names: Vec<&str> = Language::ALL.iter().map(|l| l.name()).collect();
    let mut at = Language::ALL.iter().position(|l| *l == t.shell.state.language).unwrap_or(0);
    let before = at;
    card(
        ui,
        tr!("settings.appearance.language"),
        |_| {},
        |ui| {
            let label = tr!("settings.appearance.interface_language");
            row(ui, label, |ui| Select::new(&mut at, &names, label).show(ui));
            ui.label(egui::RichText::new(tr!("settings.appearance.language_note")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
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
        tr!("settings.display.appearance"),
        |_| {},
        |ui| {
            let names = [tr!("settings.display.dark"), tr!("settings.display.light")];
            let mut at = usize::from(t.shell.state.theme == crate::shell::state::Theme::Light);
            row(ui, tr!("settings.display.theme"), |ui| ecad_widgets::prim::Segmented::new(&mut at, &names).show(ui));
            t.shell.state.theme = if at == 1 { crate::shell::state::Theme::Light } else { crate::shell::state::Theme::Dark };
            row(ui, tr!("settings.display.sheet_colour"), |ui| ui.label(grey(sheet)));
            ui.label(egui::RichText::new(crate::text::label(WHERE)).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
    );
    ui.add_space(space::L);
    // Where Settings opens with a project open; from Home, with none, it opens here.
    let choices = crate::shell::state::SettingsOpens::ALL;
    let names: Vec<&str> = choices.iter().map(|o| o.name()).collect();
    let mut at = choices.iter().position(|o| *o == t.shell.state.settings_opens).unwrap_or(0);
    let before = at;
    card(
        ui,
        tr!("settings.appearance.settings_title"),
        |_| {},
        |ui| {
            let label = tr!("settings.appearance.settings_opens");
            row(ui, label, |ui| Select::new(&mut at, &names, label).show(ui));
            ui.label(egui::RichText::new(tr!("settings.appearance.opens_note")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
    );
    if at != before
        && let Some(o) = choices.get(at)
    {
        t.settings_opens_command(&format!("{SETTINGS_OPENS_COMMAND} {}", o.word()));
    }
    ui.add_space(space::L);
    card(ui, tr!("commands.tools.developer"), |_| {}, |ui| crate::settings::developer::show(t, ui));
}
