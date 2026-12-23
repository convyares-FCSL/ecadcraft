//! Terminals ▸ Strips' ribbon: the strip and the position picked in the tables, edited in place. The commands decide
//! ([`ecad_electrical::terminal_strips::commands::edit`]); a refusal shows under the picked row's number.

use ecad_electrical::terminal_strips::commands::accessories::{Accessory, AccessoryParams, WordsParam};
use ecad_electrical::terminal_strips::commands::edit::{PositionEdit, Stripnew, StripnewParams, Stripposition, StrippositionParams};
use ecad_model::DeviceId;
use ecad_text_macros::tr;

use super::plan::{BlockKey, POSITION, PlanRow};
use crate::commands::ribbon::TerminalsRun;
use crate::shell::ribbon::Greyed;

/// The plan row picked: a position, or an accessory in a gap.
enum Picked {
    Position(String),
    Accessory { gap: String, acc: ecad_electrical::terminal_strips::accessories::Acc },
}

impl crate::shell::app::App {
    /// The strip the terminal manager shows, and the row picked in it.
    fn picked_position(&self) -> Option<(DeviceId, Option<(BlockKey, Picked)>)> {
        let r = self.dialogs.reports.as_ref()?;
        let strip = r.strip_list.selected()?;
        let row = r.connection_points.table.selection.cursor().filter(|k| k.0 == strip).and_then(|k| {
            let picked = match r.connection_points.source.row(k)? {
                PlanRow::Block { row, .. } => Picked::Position(row.label.clone()),
                PlanRow::Gap { gap, acc, .. } => Picked::Accessory { gap: gap.clone(), acc: *acc },
            };
            Some((k, picked))
        });
        Some((strip, row))
    }

    /// Whether a Terminals ribbon button can run now, and why not.
    pub(crate) fn terminals_run_enabled(&mut self, run: TerminalsRun) -> Result<(), Greyed> {
        let no = |why: &str| Err(Greyed::from(why.to_string()));
        if !self.project_open() || self.dialogs.reports.is_none() {
            return no(tr!("shell.ribbon.open_a_project"));
        }
        if !self.writable() {
            return no(crate::text::label(crate::commands::actions::READ_ONLY));
        }
        match (run, self.picked_position()) {
            (TerminalsRun::New, _) | (TerminalsRun::Renumber | TerminalsRun::Insert, Some(_)) => Ok(()),
            (_, None) => no(tr!("terminal_strips.edit.no_strip_yet")),
            (TerminalsRun::Delete, Some((_, Some(_)))) => Ok(()),
            (TerminalsRun::MoveUp | TerminalsRun::MoveDown, Some((_, Some((_, Picked::Position(_)))))) => Ok(()),
            (TerminalsRun::Delete | TerminalsRun::MoveUp | TerminalsRun::MoveDown, Some(_)) => no(tr!("terminal_strips.edit.pick_a_terminal_first")),
        }
    }

    /// Run a Terminals ribbon button.
    pub(crate) fn terminals_run(&mut self, run: TerminalsRun) {
        if run == TerminalsRun::New {
            if let Ok(made) = self.call::<Stripnew>(StripnewParams::default()) {
                self.show_plan(Some(made.strip));
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.strips_focus = true;
                }
            }
            return;
        }
        let Some((strip, picked)) = self.picked_position() else { return };
        let edit = match run {
            TerminalsRun::New => return,
            TerminalsRun::Renumber => return self.open_renumber_strip(strip),
            TerminalsRun::Insert => PositionEdit::Insert,
            TerminalsRun::Delete => PositionEdit::Delete,
            TerminalsRun::MoveUp => PositionEdit::Up,
            TerminalsRun::MoveDown => PositionEdit::Down,
        };
        let at = match &picked {
            // An accessory is deleted from its gap; a position goes in after the terminal the gap follows.
            Some((_, Picked::Accessory { gap, acc })) if edit == PositionEdit::Delete => {
                let done = self.call::<Accessory>(AccessoryParams {
                    strip: Some(strip),
                    at: Some(WordsParam::Text(gap.clone())),
                    remove: Some(Some(WordsParam::Text(acc.key().to_string()))),
                    ..AccessoryParams::default()
                });
                self.position_edited(picked.map(|(k, _)| k), done.err().map(|e| e.to_string()));
                return;
            }
            Some((_, Picked::Accessory { gap, .. })) if gap != "start" && gap != "end" => Some(gap.clone()),
            Some((_, Picked::Position(l))) => Some(l.clone()),
            _ => None,
        };
        match self.call::<Stripposition>(StrippositionParams { strip, edit, at, ty: None }) {
            Ok(done) => {
                if let (Some(r), Some(l)) = (self.dialogs.reports.as_mut(), done.position) {
                    r.connection_points.pick = Some((strip, l));
                }
            }
            Err(e) => self.position_edited(picked.map(|(k, _)| k), Some(e.to_string())),
        }
    }

    /// Show a refused edit under the number of the row it was for.
    fn position_edited(&mut self, row: Option<BlockKey>, refusal: Option<String>) {
        if let (Some(r), Some(k), Some(msg)) = (self.dialogs.reports.as_mut(), row, refusal) {
            r.connection_points.table.refuse(k, POSITION, msg);
        }
    }
}
