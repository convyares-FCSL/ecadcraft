//! `plcimport` and `plcexport`: reading and writing tag tables. The formats and the
//! plan are [`crate::plc::exchange`] (bytes in, bytes out); both commands are generic
//! ([`crate::commands::run`]), one definition each ([`Plcimport`], [`Plcexport`]), and declare the file they read or write.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Access, Cx, Generic, Io, Outcome, Pages, Read as FileRead, Reply, Request};
use crate::error::CmdError;
use crate::plc::exchange::*;
use crate::plc::tagtable::{self, TagFormat};

/// The format named `id`, else the generic CSV.
fn format_named(id: Option<&str>) -> Result<&'static dyn TagFormat, CmdError> {
    match id {
        None => Ok(&tagtable::GenericCsv),
        Some(id) => tagtable::format(id)
            .ok_or_else(|| CmdError::not_found("tag table format", format!("No tag table format \"{id}\"; the formats are: csv."))),
    }
}

/// The node of the CPU that node `t` (an ID or a tag) belongs to.
fn cpu_named(doc: &ecad_model::Document, t: Option<&str>) -> Result<Option<ecad_model::DeviceId>, CmdError> {
    use crate::plc::node;
    t.map(|t| node::node_named(doc, t).map(|r| node::cpu_of(doc, r))).transpose()
}

/// The file name of `path` (no directory, house rule 10).
fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map_or_else(|| "a file".to_string(), |n| n.to_string_lossy().into_owned())
}

/// The bytes of the file (read by the runner, at most [`tagtable::MAX_BYTES`]) or of `text`, and
/// the source's name.
fn input_bytes(cx: &Cx<'_>, path: Option<&str>, text: Option<&str>, name: Option<&str>) -> Result<(Vec<u8>, String), CmdError> {
    if let Some(t) = text {
        if t.len() > tagtable::MAX_BYTES {
            return Err(CmdError::refused(format!("The text is {} MB; at most {} MB is read.", t.len() >> 20, tagtable::MAX_BYTES >> 20)));
        }
        let name = match name {
            None => "pasted text".to_string(),
            Some(n) if n.trim().is_empty() || n.chars().count() > MAX_NAME || n.chars().any(char::is_control) => {
                return Err(CmdError::refused(format!("`name` is 1 to {MAX_NAME} characters, with no control characters.")));
            }
            Some(n) => file_name(n),
        };
        return Ok((t.as_bytes().to_vec(), name));
    }
    let path = path.map(str::trim).ok_or(CmdError::input("Give `path` (a file) or `text` (the tag table)."))?;
    let unread = |e: &dyn std::fmt::Display| CmdError::refused(format!("{} could not be read: {e}.", file_name(path)));
    match cx.read.get("path") {
        Some(Ok(crate::commands::run::Got::Bytes(b))) if b.len() > tagtable::MAX_BYTES => Err(CmdError::refused(format!(
            "{} is larger than {} MB; at most {} MB is read.",
            file_name(path),
            tagtable::MAX_BYTES >> 20,
            tagtable::MAX_BYTES >> 20
        ))),
        Some(Ok(crate::commands::run::Got::Bytes(b))) => Ok((b.clone(), file_name(path))),
        Some(Ok(_)) | None => Err(unread(&"it was not read")),
        Some(Err(e)) => Err(unread(&e.0)),
    }
}

/// Which columns `plcimport` fills.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhatParam {
    /// PLC variables and descriptions.
    Both,
    /// Only the PLC variables.
    PlcVariables,
    /// Only the descriptions.
    Descriptions,
}

/// Sets the PLC variables and descriptions of the channels at the addresses of an I/O list (`path`, or `text`), one way,
/// in one transaction. `dry_run` writes nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcimportParams {
    /// The I/O list file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The I/O list as text (instead of `path`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// With `text`: its file name (at most 255 characters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The format: csv (absent: read from the file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// The CPU the table is for: its node or any other node of it, an ID or a tag (absent: every CPU; needed when an
    /// address of the table is one of more than one CPU).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu: Option<String>,
    /// Say what it would set; write nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<bool>,
    /// Which columns to fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<WhatParam>,
}

/// `plcimport`'s answer: what the file holds and what it sets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcimportReply {
    /// The rows read.
    pub read: usize,
    /// The rows at an I/O address.
    pub io: usize,
    /// The rows left out, by why.
    pub skipped: ImportSkipped,
    /// The PLC variables it sets.
    pub plc_variables: usize,
    /// The descriptions it sets.
    pub descriptions: usize,
    /// The rows that are already so.
    pub unchanged: usize,
    /// The addresses with no slot, as written.
    pub no_slot: Vec<String>,
    /// Whether it wrote anything.
    pub written: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcimportReply {}

/// The rows `plcimport` leaves out, by why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ImportSkipped {
    /// Not an I/O address (memory, data blocks).
    pub not_io: usize,
    /// An address that does not read.
    pub bad_address: usize,
    /// A name that is not a PLC name.
    pub bad_name: usize,
    /// An address given twice.
    pub twice: usize,
}

/// `plcimport`: read the PLC variables and descriptions of an I/O list.
pub enum Plcimport {}
impl Request for Plcimport {
    const ID: &'static str = "plcimport";
    type Params = PlcimportParams;
    type Reply = PlcimportReply;
}

impl Generic for Plcimport {
    const TITLE: &'static str = "Import PLC Variables";
    const PAGES: Pages = Pages::ReadAnywhere;
    const IO: Io = Io { reads: &[("path", FileRead::Bytes(tagtable::MAX_BYTES))], writes: &[] };

    fn run(p: PlcimportParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcimportReply>, CmdError> {
        let dry = p.dry_run.unwrap_or(false);
        let (names, texts) = match p.what {
            None | Some(WhatParam::Both) => (true, true),
            Some(WhatParam::PlcVariables) => (true, false),
            Some(WhatParam::Descriptions) => (false, true),
        };
        let (bytes, source) = input_bytes(cx, p.path.as_deref(), p.text.as_deref(), p.name.as_deref())?;
        let format = match p.format.as_deref() {
            Some(id) => Some(format_named(Some(id))?),
            None => None,
        };
        let read = read_tags(&bytes, format)?;
        let skipped = ImportSkipped { not_io: read.not_io, bad_address: read.bad, bad_name: read.bad_name, twice: read.twice };
        let doc = cx.doc;
        let cpu = cpu_named(doc, p.cpu.as_deref())?;
        let fill = plan_fill(doc, cx.derived.plc(doc), &read.rows, cpu, names, texts)?;
        let report = |fill: &Fill, written: bool| {
            let lead = if written { format!("Imported {source}") } else { format!("{source} would set") };
            let words = if written { fill.words() } else { fill.words().replacen(" set on ", " on ", 1) };
            PlcimportReply {
                read: read.total,
                io: read.rows.len(),
                skipped: skipped.clone(),
                plc_variables: fill.plc_variables,
                descriptions: fill.descriptions,
                unchanged: fill.unchanged,
                no_slot: fill.no_slot.iter().map(|a| tagtable::percent(a)).collect(),
                written,
                message: format!("{lead}: {words} {}", read.words()),
            }
        };
        if dry {
            return Ok(Outcome::answer(report(&fill, false)));
        }
        let answer = report(&fill, !fill.ops.is_empty());
        Ok(Outcome::edit_if_any(IMPORT_LABEL, fill.ops, answer).echo_message())
    }
}

/// The tag table of a CPU with all its nodes, or of every CPU: written to `path`, or without it answered as its text. Changes
/// nothing in the project.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcexportParams {
    /// The format: csv.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Only this CPU: its node or any other node of it, an ID or a tag (absent: every CPU).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu: Option<String>,
    /// The file to write (absent: the text is returned).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// `plcexport`'s answer: `to` says where the table went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "to", rename_all = "snake_case")]
pub enum PlcexportReply {
    /// Written to the file.
    File {
        /// The rows written.
        rows: usize,
        /// The channels left out, by why.
        left_out: ExportLeftOut,
        /// The file's name.
        file: String,
        /// The format.
        format: String,
        /// What to tell the person.
        message: String,
    },
    /// Answered as text.
    Text {
        /// The rows made.
        rows: usize,
        /// The channels left out, by why.
        left_out: ExportLeftOut,
        /// The tag table.
        text: String,
        /// The format.
        format: String,
        /// What to tell the person.
        message: String,
    },
}
impl Reply for PlcexportReply {}

/// The channels `plcexport` leaves out, by why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExportLeftOut {
    /// No PLC variable.
    pub no_plc_variable: usize,
    /// No address.
    pub no_address: usize,
    /// Refused by the format.
    pub refused: usize,
}

/// `plcexport`: write the tag table.
pub enum Plcexport {}
impl Request for Plcexport {
    const ID: &'static str = "plcexport";
    type Params = PlcexportParams;
    type Reply = PlcexportReply;
}

impl Generic for Plcexport {
    const TITLE: &'static str = "Export PLC Variables";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;
    const IO: Io = Io { reads: &[], writes: &["path"] };

    fn run(p: PlcexportParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcexportReply>, CmdError> {
        let f = format_named(p.format.as_deref())?;
        let doc = cx.doc;
        let plc = cx.derived.plc(doc);
        let cpu = cpu_named(doc, p.cpu.as_deref())?;
        let ex = export_rows(doc, plc, cpu, f);
        let bytes = f.write(&ex.rows)?;
        let scope = cpu.map_or_else(|| "every node".to_string(), |r| crate::devices::tags::tag_words(doc, r));
        let n = ex.rows.len();
        let left = ex.left_out_words();
        let left_out = ExportLeftOut { no_plc_variable: ex.no_plc_variable, no_address: ex.no_address, refused: ex.refused };
        let words = if n == 1 { "PLC variable" } else { "PLC variables" };
        let tail = if left.is_empty() { ".".to_string() } else { format!("; {left}.") };
        match p.path.as_deref().map(str::trim) {
            Some(path) => {
                let message = format!("Wrote {n} {words} of {scope} to {}{tail}", file_name(path));
                let answer = PlcexportReply::File { rows: n, left_out, file: file_name(path), format: f.id().to_string(), message };
                let mut out = Outcome::answer(answer).echo_message();
                out.writes.push(("path", bytes));
                Ok(out)
            }
            None => {
                let message = format!("Made {n} {words} of {scope}{tail}");
                let text = String::from_utf8(bytes).map_err(|_| CmdError::refused("The tag table is not text."))?;
                Ok(Outcome::answer(PlcexportReply::Text { rows: n, left_out, text, format: f.id().to_string(), message }).echo_message())
            }
        }
    }
}
