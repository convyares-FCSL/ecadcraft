//! The cable list ([`ecad_model::objects::report::CABLE_LIST`]): every cable, drawn or not, by its tag.
//!
//! # Semantics
//! - An end is where its cores land: the location and the devices there. A cable no core of which ends at a device shows the
//!   ends it was planned with.
//! - A location is `?` when cores land there on a device with none; a tag or a type is `?` when the cable has none.
//! - In a place, it has the cables with an end there: one between two locations is on the list of both.
//! - Spare is its cores less the used ones, blank when its core count is not known.

use ecad_model::objects::report::CableColumn;

use super::kept::join::{self, Adds};
use super::kept::{Judge, ListRows, OnScreen as _, Read, RowsOf};
use super::{CableRow, Cell, bom::Qty};
use crate::defaults::bom::place;

/// Location tags `value` (`+CP1, +CP2`) at the report's level, each once, as `show` says it.
fn locations(x: &Read<'_>, value: &str, show: impl Fn(&str) -> String) -> String {
    let mut out: Vec<String> = Vec::new();
    for tag in value.split(", ").filter(|c| !c.is_empty()) {
        let said = show(place(x.level, tag));
        if !out.contains(&said) {
            out.push(said);
        }
    }
    out.join(", ")
}

/// End `i` of `r` as its location and the devices there, else as it is planned.
fn end(x: &Read<'_>, r: &CableRow, i: usize) -> Cell {
    let (location, devices, planned) = match i {
        0 => (&r.from_location, &r.from_devices, &r.planned[0]),
        _ => (&r.to_location, &r.to_devices, &r.planned[1]),
    };
    if location.is_none() && devices.is_empty() {
        return Cell::ok(planned.clone().unwrap_or_default());
    }
    let at = location.iter().map(|l| locations(x, l, str::to_string));
    Cell::ok(at.chain(devices.iter().cloned()).collect::<Vec<_>>().join(" "))
}

/// The location of end `i` of `r` by its tag and description, `+CP1 - Control panel`.
fn location(x: &Read<'_>, r: &CableRow, i: usize) -> Cell {
    let (location, planned) = if i == 0 { (&r.from_location, &r.planned[0]) } else { (&r.to_location, &r.planned[1]) };
    let described = |tag: &str| crate::pages::generated::described_location(x.doc, tag);
    match (location, planned) {
        (Some(l), _) => Cell::ok(locations(x, l, described)),
        (None, Some(p)) if r.from_devices.is_empty() && r.to_devices.is_empty() => {
            Cell::ok(p.split(' ').map(|w| locations(x, w, described)).collect::<Vec<_>>().join(" "))
        }
        (None, _) => Cell::unknown(r.location_reason.clone().unwrap_or_default()),
    }
}

/// The length of cable `r` in metres.
fn metres_of(r: &CableRow) -> Option<Qty> {
    crate::cables::length_of(r.length.as_deref()?).map(join::metres)
}

impl ListRows for CableColumn {
    type Row<'a> = &'a CableRow;
    const COUNT: [&'static str; 2] = ["{n} cables", "{n} of {total} cables"];
    const NONE: [&'static str; 2] = ["No cables yet.", "No cables to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<&'a CableRow>, usize) {
        let mut all = x.m.cables();
        let total = all.len();
        all.retain(|r| judge.cable(r));
        (all, total)
    }

    fn cell(self, x: &Read<'_>, r: &&CableRow) -> Cell {
        match self {
            CableColumn::From => end(x, r, 0),
            CableColumn::To => end(x, r, 1),
            CableColumn::FromLocation => location(x, r, 0),
            CableColumn::ToLocation => location(x, r, 1),
            CableColumn::Spare => Cell::ok(r.count.offer.as_ref().map(|o| o.len().saturating_sub(r.count.used()).to_string()).unwrap_or_default()),
            CableColumn::Glands if r.glands.iter().all(Option::is_none) => Cell::default(),
            CableColumn::PlannedFrom => Cell::ok(r.planned[0].clone().unwrap_or_default()),
            CableColumn::PlannedTo => Cell::ok(r.planned[1].clone().unwrap_or_default()),
            _ => self.on_screen(r),
        }
    }

    fn adds(self, x: &Read<'_>, r: &&CableRow) -> Adds {
        if self == CableColumn::Length { Adds::metres(&self.cell(x, r), metres_of(r)) } else { Adds::Says }
    }

    fn sum(self, _: &Read<'_>, rows: &[&&CableRow]) -> Cell {
        join::total(rows.iter().map(|r| metres_of(r)))
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<&CableRow>) -> RowsOf {
        RowsOf::Cables(columns, rows.into_iter().map(|r| r.cable).collect())
    }

    fn width(self) -> Option<f64> {
        match self {
            CableColumn::Description => None,
            CableColumn::Tag => Some(20.0),
            CableColumn::Type | CableColumn::ManufacturerPartNo => Some(35.0),
            CableColumn::Manufacturer | CableColumn::Supplier | CableColumn::SupplierPartNo => Some(30.0),
            CableColumn::Cores | CableColumn::Used => Some(12.0),
            CableColumn::Spare | CableColumn::Drawn => Some(14.0),
            CableColumn::From | CableColumn::To | CableColumn::FromLocation | CableColumn::ToLocation => Some(55.0),
            CableColumn::Length => Some(18.0),
            CableColumn::Glands | CableColumn::Shield => Some(24.0),
            CableColumn::PlannedFrom | CableColumn::PlannedTo => Some(40.0),
            CableColumn::User(_) => Some(super::kept::USER_W),
        }
    }

    /// A number keeps to its one line.
    fn wraps(self) -> bool {
        !matches!(self, CableColumn::Cores | CableColumn::Used | CableColumn::Spare | CableColumn::Length)
    }
}
