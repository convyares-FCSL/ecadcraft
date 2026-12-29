//! Release's tabs: Publish, Revisions and Checks.

use super::devices::DEVICES;
use super::lists::{DATA, GO_TO_PAGE, LABELS, SHOW, STEP};
use super::*;
use crate::commands::reach::Reach;
use crate::shell::LeftTab;

/// What a Publish \u{25b8} Revisions ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevisionRun {
    /// Issue the pending revision without a release (the Revisions window asks first).
    Issue,
    /// Show the picked issued revision read-only.
    Reopen,
    /// Open the picked revision's release folder.
    OpenFolder,
    /// List and mark what changed since the picked revision, or since the last one issued.
    Compare,
    /// Draw revision clouds round what changed since the last one issued.
    Clouds,
}

impl RevisionRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            RevisionRun::Issue => Command("issuerevision"),
            RevisionRun::Reopen => Command("openrevision"),
            RevisionRun::OpenFolder => Window("opens the release folder in the operating system's file manager"),
            RevisionRun::Compare => Command("comparerevisions"),
            RevisionRun::Clouds => Command("cloudchanges"),
        }
    }
}

/// What a Publish ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishRun {
    /// Make an output set, copy the one shown, type its name, or delete it.
    NewSet,
    DuplicateSet,
    RenameSet,
    DeleteSet,
    /// Tick every page of the set.
    TickAll,
    /// Tick only the pages changed since the last issued revision.
    ChangedOnly,
    /// Open Release for the pending revision.
    Release,
    /// Export the ticked pages as PDF, or as DXF, as the right side's Export does.
    ExportPdf,
    ExportDxf,
    /// Open the Print window on the ticked pages.
    Print,
}

impl PublishRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            PublishRun::NewSet | PublishRun::DuplicateSet | PublishRun::RenameSet => Command("outputset"),
            PublishRun::DeleteSet => Command("outputsetremove"),
            PublishRun::TickAll | PublishRun::ChangedOnly => Window("ticks the pages to print; printbook and exportdxf take the pages"),
            PublishRun::Release => Command("release"),
            PublishRun::ExportPdf => Command("printbook"),
            PublishRun::ExportDxf => Command("exportdxf"),
            PublishRun::Print => Command("print"),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Publish => OUTPUT,
        Tab::Revisions => REVISIONS,
        Tab::Checks => CHECK_LIST,
        _ => DEVICES,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[OUTPUT, REVISIONS, CHECK_LIST];

/// Release ▸ Checks: a check is found, not made, and is on no page of the book.
const CHECK_LIST: &[Group] = &[STEP, GO_TO_PAGE, SHOW, DATA];

const OUTPUT: &[Group] = &[
    g(
        "Sets",
        0,
        &[
            b("New set", Icon::Plus, None, Run::Shell(ShellRun::Publish(PublishRun::NewSet))),
            b("Duplicate", Icon::Duplicate, None, Run::Shell(ShellRun::Publish(PublishRun::DuplicateSet))),
            b("Rename", Icon::Edit, None, Run::Shell(ShellRun::Publish(PublishRun::RenameSet))),
            b("Delete", Icon::Delete, None, Run::Shell(ShellRun::Publish(PublishRun::DeleteSet))),
        ],
        &[],
    ),
    g(
        "Pages",
        3,
        &[
            b("Tick all", Icon::Checks, None, Run::Shell(ShellRun::Publish(PublishRun::TickAll))),
            b("Changed only", Icon::Filter, None, Run::Shell(ShellRun::Publish(PublishRun::ChangedOnly))),
        ],
        &[],
    ),
    g(
        "Export",
        4,
        &[
            b("PDF", Icon::Share, None, Run::Shell(ShellRun::Publish(PublishRun::ExportPdf))),
            b("Print", Icon::Share, None, Run::Shell(ShellRun::Publish(PublishRun::Print))),
            b("DXF", Icon::Share, None, Run::Shell(ShellRun::Publish(PublishRun::ExportDxf))),
            LABELS,
        ],
        &[],
    ),
];

/// Publish \u{25b8} Revisions: the pending revision is typed in its row; these act on it or on the picked one.
const REVISIONS: &[Group] = &[
    g(
        "Pending",
        3,
        &[
            b("Release", Icon::Checks, None, Run::Shell(ShellRun::Publish(PublishRun::Release))),
            b("Issue", Icon::Number, None, Run::Shell(ShellRun::Revision(RevisionRun::Issue))),
        ],
        &[],
    ),
    g(
        "Issued",
        2,
        &[
            b("Reopen", Icon::Eye, None, Run::Shell(ShellRun::Revision(RevisionRun::Reopen))),
            b("Open folder", Icon::Folder, None, Run::Shell(ShellRun::Revision(RevisionRun::OpenFolder))),
        ],
        &[],
    ),
    g(
        "History",
        1,
        &[
            b("History", Icon::History, None, Run::Shell(ShellRun::Panel(LeftTab::History))),
            b("Compare", Icon::History, None, Run::Shell(ShellRun::Revision(RevisionRun::Compare))),
            b("Cloud what changed", Icon::Cloud, None, Run::Shell(ShellRun::Revision(RevisionRun::Clouds))),
        ],
        &[],
    ),
];
