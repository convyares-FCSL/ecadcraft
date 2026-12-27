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

/// The command that sets how long lists are shown.
pub(crate) const LONG_LISTS_COMMAND: &str = "ui.longlists";

/// Whether `line` is the `ui.longlists` command.
pub(crate) fn is_long_lists_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(LONG_LISTS_COMMAND))
}

/// The commands that set Auto-collapse and pin a panel, and the Auto-collapse switch's stable id.
pub(crate) const AUTO_COLLAPSE_COMMAND: &str = "ui.autocollapse";
pub(crate) const PIN_COMMAND: &str = "ui.pin";
pub(crate) const AUTO_COLLAPSE_SWITCH: &str = "ecad.settings.auto-collapse";

/// Whether `line` is the `ui.autocollapse` command.
pub(crate) fn is_auto_collapse_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(AUTO_COLLAPSE_COMMAND))
}

/// Whether `line` is the `ui.pin` command.
pub(crate) fn is_pin_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(PIN_COMMAND))
}

/// Whether `line` is the `ui.language` command.
pub(crate) fn is_language_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(LANGUAGE_COMMAND))
}

impl App {
    /// `ui.autocollapse [on|off]`: whether opening a panel or a section folds its unpinned neighbours, saved for this
    /// computer; without a word, the reply says which.
    pub fn auto_collapse_command(&mut self, line: &str) {
        if let Some(w) = line.split_whitespace().nth(1) {
            match ecad_model::naming::words::flag(w) {
                Some(on) => self.shell.state.card_open.auto_collapse = on,
                None => {
                    self.developer.reply = vec![tr!("settings.appearance.auto_collapse_refused", other = format!("{w:?}"))];
                    return;
                }
            }
        }
        let state = if self.shell.state.card_open.auto_collapse { "on" } else { "off" };
        self.developer.reply = vec![tr!("settings.appearance.auto_collapse_reply", state = state.to_string())];
    }

    /// `ui.pin <browser|devices|history|properties> [on|off]`: pin a panel (it never folds when another opens) or
    /// unpin it; without on or off, the reply says which.
    pub fn pin_command(&mut self, line: &str) {
        let mut words = line.split_whitespace().skip(1);
        let card = words.next().and_then(|w| crate::shell::cards::Card::ALL.into_iter().find(|c| c.word().eq_ignore_ascii_case(w)));
        let Some(card) = card else {
            self.developer.reply = vec![tr!("shell.cards.pin_refused", other = format!("{:?}", line.split_whitespace().nth(1).unwrap_or("")))];
            return;
        };
        if let Some(w) = words.next() {
            match ecad_model::naming::words::flag(w) {
                Some(on) => self.pin_card(card, on),
                None => {
                    self.developer.reply = vec![tr!("settings.appearance.auto_collapse_refused", other = format!("{w:?}"))];
                    return;
                }
            }
        }
        let state = if self.shell.state.card_open.is_pinned(card) { tr!("shell.cards.pinned") } else { tr!("shell.cards.unpinned") };
        self.developer.reply = vec![tr!("shell.cards.pin_reply", name = card.word().to_string(), state = state.to_string())];
    }

    /// `ui.settingsopens [everyday|last]`: where Settings opens, saved for this computer; without a
    /// word, the reply says which is chosen.
    pub fn settings_opens_command(&mut self, line: &str) {
        if let Some(w) = line.split_whitespace().nth(1) {
            match crate::shell::state::SettingsOpens::parse(w) {
                Some(o) => self.shell.state.settings_open_at = o,
                None => {
                    self.developer.reply = vec![tr!("settings.appearance.opens_refused", other = format!("{w:?}"))];
                    return;
                }
            }
        }
        self.developer.reply = vec![tr!("settings.appearance.opens_reply", chosen = self.shell.state.settings_open_at.name())];
    }

    /// `ui.longlists [pages|scroll]`: how a list longer than its room is shown, in every list, saved for this computer;
    /// without a word, the reply says which is chosen.
    pub fn long_lists_command(&mut self, line: &str) {
        if let Some(w) = line.split_whitespace().nth(1) {
            match crate::shell::state::LongLists::parse(w) {
                Some(l) => self.shell.state.long_lists = l,
                None => {
                    self.developer.reply = vec![tr!("settings.appearance.lists_refused", other = format!("{w:?}"))];
                    return;
                }
            }
        }
        self.developer.reply = vec![tr!("settings.appearance.lists_reply", chosen = self.shell.state.long_lists.name())];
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

/// The interface language.
pub(crate) fn language(t: &mut App, ui: &mut egui::Ui) {
    let names: Vec<&str> = Language::ALL.iter().map(|l| l.name()).collect();
    let mut at = Language::ALL.iter().position(|l| *l == t.shell.state.language).unwrap_or(0);
    let before = at;
    let label = tr!("settings.appearance.interface_language");
    row(ui, label, |ui| Select::new(&mut at, &names, label).show(ui));
    ui.label(egui::RichText::new(tr!("settings.appearance.language_note")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
    if at != before
        && let Some(l) = Language::ALL.get(at)
    {
        t.language_command(&format!("{LANGUAGE_COMMAND} {}", l.code()));
    }
}

/// The interface theme.
pub(crate) fn theme(t: &mut App, ui: &mut egui::Ui) {
    let names = [tr!("settings.display.dark"), tr!("settings.display.light")];
    let mut at = usize::from(t.shell.state.theme == crate::shell::state::Theme::Light);
    row(ui, tr!("settings.display.theme"), |ui| ecad_widgets::prim::Segmented::new(&mut at, &names).show(ui));
    t.shell.state.theme = if at == 1 { crate::shell::state::Theme::Light } else { crate::shell::state::Theme::Dark };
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
    card(ui, tr!("settings.appearance.language"), |_| {}, |ui| language(t, ui));
    ui.add_space(space::L);
    card(
        ui,
        tr!("settings.display.appearance"),
        |_| {},
        |ui| {
            theme(t, ui);
            row(ui, tr!("settings.display.sheet_colour"), |ui| ui.label(grey(sheet)));
            ui.label(egui::RichText::new(crate::text::label(WHERE)).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
    );
    ui.add_space(space::L);
    // Where Settings opens.
    let choices = crate::shell::state::SettingsOpens::ALL;
    let names: Vec<&str> = choices.iter().map(|o| o.name()).collect();
    let mut at = choices.iter().position(|o| *o == t.shell.state.settings_open_at).unwrap_or(0);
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
    // How a list longer than its room is shown, in every list.
    let choices = crate::shell::state::LongLists::ALL;
    let names: Vec<&str> = choices.iter().map(|l| l.name()).collect();
    let mut at = choices.iter().position(|l| *l == t.shell.state.long_lists).unwrap_or(0);
    let before = at;
    card(
        ui,
        tr!("settings.appearance.lists_title"),
        |_| {},
        |ui| {
            let label = tr!("settings.appearance.long_lists");
            row(ui, label, |ui| Select::new(&mut at, &names, label).show(ui));
            ui.label(egui::RichText::new(tr!("settings.appearance.lists_note")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
    );
    if at != before
        && let Some(l) = choices.get(at)
    {
        t.long_lists_command(&format!("{LONG_LISTS_COMMAND} {}", l.word()));
    }
    ui.add_space(space::L);
    // Auto-collapse: opening a panel or a section folds its unpinned neighbours.
    let mut on = t.shell.state.card_open.auto_collapse;
    card(
        ui,
        tr!("settings.appearance.auto_collapse"),
        |_| {},
        |ui| {
            let label = tr!("settings.appearance.auto_collapse");
            row(ui, label, |ui| ecad_widgets::control::Toggle::new(&mut on, label).author_id(AUTO_COLLAPSE_SWITCH).show(ui));
            ui.label(
                egui::RichText::new(tr!("settings.appearance.auto_collapse_hint")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)),
            );
        },
    );
    if on != t.shell.state.card_open.auto_collapse {
        t.auto_collapse_command(&format!("{AUTO_COLLAPSE_COMMAND} {}", if on { "on" } else { "off" }));
    }
    ui.add_space(space::L);
    card(ui, tr!("commands.tools.developer"), |_| {}, crate::settings::developer::show);
}
