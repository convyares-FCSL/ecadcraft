//! Cable Slash's lines in the tool card once a new cable is drawn: its name, its cable type, its length, and its cores with
//! the wire each takes. The page shows the cable with these answers before Enter.
//!
//! The choices are the tool's ([`ecad_engine::cables::next::Choice`], a session default of the project). Whether it asks at
//! all is the person's own setting ([`crate::shell::state::ShellState::ask_cable`]), here and in Settings.
//!
//! Update map: what the lines say is read from the project when its change count or the choice moved.

use ecad_electrical::cables::asked::Wrong;
use ecad_engine::cables::next::{Choice, CoreRow, TypeChosen};
use ecad_model::StyleRef;
use ecad_text_macros::tr;
use ecad_widgets::control::{Decor, Select, TextEntry, read_text, row, switch_row};
use ecad_widgets::paging;
use ecad_widgets::pick::{PickItem, PickSelect};
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};

use crate::shell::app::App;

/// The stable ids of the lines; a core's wire and colour end in the core's place in the table.
pub const TAG: &str = "ecad.cable.card.tag";
pub const TYPE: &str = "ecad.cable.card.type";
pub const NEW_TYPE: &str = "ecad.cable.card.newtype";
pub const LENGTH: &str = "ecad.cable.card.length";
pub const WIRE: &str = "ecad.cable.card.wire";
pub const COLOUR: &str = "ecad.cable.card.colour";
pub const DONT_ASK: &str = "ecad.cable.card.dontask";
/// Where what cannot be so is said, beside each box; and why the cable was not made.
pub const WRONG: &str = "ecad.cable.card.wrong";
/// The cores shown before the table goes on to another page, or scrolls.
const ROWS: usize = 6;
/// The columns of the core and of its colour, and the box of the length.
const CORE_W: f32 = 64.0;
const COLOUR_W: f32 = 116.0;
const LENGTH_W: f32 = 120.0;

/// What the lines say of the project, and what it was read from.
#[derive(Debug, Clone)]
pub(crate) struct Read {
    at: (u64, Choice),
    types: Vec<(StyleRef, String)>,
    rows: Vec<CoreRow>,
    wrong: Wrong,
}

impl Read {
    fn of(p: &ecad_engine::Project, at: (u64, Choice)) -> Read {
        let doc = p.ledger.document();
        let types = ecad_model::registry::styles::rows(doc, &ecad_electrical::styles::cable::CATALOGUE);
        let types = types.into_iter().map(|r| (r.id, r.name)).collect();
        Read { types, rows: at.1.rows(doc), wrong: at.1.wrong(doc), at }
    }
}

impl App {
    /// Whether a cable is drawn and asks what it is.
    pub(crate) fn cable_asks(&mut self) -> bool {
        self.slash_running() && self.cad.session.current_prompt().is_some_and(|p| !p.accept.point && !p.keywords.iter().any(|k| k == "New"))
    }

    fn cable_choice<R>(&mut self, f: impl FnOnce(&mut ecad_engine::Project) -> R) -> Option<R> {
        self.project.clone()?.configure(&mut self.cad.session, f).ok()
    }

    /// The lines.
    pub(crate) fn cable_lines(&mut self, ui: &mut egui::Ui) {
        let kept = self.shell.tools.cable_read.take();
        let read = self.cable_choice(|p| {
            let at = (p.change_count(), p.defaults.cable.clone());
            kept.filter(|k| k.at == at).unwrap_or_else(|| Read::of(p, at))
        });
        let Some(read) = read else { return };
        let was = &read.at.1;
        let mut choice = was.clone();
        let name = tr!("library.images.name");
        self.text_line(ui, name, &mut choice.tag, TextEntry::new, TAG, None);
        beside(ui, read.wrong.tag.as_deref());
        type_line(ui, &read, &mut choice);
        if let TypeChosen::New(name) = choice.cable_type().clone() {
            let mut typed = name.clone();
            self.text_line(
                ui,
                tr!("cables.editor.new_type_name"),
                &mut typed,
                |t, n| TextEntry::new(t, n).placeholder("H07RN-F 4G1.5"),
                NEW_TYPE,
                None,
            );
            if typed != name {
                choice.choose_type(TypeChosen::New(typed));
            }
        }
        beside(ui, read.wrong.cable_type.as_deref());
        self.text_line(ui, tr!("cables.editor.length"), &mut choice.length, |t, n| TextEntry::new(t, n).number("m"), LENGTH, Some(LENGTH_W));
        beside(ui, read.wrong.length.as_deref());
        ui.add_space(space::S);
        cores(ui, &read, &mut choice);
        ui.add_space(space::S);
        let mut quiet = !self.shell.state.ask_cable;
        let r = switch_row(ui, &mut quiet, tr!("shell.cable_card.dont_ask_again"), true).on_hover_text(tr!("shell.cable_card.dont_ask_again_how"));
        prim::author_id(&r, DONT_ASK);
        self.shell.state.ask_cable = !quiet;
        beside(ui, choice.refused.as_deref());
        if choice != *was {
            if choice.refused == was.refused {
                choice.refused = None;
            }
            self.cable_choice(|p| p.defaults.cable = choice);
            ui.ctx().request_repaint();
        }
        self.shell.tools.cable_read = Some(read);
    }

    /// A line with a box to type in.
    fn text_line<'a>(
        &mut self, ui: &mut egui::Ui, label: &'a str, text: &'a mut String, entry: impl FnOnce(&'a mut String, &'a str) -> TextEntry<'a>,
        id: &'a str, width: Option<f32>,
    ) {
        row(ui, label, |ui| {
            let r = entry(text, label).author_id(id).width(width.unwrap_or(ui.available_width())).show(ui);
            self.gives_the_keyboard_back(ui, &r);
        });
    }
}

/// What cannot be so, under the box it is typed in.
fn beside(ui: &mut egui::Ui, why: Option<&str>) {
    if let Some(why) = why {
        row(ui, "", |ui| prim::author_id(&prim::note(ui, crate::text::label(why), Tone::Error), WRONG));
    }
}

/// The cable types: none, the project's, and a new one by its name.
fn type_line(ui: &mut egui::Ui, read: &Read, choice: &mut Choice) {
    let label = tr!("cables.editor.cable_type");
    let mut words = vec![tr!("cables.editor.none")];
    words.extend(read.types.iter().map(|(_, n)| n.as_str()));
    words.push(tr!("cables.editor.new_type"));
    let new = words.len() - 1;
    let was = match choice.cable_type() {
        TypeChosen::None => 0,
        TypeChosen::Of(id) => read.types.iter().position(|(t, _)| t == id).map_or(0, |i| i + 1),
        TypeChosen::New(_) => new,
    };
    let mut at = was;
    row(ui, label, |ui| Select::new(&mut at, &words, label).author_id(TYPE).width(ui.available_width()).show(ui));
    if at == was {
        return;
    }
    choice.choose_type(match at.checked_sub(1).map(|i| read.types.get(i)) {
        None => TypeChosen::None,
        Some(Some((id, _))) => TypeChosen::Of(id.clone()),
        Some(None) => TypeChosen::New(String::new()),
    });
}

/// The cores: each with its colour and the wire it takes, which can be another of those crossed.
fn cores(ui: &mut egui::Ui, read: &Read, choice: &mut Choice) {
    let cell = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.allocate_ui_with_layout(vec2(width, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(width);
            add(ui);
        });
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (words, width) in [(tr!("cables.list.core"), CORE_W), (tr!("cables.list.colour"), COLOUR_W), (tr!("cables.list.wire"), CORE_W)] {
            cell(ui, width, &mut |ui| {
                prim::body(ui, words, true);
            });
        }
    });
    let mut refused = None;
    let wires: Vec<&str> = read.at.1.wires.iter().map(String::as_str).collect();
    // The list keeps the height of its page bar, also with one page.
    let bar = if paging::LongLists::shown(ui.ctx()) == paging::LongLists::Pages { size::ROW_TABLE + 1.0 } else { 0.0 };
    ui.scope(|ui| {
        ui.set_max_height(read.rows.len().min(ROWS) as f32 * size::CONTROL + bar);
        ui.spacing_mut().item_spacing.y = 0.0;
        paging::list(ui, egui::Id::unique(WIRE), read.rows.len(), size::CONTROL, None, |ui, i| {
            let Some(r) = read.rows.get(i) else { return };
            let dash = crate::reports::report::DASH;
            let core = r.core.as_ref().map_or(dash, |c| c.label.as_str());
            let colour = r.core.as_ref().and_then(|c| c.colour.as_deref());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                cell(ui, CORE_W, &mut |ui| {
                    prim::body(ui, core, false);
                });
                cell(ui, COLOUR_W, &mut |ui| {
                    ui.set_max_width(COLOUR_W - space::M);
                    // A line past the type's cores has no core to give a colour.
                    if r.core.is_none() {
                        read_text(ui, dash, Decor::default(), dash);
                        return;
                    }
                    let (now, label) = (colour.unwrap_or_default(), tr!("wires.colour.core_n", n = core.to_string()));
                    let given = PickItem { text: tr!("wires.colour.as_the_type").into(), ..PickItem::default() };
                    let held = if choice.has_colour(i) { now } else { "" };
                    let offers = crate::wires::colour::list(Some(given), None, held.to_string());
                    let pick = PickSelect::new(&offers, held, if now.is_empty() { dash } else { now }, &label);
                    let id = format!("{COLOUR}.{i}");
                    let pick = pick.author_id(&id).swatch(crate::wires::colour::swatch(now)).width(COLOUR_W - space::M);
                    if let Some(to) = pick.show(ui).picked.map(crate::wires::colour::code) {
                        match to.as_str() {
                            "" => choice.colour(i, None),
                            to => match ecad_electrical::wires::by_hand::colours(to) {
                                Ok(c) => choice.colour(i, Some(c)),
                                Err(e) => refused = Some(e.to_string()),
                            },
                        }
                    }
                });
                let id = format!("{WIRE}.{i}");
                match (&r.core, r.wire.and_then(|w| wires.get(w))) {
                    (None, wire) => {
                        let words = wire.copied().unwrap_or(dash);
                        prim::author_id(&read_text(ui, words, Decor::default(), words), &id);
                    }
                    (Some(_), _) => {
                        let was = r.wire.unwrap_or(usize::MAX);
                        let mut at = was;
                        let label = tr!("shell.cable_card.wire_of_core", core = core.to_string());
                        let pick = Select::new(&mut at, &wires, &label).author_id(&id).placeholder(tr!("cables.list.spare"));
                        pick.width(ui.available_width()).show(ui);
                        if at != was {
                            choice.give(i, at);
                        }
                    }
                }
            });
        });
    });
    // What cannot be a colour is said where a refused cable is.
    if refused.is_some() {
        choice.refused = refused;
    }
}
