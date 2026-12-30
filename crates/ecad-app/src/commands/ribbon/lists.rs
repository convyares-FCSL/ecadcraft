//! The buttons and groups every list has.
//!
//! Every list has its groups in one order, so that a button is found in the same place on each: Rows, Go to, the list's own,
//! Show, Data, Report. A list that a page shows already has a second set, with Update page.

use super::*;
use crate::commands::reach::{self, Reach};
use serde::{Deserialize, Serialize};

/// What a button does to the row picked in the list shown ([`crate::workspace::rows`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowRun {
    /// Add a row: draw a device, or make a strip or a cable that is not drawn yet.
    Add,
    /// Place the next symbol of the device picked.
    Place,
    /// Another row like the one picked.
    Duplicate,
    /// Delete what the row is, in one undo step.
    Delete,
    /// Go to the page it is drawn on.
    ItsPage,
    /// Go to its place on the panel layout page.
    OnPanel,
}

impl RowRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            // A cable is `cablenew`, a strip `stripnew`.
            RowRun::Add | RowRun::Place => Command("place"),
            // A terminal is `stripposition`.
            RowRun::Duplicate => Command("ecadduplicate"),
            // A cable is `cableremove`, a terminal `stripposition`.
            RowRun::Delete => Command("ecaddelete"),
            RowRun::ItsPage | RowRun::OnPanel => Window(reach::GO_TO),
        }
    }
}

/// What an Export button makes of the rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableExport {
    /// CSV: on the clipboard, or the Parts list as a file.
    #[default]
    Copy,
    /// An Excel workbook.
    Excel,
}

/// One check after another.
pub(crate) const STEP: Group = g(
    "Go",
    3,
    &[
        b("Previous", Icon::ChevronLeft, Some("check.previous"), Run::Shell(ShellRun::StepCheck(false))),
        b("Next", Icon::ChevronRight, Some("check.next"), Run::Shell(ShellRun::StepCheck(true))),
    ],
    &[],
);

pub(crate) const ADD_ROW: Button = b("Add", Icon::Plus, None, Run::Shell(ShellRun::Row(RowRun::Add)));

pub(crate) const DUPLICATE_ROW: Button = b("Duplicate", Icon::Duplicate, Some("action.duplicate"), Run::Shell(ShellRun::Row(RowRun::Duplicate)));

pub(crate) const DELETE_ROW: Button = b("Delete", Icon::Delete, Some("action.delete"), Run::Shell(ShellRun::Row(RowRun::Delete)));

pub(crate) const SHOW: Group = g(
    "Show",
    3,
    &[b("Group", Icon::Number, None, Run::Shell(ShellRun::TableGroup)), b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns))],
    &[],
);

/// [`SHOW`] of a list that is grouped from its own head, or not at all.
pub(crate) const SHOW_COLUMNS: Group = g("Show", 2, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns))], &[]);

/// The shown rows as a file: its list has CSV and Excel.
pub(crate) const EXPORT: Button = b("Export", Icon::Share, None, Run::Menu(Menu::Export));

pub(crate) const TABLE_CSV: Button = b("CSV", Icon::Share, None, Run::Shell(ShellRun::TableExport(TableExport::Copy)));

pub(crate) const TABLE_EXCEL: Button = b("Excel", Icon::Table, None, Run::Shell(ShellRun::TableExport(TableExport::Excel)));

/// A list that only goes out.
pub(crate) const DATA: Group = g("Data", 2, &[EXPORT], &[]);

const ITS_PAGE: Button = b("Its page", Icon::GoTo, None, Run::Shell(ShellRun::Row(RowRun::ItsPage)));

pub(crate) const ON_PANEL: Button = b("On panel", Icon::Rectangle, None, Run::Shell(ShellRun::Row(RowRun::OnPanel)));

pub(crate) const GO_TO: Group = g("Go to", 3, &[ITS_PAGE, ON_PANEL], &[]);

/// [`GO_TO`] of a list whose rows are on no panel: wires, cables and checks.
pub(crate) const GO_TO_PAGE: Group = g("Go to", 3, &[ITS_PAGE], &[]);

/// A table as a page of the book: this is its report.
pub(crate) const REPORT_GROUP: Group = g("Report", 1, &[ADD_PAGE, LABELS], &[]);

pub(crate) const ADD_PAGE: Button = b("Add to project", Icon::NewPage, None, Run::Shell(ShellRun::TableAddPage));

/// [`REPORT_GROUP`] of a list that a page shows already; Add to project is in its list, for another page.
pub(crate) const REPORT_UPDATE: Group = g("Report", 1, &[b("Update page", Icon::NewPage, None, Run::Shell(ShellRun::TableUpdatePage)), LABELS], &[]);

/// The labels of the whole project, for the label printer.
pub(crate) const LABELS: Button = b("Labels", Icon::Number, None, Run::Shell(ShellRun::Labels));

/// A list that is read only (Terminals ▸ Terminal list and Wiring ▸ Connectors): its row's drawing, the list and its page.
pub(crate) const PLAIN: &[Group] = &[GO_TO, SHOW_COLUMNS, DATA, REPORT_GROUP];

/// [`PLAIN`] once a page shows the list.
pub const PLAIN_ON_PAGE: &[Group] = &[GO_TO, SHOW_COLUMNS, DATA, REPORT_UPDATE];
