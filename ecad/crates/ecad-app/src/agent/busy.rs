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
    /// One of CADCraft's own dialogs is open (Options, Layer Properties…), by the name CADCraft gives it.
    CadDialog(String),
    /// Dragging on the drawing.
    Dragging,
    /// Typing at the command line.
    Typing,
}

/// An ECAD dialog that holds agent writes while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Open,
    SaveAs,
    SaveChanges,
    Merge,
    Renumber,
    Release,
    ProjectProperties,
    PageName,
    IssueRevision,
    UndoAgentSession,
    /// Recover unsaved work? (the recovery journal's offer when a project opens).
    RecoverUnsavedWork,
}

impl Dialog {
    /// The dialog's title, in English: the key the window looks up and the words an agent reads.
    pub const fn title(self) -> &'static str {
        match self {
            Dialog::Open => "Open",
            Dialog::SaveAs => "Save As",
            Dialog::SaveChanges => "Save changes",
            Dialog::Merge => "Merge",
            Dialog::Renumber => "Renumber",
            Dialog::Release => "Release",
            Dialog::ProjectProperties => "Project Properties",
            Dialog::PageName => "Page name",
            Dialog::IssueRevision => "Issue revision",
            Dialog::UndoAgentSession => "Undo agent session",
            Dialog::RecoverUnsavedWork => "Recover unsaved work",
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
    NotWriter,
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
            Said::NotWriter => "another agent ({writer}) is changing this project; this session can read",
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
            Busy::CadDialog(name) => Said::Dialog.told(&[("title", name)]),
            Busy::Dragging => Said::Dragging.told(&[]),
            Busy::Typing => Said::Typing.told(&[]),
        }
    }

    /// The reason as the window shows it after "waiting for you to finish": the command's id alone
    /// (` WIRE`), else the reason in brackets, in the language shown.
    pub fn shown(&self) -> String {
        let reason = match self {
            Busy::Running(id) => return format!(" {id}"),
            Busy::Dialog(d) => crate::text::format_label(Said::Dialog.english(), &[("title", crate::text::label(d.title()).to_string())]),
            Busy::CadDialog(name) => crate::text::format_label(Said::Dialog.english(), &[("title", name.clone())]),
            Busy::Dragging => crate::text::label(Said::Dragging.english()).to_string(),
            Busy::Typing => crate::text::label(Said::Typing.english()).to_string(),
        };
        format!(" ({reason})")
    }
}

/// Said to a write by a session that is not the writer.
pub fn not_writer(writer: &str) -> String {
    Said::NotWriter.told(&[("writer", writer)])
}

/// Said to a write refused after it was held for the hold time, because of `busy`.
pub fn held_refusal(busy: &Busy) -> String {
    Said::Refused.told(&[("said", &busy.told_to_agent())])
}
