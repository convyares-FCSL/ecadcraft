//! The question before an enclosure is deleted: what goes with it and what stays, counted. **Delete** runs `deleteenclosure`, one
//! step to undo; **Cancel**, Esc and the cross change nothing. An enclosure that cannot be deleted says why in the question's place.
//!
//! The counts are those of the delete itself, planned when the question opens. Agents wait while it is open.

use ecad_electrical::panel::commands::{EnclosureDeleted, GoesWithEnclosure, plan_delete_enclosure};
use ecad_model::EnclosureId;
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::Kind;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, RichText};
use serde_json::json;

use crate::shell::app::App;
use crate::shell::ribbon::Greyed;

/// The dialog's stable id, and those of its buttons.
pub const DIALOG: &str = "ecad.delete_enclosure";
pub const DELETE: &str = "ecad.delete_enclosure.delete";
pub const CANCEL: &str = "ecad.delete_enclosure.cancel";

/// The question asked of one enclosure.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Question {
    code: String,
    title: String,
    /// What stays, what goes, and that it can be undone.
    lines: Vec<String>,
    /// Why it cannot be deleted.
    refused: Option<String>,
}

impl Question {
    fn of(code: String, plan: Result<EnclosureDeleted, ecad_electrical::CmdError>) -> Self {
        match plan {
            Ok(plan) => {
                let goes = plan.goes();
                let title = match goes.pages {
                    0 => tr!("panels.delete.ask", code = code.clone()),
                    n => tr!("panels.delete.ask_with_pages", n = n as u64, code = code.clone()),
                };
                Question { title, lines: lines(&goes), refused: None, code }
            }
            Err(why) => Question { title: tr!("panels.delete.ask", code = code.clone()), lines: Vec::new(), refused: Some(why.to_string()), code },
        }
    }
}

/// The question's sentences: the devices that stay, the things that go, the link to 3D, and the way back.
fn lines(goes: &GoesWithEnclosure) -> Vec<String> {
    let some = |n: usize| (n > 0).then_some(n as u64);
    let things: Vec<String> = [
        some(goes.rails).map(|n| tr!("panels.delete.n_rail", n = n)),
        some(goes.trunking).map(|n| tr!("panels.delete.n_trunking", n = n)),
        some(goes.cut_outs).map(|n| tr!("panels.delete.n_cut_out", n = n)),
        some(goes.fitted_plates).map(|n| tr!("panels.delete.n_fitted_plate", n = n)),
        some(goes.dimensions).map(|n| tr!("panels.delete.n_dimension", n = n)),
        some(goes.busbars).map(|n| tr!("panels.delete.n_busbar", n = n)),
        some(goes.backgrounds).map(|n| tr!("panels.delete.n_background", n = n)),
        some(goes.images).map(|n| tr!("panels.delete.n_image", n = n)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let named = match things.split_last() {
        None => None,
        Some((one, [])) => Some(one.clone()),
        Some((last, rest)) => Some(tr!("inspector.placing_view.rest_and_last", rest = rest.join(", "), last = last.clone())),
    };
    let count = goes.rails + goes.trunking + goes.cut_outs + goes.fitted_plates + goes.dimensions + goes.busbars + goes.backgrounds + goes.images;
    [
        some(goes.devices).map(|n| tr!("panels.delete.n_device_stays", n = n)),
        named.map(|things| if count == 1 { tr!("panels.delete.goes", things = things) } else { tr!("panels.delete.go", things = things) }),
        goes.in_3d.then(|| tr!("panels.delete.link_goes").to_string()),
        Some(tr!("panels.delete.undo").to_string()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl App {
    /// The enclosure a Delete means: the one picked in Panels \u{25b8} Panels, else that of the layout page shown.
    pub(crate) fn enclosure_meant(&mut self) -> Option<EnclosureId> {
        if self.panels_shown() {
            return self.panels_picked().map(|(e, _)| e);
        }
        let page = self.panel.active?;
        self.read_doc(|doc| doc.pages().get(&page).and_then(|p| p.kind.enclosure())).flatten()
    }

    /// Whether there is an enclosure to delete and the project can be changed, and why not.
    pub(crate) fn can_delete_enclosure(&mut self) -> Result<(), Greyed> {
        if !self.writable() {
            return Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY)));
        }
        match self.enclosure_meant() {
            Some(_) => Ok(()),
            None => Err(Greyed::from(tr!("panels.three_d.pick_a_location_with_an_enclosure"))),
        }
    }

    /// Ask whether to delete enclosure `e`, with what goes and what stays.
    pub(crate) fn ask_delete_enclosure(&mut self, e: EnclosureId) {
        let Some(active) = self.panel.active else { return };
        self.shell.panels.delete = self
            .read_doc(|doc| {
                let code = ecad_electrical::panel::checks::code(doc, doc.enclosures().get(&e)?);
                let plan = plan_delete_enclosure(doc, &code, active);
                Some(Question::of(code, plan))
            })
            .flatten();
    }

    /// The question, while it is open.
    pub(crate) fn delete_enclosure_window(&mut self, ctx: &egui::Context) {
        let Some(q) = &self.shell.panels.delete else { return };
        let s = ecad_widgets::SHELL;
        let shown = Dialog::new(egui::Id::unique(DIALOG), &q.title, DIALOG).show(
            ctx,
            |ui| {
                ui.spacing_mut().item_spacing.y = space::S;
                let line = |ui: &mut egui::Ui, words: &str, ink| {
                    let font = crate::shell::bar::font(ui, ui_type::BODY);
                    ui.add(egui::Label::new(RichText::new(words).font(font).color(ecad_widgets::color(ink))).wrap());
                };
                for l in &q.lines {
                    line(ui, l, s.text);
                }
                if let Some(why) = &q.refused {
                    ecad_widgets::live::announce_new(ui.ctx(), DIALOG, why);
                    line(ui, why, s.error);
                }
            },
            |ui| {
                // Laid right to left: the answer first.
                let delete = action(ui, tr!("commands.actions.delete"), Kind::Danger, DELETE, q.refused.as_deref()).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (delete, cancel)
            },
        );
        match shown.footer {
            (true, _) => {
                let ran = self.run_value("deleteenclosure", json!({"location": q.code.clone()}));
                match (ran, &mut self.shell.panels.delete) {
                    (Err(why), Some(q)) => q.refused = Some(why.to_string()),
                    _ => self.shell.panels.delete = None,
                }
            }
            (_, true) => self.shell.panels.delete = None,
            _ if shown.closed => self.shell.panels.delete = None,
            _ => {}
        }
    }
}
