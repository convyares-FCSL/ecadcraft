//! The list of terminals ([`ecad_model::objects::report::TERMINAL_LIST`]): what lands on each clamp of every terminal of every
//! strip.
//!
//! # Semantics
//! - A row is one level of a terminal, drawn, free or spare, in the terminal plan's order under its strip.
//! - Clamp 1 is at the left and clamp 2, with any clamp after it, at the right, each wire's target, cable and core with it. With
//!   several wires on a clamp the page has each on a line of its own, and a file has them in one cell of each column, in the
//!   same order, a dash where one of them has no value.
//! - A number, a cable's tag or a core that is due and missing is `?`; a line that ends on nothing is a loose end.
//! - In a place, it has the terminals of the strips there.
//! - The accessories, marks and bars drawn between terminals are the terminal plan's, which is a drawing.

use std::borrow::Cow;

use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::TerminalColumn;
use ecad_model::{DeviceId, Word};

use super::kept::{Across, Judge, ListRows, Read, RowsOf};
use super::{Cell, ReportColumn};
use crate::checks::Sentence;
use crate::defaults::bom::place;
use crate::pages::generated::Goes;
use crate::terminal_strips::strip_model::{BlockRow, SideCell, StripData, on_clamp};

/// One level of a terminal.
#[derive(Debug, Clone, PartialEq)]
pub struct TerminalRow {
    pub strip: DeviceId,
    tag: String,
    location: Option<String>,
    /// What its strip's heading says after its tag and location.
    counts: Sentence,
    pub block: BlockRow,
    bars: String,
    /// Manufacturer, Manufacturer Part No, Supplier and Supplier Part No.
    part: [Option<String>; 4],
}

/// The rows of strip `s`.
fn rows_of(s: &StripData) -> impl Iterator<Item = TerminalRow> + '_ {
    s.rows.iter().enumerate().map(|(i, r)| {
        // What it is bought as: its own part, else its type's.
        let part = r.part.as_deref().or_else(|| s.types.iter().find(|t| std::ptr::eq(t.ty, r.ty)).map(|t| &t.line));
        let bars = s.acc.jumper_bars.iter().filter(|l| l.joins(i)).map(|l| match l.clamps_at(i).map(|c| c.to_string()).collect::<Vec<_>>() {
            clamps if r.breaks() => format!("{} ({})", l.text, on_clamp(clamps.join("+"))),
            _ => l.text.clone(),
        });
        TerminalRow {
            strip: s.component,
            tag: s.tag.clone(),
            location: s.location.clone(),
            counts: s.counts(),
            block: r.clone(),
            bars: bars.collect::<Vec<_>>().join(", "),
            part: part.map_or_else(Default::default, |p| {
                [p.manufacturer(), p.manufacturer_part_no(), p.supplier(), p.supplier_part_no()].map(|v| v.map(str::to_string))
            }),
        }
    })
}

/// Which clamp's a column is.
fn side(c: TerminalColumn) -> Option<usize> {
    use TerminalColumn as T;
    match c {
        T::Clamp1Target | T::Clamp1Cable | T::Clamp1Core | T::Clamp1Wire => Some(1),
        T::Clamp2Target | T::Clamp2Cable | T::Clamp2Core | T::Clamp2Wire => Some(2),
        _ => None,
    }
}

/// What column `c` of a clamp says of the wire `w` on it.
fn of_wire(c: TerminalColumn, w: &SideCell) -> Cell {
    use TerminalColumn as T;
    let or_missing = |v: Option<&String>, why: &str| v.map_or_else(|| Cell::unknown(why.into()), Cell::ok);
    match c {
        T::Clamp1Target | T::Clamp2Target => w.target.as_ref().map_or_else(|| Cell::said(Sentence::new("loose end")), Cell::ok),
        T::Clamp1Wire | T::Clamp2Wire => w.number_said().map_or_else(|| Cell::unknown("The wire has no number.".into()), Cell::said),
        T::Clamp1Cable | T::Clamp2Cable => w.cable.as_ref().map_or_else(Cell::default, |(_, tag)| or_missing(tag.as_ref(), "The cable has no tag.")),
        T::Clamp1Core | T::Clamp2Core => {
            w.cable.as_ref().map_or_else(Cell::default, |_| or_missing(w.core.as_ref(), "The core has no number or colour."))
        }
        _ => Cell::default(),
    }
}

impl ReportColumn for TerminalColumn {
    fn header(self) -> &'static str {
        use TerminalColumn as T;
        match self {
            T::Strip => "Strip",
            T::Location => FieldId::DeviceLocation.label(),
            T::Clamp1Target => "Clamp 1 target",
            T::Clamp1Cable => "Clamp 1 cable",
            T::Clamp1Core => "Clamp 1 core",
            T::Clamp1Wire => "Clamp 1 wire",
            T::Terminal => "Terminal",
            T::JumperBars => "Jumper bars",
            T::Bridges => "Bridges",
            T::Clamp2Wire => "Clamp 2 wire",
            T::Clamp2Core => "Clamp 2 core",
            T::Clamp2Cable => "Clamp 2 cable",
            T::Clamp2Target => "Clamp 2 target",
            T::Potential => "Potential",
            T::TerminalType => "Terminal type",
            T::State => "State",
            T::Rating => "Rating",
            T::Manufacturer => FieldId::PartMaker.label(),
            T::ManufacturerPartNo => FieldId::ManufacturerPartNo.label(),
            T::Supplier => FieldId::PartSupplier.label(),
            T::SupplierPartNo => FieldId::PartOrderCode.label(),
            T::Page => "Page",
        }
    }
    fn field(self) -> Option<FieldId> {
        use TerminalColumn as T;
        Some(match self {
            T::Location => FieldId::DeviceLocation,
            T::Potential => FieldId::WirePotential,
            T::Manufacturer => FieldId::PartMaker,
            T::ManufacturerPartNo => FieldId::ManufacturerPartNo,
            T::Supplier => FieldId::PartSupplier,
            T::SupplierPartNo => FieldId::PartOrderCode,
            _ => return None,
        })
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
}

impl ListRows for TerminalColumn {
    type Row<'a> = TerminalRow;
    const COUNT: [&'static str; 2] = ["{n} terminals", "{n} of {total} terminals"];
    const NONE: [&'static str; 2] = ["No terminal strips yet.", "No terminals to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<TerminalRow>, usize) {
        let strips = x.m.strips.sorted();
        let total = strips.iter().map(|s| s.rows.len()).sum();
        let here = strips.into_iter().filter(|s| judge.is_all() || s.location.as_deref().is_some_and(|l| judge.location_once(l)));
        (here.flat_map(rows_of).collect(), total)
    }

    fn cell(self, x: &Read<'_>, r: &TerminalRow) -> Cell {
        use TerminalColumn as T;
        let b = &r.block;
        if let Some(n) = side(self) {
            let mut cells: Vec<Cell> = b.side(n).into_iter().map(|w| of_wire(self, w)).collect();
            return match cells.as_slice() {
                [] => Cell::default(),
                [_] => cells.remove(0),
                all if all.iter().all(|c| c.text.is_empty()) => Cell::default(),
                all => Cell::ok(all.iter().map(|c| if c.text.is_empty() { "\u{2014}" } else { c.text.as_str() }).collect::<Vec<_>>().join(", ")),
            };
        }
        let opt = |v: Option<&String>| Cell::ok(v.cloned().unwrap_or_default());
        match self {
            T::Strip => Cell::ok(r.tag.clone()),
            T::Location => Cell::ok(r.location.as_deref().map(|l| place(x.level, l).to_string()).unwrap_or_default()),
            // A terminal of several levels says which is its PE one by the level's name.
            T::Terminal => Cell::ok(if b.pe && !b.ty.multi() { format!("{} PE", b.shown) } else { b.shown.clone() }),
            T::JumperBars => Cell::ok(r.bars.clone()),
            T::Bridges => {
                let one = |(n, clamps): (usize, Option<String>)| clamps.map_or(n.to_string(), |c| format!("{n} ({})", on_clamp(c)));
                Cell::ok(b.bridge_clamps().map(one).collect::<Vec<_>>().join(", "))
            }
            T::Potential => match &b.potentials {
                [Some(a), Some(b)] if a != b => Cell::ok(format!("{a}, {b}")),
                [a, b] => opt(a.as_ref().or(b.as_ref())),
            },
            T::TerminalType => b.ty.type_cell(),
            T::State => Cell::word(b.state()),
            T::Rating => opt(b.rating.as_ref()),
            T::Manufacturer => opt(r.part[0].as_ref()),
            T::ManufacturerPartNo => opt(r.part[1].as_ref()),
            T::Supplier => opt(r.part[2].as_ref()),
            T::SupplierPartNo => opt(r.part[3].as_ref()),
            T::Page => Cell::ok(b.place.as_ref().map(|p| p.text(x.doc.settings().reference_style())).unwrap_or_default()),
            _ => Cell::default(),
        }
    }

    /// The strip's says where it is and how many terminals it has.
    fn heading(self, x: &Read<'_>, r: &TerminalRow) -> Cell {
        use crate::language::{Language, Prints as _};
        if self != TerminalColumn::Strip {
            return self.cell(x, r);
        }
        let said = [Some(r.tag.clone()), r.location.clone(), Some(Language::of(x.doc).said(&r.counts))];
        Cell::ok(said.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} "))
    }

    fn across(columns: &[Self], _: &Read<'_>, r: &TerminalRow) -> Vec<Across> {
        let sides = [r.block.side(1), r.block.side(2)];
        let lines = sides.iter().map(Vec::len).max().unwrap_or(0);
        if lines < 2 {
            return Vec::new();
        }
        let cell = |i: usize, c: TerminalColumn| {
            let wires = &sides[side(c)? - 1];
            Some(wires.get(i).map_or_else(Cell::default, |w| of_wire(c, w)))
        };
        (0..lines).map(|i| columns.iter().map(|c| cell(i, *c)).collect()).collect()
    }

    fn beside(by: Option<Self>) -> [Vec<Self>; 2] {
        let heading = match by {
            Some(TerminalColumn::Strip) => vec![TerminalColumn::Strip, TerminalColumn::Location],
            by => by.into_iter().collect(),
        };
        // Which terminals are spare is seen on the page: nothing lands on them.
        [heading, vec![TerminalColumn::State]]
    }

    fn goes(self, r: &TerminalRow) -> Option<Goes> {
        r.block.go.filter(|_| self == TerminalColumn::Page).map(Goes::spot)
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<TerminalRow>) -> RowsOf {
        RowsOf::Terminals(columns, rows)
    }

    /// Those of the ready-made list fill the page, the same on each side of the terminal.
    fn width(self) -> Option<f64> {
        use TerminalColumn as T;
        Some(match self {
            T::Clamp1Target | T::Clamp2Target => 60.0,
            T::Clamp1Cable | T::Clamp2Cable | T::Clamp1Core | T::Clamp2Core => 27.0,
            T::Clamp1Wire | T::Clamp2Wire => 30.0,
            T::Terminal => 22.0,
            T::JumperBars | T::Potential => 28.0,
            T::Page => 24.0,
            T::Strip | T::Location | T::Bridges | T::State | T::Rating => 26.0,
            T::TerminalType | T::Manufacturer | T::Supplier | T::SupplierPartNo => 40.0,
            T::ManufacturerPartNo => 56.0,
        })
    }
}
