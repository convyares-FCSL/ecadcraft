//! `importlist`: a device list as devices, an I/O list as PLC channels, a cable list as cables, a wire list on the drawn wires or a table of
//! wire as the sizes of wire types, in one transaction. Its `dry_run` is the preview: the same plan, not
//! written.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Got, Io, Outcome, Pages, Read as FileRead, Reply, Request};
use crate::error::CmdError;
use crate::lists::columns::{Headings, ListColumn, ListField, ListKind, Wanted, match_columns};
use crate::lists::devices::Devices;
use crate::lists::file::{self, MAX_BYTES, MAX_ROWS};
use crate::lists::io::{IoRows, Known};
use crate::lists::wire_types::WireTypeRows;
use crate::lists::wiring::WiringRows;

/// Rows an answer lists when the call does not say.
const ROWS_SAID: usize = 200;

/// Makes and changes devices (`kind` `devices`), PLC channels (`io`), cables (`cables`), wires (`wires`) or the sizes of wire types (`wire_types`) from a list a person has as a spreadsheet, one a
/// row: a `.csv` or `.xlsx` file (`path`), or CSV text (`text`). Each column is matched to a field by its heading, in English, German or French; `columns`
/// sets any of them. A tag the project has not is a new device, on no page yet; one it has changes only where the row has a
/// value. An I/O row goes to its node, slot and channel, or to the channel with its address; a slot its node has not is added
/// when the rows give its PLC type, and a node by a row with its tag and the type CPU. A
/// cable's tag the project has not is a new cable, not drawn yet. A wire row changes the drawn wire between its From and To
/// (`-K1:A1`), else the one with its number, and makes none. A table of wire has one size a row, or one size and colour, for the wire type its Type names, else `wire_type`; a type
/// the project has not is new. Nothing is deleted. `dry_run` answers the same and writes nothing. One transaction.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportlistParams {
    /// The file, `.csv` or `.xlsx`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The list as CSV text (instead of `path`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// What a row is (absent: a device).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ListKind>,
    /// The wire type a table of wire is of, by name, for the rows that name none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<String>,
    /// The sheet of an `.xlsx` (absent: the first with something in it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// The number of the row with the headings (absent: the one, among the first 20, where most columns match).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_row: Option<u32>,
    /// Columns set by hand, each by its letter or its heading: {"C": "location", "Remarks": null}; null is not used. The
    /// others are matched by their headings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Wanted>,
    /// The numbers of the rows to leave out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_out: Option<Vec<u32>>,
    /// Say what it would do; write nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<bool>,
    /// Most rows the answer lists (absent: 200); the counts are of every row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most_rows: Option<usize>,
    /// A preview's `based_on`: refused when the file or the project has changed since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub based_on: Option<String>,
}

/// What a row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RowState {
    /// It makes something.
    New,
    /// It changes what is there.
    Changed,
    /// It says what is there already.
    #[default]
    Same,
    /// It could not be read; `problems` says why.
    Unread,
    /// The call left it out.
    LeftOut,
}

/// A field a row sets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FieldChange {
    /// The field.
    pub field: ListField,
    /// What it was (none: blank).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What it is after.
    pub to: String,
}

/// A cell that did not go in, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CellProblem {
    /// Its column's letter (none: the row as a whole).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    /// Why, and what would work.
    pub words: String,
}

/// A row of the list.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct ListRow {
    /// Its number, as a spreadsheet shows it.
    pub row: u32,
    /// What it does.
    pub state: RowState,
    /// The device's or the node's tag, as ECAD writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The PLC channel an I/O row is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ListPlace>,
    /// The fields it sets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<FieldChange>,
    /// Its cells that did not go in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<CellProblem>,
}

/// Where in the PLC a row is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ListPlace {
    /// The node's tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The slot's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_number: Option<u32>,
    /// The channel's number, as its slot counts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<u32>,
}

/// A slot an I/O list adds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MadeSlot {
    /// Its tag.
    pub tag: String,
    /// Its node's tag.
    pub node: String,
    /// Its number in the node.
    pub slot_number: u32,
    /// Its PLC type.
    pub plc_type: String,
    /// How many channels it has.
    pub channels: u32,
}

/// How many rows do what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct ListCounts {
    /// Rows that make something.
    pub new: usize,
    /// Rows that change something.
    pub changed: usize,
    /// Rows that say what is there.
    pub same: usize,
    /// Rows that could not be read.
    pub unread: usize,
    /// Rows left out.
    pub left_out: usize,
    /// Cells that did not go in, of the rows that did.
    pub cells: usize,
}

/// `importlist`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct ImportlistReply {
    /// The file's name.
    pub file: String,
    /// Its sheets (none in a `.csv`).
    pub sheets: Vec<String>,
    /// The sheet read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// The number of the row with the headings.
    pub heading_row: u32,
    /// Its columns, and the field of each.
    pub columns: Vec<ListColumn>,
    /// The column that has to be set before anything can be read, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    /// How many rows do what.
    pub counts: ListCounts,
    /// The rows, in order; when there are more than the answer lists, those that are not the same come first.
    pub rows: Vec<ListRow>,
    /// The slots an I/O list adds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<MadeSlot>,
    /// How many rows it does not list.
    pub more: usize,
    /// What the preview was made of, for `based_on`.
    pub based_on: String,
    /// Whether anything was written.
    pub written: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for ImportlistReply {}

/// `importlist`: devices from a list.
pub enum Importlist {}
impl Request for Importlist {
    const ID: &'static str = "importlist";
    type Params = ImportlistParams;
    type Reply = ImportlistReply;
}

/// The list's bytes and its name.
fn input(cx: &Cx<'_>, p: &ImportlistParams) -> Result<(Vec<u8>, String), CmdError> {
    let path = match (&p.path, &p.text) {
        (None, Some(t)) => return Ok((t.as_bytes().to_vec(), "The list".into())),
        (Some(path), None) => path.trim(),
        _ => return Err(CmdError::input("give the list as `path` (a .csv or .xlsx file) or as `text` (CSV), one of them")),
    };
    let name = std::path::Path::new(path).file_name().map_or_else(|| "The file".to_string(), |n| n.to_string_lossy().into_owned());
    match cx.read.get("path") {
        Some(Ok(Got::Bytes(b))) => Ok((b.clone(), name)),
        Some(Err(e)) => Err(CmdError::refused(format!("{name} could not be read: {e}."))),
        _ => Err(CmdError::refused(format!("{name} could not be read."))),
    }
}

/// What a preview was made of: the project's change count and the file.
fn made_of(change_count: u64, bytes: &[u8]) -> String {
    // FNV-1a: it tells an edited file from the one previewed, no more.
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    format!("{change_count}-{hash:016x}")
}

fn counted(rows: &[ListRow]) -> ListCounts {
    let mut n = ListCounts::default();
    for r in rows {
        match r.state {
            RowState::New => n.new += 1,
            RowState::Changed => n.changed += 1,
            RowState::Same => n.same += 1,
            RowState::Unread => n.unread += 1,
            RowState::LeftOut => n.left_out += 1,
        }
        if r.state != RowState::Unread {
            n.cells += r.problems.len();
        }
    }
    n
}

/// `motors.csv: 12 new, 3 changed, 1 the same, 2 not read. Not used: F (Weight).`
fn message(file: &str, r: &ImportlistReply, at: &Headings, written: bool) -> String {
    let n = &r.counts;
    let mut said = format!("{file}: {} new, {} changed, {} the same", n.new, n.changed, n.same);
    for (count, what) in [(n.unread, "not read"), (n.left_out, "left out"), (n.cells, "cells not read")] {
        if count > 0 {
            said.push_str(&format!(", {count} {what}"));
        }
    }
    said.push('.');
    if !r.slots.is_empty() {
        let slots: Vec<String> =
            r.slots.iter().take(8).map(|s| format!("{} slot {} ({}, {} channels)", s.node, s.slot_number, s.plc_type, s.channels)).collect();
        let more = if r.slots.len() > 8 { " and more" } else { "" };
        said.push_str(&format!(" Slots added: {}{more}.", slots.join(", ")));
    }
    let unused = at.unused();
    if !unused.is_empty() {
        said.push_str(&format!(" Columns not used: {}.", unused.join(", ")));
    }
    if !written {
        said.push_str(" Nothing was written.");
    }
    said
}

impl Generic for Importlist {
    const TITLE: &'static str = "Import a List";
    const PAGES: Pages = Pages::ReadAnywhere;
    const IO: Io = Io { reads: &[("path", FileRead::Bytes(MAX_BYTES))], writes: &[] };

    fn run(p: ImportlistParams, cx: &mut Cx<'_>) -> Result<Outcome<ImportlistReply>, CmdError> {
        let dry = p.dry_run.unwrap_or(false);
        let (bytes, name) = input(cx, &p)?;
        let based_on = made_of(cx.change_count, &bytes);
        if p.based_on.as_ref().is_some_and(|b| *b != based_on) {
            return Err(CmdError::refused("The file or the project has changed since the preview. Look at it again. Nothing was changed."));
        }
        let kind = p.kind.unwrap_or_default();
        let sheet = file::read(&bytes, p.sheet.as_deref())?;
        let at = match_columns(&sheet, kind, p.heading_row, p.columns.as_ref().unwrap_or(&Wanted::new()))?;
        let mut reply = ImportlistReply {
            file: name.clone(),
            sheets: sheet.names.clone(),
            sheet: sheet.name.clone(),
            heading_row: at.row,
            columns: at.columns.clone(),
            based_on,
            ..ImportlistReply::default()
        };
        let any = |fields: &[ListField]| fields.iter().any(|f| at.at(*f).is_some());
        let needs = match kind {
            ListKind::Devices if !any(&[ListField::Tag]) => Some("No column is the Tag. Say which one is.".to_string()),
            ListKind::Io if !any(&[ListField::Slot, ListField::Address, ListField::PlcType, ListField::Tag]) => {
                Some("No column is the Slot, the Address or the Tag. Say which one is.".to_string())
            }
            ListKind::Cables if !any(&[ListField::Tag]) => Some("No column is the Tag. Say which one is.".to_string()),
            ListKind::Wires if !any(&[ListField::Number]) && !(any(&[ListField::From]) && any(&[ListField::To])) => {
                Some("No column is the Wire number, or the From and the To. Say which ones are.".to_string())
            }
            ListKind::WireTypes if !any(&[ListField::Size]) => Some("No column is the Size. Say which one is.".to_string()),
            _ => None,
        };
        if let Some(needs) = needs {
            if !dry {
                return Err(CmdError::refused(needs));
            }
            reply.message = format!("{name}: {needs}");
            reply.needs = Some(needs);
            return Ok(Outcome::answer(reply));
        }
        let left_out: BTreeSet<u32> = p.leave_out.unwrap_or_default().into_iter().collect();
        let below: Vec<&file::Row> = sheet.rows.iter().filter(|r| r.number > at.row).collect();
        let (mut rows, ops): (Vec<ListRow>, Vec<ecad_model::Op>) = match kind {
            ListKind::Cables | ListKind::Wires => {
                let mut all = WiringRows::new(cx.doc, cx.ids, kind);
                let names = if kind == ListKind::Cables { ListField::Tag } else { ListField::Number };
                let name = |r: &file::Row| at.at(names).map(|i| ecad_model::naming::text::clip(r.cell(i), 60)).filter(|n| !n.is_empty());
                let rows = below
                    .iter()
                    .map(|r| match (left_out.contains(&r.number), kind) {
                        (true, _) => ListRow { row: r.number, state: RowState::LeftOut, name: name(r), ..ListRow::default() },
                        (_, ListKind::Cables) => all.cable(r, &at, sheet.comma_is_decimal, cx.ledger, cx.tag_high),
                        _ => all.wire(r, &at, sheet.comma_is_decimal, &cx.plain),
                    })
                    .collect();
                (rows, all.ops())
            }
            ListKind::WireTypes => {
                let into = p.wire_type.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
                let mut all = WireTypeRows::new(cx.doc, cx.ids, into, sheet.comma_is_decimal);
                let name = |r: &file::Row| at.at(ListField::Size).map(|i| ecad_model::naming::text::clip(r.cell(i), 60)).filter(|n| !n.is_empty());
                let row = |r: &&file::Row| match left_out.contains(&r.number) {
                    true => ListRow { row: r.number, state: RowState::LeftOut, name: name(r), ..ListRow::default() },
                    false => all.row(r, &at),
                };
                let rows = below.iter().map(row).collect();
                (rows, all.ops())
            }
            ListKind::Devices => {
                let mut devices = Devices::new(cx.doc, cx.ids);
                let name = |r: &file::Row| at.at(ListField::Tag).map(|i| ecad_model::naming::text::clip(r.cell(i), 60)).filter(|n| !n.is_empty());
                let row = |r: &&file::Row| match left_out.contains(&r.number) {
                    true => ListRow { row: r.number, state: RowState::LeftOut, name: name(r), ..ListRow::default() },
                    false => devices.row(r, &at, sheet.comma_is_decimal),
                };
                let rows = below.iter().map(row).collect();
                (rows, devices.ops())
            }
            ListKind::Io => {
                let mut devices = Devices::new(cx.doc, cx.ids);
                let known = Known::of(&cx.derived.reports(cx.doc).plc);
                cx.tag_high.catch_up(cx.ledger);
                // A preview uses no tag up: the slots it adds have those tags when they are made.
                let mut high = cx.tag_high.clone();
                let (rows, slots) = IoRows::new(&mut devices, &mut high, known, &at).rows(&below, &left_out);
                if !dry {
                    *cx.tag_high = high;
                }
                reply.slots = slots;
                (rows, devices.ops())
            }
        };
        let written = !dry && !ops.is_empty();
        reply.counts = counted(&rows);
        reply.message = message(&name, &reply, &at, written);
        let most = p.most_rows.unwrap_or(ROWS_SAID).min(MAX_ROWS);
        if rows.len() > most {
            rows.sort_by_key(|r| (r.state == RowState::Same, r.row));
        }
        reply.more = rows.len().saturating_sub(most);
        rows.truncate(most);
        reply.rows = rows;
        reply.written = written;
        if dry {
            return Ok(Outcome::answer(reply));
        }
        let label = match kind {
            ListKind::Devices => "Import a list",
            ListKind::Io => "Import an I/O list",
            ListKind::Cables => "Import a cable list",
            ListKind::Wires => "Import a wire list",
            ListKind::WireTypes => "Import a table of wire",
        };
        Ok(Outcome::edit_if_any(label, ops, reply).echo_message())
    }
}
