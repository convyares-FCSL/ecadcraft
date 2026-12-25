//! The crate's error type, [`CmdError`], and the refusals said in more than one place ([`msg`]).
//!
//! The words a person reads are each variant's `Display` text. They become a `String` only at
//! the edge: a command's result, MCP, the UI. Disk failures are not here: opening, reading and
//! saving a project file fail with the engine's `ProjectFileError`.

use std::borrow::Cow;

use ecad_model::{ModelError, Noun, ParseError};

/// Why an electrical rule or command refused.
///
/// # Semantics
/// Nothing was changed: a refused command records no transaction. Callers that only show the
/// refusal convert with `to_string()`; callers that act on it match the kind (an agent can tell
/// a missing object from a read-only project from a rule's refusal).
///
/// # Example
/// ```
/// use ecad_electrical::CmdError;
/// use ecad_model::Noun;
/// assert_eq!(CmdError::NotFound(Noun::Wire).to_string(), "No such wire.");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CmdError {
    /// The input names something the project does not have.
    #[error("No such {0}.")]
    NotFound(Noun),
    /// No project is open.
    #[error("No project is open.")]
    NoProject,
    /// The project is open read-only.
    #[error("The project is read-only.")]
    ReadOnly,
    /// The command's input does not read: a missing, mistyped or unknown parameter.
    #[error("{0}")]
    Input(Cow<'static, str>),
    /// A rule's own explanation, with the way forward where there is one.
    #[error("{0}")]
    Refused(Cow<'static, str>),
    /// One of the model's readers refused.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The model refused the ops.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// A tag another device or cable already holds, with the ways forward.
    #[error("{0}")]
    TagTaken(Box<TagTaken>),
    /// A release folder that is already there, with the ways forward.
    #[error("{0}")]
    FolderExists(Box<FolderExists>),
    /// Provisional tags or wire numbers stand in the way of an issue; `0` names them.
    #[error("{0}. Give provisional: \"finalise\" (number them first, in one transaction before the issue) or \"issue\" (issue as they are).")]
    Provisional(String),
}

/// A tag that is already held: what was typed, who holds it, and the ways forward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagTaken {
    /// The tag as typed (`-K01`).
    pub tag: String,
    /// The holder in words (`-K01 (coil, page 3)`).
    pub holder: String,
    /// `device` or `cable`: what was being tagged.
    pub noun: &'static str,
    /// `device` or `cable`: what holds the tag.
    pub holder_noun: &'static str,
    /// Whether the two can be made one: two cables, or two devices of which both or neither is a terminal strip.
    pub can_merge: bool,
    /// The next free tag of the same prefix, when there is one.
    pub next: Option<String>,
}

impl TagTaken {
    /// Whether the holder is of the same kind, so the two can swap tags.
    pub fn same_kind(&self) -> bool {
        self.noun == self.holder_noun
    }

    /// The first sentence, without the ways forward (`-K01 is used by -K01 (coil, page 3).`).
    pub fn first_sentence(&self) -> String {
        format!("{} is used by {}.", self.tag, self.holder)
    }
}

impl std::fmt::Display for TagTaken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let TagTaken { tag, holder, noun, holder_noun, next, .. } = self;
        let next = next.as_deref().unwrap_or("another tag");
        if self.same_kind() && !self.can_merge {
            write!(f, "{tag} is used by {holder}. Give conflict: \"swap\" (exchange the two tags) or \"next\" (use {next}).")
        } else if self.same_kind() {
            write!(
                f,
                "{tag} is used by {holder}. Give conflict: \"swap\" (exchange the two tags), \"merge\" (make this the same {noun}) or \"next\" (use {next})."
            )
        } else {
            write!(f, "{tag} is used by {holder}. It is a {holder_noun}, so only conflict: \"next\" (use {next}) works.")
        }
    }
}

/// A release folder that is already there: where, how it compares, and where Replace moves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderExists {
    /// The folder, as shown.
    pub folder: String,
    /// How its files compare with the release's, in words.
    pub compare: String,
    /// Where Replace moves the old folder, as shown.
    pub replaced_to: String,
}

impl std::fmt::Display for FolderExists {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let FolderExists { folder, compare, replaced_to } = self;
        write!(
            f,
            "{folder} exists ({compare}). Give existing: \"add-missing\", \"replace\" (the old folder is moved to {replaced_to}) or \"keep-both\"."
        )
    }
}

impl CmdError {
    /// A rule's refusal in words.
    pub fn refused(why: impl Into<Cow<'static, str>>) -> Self {
        CmdError::Refused(why.into())
    }

    /// An input that does not read, in words.
    pub fn input(why: impl Into<Cow<'static, str>>) -> Self {
        CmdError::Input(why.into())
    }
}

/// The edge: a refusal shown as text.
impl From<CmdError> for String {
    fn from(e: CmdError) -> String {
        e.to_string()
    }
}

/// Refusals said in more than one place, so their words live once. Something the input names that
/// the project does not have is [`CmdError::NotFound`], not a message here.
pub mod msg {
    /// `setprop` of a wire number on one conductor.
    pub const USE_WIRENUMBER: &str = "use wirenumber: a wire number belongs to the whole net";
    /// `setprop` of a potential on one conductor.
    pub const USE_POTENTIAL: &str = "use potential: a potential belongs to the whole net";
    /// A potential's colour or cross-section.
    pub const CATEGORY_COLOURS: &str = "Colour and cross-section are set on wire categories now (setstyle {catalogue: \"wire\"}).";
    /// `joinwires` where nothing meets.
    pub const NO_ENDS_TO_JOIN: &str = "There are no wire ends to join here.";
    /// A wire-number command on a net without a wire.
    pub const NO_NUMBER_TO_FIX: &str = "That net has no number to fix yet.";
    /// A folder name that does not read.
    pub const FOLDER_NAME: &str = "A folder name is 1 to 100 characters, with no control characters.";
    /// A page title that does not read.
    pub const PAGE_TITLE: &str = "`title` must be a non-empty string of at most 200 characters";
}
