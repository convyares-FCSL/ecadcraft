//! Part lines, items and supplier part numbers on the BOM, and the commands
//! `partline`, `bomitem` and `article`.
//!
//! # Semantics
//! - A **part line** is one more part of a device or strip, stored as the component properties
//!   `part.<n>.manufacturer_part_no | manufacturer | description | supplier_part_no | datasheet | link | qty | unit | on_bom | stock_length | contacts | kit | for`, `<n>`
//!   1…99 with no leading zero. A line exists when any of its keys is set. The
//!   device's own `manufacturer_part_no`, `manufacturer`, `description` and `supplier_part_no` are line 0, its main
//!   part.
//! - An **item** is a loose part (`Document.loose_parts`): material that belongs
//!   to no device and is not drawn. It has one part, a quantity, a unit and a location.
//! - `for` names the sub-items a line serves: a fuse bank's fuses, a strip's positions.
//! - Every value goes through [`setprop_rule`], also when written by `setprop`; a refusal is in
//!   words and writes nothing. Part lines are `SetProperty`; items are `CreateLoosePart`,
//!   `ModifyLoosePart` and `DeleteLoosePart`.
//!
//! Excluded: the parts catalogue and kits from it (2.3); counts derived from the drawing; the
//! BOM model itself, which is [`crate::reports`].

use crate::CmdError;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::devices::traits::DeviceKind;
use crate::references::devices::parse::CONTACTS_KEY;
use crate::terminal_strips::parts::Slot;
use ecad_model::naming::web::WebAddress;
use ecad_model::objects::bom::PackSizes;
use ecad_model::objects::devices::ContactSet;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::loose_part::LoosePart;
use ecad_model::objects::parts::{DATASHEET, Half, LINK, OnBom, PartType};
use ecad_model::{DeviceId, Document, LoosePartId, ObjectRef, Op, Properties};
use serde_json::{Value, json};

use crate::defaults::{self};
use ecad_model::registry::Scope;

/// The prefix of a part line's keys.
pub(crate) const PART_PREFIX: &str = "part.";
/// The supplier part number of a device's main part, an item, or (with a prefix) a line or strip part.
pub const SUPPLIER_PART_NO_KEY: &str = ecad_model::objects::devices::SUPPLIER_PART_NO_KEY;
/// An item's quantity and unit (a line's are `part.<n>.qty`, `part.<n>.unit`).
pub(crate) const QTY_KEY: &str = "qty";
pub(crate) const UNIT_KEY: &str = "unit";
/// The stored unit of a length; pieces are stored as no unit.
pub(crate) const METRES: &str = "m";

/// Most part lines per component: line numbers are 1…99 (a guard: a script cannot give a device
/// thousands of keys, and the key stays two digits).
pub(crate) const MAX_LINES: u8 = 99;
/// Most lines one `partline` call adds (a kit): a guard against a script filling a device.
pub(crate) const MAX_ADD_LINES: usize = 20;
/// Most sub-items one `for` names after expanding ranges: a guard against `1-99999`.
pub(crate) const MAX_SUBS: usize = 999;
/// Most characters of a `for` value read: longer is refused before it is parsed.
pub(crate) const MAX_FOR_CHARS: usize = 2000;
/// Most items in a project (house rule 12: it stops a script from filling the project).
pub const MAX_ITEMS: usize = 10_000;
/// The largest quantity, in thousandths (9 999): a guard that keeps sums far from overflow.
pub const MAX_QTY_MILLI: u64 = 9_999_000;
/// Most characters of a supplier part number or a kit name.
pub(crate) const MAX_ARTICLE_CHARS: usize = 64;
pub(crate) const MAX_KIT_CHARS: usize = 64;
/// Most characters of one sub-item name in `for` (a strip label or a fuse number).
pub(crate) const MAX_SUB_CHARS: usize = 12;
/// Most components `partline {devices}` and `article` touch in one call.
pub(crate) const MAX_COMPONENTS: usize = crate::commands::input::MAX_HANDLES;

/// Refusals, in words.
pub(crate) const PARTLINE_FOR_DEVICES: &str = "partline is for devices and strips.";

/// One field of a part line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    ManufacturerPartNo,
    Manufacturer,
    Description,
    /// What the line is (`contact_block`, `custom:Brake`).
    Type,
    SupplierPartNo,
    /// Who the line is ordered from.
    Supplier,
    /// The web address of the manufacturer's page or document about it.
    Datasheet,
    /// The web address of the company's own place for it.
    Link,
    /// The sizes it is sold in (`1, 5, 10`).
    PackSize,
    Qty,
    Unit,
    Kit,
    For,
    /// On a connector, the half the line belongs to (`s` or `p`).
    Half,
    /// Where the BOM lists the line (`listed`, `consumables` or `left_out`).
    OnBom,
    /// The length one piece is sold in, in metres.
    StockLength,
    /// The contacts one of it has (`1NO+1NC`).
    Contacts,
}

impl Field {
    pub const ALL: [Field; 17] = [
        Field::ManufacturerPartNo,
        Field::Manufacturer,
        Field::Description,
        Field::Type,
        Field::SupplierPartNo,
        Field::Supplier,
        Field::Datasheet,
        Field::Link,
        Field::PackSize,
        Field::Qty,
        Field::Unit,
        Field::Kit,
        Field::For,
        Field::Half,
        Field::OnBom,
        Field::StockLength,
        Field::Contacts,
    ];

    /// The key's last part (`manufacturer_part_no`).
    pub fn word(self) -> &'static str {
        match self {
            Field::ManufacturerPartNo => "manufacturer_part_no",
            Field::Manufacturer => "manufacturer",
            Field::Description => "description",
            Field::Type => "type",
            Field::SupplierPartNo => SUPPLIER_PART_NO_KEY,
            Field::Supplier => "supplier",
            Field::Datasheet => ecad_model::objects::devices::DATASHEET_KEY,
            Field::Link => ecad_model::objects::devices::LINK_KEY,
            Field::PackSize => "pack_size",
            Field::Qty => QTY_KEY,
            Field::Unit => UNIT_KEY,
            Field::Kit => "kit",
            Field::For => "for",
            Field::Half => "half",
            Field::OnBom => "on_bom",
            Field::StockLength => "stock_length",
            Field::Contacts => crate::references::devices::parse::CONTACTS_KEY,
        }
    }

    pub fn parse(word: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.word() == word)
    }
}

/// `part.<n>.<field>`.
pub(crate) fn part_key(n: u8, f: Field) -> String {
    format!("{PART_PREFIX}{n}.{}", f.word())
}

/// What a `part.` key names: `None` when `key` is not a part key at all, else the line and field
/// or why the key is not one ECAD reads (`<n>` outside 1…99, a leading zero, an unknown field).
pub fn parse_part_key(key: &str) -> Option<Result<(u8, Field), CmdError>> {
    let rest = key.strip_prefix(PART_PREFIX)?;
    let shown: String = key.chars().take(40).collect();
    let bad = || {
        CmdError::refused(format!("\"{shown}\" is not a part line key. Write part.<n>.<field>, n 1 to {MAX_LINES}, field one of {}.", field_words()))
    };
    let Some((n, f)) = rest.split_once('.') else { return Some(Err(bad())) };
    let n = ecad_model::naming::words::uint_canonical(n, u32::from(MAX_LINES)).filter(|n| *n >= 1).and_then(|n| u8::try_from(n).ok());
    match (n, Field::parse(f)) {
        (Some(n), Some(f)) => Some(Ok((n, f))),
        _ => Some(Err(bad())),
    }
}

pub(crate) fn field_words() -> String {
    Field::ALL.iter().map(|f| f.word()).collect::<Vec<_>>().join(", ")
}

// ---------------------------------------------------------------- quantities

/// Pack sizes as typed: `10`, or several with commas between them (`1, 5, 10`), each a whole number of pieces or metres,
/// 1 to [`ecad_model::objects::loose_part::MAX_PACK`]. Blank: none.
///
/// # Errors
/// Anything else, in words.
pub fn parse_packs(text: &str) -> Result<PackSizes, CmdError> {
    PackSizes::parse(text).ok_or_else(|| CmdError::refused(pack_words()))
}

/// What a pack size may be, in words.
pub(crate) fn pack_words() -> String {
    use ecad_model::objects::bom::MAX_PACK_SIZES;
    use ecad_model::objects::loose_part::MAX_PACK;
    format!("Pack sizes are whole numbers, 1 to {MAX_PACK}, with commas between them (1, 5, 10), at most {MAX_PACK_SIZES}.")
}

/// Where the BOM lists a part, as typed: `listed`, `consumables` or `left_out`.
///
/// # Errors
/// Any other word.
pub(crate) fn parse_on_bom(text: &str) -> Result<OnBom, CmdError> {
    <OnBom as ecad_model::Word>::parse(text.trim())
        .ok_or_else(|| CmdError::refused(format!("`on_bom` is {}.", <OnBom as ecad_model::Word>::WORDS.join(", "))))
}

/// A stock length as typed, in metres: `2`, `2.5`, `2,5` or `2.5 m`.
///
/// # Errors
/// Anything else, in words.
pub fn parse_stock_length(text: &str) -> Result<Qty, CmdError> {
    let t = text.trim();
    let number = t.strip_suffix(['m', 'M']).unwrap_or(t).trim().replace(',', ".");
    parse_qty(&number, true).map_err(|_| {
        let shown: String = t.chars().take(20).collect();
        CmdError::refused(format!("\"{shown}\" is not a stock length. Write the length of one piece in metres, like 2 or 2.5."))
    })
}

/// The refusal of a stock length on a line that counts pieces.
pub(crate) const STOCK_NEEDS_METRES: &str = "A stock length is for a part counted in metres. Set the unit to m first.";

/// What one saw cut takes from a piece, in thousandths of a millimetre (`bom.saw_cut`; 0 when none was typed).
pub(crate) fn saw_cut(doc: &Document) -> u32 {
    let mm = ecad_model::registry::resolve(doc, &defaults::bom::SAW_CUT, Scope::project()).number();
    (mm.max(0.0) * 1000.0).round() as u32
}

/// A quantity in thousandths: a count of pieces, or metres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Qty(pub u64);

impl Qty {
    pub const ONE: Qty = Qty(1000);

    /// A whole count.
    pub fn count(n: usize) -> Qty {
        Qty(u64::try_from(n).unwrap_or(u64::MAX / 1000).saturating_mul(1000))
    }

    /// Whether it is a whole number.
    pub fn whole(self) -> bool {
        self.0.is_multiple_of(1000)
    }

    /// The sum, or `None` on overflow (never a panic).
    pub fn checked_add(self, o: Qty) -> Option<Qty> {
        self.0.checked_add(o.0).map(Qty)
    }

    /// The product with a count, or `None` on overflow.
    pub fn checked_mul(self, n: usize) -> Option<Qty> {
        u64::try_from(n).ok().and_then(|n| self.0.checked_mul(n)).map(Qty)
    }

    /// As a JSON number: whole numbers as integers, others with their decimals.
    pub fn json(self) -> Value {
        if self.whole() { json!(self.0 / 1000) } else { json!(self.0 as f64 / 1000.0) }
    }
}

impl fmt::Display for Qty {
    /// `4`, `5.6`, `0.75`: at most three decimals, trailing zeros trimmed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (w, r) = (self.0 / 1000, self.0 % 1000);
        if r == 0 {
            return write!(f, "{w}");
        }
        let frac = format!("{r:03}");
        write!(f, "{w}.{}", frac.trim_end_matches('0'))
    }
}

/// A quantity as typed: a number greater than 0 and at most 9 999, with at most three decimals,
/// and whole unless `metres`. Plain digits only (no sign, no exponent, so never NaN or infinity).
///
/// # Errors
/// Anything else, in words.
pub fn parse_qty(text: &str, metres: bool) -> Result<Qty, CmdError> {
    let t = text.trim();
    let shown: String = t.chars().take(20).collect();
    let more = if t.chars().count() > 20 { "…" } else { "" };
    let bad = || CmdError::refused(format!("\"{shown}{more}\" is not a quantity. Write a number greater than 0, at most 9999, like 2 or 3.6."));
    let (w, frac) = t.split_once('.').unwrap_or((t, ""));
    let digits_or_none = |t: &str| t.is_empty() || ecad_model::naming::words::is_digits(t);
    if w.is_empty() && frac.is_empty() || w.len() > 6 || !digits_or_none(w) || !digits_or_none(frac) {
        return Err(bad());
    }
    if frac.len() > 3 {
        return Err(CmdError::refused(format!("\"{shown}{more}\" has more than three decimals.")));
    }
    let whole: u64 = if w.is_empty() { 0 } else { w.parse().map_err(|_| bad())? };
    let thousandths: u64 = if frac.is_empty() { 0 } else { format!("{frac:0<3}").parse().map_err(|_| bad())? };
    let q = whole.checked_mul(1000).and_then(|x| x.checked_add(thousandths)).ok_or_else(bad)?;
    if q == 0 || q > MAX_QTY_MILLI {
        return Err(bad());
    }
    if !metres && !q.is_multiple_of(1000) {
        return Err(CmdError::refused(format!("\"{shown}\" pieces: a count of pieces is whole. Set the unit to m for a length.")));
    }
    Ok(Qty(q))
}

/// A unit as typed: `m` (metres) or `each` (pieces, stored as no unit).
///
/// # Errors
/// Any other word.
pub(crate) fn parse_unit(text: &str) -> Result<bool, CmdError> {
    match text.trim().to_ascii_lowercase().as_str() {
        "m" | "metre" | "metres" | "meter" | "meters" => Ok(true),
        "each" | "pc" | "piece" | "pieces" | "" => Ok(false),
        _ => Err(CmdError::refused("A unit is m (metres) or each.")),
    }
}

// ---------------------------------------------------------------- text values

/// 1 to `max` characters, trimmed, no control characters; empty clears.
pub fn plain(key: &str, value: Option<&str>, max: usize) -> Result<Option<String>, CmdError> {
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Ok(None) };
    if v.chars().count() > max || v.chars().any(char::is_control) {
        return Err(CmdError::refused(format!("`{key}` can be at most {max} characters, with no control characters.")));
    }
    Ok(Some(v.to_string()))
}

// ---------------------------------------------------------------- sub-items

/// What a device's `for` may name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Subs {
    /// Nothing: `for` is refused.
    None,
    /// A fuse bank's fuses, `1`…`n`.
    Fuses(Vec<String>),
    /// A strip's positions by label, and which of them are fuse positions.
    Positions { all: Vec<String>, fuses: Vec<String> },
}

impl Subs {
    fn names(&self) -> &[String] {
        match self {
            Subs::None => &[],
            Subs::Fuses(v) => v,
            Subs::Positions { all, .. } => all,
        }
    }

    /// The fuses a fuse insert would serve (a bank's fuses, a strip's fuse positions).
    pub(crate) fn fuses(&self) -> &[String] {
        match self {
            Subs::None => &[],
            Subs::Fuses(v) => v,
            Subs::Positions { fuses, .. } => fuses,
        }
    }
}

/// What `for` may name on `c`.
pub(crate) fn sub_items(doc: &Document, c: DeviceId) -> Subs {
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        let ps = crate::terminal_strips::terminal_blocks::positions(doc, c);
        let fuses = ps.iter().filter(|p| p.ty.key == crate::symbols::StarterKey::TerminalBlockFuse).map(|p| p.label.clone()).collect();
        return Subs::Positions { all: ps.into_iter().map(|p| p.label).collect(), fuses };
    }
    let fuses = crate::symbols::rules::bank_labels(doc, c);
    if fuses.is_empty() { Subs::None } else { Subs::Fuses(fuses) }
}

/// The names a `for` value lists, ranges of whole numbers expanded (`1-4, 7`), in order, each
/// once.
///
/// # Errors
/// Too long, a range the wrong way round, more than [`MAX_SUBS`] names, or a name that is too long
/// or holds control characters.
pub fn expand_for(text: &str) -> Result<Vec<String>, CmdError> {
    if text.chars().count() > MAX_FOR_CHARS {
        return Err(CmdError::refused(format!("`for` names at most {MAX_SUBS} positions or fuses.")));
    }
    let mut out: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |name: String, out: &mut Vec<String>| -> Result<(), CmdError> {
        if seen.insert(name.clone()) {
            out.push(name);
        }
        if out.len() > MAX_SUBS { Err(CmdError::refused(format!("`for` names at most {MAX_SUBS} positions or fuses."))) } else { Ok(()) }
    };
    for part in text.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let range = p.split_once('-').and_then(|(a, b)| Some((a.trim().parse::<u64>().ok()?, b.trim().parse::<u64>().ok()?)));
        if let Some((a, b)) = range {
            if a > b {
                return Err(CmdError::refused(format!("\"{p}\" goes the wrong way round. Write the smaller number first.")));
            }
            if b - a >= MAX_SUBS as u64 {
                return Err(CmdError::refused(format!("`for` names at most {MAX_SUBS} positions or fuses.")));
            }
            for i in a..=b {
                push(i.to_string(), &mut out)?;
            }
            continue;
        }
        if p.chars().count() > MAX_SUB_CHARS || p.chars().any(char::is_control) {
            let shown: String = p.chars().take(MAX_SUB_CHARS).collect();
            return Err(CmdError::refused(format!("\"{shown}…\" is not a position or fuse: names are at most {MAX_SUB_CHARS} characters.")));
        }
        push(p.to_string(), &mut out)?;
    }
    Ok(out)
}

/// `1-8`, `1, 2, 5-6`: names as ranges of consecutive whole numbers.
pub fn names_words(names: &[String]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(n) = names.get(i) {
        let mut j = i;
        if let Ok(start) = n.parse::<u64>() {
            while names.get(j + 1).and_then(|x| x.parse::<u64>().ok()) == Some(start + (j + 1 - i) as u64) {
                j += 1;
            }
        }
        out.push(if j > i { format!("{n}-{}", names.get(j).map_or("", String::as_str)) } else { n.clone() });
        i = j + 1;
    }
    out.join(", ")
}

/// Check a `for` value on `c`: every name a sub-item of `c`.
fn check_for(doc: &Document, c: DeviceId, text: &str) -> Result<Option<String>, CmdError> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let who = crate::devices::tags::tag_words(doc, c);
    let subs = sub_items(doc, c);
    if subs == Subs::None {
        return Err(CmdError::refused(format!("{who} has nothing to name with for: leave it empty and set qty.")));
    }
    let names = expand_for(t)?;
    for n in &names {
        if !subs.names().contains(n) {
            return Err(CmdError::refused(match &subs {
                Subs::Fuses(f) => format!("{who} has no fuse {n}. Its fuses are {}.", names_words(f)),
                _ => format!("{who} has no position {n}."),
            }));
        }
    }
    Ok(Some(t.to_string()))
}

/// The ops that keep strips' `part.<n>.for` lists on their positions when a renumber plan `ops`
/// relabels their terminals (as it keeps the strips' jumper bars), and the preview lines
/// (`-X05: part line 1 for 1, 5-6 → 1-2, 6`). A list naming no relabelled position is left as
/// typed; names no terminal had stay.
pub(crate) fn renumber_for_ops(keyed: &crate::reports::accessories::Keyed<'_>, ops: &[Op]) -> (Vec<Op>, Vec<String>) {
    let mut out = Vec::new();
    let mut lines = Vec::new();
    for (c, map) in crate::terminal_strips::accessories::relabels(ops) {
        if crate::terminal_strips::strip_of(keyed.doc, c).is_some() {
            moved_for_ops(keyed, c, &map, &BTreeSet::new(), &mut out, &mut lines);
        }
    }
    (out, lines)
}

/// Strip `c`'s part of [`renumber_for_ops`]: `map` its relabels (old → new), `gone` the positions that leave the lists
/// naming them. Returns the lines whose every position goes.
pub(crate) fn moved_for_ops(
    keyed: &crate::reports::accessories::Keyed<'_>, c: DeviceId, map: &BTreeMap<String, String>, gone: &BTreeSet<String>, out: &mut Vec<Op>,
    lines: &mut Vec<String>,
) -> Vec<u8> {
    let mut emptied = Vec::new();
    if let Some(props) = keyed.device(c).map(|x| &x.properties) {
        let tag = crate::devices::tags::tag_words(keyed.doc, c);
        for n in used_lines(props) {
            let key = part_key(n, Field::For);
            let Some(before) = props.get(&key) else { continue };
            let Ok(names) = expand_for(before) else { continue };
            if !names.iter().any(|x| map.contains_key(x) || gone.contains(x)) {
                continue;
            }
            let mut moved: Vec<String> = Vec::with_capacity(names.len());
            for name in names.into_iter().filter(|x| !gone.contains(x)) {
                let m = map.get(&name).cloned().unwrap_or(name);
                if !moved.contains(&m) {
                    moved.push(m);
                }
            }
            if moved.is_empty() {
                emptied.push(n);
                continue;
            }
            let after = names_words(&moved);
            if after != before.trim() {
                lines.push(format!("{tag}: part line {n} for {} \u{2192} {after}", before.trim()));
                out.push(Op::SetProperty { object: ObjectRef::Device(c), key, before: Some(before.clone()), after: Some(after) });
            }
        }
    }
    emptied
}

// ---------------------------------------------------------------- lines

/// One part line as read from a component.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub n: u8,
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    pub description: Option<String>,
    /// What it is, when that was chosen.
    pub part_type: Option<PartType>,
    pub supplier_part_no: Option<String>,
    pub supplier: Option<String>,
    pub datasheet: Option<WebAddress>,
    pub link: Option<WebAddress>,
    /// The sizes it is sold in.
    pub pack_size: PackSizes,
    pub qty: Qty,
    pub metres: bool,
    /// Where the BOM lists it, when that was chosen.
    pub on_bom: Option<OnBom>,
    /// The length one piece is sold in, in metres.
    pub stock_length: Option<Qty>,
    /// The contacts one of it has.
    pub contacts: ContactSet,
    pub kit: Option<String>,
    /// The `for` value as stored, and the names it lists (empty: the device as a whole).
    pub for_text: Option<String>,
    pub subs: Vec<String>,
    /// The connector half the line belongs to (`part.<n>.half`).
    pub half: Option<crate::symbols::Side>,
}

fn clean(v: Option<impl AsRef<str>>) -> Option<String> {
    v.map(|s| s.as_ref().trim().to_string()).filter(|s| !s.is_empty())
}

/// The part lines of numbered `part.` keys, in line order, and the keys that do not read (at most
/// 20 kept). A value that does not parse reads as its default and its key is listed too. Stored
/// accessories are typed, so only an edit's scratch keys can list one (`accessories::from_keys`
/// refuses it).
pub fn lines(props: &Properties) -> (Vec<Line>, Vec<String>) {
    let mut by_n: BTreeMap<u8, Line> = BTreeMap::new();
    let mut bad = Vec::new();
    let note = |k: &str, bad: &mut Vec<String>| {
        if bad.len() < 20 {
            bad.push(k.chars().take(60).collect());
        }
    };
    for (k, v) in props.range(PART_PREFIX.to_string()..) {
        if !k.starts_with(PART_PREFIX) {
            break;
        }
        match parse_part_key(k) {
            Some(Ok((n, f))) => {
                let line = by_n.entry(n).or_insert_with(|| Line { n, qty: Qty::ONE, ..Line::default() });
                match f {
                    Field::ManufacturerPartNo => line.manufacturer_part_no = clean(Some(v)),
                    Field::Manufacturer => line.manufacturer = clean(Some(v)),
                    Field::Description => line.description = clean(Some(v)),
                    Field::Type => match PartType::parse(v) {
                        Some(t) => line.part_type = Some(t),
                        None => note(k, &mut bad),
                    },
                    Field::SupplierPartNo => line.supplier_part_no = clean(Some(v)),
                    Field::Supplier => line.supplier = clean(Some(v)),
                    Field::Datasheet => match WebAddress::new(v) {
                        Ok(a) => line.datasheet = Some(a),
                        Err(_) => note(k, &mut bad),
                    },
                    Field::Link => match WebAddress::new(v) {
                        Ok(a) => line.link = Some(a),
                        Err(_) => note(k, &mut bad),
                    },
                    Field::PackSize => match parse_packs(v) {
                        Ok(p) => line.pack_size = p,
                        Err(_) => note(k, &mut bad),
                    },
                    Field::Kit => line.kit = clean(Some(v)),
                    Field::For => line.for_text = clean(Some(v)),
                    Field::Half => match v.trim() {
                        "s" | "S" => line.half = Some(crate::symbols::Side::Socket),
                        "p" | "P" => line.half = Some(crate::symbols::Side::Plug),
                        _ => note(k, &mut bad),
                    },
                    Field::OnBom => match parse_on_bom(v) {
                        Ok(t) => line.on_bom = Some(t),
                        Err(_) => note(k, &mut bad),
                    },
                    Field::StockLength => match parse_stock_length(v) {
                        Ok(l) => line.stock_length = Some(l),
                        Err(_) => note(k, &mut bad),
                    },
                    Field::Contacts => match crate::references::devices::parse::parse_set(v) {
                        Ok(set) => line.contacts = set,
                        Err(_) => note(k, &mut bad),
                    },
                    Field::Unit => match parse_unit(v) {
                        Ok(m) => line.metres = m,
                        Err(_) => note(k, &mut bad),
                    },
                    Field::Qty => {}
                }
            }
            _ => note(k, &mut bad),
        }
    }
    // Quantities after units (a line's qty is whole unless its unit is metres).
    for line in by_n.values_mut() {
        if let Some(q) = props.get(&part_key(line.n, Field::Qty)) {
            match parse_qty(q, line.metres) {
                Ok(q) => line.qty = q,
                Err(_) => note(&part_key(line.n, Field::Qty), &mut bad),
            }
        }
        if let Some(t) = &line.for_text {
            match expand_for(t) {
                Ok(v) => line.subs = v,
                Err(_) => note(&part_key(line.n, Field::For), &mut bad),
            }
        }
    }
    (by_n.into_values().collect(), bad)
}

/// The line numbers in use on `props`.
pub(crate) fn used_lines(props: &Properties) -> BTreeSet<u8> {
    props
        .range(PART_PREFIX.to_string()..)
        .take_while(|(k, _)| k.starts_with(PART_PREFIX))
        .filter_map(|(k, _)| parse_part_key(k).and_then(Result::ok).map(|(n, _)| n))
        .collect()
}

/// The next free line number: one above the highest, else the lowest gap.
pub fn next_line(used: &BTreeSet<u8>) -> Option<u8> {
    match used.last() {
        None => Some(1),
        Some(m) if *m < MAX_LINES => Some(m + 1),
        Some(_) => (1..=MAX_LINES).find(|n| !used.contains(n)),
    }
}

/// Which of its device's parts a [`PartSetRow`] is.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PartOf {
    /// Its main part (line 0) or an accessory.
    #[default]
    Line,
    /// A connector half's, with that half's tag.
    Half(Half, String),
    /// What a strip buys an accessory or a terminal type as.
    Strip(Slot<'static>),
}

/// One row of a device's part set as the inspector shows it: line 0 the main
/// part, then the part lines.
#[derive(Debug, Clone, PartialEq)]
pub struct PartSetRow {
    pub n: u8,
    /// What an accessory is, when that was chosen; a listed type by its name.
    pub part_type: Option<PartType>,
    /// Which part it is: a connector half's `n` is [`half_line`]'s, a strip part's is above those.
    pub of: PartOf,
    /// What a blank field of it is read as: for a strip's part, the project's default where that applies.
    pub unset: ecad_model::objects::parts::PartLine,
    /// Whether it is counted in pieces and no other way: a connector half, a strip's terminals and accessories.
    pub pieces: bool,
    /// `1`, `3`, `2.5 m`; a `for` line's total (per sub-item × names).
    pub qty: String,
    /// Whether the quantity is typed on the line; a strip's part that has none takes the project's, else one.
    pub qty_typed: bool,
    /// The line's own quantity, as stored and edited, when `qty` is a total that differs from it.
    pub each: Option<String>,
    pub manufacturer: Option<String>,
    pub manufacturer_part_no: Option<String>,
    pub description: Option<String>,
    /// The words of a main part or a half while it has none of its own: the device's description, the half's default.
    pub described: Option<String>,
    pub supplier_part_no: Option<String>,
    pub supplier: Option<String>,
    /// The web addresses of its datasheet and of the company's own place for it.
    pub datasheet: Option<String>,
    pub link: Option<String>,
    /// The sizes it is sold in, `1, 5, 10`.
    pub pack_size: Option<String>,
    /// Where the BOM lists it: as chosen, else as what the thing is.
    pub on_bom: OnBom,
    /// Where it is listed with nothing chosen.
    pub on_bom_unset: OnBom,
    /// The length one piece is sold in, in metres.
    pub stock_length: Option<String>,
    /// Whether it is counted in metres, so may have a stock length.
    pub metres: bool,
    /// The contacts one of it has, `1NO+1NC`, and whether it can have any: a device's main part and its accessories.
    pub contacts: Option<String>,
    pub takes_contacts: bool,
    /// Whether it can be made the main part: an accessory of anything but a strip, whose main part is its terminals.
    pub can_be_main: bool,
    /// The kit it belongs to, and the fuses or positions it serves, as typed (`1-3, 5`).
    pub kit: Option<String>,
    /// The connector half an accessory is for; none on any other device's.
    pub half: Option<HalfOf>,
    pub serves: Option<String>,
    /// Whether the device has fuses or positions a line can serve.
    pub can_serve: bool,
    /// `kit Starter set`, `for 1,2,4`.
    pub note: Option<String>,
}

/// The half of its connector an accessory is for, and what the two are called.
#[derive(Debug, Clone, PartialEq)]
pub struct HalfOf {
    /// As chosen, else the half the BOM lists the line under: the first drawn.
    pub now: Half,
    /// The socket half's tag, then the plug half's.
    pub tags: [String; 2],
}

/// The half a line of connector `c` that names none is for, and the two halves' tags; none for any other device.
fn first_half(doc: &Document, c: DeviceId) -> Option<HalfOf> {
    use crate::symbols::Side;
    crate::connectors::connector_of(doc, c).filter(|x| x.mating)?;
    let first = crate::connectors::bom_halves(doc, c, &mut Default::default()).first().map(|h| h.side);
    let now = if first == Some(Side::Plug) { Half::Plug } else { Half::Socket };
    Some(HalfOf { now, tags: [Side::Socket, Side::Plug].map(|s| crate::connectors::half_tag(doc, c, s)) })
}

/// Where the BOM lists device `d`'s main part with nothing chosen: a busbar with the Consumables.
fn main_unset(d: &ecad_model::Device) -> OnBom {
    if matches!(d.device_type, ecad_model::objects::devices::DeviceType::Busbar(_)) { OnBom::Consumables } else { OnBom::Listed }
}

/// Where the BOM lists device `d`'s main part: as chosen, else as what it is.
pub(crate) fn main_on_bom(d: &ecad_model::Device) -> OnBom {
    d.main.as_deref().and_then(|m| m.on_bom).unwrap_or_else(|| main_unset(d))
}

/// Whether something to buy is typed on device `d`: its own part, a further line or a connector half's part, or it is a
/// strip, which is its terminals.
pub(crate) fn holds_parts(d: &ecad_model::Device) -> bool {
    use ecad_model::objects::devices::DeviceType;
    let of_its_type = match &d.device_type {
        DeviceType::TerminalStrip(_) => true,
        DeviceType::Connector(x) => [false, true].map(|plug| x.half(plug).is_bought()).contains(&true),
        _ => false,
    };
    of_its_type || !d.accessories.is_empty() || d.main.as_deref().is_some_and(ecad_model::objects::parts::PartLine::is_bought)
}

/// The number a connector half's part goes by among its connector's part lines, above every accessory's.
fn half_line(half: Half) -> u8 {
    MAX_LINES + if half == Half::Socket { 1 } else { 2 }
}

/// The row of a part held for something of its device's own (`of`), counted in pieces. Blank, it is listed where `unset` is.
fn held_row(n: u8, of: PartOf, part: &ecad_model::objects::parts::PartLine, on_bom_unset: OnBom) -> PartSetRow {
    PartSetRow {
        n,
        part_type: None,
        of,
        unset: Default::default(),
        pieces: true,
        qty: part.count().to_string(),
        qty_typed: true,
        each: None,
        manufacturer: clean(part.manufacturer()),
        manufacturer_part_no: clean(part.manufacturer_part_no()),
        description: clean(part.description.as_ref()),
        described: None,
        supplier_part_no: clean(part.supplier_part_no()),
        supplier: clean(part.supplier()),
        datasheet: clean(part.datasheet()),
        link: clean(part.link()),
        pack_size: (!part.pack_size.is_empty()).then(|| part.pack_size.to_string()),
        on_bom: part.on_bom.unwrap_or(on_bom_unset),
        on_bom_unset,
        stock_length: None,
        metres: false,
        contacts: None,
        takes_contacts: false,
        can_be_main: false,
        kit: None,
        half: None,
        serves: None,
        can_serve: false,
        note: None,
    }
}

/// The parts of connector `c`'s two halves, drawn or not; none for any other device.
fn half_rows(doc: &Document, c: DeviceId, d: &ecad_model::Device) -> Vec<PartSetRow> {
    let Some(x) = d.device_type.as_connector() else { return Vec::new() };
    let drawn = crate::connectors::drawn(doc, c);
    let unset = main_on_bom(d);
    let row = |half: Half| {
        let side = if half == Half::Plug { crate::symbols::Side::Plug } else { crate::symbols::Side::Socket };
        let of = PartOf::Half(half, crate::connectors::half_tag(doc, c, side));
        PartSetRow {
            described: crate::connectors::half_words(doc, c, side, &drawn).map(|w| w.english()),
            ..held_row(half_line(half), of, x.half(half == Half::Plug), unset)
        }
    };
    [Half::Socket, Half::Plug].map(row).into()
}

/// The line a strip's first part goes by, above a connector half's.
const STRIP_LINE: u8 = 110;

/// What strip `c` buys its accessories and terminal types as, but feed-through's, which is its main part; none for any
/// other device. A blank field of one takes the project's default for every strip.
fn strip_rows(doc: &Document, c: DeviceId) -> Vec<PartSetRow> {
    use crate::terminal_strips::{parts, terminal_blocks};
    if crate::terminal_strips::strip_of(doc, c).is_none() {
        return Vec::new();
    }
    let slots = parts::panel_slots(doc, c).into_iter().filter(|s| *s != Slot::Type(terminal_blocks::feedthrough()));
    let row = |(n, slot): (u8, Slot<'static>)| {
        let (own, unset) = (parts::own(doc, parts::Owner::Strip(c), &slot), parts::own(doc, parts::Owner::Project, &slot));
        let line = own.over(&unset);
        PartSetRow {
            qty: line.count().to_string(),
            qty_typed: own.qty.is_some(),
            unset: line,
            ..held_row(n, PartOf::Strip(slot), &own, unset.on_bom.unwrap_or(OnBom::Listed))
        }
    };
    (STRIP_LINE..=u8::MAX).zip(slots).map(row).collect()
}

/// The part set of `c`, line 0 first; empty when `c` has no further part (the section is then not
/// shown). A connector's half counts once it is bought; a strip's own parts are its terminal plan's.
pub fn part_set(doc: &Document, c: DeviceId) -> Vec<PartSetRow> {
    let mut rows = part_rows(doc, c);
    rows.retain(|r| match r.of {
        PartOf::Line => true,
        PartOf::Half(..) => r.manufacturer_part_no.is_some() || r.manufacturer.is_some() || r.supplier.is_some() || r.supplier_part_no.is_some(),
        PartOf::Strip(_) => false,
    });
    if rows.len() > 1 { rows } else { Vec::new() }
}

/// The web addresses of the main part of `c`, its datasheet and its link; a strip's own, else the project's.
pub fn web_addresses(doc: &Document, c: DeviceId) -> [Option<WebAddress>; 2] {
    let Some(d) = doc.devices().get(&c) else { return [None, None] };
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        let line = crate::terminal_strips::parts::resolved(doc, c, &Slot::Type(crate::terminal_strips::terminal_blocks::feedthrough()));
        return [line.datasheet, line.link];
    }
    d.main.as_deref().map(|m| [m.datasheet.clone(), m.link.clone()]).unwrap_or_default()
}

/// The part lines of `c`: its main part (line 0; one piece and blank fields when none is chosen), a connector's two
/// halves or a strip's accessories and terminal types, then its further lines. Empty only when there is no such device.
pub fn part_rows(doc: &Document, c: DeviceId) -> Vec<PartSetRow> {
    let Some(comp) = doc.devices().get(&c) else { return Vec::new() };
    let (lines, _) = lines(&crate::reports::accessories::as_keys(&comp.accessories));
    let main = comp.main.as_deref();
    let strip = crate::terminal_strips::strip_of(doc, c).is_some();
    let unset = match strip {
        true => crate::terminal_strips::parts::resolved(doc, c, &Slot::Type(crate::terminal_strips::terminal_blocks::feedthrough())),
        false => Default::default(),
    };
    let counted = if strip { Some(&unset) } else { main };
    let qty = Qty(counted.map_or(Qty::ONE.0, |m| m.count().0));
    let metres = main.is_some_and(|m| m.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres);
    let takes_contacts = comp.device_type.as_contacts().is_some();
    let mut out = vec![PartSetRow {
        n: 0,
        part_type: None,
        of: PartOf::Line,
        unset: unset.clone(),
        pieces: strip,
        qty: if metres { format!("{qty} m") } else { qty.to_string() },
        qty_typed: !strip || main.is_some_and(|m| m.qty.is_some()),
        each: None,
        manufacturer: clean(comp.manufacturer()),
        manufacturer_part_no: clean(comp.manufacturer_part_no()),
        description: clean(main.and_then(|m| m.description.as_ref())),
        described: clean(comp.description.as_ref()),
        supplier_part_no: clean(comp.supplier_part_no()),
        supplier: clean(main.and_then(|m| m.supplier())),
        datasheet: clean(main.and_then(|m| m.datasheet())),
        link: clean(main.and_then(|m| m.link())),
        pack_size: main.map(|m| &m.pack_size).filter(|p| !p.is_empty()).map(ToString::to_string),
        on_bom: main_on_bom(comp),
        on_bom_unset: main_unset(comp),
        stock_length: main.and_then(|m| m.stock_length).map(|l| l.to_string()),
        metres,
        contacts: main.and_then(|m| m.text(CONTACTS_KEY)),
        takes_contacts,
        can_be_main: false,
        kit: None,
        half: None,
        serves: None,
        can_serve: false,
        note: None,
    }];
    out.extend(half_rows(doc, c, comp));
    out.extend(strip_rows(doc, c));
    let can_serve = !lines.is_empty() && sub_items(doc, c) != Subs::None;
    let halves = if lines.is_empty() { None } else { first_half(doc, c) };
    for l in lines {
        let n_subs = l.subs.len();
        let total = if l.for_text.is_some() { l.qty.checked_mul(n_subs).unwrap_or(l.qty) } else { l.qty };
        let words = |q: Qty| if l.metres { format!("{q} m") } else { q.to_string() };
        let note = match (&l.kit, &l.for_text) {
            (Some(k), Some(f)) => Some(format!("kit {k}, for {f}")),
            (Some(k), None) => Some(format!("kit {k}")),
            (None, Some(f)) => Some(format!("for {f}")),
            (None, None) => None,
        };
        out.push(PartSetRow {
            n: l.n,
            of: PartOf::Line,
            unset: Default::default(),
            pieces: false,
            part_type: l.part_type.as_ref().and_then(|t| crate::styles::parttype::shown(doc, t)),
            qty: words(total),
            qty_typed: true,
            each: (total != l.qty).then(|| words(l.qty)),
            manufacturer: l.manufacturer,
            manufacturer_part_no: l.manufacturer_part_no,
            description: l.description,
            described: None,
            supplier_part_no: l.supplier_part_no,
            supplier: l.supplier,
            datasheet: l.datasheet.as_ref().map(ToString::to_string),
            link: l.link.as_ref().map(ToString::to_string),
            pack_size: (!l.pack_size.is_empty()).then(|| l.pack_size.to_string()),
            on_bom: l.on_bom.unwrap_or(OnBom::Listed),
            on_bom_unset: OnBom::Listed,
            stock_length: l.stock_length.map(|l| l.to_string()),
            metres: l.metres,
            contacts: (!l.contacts.is_empty()).then(|| l.contacts.to_string()),
            takes_contacts,
            can_be_main: !strip,
            kit: l.kit,
            half: halves.clone().map(|h| match l.half {
                Some(crate::symbols::Side::Plug) => HalfOf { now: Half::Plug, ..h },
                Some(crate::symbols::Side::Socket) => HalfOf { now: Half::Socket, ..h },
                Some(crate::symbols::Side::Both) | None => h,
            }),
            serves: l.for_text,
            can_serve,
            note,
        });
    }
    out
}

// ---------------------------------------------------------------- setprop

/// Whether `c` takes part lines: a device or strip (a tag and no `kind`).
pub(crate) fn takes_lines(doc: &Document, c: DeviceId) -> bool {
    crate::locations::is_device(doc, c)
}

/// Whether [`setprop_rule`] has an opinion on `key` of `c`.
pub(crate) fn is_bom_key(key: &str) -> bool {
    key.starts_with(PART_PREFIX)
}

/// The `setprop` rule for the part keys on component `c`: `part.<n>.*` (the main
/// part's `supplier_part_no` is a device field). Returns the value to store.
///
/// # Errors
/// Every refusal, in words. Clearing a part line key is always allowed.
pub(crate) fn setprop_rule(
    keyed: &crate::reports::accessories::Keyed<'_>, c: DeviceId, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    let doc = keyed.doc;
    let props = keyed.device(c).map(|x| &x.properties);
    let clearing = value.map(str::trim).is_none_or(str::is_empty);
    let Some(parsed) = parse_part_key(key) else { return Ok(value.map(str::to_string)) };
    if clearing {
        return Ok(None);
    }
    let (n, f) = parsed?;
    if !takes_lines(doc, c) {
        return Err(CmdError::refused(PARTLINE_FOR_DEVICES));
    }
    let metres = props.and_then(|p| p.get(&part_key(n, Field::Unit))).is_some_and(|u| parse_unit(u).unwrap_or(false));
    let qty = props.and_then(|p| p.get(&part_key(n, Field::Qty))).map(String::as_str);
    field_value(doc, c, f, value, metres, qty)
}

/// A unit value, checked against the quantity it will apply to.
fn unit_value(qty: Option<&str>, value: Option<&str>) -> Result<Option<String>, CmdError> {
    let metres = parse_unit(value.unwrap_or(""))?;
    if !metres && let Some(q) = qty.and_then(|q| parse_qty(q, true).ok()).filter(|q| !q.whole()) {
        return Err(CmdError::refused(format!("The quantity is {q}: a count of pieces is whole. Set a whole quantity first.")));
    }
    Ok(metres.then(|| METRES.to_string()))
}

/// A web address typed in `field`, as it is stored.
fn web_value(field: &str, value: Option<&str>) -> Result<Option<String>, CmdError> {
    crate::reports::commands::parts::web_address(field, value).map(|a| a.map(|a| a.to_string()))
}

/// One field's value for a line of `c` (with the line's unit `metres` and stored `qty`).
fn field_value(doc: &Document, c: DeviceId, f: Field, value: Option<&str>, metres: bool, qty: Option<&str>) -> Result<Option<String>, CmdError> {
    let key = f.word();
    match f {
        Field::ManufacturerPartNo | Field::Manufacturer | Field::Description => crate::devices::json::property_value(doc, key, value),
        Field::Type => match value.map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) => crate::styles::parttype::read(doc, v).map(|t| Some(t.to_string())),
        },
        Field::SupplierPartNo | Field::Supplier => plain(key, value, MAX_ARTICLE_CHARS),
        Field::Datasheet => web_value(DATASHEET, value),
        Field::Link => web_value(LINK, value),
        Field::PackSize => match value.map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) => parse_packs(v).map(|p| (!p.is_empty()).then(|| p.to_string())),
        },
        Field::OnBom => match value.map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) => parse_on_bom(v).map(|t| Some(ecad_model::Word::word(t).to_string())),
        },
        Field::StockLength => match value.map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(_) if !metres => Err(CmdError::refused(STOCK_NEEDS_METRES)),
            Some(v) => parse_stock_length(v).map(|l| Some(l.to_string())),
        },
        Field::Contacts => {
            let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
            let set = crate::references::devices::parse::part_contacts(d, &crate::devices::tags::tag_words(doc, c), value)?;
            Ok((!set.is_empty()).then(|| set.to_string()))
        }
        Field::Kit => plain(key, value, MAX_KIT_CHARS),
        Field::Qty => match value.map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) => parse_qty(v, metres).map(|_| Some(v.to_string())),
        },
        Field::Unit => unit_value(qty, value),
        Field::For => check_for(doc, c, value.unwrap_or("")),
        // Only on a connector, `s` or `p`.
        Field::Half => match value.map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(_) if !crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) => Err(CmdError::refused(format!(
                "`half` is for a connector's part lines; {} is not a connector.",
                crate::devices::tags::tag_words(doc, c)
            ))),
            Some(v) if v.eq_ignore_ascii_case("s") || v.eq_ignore_ascii_case("p") => Ok(Some(v.to_ascii_lowercase())),
            Some(_) => Err(CmdError::refused("`half` is s (the socket half) or p (the plug half).")),
        },
    }
}

// ---------------------------------------------------------------- defaults

/// Whether the BOM shows its Article number column (`bom.column.supplier_part_no`).
pub(crate) fn article_column(doc: &Document) -> bool {
    ecad_model::naming::words::flag(ecad_model::registry::resolve(doc, &defaults::bom::COLUMN_ARTICLE, Scope::project()).word()) == Some(true)
}

/// Whether the BOM shows its Datasheet and its Link column (`bom.column.datasheet`, `bom.column.link`).
pub(crate) fn web_columns(doc: &Document) -> [bool; 2] {
    let on = |e| ecad_model::naming::words::flag(ecad_model::registry::resolve(doc, e, Scope::project()).word()) == Some(true);
    [on(&defaults::bom::COLUMN_DATASHEET), on(&defaults::bom::COLUMN_LINK)]
}

/// Whether the BOM shows its Part type column (`bom.column.part_type`).
pub(crate) fn part_type_column(doc: &Document) -> bool {
    ecad_model::naming::words::flag(ecad_model::registry::resolve(doc, &defaults::bom::COLUMN_PART_TYPE, Scope::project()).word()) == Some(true)
}

/// The BOM's rating columns (`bom.column.rating`): field words, in order; none when unset or not
/// readable.
pub(crate) fn rating_columns(doc: &Document) -> Vec<&'static str> {
    rating_column_words(&ecad_model::registry::resolve(doc, &defaults::bom::COLUMN_RATING, Scope::project()).text()).unwrap_or_default()
}

/// The BOM's user field columns (`bom.column.user`): the fields ticked that have a name, one for each name.
pub(crate) fn user_columns(doc: &Document) -> Vec<FieldId> {
    let mut names = BTreeSet::new();
    let mut out = shown_user_columns(doc, &defaults::bom::COLUMN_USER);
    out.retain(|f| crate::required_fields::name_of(doc, *f).is_some_and(|n| names.insert(n.to_lowercase())));
    out
}

/// The cable report's user field columns (`bom.column.cable_user`): the fields ticked that have a name.
pub(crate) fn cable_user_columns(doc: &Document) -> Vec<FieldId> {
    shown_user_columns(doc, &defaults::bom::CABLE_COLUMN_USER)
}

fn shown_user_columns(doc: &Document, key: &'static ecad_model::registry::Entry) -> Vec<FieldId> {
    let ticked = user_column_words(&ecad_model::registry::resolve(doc, key, Scope::project()).text()).unwrap_or_default();
    ticked.into_iter().filter(|f| crate::required_fields::name_of(doc, *f).is_some()).collect()
}

/// The user fields `text` names: `none`, or their words (`device.user_1`) separated by commas, each once; `None` when a
/// word is no user field's.
pub(crate) fn user_column_words(text: &str) -> Option<Vec<FieldId>> {
    if text.trim().eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for w in text.split(',').map(str::trim) {
        let f = FieldId::parse(w).filter(|f| f.user_no().is_some() && !out.contains(f))?;
        out.push(f);
    }
    Some(out)
}

/// The rating columns `text` names: `none`, or rating field words of any group separated by
/// commas, each once; `None` when a word is no group's field.
pub(crate) fn rating_column_words(text: &str) -> Option<Vec<&'static str>> {
    use ecad_model::Word;
    use ecad_model::objects::devices::DeviceGroup;
    if text.trim().eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut out: Vec<&'static str> = Vec::new();
    for w in text.split(',').map(str::trim) {
        let word = DeviceGroup::ALL.iter().find_map(|g| g.rating_fields().iter().find(|f| f.word.eq_ignore_ascii_case(w)))?.word;
        if out.contains(&word) {
            return None;
        }
        out.push(word);
    }
    Some(out)
}

/// Every rating column the BOM can show: each rating field word of any group once, with its
/// header, in group order.
pub fn rating_column_choices() -> Vec<(&'static str, &'static str)> {
    use ecad_model::Word;
    use ecad_model::objects::devices::{DeviceGroup, FieldSource};
    let mut out: Vec<(&'static str, &'static str)> = Vec::new();
    for f in DeviceGroup::ALL.iter().flat_map(|g| g.rating_fields()).filter(|f| f.source != FieldSource::Kind) {
        if !out.iter().any(|(w, _)| *w == f.word) {
            out.push((f.word, rating_column_label(f.word)));
        }
    }
    out
}

/// A rating column's header: the label most groups with that field give it (`Rated current`),
/// the first group's on a tie.
pub(crate) fn rating_column_label(word: &str) -> &'static str {
    use ecad_model::Word;
    use ecad_model::objects::devices::DeviceGroup;
    let labels: Vec<&'static str> = DeviceGroup::ALL.iter().filter_map(|g| g.rating_field(word)).map(|f| f.label).collect();
    let count = |l: &&str| labels.iter().filter(|x| *x == l).count();
    let mut best: Option<&'static str> = None;
    for l in &labels {
        if best.is_none_or(|b| count(l) > count(&b)) {
            best = Some(l);
        }
    }
    best.unwrap_or("Rating")
}

/// How the BOM is made, chosen when it is: which wires and cables it lists, and the level of locations it is rolled up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Setup {
    pub cables: defaults::bom::CablesOnBom,
    pub wires: defaults::bom::WiresOnBom,
    pub roll_up: defaults::bom::RollUp,
}

impl Setup {
    /// The project's, else its company standard's.
    pub fn of(doc: &Document) -> Setup {
        let at = Scope::project();
        Setup {
            cables: ecad_model::registry::resolve(doc, &defaults::bom::CABLES, at).choice().unwrap_or_default(),
            wires: ecad_model::registry::resolve(doc, &defaults::bom::WIRES, at).choice().unwrap_or_default(),
            roll_up: ecad_model::registry::resolve(doc, &defaults::bom::ROLL_UP, at).choice().unwrap_or_default(),
        }
    }
}

/// How the ruled BOM page is set up (`bom.page.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageView {
    pub form: defaults::bom::PageForm,
    pub group: defaults::bom::PageGroup,
    pub tags: defaults::bom::PageTags,
    /// Its columns, in order (`bom.page.columns`).
    pub columns: Vec<defaults::bom::PageColumn>,
}

impl PageView {
    /// The project's settings.
    pub fn of(doc: &Document) -> PageView {
        let at = Scope::project();
        let columns = ecad_model::registry::resolve(doc, &defaults::bom::PAGE_COLUMNS, at).text();
        let builtin = || match defaults::bom::PAGE_COLUMNS.builtin() {
            ecad_model::registry::Value::Text(t) => defaults::bom::page_columns_words(t).unwrap_or_default(),
            _ => Vec::new(),
        };
        PageView {
            form: ecad_model::registry::resolve(doc, &defaults::bom::PAGE_FORM, at).choice().unwrap_or_default(),
            group: ecad_model::registry::resolve(doc, &defaults::bom::PAGE_GROUP, at).choice().unwrap_or_default(),
            tags: ecad_model::registry::resolve(doc, &defaults::bom::PAGE_TAGS, at).choice().unwrap_or_default(),
            columns: defaults::bom::page_columns_words(&columns).unwrap_or_else(builtin),
        }
    }
}

/// `tags` written as the ruled BOM page writes them: each one, or with runs of three or more tags of one prefix and
/// consecutive numbers consolidated (`-X01…-X05`). A tag not in the usual form (a sub-part, a half) stays as it is.
///
/// # Example
/// ```
/// use ecad_electrical::reports::bom::tag_runs;
/// let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
/// assert_eq!(tag_runs(&t(&["-X01", "-X02", "-X03", "-X05", "-K01"]), true), "-X01…-X03, -X05, -K01");
/// assert_eq!(tag_runs(&t(&["-X01", "-X02"]), true), "-X01, -X02");
/// ```
pub fn tag_runs(tags: &[String], runs: bool) -> String {
    if !runs {
        return tags.join(", ");
    }
    // A tag's shape: its prefix, number and printed width (so `-X9` and `-X10` of one padding run together).
    let shape = |t: &str| {
        let (p, n) = ecad_model::naming::tag::parse(t)?;
        Some((t.starts_with('-'), p, n))
    };
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tags.len() {
        let mut j = i;
        if let Some((dash, p, n)) = tags.get(i).and_then(|t| shape(t)) {
            while let Some((d2, p2, n2)) = tags.get(j + 1).and_then(|t| shape(t)) {
                if d2 != dash || p2 != p || n2 != n + (j + 1 - i) as u64 {
                    break;
                }
                j += 1;
            }
        }
        match (tags.get(i), tags.get(j)) {
            (Some(a), Some(b)) if j >= i + 2 => out.push(format!("{a}\u{2026}{b}")),
            _ => out.extend(tags.get(i..=j).unwrap_or_default().iter().cloned()),
        }
        i = j + 1;
    }
    out.join(", ")
}

/// Whether part lines are listed under their device (`bom.lines = nested`).
pub(crate) fn lines_nested(doc: &Document) -> bool {
    ecad_model::registry::resolve(doc, &defaults::bom::LINES, Scope::project()).choice() == Some(defaults::bom::BomLines::Nested)
}

/// Whether a new item's unit is metres (`bom.item.unit = m`).
pub fn item_unit_metres(doc: &Document) -> bool {
    use ecad_model::objects::loose_part::ItemUnit;
    ecad_model::registry::resolve(doc, &defaults::bom::ITEM_UNIT, Scope::project()).choice::<ItemUnit>() == Some(ItemUnit::Metres)
}

/// The ops writing `fields` on line `n` of `c`, every value checked.
pub(crate) fn line_ops(
    keyed: &crate::reports::accessories::Keyed<'_>, c: DeviceId, n: u8, fields: &[(Field, Option<String>)],
) -> Result<Vec<Op>, CmdError> {
    let props = keyed.device(c).map(|x| &x.properties).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let given = |f: Field| fields.iter().find(|(g, _)| *g == f).map(|(_, v)| v.clone());
    let metres = match given(Field::Unit) {
        Some(u) => parse_unit(u.as_deref().unwrap_or(""))?,
        None => props.get(&part_key(n, Field::Unit)).is_some_and(|u| parse_unit(u).unwrap_or(false)),
    };
    let qty = match given(Field::Qty) {
        Some(q) => q,
        None => props.get(&part_key(n, Field::Qty)).cloned(),
    };
    let mut ops = Vec::new();
    for (f, v) in fields {
        let after = match f {
            Field::Unit => unit_value(qty.as_deref(), v.as_deref())?,
            _ => field_value(keyed.doc, c, *f, v.as_deref(), metres, qty.as_deref())?,
        };
        let key = part_key(n, *f);
        let before = props.get(&key).cloned();
        if before != after {
            ops.push(Op::SetProperty { object: ObjectRef::Device(c), key, before, after });
        }
    }
    Ok(ops)
}

/// `Slotted trunking 50x75, 3.6 m in +CP1` (the location's code from the list).
pub(crate) fn item_words(doc: &Document, item: &LoosePart) -> String {
    let unit = if item.unit() == ecad_model::objects::loose_part::ItemUnit::Metres { " m" } else { "" };
    let (d, q) = (item.description().unwrap_or("(no description)"), item.qty());
    let tag = item.tag.as_ref().map_or_else(String::new, |t| format!("{t} "));
    match item.location.map(|l| crate::locations::designations::display(doc, "location", &l.hex())) {
        Some(l) => format!("{tag}{d}, {q}{unit} in {l}"),
        None => format!("{tag}{d}, {q}{unit}"),
    }
}

/// Whether a stored value equals `want` (trimmed, case-insensitive).
fn same(v: Option<impl AsRef<str>>, want: &str) -> bool {
    v.is_some_and(|x| x.as_ref().trim().eq_ignore_ascii_case(want))
}

/// Where `article` writes one supplier part number.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ArticleTarget<'a> {
    /// A key of an object (a device's field or part line, a strip's part, the project's strip
    /// default) and what it is (`device`, `line`, `strip`).
    Key(ObjectRef, String, &'static str),
    /// A strip's part slot, or the project's default for it, at the level its part number is stored at.
    Strip(crate::terminal_strips::parts::Owner, crate::terminal_strips::parts::Slot<'a>),
    /// An item: its `supplier_part_no`.
    Item(LoosePartId),
    /// A connector's half, `true` its plug.
    Half(DeviceId, bool),
}

impl ArticleTarget<'_> {
    /// What it is, in words: `device`, `line`, `strip` or `item`.
    pub(crate) fn what(&self) -> &'static str {
        match self {
            ArticleTarget::Key(_, _, w) => w,
            ArticleTarget::Item(_) => "item",
            ArticleTarget::Strip(..) => "strip",
            ArticleTarget::Half(..) => "half",
        }
    }
}

/// The article keys `article` writes for part number `pn` (and manufacturer `manufacturer`) on `doc`. A strip's
/// terminal, accessory and jumper parts are written at the level their part number is stored at:
/// the strip's own line, else the project's default (a jumper bar's own part: else the strip's jumper part).
pub(crate) fn article_targets<'a>(keyed: &crate::reports::accessories::Keyed<'a>, pn: &str, manufacturer: Option<&str>) -> Vec<ArticleTarget<'a>> {
    let doc = keyed.doc;
    let mut out = Vec::new();
    for (id, p) in doc.loose_parts() {
        let maker_ok = manufacturer.is_none_or(|m| same(p.part.manufacturer(), m));
        if same(p.part.manufacturer_part_no(), pn) && maker_ok {
            out.push(ArticleTarget::Item(*id));
        }
    }
    for c in doc.devices().keys() {
        let Some(comp) = keyed.device(*c) else { continue };
        let props = &comp.properties;
        if comp.tag.is_none() {
            continue;
        }
        let maker_ok = |k: &str| manufacturer.is_none_or(|m| same(comp.get(k), m));
        let strip = crate::terminal_strips::strip_of(doc, *c).is_some();
        if same(comp.manufacturer_part_no(), pn) && maker_ok(ecad_model::objects::devices::MANUFACTURER_KEY) && !strip {
            out.push(ArticleTarget::Key(ObjectRef::Device(*c), SUPPLIER_PART_NO_KEY.to_string(), "device"));
        }
        if let Some(x) = comp.device_type.as_connector() {
            let bought = |h: &ecad_model::objects::parts::PartLine| {
                same(h.manufacturer_part_no(), pn) && manufacturer.is_none_or(|m| same(h.manufacturer(), m))
            };
            out.extend([false, true].into_iter().filter(|plug| bought(x.half(*plug))).map(|plug| ArticleTarget::Half(*c, plug)));
        }
        if strip {
            use crate::terminal_strips::parts::{self, Owner};
            for slot in parts::slots_of(doc, *c) {
                let own = parts::own(doc, Owner::Strip(*c), &slot);
                let line = parts::resolved(doc, *c, &slot);
                if own.manufacturer_part_no().is_some()
                    && same(line.manufacturer_part_no(), pn)
                    && manufacturer.is_none_or(|m| same(line.manufacturer(), m))
                {
                    out.push(ArticleTarget::Strip(Owner::Strip(*c), slot));
                }
            }
        }
        for n in used_lines(props) {
            if same(props.get(&part_key(n, Field::ManufacturerPartNo)), pn) && maker_ok(&part_key(n, Field::Manufacturer)) {
                out.push(ArticleTarget::Key(ObjectRef::Device(*c), part_key(n, Field::SupplierPartNo), "line"));
            }
        }
    }
    // The project's strip part defaults.
    for slot in crate::terminal_strips::parts::project_slots(doc) {
        let line = crate::terminal_strips::parts::own(doc, crate::terminal_strips::parts::Owner::Project, &slot);
        if same(line.manufacturer_part_no(), pn) && manufacturer.is_none_or(|m| same(line.manufacturer(), m)) {
            out.push(ArticleTarget::Strip(crate::terminal_strips::parts::Owner::Project, slot));
        }
    }
    out
}
