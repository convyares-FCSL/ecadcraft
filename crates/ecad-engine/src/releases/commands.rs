//! The release commands ([`Prerelease`], [`Release`]); the release itself is [`crate::releases::release`].

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::checks::CheckRow;
use ecad_electrical::commands::input::Said;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::defaults::print::PrintColour;
use ecad_electrical::releases::release::{Accept, Existing, Group, Provisional};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed};
use crate::commands::{in_any_page, in_project};
use crate::releases::release::{prerelease, release_issued, release_pending};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Prerelease>(), Typed::of::<Release>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("prerelease", "Pre-release Check", crate::commands::input::typed::<Prerelease>).noundo(),
        CommandSpec::new("release", "Release", crate::commands::input::typed::<Release>).noundo(),
    ]
}

/// The pre-release check of the pending revision, or of an issued one. Read only.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrereleaseParams {
    /// An issued revision (default the pending one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    /// Rows per group (50, at most 2000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Errors: the check's errors are accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept: Option<Accept>,
}

/// Whether a pre-release check is of the pending revision or an issued one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RevState {
    /// The revision to be issued next.
    Pending,
    /// A revision already issued.
    Issued,
}

/// `prerelease`'s answer: the check, grouped, and what `release` would write or refuse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PrereleaseReply {
    /// The revision, as shown.
    pub rev: String,
    /// Pending or issued.
    pub state: RevState,
    /// The check's groups that have rows, in their order.
    pub groups: Vec<CheckGroup>,
    /// How many errors.
    pub errors: usize,
    /// How many warnings.
    pub warnings: usize,
    /// How many notes.
    pub notes: usize,
    /// How many rows are ignored: they are in no group and hold nothing (`checks` lists them).
    pub ignored: u32,
    /// The checks that are off (`checkrules`): the release says nothing of them.
    pub checks_off: Vec<String>,
    /// The potentials left out of the checks on supplies and joins (`wiresettings`).
    pub potentials_not_checked: Vec<String>,
    /// How many provisional tags and wire numbers.
    pub provisional: usize,
    /// The folder the release writes, as shown.
    pub folder: Option<String>,
    /// Whether that folder exists.
    pub exists: bool,
    /// The files the release writes.
    pub writes: Vec<SlotFile>,
    /// The lists it leaves out, and why.
    pub not_included: Vec<LeftOut>,
    /// The existing folder's manifest, read back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing: Option<ExistingFolder>,
    /// What `release` would refuse (with `accept` as given).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// That nothing changed since the last issue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}
impl Reply for PrereleaseReply {}

/// One group of the pre-release check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckGroup {
    /// The group.
    pub group: Group,
    /// Its header's words.
    pub words: String,
    /// How many rows it has.
    pub count: usize,
    /// Its first rows, as `checks` answers them.
    pub rows: Vec<CheckRow>,
}

/// A file a release writes, by its slot number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SlotFile {
    /// The slot (`book`, `output-set`, a list, `checks`, `manifest`).
    pub slot: String,
    /// The file's name.
    pub file: String,
}

/// A list a release leaves out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LeftOut {
    /// The slot.
    pub slot: String,
    /// Why, in words.
    pub why: String,
}

/// An existing release folder, read back from its manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExistingFolder {
    /// Whether it holds a readable manifest.
    pub manifest: bool,
    /// When it was written.
    pub written: Option<String>,
    /// The app that wrote it.
    pub app: Option<String>,
    /// How many files its manifest lists.
    pub files: usize,
}

/// `prerelease`: the check of a revision before its release.
pub enum Prerelease {}
impl Request for Prerelease {
    const ID: &'static str = "prerelease";
    type Params = PrereleaseParams;
    type Reply = PrereleaseReply;
}

impl Command for Prerelease {
    fn run(params: PrereleaseParams, s: &mut Session) -> Result<PrereleaseReply, CmdError> {
        in_any_page(s, |p, pg| {
            p.first_file_now(pg)?;
            prerelease(p, &params).map_err(CmdError::from)
        })
    }
}

/// Issues the pending revision and writes its release folder, or with `rev` writes an issued revision's folder
/// again (recording nothing).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleaseParams {
    /// An issued revision to write again (default: issue the pending one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    /// The folder to write (default the project's release folder for the revision).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// The lists to write, by slot name, ticked or not (default: the reports ticked with `report`, and the drawn lists).
    /// `report` is the ticked reports that have no slot of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports: Option<Vec<String>>,
    /// Errors: release although the check found errors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept: Option<Accept>,
    /// Provisional items: finalise (number them first) or issue (issue as they are).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provisional: Option<Provisional>,
    /// When the folder exists: add the missing files, replace it, or keep both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing: Option<Existing>,
    /// Mono or colour (also `color` or `screen`; default the project's print setting).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Said<PrintColour>>,
    /// Draw lines with their weights (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineweights: Option<bool>,
}

/// `release`'s answer: the folder written and what is in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ReleaseReply {
    /// The revision, as shown.
    pub rev: String,
    /// The folder, as shown (its `.partial` when it could not be finished).
    pub folder: String,
    /// Whether the folder was finished.
    pub finished: bool,
    /// The files written.
    pub files: Vec<WrittenFile>,
    /// The lists left out, and why.
    pub not_included: Vec<LeftOut>,
    /// The transactions recorded (the issue; none when an issued revision is written again).
    pub transactions: Vec<u64>,
    /// Whether the project was saved.
    pub saved: bool,
    /// What to tell the person.
    pub message: String,
    /// The files against the folder that was there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare: Option<crate::releases::release::Compare>,
    /// That nothing changed since the last issue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}
impl Reply for ReleaseReply {}

/// A file a release wrote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WrittenFile {
    /// Its slot.
    pub slot: String,
    /// Its name.
    pub name: String,
    /// Its size.
    pub bytes: usize,
    /// Its SHA-256, in lowercase hex.
    pub sha256: String,
    /// Its path, as shown.
    pub path: String,
    /// The book's sheets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheets: Option<usize>,
    /// A list's rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<usize>,
    /// A list's flagged rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flagged: Option<usize>,
}

/// `release`: issue the pending revision and write its folder, or write an issued one's again.
pub enum Release {}
impl Request for Release {
    const ID: &'static str = "release";
    type Params = ReleaseParams;
    type Reply = ReleaseReply;
}

impl Command for Release {
    fn run(params: ReleaseParams, s: &mut Session) -> Result<ReleaseReply, CmdError> {
        match params.rev.clone() {
            Some(r) => {
                let reply = in_any_page(s, |p, _| release_issued(p, &params, &r, &mut |_, _| true).map_err(CmdError::from))?;
                s.echo(reply.message.clone());
                Ok(reply)
            }
            None => in_project(s, |p, pg, _| {
                p.first_file_now(pg)?;
                release_pending(p, pg, &params, &mut |_, _| true).map_err(CmdError::from)
            }),
        }
    }
}
