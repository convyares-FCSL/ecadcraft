//! The ribbon's Rows (Add, Duplicate, Delete) and Go to (Its page, On panel): one path for every list. The list shown
//! says which row is picked ([`App::picked_row`]); what each button does to it, and why it cannot, is decided here
//! once. Each edit is one command, so one undo step.

use ecad_electrical::devices::commands::devices::{
    Devicedelete, DevicedeleteParams, Ecaddelete, EcaddeleteParams, GoesWith, goes_with, joined_to_wire,
};
use ecad_electrical::devices::commands::duplicate::{Ecadduplicate, EcadduplicateParams, Made, NotDuplicated, not_duplicated};
use ecad_electrical::devices::next_symbol::Next;
use ecad_electrical::terminal_strips::commands::edit::PositionEdit;
use ecad_model::{CableId, DeviceId, Document, PageId, Pt, RepresentationId, WireId};
use ecad_text_macros::tr;

use crate::commands::actions::{READ_ONLY, ToolGroup};
use crate::commands::ribbon::{RowRun, Run, ShellRun, TerminalsRun};
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{ListsView, Workspace};
use crate::terminal_strips::edit::TerminalRow;
use crate::terminal_strips::plan::PlanRow;

type Place = Option<(PageId, Pt)>;

/// The row picked in the list shown.
#[derive(Debug, Clone)]
enum Row {
    Device(DeviceId),
    Strip(DeviceId),
    /// A terminal or an accessory of a strip, and where it is drawn.
    Terminal(DeviceId, TerminalRow, Place),
    Wire(WireId, Place),
    Cable(CableId, Place),
    Check(Box<ecad_electrical::checks::Check>),
}

impl Row {
    /// The device whose symbols and footprint the row stands for.
    fn device(&self) -> Option<DeviceId> {
        match self {
            Row::Device(d) | Row::Strip(d) | Row::Terminal(d, ..) => Some(*d),
            Row::Wire(..) | Row::Cable(..) | Row::Check(_) => None,
        }
    }
}

/// The one row of `table` picked and in sight.
fn one<K: Copy + Ord + std::hash::Hash + std::fmt::Debug>(table: &ecad_widgets::table::Table<K>, none: &'static str) -> Result<K, &'static str> {
    let keys = table.selection.keys();
    match (keys.first(), keys.len()) {
        (None, _) => Err(none),
        (Some(_), 2..) => Err(tr!("workspace.rows.pick_one_row")),
        (Some(k), _) if !table.view.visible_keys().contains(k) => Err(tr!("workspace.rows.row_out_of_sight")),
        (Some(k), _) => Ok(*k),
    }
}

/// Where device `d` is on a panel: its own footprint, or that of the device it belongs to.
fn footprint(doc: &Document, d: DeviceId) -> Option<RepresentationId> {
    let parent = || doc.devices().get(&d).and_then(|x| x.part_of.as_ref()).map(|p| p.device);
    let of = |d| ecad_electrical::panel::footprint_of(doc, d).map(|f| f.rep);
    of(d).or_else(|| parent().and_then(of))
}

/// What a delete takes with it, in the language shown; empty when it is the row alone.
fn goes_words(g: &GoesWith) -> String {
    let mut out: Vec<String> = Vec::new();
    if g.symbols > 0 {
        out.push(tr!("workspace.rows.n_symbols_on_pages", n = g.symbols as u64, pages = g.pages.join(", ")));
    }
    if g.on_panel {
        out.push(tr!("workspace.rows.its_place_on_the_panel").to_string());
    }
    if !g.sub_parts.is_empty() {
        out.push(tr!("workspace.rows.its_sub_parts", tags = g.sub_parts.join(", ")));
    }
    let mut said = out.join(", ");
    let left = [
        (g.wires > 0).then(|| tr!("workspace.rows.n_wires_end_free", n = g.wires as u64)),
        (g.slots > 0).then(|| tr!("workspace.rows.n_slots_on_no_node", n = g.slots as u64)),
        (g.protected > 0).then(|| tr!("workspace.rows.n_lose_their_protection", n = g.protected as u64)),
    ];
    for l in left.into_iter().flatten() {
        if !said.is_empty() {
            said.push_str("; ");
        }
        said.push_str(&l);
    }
    said
}

impl App {
    pub(crate) fn read_doc<R>(&mut self, f: impl FnOnce(&Document) -> R) -> Option<R> {
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| f(p.ledger.document())).ok()
    }

    /// The row picked in the list shown, or what to do first.
    fn picked_row(&self) -> Result<Row, &'static str> {
        let open = tr!("shell.ribbon.open_a_project");
        let reports = self.dialogs.reports.as_ref();
        match self.shell.lists {
            ListsView::Devices => one(&self.panel.devices.table, tr!("workspace.rows.pick_a_device_first")).map(Row::Device),
            ListsView::TerminalBlocks => {
                let r = reports.ok_or(open)?;
                let none = tr!("terminal_strips.edit.pick_a_terminal_first");
                let strip = r.strip_list.selected().ok_or(tr!("terminal_strips.edit.no_strip_yet"))?;
                // The strip picked while its own list was clicked last (the first strip only shown is not picked), else the row picked in its table.
                if r.strips_focus {
                    return one(&r.strip_list.table, tr!("workspace.rows.pick_a_strip_first")).map(Row::Strip);
                }
                let k = one(&r.connection_points.table, none)?;
                let what = self.terminal_row_picked().ok_or(none)?;
                let go = match r.connection_points.source.row(k) {
                    Some(PlanRow::Block { row, .. }) => row.go,
                    _ => None,
                };
                Ok(Row::Terminal(strip, what, go))
            }
            ListsView::Wires => {
                let w = &reports.ok_or(open)?.wires;
                let none = tr!("shell.ribbon.pick_a_wire_first");
                let k = one(&w.table, none)?;
                Ok(Row::Wire(w.source.ids.get(k).copied().ok_or(none)?, w.gos.get(k).copied().flatten()))
            }
            ListsView::Cables => {
                let c = &reports.ok_or(open)?.cables;
                let none = tr!("shell.ribbon.pick_a_cable_first");
                let k = one(&c.table, none)?;
                Ok(Row::Cable(c.ids.get(k).copied().ok_or(none)?, c.gos.get(k).copied().flatten()))
            }
            ListsView::Checks => {
                let c = &self.panel.checks;
                let none = tr!("workspace.rows.pick_a_check_first");
                let k = one(&c.table, none)?;
                c.source.row(k).map(|r| Row::Check(Box::new(r.check.clone()))).ok_or(none)
            }
            ListsView::Plc => reports.ok_or(open)?.io.picked().map(Row::Device).ok_or(tr!("workspace.rows.pick_a_node_or_slot_first")),
            // Their tabs have buttons of their own.
            ListsView::Power | ListsView::Reports => Err(tr!("workspace.rows.pick_a_device_first")),
        }
    }

    /// Whether a Rows or Go to button can run now, and why not.
    pub(crate) fn row_run_enabled(&mut self, run: RowRun) -> Result<(), Greyed> {
        self.row_run_allowed(run).map_err(Greyed::from)
    }

    fn row_run_allowed(&mut self, run: RowRun) -> Result<(), &'static str> {
        if !self.project_open() {
            return Err(tr!("shell.ribbon.open_a_project"));
        }
        // What the list never does comes first: picking a row would not change it.
        match (self.shell.lists, run) {
            (ListsView::Wires, RowRun::Add) => return Err(tr!("workspace.rows.a_wire_is_drawn")),
            (ListsView::Wires, RowRun::Duplicate) => return Err(tr!("workspace.rows.a_wire_is_not_duplicated")),
            (ListsView::Wires, RowRun::OnPanel) => return Err(tr!("workspace.rows.a_wire_is_on_no_panel")),
            (ListsView::Cables, RowRun::OnPanel) => return Err(tr!("workspace.rows.a_cable_is_on_no_panel")),
            (ListsView::Checks, RowRun::Add | RowRun::Duplicate | RowRun::Delete | RowRun::OnPanel) => {
                return Err(tr!("workspace.rows.a_check_is_found"));
            }
            _ => {}
        }
        if matches!(run, RowRun::Add | RowRun::Place | RowRun::Duplicate | RowRun::Delete) && !self.writable() {
            return Err(crate::text::label(READ_ONLY));
        }
        if run == RowRun::Add {
            return Ok(());
        }
        let row = self.picked_row()?;
        match (run, &row) {
            (RowRun::Add, _) => Ok(()),
            (RowRun::Place, Row::Device(d) | Row::Strip(d)) => {
                let d = *d;
                match self.read_doc(|doc| ecad_electrical::devices::next_symbol::next(doc, d)) {
                    Some(Next::None(why)) => Err(crate::devices::place::why_words(why)),
                    Some(Next::Symbols(_) | Next::Any) => Ok(()),
                    None => Err(tr!("shell.ribbon.open_a_project")),
                }
            }
            (RowRun::Place, _) => Err(tr!("workspace.rows.pick_a_device_first")),
            (RowRun::Duplicate, Row::Terminal(_, TerminalRow::Accessory, _)) => Err(tr!("workspace.rows.an_accessory_is_not_duplicated")),
            (RowRun::Duplicate, Row::Device(d) | Row::Strip(d)) => {
                let d = *d;
                match self.read_doc(|doc| doc.devices().get(&d).and_then(not_duplicated)).flatten() {
                    None => Ok(()),
                    Some(NotDuplicated::SubPart) => Err(tr!("workspace.rows.a_sub_part_is_not_duplicated")),
                    Some(NotDuplicated::Busbar) => Err(tr!("workspace.rows.a_busbar_is_not_duplicated")),
                    Some(NotDuplicated::NoNumber) => Err(tr!("workspace.rows.no_numbered_tag")),
                }
            }
            (RowRun::Delete, Row::Cable(..)) => {
                // A core picked of a cable with a type: the type keeps its cores.
                let typed = self.dialogs.reports.as_ref().is_some_and(|r| r.cables.selected_typed && r.cables.picked_core().is_some());
                if typed { Err(tr!("shell.ribbon.a_typed_cable_keeps_its_cores")) } else { Ok(()) }
            }
            (RowRun::Duplicate | RowRun::Delete, _) => Ok(()),
            (RowRun::ItsPage, Row::Wire(_, None)) => Err(tr!("shell.ribbon.wire_not_drawn")),
            (RowRun::ItsPage, Row::Cable(_, None)) => Err(tr!("shell.ribbon.cable_not_drawn")),
            (RowRun::ItsPage, Row::Terminal(_, TerminalRow::Terminal, None)) => Err(tr!("workspace.rows.terminal_not_drawn")),
            (RowRun::ItsPage, Row::Device(d) | Row::Strip(d)) => {
                let d = *d;
                let drawn = self.read_doc(|doc| ecad_electrical::symbols::reps::goto(doc, d, None).is_some());
                if drawn == Some(true) { Ok(()) } else { Err(tr!("workspace.rows.device_not_drawn")) }
            }
            (RowRun::ItsPage, _) => Ok(()),
            (RowRun::OnPanel, row) => {
                let Some(d) = row.device() else { return Err(tr!("workspace.rows.not_on_a_panel")) };
                let placed = self.read_doc(|doc| footprint(doc, d).is_some());
                if placed == Some(true) { Ok(()) } else { Err(tr!("workspace.rows.not_on_a_panel")) }
            }
        }
    }

    /// What the picked row's delete takes with it, or its place draws, for the button's hover.
    pub(crate) fn row_goes_with(&mut self, run: Run) -> Option<String> {
        if run == Run::Shell(ShellRun::Row(RowRun::Place)) {
            let d = self.picked_row().ok()?.device()?;
            return self.read_doc(|doc| crate::devices::place::next_words(&ecad_electrical::devices::next_symbol::next(doc, d))).flatten();
        }
        if run != Run::Shell(ShellRun::Row(RowRun::Delete)) {
            return None;
        }
        let row = self.picked_row().ok()?;
        let words = self.goes_with_words(&row)?;
        Some(tr!("workspace.rows.also_goes", what = words))
    }

    fn goes_with_words(&mut self, row: &Row) -> Option<String> {
        let words = match row {
            Row::Device(d) | Row::Strip(d) => {
                let d = *d;
                self.read_doc(|doc| goes_words(&goes_with(doc, d)))?
            }
            Row::Wire(w, _) => {
                let w = *w;
                let (cables, joined) = self.read_doc(|doc| {
                    let cables: Vec<String> = doc.cables_of(w).into_iter().map(|k| ecad_electrical::cables::cable_title(doc, k)).collect();
                    (cables, joined_to_wire(doc, w))
                })?;
                let core = (!cables.is_empty()).then(|| tr!("workspace.rows.its_core_in", tags = cables.join(", ")));
                let free = (joined > 0).then(|| tr!("workspace.rows.n_joined_end_free", n = joined as u64));
                [core, free].into_iter().flatten().collect::<Vec<_>>().join("; ")
            }
            // A cable is deleted here only while it is not drawn; a terminal's own message names what went.
            Row::Terminal(..) | Row::Cable(..) | Row::Check(_) => String::new(),
        };
        (!words.is_empty()).then_some(words)
    }

    /// Run a Rows or Go to button.
    pub(crate) fn row_run(&mut self, run: RowRun) {
        if run == RowRun::Add {
            return self.add_row();
        }
        let Ok(row) = self.picked_row() else { return };
        match run {
            RowRun::Add => {}
            RowRun::Place => {
                if let Some(d) = row.device() {
                    // On the page beside the list when that one takes symbols.
                    let beside = self.shell.page_rect.is_some()
                        && self.panel.active.is_some_and(|pg| self.read_doc(|doc| crate::devices::place::takes_symbols(doc, pg)) == Some(true));
                    if !beside {
                        self.go_to_a_drawing_page();
                    }
                    self.place_device(d, false);
                }
            }
            RowRun::Duplicate => self.duplicate_row(&row),
            RowRun::Delete => self.delete_row(&row),
            RowRun::ItsPage => {
                self.show_pages();
                match &row {
                    Row::Wire(_, go) | Row::Cable(_, go) | Row::Terminal(_, _, go @ Some(_)) => {
                        if let Some((page, at)) = *go {
                            self.goto_place(page, at);
                        }
                    }
                    Row::Device(d) | Row::Strip(d) | Row::Terminal(d, _, None) => {
                        let d = *d;
                        if let Some(rep) = self.read_doc(|doc| ecad_electrical::symbols::reps::goto(doc, d, None)).flatten() {
                            let _ = self.goto_symbol(rep);
                        }
                    }
                    Row::Check(c) => self.panel_action(crate::pages::project_panel::Action::GotoCheck(c.clone())),
                }
            }
            RowRun::OnPanel => {
                if let Some(rep) = row.device().and_then(|d| self.read_doc(|doc| footprint(doc, d)).flatten()) {
                    self.show_pages();
                    let _ = self.goto_symbol(rep);
                }
            }
        }
    }

    /// Leave the list for Draw, unless a page is open beside it. Going to a panel's page then changes to Panels.
    fn show_pages(&mut self) {
        if self.shell.state.companion.is_none() {
            self.set_workspace(Workspace::Draw);
        }
    }

    fn add_row(&mut self) {
        match self.shell.lists {
            ListsView::Cables => self.new_cable(),
            ListsView::TerminalBlocks => self.terminals_run(TerminalsRun::New),
            // A device is made by placing its symbol.
            _ => {
                self.go_to_a_drawing_page();
                self.ribbon_run(Run::Group(ToolGroup::Device));
            }
        }
    }

    fn duplicate_row(&mut self, row: &Row) {
        let params = match row {
            Row::Device(d) | Row::Strip(d) => EcadduplicateParams { device: Some(*d), ..EcadduplicateParams::default() },
            Row::Cable(k, _) => EcadduplicateParams { cable: Some(k.hex()), ..EcadduplicateParams::default() },
            // A spare of the same type after it: the terminal's wires are its own.
            Row::Terminal(..) => return self.edit_picked_position(PositionEdit::Insert),
            Row::Wire(..) | Row::Check(_) => return,
        };
        match self.call::<Ecadduplicate>(params) {
            Ok(done) => {
                self.pick_made(&done.made);
                // A strip's says how its terminals are numbered too.
                self.ribbon.said = Some(match row {
                    Row::Strip(_) => done.message,
                    _ => tr!("workspace.rows.made_a_copy", tag = done.tags.join(", ")),
                });
            }
            Err(e) => self.ribbon.said = Some(e.to_string()),
        }
    }

    /// Pick the copies in the list shown.
    fn pick_made(&mut self, made: &[Made]) {
        let device = made.iter().find_map(|m| if let Made::Device(d) = m { Some(*d) } else { None });
        let cable = made.iter().find_map(|m| if let Made::Cable(k) = m { Some(*k) } else { None });
        match (self.shell.lists, device) {
            (ListsView::Plc, Some(_)) => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.io.pick_added();
                }
            }
            (ListsView::TerminalBlocks, Some(strip)) => {
                self.show_plan(Some(strip));
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.strips_focus = true;
                }
            }
            (_, Some(d)) => {
                // The table reads the new row before it can be picked.
                let (serial, list) = (self.seen.project_serial, &mut self.panel.devices);
                if let Some(p) = &self.project {
                    let _ = p.read(&mut self.cad.session, |p, _| list.sync(serial, p));
                }
                self.panel.devices.table.reveal(&[d]);
                self.panel.devices.selected = Some(d);
            }
            (_, None) => {}
        }
        if let (Some(k), Some(r)) = (cable, self.dialogs.reports.as_mut()) {
            r.cables.pending_select = Some(k);
        }
    }

    fn delete_row(&mut self, row: &Row) {
        let with = self.goes_with_words(row);
        let (what, done) = match row {
            Row::Device(d) | Row::Strip(d) => {
                let d = *d;
                let tag = self.read_doc(|doc| ecad_electrical::devices::tags::tag_words(doc, d)).unwrap_or_default();
                (tag, self.call::<Devicedelete>(DevicedeleteParams { device: d }).map(|_| ()))
            }
            Row::Wire(w, _) => {
                let done = self.call::<Ecaddelete>(EcaddeleteParams { wire: Some(*w), ..EcaddeleteParams::default() });
                (tr!("workspace.rows.the_wire").to_string(), done.map(|_| ()))
            }
            // The core picked in its table, else the cable; a drawn cable says where it is drawn, in its panel.
            Row::Cable(k, _) => {
                let k = *k;
                let title =
                    |t: &mut App| t.read_doc(|doc| doc.cables().contains_key(&k).then(|| ecad_electrical::cables::cable_title(doc, k))).flatten();
                let tag = title(self).unwrap_or_default();
                self.cable_remove(k);
                let gone = title(self).is_none();
                let refused = || self.dialogs.reports.as_ref().and_then(|r| r.cables.edit.refused.as_ref().map(|(why, _)| why.clone()));
                self.ribbon.said = if gone { Some(tr!("workspace.rows.deleted", what = tag)) } else { refused() };
                return;
            }
            Row::Terminal(..) => return self.edit_picked_position(PositionEdit::Delete),
            Row::Check(_) => return,
        };
        self.ribbon.said = Some(match (done, with) {
            (Err(e), _) => e.to_string(),
            (Ok(()), Some(with)) => tr!("workspace.rows.deleted_with", what = what, with = with),
            (Ok(()), None) => tr!("workspace.rows.deleted", what = what),
        });
    }
}
