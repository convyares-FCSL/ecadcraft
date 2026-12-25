//! `strippaste`: terminals typed or pasted from a spreadsheet, a row each.
//!
//! # Semantics
//! - The columns are Terminal (its number), Type and the terminal's own part, matched by a heading row; with no heading row
//!   the first column is the number and the second the type. A column that is none of these is named in the answer.
//! - A number the strip does not have is a new spare terminal; one it has takes what the row gives. A blank cell changes
//!   nothing. A drawn terminal's type is its symbol's, so a row that gives it another is left out.
//! - A terminal that is not drawn takes a number from 1 up with none missed ([`spare_positions`]), so a new number past a gap
//!   is left out.
//! - A row that cannot be taken is left out whole, with why; the others are taken in one transaction.
//!
//! O(rows + the strip's terminals).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::{PositionLabel, StripItemKind};
use ecad_model::objects::parts::PartLine;
use ecad_model::{DeviceId, DeviceType, Noun, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::edit::{Held, add, number, spares_on};
use super::strip::{StrippartParams, edited};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::lists::columns::{self, ListField};
use crate::lists::file::{self, Row};
use crate::terminal_strips::strip_model::type_part;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType, Counts};
use crate::terminal_strips::{MAX_POSITIONS, Offer, items};

/// Adds and changes terminals of a strip from pasted rows: a terminal's number, its type (`feed-through`, `PE`, `x2`, `x3`,
/// `DIS`, `FUSE`, …) and its own part, under the headings Terminal, Type, Manufacturer, Manufacturer Part No, Supplier and
/// Supplier Part No. With no headings the columns are the number and the type. A number the strip has not is a new spare
/// terminal. Rows that cannot be taken are left out and told, with why. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrippasteParams {
    /// The strip.
    pub strip: DeviceId,
    /// The rows, a line each, the cells apart by tabs (as a spreadsheet copies them), semicolons or commas.
    pub text: String,
}

/// A pasted row left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LeftOut {
    /// Its number in what was pasted, from 1.
    pub row: u32,
    /// Why.
    pub why: String,
}

/// `strippaste`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StrippasteReply {
    pub strip: DeviceId,
    /// The terminals made, by number.
    pub made: Vec<String>,
    /// The terminals changed, by number.
    pub changed: Vec<String>,
    /// How many rows are as the strip already was.
    pub same: usize,
    pub left_out: Vec<LeftOut>,
    /// The columns not read, by letter and heading.
    pub unused: Vec<String>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for StrippasteReply {}

/// What a column of the pasted rows is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Number,
    Type,
    Part(ListField),
}

/// The part's columns.
const PART: [ListField; 4] = [ListField::Manufacturer, ListField::ManufacturerPartNo, ListField::Supplier, ListField::SupplierPartNo];
/// Headings of the number and the type, in English, German and French, as [`columns::plain`] writes them.
const NUMBER: [&str; 15] = [
    "terminal",
    "terminalno",
    "terminalnumber",
    "number",
    "position",
    "pos",
    "klemme",
    "klemmennummer",
    "klemmennr",
    "nummer",
    "borne",
    "numéro",
    "numero",
    "numérodeborne",
    "bornen",
];
const TYPE: [&str; 5] = ["type", "terminaltype", "typ", "klemmentyp", "typedeborne"];

impl Field {
    fn of(heading: &str) -> Option<Field> {
        let h = columns::plain(heading);
        if NUMBER.contains(&h.as_str()) {
            return Some(Field::Number);
        }
        if TYPE.contains(&h.as_str()) {
            return Some(Field::Type);
        }
        PART.into_iter().find(|f| f.is_headed(&h)).map(Field::Part)
    }
}

/// The columns of the rows, and the rows under the headings.
struct Read {
    at: Vec<Option<Field>>,
    rows: Vec<Row>,
    unused: Vec<String>,
}

impl Read {
    fn of(text: &str) -> Result<Read, CmdError> {
        let mut rows = file::read(text.as_bytes(), None)?.rows;
        let width = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        let first = rows.first().cloned().unwrap_or_default();
        let mut at: Vec<Option<Field>> = Vec::with_capacity(width);
        for i in 0..width {
            at.push(Field::of(first.cell(i)).filter(|f| !at.contains(&Some(*f))));
        }
        let headed = at.iter().any(Option::is_some);
        if headed {
            if !at.contains(&Some(Field::Number)) {
                return Err(CmdError::refused("No column is headed Terminal, so ECAD cannot tell which terminal a row is for."));
            }
            rows.remove(0);
        } else {
            at = (0..width).map(|i| [Field::Number, Field::Type].get(i).copied()).collect();
        }
        let said = |i: usize| rows.iter().any(|r| !r.cell(i).is_empty()) || headed && !first.cell(i).is_empty();
        let unused = at.iter().enumerate().filter(|(i, f)| f.is_none() && said(*i));
        let unused = unused.map(|(i, _)| match first.cell(i) {
            h if headed && !h.is_empty() => format!("{} ({})", columns::letter(i), ecad_model::naming::text::clip(h, 32)),
            _ => columns::letter(i),
        });
        let unused = unused.collect();
        Ok(Read { at, rows, unused })
    }

    /// The cell of `field` in `row`; none when it is blank or there is no such column.
    fn cell<'a>(&self, row: &'a Row, field: Field) -> Option<&'a str> {
        let i = self.at.iter().position(|f| *f == Some(field))?;
        Some(row.cell(i)).filter(|c| !c.is_empty())
    }
}

/// The type a cell names: its code, its word or its name.
fn type_named(text: &str) -> Result<&'static BlockType, CmdError> {
    let named = || tt::TYPES.iter().find(|t| t.name.eq_ignore_ascii_case(text) || t.type_word().eq_ignore_ascii_case(text));
    tt::by_word(text).or_else(named).ok_or_else(|| {
        CmdError::refused(format!("\"{}\" is no type of terminal: write {}", ecad_model::naming::text::clip(text, 32), tt::TYPE_WORDS.join(", ")))
    })
}

/// What a row asks of a terminal.
struct Asked {
    row: u32,
    ty: Option<&'static BlockType>,
    /// The part cells, those that are not blank.
    part: StrippartParams,
}

impl Asked {
    fn of(read: &Read, row: &Row) -> Result<Asked, CmdError> {
        let part = |f: ListField| read.cell(row, Field::Part(f)).map(|t| Some(t.to_string()));
        Ok(Asked {
            row: row.number,
            ty: read.cell(row, Field::Type).map(type_named).transpose()?,
            part: StrippartParams {
                manufacturer: part(ListField::Manufacturer),
                manufacturer_part_no: part(ListField::ManufacturerPartNo),
                supplier: part(ListField::Supplier),
                supplier_part_no: part(ListField::SupplierPartNo),
                ..StrippartParams::default()
            },
        })
    }

    /// The own part of a terminal that has `own`, bought as `default` when it has none: what the cells give over it, or none
    /// of its own when that is what its type is bought as anyway.
    fn part(&self, own: Option<&PartLine>, default: &PartLine) -> Result<Option<Box<PartLine>>, CmdError> {
        let own = own.cloned().unwrap_or_default();
        let line = edited(&self.part, own.clone())?;
        if let Some(p) = line.problem() {
            return Err(CmdError::refused(p));
        }
        let as_type = own.is_blank() && line.over(default) == *default;
        Ok((!line.is_blank() && !as_type).then(|| Box::new(line)))
    }
}

/// `5` of `-X1:5` or `5`, on strip `tag`.
fn label_of<'a>(cell: &'a str, tag: &str) -> Result<&'a str, CmdError> {
    let Some((strip, label)) = cell.rsplit_once(':') else { return Ok(cell) };
    let bare = |t: &str| t.trim().trim_start_matches('-').to_lowercase();
    if bare(strip) == bare(tag) { Ok(label.trim()) } else { Err(CmdError::refused(format!("{cell} is on another strip"))) }
}

/// The offer for the positions `drawn` and `spare`, as counts.
fn counts(drawn: &[(String, &'static BlockType)], spare: &BTreeMap<u32, &'static BlockType>) -> Counts {
    let mut n: Counts = [0; tt::TYPE_COUNT];
    for t in drawn.iter().map(|(_, t)| *t).chain(spare.values().copied()) {
        add(&mut n, t, 1);
    }
    n
}

/// `strippaste`: a strip's terminals from pasted rows.
pub enum Strippaste {}
impl Request for Strippaste {
    const ID: &'static str = "strippaste";
    type Params = StrippasteParams;
    type Reply = StrippasteReply;
}

impl Generic for Strippaste {
    const TITLE: &'static str = "Paste Terminals";

    fn run(p: StrippasteParams, cx: &mut Cx<'_>) -> Result<Outcome<StrippasteReply>, CmdError> {
        let (doc, c) = (cx.doc, p.strip);
        let device = doc.devices().get(&c).ok_or(CmdError::NotFound(Noun::Strip))?;
        let held = Held::of(doc, c);
        let tag = held.tag.clone();
        let Some(strip) = device.device_type.as_strip() else { return Err(CmdError::refused(format!("{tag} is not a terminal strip."))) };
        let read = Read::of(&p.text)?;
        let mut left_out: Vec<LeftOut> = Vec::new();
        let drawn: BTreeMap<&str, &'static BlockType> = held.drawn.iter().map(|(l, t)| (l.as_str(), *t)).collect();
        let mut spare: BTreeMap<u32, &'static BlockType> = held.spare.iter().filter_map(|(l, t)| Some((number(l)?, *t))).collect();
        let was = spare.clone();
        // What each terminal is asked to be, by its label.
        let mut asked: BTreeMap<String, Asked> = BTreeMap::new();
        for row in &read.rows {
            let taken = (|| {
                let cell = read.cell(row, Field::Number).ok_or(CmdError::refused("it has no terminal number"))?;
                let label = label_of(cell, &tag)?.to_string();
                let a = Asked::of(&read, row)?;
                if let Some(first) = asked.get(&label) {
                    return Err(CmdError::refused(format!("{label} is in row {} already", first.row)));
                }
                if let Some(ty) = drawn.get(label.as_str()) {
                    if a.ty.is_some_and(|t| !std::ptr::eq(t, *ty)) {
                        return Err(CmdError::refused(format!("{label} is drawn as {}, and its type is its symbol's", ty.type_word())));
                    }
                } else if number(&label).is_none_or(|n| n == 0) {
                    let shown = ecad_model::naming::text::clip(&label, 32);
                    return Err(CmdError::refused(format!("{shown} is not drawn, and a terminal that is not drawn has a plain number (1, 2, 3)")));
                }
                Ok::<_, CmdError>((label, a))
            })();
            match taken {
                Ok((label, a)) => {
                    asked.insert(label, a);
                }
                Err(why) => left_out.push(LeftOut { row: row.number, why: why.to_string() }),
            }
        }
        // The new numbers, up to the first gap.
        let new: BTreeMap<u32, String> = asked
            .keys()
            .filter_map(|l| Some((number(l)?, l.clone())))
            .filter(|(n, l)| !drawn.contains_key(l.as_str()) && !was.contains_key(n))
            .collect();
        let mut next = 1;
        for (n, label) in new {
            while next < n && (drawn.contains_key(next.to_string().as_str()) || spare.contains_key(&next)) {
                next += 1;
            }
            let full = drawn.len() + spare.len() >= MAX_POSITIONS as usize;
            let Some(a) = asked.get(&label) else { continue };
            if next == n && !full {
                spare.insert(n, a.ty.unwrap_or_else(tt::feedthrough));
                next += 1;
                continue;
            }
            let why = if full {
                format!("a strip has at most {MAX_POSITIONS} terminals")
            } else {
                format!("{tag} has no {next}, and terminals that are not drawn are numbered with none missed")
            };
            left_out.push(LeftOut { row: a.row, why });
            asked.remove(&label);
        }
        for (n, ty) in &mut spare {
            if let Some(t) = asked.get(&n.to_string()).and_then(|a| a.ty) {
                *ty = t;
            }
        }
        let mut after = device.clone();
        let mut on = strip.clone();
        if spare != was {
            let unknown: Vec<_> = on.offer.iter().filter(|x| tt::by_type_ref(x.terminal_type).is_none()).cloned().collect();
            on.offer = tt::count_entries(&counts(&held.drawn, &spare)).into_iter().chain(unknown).collect();
            items::hold_all(&mut on, c, &spare);
            let come: BTreeMap<u32, &'static BlockType> =
                spares_on(&on, Offer::of_entries(&on.offer).as_ref(), &held.drawn).into_iter().filter_map(|(l, t)| Some((number(&l)?, t))).collect();
            if come != spare {
                return Err(CmdError::refused(format!(
                    "{tag}'s terminals that are not drawn would not come out with these numbers. Renumber the strip first."
                )));
            }
        }
        // The parts, over what each type is bought as.
        let mut defaults: BTreeMap<usize, PartLine> = BTreeMap::new();
        for i in &mut on.items {
            let StripItemKind::TerminalBlock(b) = &mut i.kind else { continue };
            let Some(a) = asked.get(b.label.as_str()) else { continue };
            let Some(ty) = tt::by_type_ref(b.terminal_type) else { continue };
            let default = defaults.entry(tt::index_of(ty)).or_insert_with(|| type_part(doc, device, ty));
            match a.part(b.part.as_deref(), default) {
                Ok(part) => b.part = part,
                Err(why) => left_out.push(LeftOut { row: a.row, why: format!("its part: {why}") }),
            }
        }
        let failed: BTreeSet<u32> = left_out.iter().map(|l| l.row).collect();
        let before: BTreeMap<&PositionLabel, _> = strip.blocks().map(|(_, b)| (&b.label, b)).collect();
        let (mut made, mut changed) = (Vec::new(), Vec::new());
        for (_, b) in on.blocks().filter(|(_, b)| asked.contains_key(b.label.as_str())) {
            match before.get(&b.label) {
                None => made.push(b.label.to_string()),
                Some(x) if *x != b => changed.push(b.label.to_string()),
                Some(_) => {}
            }
        }
        let told: BTreeSet<&String> = made.iter().chain(&changed).collect();
        let same = asked.iter().filter(|(l, a)| !told.contains(l) && !failed.contains(&a.row)).count();
        left_out.sort_by_key(|l| l.row);
        let message = said(&tag, &made, &changed, same, &left_out, &read.unused);
        after.device_type = DeviceType::TerminalStrip(on);
        let ops: Vec<Op> = (after != *device).then(|| Op::ModifyDevice { id: c, before: device.clone(), after }).into_iter().collect();
        let answer = StrippasteReply { strip: c, made, changed, same, left_out, unused: read.unused, message: message.clone() };
        Ok(Outcome::edit_if_any(format!("Paste terminals on {tag}"), ops, answer).echo(Some(message)))
    }
}

/// How many left-out rows the message tells of; the answer has all.
const TOLD: usize = 5;

/// `Pasted on -X1: 4 terminals added (7 to 10), 2 changed (1, 2). Left out: row 5 (…).`
fn said(tag: &str, made: &[String], changed: &[String], same: usize, left: &[LeftOut], unused: &[String]) -> String {
    let which = |v: &[String]| match v {
        [a, .., z] if v.len() > 2 => format!("{a} to {z}"),
        _ => v.join(", "),
    };
    let mut did = Vec::new();
    if !made.is_empty() {
        did.push(format!("{} terminal{} added ({})", made.len(), if made.len() == 1 { "" } else { "s" }, which(made)));
    }
    if !changed.is_empty() {
        did.push(format!("{} changed ({})", changed.len(), changed.join(", ")));
    }
    if same > 0 {
        did.push(format!("{same} already as pasted"));
    }
    let mut out = if did.is_empty() { format!("Nothing was pasted on {tag}.") } else { format!("Pasted on {tag}: {}.", did.join(", ")) };
    if !left.is_empty() {
        let rows: Vec<String> = left.iter().take(TOLD).map(|l| format!("row {}, {}", l.row, l.why)).collect();
        let more = left.len().saturating_sub(TOLD);
        out += &format!(" Left out: {}{}.", rows.join("; "), if more > 0 { format!("; and {more} more") } else { String::new() });
    }
    if !unused.is_empty() {
        out += &format!(" Not read: column {}.", unused.join(", "));
    }
    out
}
