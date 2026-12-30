//! Add slots to the project: the question which slots get a page, asked by **Add to project** of a slot wherever it stands.
//!
//! The slots offered are those of the node of the slot asked for. Of each choice only the slots with something left to draw get
//! pages, all in one step (`plcpage`), and the first page made is shown.
//!
//! Update map: none. The slots and the folders are read when the question opens; a commit while it is open does not reach it, and
//! a slot drawn meanwhile is refused by the command.

use ecad_electrical::plc::commands::page as rules;
use ecad_electrical::plc::overview;
use ecad_engine::plc::commands::page::{Plcpage, PlcpageParams};
use ecad_model::document::book::{self, Book};
use ecad_model::{DeviceId, FolderId};
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Radio, Tone};
use eframe::egui;

use crate::shell::ListsView;
use crate::shell::app::App;

/// The question's window id and stable id (its author id).
pub const DIALOG_ID: &str = "ecad.plc.addslots.dialog";
/// Stable ids (author ids) of its choices, its field and its buttons.
pub const THIS: &str = "ecad.plc.addslots.this";
pub const PICKED: &str = "ecad.plc.addslots.picked";
pub const MISSING: &str = "ecad.plc.addslots.missing";
pub const ALL: &str = "ecad.plc.addslots.all";
pub const FOLDER: &str = "ecad.plc.addslots.folder";
pub const ADD: &str = "ecad.plc.addslots.add";
pub const CANCEL: &str = "ecad.plc.addslots.cancel";

const FIELD_WIDTH: f32 = 220.0;
/// Where the numbers of the choices start.
const NUMBERS_AT: f32 = 180.0;

/// One choice of slots.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Choice {
    /// Those with something left to draw, in the node's order.
    pub slots: Vec<DeviceId>,
    /// How many it is in all.
    pub of: usize,
    /// The tags of `slots`, for its hover.
    pub tags: String,
}

impl Choice {
    /// `4 slots, 2 with nothing left to draw`.
    fn words(&self) -> String {
        let slots = tr!("plc.add_slots.n_slots", n = self.of as u64);
        match self.of - self.slots.len() {
            0 => slots,
            n => tr!("plc.add_slots.n_with_nothing_left", slots = slots, n = n as u64),
        }
    }
}

/// The question's state.
#[derive(Debug, Clone, PartialEq)]
pub struct AddSlots {
    /// The slot it was asked for, by its tag.
    pub tag: String,
    /// This slot, the picked, those with no page and all of the node.
    pub choices: [Choice; 4],
    pub choice: usize,
    /// The project's folders, by path.
    pub folders: Vec<(FolderId, String)>,
    /// 0: no folder; 1..=n: the folders. `usual` is where the pages go unless the person says otherwise.
    pub place: usize,
    usual: usize,
    pub error: Option<String>,
    pub read_only: bool,
}

/// What the question asks the app to do.
enum Out {
    Add,
    Cancel,
}

impl AddSlots {
    /// What adds the slots chosen.
    fn params(&self) -> Option<PlcpageParams> {
        let (first, with) = self.choices.get(self.choice)?.slots.split_first()?;
        let folder = self.place.checked_sub(1).and_then(|i| self.folders.get(i)).map(|(f, _)| *f);
        Some(PlcpageParams {
            slot: first.hex(),
            with: with.iter().map(|c| c.hex()).collect(),
            folder: (self.place != self.usual).then_some(folder),
            ..PlcpageParams::default()
        })
    }

    fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let blocked = if self.read_only {
            Some(crate::text::label(crate::commands::actions::READ_ONLY))
        } else if self.params().is_none() {
            Some(tr!("plc.add_slots.nothing_left"))
        } else {
            None
        };
        let shown = Dialog::new(egui::Id::unique(DIALOG_ID), tr!("plc.add_slots.title"), DIALOG_ID).small().show(
            ctx,
            |ui| self.body(ui),
            |ui| {
                let add = action(ui, tr!("plc.slot_editor.add"), Kind::Primary, ADD, blocked).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (add, cancel)
            },
        );
        match shown.footer {
            (true, _) => Some(Out::Add),
            (_, true) => Some(Out::Cancel),
            _ => shown.closed.then_some(Out::Cancel),
        }
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        let names = [
            (THIS, tr!("plc.add_slots.this")),
            (PICKED, tr!("plc.add_slots.picked")),
            (MISSING, tr!("plc.add_slots.missing")),
            (ALL, tr!("plc.add_slots.all")),
        ];
        for (i, ((id, name), choice)) in names.into_iter().zip(&self.choices).enumerate() {
            let words = if i == 0 && !choice.slots.is_empty() { self.tag.clone() } else { choice.words() };
            ui.horizontal(|ui| {
                let left = ui.cursor().left();
                let radio = ui.add_enabled_ui(!choice.slots.is_empty(), |ui| Radio::new(self.choice == i, name).show(ui)).inner;
                prim::author_id(&radio, id);
                if radio.on_disabled_hover_text(tr!("plc.add_slots.none_there")).clicked() {
                    self.choice = i;
                }
                ui.add_space((left + NUMBERS_AT - ui.cursor().left()).max(0.0));
                let said = prim::body(ui, &words, true);
                if !choice.tags.is_empty() {
                    said.on_hover_text(&choice.tags);
                }
            });
        }
        ui.add_space(ecad_widgets::tokens::space::S);
        let places: Vec<&str> = std::iter::once(tr!("pages.add_page.no_folder")).chain(self.folders.iter().map(|(_, p)| p.as_str())).collect();
        prim::property_row(ui, tr!("devices.renumber_dialog.folder"), |ui| {
            Select::new(&mut self.place, &places, tr!("devices.renumber_dialog.folder")).author_id(FOLDER).width(FIELD_WIDTH).show(ui);
        });
        prim::note(ui, tr!("plc.add_slots.then"), Tone::Neutral);
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
    }
}

impl App {
    /// Ask which slots go on pages: `slot`, those picked with it, those of its node with no page, or all of the node.
    pub(crate) fn ask_add_slots(&mut self, slot: DeviceId) {
        let picked: Vec<DeviceId> = match self.table_shown() {
            Some(ListsView::Plc) => self.dialogs.reports.as_ref().map(|r| r.io.picked_slots()).unwrap_or_default(),
            Some(ListsView::Devices) => self.panel.devices.table.selection.keys().iter().copied().collect(),
            _ => Vec::new(),
        };
        let picked = if picked.contains(&slot) { picked } else { vec![slot] };
        let read_only = !self.project_writable();
        let Some(p) = self.project.clone() else { return };
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let plc = p.derived().plc(doc);
            let of = plc.slots.get(&slot)?;
            let chip = match of.node {
                ecad_electrical::plc::node::NodeRef::Node(r) => overview::Chip::Node(r, String::new()),
                _ => overview::Chip::NoNode(0),
            };
            let all = overview::chip_slots(plc, &chip);
            let missing: Vec<DeviceId> = all.iter().copied().filter(|c| plc.slots.get(c).is_some_and(|s| !overview::is_drawn(doc, s))).collect();
            // In the node's order, then those of other nodes.
            let mut picks: Vec<DeviceId> = all.iter().copied().filter(|c| picked.contains(c)).collect();
            picks.extend(picked.iter().copied().filter(|c| !all.contains(c) && plc.slots.contains_key(c)));
            let left = |of: Vec<DeviceId>| {
                let n = of.len();
                let slots: Vec<DeviceId> = of.into_iter().filter(|c| rules::left_of(doc, *c).is_some()).collect();
                let tags: Vec<&str> = slots.iter().filter_map(|c| plc.slots.get(c)).map(|s| s.tag.as_str()).collect();
                Choice { of: n, tags: tags.join(", "), slots }
            };
            let choices = [left(vec![slot]), left(picks), left(missing), left(all)];
            let folders = ecad_electrical::pages::page_types::folder_paths(doc);
            let before = rules::after_page(doc, Book::of(doc), slot, None).ok().flatten();
            let folder = before.and_then(|b| book::folder_of(doc, b));
            let usual = folder.and_then(|f| folders.iter().position(|(x, _)| *x == f)).map_or(0, |i| i + 1);
            let several = choices.get(1).is_some_and(|c| c.of > 1 && !c.slots.is_empty());
            let choice = if several { 1 } else { choices.iter().position(|c| !c.slots.is_empty()).unwrap_or(0) };
            Some(AddSlots { tag: of.tag.clone(), choices, choice, folders, place: usual, usual, error: None, read_only })
        });
        self.dialogs.add_slots = read.ok().flatten();
    }

    /// The question each frame, and what its buttons do.
    pub(crate) fn add_slots_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.dialogs.add_slots.as_mut() else { return };
        let Some(out) = d.show(ctx) else { return };
        let params = d.params();
        match (out, params) {
            (Out::Add, Some(params)) => match self.call::<Plcpage>(params) {
                Ok(made) => {
                    self.dialogs.add_slots = None;
                    self.plc_action(crate::workspace::ListAction::GoToSlot(made.page, Some(made.slot)));
                    self.leave_list();
                }
                Err(e) => {
                    if let Some(d) = self.dialogs.add_slots.as_mut() {
                        d.error = Some(e.to_string());
                    }
                }
            },
            _ => self.dialogs.add_slots = None,
        }
    }
}
