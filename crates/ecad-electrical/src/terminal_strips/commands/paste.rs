//! `strippaste`: terminals typed or pasted from a spreadsheet, a row each.
//!
//! # Semantics
//! - The columns are Terminal (its number or name), Type and the terminal's own part, matched by a heading row; with no heading row
//!   the first column is the number and the second the type. A column that is none of these is named in the answer.
//! - A number or name the strip does not have (`20`, `N`, `PE1`) is a new spare terminal; one it has takes what the row gives.
//!   A blank cell changes nothing. With `numbers_on` each row is a new terminal instead, and where the strip has one of the
//!   numbers they go on together from its highest.
//! - What else a copy of terminals has ([`super::cells`]) is read under its heading: rating, level labels, numbering, jumper
//!   bars and accessories. An accessory or a jumper bar the strip has there already is not put again.
//! - A drawn terminal's type is its symbol's, so a row that gives it another is left out.
//! - A row that cannot be taken is left out whole, with why; the others are taken in one transaction.
//!
//! O(rows + the strip's terminals).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::{PositionLabel, StripItemKind};
use ecad_model::objects::parts::PartLine;
use ecad_model::{DeviceId, DeviceType, Noun, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::cells::{self, Extra, Given};
use super::edit::{Held, add, only_these_spares};
use super::levels::position_ok;
use super::strip::{StrippartParams, edited};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::lists::columns::{self, ListField};
use crate::lists::file::{self, Row};
use crate::terminal_strips::strip_model::type_part;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType, Counts};
use crate::terminal_strips::{MAX_POSITIONS, items, plain_number};

/// Adds and changes terminals of a strip from pasted rows: a terminal's number or name, its type (`feed-through`, `PE`, `x2`, `x3`,
/// `DIS`, `FUSE`, …) and its own part, under the headings Terminal, Type, Manufacturer, Manufacturer Part No, Supplier and
/// Supplier Part No; also Rating (`4 A`), Level labels (`1=24V`, a line each), Numbering, Jumper bars (terminals with the same
/// number are joined; `1.2` is on level 2) and Accessories (`marker, end_plate`). With no headings the columns are the number
/// and the type. A number or name the strip has not is a new spare terminal. Rows that cannot be taken are left out and told, with why. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrippasteParams {
    /// The strip.
    pub strip: DeviceId,
    /// The rows, a line each, the cells apart by tabs (as a spreadsheet copies them), semicolons or commas.
    pub text: String,
    /// Make every row a new terminal: where the strip has one of the numbers already, they go on from its highest number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbers_on: Option<bool>,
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
    /// The numbers pasted that went on from the strip's highest, each with what it is now.
    pub numbered: BTreeMap<String, String>,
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
    Extra(Extra),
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
        PART.into_iter().find(|f| f.is_headed(&h)).map(Field::Part).or_else(|| Extra::headed(&h).map(Field::Extra))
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

    /// Whether `row` holds what opens or closes the strip: `start` or `end` for its number, accessories and no type.
    fn closing<'a>(&self, row: &'a Row) -> Option<&'a str> {
        let gap = self.cell(row, Field::Number).filter(|n| [cells::START, cells::END].contains(n))?;
        (self.cell(row, Field::Type).is_none() && self.cell(row, Field::Extra(Extra::Accessories)).is_some()).then_some(gap)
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
    given: Given,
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
            given: Given::of(|e| read.cell(row, Field::Extra(e)))?,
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
fn counts(drawn: &[(String, &'static BlockType)], spare: &BTreeMap<String, &'static BlockType>) -> Counts {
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
        let mut spare: BTreeMap<String, &'static BlockType> = held.spare.iter().cloned().collect();
        let was = spare.clone();
        // What each terminal is asked to be, by its label.
        let mut asked: BTreeMap<String, Asked> = BTreeMap::new();
        let mut closing: BTreeMap<&str, Given> = BTreeMap::new();
        let numbered = if p.numbers_on == Some(true) {
            let pasted: Vec<&str> = read.rows.iter().filter(|r| read.closing(r).is_none()).filter_map(|r| read.cell(r, Field::Number)).collect();
            cells::numbered_on(&pasted, &drawn.keys().copied().chain(was.keys().map(String::as_str)).collect())
        } else {
            BTreeMap::new()
        };
        for row in &read.rows {
            if let Some(gap) = read.closing(row) {
                match Asked::of(&read, row) {
                    Ok(a) => {
                        closing.insert(gap, a.given);
                    }
                    Err(why) => left_out.push(LeftOut { row: row.number, why: why.to_string() }),
                }
                continue;
            }
            let taken = (|| {
                let cell = read.cell(row, Field::Number).ok_or(CmdError::refused("it has no terminal number"))?;
                let label = numbered.get(cell).map_or_else(|| label_of(cell, &tag), |n| Ok(n))?.to_string();
                let a = Asked::of(&read, row)?;
                if let Some(first) = asked.get(&label) {
                    return Err(CmdError::refused(format!("{label} is in row {} already", first.row)));
                }
                if let Some(ty) = drawn.get(label.as_str()) {
                    if a.ty.is_some_and(|t| !std::ptr::eq(t, *ty)) {
                        return Err(CmdError::refused(format!("{label} is drawn as {}, and its type is its symbol's", ty.type_word())));
                    }
                } else if !spare.contains_key(&label) {
                    position_ok(&label).map_err(|_| {
                        let shown = ecad_model::naming::text::clip(&label, 32);
                        CmdError::refused(format!("{shown} is no terminal number or name: 1 to 16 characters, without spaces, commas or dashes"))
                    })?;
                    if drawn.len() + spare.len() >= MAX_POSITIONS as usize {
                        return Err(CmdError::refused(format!("a strip has at most {MAX_POSITIONS} terminals")));
                    }
                    spare.insert(label.clone(), tt::feedthrough());
                }
                if let (Some(t), Some(ty)) = (spare.get_mut(&label), a.ty) {
                    *t = ty;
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
        let mut after = device.clone();
        let mut on = strip.clone();
        if spare != was {
            let unknown: Vec<_> = on.offer.iter().filter(|x| tt::by_type_ref(x.terminal_type).is_none()).cloned().collect();
            on.offer = tt::count_entries(&counts(&held.drawn, &spare)).into_iter().chain(unknown).collect();
            items::hold_all(&mut on, c, &spare);
            only_these_spares(&tag, &on, &held.drawn, &spare)?;
        }
        let mut undressed: BTreeSet<u32> = BTreeSet::new();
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
            if let Err(why) = a.given.dress(b, ty) {
                undressed.insert(a.row);
                left_out.push(LeftOut { row: a.row, why: why.to_string() });
            }
        }
        let given: BTreeMap<&str, &Given> = asked.iter().filter(|(_, a)| !undressed.contains(&a.row)).map(|(l, a)| (l.as_str(), &a.given)).collect();
        let joined = cells::put_jumper_bars(&mut on, &given)?;
        let accessories = cells::put_accessories(&mut on, &given, &closing, cx.ids)?;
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
        let did = Did { made: &made, changed: &changed, numbered: &numbered, joined, accessories, same };
        let message = said(&tag, &did, &left_out, &read.unused);
        after.device_type = DeviceType::TerminalStrip(on);
        let ops: Vec<Op> = (after != *device).then(|| Op::ModifyDevice { id: c, before: device.clone(), after }).into_iter().collect();
        let answer = StrippasteReply { strip: c, made, changed, numbered, same, left_out, unused: read.unused, message: message.clone() };
        Ok(Outcome::edit_if_any(format!("Paste terminals on {tag}"), ops, answer).echo(Some(message)))
    }
}

/// `labels` in words, three or more numbers that follow each other as a run: `1 to 12, 20, N`.
fn numbers_said(labels: &[String]) -> String {
    let runs = labels.chunk_by(|a, b| matches!((plain_number(a), plain_number(b)), (Some(a), Some(b)) if a + 1 == b));
    let said = runs.map(|r| match r {
        [a, _, .., z] => format!("{a} to {z}"),
        _ => r.join(", "),
    });
    said.collect::<Vec<_>>().join(", ")
}

/// How many left-out rows the message tells of; the answer has all.
const TOLD: usize = 5;

/// What a paste did, for its message.
struct Did<'a> {
    made: &'a [String],
    changed: &'a [String],
    numbered: &'a BTreeMap<String, String>,
    joined: usize,
    accessories: usize,
    same: usize,
}

/// `Pasted on -X1: 4 terminals added (7 to 10), 2 changed (1, 2). Left out: row 5 (…).`
fn said(tag: &str, all: &Did<'_>, left: &[LeftOut], unused: &[String]) -> String {
    let Did { made, changed, same, .. } = *all;
    let mut did = Vec::new();
    let many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    if !made.is_empty() {
        did.push(format!("{} added ({})", many(made.len(), "terminal"), numbers_said(made)));
    }
    if !changed.is_empty() {
        did.push(format!("{} changed ({})", changed.len(), numbers_said(changed)));
    }
    if all.joined > 0 {
        did.push(format!("{} made", many(all.joined, "jumper bar")));
    }
    if all.accessories > 0 {
        did.push(if all.accessories == 1 { "1 accessory placed".to_string() } else { format!("{} accessories placed", all.accessories) });
    }
    if same > 0 {
        did.push(format!("{same} already as pasted"));
    }
    let mut out = if did.is_empty() { format!("Nothing was pasted on {tag}.") } else { format!("Pasted on {tag}: {}.", did.join(", ")) };
    // In rail order: the numbers first, each going on from the one before it.
    let new: BTreeSet<&String> = made.iter().collect();
    let mut on: Vec<(&String, &String)> = all.numbered.iter().filter(|(_, now)| new.contains(now)).collect();
    on.sort_by_cached_key(|(was, _)| plain_number(was).map_or((1, 0), |n| (0, n)));
    if !on.is_empty() {
        let (was, now): (Vec<String>, Vec<String>) = on.into_iter().map(|(a, b)| (a.clone(), b.clone())).unzip();
        let is = if was.len() == 1 { "is" } else { "are" };
        out += &format!(" {tag} has some of these numbers: {} {is} now {}.", numbers_said(&was), numbers_said(&now));
    }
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
