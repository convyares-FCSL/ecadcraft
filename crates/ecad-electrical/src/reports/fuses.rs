//! The fuse list ([`ecad_model::objects::report::FUSES`]): every fuse of the project, a fuse bank's outputs one by one, with what each
//! supplies.
//!
//! # Semantics
//! - A row is a fuse: a single fuse or fuse terminal (`-F01`), or one output of a fuse bank (`-F11:2`).
//! - What a fuse supplies (the page's **Description** column, as a drawing pack names it) is typed data: a bank
//!   output's stored `serves` text (`setprop serves.<n>`), a single fuse's or fuse terminal's (`setprop serves`).
//!   With none typed, the cell shows the devices the fuse feeds, from the load tree, written
//!   `(feeds -K01, -H01)`: the brackets and the word mark it as worked out, so a printed list never passes it off
//!   as typed text. The device's description says what the fuse is, never what it supplies, so the list never
//!   reads it.
//! - A bank output's Type, part and supplier are its fuse insert's: the part line whose `for` names the output.
//!   An output with no insert line leaves them blank; the bank's own part is the bank, never the fuse.
//! - A bank output's own designation (`setprop mark.<n>`) names its row after the bank's tag (`-FB01 F01`); with none it is
//!   `-FB01:1`.
//! - Rows are in tag order, a bank's outputs in output order.

use std::borrow::Cow;

use ecad_model::objects::devices::protection::{FuseBank, Protection, Serves};
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::FuseColumn;
use ecad_model::{DeviceId, DeviceType, Document, ObjectRef, Op, Word};

use super::kept::{Judge, ListRows, Read, RowsOf};
use super::{Cell, ReportColumn};

use crate::circuits::load_tree::{LoadTree, SourceKey};
use crate::error::CmdError;

/// The `setprop` key of what a single fuse or fuse terminal supplies.
pub const SERVES_KEY: &str = "serves";
/// The `setprop` key prefix of what a bank output supplies: `serves.<n>`.
pub const SERVES_PREFIX: &str = "serves.";
/// The `setprop` key prefix of a bank output's designation: `mark.<n>`.
pub const MARK_PREFIX: &str = "mark.";
/// Most devices a worked-out Description cell names.
const MAX_FED: usize = 4;

/// One row of the fuse list.
#[derive(Debug, Clone, PartialEq)]
pub struct FuseRow {
    pub device: DeviceId,
    /// `-F01`, or `-F11:2` for a bank's output.
    pub fuse: String,
    /// What it supplies: typed, or `(feeds …)` worked out.
    pub supplies: String,
    /// Whether `supplies` was worked out from the load tree.
    pub derived: bool,
    /// What the fuse insert is: its part line's description, else the device's shown description (never the rating).
    pub kind: String,
    /// Its rating, as typed (`4 A, T, 5x20`).
    pub rating: String,
    /// Who makes it, and their number for it.
    pub manufacturer: String,
    pub manufacturer_part_no: String,
    /// Who it is ordered from, and its number there (the supplier part number).
    pub supplier: String,
    pub supplier_part: String,
    /// The tag of its location (`+CP1`).
    pub location: String,
}

/// The fuses of `doc`, in tag order.
pub fn rows(doc: &Document) -> Vec<FuseRow> {
    rows_with(doc, None)
}

/// [`rows`] with the load tree already built (built here when a typed text is missing).
pub fn rows_with(doc: &Document, tree: Option<&LoadTree>) -> Vec<FuseRow> {
    let mut built: Option<LoadTree> = None;
    let mut out = Vec::new();
    let mut fuses: Vec<(String, DeviceId)> = doc
        .devices()
        .iter()
        .filter(|(_, d)| {
            matches!(&d.device_type, DeviceType::Protection(Protection::Fuse(_) | Protection::FuseTerminalBlock(_) | Protection::FuseBank(_)))
        })
        .map(|(c, _)| (crate::devices::tags::tag_words(doc, *c), *c))
        .collect();
    fuses.sort();
    for (tag, c) in fuses {
        let Some(d) = doc.devices().get(&c) else { continue };
        let manufacturer_part_no = d.get("manufacturer_part_no").unwrap_or_default().to_string();
        let manufacturer = d.get("manufacturer").unwrap_or_default().to_string();
        let kind =
            d.main.as_ref().and_then(|m| m.description.as_ref()).map_or_else(|| crate::devices::tags::description(doc, c), ToString::to_string);
        let supplier = d.supplier().unwrap_or_default().to_string();
        let supplier_part = d.get(ecad_model::objects::devices::SUPPLIER_PART_NO_KEY).unwrap_or_default().to_string();
        let location = crate::locations::resolve(doc, c).value.unwrap_or_default();
        let inserts = crate::reports::bom::lines(&crate::reports::accessories::as_keys(&d.accessories)).0;
        let mut fed = |output: Option<String>| -> String {
            let t = match tree {
                Some(t) => t,
                None => built.get_or_insert_with(|| crate::circuits::load_tree::tree(doc)),
            };
            feeds(doc, t, &SourceKey { device: c, output })
        };
        match &d.device_type {
            DeviceType::Protection(Protection::FuseBank(b)) => {
                for n in 1..=b.ways {
                    let typed = b.serves.get(&n).map(ToString::to_string);
                    let (supplies, derived) = match typed {
                        Some(t) => (t, false),
                        None => (fed(Some(n.to_string())), true),
                    };
                    let rating = b.outputs.get(&n).map(ToString::to_string).unwrap_or_default();
                    // The output's own insert: the part line that names it, never the bank's part.
                    let insert = inserts.iter().find(|l| l.subs.iter().any(|s| *s == n.to_string()));
                    let said = |v: Option<&String>| v.cloned().unwrap_or_default();
                    out.push(FuseRow {
                        device: c,
                        fuse: b.marks.get(&n).map_or_else(|| format!("{tag}:{n}"), |m| format!("{tag} {m}")),
                        derived: derived && !supplies.is_empty(),
                        supplies,
                        kind: said(insert.and_then(|l| l.description.as_ref())),
                        rating,
                        manufacturer: said(insert.and_then(|l| l.manufacturer.as_ref())),
                        manufacturer_part_no: said(insert.and_then(|l| l.manufacturer_part_no.as_ref())),
                        supplier: said(insert.and_then(|l| l.supplier.as_ref())),
                        supplier_part: said(insert.and_then(|l| l.supplier_part_no.as_ref())),
                        location: location.clone(),
                    });
                }
            }
            DeviceType::Protection(Protection::Fuse(f) | Protection::FuseTerminalBlock(f)) => {
                let typed = f.serves.as_ref().map(ToString::to_string);
                let (supplies, derived) = match typed {
                    Some(t) => (t, false),
                    None => (fed(None), true),
                };
                out.push(FuseRow {
                    device: c,
                    fuse: tag.clone(),
                    derived: derived && !supplies.is_empty(),
                    supplies,
                    kind,
                    rating: f.rating.to_string(),
                    manufacturer,
                    manufacturer_part_no,
                    supplier,
                    supplier_part,
                    location,
                });
            }
            _ => {}
        }
    }
    out
}

/// A location tag with its entry's description after ` - ` (`+CP1 - Control panel`); the tag alone when it has none.
fn with_description(doc: &Document, tag: &str) -> String {
    use crate::locations::designations::{Aspect, find};
    match find(doc, Aspect::Location, tag).and_then(|e| crate::language::description(doc, Aspect::Location, &e.key)) {
        Some(d) => format!("{tag} - {}", d.trim()),
        None => tag.to_string(),
    }
}

/// `(feeds -K01, -H01)`: the loads source `key` feeds, by tag; empty when it feeds none.
fn feeds(doc: &Document, tree: &LoadTree, key: &SourceKey) -> String {
    let Some((_, walk)) = tree.sources.get(key) else { return String::new() };
    let mut tags: Vec<String> = walk.loads.keys().map(|c| crate::devices::tags::tag_words(doc, *c)).collect();
    tags.sort();
    tags.dedup();
    if tags.is_empty() {
        return String::new();
    }
    let more = tags.len().saturating_sub(MAX_FED);
    tags.truncate(MAX_FED);
    let more = if more > 0 { format!(" +{more}") } else { String::new() };
    format!("(feeds {}{more})", tags.join(", "))
}

/// Whether `key` is a `setprop` key of what a fuse supplies: `serves` or `serves.<n>`.
pub(crate) fn is_serves_key(key: &str) -> bool {
    key == SERVES_KEY || key.starts_with(SERVES_PREFIX) || key.starts_with(MARK_PREFIX)
}

/// `setprop {device, key: "serves", value}` on a single fuse or fuse terminal, `"serves.<n>"` on output `n` of a
/// fuse bank: what it supplies (null or empty clears it).
///
/// # Errors
/// Not a fuse; `serves` on a bank or `serves.<n>` on a single fuse; `n` not one of the bank's outputs; text past
/// [`ecad_model::objects::devices::protection::MAX_SERVES`] characters.
pub(crate) fn serves_record(doc: &Document, o: ObjectRef, key: &str, typed: Option<&str>) -> Result<Option<Op>, CmdError> {
    let ObjectRef::Device(c) = o else { return Err(CmdError::NotFound(ecad_model::Noun::Device)) };
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    if key.starts_with(MARK_PREFIX) {
        return mark_record(doc, c, key, typed);
    }
    let text = typed.map(str::trim).filter(|t| !t.is_empty());
    let value = match text {
        Some(t) => Some(Serves::new(t).map_err(|_| {
            CmdError::refused(format!(
                "What a fuse supplies is 1 to {} characters on one line.",
                ecad_model::objects::devices::protection::MAX_SERVES
            ))
        })?),
        None => None,
    };
    let protection = match &d.device_type {
        DeviceType::Protection(Protection::FuseBank(b)) => bank_serves(b, key, value)?.map(Protection::FuseBank),
        DeviceType::Protection(p @ (Protection::Fuse(f) | Protection::FuseTerminalBlock(f))) => {
            if key != SERVES_KEY {
                return Err(CmdError::refused("A single fuse says what it supplies with serves; serves.<n> names a fuse bank's output."));
            }
            (f.serves != value).then(|| {
                let mut p = p.clone();
                if let Protection::Fuse(f) | Protection::FuseTerminalBlock(f) = &mut p {
                    f.serves = value;
                }
                p
            })
        }
        _ => return Err(CmdError::refused("Only a fuse, a fuse terminal or a fuse bank's output says what it supplies.")),
    };
    let Some(protection) = protection else { return Ok(None) };
    let mut after = d.clone();
    after.device_type = DeviceType::Protection(protection);
    Ok(Some(Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// Bank `b` with output `serves.<n>` set to `value`; `None` when nothing changes.
fn bank_serves(b: &FuseBank, key: &str, value: Option<Serves>) -> Result<Option<FuseBank>, CmdError> {
    let n = key
        .strip_prefix(SERVES_PREFIX)
        .and_then(|n| n.trim().parse::<u8>().ok())
        .filter(|n| (1..=b.ways).contains(n))
        .ok_or_else(|| CmdError::refused(format!("serves.<n> names an output of the bank, 1 to {}.", b.ways)))?;
    let mut bank: FuseBank = b.clone();
    match value {
        Some(v) => {
            bank.serves.insert(n, v);
        }
        None => {
            bank.serves.remove(&n);
        }
    }
    Ok((bank != *b).then_some(bank))
}

/// `setprop {device, key: "mark.<n>", value}` on output `n` of a fuse bank: its own designation (`F01`; null or empty
/// clears it), which the fuse list shows after the bank's tag.
///
/// # Errors
/// Not a fuse bank; `n` not one of its outputs; text past [`ecad_model::objects::devices::protection::MAX_FUSE_MARK`]
/// characters.
fn mark_record(doc: &Document, c: DeviceId, key: &str, typed: Option<&str>) -> Result<Option<Op>, CmdError> {
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let DeviceType::Protection(Protection::FuseBank(b)) = &d.device_type else {
        return Err(CmdError::refused("Only a fuse bank's output has a designation of its own: mark.<n>."));
    };
    let n = key
        .strip_prefix(MARK_PREFIX)
        .and_then(|n| n.trim().parse::<u8>().ok())
        .filter(|n| (1..=b.ways).contains(n))
        .ok_or_else(|| CmdError::refused(format!("mark.<n> names an output of the bank, 1 to {}.", b.ways)))?;
    let value = match typed.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(ecad_model::objects::devices::protection::FuseMark::new(t).map_err(|_| {
            CmdError::refused(format!(
                "A fuse designation is 1 to {} characters on one line.",
                ecad_model::objects::devices::protection::MAX_FUSE_MARK
            ))
        })?),
        None => None,
    };
    let mut bank = b.clone();
    match value {
        Some(v) => {
            bank.marks.insert(n, v);
        }
        None => {
            bank.marks.remove(&n);
        }
    }
    if bank == *b {
        return Ok(None);
    }
    let mut after = d.clone();
    after.device_type = DeviceType::Protection(Protection::FuseBank(bank));
    Ok(Some(Op::ModifyDevice { id: c, before: d.clone(), after }))
}

impl ReportColumn for FuseColumn {
    fn header(self) -> &'static str {
        match self {
            FuseColumn::Item => "Item",
            FuseColumn::Fuse => "Fuse",
            FuseColumn::Description => FieldId::DeviceDescription.label(),
            FuseColumn::DeviceType => "Device type",
            FuseColumn::Rating => "Rating",
            FuseColumn::Manufacturer => FieldId::PartMaker.label(),
            FuseColumn::ManufacturerPartNo => FieldId::ManufacturerPartNo.label(),
            FuseColumn::Supplier => FieldId::PartSupplier.label(),
            FuseColumn::SupplierPartNo => FieldId::PartOrderCode.label(),
            FuseColumn::Location => "Location",
        }
    }
    fn field(self) -> Option<FieldId> {
        match self {
            FuseColumn::Description => Some(FieldId::DeviceDescription),
            FuseColumn::Manufacturer => Some(FieldId::PartMaker),
            FuseColumn::ManufacturerPartNo => Some(FieldId::ManufacturerPartNo),
            FuseColumn::Supplier => Some(FieldId::PartSupplier),
            FuseColumn::SupplierPartNo => Some(FieldId::PartOrderCode),
            FuseColumn::Item | FuseColumn::Fuse | FuseColumn::DeviceType | FuseColumn::Rating | FuseColumn::Location => None,
        }
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn number(self) -> bool {
        self == FuseColumn::Item
    }
}

impl ListRows for FuseColumn {
    type Row<'a> = FuseRow;
    const COUNT: [&'static str; 2] = ["{n} fuses", "{n} of {total} fuses"];
    const NONE: [&'static str; 2] = ["No fuses yet.", "No fuses to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<FuseRow>, usize) {
        let mut all = rows(x.doc);
        let total = all.len();
        all.retain(|r| judge.location_once(&r.location));
        (all, total)
    }

    fn is_item(self) -> bool {
        self == FuseColumn::Item
    }

    fn cell(self, x: &Read<'_>, r: &FuseRow) -> Cell {
        Cell::ok(match self {
            FuseColumn::Item => String::new(),
            FuseColumn::Fuse => r.fuse.clone(),
            FuseColumn::Description => r.supplies.clone(),
            FuseColumn::DeviceType => r.kind.clone(),
            FuseColumn::Rating => r.rating.clone(),
            FuseColumn::Manufacturer => r.manufacturer.clone(),
            FuseColumn::ManufacturerPartNo => r.manufacturer_part_no.clone(),
            FuseColumn::Supplier => r.supplier.clone(),
            FuseColumn::SupplierPartNo => r.supplier_part.clone(),
            FuseColumn::Location => with_description(x.doc, crate::defaults::bom::place(x.level, &r.location)),
        })
    }

    fn rows_of(_: Vec<Self>, rows: Vec<FuseRow>) -> RowsOf {
        RowsOf::Fuses(rows.into_iter().map(|r| r.device).collect())
    }

    fn width(self) -> Option<f64> {
        match self {
            FuseColumn::Item => Some(15.0),
            FuseColumn::Fuse => Some(30.0),
            FuseColumn::Description => None,
            FuseColumn::DeviceType => Some(70.0),
            FuseColumn::Rating => Some(25.0),
            FuseColumn::Manufacturer | FuseColumn::Supplier | FuseColumn::SupplierPartNo => Some(45.0),
            FuseColumn::ManufacturerPartNo => Some(60.0),
            FuseColumn::Location => Some(55.0),
        }
    }

    /// Each fuse keeps to its one line, a long text drawn narrower.
    fn wraps(self) -> bool {
        false
    }
}
