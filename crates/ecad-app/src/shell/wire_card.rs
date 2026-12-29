//! Wire's lines in the tool card: the potential of new wires, and their type, colour and size by hand ([`super::wire_given`]).
//!
//! The choices are the tool's, session defaults of the project, so the wire under the pointer follows them at once.
//!
//! Update map: what the lines say is read from the project when its change count or a choice moved.

use ecad_electrical::wires::by_hand::ByHand;
use ecad_electrical::wires::multi::takes::{Pick, Takes};
use ecad_text_macros::tr;
use eframe::egui;

use crate::shell::app::App;
use crate::shell::wire_given::{Table, Wire, name_wrong};

/// The command whose choices these are.
pub(crate) const TOOL: &str = "wire";
/// The options of its prompt that its lines answer.
pub(crate) const OWN: &[&str] = &["Potential", "Wire type"];

/// What the lines say of the project, and what it was read from.
#[derive(Debug, Clone)]
pub(crate) struct Read {
    at: (u64, Option<String>, ByHand, bool),
    pick: Option<Pick>,
    table: Table,
    wire: Wire,
    wrong: Option<String>,
}

impl Read {
    fn of(p: &ecad_engine::Project, at: (u64, Option<String>, ByHand, bool)) -> Read {
        let doc = p.ledger.document();
        let row = at.1.as_ref().and_then(|n| doc.settings().wiring.potential(n)).map(|r| r.id);
        let pick = match (&at.1, row) {
            (name, _) if at.3 => Some(Pick::New(name.clone().unwrap_or_default())),
            (Some(_), Some(id)) => Some(Pick::Of(id)),
            (Some(name), None) => Some(Pick::New(name.clone())),
            (None, _) => None,
        };
        let takes = match (&at.1, row) {
            (_, Some(id)) => Takes::Is(id),
            (Some(name), None) => Takes::New(name.clone()),
            (None, _) => Takes::Without,
        };
        Read { table: Table::of(doc), wire: Wire::of(doc, "", None, takes, &at.2), wrong: name_wrong(doc, pick.as_ref()), pick, at }
    }
}

impl App {
    /// Whether Wire runs.
    pub(crate) fn wire_running(&self) -> bool {
        self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case(TOOL))
    }

    /// The lines.
    pub(crate) fn wire_lines(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.project.clone() else { return };
        let (kept, adding) = (self.shell.tools.wire_read.take(), self.shell.tools.wire_adding);
        let read = project.configure(&mut self.cad.session, |p| {
            let at = (p.change_count(), p.defaults.wire_potential.clone(), p.defaults.wire_by_hand.clone(), adding);
            kept.filter(|k| k.at == at).unwrap_or_else(|| Read::of(p, at))
        });
        let Ok(read) = read else { return };
        let label = tr!("wires.detail.potential");
        let picked = self.potential_line(ui, label, tr!("properties.auto"), &read.table, &read.wire, read.pick.as_ref(), read.wrong.as_deref());
        let mut by_hand = read.at.2.clone();
        let changed = self.by_hand_lines(ui, &read.table, std::slice::from_ref(&read.wire), &mut by_hand);
        if picked.is_some() || changed {
            self.shell.tools.wire_adding = match &picked {
                Some(p) => matches!(p, Pick::New(_)),
                None => adding,
            };
            let _ = project.configure(&mut self.cad.session, |p| {
                p.defaults.wire_by_hand = by_hand;
                let name = |id| p.ledger.document().settings().wiring.potential_name(id);
                match picked {
                    Some(Pick::Without) => p.defaults.wire_potential = None,
                    Some(Pick::Of(id)) => p.defaults.wire_potential = Some(name(id)),
                    Some(Pick::New(n)) => p.defaults.wire_potential = Some(n.trim().to_string()).filter(|n| !n.is_empty()),
                    None => {}
                }
            });
            ui.ctx().request_repaint();
        }
        self.shell.tools.wire_read = Some(read);
    }
}
