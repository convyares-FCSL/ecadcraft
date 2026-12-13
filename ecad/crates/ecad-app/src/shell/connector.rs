//! The connector maker: the picker's Connector side,
//! while Device ▸ Connector runs. It lays the connector questions out as sections that fold to a
//! one-line summary; the section the tool is asking opens, and its chips answer the prompt (the
//! same keywords the intent line offers). Nothing here adds behaviour: every answer goes to the
//! running `connector` form.
//!
//! The model is today's: one device (`-X10`) with two halves (`-X10.S`, `-X10.P`).
//! The sections that have no answer in that form yet (more families and variants, pin
//! descriptions, the shield contact, hood and housing, Save as a type) are shown greyed in place.

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_engine::cad::Input;
use ecad_widgets::prim;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, vec2};

use crate::shell::app::App;

/// A family's label in the variants list, and a read-only row's label.
const FAMILY_LABEL: egui::Vec2 = egui::vec2(72.0, 20.0);
const ROW_LABEL: egui::Vec2 = egui::vec2(80.0, 22.0);
/// Room right of the search field.
const SEARCH_GAP: f32 = 120.0;

/// Accessible label of the maker.
pub const MAKER: &str = "Connector maker";
/// Why a greyed option is greyed.
pub(crate) const LATER: &str = "Not in the connector library yet.";

/// The maker's sections, in order, and the prompts of the `connector` form each one answers.
pub const SECTIONS: [(&str, &[&str]); 5] = [
    ("Which halves", &["Halves"]),
    ("Type", &["Type"]),
    ("Pins", &["Pins", "Pin names", "Pin names, comma-separated"]),
    ("Hood and housing", &[]),
    ("Draw it", &["Draw"]),
];

/// Families the maker lists, with their variants; a variant the form knows answers its Type
/// prompt with that keyword, the others are greyed.
const FAMILIES: [(&str, &[(&str, Option<&str>)]); 6] = [
    ("Plain", &[("Plain", Some("Plain"))]),
    ("M12", &[("M12", Some("M12")), ("A-coded", None), ("B-coded", None), ("D-coded", None), ("X-coded", None), ("T, L power", None)]),
    ("M8", &[("3-pin", None), ("4-pin", None), ("8-pin", None)]),
    ("D-sub", &[("D-sub", Some("Dsub")), ("37 W", None), ("HD 15", None), ("HD 26", None)]),
    (
        "Heavy-duty",
        &[("Han 3A", None), ("Han 4A", None), ("Han 6B", None), ("Han 10B", None), ("Han 16B", None), ("Han 24B", None), ("Modular", None)],
    ),
    ("Other", &[("RJ45", Some("RJ45")), ("USB-A", Some("USBA")), ("USB-B", Some("USBB")), ("USB-C", None), ("7/8\"", None), ("Custom", None)]),
];

/// Which halves, as the maker words them, and the form's keyword.
const HALVES: [(&str, Option<&str>); 4] =
    [("Socket only", Some("Socket")), ("Plug only", Some("Plug")), ("Plug and socket", Some("Both")), ("Socket in a panel", None)];

/// The maker's state between frames: what each prompt was answered with.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// Prompt label → the answer given (a keyword, or the default taken with Enter).
    pub answers: BTreeMap<String, String>,
    /// The prompt shown last frame, its default and its keywords.
    last: Option<(String, Option<String>)>,
    keywords: Vec<String>,
    /// A keyword sent from the maker or the intent line (recorded as that prompt's answer).
    pub sent: Option<(String, String)>,
    /// What was typed at the command line last frame, and at which prompt.
    typed: Option<(String, String)>,
}

/// The Halves row for tag `t` and the Halves answer (`None`: not answered yet).
pub(crate) fn halves_words(t: &str, halves: Option<&str>) -> String {
    match halves {
        Some("Socket") => tr!("shell.connector.t_s_socket", t = t.to_string()),
        Some("Plug") => tr!("shell.connector.t_p_plug", t = t.to_string()),
        Some(_) => tr!("shell.connector.t_s_socket_t_p_plug", t = t.to_string()),
        None => tr!("shell.connector.set_under_which_halves").into(),
    }
}

/// The section prompt `label` belongs to.
pub(crate) fn section_of(label: &str) -> Option<usize> {
    SECTIONS.iter().position(|(_, prompts)| prompts.contains(&label))
}

impl App {
    /// Whether the connector maker shows: Device ▸ Connector runs in Draw.
    pub fn maker_shown(&self) -> bool {
        self.shell.state.workspace.shows_page(self.shell.state.tab())
            && !self.shell.state.cad_chrome
            && self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case("connector"))
    }

    /// Draw the maker at the canvas's top left while Device ▸ Connector runs.
    pub(crate) fn maker_frame(&mut self, ui: &mut egui::Ui) {
        if !self.maker_shown() {
            if self.cad.session.running.is_none() {
                self.shell.tools.maker = State::default();
            }
            return;
        }
        let Some(canvas) = self.shell.page_rect else { return };
        let prompt = self.cad.session.current_prompt();
        let label = prompt.as_ref().map(|p| p.message.trim().to_string()).unwrap_or_default();
        let default = prompt.as_ref().and_then(|p| p.default.clone());
        let keywords: Vec<String> = prompt.as_ref().map(|p| p.keywords.clone()).unwrap_or_default();
        // A prompt that moved on was answered: with the keyword sent from the maker or the
        // intent line, else with what was typed at the command line, else (Enter on an empty
        // line) with its default.
        let buffer = self.cad.cmd.buffer.trim().to_string();
        let st = &mut self.shell.tools.maker;
        if let Some((prev, prev_default)) = st.last.clone()
            && prev != label
        {
            let sent = st.sent.take().filter(|(l, _)| *l == prev).map(|(_, a)| a);
            let typed = st.typed.take().filter(|(l, _)| *l == prev).map(|(_, a)| a);
            if let Some(a) = sent.or(typed).or(prev_default) {
                st.answers.insert(prev, keyword_of(&a, &st.keywords));
            }
        }
        st.typed = (!buffer.is_empty()).then(|| (label.clone(), buffer));
        st.keywords = keywords.clone();
        st.last = Some((label.clone(), default.clone()));
        let answers = st.answers.clone();
        let open = section_of(&label);
        let tag =
            answers.get("Connector").filter(|a| !a.eq_ignore_ascii_case("new")).cloned().or_else(|| default.clone().filter(|_| label == "Connector"));
        let mut send: Option<String> = None;
        let mut symbol = false;
        let mut close = false;
        let at = canvas.min + vec2(space::M, space::M);
        let max_h = (canvas.height() - 2.0 * space::M).max(240.0);
        let area =
            egui::Area::new(egui::Id::unique("ecad.shell.connector.maker")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
                crate::shell::placing::popover_frame().show(ui, |ui| {
                    ui.set_width(crate::shell::placing::WIDTH - 2.0 * space::L);
                    ui.set_max_width(crate::shell::placing::WIDTH - 2.0 * space::L);
                    ui.set_max_height(max_h);
                    let r = ui.label("");
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, crate::text::label(MAKER)));
                    (symbol, close) = crate::shell::placing::tabs(ui, false);
                    ui.add_space(space::S);
                    for (i, (title, prompts)) in SECTIONS.iter().enumerate() {
                        let summary = summary(i, prompts, &answers, open == Some(i));
                        header(ui, title, &summary, open == Some(i));
                        if open != Some(i) {
                            continue;
                        }
                        ui.indent(("ecad.connector.section", i), |ui| match i {
                            0 => chips(ui, &HALVES, &keywords, default.as_deref(), &mut send),
                            1 => {
                                for (family, variants) in FAMILIES {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_sized(
                                            FAMILY_LABEL,
                                            egui::Label::new(
                                                egui::RichText::new(family)
                                                    .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL))
                                                    .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
                                            ),
                                        );
                                        chips(ui, variants, &keywords, default.as_deref(), &mut send);
                                    });
                                }
                                prim::read_value(ui, tr!("shell.connector.or_search_the_library_for_another"));
                            }
                            2 => {
                                ui.horizontal_wrapped(|ui| {
                                    for k in &keywords {
                                        if prim::Chip::new(k).selected(default.as_deref() == Some(k.as_str())).show(ui).response.clicked() {
                                            send = Some(k.clone());
                                        }
                                    }
                                });
                                ui.add(
                                    prim::Button::new(tr!("shell.connector.shield_contact_on_the_housing"))
                                        .small()
                                        .disabled(crate::text::label(LATER)),
                                );
                                prim::read_value(ui, tr!("shell.connector.pin_descriptions_come_later_names_are"));
                            }
                            _ => {
                                ui.horizontal_wrapped(|ui| {
                                    for k in &keywords {
                                        let words = if k == "Row" {
                                            tr!("shell.connector.all_pins_in_a_row")
                                        } else if k == "Pins" {
                                            tr!("shell.connector.pin_by_pin_across_wires")
                                        } else {
                                            k.as_str()
                                        };
                                        if prim::Chip::new(words).selected(default.as_deref() == Some(k.as_str())).show(ui).response.clicked() {
                                            send = Some(k.clone());
                                        }
                                    }
                                })
                                .inner
                            }
                        });
                    }
                    ui.separator();
                    // Tag, description and the two halves (one device, two halves).
                    let t = tag.clone().unwrap_or_else(|| "-X?".into());
                    row(ui, tr!("cables.editor.tag"), &t);
                    // The form's first question: a new connector (its next free tag) or one to add to.
                    if label == "Connector" {
                        ui.horizontal(|ui| {
                            for k in &keywords {
                                if prim::Chip::new(&format!("{k} ({t})")).selected(true).show(ui).response.clicked() {
                                    send = Some(k.clone());
                                }
                            }
                            prim::read_value(ui, tr!("shell.connector.or_type_a_connector_s_tag"));
                        });
                    }
                    row(ui, tr!("cables.editor.description"), tr!("shell.connector.set_it_in_the_inspector_after"));
                    row(ui, tr!("shell.connector.halves"), &halves_words(&t, answers.get("Halves").map(String::as_str)));
                    ui.horizontal(|ui| {
                        ui.allocate_ui(
                            vec2(crate::shell::placing::WIDTH - 2.0 * space::L - SEARCH_GAP, ecad_widgets::tokens::size::SEARCH_FIELD),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(tr!("shell.connector.one_device_with_two_halves_each"))
                                            .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL))
                                            .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
                                    )
                                    .wrap(),
                                )
                            },
                        );
                        ui.add(prim::Button::new(tr!("shell.connector.save_as_a_type")).small().disabled(crate::text::label(LATER)));
                    });
                });
            });
        self.shell.tools.panel_right = Some(area.response.rect.right());
        // The × ends the maker, as Esc does.
        if close {
            self.cad.session.cancel();
            return;
        }
        if symbol && let Some(a) = crate::commands::actions::find("place.symbol") {
            self.start_tool(a);
            return;
        }
        if let Some(k) = send {
            self.shell.tools.maker.sent = Some((label, k.clone()));
            if let Err(e) = self.cad.session.input(Input::Keyword(k)) {
                self.cad.session.echo(e.to_string());
            }
            self.after_logic();
        }
    }
}

/// A section's folded summary: its answers, or what the open prompt offers.
fn summary(i: usize, prompts: &[&str], answers: &BTreeMap<String, String>, open: bool) -> String {
    if i == 3 {
        return tr!("shell.connector.not_in_the_library_yet").into();
    }
    let given: Vec<String> = prompts.iter().filter_map(|p| answers.get(*p)).map(|a| words(a)).collect();
    if !given.is_empty() {
        return given.join(" · ");
    }
    if open { tr!("shell.connector.choose_below").into() } else { "next".into() }
}

/// A typed answer as the prompt's keyword when it names one (`m12` is `M12`), else as typed.
fn keyword_of(answer: &str, keywords: &[String]) -> String {
    keywords.iter().find(|k| k.eq_ignore_ascii_case(answer)).cloned().unwrap_or_else(|| answer.to_string())
}

/// A form keyword in the maker's words.
fn words(k: &str) -> String {
    match k {
        "Both" => tr!("shell.connector.plug_and_socket").into(),
        "Socket" => tr!("shell.connector.socket_only").into(),
        "Plug" => tr!("shell.connector.plug_only").into(),
        "Dsub" => "D-sub".into(),
        "USBA" => "USB-A".into(),
        "USBB" => "USB-B".into(),
        "Row" => tr!("shell.connector.all_pins_in_a_row_2").into(),
        "Pins" => tr!("shell.connector.pin_by_pin").into(),
        other => other.to_string(),
    }
}

/// A section's header: a fold mark, its title and its summary at the right.
fn header(ui: &mut egui::Ui, title: &str, summary: &str, open: bool) {
    ui.add_space(space::XS);
    let h = ecad_widgets::panel::section_header(ui, open, title, summary);
    h.widget_info(|| egui::WidgetInfo::selected(egui::Role::Heading, true, open, title));
    ui.add_space(space::XS);
}

/// Chips for `options`: one whose keyword the prompt offers answers it; the others are greyed.
fn chips(ui: &mut egui::Ui, options: &[(&str, Option<&str>)], keywords: &[String], default: Option<&str>, send: &mut Option<String>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
        for (text, kw) in options {
            match kw.filter(|k| keywords.iter().any(|x| x.eq_ignore_ascii_case(k))) {
                Some(k) => {
                    if prim::Chip::new(text).selected(default.is_some_and(|d| d.eq_ignore_ascii_case(k))).show(ui).response.clicked() {
                        *send = Some(k.to_string());
                    }
                }
                None => {
                    ui.add(prim::Button::new(text).small().disabled(crate::text::label(LATER)));
                }
            }
        }
    });
}

/// A read-only row: label and value.
fn row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            ROW_LABEL,
            egui::Label::new(
                egui::RichText::new(label)
                    .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL))
                    .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
            ),
        );
        prim::read_value(ui, value);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prompt_of_the_form_has_a_section() {
        for p in ["Halves", "Type", "Pins", "Pin names", "Draw"] {
            assert!(section_of(p).is_some(), "{p}");
        }
        assert_eq!(section_of("Connector"), None, "the tag sits under the sections");
    }

    #[test]
    fn the_halves_row_names_only_the_halves_chosen() {
        assert_eq!(halves_words("-X10", Some("Socket")), "-X10.S socket");
        assert_eq!(halves_words("-X10", Some("Plug")), "-X10.P plug");
        assert_eq!(halves_words("-X10", Some("Both")), "-X10.S socket, -X10.P plug");
        assert_eq!(halves_words("-X10", None), "set under Which halves");
        assert_eq!(keyword_of("m12", &["Plain".into(), "M12".into()]), "M12");
    }

    #[test]
    fn a_folded_section_says_what_was_chosen() {
        let mut a = BTreeMap::new();
        a.insert("Type".to_string(), "Dsub".to_string());
        assert_eq!(summary(1, &["Type"], &a, false), "D-sub");
        assert_eq!(summary(0, &["Halves"], &a, true), "choose below");
        assert_eq!(summary(4, &["Draw"], &a, false), "next");
    }
}
