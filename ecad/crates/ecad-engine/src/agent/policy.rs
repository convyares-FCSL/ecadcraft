//! What an agent may run through `execute`: an allowlist.
//!
//! # Semantics
//! - **Offered** ([`offered`]): ECAD's own commands ([`crate::commands::specs`]) and a short, reviewed
//!   list of CADCraft drawing commands ([`crate::agent::upstream`]), each marked [`Offered::Read`]
//!   or [`Offered::Write`]. Every other command is refused in every mode, before it reaches the
//!   engine.
//! - **Never** ([`NEVER_COMMANDS`]): the file, document and process commands, named so that they stay
//!   refused even if one were offered by mistake: opening, creating, closing and saving under
//!   another name stay with the person who started the server, nothing reads or writes other files,
//!   and no LISP runs. Every command CADCraft classifies as touching files is here. Saving the
//!   project is the `save` tool.
//! - **Writes off** (no `--write`, or the project opened read-only): only commands that read run
//!   ([`is_read_command`], and the reading forms of [`reads_only`]); a write is refused before it
//!   reaches the engine, so the head never moves.
//! - **Writes on:** an offered command runs through the engine exactly as for a person (ECAD's owner
//!   refuses or records it).
//! - Parameters naming a file ([`FILE_KEYS`], or a file key a generic command declares) are refused
//!   in every mode, whatever the command: a second fence behind the allowlist.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde_json::Value;

use crate::agent::upstream;

/// What an offered command does to the project, as `list_commands` marks it (`"agent"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offered {
    /// It records nothing, whatever its parameters: it runs with writes off.
    Read,
    /// It may record a transaction: it runs only with writes on (some forms only read, see
    /// [`reads_only`]).
    Write,
}

impl Offered {
    /// The word `list_commands` shows: `read` or `write`.
    pub const fn word(self) -> &'static str {
        match self {
            Offered::Read => "read",
            Offered::Write => "write",
        }
    }
}

/// ECAD session commands that change nothing in the project or its files, allowed with writes
/// off. A generic command says so in its declaration instead, and an offered CADCraft command in
/// its entry ([`is_read_command`]).
pub(crate) const READ_COMMANDS: &[&str] = &[
    "ecadinspect",
    // Navigation between the project's pages: opens or shows a page, records nothing.
    "openpage",
    // Cable references: going to the other end opens or shows its page and selects
    // it, and records nothing.
    "cablegoto",
    // Cross-references: going to a reference opens or shows its page and records
    // nothing.
    "refgoto",
    // An issued revision opened read-only is a session view; nothing is recorded.
    "openrevision",
    "closerevision",
    // The History graph, steps, a point's details, the branch list, and a point
    // shown read-only, read the project or open a session view; nothing is recorded.
    "history",
    "steps",
    "pointinfo",
    "branches",
    "showpoint",
    "closepoint",
    // The reports and the printed book read the project and record nothing (a `path`
    // is refused in every mode, as for `plot` and `export`: `printbook` then returns the PDF as
    // base64 data); `reports` only asks the desktop app to open its window.
    "printbook",
    "reports",
    // DXF export reads the project and records nothing; its `folder` is refused in every mode,
    // so `exportdxf` then returns the files as base64 data.
    "exportdxf",
    // The pre-release check reads the project and records nothing.
    "prerelease",
    // Show Hidden Text is a display state (like a cable view) and records nothing.
    "hiddentext",
    // The panel exchange file for a 3D program reads one enclosure and records nothing (a `path` is
    // refused in every mode: the reply then holds the file as data).
    "panelexport",
    // A drawing from 3D's status reads the project and its files and records nothing.
    "underlayinfo",
];

/// Commands whose form with no fields only reads: `pageprops {page?}` and
/// `projectprops {}`: `numbering {}`: `textstyle {}`.
const READ_WITHOUT_FIELDS: &[(&str, &[&str])] = &[
    ("pageprops", &["page"]),
    ("projectprops", &[]),
    ("numbering", &[]),
    ("textstyle", &[]),
    ("standard", &[]),
    // `titleblock {id, sheet?}` reads one frame and its block.
    ("titleblock", &["id", "sheet"]),
    // `folderprops {folder}` reads a folder's start number.
    ("folderprops", &["folder"]),
    // `conflicts {}` lists the waiting conflicts.
    ("conflicts", &[]),
];

/// Commands whose form with `preview: true` only reads (the merge preview:
/// the Renumber and Finalise previews).
const READ_WITH_PREVIEW: &[&str] = &["merge", "renumber", "finalise"];

/// Commands whose form naming an issued revision records nothing (`release {rev}`
/// writes that revision's folder again, beside the project, and never issues; it refuses a `rev`
/// that is not issued). Its `folder` is a file key, refused in every mode.
const READ_WITH_REV: &[&str] = &["release"];

/// Commands whose form with `dry_run: true` only reads (what an import would set).
const READ_WITH_DRY_RUN: &[&str] = &["plcimport"];

/// Whether command `id` only reads, whatever its parameters: a session command in
/// [`READ_COMMANDS`], a generic command that declares it, or an offered CADCraft command marked so.
pub fn is_read_command(id: &str) -> bool {
    READ_COMMANDS.contains(&id) || crate::commands::declared_read(id) || upstream::offered(id) == Some(Offered::Read)
}

/// Every command that only reads, whatever its parameters ([`is_read_command`]).
pub fn read_commands() -> Vec<&'static str> {
    let upstream_reads = upstream::UPSTREAM_COMMANDS.iter().filter(|(_, o)| *o == Offered::Read).map(|(c, _)| *c);
    READ_COMMANDS.iter().copied().chain(crate::commands::declared_reads()).chain(upstream_reads).collect()
}

/// Whether `id` is one of ECAD's own commands ([`crate::commands::specs`]).
pub fn is_ecad_command(id: &str) -> bool {
    static IDS: OnceLock<BTreeSet<&'static str>> = OnceLock::new();
    IDS.get_or_init(|| crate::commands::specs().iter().map(|c| c.id).collect()).contains(id)
}

/// What command `id` (its canonical id) does for an agent, or `None` when agents may not run it:
/// one of [`NEVER_COMMANDS`], or neither ECAD's nor an offered CADCraft command.
pub fn offered(id: &str) -> Option<Offered> {
    if NEVER_COMMANDS.contains(&id) {
        return None;
    }
    if is_ecad_command(id) {
        return Some(if is_read_command(id) { Offered::Read } else { Offered::Write });
    }
    upstream::offered(id)
}

/// Whether `id` with `params` only reads ([`READ_WITHOUT_FIELDS`], [`READ_WITH_PREVIEW`],
/// [`READ_WITH_REV`], [`READ_WITH_DRY_RUN`]).
pub fn reads_only(id: &str, params: &Value) -> bool {
    READ_WITHOUT_FIELDS.iter().any(|(c, keep)| *c == id && params.as_object().is_none_or(|o| o.keys().all(|k| keep.contains(&k.as_str()))))
        || (READ_WITH_PREVIEW.contains(&id) && params.get("preview").and_then(Value::as_bool) == Some(true))
        || (READ_WITH_DRY_RUN.contains(&id) && params.get("dry_run").and_then(Value::as_bool) == Some(true))
        || (READ_WITH_REV.contains(&id)
            && params.get("rev").is_some_and(Value::is_string)
            // Replace moves a folder on disk aside: a write, never with writes off.
            && params.get("existing").and_then(Value::as_str).is_none_or(|e| e.trim() != "replace"))
}

/// Commands an agent never runs: files, documents, LISP and the process. The project is opened by
/// the person who starts the server; saving is the `save` tool (only with `--write`). Every command
/// CADCraft lists as touching files (`file_access::commands::FILES`) or refuses under automation
/// roots (`REFUSED`) is here; a test checks it after each upstream sync.
pub const NEVER_COMMANDS: &[&str] = &[
    // Opening, creating, closing and saving documents.
    "open",
    "new",
    "close",
    "closeall",
    "qsave",
    "saveas",
    "recover",
    "drawingrecovery",
    "reinit",
    // WHOHAS reads the lock files beside other drawings.
    "whohas",
    // Other files in or out: import, export, print, publish, compare, data links.
    "import",
    "export",
    "exportpdf",
    "plot",
    "plotwindow",
    "-plot",
    "publish",
    "pdfbook",
    "pdfimport",
    "preview",
    "tableexport",
    "compare",
    "compareexport",
    "compareclose",
    "dataextraction",
    "datalink",
    "datalinkupdate",
    "eattext",
    "share",
    "layout",
    "layout.saveas",
    "pagesetup",
    "-pagesetup",
    "plotstyle",
    "plottermanager",
    "-plottermanager",
    "stylesmanager",
    // Blocks, references, images and patterns from files.
    "wblock",
    "-wblock",
    "insert",
    "minsert",
    "xref",
    "-xref",
    "xattach",
    "attach",
    "xopen",
    "refedit",
    "refclose",
    "xbind",
    "image",
    "imageattach",
    "blocklibrary",
    "blocklibraries",
    "blocklibimport",
    "hatch",
    "hatch.patterns",
    "-hatch",
    "linetype",
    "-linetype",
    // Scripts and LISP: they run anything, outside the commands ECAD records.
    "script",
    "lisp",
    "appload",
    // Settings of the person or the program; SETVAR also sets the path variables.
    "options",
    "aliasedit",
    "setvar",
    // AUDIT rewrites the drawing outside ECAD's commands; its log setting writes a file.
    "audit",
    // An agent never turns its own access on, widens it or moves the port.
    "agentaccess",
    // The person's own controls of the agent session: never an agent's, its read included.
    "agentsession",
];

/// Said when an agent asks for `agentaccess`.
pub const AGENT_ACCESS: &str = "Refused: Agent access is set by the person in the ECAD window. Nothing was changed.";

/// Said when an agent asks for `agentsession`.
pub const AGENT_SESSION: &str =
    "Refused: the agent session's controls (pause, disconnect, undo) are the person's, in the ECAD window. Nothing was changed.";

/// Parameter names that name a file on disk.
pub(crate) const FILE_KEYS: &[&str] = &["path", "file", "patternFile", "template", "folder", "output", "map_path", "dxf_path"];

/// Commands whose file-named parameter is not a file.
const PATH_IS_NOT_A_FILE: &[&str] = &[
    // `folder` names a folder of pages, never a file.
    "newpage",
    "movepage",
    "newfolder",
    "renamefolder",
    "movefolder",
    "deletefolder",
    // A folder's start number, and Renumber pages in one folder.
    "folderprops",
    "renumberpages",
];

/// Said when one call asks for several undo or redo steps.
pub fn one_step(id: &str) -> String {
    format!(
        "Refused: {} takes one step per call here (no count above 1, no `mode: back`, no `all`): each call may record \
         at most one transaction. Call it once per step. Nothing was changed.",
        id.to_ascii_uppercase()
    )
}

/// Whether `params` asks UNDO, REDO or MREDO for more than one step (a count above 1, or one
/// that is not a plain number; UNDO's `back` mode; MREDO's `all`).
fn several_steps(id: &str, params: &Value) -> bool {
    if !matches!(id, "undo" | "redo" | "mredo" | "u") {
        return false;
    }
    let count = params.get("count").filter(|v| !v.is_null());
    let counted = count.is_some_and(|c| c.as_f64().is_none_or(|n| n.is_nan() || n > 1.0));
    let back = id == "undo" && params.get("mode").and_then(Value::as_str).is_some_and(|m| m.eq_ignore_ascii_case("back"));
    let all = id == "mredo" && params.get("all").is_some_and(|v| !v.is_null() && v != &Value::Bool(false));
    counted || back || all
}

/// Said when a write is refused because the server was started without `--write`.
pub const WRITES_OFF: &str = "Refused: this ECAD MCP server is read-only (started without --write). \
Nothing was changed. Restart it with --write to let the agent edit and save the project.";

/// Said when the command is refused in every mode.
pub fn never(id: &str) -> String {
    if id == "agentaccess" {
        return AGENT_ACCESS.into();
    }
    if id == "agentsession" {
        return AGENT_SESSION.into();
    }
    format!(
        "Refused: {} is not available to agents. Opening, creating, closing and saving projects under another name, \
         and reading or writing other files, stay with the person who started the server; save the project with the \
         `save` tool. Nothing was changed.",
        id.to_ascii_uppercase()
    )
}

/// Said when the command is neither ECAD's nor an offered CADCraft command.
pub fn not_offered(id: &str) -> String {
    format!(
        "Refused: {} is not available to agents. Agents run ECAD's commands and a short list of drawing commands; \
         list_commands shows them, each marked read or write. Nothing was changed.",
        id.to_ascii_uppercase()
    )
}

/// Said when `id` names no command at all, with the offered commands it may mean (`near`).
pub fn no_such_command(id: &str, near: &[&str]) -> String {
    let hint = match near {
        [] => String::new(),
        [one] => format!(" Did you mean {one}?"),
        many => format!(" Did you mean one of {}?", many.join(", ")),
    };
    format!("Refused: {} is not a command.{hint} list_commands shows the commands agents run. Nothing was changed.", id.to_ascii_uppercase())
}

/// The offered command ids `id` may mean: those holding its letters in order (`termlabel` →
/// `terminalblocklabel`), shortest first, at most three. Ids under three letters match nothing.
pub fn near_commands<'a>(id: &str, ids: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let want = id.to_ascii_lowercase();
    if want.chars().count() < 3 {
        return Vec::new();
    }
    let holds = |c: &str| {
        let mut rest = c.chars();
        want.chars().all(|w| rest.any(|x| x == w))
    };
    let mut near: Vec<&str> = ids.into_iter().filter(|c| offered(c).is_some() && holds(c)).collect();
    near.sort_by_key(|c| (c.len(), *c));
    near.dedup();
    near.truncate(3);
    near
}

/// Said when the project opened read-only (`why` from the file layer).
pub(crate) fn project_read_only(why: &str) -> String {
    format!("Refused: the project opened read-only ({why}). Nothing was changed.")
}

/// Said when a parameter names a file.
pub(crate) fn file_key(id: &str, key: &str) -> String {
    format!(
        "Refused: `{key}` names a file; agents cannot read or write files through {} (save the project with the `save` \
         tool). Nothing was changed.",
        id.to_ascii_uppercase()
    )
}

/// Why the agent may not run a command, in the words [`check`]'s callers show.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// Parameter `key` of `command` names a file.
    #[error("{}", file_key(.command, .key))]
    FileKey { command: String, key: String },
    /// The command is never offered to agents.
    #[error("{}", never(.0))]
    Never(String),
    /// The command is not among those offered to agents.
    #[error("{}", not_offered(.0))]
    NotOffered(String),
    /// The command edits and writes are off.
    #[error("{WRITES_OFF}")]
    WritesOff,
    /// The project opened read-only, for this reason.
    #[error("{}", project_read_only(.0))]
    ReadOnly(String),
    /// The call would record more than one step.
    #[error("{}", one_step(.0))]
    OneStep(String),
}

/// Whether the agent may run command `id` (its canonical id) with `params`. `writes` says whether
/// writes are on; `read_only` is why the project cannot be written, if it cannot.
///
/// # Errors
/// The [`Refusal`] when the command must not run.
pub fn check(id: &str, params: &Value, writes: bool, read_only: Option<&str>) -> Result<(), Refusal> {
    if let Some(o) = params.as_object()
        && !PATH_IS_NOT_A_FILE.contains(&id)
        && let Some(k) = FILE_KEYS.iter().find(|k| o.get(**k).is_some_and(|v| !v.is_null()))
    {
        return Err(Refusal::FileKey { command: id.into(), key: (*k).into() });
    }
    if let Some(k) = crate::commands::declared_file_keys(id).find(|k| params.get(*k).is_some_and(|v| !v.is_null())) {
        return Err(Refusal::FileKey { command: id.into(), key: k.into() });
    }
    if NEVER_COMMANDS.contains(&id) {
        return Err(Refusal::Never(id.into()));
    }
    let Some(offer) = offered(id) else { return Err(Refusal::NotOffered(id.into())) };
    if offer == Offered::Read || reads_only(id, params) {
        return Ok(());
    }
    if !writes {
        return Err(Refusal::WritesOff);
    }
    if let Some(why) = read_only {
        return Err(Refusal::ReadOnly(why.into()));
    }
    if several_steps(id, params) {
        return Err(Refusal::OneStep(id.into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_rules() {
        let none = json!({});
        assert!(check("ecadinspect", &none, false, None).is_ok());
        for id in ["cablereferences", "cablegoto", "openpage"] {
            assert!(check(id, &json!({"reference": "1"}), false, None).is_ok(), "{id} reads");
            assert!(check(id, &json!({}), false, Some("locked")).is_ok(), "{id} reads a read-only project");
        }
        for id in ["cablereference", "cablecontinue", "cablecore", "cablefan", "renamepage", "movepage"] {
            assert_eq!(check(id, &none, false, None), Err(Refusal::WritesOff), "{id} writes");
        }
        for (id, p) in [
            ("undo", json!({"count": 3})),
            ("undo", json!({"count": "2"})),
            ("undo", json!({"mode": "back"})),
            ("redo", json!({"count": 2})),
            ("mredo", json!({"count": 5})),
            ("mredo", json!({"all": true})),
        ] {
            assert_eq!(check(id, &p, true, None), Err(Refusal::OneStep(id.into())), "{id} {p}");
        }
        for (id, p) in [("undo", json!({"count": 1})), ("redo", json!({})), ("u", json!({})), ("mredo", json!({"all": false}))] {
            assert!(check(id, &p, true, None).is_ok(), "{id} {p}");
        }
        assert!(check("audit", &none, true, None).is_err());
        assert_eq!(check("setvar", &json!({"name": "osmode", "value": 1}), true, None), Err(Refusal::Never("setvar".into())));
        for id in ["lisp", "appload", "blocklibraries", "insert", "hatch"] {
            assert_eq!(check(id, &none, true, None), Err(Refusal::Never(id.into())), "{id}");
        }
        // Commands nobody offered are refused in every mode, as are names that are no command.
        for id in ["3dorbit", "layer", "pastetable", "nosuch"] {
            assert_eq!(check(id, &none, true, None), Err(Refusal::NotOffered(id.into())), "{id}");
            assert_eq!(check(id, &none, false, None), Err(Refusal::NotOffered(id.into())), "{id}");
        }
        assert!(check("entities", &none, false, Some("locked")).is_ok());
        assert_eq!(check("line", &none, false, None), Err(Refusal::WritesOff));
        assert!(check("wire", &none, false, None).is_err());
        assert!(check("wire", &none, true, None).is_ok());
        assert!(check("wire", &none, true, Some("locked")).is_err());
        assert!(check("saveas", &none, true, None).is_err());
        assert_eq!(check("agentaccess", &json!({"mode": "write"}), true, None), Err(Refusal::Never("agentaccess".into())));
        assert!(check("line", &json!({"path": "x.dxf"}), true, None).is_err());
        assert_eq!(check("newfolder", &json!({"folder": "A"}), true, None), Ok(()));
        assert!(check("entities", &json!({"path": null}), false, None).is_ok());
        // The check reads; `release` issues only without `rev`; no folder of its own.
        assert!(check("prerelease", &none, false, Some("locked")).is_ok());
        assert!(check("release", &json!({"rev": "A"}), false, Some("locked")).is_ok());
        assert_eq!(check("release", &none, false, None), Err(Refusal::WritesOff));
        assert_eq!(check("release", &json!({"rev": null}), false, None), Err(Refusal::WritesOff));
        assert_eq!(check("release", &json!({"rev": "A", "existing": "replace"}), false, None), Err(Refusal::WritesOff));
        assert!(check("release", &json!({"rev": "A", "existing": "keep-both"}), false, None).is_ok());
        assert!(check("release", &json!({"rev": "A", "existing": "replace"}), true, None).is_ok());
        assert!(check("release", &none, true, None).is_ok());
        assert_eq!(check("release", &json!({"folder": "x"}), true, None), Err(Refusal::FileKey { command: "release".into(), key: "folder".into() }));
    }

    /// Every command the read lists name is offered, and every special form belongs to one of
    /// ECAD's own commands.
    #[test]
    fn every_read_command_is_offered() {
        for id in read_commands() {
            assert_eq!(offered(id), Some(Offered::Read), "{id}");
        }
        let forms = [READ_WITH_PREVIEW, READ_WITH_REV, READ_WITH_DRY_RUN, PATH_IS_NOT_A_FILE].concat();
        for id in forms.into_iter().chain(READ_WITHOUT_FIELDS.iter().map(|(c, _)| *c)) {
            assert!(is_ecad_command(id), "{id}");
        }
    }
}
