//! Terminals ▸ Strips' ribbon: the strip and the position picked in the tables, edited in place. The commands decide
//! ([`ecad_electrical::terminal_strips::commands::edit`]); a refusal shows under the picked row's number.

use std::collections::BTreeMap;

use eframe::egui;

use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::terminal_strips::commands::accessories::{Accessory, AccessoryParams, JumperBarParam, JumperParams, Jumperbar, WordsParam};
use ecad_electrical::terminal_strips::commands::cells::copied;
use ecad_electrical::terminal_strips::commands::edit::{PositionEdit, Stripnew, StripnewParams, Stripposition, StrippositionParams};
use ecad_electrical::terminal_strips::strip_model::OpenLine;
use ecad_electrical::terminal_strips::terminal_blocks::jumper_bar_text;
use ecad_model::DeviceId;
use ecad_text_macros::tr;

use super::plan::{BlockKey, POSITION, PlanRow};
use crate::commands::ribbon::TerminalsRun;
use crate::reports::panel::{accessory_menu, accessory_menu_at};
use crate::shell::Workspace;
use crate::shell::ribbon::Greyed;
use crate::shell::state::Tab;
use ecad_electrical::terminal_strips::commands::levels::{Toposition, TopositionParams};
use ecad_electrical::terminal_strips::commands::levels_apart::{Todevice, TodeviceParams};
use ecad_electrical::terminal_strips::commands::paste::{Strippaste, StrippasteParams};
use ecad_electrical::terminal_strips::rule::{Placebyrule, PlacebyruleParams};

/// The plan row picked: a position, or an accessory in a gap.
enum Picked {
    Position(String),
    Accessory { gap: String, acc: ecad_electrical::terminal_strips::accessories::Acc },
}

/// Terminals copied: the cells the clipboard has, and the rows `strippaste` makes them again from.
#[derive(Debug)]
pub struct Copied {
    cells: String,
    rows: String,
}

/// What a picked row of the strip's table is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TerminalRow {
    Terminal,
    Accessory,
}

/// The list of fuse terminals Make strip position opens: a row's height, the most rows before it pages, and its width.
const FUSE_ROW_H: f32 = 28.0;
const FUSE_ROWS: usize = 12;
const FUSE_LIST_W: f32 = 200.0;

impl crate::shell::app::App {
    /// The strip the terminal manager shows, and the row picked in it.
    fn picked_position(&self) -> Option<(DeviceId, Option<(BlockKey, Picked)>)> {
        let r = self.dialogs.reports.as_ref()?;
        let strip = r.strip_list.selected()?;
        let row = r.connection_points.table.selection.cursor().filter(|k| k.0 == strip).and_then(|k| {
            let picked = match r.connection_points.source.row(k)? {
                PlanRow::Block { row, .. } => Picked::Position(row.label.clone()),
                PlanRow::Gap { gap, acc, .. } => Picked::Accessory { gap: gap.clone(), acc: acc.clone() },
            };
            Some((k, picked))
        });
        Some((strip, row))
    }

    /// The levels of strip `strip` picked among the rows shown.
    fn picked_blocks(&self, strip: DeviceId) -> Vec<&PlanRow> {
        let Some(v) = self.dialogs.reports.as_ref().map(|r| &r.connection_points) else { return Vec::new() };
        let shown = v.table.view.visible_keys();
        let picked = shown.into_iter().filter(|k| k.0 == strip && v.table.selection.contains(*k));
        picked.filter_map(|k| v.source.row(k)).filter(|r| matches!(r, PlanRow::Block { .. })).collect()
    }

    /// The picked terminals as jumper bar text: exactly those, each on its level.
    fn picked_positions(&self, strip: DeviceId) -> String {
        let mut order: Vec<String> = Vec::new();
        for (_, r) in self.dialogs.reports.iter().flat_map(|r| r.connection_points.source.strip_rows(strip)) {
            if let PlanRow::Block { row, .. } = r
                && order.last() != Some(&row.label)
            {
                order.push(row.label.clone());
            }
        }
        let mut levels: BTreeMap<u32, Vec<&String>> = BTreeMap::new();
        for r in self.picked_blocks(strip) {
            if let PlanRow::Block { row, .. } = r {
                levels.entry(row.level).or_default().push(&row.label);
            }
        }
        let runs: Vec<String> = levels.iter().map(|(n, labels)| jumper_bar_text(labels, &order, *n, None)).collect();
        runs.join(", ")
    }

    /// The jumper bar Unlink takes off: the one on exactly the terminals picked, else the only one on all of them.
    fn picked_bar(&self, strip: DeviceId) -> Result<u32, &'static str> {
        let picked = self.picked_blocks(strip);
        let on = |r: &PlanRow, n: u32| matches!(r, PlanRow::Block { bars, .. } if bars.iter().any(|b| b.n == n));
        let Some(PlanRow::Block { bars, .. }) = picked.first() else { return Err(tr!("terminal_strips.edit.pick_a_terminal_first")) };
        let common: Vec<u32> = bars.iter().map(|b| b.n).filter(|n| picked.iter().all(|r| on(r, *n))).collect();
        let size = |n: u32| self.dialogs.reports.iter().flat_map(|r| r.connection_points.source.strip_rows(strip)).filter(|(_, r)| on(r, n)).count();
        match common.as_slice() {
            [] => Err(tr!("terminal_strips.edit.no_jumper_bar_here")),
            [one] => Ok(*one),
            many => many.iter().copied().find(|n| size(*n) == picked.len()).ok_or(tr!("terminal_strips.edit.several_jumper_bars_here")),
        }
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
            (TerminalsRun::Accessory | TerminalsRun::ToPosition | TerminalsRun::PlaceByRule | TerminalsRun::Paste, Some(_)) => Ok(()),
            (TerminalsRun::JumperBar, Some((strip, _))) if self.picked_blocks(strip).len() < 2 => no(tr!("terminal_strips.edit.pick_two_to_join")),
            (TerminalsRun::JumperBar, Some(_)) => Ok(()),
            (TerminalsRun::RemoveJumperBar, Some((strip, _))) => self.picked_bar(strip).map(|_| ()).or_else(no),
            (
                TerminalsRun::MoveUp | TerminalsRun::MoveDown | TerminalsRun::Swap | TerminalsRun::Promote | TerminalsRun::Demote,
                Some((_, Some((_, Picked::Position(_))))),
            ) => Ok(()),
            (TerminalsRun::MoveUp | TerminalsRun::MoveDown | TerminalsRun::Swap | TerminalsRun::Promote | TerminalsRun::Demote, Some(_)) => {
                no(tr!("terminal_strips.edit.pick_a_terminal_first"))
            }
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
            TerminalsRun::MoveUp => PositionEdit::Up,
            TerminalsRun::MoveDown => PositionEdit::Down,
            TerminalsRun::Demote => PositionEdit::Demote,
            TerminalsRun::Promote => return self.promote_picked(strip, picked.map(|(k, _)| k)),
            TerminalsRun::Swap => return self.edit_picked_positions(PositionEdit::Swap),
            TerminalsRun::Paste => {
                self.ribbon.paste = true;
                return;
            }
            TerminalsRun::PlaceByRule => return self.place_by_rule(),
            TerminalsRun::Accessory => {
                self.ribbon.accessories = true;
                return;
            }
            TerminalsRun::ToPosition => {
                self.ribbon.fuses = true;
                return;
            }
            TerminalsRun::JumperBar => {
                let positions = Some(WordsParam::Text(self.picked_positions(strip)));
                return self.jumper_bar_edited(picked.map(|(k, _)| k), JumperParams { strip: Some(strip), positions, ..JumperParams::default() });
            }
            TerminalsRun::RemoveJumperBar => {
                let Ok(n) = self.picked_bar(strip) else { return };
                let jumper_bar = Some(JumperBarParam { strip: Some(strip), n: Some(u64::from(n)) });
                return self.jumper_bar_edited(picked.map(|(k, _)| k), JumperParams { jumper_bar, delete: Some(true), ..JumperParams::default() });
            }
        };
        self.edit_position(strip, picked, edit);
    }

    /// Place what the rule asks for on the strips picked; the ribbon says what, or why not.
    fn place_by_rule(&mut self) {
        let strips = self.dialogs.reports.as_ref().map(|r| r.strip_list.picked()).unwrap_or_default();
        match self.call::<Placebyrule>(PlacebyruleParams { strips }) {
            Ok(done) => self.ribbon.said = Some(done.message),
            Err(e) => self.ribbon.said = Some(e.to_string()),
        }
    }

    /// Whether Terminals \u{25b8} Strips is shown.
    pub(crate) fn strips_shown(&self) -> bool {
        (self.shell.state.workspace, self.shell.state.tab()) == (Workspace::Terminals, Tab::Strips)
    }

    /// Keep the terminals picked as Paste takes them, beside the `cells` a spreadsheet got: a paste of those cells as they are
    /// brings the terminals with all that goes with them. Rows of more than one strip are cells only.
    pub(crate) fn terminals_copied(&mut self, cells: String) {
        self.ribbon.copied = None;
        let Some(v) = self.dialogs.reports.as_ref().map(|r| &r.connection_points) else { return };
        let mut strips = v.table.selection.keys().iter().map(|k| k.0);
        let Some(strip) = strips.next().filter(|s| strips.all(|x| x == *s)) else { return };
        let labels = v.picked_labels(strip);
        let mut closing = Vec::new();
        for k in v.table.view.visible_keys().into_iter().filter(|k| v.table.selection.contains(*k)) {
            if let Some(PlanRow::Gap { gap, acc, .. }) = v.source.row(k) {
                closing.push((gap.clone(), acc.clone()));
            }
        }
        let Some(p) = self.project.clone() else { return };
        let rows = p.read(&mut self.cad.session, |p, _| copied(p.ledger.document(), strip, &labels, &closing));
        self.ribbon.copied = rows.ok().flatten().map(|rows| Copied { cells, rows });
    }

    /// Copy the rows picked in the strip's table.
    pub(crate) fn copy_terminals(&mut self) {
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.connection_points.table.copy_picked();
        }
    }

    /// Paste rows as terminals of the strip shown: those copied from a strip as new ones, a spreadsheet's as new ones and
    /// changes to those there. The bottom bar says what was taken and what was not.
    pub(crate) fn paste_terminals(&mut self, text: String) {
        let Some((strip, _)) = self.picked_position().filter(|_| self.writable()) else { return };
        let same = |c: &&Copied| c.cells.lines().eq(text.lines());
        let params = match self.ribbon.copied.as_ref().filter(same) {
            Some(c) => StrippasteParams { strip, text: c.rows.clone(), numbers_on: Some(true) },
            None => StrippasteParams { strip, text, numbers_on: None },
        };
        self.ribbon.said = Some(match self.call::<Strippaste>(params) {
            Ok(done) => done.message,
            Err(e) => e.to_string(),
        });
    }

    /// The level at `row` becomes a terminal of its own, and a fuse terminal a device; a refusal shows at the row.
    fn promote_picked(&mut self, strip: DeviceId, row: Option<BlockKey>) {
        let source = self.dialogs.reports.as_ref().map(|r| &r.connection_points.source);
        let Some(PlanRow::Block { row: r, .. }) = source.zip(row).and_then(|(s, k)| s.row(k)) else { return };
        let (label, level) = (r.label.clone(), r.level);
        if r.ty.key == ecad_electrical::symbols::StarterKey::TerminalBlockFuse {
            match self.call::<Todevice>(TodeviceParams { strip, position: label }) {
                // Its row goes, so the ribbon says where it went.
                Ok(done) => self.ribbon.said = Some(done.message),
                Err(e) => self.position_edited(row, Some(e.to_string())),
            }
            return;
        }
        let at = Some(WordsParam::Text(label));
        let params = StrippositionParams { strip, edit: PositionEdit::Promote, at, to: None, level: Some(level), ty: None };
        match self.call::<Stripposition>(params) {
            Ok(done) => {
                if let (Some(r), Some(l)) = (self.dialogs.reports.as_mut(), done.position) {
                    r.connection_points.pick = Some((strip, l));
                }
            }
            Err(e) => self.position_edited(row, Some(e.to_string())),
        }
    }

    /// Whether the last pick in Terminals is a row of the strip's table (a terminal or an accessory).
    pub(crate) fn terminal_row_picked(&self) -> Option<TerminalRow> {
        match self.picked_position()?.1?.1 {
            Picked::Position(_) => Some(TerminalRow::Terminal),
            Picked::Accessory { .. } => Some(TerminalRow::Accessory),
        }
    }

    /// Insert a spare like each picked terminal after it, swap the picked terminals, or delete them or the accessory.
    pub(crate) fn edit_picked_positions(&mut self, edit: PositionEdit) {
        let Some((strip, picked)) = self.picked_position() else { return };
        let labels = self.picked_labels(strip);
        if labels.len() < 2 {
            return self.edit_position(strip, picked, edit);
        }
        self.run_position_edit(strip, picked.map(|(k, _)| k), edit, Some(WordsParam::List(labels)));
    }

    /// The labels of the terminals picked, each once, in rail order.
    pub(crate) fn picked_labels(&self, strip: DeviceId) -> Vec<String> {
        self.dialogs.reports.as_ref().map(|r| r.connection_points.picked_labels(strip)).unwrap_or_default()
    }

    /// Run `edit` on strip `strip` at the row picked; a refusal shows at the row.
    fn edit_position(&mut self, strip: DeviceId, picked: Option<(BlockKey, Picked)>, edit: PositionEdit) {
        let at = match &picked {
            // An accessory is deleted from its gap; a position goes in after the terminal the gap follows.
            Some((_, Picked::Accessory { gap, acc })) if edit == PositionEdit::Delete => {
                let done = self.call::<Accessory>(AccessoryParams {
                    strip: Some(strip),
                    at: Some(WordsParam::Text(gap.clone())),
                    remove: Some(Some(WordsParam::Text(acc.to_string()))),
                    ..AccessoryParams::default()
                });
                self.position_edited(picked.map(|(k, _)| k), done.err().map(|e| e.to_string()));
                return;
            }
            Some((_, Picked::Accessory { gap, .. })) if gap != "start" && gap != "end" => Some(gap.clone()),
            Some((_, Picked::Position(l))) => Some(l.clone()),
            _ => None,
        };
        self.run_position_edit(strip, picked.map(|(k, _)| k), edit, at.map(WordsParam::Text));
    }

    /// Run `edit` at `at`; a refusal shows at `row`.
    fn run_position_edit(&mut self, strip: DeviceId, row: Option<BlockKey>, edit: PositionEdit, at: Option<WordsParam>) {
        match self.call::<Stripposition>(StrippositionParams { strip, edit, at, to: None, level: None, ty: None }) {
            Ok(done) => {
                if edit == PositionEdit::Delete {
                    self.ribbon.said = Some(done.message);
                }
                if let (Some(r), Some(l)) = (self.dialogs.reports.as_mut(), done.position) {
                    r.connection_points.pick = Some((strip, l));
                }
            }
            Err(e) => self.position_edited(row, Some(e.to_string())),
        }
    }

    /// Run `jumperbar`; a refusal shows at the row picked.
    fn jumper_bar_edited(&mut self, row: Option<BlockKey>, params: JumperParams) {
        let done = self.call::<Jumperbar>(params);
        self.position_edited(row, done.err().map(|e| e.to_string()));
    }

    /// The ribbon's Accessory menu, under the button at `under`: what goes at the picked terminal, then the strip's own.
    pub(crate) fn accessory_popup(&mut self, ui: &egui::Ui, under: egui::Rect) {
        if !self.ribbon.accessories {
            return;
        }
        if self.terminals_run_enabled(TerminalsRun::Accessory).is_err() {
            self.ribbon.accessories = false;
            return;
        }
        let Some((strip, picked)) = self.picked_position() else { return };
        let row = picked.as_ref().map(|(k, _)| *k);
        let at = match picked {
            Some((_, Picked::Position(l))) => Some(l),
            Some((_, Picked::Accessory { gap, .. })) if gap != "start" && gap != "end" => Some(gap),
            _ => None,
        };
        let marked = |l: &str| {
            let mut rows = self.dialogs.reports.iter().flat_map(|r| r.connection_points.source.strip_rows(strip));
            rows.any(|(_, r)| matches!(r, PlanRow::Block { row, marker: true, .. } if row.label == l))
        };
        let here = at.as_deref().map(|l| accessory_menu_at(strip, l, marked(l))).unwrap_or_default();
        let whole = accessory_menu(strip);
        // One of a name of its own goes after the terminal picked, else at the strip's end.
        let (custom, place) = match &at {
            Some(l) => (tr!("reports.panel.after_custom", at = l.clone()), l.clone()),
            None => (tr!("reports.panel.at_end_custom").to_string(), "end".to_string()),
        };
        let name = &mut self.ribbon.accessory_name;
        let mut chosen = None;
        let id = egui::Id::unique("ecad.ribbon.accessories");
        egui::Popup::new(id, ui.ctx().clone(), under, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .open_bool(&mut self.ribbon.accessories)
            .style(egui::containers::menu::menu_style)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                for (words, params) in &here {
                    if ui.button(words).clicked() {
                        chosen = Some(params.clone());
                    }
                }
                if !here.is_empty() {
                    ui.separator();
                }
                for (words, params) in &whole {
                    if ui.button(*words).clicked() {
                        chosen = Some(params.clone());
                    }
                }
                ui.separator();
                ui.label(&custom);
                let r = ecad_widgets::control::TextEntry::new(name, &custom)
                    .placeholder(tr!("reports.panel.custom_name"))
                    .author_id("ecad.ribbon.accessories.custom")
                    .show(ui);
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !name.trim().is_empty() {
                    let own = format!("custom:{}", std::mem::take(name).trim());
                    chosen = Some(serde_json::json!({"strip": strip.hex(), "at": place, "add": [own]}));
                }
            });
        if crate::shell::keys::escape_pressed(ui.ctx()) {
            self.ribbon.accessories = false;
        }
        let Some(params) = chosen else { return };
        self.ribbon.accessories = false;
        match self.run_value("accessory", params) {
            // The rows after it moved: the terminal stays picked.
            Ok(_) => {
                if let (Some(r), Some(l)) = (self.dialogs.reports.as_mut(), at) {
                    r.connection_points.pick = Some((strip, l));
                }
            }
            Err(e) => self.position_edited(row, Some(e.to_string())),
        }
    }

    /// The list Make strip position opens under `under`: the fuse terminals that are devices of their own. The one chosen
    /// becomes a terminal of the strip picked, and is picked there.
    pub(crate) fn show_fuse_terminals(&mut self, ui: &egui::Ui, under: egui::Rect) {
        if !self.ribbon.fuses {
            return;
        }
        let strip = self.picked_position().map(|(strip, _)| strip).filter(|_| self.terminals_run_enabled(TerminalsRun::ToPosition).is_ok());
        let (Some(strip), Some(p)) = (strip, self.project.clone()) else {
            self.ribbon.fuses = false;
            return;
        };
        let fuses = p
            .read(&mut self.cad.session, |p, _| {
                let doc = p.ledger.document();
                let own = doc.devices().keys().filter(|d| ecad_electrical::terminal_strips::fuse_terminal_block_of(doc, **d).is_some());
                let mut v: Vec<(String, DeviceId)> = own.map(|d| (ecad_electrical::devices::tags::tag_words(doc, *d), *d)).collect();
                v.sort_by_cached_key(|(tag, _)| ecad_electrical::references::devices::table::natural_key(tag));
                v
            })
            .unwrap_or_default();
        let mut chosen = None;
        egui::Popup::new(egui::Id::unique("ecad.ribbon.fuses"), ui.ctx().clone(), under, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .open_bool(&mut self.ribbon.fuses)
            .style(egui::containers::menu::menu_style)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                if fuses.is_empty() {
                    ui.label(tr!("terminal_strips.edit.no_fuse_terminal_of_its_own"));
                    return;
                }
                let height = FUSE_ROW_H * (fuses.len() + 1).min(FUSE_ROWS) as f32;
                ui.allocate_ui(egui::vec2(FUSE_LIST_W, height), |ui| {
                    ecad_widgets::paging::list(ui, egui::Id::unique("ecad.ribbon.fuses.list"), fuses.len(), FUSE_ROW_H, None, |ui, i| {
                        if let Some((tag, device)) = fuses.get(i)
                            && ui.button(tag).clicked()
                        {
                            chosen = Some(*device);
                        }
                    });
                });
            });
        if crate::shell::keys::escape_pressed(ui.ctx()) {
            self.ribbon.fuses = false;
        }
        let Some(device) = chosen else { return };
        self.ribbon.fuses = false;
        match self.call::<Toposition>(TopositionParams { device, strip: Some(strip), position: None }) {
            Ok(r) => {
                if let Some(v) = self.dialogs.reports.as_mut() {
                    v.connection_points.pick = Some((strip, r.position));
                }
            }
            Err(e) => self.ribbon.said = Some(e.to_string()),
        }
    }

    /// Swap the terminal of strip `strip` that `point` is on.
    ///
    /// # Errors
    /// The command's refusal.
    pub(crate) fn swap_terminal(&mut self, strip: DeviceId, point: ecad_model::ConnectionPointId) -> Result<(), crate::error::AppError> {
        let refused = |e: String| crate::error::AppError::refused(e);
        let p = self.project.clone().ok_or_else(|| refused(tr!("shell.ribbon.open_a_project").to_string()))?;
        let label =
            p.read(&mut self.cad.session, |p, _| ecad_electrical::terminal_strips::terminal_blocks::position_label(p.ledger.document(), point))?;
        let at = Some(WordsParam::Text(label));
        let done = self.call::<Stripposition>(StrippositionParams { strip, edit: PositionEdit::Swap, at, to: None, level: None, ty: None });
        done.map(|_| ()).map_err(|e| refused(e.to_string()))
    }

    /// Join it on a line drawn from a terminal that ends on nothing. Where its end lies on another line the two are joined
    /// (`joinwires`); anywhere else its page shows, and Connect waits for the connection point it goes to.
    pub(crate) fn join_open_end(&mut self, open: OpenLine) {
        let Some(p) = self.project.clone() else { return };
        self.goto_place(open.page, open.at);
        let meets = p.read(&mut self.cad.session, |p, _| {
            ecad_electrical::wires::placing::route_at(p.ledger.document(), open.page, open.at, ecad_electrical::wires::ON_WIRE, Some(open.route))
                .is_some()
        });
        let at = [open.at.x, open.at.y];
        let done = match meets {
            Ok(true) => self.run_value("joinwires", serde_json::json!({ "at": at })).map(|_| ()).map_err(|e| e.to_string()),
            Ok(false) => {
                if self.cad.session.running.is_some() {
                    self.cad.session.cancel();
                }
                let start = self.start_command("connect").map_err(|e| e.to_string());
                start.and_then(|()| self.cad.session.input(Input::Point(Vec2::new(at[0], at[1]))).map_err(|e| e.to_string()))
            }
            Err(e) => Err(e.to_string()),
        };
        if let Err(why) = done {
            self.refuse(tr!("terminal_strips.plan.join_it"), why, None);
        }
        self.after_logic();
    }

    /// Show a refused edit under the number of the row it was for.
    fn position_edited(&mut self, row: Option<BlockKey>, refusal: Option<String>) {
        if let (Some(r), Some(k), Some(msg)) = (self.dialogs.reports.as_mut(), row, refusal) {
            r.connection_points.table.refuse(k, POSITION, msg);
        }
    }
}
