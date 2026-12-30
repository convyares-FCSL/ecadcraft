//! The ribbon's Rows (Add, Duplicate, Delete) and Go to (Its page, On panel): one path for every list. The list shown
//! says which row is picked ([`App::picked_row`]); what each button does to it, and why it cannot, is decided here
//! once. Each edit is one command, so one undo step, for several rows too.

use std::collections::BTreeSet;

use ecad_electrical::devices::commands::devices::{Ecaddelete, EcaddeleteParams, GoesWith, goes_with, joined_to_wires};
use ecad_electrical::devices::commands::duplicate::{Ecadduplicate, EcadduplicateParams, Made, NotDuplicated, not_duplicated_together};
use ecad_electrical::devices::next_symbol::Next;
use ecad_electrical::terminal_strips::commands::edit::PositionEdit;
use ecad_model::{CableId, DeviceId, Document, PageId, Pt, RepresentationId, WireId};
use ecad_text_macros::tr;

use crate::commands::actions::{READ_ONLY, ToolGroup};
use crate::commands::ribbon::{PlcRun, RowRun, Run, ShellRun, TerminalsPart, TerminalsRun};
use crate::plc::menu::PlcDo;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{ListsView, Workspace};
use crate::terminal_strips::edit::TerminalRow;
use crate::terminal_strips::plan::PlanRow;

type Place = Option<(PageId, Pt)>;

/// The row picked in the list shown.
#[derive(Debug, Clone)]
pub(crate) enum Row {
    Device(DeviceId),
    Strip(DeviceId),
    /// A terminal or an accessory of a strip, and where it is drawn.
    Terminal(DeviceId, TerminalRow, Place),
    Wire(WireId, Place),
    Cable(CableId, Place),
    Check(Box<ecad_electrical::checks::Check>),
    /// A row of a read-only list: the device it is of, and where it is drawn.
    Of(DeviceId, Place),
}

impl Row {
    /// The device whose symbols and footprint the row stands for.
    fn device(&self) -> Option<DeviceId> {
        match self {
            Row::Device(d) | Row::Strip(d) | Row::Terminal(d, ..) | Row::Of(d, _) => Some(*d),
            Row::Wire(..) | Row::Cable(..) | Row::Check(_) => None,
        }
    }
}

/// The rows of `table` picked, in the order shown; none is hidden.
fn picked<K: Copy + Ord + std::hash::Hash + std::fmt::Debug>(
    table: &ecad_widgets::table::Table<K>, none: &'static str,
) -> Result<Vec<K>, &'static str> {
    let keys = table.selection.keys();
    if keys.is_empty() {
        return Err(none);
    }
    let shown: Vec<K> = table.view.visible_keys().into_iter().filter(|k| keys.contains(k)).collect();
    if shown.len() < keys.len() { Err(tr!("workspace.rows.row_out_of_sight")) } else { Ok(shown) }
}

/// The devices of `rows` (a strip's row is one), in the order shown.
fn devices_of(rows: &[Row]) -> Vec<DeviceId> {
    rows.iter().filter_map(|r| if let Row::Device(d) | Row::Strip(d) = r { Some(*d) } else { None }).collect()
}

fn wires_of(rows: &[Row]) -> BTreeSet<WireId> {
    rows.iter().filter_map(|r| if let Row::Wire(w, _) = r { Some(*w) } else { None }).collect()
}

fn cables_of(rows: &[Row]) -> Vec<CableId> {
    rows.iter().filter_map(|r| if let Row::Cable(k, _) = r { Some(*k) } else { None }).collect()
}

/// `tags` in a sentence: the first of a long list, and how many more.
pub(crate) fn tag_list(tags: &[String]) -> String {
    const SAID: usize = 6;
    match tags.split_at_checked(SAID) {
        Some((first, rest)) if !rest.is_empty() => tr!("workspace.rows.and_n_more", tags = first.join(", "), n = rest.len()),
        _ => tags.join(", "),
    }
}

/// Where a device is on a panel.
pub(crate) enum OnPanel {
    Footprint(RepresentationId),
    /// A laid busbar, on this page.
    Busbar(DeviceId, ecad_model::PageId),
}

/// Where device `d` is on a panel: its own place, or that of the nearest device it belongs to.
pub(crate) fn on_panel(doc: &Document, d: DeviceId) -> Option<OnPanel> {
    use ecad_electrical::panel;
    let laid = |d| Some(OnPanel::Busbar(d, panel::page_of(doc, panel::busbar_place(doc, d)?.1.enclosure)?));
    let of = |d| panel::footprint_of(doc, d).map(|f| OnPanel::Footprint(f.rep)).or_else(|| laid(d));
    of(d).or_else(|| doc.belongs_to(d).into_iter().find_map(of))
}

/// The page device `d`, or the nearest device it belongs to, stands on in a panel.
pub(crate) fn page_on_panel(doc: &Document, d: DeviceId) -> Option<PageId> {
    match on_panel(doc, d)? {
        OnPanel::Footprint(rep) => doc.representations().get(&rep).map(|r| r.page),
        OnPanel::Busbar(_, page) => Some(page),
    }
}

/// What a delete of `one` row, or of several, takes with it, in the language shown; empty when it is the rows alone.
fn goes_words(g: &GoesWith, one: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    if g.symbols > 0 {
        out.push(tr!("workspace.rows.n_symbols_on_pages", n = g.symbols as u64, pages = g.pages.join(", ")));
    }
    if g.on_panel {
        let its = if one { tr!("workspace.rows.its_place_on_the_panel") } else { tr!("workspace.rows.their_places_on_the_panel") };
        out.push(its.to_string());
    }
    if !g.sub_parts.is_empty() {
        let tags = tag_list(&g.sub_parts);
        out.push(if one { tr!("workspace.rows.its_sub_parts", tags = tags) } else { tr!("workspace.rows.their_sub_parts", tags = tags) });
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

    /// The one row picked in the list shown, or what to do first.
    fn picked_row(&self, part: Option<TerminalsPart>) -> Result<Row, &'static str> {
        match <[Row; 1]>::try_from(self.rows_for(part)?) {
            Ok([one]) => Ok(one),
            Err(_) => Err(tr!("workspace.rows.pick_one_row")),
        }
    }

    /// The rows picked in the list shown, or what to do first. Never empty.
    fn picked_rows(&self) -> Result<Vec<Row>, &'static str> {
        let open = tr!("shell.ribbon.open_a_project");
        let reports = self.dialogs.reports.as_ref();
        match self.shell.lists {
            ListsView::Devices => {
                let picked = picked(&self.panel.devices.table, tr!("workspace.rows.pick_a_device_first"))?;
                Ok(picked.into_iter().map(Row::Device).collect())
            }
            ListsView::TerminalBlocks => self.terminals_rows(self.terminals_part()),
            ListsView::Wires => {
                let w = &reports.ok_or(open)?.wires;
                let none = tr!("shell.ribbon.pick_a_wire_first");
                let row = |k: usize| Some(Row::Wire(w.source.ids.get(k).copied()?, w.gos.get(k).copied().flatten()));
                picked(&w.table, none)?.into_iter().map(|k| row(k).ok_or(none)).collect()
            }
            ListsView::Cables => {
                let c = &reports.ok_or(open)?.cables;
                let none = tr!("shell.ribbon.pick_a_cable_first");
                let row = |k: usize| Some(Row::Cable(c.ids.get(k).copied()?, c.gos.get(k).copied().flatten()));
                picked(&c.table, none)?.into_iter().map(|k| row(k).ok_or(none)).collect()
            }
            v @ (ListsView::Connectors | ListsView::TerminalList | ListsView::IoList) => {
                let l = reports.ok_or(open)?.plain(v).ok_or(open)?;
                let none = l.words().pick_first;
                let row = |k: usize| l.rows().get(k).map(|r| Row::Of(r.device, r.go));
                picked(l.table(), none)?.into_iter().map(|k| row(k).ok_or(none)).collect()
            }
            ListsView::Checks => {
                let c = &self.panel.checks;
                let none = tr!("workspace.rows.pick_a_check_first");
                let row = |k| c.source.row(k).map(|r| Row::Check(Box::new(r.check.clone())));
                picked(&c.table, none)?.into_iter().map(|k| row(k).ok_or(none)).collect()
            }
            ListsView::Plc => {
                let picked = reports.ok_or(open)?.io.picked_devices();
                if picked.is_empty() {
                    Err(tr!("workspace.rows.pick_a_node_or_slot_first"))
                } else {
                    Ok(picked.into_iter().map(Row::Device).collect())
                }
            }
            // Their tabs have buttons of their own.
            ListsView::Power | ListsView::Reports | ListsView::PurchaseList => Err(tr!("workspace.rows.pick_a_device_first")),
        }
    }

    /// What the last click in Terminals \u{25b8} Strips picked: strips, or terminals or accessories of the strip shown.
    pub(crate) fn terminals_part(&self) -> TerminalsPart {
        match self.dialogs.reports.as_ref() {
            Some(r) if r.strips_focus => TerminalsPart::Strip,
            Some(_) if self.terminal_row_picked() == Some(TerminalRow::Accessory) => TerminalsPart::Accessory,
            _ => TerminalsPart::Terminal,
        }
    }

    /// The rows of `part` picked in Terminals \u{25b8} Strips, or what to do first. Never empty.
    fn terminals_rows(&self, part: TerminalsPart) -> Result<Vec<Row>, &'static str> {
        let r = self.dialogs.reports.as_ref().ok_or(tr!("shell.ribbon.open_a_project"))?;
        let strip = r.strip_list.selected().ok_or(tr!("terminal_strips.edit.no_strip_yet"))?;
        let none = match part {
            // The first strip only shown is not picked.
            TerminalsPart::Strip => {
                let picked = picked(&r.strip_list.table, tr!("workspace.rows.pick_a_strip_first"))?;
                return Ok(picked.into_iter().map(Row::Strip).collect());
            }
            TerminalsPart::Terminal => tr!("terminal_strips.edit.pick_a_terminal_first"),
            TerminalsPart::Accessory => tr!("terminal_strips.edit.pick_an_accessory_first"),
        };
        let mut keys = picked(&r.connection_points.table, none)?;
        // Those of the strip shown before go with the next frame.
        keys.retain(|k| k.0 == strip);
        let mut rows: Vec<Row> = Vec::new();
        let mut last: Option<&str> = None;
        let (mut terminals, mut accessories) = (false, false);
        for k in &keys {
            match r.connection_points.source.row(*k) {
                Some(PlanRow::Block { row, .. }) => {
                    terminals = true;
                    // A terminal's levels are one terminal.
                    if last != Some(row.label.as_str()) {
                        last = Some(&row.label);
                        rows.push(Row::Terminal(strip, TerminalRow::Terminal, row.go));
                    }
                }
                Some(PlanRow::Gap { .. }) => {
                    accessories = true;
                    rows.push(Row::Terminal(strip, TerminalRow::Accessory, None));
                }
                None => {}
            }
        }
        match (part, terminals, accessories) {
            (_, true, true) => Err(tr!("workspace.rows.pick_terminals_alone")),
            (TerminalsPart::Terminal, true, _) | (TerminalsPart::Accessory, _, true) => Ok(rows),
            _ => Err(none),
        }
    }

    /// The rows a Rows or Go to button is for: those picked in the list shown, or of one part of Terminals.
    fn rows_for(&self, part: Option<TerminalsPart>) -> Result<Vec<Row>, &'static str> {
        part.map_or_else(|| self.picked_rows(), |part| self.terminals_rows(part))
    }

    /// What the plain list on tab `v` says, if it has one.
    fn plain_words(&self, v: ListsView) -> Option<crate::reports::plain_list::Words> {
        self.dialogs.reports.as_ref().and_then(|r| r.plain(v)).map(|l| l.words())
    }

    /// Whether a Rows or Go to button can run now, and why not. `part`: what it is for in Terminals \u{25b8} Strips, where
    /// it is for one of the lists.
    pub(crate) fn row_run_enabled(&mut self, run: RowRun, part: Option<TerminalsPart>) -> Result<(), Greyed> {
        self.row_run_allowed(run, part).map_err(Greyed::from)
    }

    fn row_run_allowed(&mut self, run: RowRun, part: Option<TerminalsPart>) -> Result<(), &'static str> {
        if !self.project_open() {
            return Err(tr!("shell.ribbon.open_a_project"));
        }
        // What the list never does comes first: picking a row would not change it.
        match (self.shell.lists, run) {
            (v, RowRun::Add | RowRun::Duplicate | RowRun::Delete) if let Some(words) = self.plain_words(v) => return Err(words.read_only),
            _ => {}
        }
        if matches!(run, RowRun::Add | RowRun::Place | RowRun::Duplicate | RowRun::Delete) && !self.writable() {
            return Err(crate::text::label(READ_ONLY));
        }
        if run == RowRun::Add {
            return Ok(());
        }
        if matches!(run, RowRun::Duplicate | RowRun::Delete) {
            if (run, part, self.terminals_part()) == (RowRun::Duplicate, Some(TerminalsPart::Terminal), TerminalsPart::Accessory) {
                return Err(tr!("workspace.rows.an_accessory_is_not_duplicated"));
            }
            let rows = self.rows_for(part)?;
            if let [Row::Terminal(strip, TerminalRow::Accessory, _), ..] = rows.as_slice() {
                return self.picked_accessories(*strip).map(|_| ());
            }
            return self.rows_edit_allowed(run, &rows);
        }
        let row = self.picked_row(part)?;
        match (run, &row) {
            (RowRun::Add | RowRun::Duplicate | RowRun::Delete, _) => Ok(()),
            (RowRun::Place, Row::Device(d) | Row::Strip(d)) => {
                let d = *d;
                match self.read_doc(|doc| ecad_electrical::devices::next_symbol::next(doc, d)) {
                    Some(Next::None(why)) => Err(crate::devices::place::why_words(why)),
                    Some(Next::Symbols(_) | Next::Any) => Ok(()),
                    None => Err(tr!("shell.ribbon.open_a_project")),
                }
            }
            (RowRun::Place, _) => Err(tr!("workspace.rows.pick_a_device_first")),
            (RowRun::ItsPage, Row::Wire(_, None)) => Err(tr!("shell.ribbon.wire_not_drawn")),
            (RowRun::ItsPage, Row::Cable(_, None)) => Err(tr!("shell.ribbon.cable_not_drawn")),
            (RowRun::ItsPage, Row::Of(_, None)) => {
                Err(self.plain_words(self.shell.lists).map_or(tr!("workspace.rows.device_not_drawn"), |words| words.not_drawn))
            }
            (RowRun::ItsPage, Row::Terminal(_, TerminalRow::Terminal, None)) => Err(tr!("workspace.rows.terminal_not_drawn")),
            (RowRun::ItsPage, Row::Device(d) | Row::Strip(d)) => {
                let d = *d;
                let drawn = self.read_doc(|doc| ecad_electrical::symbols::reps::goto(doc, d, None).is_some());
                if drawn == Some(true) { Ok(()) } else { Err(tr!("workspace.rows.device_not_drawn")) }
            }
            (RowRun::ItsPage, _) => Ok(()),
            (RowRun::OnPanel, row) => {
                let Some(d) = row.device() else { return Err(tr!("workspace.rows.not_on_a_panel")) };
                if self.is_on_panel(d) { Ok(()) } else { Err(tr!("workspace.rows.not_on_a_panel")) }
            }
        }
    }

    /// Whether the picked rows can be duplicated or deleted together, and why not.
    pub(crate) fn rows_edit_allowed(&mut self, run: RowRun, rows: &[Row]) -> Result<(), &'static str> {
        if run == RowRun::Delete {
            // A core picked of a cable with a type: the type keeps its cores.
            let core = self.dialogs.reports.as_ref().is_some_and(|r| r.cables.picked_core().is_some());
            let typed = self.dialogs.reports.as_ref().is_some_and(|r| r.cables.selected_typed);
            return match rows {
                [Row::Cable(..)] if core && typed => Err(tr!("shell.ribbon.a_typed_cable_keeps_its_cores")),
                [Row::Cable(..), _, ..] if core => Err(tr!("workspace.rows.pick_one_row")),
                _ => Ok(()),
            };
        }
        let ids: BTreeSet<DeviceId> = devices_of(rows).into_iter().collect();
        match self.read_doc(|doc| not_duplicated_together(doc, &ids)).flatten() {
            None => Ok(()),
            Some(NotDuplicated::SubPart) => Err(tr!("workspace.rows.a_sub_part_is_not_duplicated")),
            Some(NotDuplicated::Busbar) => Err(tr!("workspace.rows.a_busbar_is_not_duplicated")),
            Some(NotDuplicated::NoNumber) => Err(tr!("workspace.rows.no_numbered_tag")),
        }
    }

    /// What the delete of the picked rows takes with it, or the picked row's place draws, for the button's hover.
    pub(crate) fn row_goes_with(&mut self, run: Run) -> Option<String> {
        if run == Run::Shell(ShellRun::Row(RowRun::Place)) {
            let d = self.picked_row(None).ok()?.device()?;
            return self.read_doc(|doc| crate::devices::place::next_words(&ecad_electrical::devices::next_symbol::next(doc, d))).flatten();
        }
        let io = self.dialogs.reports.as_ref().map(|r| &r.io);
        let rows = match run {
            Run::Shell(ShellRun::Row(RowRun::Delete)) => self.rows_for(None).ok()?,
            Run::Shell(ShellRun::Terminals(TerminalsRun::Row(part, RowRun::Delete))) => self.rows_for(Some(part)).ok()?,
            Run::Shell(ShellRun::Plc(PlcRun::Node(PlcDo::Delete))) => self.plc_rows(io?.node()?),
            Run::Shell(ShellRun::Plc(PlcRun::Slot(PlcDo::Delete))) => self.plc_rows(io?.selected_slot()?),
            _ => return None,
        };
        let words = self.goes_with_words(&rows)?;
        Some(tr!("workspace.rows.also_goes", what = words))
    }

    /// Empty for terminals, whose own message names what went, and for cables, deleted here only while not drawn.
    fn goes_with_words(&mut self, rows: &[Row]) -> Option<String> {
        let (devices, wires) = (BTreeSet::from_iter(devices_of(rows)), wires_of(rows));
        let one = rows.len() == 1;
        let words = if !devices.is_empty() {
            self.read_doc(|doc| goes_words(&goes_with(doc, &devices), one))?
        } else if !wires.is_empty() {
            let (cables, joined) = self.read_doc(|doc| {
                let cables: BTreeSet<CableId> = wires.iter().flat_map(|w| doc.cables_of(*w)).collect();
                let tags: Vec<String> = cables.iter().map(|k| ecad_electrical::cables::cable_title(doc, *k)).collect();
                (tags, joined_to_wires(doc, &wires))
            })?;
            let tags = tag_list(&cables);
            let core = match (cables.is_empty(), one) {
                (true, _) => None,
                (_, true) => Some(tr!("workspace.rows.its_core_in", tags = tags)),
                (_, false) => Some(tr!("workspace.rows.their_cores_in", tags = tags)),
            };
            let free = match (joined, one) {
                (0, _) => None,
                (n, true) => Some(tr!("workspace.rows.n_joined_end_free", n = n as u64)),
                (n, false) => Some(tr!("workspace.rows.n_joined_to_them_end_free", n = n as u64)),
            };
            [core, free].into_iter().flatten().collect::<Vec<_>>().join("; ")
        } else {
            String::new()
        };
        (!words.is_empty()).then_some(words)
    }

    /// Run a Rows or Go to button ([`App::row_run_enabled`]).
    pub(crate) fn row_run(&mut self, run: RowRun, part: Option<TerminalsPart>) {
        if run == RowRun::Add {
            return self.add_row();
        }
        if matches!(run, RowRun::Duplicate | RowRun::Delete) {
            let Ok(rows) = self.rows_for(part) else { return };
            return if run == RowRun::Delete { self.delete_rows(&rows) } else { self.duplicate_rows(&rows) };
        }
        let Ok(row) = self.picked_row(part) else { return };
        match run {
            RowRun::Add | RowRun::Duplicate | RowRun::Delete => {}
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
            RowRun::ItsPage => {
                self.show_pages();
                match &row {
                    Row::Wire(_, go) | Row::Cable(_, go) | Row::Of(_, go) | Row::Terminal(_, _, go @ Some(_)) => {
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
                if let Some(d) = row.device() {
                    self.show_on_panel(d);
                }
            }
        }
    }

    /// Whether device `d`, or one it belongs to, is on a panel page.
    pub(crate) fn is_on_panel(&mut self, d: DeviceId) -> bool {
        self.read_doc(|doc| on_panel(doc, d).is_some()).unwrap_or(false)
    }

    /// Go to device `d` on its panel page, or to the nearest device it belongs to there.
    pub(crate) fn show_on_panel(&mut self, d: DeviceId) {
        match self.read_doc(|doc| on_panel(doc, d)).flatten() {
            Some(OnPanel::Footprint(rep)) => {
                self.show_pages();
                let _ = self.goto_symbol(rep);
            }
            Some(OnPanel::Busbar(d, page)) => {
                self.show_pages();
                let Some(p) = self.project.clone().filter(|_| self.show_page(page).is_ok()) else { return };
                let of = ecad_electrical::checks::Object::Device(d);
                if let Ok(handles) = p.read(&mut self.cad.session, |p, _| ecad_engine::checks::handles_of(p, page, of)) {
                    self.cad.session.set_selection(handles);
                }
            }
            None => {}
        }
    }

    /// Leave the list for Draw, unless a page is open beside it. Going to a panel's page then changes to Panels.
    pub(crate) fn show_pages(&mut self) {
        if self.shell.state.companion.is_none() {
            self.set_workspace(Workspace::Draw);
        }
    }

    /// Whether the list shown is grouped by a column.
    pub(crate) fn list_is_grouped(&self) -> bool {
        match (self.shell.lists, self.dialogs.reports.as_ref()) {
            (ListsView::Checks, _) => self.panel.checks.table.view.group_by().is_some(),
            (ListsView::TerminalBlocks, Some(r)) if r.strips_focus => r.strip_list.table.view.group_by().is_some(),
            (ListsView::TerminalBlocks, Some(r)) => r.connection_points.table.view.group_by().is_some(),
            _ => self.panel.devices.table.view.group_by().is_some(),
        }
    }

    /// Group the list shown by its next column that takes groups, then by none. In Terminals that is the list clicked last.
    pub(crate) fn group_next(&mut self) {
        match (self.shell.lists, self.dialogs.reports.as_mut()) {
            (ListsView::Checks, _) => {
                let c = &mut self.panel.checks;
                c.table.view.group_next(&c.source);
            }
            (ListsView::TerminalBlocks, Some(r)) if r.strips_focus => r.strip_list.table.view.group_next(&r.strip_list.source),
            (ListsView::TerminalBlocks, Some(r)) => r.connection_points.table.view.group_next(&r.connection_points.source),
            _ => {
                let d = &mut self.panel.devices;
                d.table.view.group_next(&d.source);
            }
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

    pub(crate) fn duplicate_rows(&mut self, rows: &[Row]) {
        // A spare of the same type after each: a terminal's wires are its own.
        if let Some(Row::Terminal(..)) = rows.first() {
            return self.edit_picked_positions(PositionEdit::Insert);
        }
        let params = EcadduplicateParams {
            devices: devices_of(rows),
            cables: cables_of(rows).iter().map(|k| k.hex()).collect(),
            ..EcadduplicateParams::default()
        };
        match self.call::<Ecadduplicate>(params) {
            Ok(done) => {
                self.pick_made(&done.made);
                self.ribbon.said = Some(match (rows, done.tags.as_slice()) {
                    // How a copied strip's terminals are numbered too.
                    ([Row::Strip(_)], _) => done.message,
                    (_, [tag]) => tr!("workspace.rows.made_a_copy", tag = tag.clone()),
                    (_, tags) => tr!("workspace.rows.made_copies", n = tags.len(), tags = tag_list(tags)),
                });
            }
            Err(e) => self.ribbon.said = Some(e.to_string()),
        }
    }

    /// Pick the copies in the list shown.
    fn pick_made(&mut self, made: &[Made]) {
        let devices: Vec<DeviceId> = made.iter().filter_map(|m| if let Made::Device(d) = m { Some(*d) } else { None }).collect();
        let cables: Vec<CableId> = made.iter().filter_map(|m| if let Made::Cable(k) = m { Some(*k) } else { None }).collect();
        match (self.shell.lists, devices.first()) {
            (_, None) => {}
            (ListsView::Plc, _) => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.io.pick_added();
                }
            }
            (ListsView::TerminalBlocks, Some(first)) => {
                self.show_plan(Some(*first));
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.strip_list.pick(devices);
                    r.strips_focus = true;
                }
            }
            (_, Some(first)) => {
                let first = *first;
                // The table reads the new rows before they can be picked.
                let (serial, list) = (self.seen.project_serial, &mut self.panel.devices);
                if let Some(p) = &self.project {
                    let _ = p.read(&mut self.cad.session, |p, _| list.sync(serial, p));
                }
                self.panel.devices.table.reveal(&devices);
                self.panel.devices.selected = Some(first);
            }
        }
        if let Some(r) = self.dialogs.reports.as_mut().filter(|_| !cables.is_empty()) {
            r.cables.pending_select = cables;
        }
    }

    pub(crate) fn delete_rows(&mut self, rows: &[Row]) {
        match rows {
            [Row::Terminal(..), ..] => return self.edit_picked_positions(PositionEdit::Delete),
            [Row::Cable(k, _)] => return self.delete_cable(*k),
            _ => {}
        }
        let with = self.goes_with_words(rows);
        let (devices, wires, cables) = (devices_of(rows), wires_of(rows), cables_of(rows));
        // As for one cable: a drawn one goes from its page.
        let drawn = self.read_doc(|doc| cables.iter().find_map(|k| ecad_electrical::cables::commands::cables::drawn(doc, *k))).flatten();
        if let Some(d) = drawn {
            self.ribbon.said = Some(d.words());
            return;
        }
        let what = match wires.len() {
            0 => self.read_doc(|doc| {
                let devices = devices.iter().map(|d| ecad_electrical::devices::tags::tag_words(doc, *d));
                let tags: Vec<String> = devices.chain(cables.iter().map(|k| ecad_electrical::cables::cable_title(doc, *k))).collect();
                tag_list(&tags)
            }),
            1 => Some(tr!("workspace.rows.the_wire").to_string()),
            n => Some(tr!("workspace.rows.n_wires", n = n as u64)),
        }
        .unwrap_or_default();
        let done = self.call::<Ecaddelete>(EcaddeleteParams { wires: wires.into_iter().collect(), devices, cables, ..EcaddeleteParams::default() });
        self.ribbon.said = Some(match (done, with) {
            (Err(e), _) => e.to_string(),
            (Ok(_), Some(with)) => tr!("workspace.rows.deleted_with", what = what, with = with),
            (Ok(_), None) => tr!("workspace.rows.deleted", what = what),
        });
    }

    /// The core picked in its table, else the cable; a drawn cable says where it is drawn, in its panel.
    fn delete_cable(&mut self, k: CableId) {
        let title = |t: &mut App| t.read_doc(|doc| doc.cables().contains_key(&k).then(|| ecad_electrical::cables::cable_title(doc, k))).flatten();
        let tag = title(self).unwrap_or_default();
        self.cable_remove(k);
        let gone = title(self).is_none();
        let refused = || self.dialogs.reports.as_ref().and_then(|r| r.cables.edit.refused.as_ref().map(|(why, _)| why.clone()));
        self.ribbon.said = if gone { Some(tr!("workspace.rows.deleted", what = tag)) } else { refused() };
    }
}
