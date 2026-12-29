//! Why an agent's write waits: the designer is busy, said as data. An agent reads the English
//! ([`Busy::told_to_agent`]); the Agent panel shows the looked-up words ([`Busy::shown`]). Nothing reads the
//! reason back out of its text.
//!
//! What ECAD tells an agent is English, never translated: its templates come from a `const fn`
//! ([`Said::english`]), filled without the display-time lookup.

/// What the designer is doing that holds an agent's write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Busy {
    /// In the middle of a command, by its id in capitals (`WIRE`).
    Running(String),
    /// One of ECAD's dialogs is open.
    Dialog(Dialog),
    /// Dragging on the drawing.
    Dragging,
    /// Typing at the command line.
    Typing,
    /// A cell of a table is being edited.
    Cell,
}

/// An ECAD dialog that holds agent writes while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Open,
    SaveAs,
    /// A close that would lose work asks first.
    CloseLosingWork,
    Merge,
    Renumber,
    TakeNumbersOff,
    ImportList,
    Release,
    ProjectProperties,
    PageName,
    NewPage,
    IssueRevision,
    UndoAgentSession,
    /// The questions of an update from 3D.
    UpdateFrom3d,
    /// Whether to delete an enclosure.
    DeleteEnclosure,
}

impl Dialog {
    /// The dialog's title, in English: the key the window looks up and the words an agent reads.
    pub const fn title(self) -> &'static str {
        match self {
            Dialog::Open => "Open",
            Dialog::SaveAs => "Save As",
            Dialog::CloseLosingWork => "Close",
            Dialog::Merge => "Merge",
            Dialog::Renumber => "Renumber",
            Dialog::TakeNumbersOff => "Take numbers off",
            Dialog::ImportList => "Import a list",
            Dialog::Release => "Release",
            Dialog::ProjectProperties => "Project Properties",
            Dialog::PageName => "Page name",
            Dialog::NewPage => "New page",
            Dialog::IssueRevision => "Issue revision",
            Dialog::UndoAgentSession => "Undo agent session",
            Dialog::UpdateFrom3d => "Update from 3D",
            Dialog::DeleteEnclosure => "Delete enclosure",
        }
    }
}

/// The sentences ECAD tells an agent, by kind.
#[derive(Debug, Clone, Copy)]
enum Said {
    Running,
    Dialog,
    Dragging,
    Typing,
    Cell,
    Refused,
}

impl Said {
    /// The English an agent reads, with `{name}` values.
    const fn english(self) -> &'static str {
        match self {
            Said::Running => "the designer is in the middle of {id}",
            Said::Dialog => "the designer has the {title} dialog open",
            Said::Dragging => "the designer is dragging on the drawing",
            Said::Typing => "the designer is typing a command",
            Said::Cell => "the designer is editing a cell",
            Said::Refused => "Refused: {said}; nothing was changed. Try again when they finish.",
        }
    }

    /// The English filled with `values`, never looked up.
    fn told(self, values: &[(&str, &str)]) -> String {
        values.iter().fold(self.english().to_string(), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
    }
}

impl Busy {
    /// The reason as an agent reads it: `the designer has the Merge dialog open`.
    pub fn told_to_agent(&self) -> String {
        match self {
            Busy::Running(id) => Said::Running.told(&[("id", id)]),
            Busy::Dialog(d) => Said::Dialog.told(&[("title", d.title())]),
            Busy::Dragging => Said::Dragging.told(&[]),
            Busy::Typing => Said::Typing.told(&[]),
            Busy::Cell => Said::Cell.told(&[]),
        }
    }

    /// The reason as the window shows it after "waiting for you to finish": the command's id alone
    /// (` WIRE`), else the reason in brackets, in the language shown.
    pub fn shown(&self) -> String {
        let reason = match self {
            Busy::Running(id) => return format!(" {id}"),
            Busy::Dialog(d) => crate::text::format_label(Said::Dialog.english(), &[("title", crate::text::label(d.title()).to_string())]),
            Busy::Dragging => crate::text::label(Said::Dragging.english()).to_string(),
            Busy::Typing => crate::text::label(Said::Typing.english()).to_string(),
            Busy::Cell => crate::text::label(Said::Cell.english()).to_string(),
        };
        format!(" ({reason})")
    }
}

/// Said to a write refused after it was held for the hold time, because of `busy`.
pub fn held_refusal(busy: &Busy) -> String {
    Said::Refused.told(&[("said", &busy.told_to_agent())])
}
