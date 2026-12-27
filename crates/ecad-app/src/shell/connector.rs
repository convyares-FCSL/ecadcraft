//! The connector builder: the picker's Connector side,
//! while Device ▸ Connector runs. It lays the connector questions out as sections that fold to a
//! one-line summary; the section the tool is asking opens, and its chips answer the prompt (the
//! same keywords the intent line offers). Every answer goes to the running `connector` form.
//!
//! What the form does not ask is set here beside it, once the pins have their names: what each pin carries, and the pieces to
//! buy with each half ([`ecad_engine::project::ConnectorChoice`]). The form's first placement takes them.
//!
//! The model is one device (`-X10`) with two halves (`-X10.S`, `-X10.P`).

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_canvas::Input;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, vec2};

use ecad_electrical::connectors::{self as cn, FamilyRules, Names, families};
use ecad_electrical::defaults::connectors::{ConnectorPiece, ConnectorSide};
use ecad_engine::project::{ConnectorChoice, SAVE_TYPE};
use ecad_model::Word;
use ecad_model::objects::devices::ConnectorFamily;
use ecad_model::objects::parts::Half;

use crate::shell::app::App;

/// A family's label in the variants list, and a read-only row's label.
const FAMILY_LABEL: egui::Vec2 = egui::vec2(72.0, 20.0);
const ROW_LABEL: egui::Vec2 = egui::vec2(80.0, 22.0);
/// The most room the list of types takes before it scrolls.
const TYPES_HEIGHT: f32 = 500.0;
/// The width of a box to type in.
const ENTRY: f32 = 240.0;

/// Accessible label of the builder.
pub const BUILDER: &str = "Connector builder";
/// The most room the pins' table takes before it scrolls: eight pins.
const TABLE_HEIGHT: f32 = 8.0 * 28.0;
/// The width of a pin's name in the table.
const PIN_NAME: egui::Vec2 = egui::vec2(56.0, 22.0);

/// The builder's sections, in order, and the prompts of the `connector` form each one answers.
pub const SECTIONS: [(&str, &[&str]); 5] = [
    ("Which halves", &["Halves"]),
    ("Type", &["Type", TYPE_NAME]),
    ("Pins", &["Pins", "Pin names", NAME_LIST]),
    ("Hood and housing", &[]),
    ("Draw it", &["Draw"]),
];
/// The prompts whose answer is typed.
const TYPE_NAME: &str = "Type name";
const NAME_LIST: &str = "Pin names, comma-separated";
/// The sections of the type, of the pins and of the pieces to buy.
const TYPE: usize = 1;
const PINS: usize = 2;
const PIECES: usize = 3;
/// The answer that asks for a type of one's own.
const CUSTOM: &str = "Custom";

/// Which halves, as the builder words them, and the form's keyword.
const HALVES: [(&str, &str); 3] = [("Socket only", "Socket"), ("Plug only", "Plug"), ("Plug and socket", "Both")];

/// The builder's state between frames: what each prompt was answered with.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// Prompt label → the answer given (a keyword, or the default taken with Enter).
    pub answers: BTreeMap<String, String>,
    /// The prompt shown last frame, its default and its keywords.
    last: Option<(String, Option<String>)>,
    keywords: Vec<String>,
    /// A keyword sent from the builder or the intent line (recorded as that prompt's answer).
    pub sent: Option<(String, String)>,
    /// What was typed at the command line last frame, and at which prompt.
    typed: Option<(String, String)>,
    /// What is being typed in the builder for a prompt whose answer is not one of its chips.
    entry: String,
    /// **Save as type**, under the sections.
    save: crate::settings::connector_types::SaveAs,
}

impl State {
    /// The type chosen, once it is.
    fn family(&self) -> Option<ConnectorFamily> {
        let typed = self.answers.get("Type")?;
        if typed == CUSTOM {
            return families::read(&format!("{}{}", families::CUSTOM, self.answers.get(TYPE_NAME)?)).ok();
        }
        families::read(typed).ok()
    }

    /// The pins of the connector being built, by name, once the form has them all; none for a connector that is there already or
    /// is one piece.
    pub fn pins(&self) -> Vec<String> {
        let pins = || {
            let family = self.family()?;
            let n: usize = self.answers.get("Pins")?.parse().ok()?;
            let names = match self.answers.get("Pin names")?.as_str() {
                "Letters" => Names::Letters,
                "List" => Names::List(cn::parse_list(self.answers.get(NAME_LIST)?).ok()?),
                "Usual" => Names::Usual.of(&family, n),
                _ => Names::Numbers,
            };
            cn::names_for(&names, n).ok()
        };
        pins().unwrap_or_default()
    }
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
    /// Whether the connector builder shows: Device ▸ Connector runs in Draw.
    pub fn builder_shown(&self) -> bool {
        self.shell.state.workspace.shows_page(self.shell.state.tab())
            && self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case("connector"))
    }

    /// Draw the builder at the canvas's top left while Device ▸ Connector runs.
    pub(crate) fn builder_frame(&mut self, ui: &mut egui::Ui) {
        if !self.builder_shown() {
            if self.cad.session.running.is_none() {
                self.shell.tools.builder = State::default();
                self.connector_choice(|c| *c = ConnectorChoice::default());
            }
            return;
        }
        let Some(canvas) = self.shell.page_rect else { return };
        let prompt = self.cad.session.current_prompt();
        let label = prompt.as_ref().map(|p| p.message.trim().to_string()).unwrap_or_default();
        let default = prompt.as_ref().and_then(|p| p.default.clone());
        let keywords: Vec<String> = prompt.as_ref().map(|p| p.keywords.clone()).unwrap_or_default();
        // A prompt that moved on was answered: with the keyword sent from the builder or the
        // intent line, else with what was typed at the command line, else (Enter on an empty
        // line) with its default.
        let buffer = self.cad.cmd.buffer.trim().to_string();
        let st = &mut self.shell.tools.builder;
        if let Some((prev, prev_default)) = st.last.clone()
            && prev != label
        {
            let sent = st.sent.take().filter(|(l, _)| *l == prev).map(|(_, a)| a);
            let typed = st.typed.take().filter(|(l, _)| *l == prev).map(|(_, a)| a);
            if let Some(a) = sent.or(typed).or(prev_default) {
                st.answers.insert(prev, keyword_of(&a, &st.keywords));
            }
            st.entry.clear();
        }
        st.typed = (!buffer.is_empty()).then(|| (label.clone(), buffer));
        st.keywords = keywords.clone();
        st.last = Some((label.clone(), default.clone()));
        let answers = st.answers.clone();
        // Nothing more is said of a connector once its first pins are placed.
        let placed = label.starts_with("Next line");
        let built = if placed { Vec::new() } else { st.pins() };
        let family = st.family().unwrap_or_default();
        let mut entry = std::mem::take(&mut st.entry);
        let mut save = std::mem::take(&mut st.save);
        let was = if placed { ConnectorChoice::default() } else { self.connector_choice(|c| c.clone()).unwrap_or_default() };
        // A saved type says its pins itself; any other is asked for them.
        let pins = was.from.as_ref().map_or(built, |t| t.pins.clone());
        let was = if pins.is_empty() { ConnectorChoice::default() } else { was };
        let own: Vec<String> = self.read_doc(|doc| cn::saved::list(doc).into_iter().map(|(_, n)| n).collect()).unwrap_or_default();
        let mut save_as = None;
        let mut choice = was.clone();
        let open = section_of(&label);
        let tag =
            answers.get("Connector").filter(|a| !a.eq_ignore_ascii_case("new")).cloned().or_else(|| default.clone().filter(|_| label == "Connector"));
        let mut send: Option<String> = None;
        let mut symbol = false;
        let mut close = false;
        let at = canvas.min + vec2(space::M, space::M);
        let max_h = (canvas.height() - 2.0 * space::M).max(240.0);
        let area =
            egui::Area::new(egui::Id::unique("ecad.shell.connector.builder")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
                crate::shell::placing::popover_frame().show(ui, |ui| {
                    ui.set_width(crate::shell::placing::WIDTH - 2.0 * space::L);
                    ui.set_max_width(crate::shell::placing::WIDTH - 2.0 * space::L);
                    ui.set_max_height(max_h);
                    let r = ui.label("");
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, crate::text::label(BUILDER)));
                    (symbol, close) = crate::shell::placing::tabs(ui, false);
                    ui.add_space(space::S);
                    for (i, (title, prompts)) in SECTIONS.iter().enumerate() {
                        let set = !pins.is_empty() && matches!(i, PINS | PIECES);
                        let shown = open == Some(i) || set;
                        let summary = match (i, &choice.from) {
                            (PIECES, _) => pieces_words(&choice),
                            // As they are saved: a type's name may be a word of the form's.
                            (TYPE, Some(from)) => from.name.clone(),
                            (PINS, Some(from)) => tr!("connectors.builder.n_pins", n = from.pins.len()).to_string(),
                            _ => summary(prompts, &answers, open == Some(i)),
                        };
                        header(ui, title, &summary, shown);
                        if !shown {
                            continue;
                        }
                        ui.indent(("ecad.connector.section", i), |ui| match i {
                            0 => {
                                ui.horizontal_wrapped(|ui| {
                                    for (text, k) in HALVES {
                                        let on = default.as_deref().is_some_and(|d| d.eq_ignore_ascii_case(k));
                                        if prim::Chip::new(crate::text::label(text)).selected(on).show(ui).response.clicked() {
                                            send = Some(k.to_string());
                                        }
                                    }
                                });
                            }
                            TYPE if label == TYPE_NAME => type_answer(ui, tr!("connectors.builder.type_name"), &mut entry, &mut send),
                            TYPE => types(ui, &own, default.as_deref(), &mut send),
                            PINS if set => describe(ui, &pins, &mut choice),
                            PINS => {
                                ui.horizontal_wrapped(|ui| {
                                    for k in &keywords {
                                        let usual = (k == "Usual").then(|| {
                                            let n = answers.get("Pins").and_then(|n| n.parse().ok()).unwrap_or(0);
                                            family.usual_names(n).unwrap_or_default().join(", ")
                                        });
                                        let words = usual.unwrap_or_else(|| crate::text::label(k).to_string());
                                        if prim::Chip::new(&words).selected(default.as_deref() == Some(k.as_str())).show(ui).response.clicked() {
                                            send = Some(k.clone());
                                        }
                                    }
                                });
                                if label == "Pins" {
                                    type_answer(ui, tr!("connectors.builder.another_count"), &mut entry, &mut send);
                                } else if label == NAME_LIST {
                                    type_answer(ui, tr!("shell.connector.pin_names_comma_separated"), &mut entry, &mut send);
                                }
                            }
                            PIECES => pieces(ui, answers.get("Halves").map(String::as_str), &mut choice),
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
                    if !pins.is_empty() {
                        ui.add_space(space::S);
                        save_as = crate::settings::connector_types::save_as(ui, "ecad.connector", &mut save, &own);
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
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tr!("shell.connector.one_device_with_two_halves_each"))
                                .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL))
                                .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
                        )
                        .wrap(),
                    );
                });
            });
        self.shell.tools.builder.entry = entry;
        if let Some((name, replace)) = save_as {
            // The form saves it, as it places it: nothing else may change the project while it runs.
            self.connector_choice(|c| c.save = Some((name.clone(), replace)));
            let refusal = self.cad.session.input(Input::Keyword(SAVE_TYPE.into())).err().map(|e| e.to_string());
            save.settle(name, refusal);
            self.after_logic();
        }
        self.shell.tools.builder.save = save;
        if choice != was {
            self.connector_choice(|c| *c = choice);
        }
        self.shell.tools.panel_right = Some(area.response.rect.right());
        // The × ends the builder, as Esc does.
        if close {
            self.cad.session.cancel();
            return;
        }
        if symbol && let Some(a) = crate::commands::actions::find("place.symbol") {
            self.start_tool(a);
            return;
        }
        if let Some(k) = send {
            self.shell.tools.builder.sent = Some((label, k.clone()));
            if let Err(e) = self.cad.session.input(Input::Keyword(k)) {
                self.cad.session.echo(e.to_string());
            }
            self.after_logic();
        }
    }
}

impl App {
    /// `f` on what the connector being built is given besides the form's answers.
    fn connector_choice<R>(&mut self, f: impl FnOnce(&mut ConnectorChoice) -> R) -> Option<R> {
        let project = self.project.clone()?;
        project.configure(&mut self.cad.session, |p| f(&mut p.defaults.connector)).ok()
    }
}

/// A box for an answer that is typed: Enter or OK gives it to the form.
fn type_answer(ui: &mut egui::Ui, name: &str, text: &mut String, send: &mut Option<String>) {
    ui.horizontal(|ui| {
        let r = TextEntry::new(text, name).author_id("ecad.connector.entry").placeholder(name).width(ENTRY).show(ui);
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let ok = ui.add(prim::Button::new(tr!("connectors.builder.ok")).small()).clicked();
        if (enter || ok) && !text.trim().is_empty() {
            *send = Some(text.trim().to_string());
        }
    });
}

/// The types saved in the project, then every listed type, a row for each group, and one of one's own.
fn types(ui: &mut egui::Ui, own: &[String], default: Option<&str>, send: &mut Option<String>) {
    egui::ScrollArea::vertical().id_salt("ecad.connector.types").max_height(TYPES_HEIGHT).show(ui, |ui| {
        if !own.is_empty() {
            ui.horizontal_top(|ui| {
                row_label(ui, tr!("connectors.builder.this_project"));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
                    for name in own {
                        if prim::Chip::new(name).selected(default == Some(name.as_str())).show(ui).response.clicked() {
                            *send = Some(name.clone());
                        }
                    }
                });
            });
        }
        for group in families::families().chunk_by(|a, b| a.group == b.group) {
            let Some(first) = group.first() else { continue };
            ui.horizontal_top(|ui| {
                row_label(ui, crate::text::label(&first.group));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
                    for f in group {
                        let chip = prim::Chip::new(crate::text::label(f.button())).selected(default == Some(f.name.as_str()));
                        if chip.show(ui).response.on_hover_text(crate::text::label(&f.name)).clicked() {
                            *send = Some(f.word.clone());
                        }
                    }
                });
            });
        }
    });
    ui.horizontal(|ui| {
        row_label(ui, tr!("connectors.builder.not_listed"));
        if prim::Chip::new(tr!("shell.connector.custom")).show(ui).response.clicked() {
            *send = Some(CUSTOM.to_string());
        }
    });
}

/// The label at the left of a row of chips.
fn row_label(ui: &mut egui::Ui, words: &str) {
    ui.allocate_ui_with_layout(FAMILY_LABEL, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(FAMILY_LABEL);
        ui.add(
            egui::Label::new(
                egui::RichText::new(words)
                    .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL))
                    .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
            )
            .truncate(),
        );
    });
}

/// The pins, each with what it carries, to type.
fn describe(ui: &mut egui::Ui, pins: &[String], choice: &mut ConnectorChoice) {
    egui::ScrollArea::vertical().id_salt("ecad.connector.pins").max_height(TABLE_HEIGHT).show(ui, |ui| {
        for pin in pins {
            ui.horizontal(|ui| {
                ui.add_sized(PIN_NAME, egui::Label::new(egui::RichText::new(pin).color(ecad_widgets::color(ecad_widgets::SHELL.text))));
                let mut text = choice.descriptions.get(pin).cloned().unwrap_or_default();
                let name = tr!("connectors.builder.description_of_pin", pin = pin.clone());
                let id = format!("ecad.connector.pin.{pin}");
                let r = TextEntry::new(&mut text, &name)
                    .author_id(&id)
                    .placeholder(tr!("cables.editor.description"))
                    .char_limit(ecad_model::objects::devices::MAX_PIN_DESCRIPTION)
                    .width(ENTRY)
                    .show(ui);
                if r.changed() {
                    if text.trim().is_empty() {
                        choice.descriptions.remove(pin);
                    } else {
                        choice.descriptions.insert(pin.clone(), text);
                    }
                }
            });
        }
    });
}

/// The pieces to buy with each half, to tick: a saved type's own first, as they are bought.
fn pieces(ui: &mut egui::Ui, halves: Option<&str>, choice: &mut ConnectorChoice) {
    for half in Half::ALL {
        let (words, without) = match half {
            Half::Socket => (tr!("connectors.builder.socket_half"), ConnectorSide::Plug),
            Half::Plug => (tr!("connectors.builder.plug_half"), ConnectorSide::Socket),
        };
        if halves.is_some_and(|h| h.eq_ignore_ascii_case(without.word())) {
            continue;
        }
        ui.horizontal_top(|ui| {
            row_label(ui, words);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
                saved_pieces(ui, Some(*half), choice);
                let brought = |p: ConnectorPiece| choice.from.iter().flat_map(|f| &f.pieces).any(|x| x.half == Some(*half) && x.piece == Some(p));
                let others: Vec<ConnectorPiece> = ConnectorPiece::ALL.iter().copied().filter(|p| !brought(*p)).collect();
                for piece in &others {
                    let key = (*half, *piece);
                    let on = choice.parts.contains(&key);
                    if prim::Chip::new(crate::text::label(piece.name())).selected(on).show(ui).response.clicked() && !choice.parts.remove(&key) {
                        choice.parts.insert(key);
                    }
                }
            });
        });
    }
    if choice.from.as_ref().is_some_and(|f| f.pieces.iter().any(|p| p.half.is_none())) {
        ui.horizontal_top(|ui| {
            row_label(ui, tr!("connectors.builder.both_halves"));
            ui.horizontal_wrapped(|ui| saved_pieces(ui, None, choice));
        });
    }
    prim::read_value(ui, tr!("connectors.builder.pieces_go_under_parts"));
}

/// The pieces the saved type brings for `half`, ticked until they are left out.
fn saved_pieces(ui: &mut egui::Ui, half: Option<Half>, choice: &mut ConnectorChoice) {
    let brought: Vec<(usize, String)> =
        choice.from.iter().flat_map(|f| f.pieces.iter().enumerate()).filter(|(_, p)| p.half == half).map(|(i, p)| (i + 1, p.name.clone())).collect();
    for (n, name) in brought {
        let on = !choice.leave_out.contains(&n);
        if prim::Chip::new(crate::text::label(&name)).selected(on).show(ui).response.clicked() && !choice.leave_out.remove(&n) {
            choice.leave_out.insert(n);
        }
    }
}

/// The folded summary of the pieces ticked.
fn pieces_words(choice: &ConnectorChoice) -> String {
    let n = choice.parts.len() + choice.from.as_ref().map_or(0, |f| f.pieces.len().saturating_sub(choice.leave_out.len()));
    if n == 0 {
        return tr!("connectors.builder.none_ticked").into();
    }
    tr!("connectors.builder.n_ticked", n = n).to_string()
}

/// A section's folded summary: its answers, or what the open prompt offers.
fn summary(prompts: &[&str], answers: &BTreeMap<String, String>, open: bool) -> String {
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

/// A form keyword in the builder's words.
fn words(k: &str) -> String {
    match k {
        "Both" => tr!("shell.connector.plug_and_socket").into(),
        "Socket" => tr!("shell.connector.socket_only").into(),
        "Plug" => tr!("shell.connector.plug_only").into(),
        "Row" => tr!("shell.connector.all_pins_in_a_row_2").into(),
        "Pins" => tr!("shell.connector.pin_by_pin").into(),
        other => match families::read(other) {
            Ok(f) => crate::text::label(families::name(&f).unwrap_or(other)).to_string(),
            Err(_) => crate::text::label(other).to_string(),
        },
    }
}

/// A section's header: a fold mark, its title and its summary at the right.
fn header(ui: &mut egui::Ui, title: &str, summary: &str, open: bool) {
    ui.add_space(space::XS);
    let h = ecad_widgets::panel::section_header(ui, open, title, summary);
    h.widget_info(|| egui::WidgetInfo::selected(egui::Role::Heading, true, open, title));
    ui.add_space(space::XS);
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
        for p in ["Halves", "Type", TYPE_NAME, "Pins", "Pin names", NAME_LIST, "Draw"] {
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
        assert_eq!(summary(&["Type"], &a, false), "D-sub");
        assert_eq!(summary(&["Halves"], &a, true), "choose below");
        assert_eq!(summary(&["Draw"], &a, false), "next");
    }
}
