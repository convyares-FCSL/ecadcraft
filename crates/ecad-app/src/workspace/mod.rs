//! The column sets on `ecad-widgets`'s one table: each
//! manager is a [`ecad_widgets::table::TableSource`] over a kept model plus the table's state, never a
//! panel of its own.
//!
//! - [`crate::checks::list`]: Checks (read-mostly): severity, message, object, page (a go-to) and fixes.
//! - [`crate::devices::list`]: Devices: tag and description set here, function, location, symbol, pages, part
//!   and state read.
//! - [`crate::terminal_strips::plan`]: the terminal manager, mirrored (inside | strip | outside).
//! - [`crate::plc::list`]: Lists ▸ PLC: node chips, tiles, the channel table.
//! - [`crate::wires::list`], [`crate::cables::list`]: the Project ▸ Wires and Cables tabs over the report models
//!   ([`crate::reports::report`]); [`crate::reports::list`]: Project ▸ Reports' list round today's Reports window.
//! - [`rows`]: the ribbon's Rows and Go to, on the row picked in whichever list is shown.
//! - [`frame`]: the Project workspace: the tab strip, the head's
//!   actions, each tab's body and the foot; [`detail`]: its right panel, the selected item.
//!
//! The Project workspace ([`frame`]) places each view; the Project panel's Checks and Devices
//! tabs ([`crate::checks::panel`], [`crate::devices::panel`]) and Reports ▸ Terminals
//! ([`crate::reports::panel`]) call the same views.
//!
//! Each view keeps an update map: a full rebuild only on first show, reload or a feed
//! that rolled over; otherwise only the keys a commit touched are patched.

pub mod detail;
pub mod frame;
pub(crate) mod panels;
pub(crate) mod part_type;
pub(crate) mod rows;
pub(crate) mod user_fields;

use crate::pages::project_panel::Action;

/// The list views (Lists ▸ …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Checks,
    Devices,
    TerminalBlocks,
    /// Lists ▸ PLC (the I/O list).
    Plc,
}

/// What a list view asks the app for.
#[derive(Debug, Clone, PartialEq)]
pub enum ListAction {
    /// A Project panel action (go to a check or symbol, a fix, a device property).
    Panel(Action),
    /// Run this command line (a terminal plan edit); its refusal goes back to the view.
    Run(String),
    /// Show this page, centred on this point.
    GoTo(ecad_model::PageId, ecad_model::Pt),
    /// Join the open end of a line drawn from a terminal ([`App::join_open_end`]).
    JoinEnd(ecad_electrical::terminal_strips::strip_model::OpenLine),
    /// These cells of terminals went on the clipboard ([`App::terminals_copied`]).
    Copied(String),
    /// Do this on the strips or terminals picked in Terminals \u{25b8} Strips; what it opens, it opens at the place.
    Terminals(crate::commands::ribbon::TerminalsRun, Option<eframe::egui::Pos2>),
    /// Say this in the status line (the command line's echo).
    Say(String),
    /// Lists ▸ PLC's own steps, answered by the view ([`crate::plc::list::IoView::handle`]).
    Tile(usize),
    Chip(usize),
    Scope(bool),
    Reveal(crate::plc::list::IoKey),
    /// Show this page at the slot's first drawing on it.
    GoToSlot(ecad_model::PageId, Option<ecad_model::DeviceId>),
    /// The Checks screen, filtered to this device.
    ChecksOf(ecad_model::DeviceId),
    /// Ask what to add in this free slot.
    PlaceSlot(u32),
    /// Add the node or slot asked for as this PLC type.
    AddType(String),
    /// Ask what heads a new node, Import an I/O
    /// list, Export PLC variables, the path row's OK, and unfold the free channels.
    AddNode,
    ImportVariables,
    /// Make PLC variables for the picked slot's channels.
    MakeVariables,
    /// Pick this tile too, or no longer; `to`, every tile from the picked one up to it.
    PickTile {
        tile: usize,
        to: bool,
    },
    /// Show the picked node in Properties, at its addresses.
    NodeAddresses,
    /// Ask what to add in the node's first free place.
    AddSlot,
    ExportVariables,
    PathOk,
    Unfold,
}

/// The views' state, for the shell's slots.
#[derive(Debug)]
pub struct Lists<'a> {
    pub checks: &'a mut crate::checks::panel::ChecksPanel,
    pub devices: &'a mut crate::devices::panel::DevicesPanel,
    pub connection_points: &'a mut crate::terminal_strips::plan::TerminalStripPlanView,
    pub io: &'a mut crate::plc::list::IoView,
}

/// Draw list view `tab` (one call per view). `writable`: the
/// project can be written (fixes and edits are offered).
pub fn show(ui: &mut eframe::egui::Ui, tab: Tab, lists: Lists<'_>, writable: bool) -> Vec<ListAction> {
    match tab {
        Tab::Checks => lists.checks.show(ui, writable).into_iter().map(ListAction::Panel).collect(),
        Tab::Devices => lists.devices.show(ui, writable).into_iter().map(ListAction::Panel).collect(),
        Tab::TerminalBlocks => lists.connection_points.show(ui, writable),
        Tab::Plc => lists.io.show(ui).into_iter().filter_map(|a| lists.io.handle(a)).collect(),
    }
}

/// A table's own export: Copy as CSV, and Ctrl+C on the rows picked, put the rows on the clipboard and say so in the bottom
/// bar; Save as Excel opens its dialog.
pub(crate) fn export(ui: &eframe::egui::Ui, what: ecad_widgets::table::export::Export) {
    let csv = match what {
        ecad_widgets::table::export::Export::Copy(csv) => csv,
        ecad_widgets::table::export::Export::Cells(cells, rows) => {
            ui.ctx().copy_text(cells);
            return crate::shell::status_bar::say(ui.ctx(), &ecad_text_macros::tr!("workspace.rows_copied", n = rows as u64));
        }
        ecad_widgets::table::export::Export::Excel(grid) => return crate::lists::excel_dialog::ask(ui.ctx(), grid),
    };
    let rows = csv.lines().count().saturating_sub(1);
    copy_csv(ui.ctx(), csv, rows);
}

/// Put `csv` with `rows` rows on the clipboard, and say so.
pub(crate) fn copy_csv(ctx: &eframe::egui::Context, csv: String, rows: usize) {
    ctx.copy_text(csv);
    crate::shell::status_bar::say(ctx, &ecad_text_macros::tr!("workspace.csv_copied", n = rows as u64));
}
