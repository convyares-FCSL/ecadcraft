//! Settings ▸ Appearance: the interface language (through `ui.language`); the theme in use ([`crate::shell::theme`]) and
//! the themes as a strip of pictures ([`themes`]); how far a symbol placed looks for points to be joined to. Under it, the developer switch
//! ([`crate::settings::developer`]).

use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::prim::Segmented;
use ecad_widgets::tokens::{Icon, space};
use eframe::egui;

use crate::languages::Language;

use crate::settings::{card, row};
use crate::shell::app::App;
use crate::shell::theme::Choice;

mod themes;

/// The stable id of **Use now** is this, `.` and the choice.
const USE_NOW: &str = "ecad.settings.use-now";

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

    /// `ui.pin <page_browser|device_browser|…> [on|off]` ([`crate::shell::cards::PANELS`]): pin a panel (it never folds when another opens) or
    /// unpin it; without on or off, the reply says which.
    pub fn pin_command(&mut self, line: &str) {
        let mut words = line.split_whitespace().skip(1);
        let card = words.next().and_then(|w| crate::shell::cards::Card::ALL.into_iter().find(|c| c.word().eq_ignore_ascii_case(w)));
        let Some(card) = card else {
            let panels = crate::shell::cards::PANELS.map(|p| p.word).join(", ");
            self.developer.reply =
                vec![tr!("shell.cards.pin_refused", other = format!("{:?}", line.split_whitespace().nth(1).unwrap_or("")), panels = panels)];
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
    note(ui, tr!("settings.appearance.language_note"));
    if at != before
        && let Some(l) = Language::ALL.get(at)
    {
        t.language_command(&format!("{LANGUAGE_COMMAND} {}", l.code()));
    }
}

/// The theme in use: the person's light one, their dark one, or the one of the two that the computer asks for. None of the
/// three is lit while another theme is tried.
pub(crate) fn theme(t: &mut App, ui: &mut egui::Ui) {
    let words = [tr!("settings.display.light"), tr!("settings.display.dark"), tr!("settings.look.as_the_computer")];
    let state = &t.shell.state;
    let mut at = match (state.theme, state.side_shown(t.computer_dark)) {
        (Choice::Auto, _) => 2,
        (Choice::One(_), Some(dark)) => usize::from(dark),
        (Choice::One(_), None) => words.len(),
    };
    let label = tr!("settings.look.use_now");
    let says = t.look_words();
    let clicked = row(ui, label, |ui| {
        let icons = [Some(Icon::Sun), Some(Icon::Moon), None];
        let clicked = Segmented::new(&mut at, &words).icons(&icons).name(USE_NOW).show(ui).clicked;
        ui.add_space(space::S);
        beside(ui, &says);
        clicked
    });
    if let Some(i) = clicked {
        let state = &mut t.shell.state;
        state.theme = if i == 2 { Choice::Auto } else { Choice::One(state.default_theme(i == 1)) };
    }
}

/// Small words beside what they are about, on more lines where there is no room for one.
fn beside(ui: &mut egui::Ui, words: &str) {
    let words = egui::RichText::new(words).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3));
    ui.add(egui::Label::new(words).wrap());
}

/// Small words under a row.
fn note(ui: &mut egui::Ui, words: &str) {
    ui.label(egui::RichText::new(words).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
}

/// The stable ids of the Join in line switch and its distance.
pub(crate) const JOIN_SWITCH: &str = "ecad.settings.join-in-line";
pub(crate) const JOIN_DISTANCE: &str = "ecad.settings.join-in-line.distance";
pub(crate) const ASK_CABLE: &str = "ecad.settings.ask-cable";
/// The width of the distance's box.
const DISTANCE_W: f32 = 120.0;

/// Whether a symbol placed is joined in line, and how far away: typed in the project's length unit, millimetres with no
/// project open.
fn join_in_line(t: &mut App, ui: &mut egui::Ui) {
    use crate::settings::standards_list::{in_range, millimetres_text, typed_millimetres};
    let title = tr!("settings.appearance.join_in_line");
    row(ui, title, |ui| Toggle::new(&mut t.shell.state.join_in_line, title).author_id(JOIN_SWITCH).show(ui));
    let unit = t.project.clone().and_then(|p| p.read(&mut t.cad.session, |p, _| p.ledger.document().settings().length_unit).ok()).unwrap_or_default();
    let range = ecad_electrical::wires::facing::RANGE_MM;
    let read = |typed: &str| typed_millimetres(typed, unit).0.and_then(|mm| in_range(mm, &range));
    let label = tr!("settings.appearance.join_in_line_distance");
    let now = millimetres_text(t.shell.state.join_in_line_mm, unit);
    let id = egui::Id::unique(JOIN_DISTANCE);
    let mut text = ui.data(|d| d.get_temp::<String>(id)).filter(|_| ui.memory(|m| m.has_focus(id))).unwrap_or_else(|| now.clone());
    let wrong = read(&text).is_none().then(|| {
        tr!("settings.appearance.join_in_line_range", from = millimetres_text(*range.start(), unit), to = millimetres_text(*range.end(), unit))
    });
    let r =
        row(ui, label, |ui| TextEntry::new(&mut text, label).id(id).author_id(JOIN_DISTANCE).invalid(wrong.as_deref()).width(DISTANCE_W).show(ui));
    if r.changed()
        && let Some(mm) = read(&text)
    {
        t.shell.state.join_in_line_mm = mm;
    }
    ui.data_mut(|d| d.insert_temp(id, text));
    note(ui, tr!("settings.appearance.join_in_line_note"));
}

/// Whether the tool card asks about a cable as it is drawn.
fn ask_cable(t: &mut App, ui: &mut egui::Ui) {
    let title = tr!("settings.appearance.ask_cable");
    row(ui, title, |ui| Toggle::new(&mut t.shell.state.ask_cable, title).author_id(ASK_CABLE).show(ui));
    note(ui, tr!("settings.appearance.ask_cable_note"));
}

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ui.set_max_width(ui.available_width().min(760.0));
    card(ui, tr!("settings.appearance.language"), |_| {}, |ui| language(t, ui));
    ui.add_space(space::L);
    card(
        ui,
        tr!("settings.display.appearance"),
        |_| {},
        |ui| {
            theme(t, ui);
            row(ui, tr!("settings.look.themes"), |ui| beside(ui, tr!("settings.look.themes_note")));
            ui.add_space(space::S);
            themes::strip(t, ui);
        },
    );
    ui.add_space(space::L);
    card(
        ui,
        tr!("settings.appearance.placing"),
        |_| {},
        |ui| {
            join_in_line(t, ui);
            ask_cable(t, ui);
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
            row(ui, label, |ui| Toggle::new(&mut on, label).author_id(AUTO_COLLAPSE_SWITCH).show(ui));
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
