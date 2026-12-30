//! The list of devices ([`ecad_model::objects::report::DEVICE_LIST`]): every device with its main part and where it is drawn.
//!
//! # Semantics
//! - The rows are the Devices list's own, in its order ([`crate::devices::device_list::device_entries`]): a device's sub-parts
//!   after it, those without a tag last.
//! - In a place, it has the devices whose own location is there.
//! - What a device draws, whether it is in its panel and what is still to draw are on the Devices list alone: they are work to
//!   do, not something a printed page can keep up with.

use std::borrow::Cow;

use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::objects::parts::{OnBom, PartLine};
use ecad_model::objects::report::DeviceColumn;
use ecad_model::{Device, DeviceId, DeviceType, Document, PageId, Pt, Word};

use super::kept::{Judge, ListRows, Read, RowsOf};
use super::{Cell, ReportColumn};
use crate::defaults::bom::place;
use crate::devices::device_list::{DeviceEntry, SymbolPage, device_entries, position};
use crate::devices::ratings::rated_at;
use crate::pages::generated::Goes;
use crate::reports::bom::{part_set, web_addresses};

/// One device.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub entry: DeviceEntry,
    pub location: Option<String>,
    /// Where its first symbol is.
    pub go: Option<(PageId, Pt)>,
    /// Its datasheet and its link.
    web: [Option<ecad_model::naming::web::WebAddress>; 2],
}

impl DeviceRow {
    pub fn device(&self) -> DeviceId {
        self.entry.id
    }
}

fn row(doc: &Document, entry: DeviceEntry) -> DeviceRow {
    let first = entry.symbols.first().and_then(|s| doc.representations().get(&s.rep));
    let go = first.and_then(|r| Some((r.page, position(doc, r)?)));
    DeviceRow { location: crate::locations::resolve(doc, entry.id).value, go, web: web_addresses(doc, entry.id), entry }
}

/// Whether column `c` applies to a device of type `t`: a node of a PLC names its slots together and has no symbol, part or place
/// of its own, and a type with no typed rating has none to give.
pub fn applies(c: DeviceColumn, t: &DeviceType) -> bool {
    match c {
        DeviceColumn::Rating => t.has_rating_fields(),
        DeviceColumn::Manufacturer
        | DeviceColumn::ManufacturerPartNo
        | DeviceColumn::Supplier
        | DeviceColumn::SupplierPartNo
        | DeviceColumn::HeatLoss
        | DeviceColumn::Symbol
        | DeviceColumn::Page
        | DeviceColumn::Datasheet
        | DeviceColumn::Link => !t.is_collection(),
        DeviceColumn::Tag
        | DeviceColumn::Description
        | DeviceColumn::DeviceType
        | DeviceColumn::Function
        | DeviceColumn::Location
        | DeviceColumn::Parts
        | DeviceColumn::Size
        | DeviceColumn::Mounting
        | DeviceColumn::InPartsList
        | DeviceColumn::User1
        | DeviceColumn::User2
        | DeviceColumn::User3
        | DeviceColumn::User4
        | DeviceColumn::User5 => true,
    }
}

/// `curve B, 16 A`; `2 A; 4 A`: what the device is rated or set at.
fn rating(doc: &Document, c: DeviceId) -> String {
    let one = |r: crate::devices::ratings::RatedAt| r.parts.into_iter().map(|(_, text)| text).collect::<Vec<_>>().join(", ");
    rated_at(doc, c).into_iter().map(one).collect::<Vec<_>>().join("; ")
}

impl ReportColumn for DeviceColumn {
    fn header(self) -> &'static str {
        match self {
            DeviceColumn::Tag => "Tag",
            DeviceColumn::DeviceType => "Device type",
            DeviceColumn::Parts => "Parts",
            DeviceColumn::HeatLoss => "Heat loss",
            DeviceColumn::Size => "Size W \u{d7} H \u{d7} D (mm)",
            DeviceColumn::Mounting => "Mounting",
            DeviceColumn::InPartsList => "In the parts list",
            DeviceColumn::Symbol => "Symbol",
            DeviceColumn::Page => "Page",
            DeviceColumn::Link => "Link",
            _ => self.field().map_or("", FieldId::label),
        }
    }
    fn field(self) -> Option<FieldId> {
        Some(match self {
            DeviceColumn::Description => FieldId::DeviceDescription,
            DeviceColumn::Function => FieldId::DeviceFunction,
            DeviceColumn::Location => FieldId::DeviceLocation,
            DeviceColumn::Manufacturer => FieldId::PartMaker,
            DeviceColumn::ManufacturerPartNo => FieldId::ManufacturerPartNo,
            DeviceColumn::Supplier => FieldId::PartSupplier,
            DeviceColumn::SupplierPartNo => FieldId::PartOrderCode,
            DeviceColumn::Rating => FieldId::DeviceRating,
            DeviceColumn::Datasheet => FieldId::DeviceDatasheet,
            _ => return self.user_field(),
        })
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn unit(self) -> Option<&'static str> {
        match self {
            DeviceColumn::Parts => Some(""),
            DeviceColumn::HeatLoss => Some("W"),
            _ => None,
        }
    }
}

impl ListRows for DeviceColumn {
    type Row<'a> = DeviceRow;
    const COUNT: [&'static str; 2] = ["{n} devices", "{n} of {total} devices"];
    const NONE: [&'static str; 2] = ["No devices yet.", "No devices to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<DeviceRow>, usize) {
        let entries = device_entries(x.doc, "");
        let total = entries.len();
        let mut rows: Vec<DeviceRow> = entries.into_iter().map(|e| row(x.doc, e)).collect();
        rows.retain(|r| judge.is_all() || r.location.as_deref().is_some_and(|l| judge.location_once(l)));
        (rows, total)
    }

    fn cell(self, x: &Read<'_>, r: &DeviceRow) -> Cell {
        let e = &r.entry;
        let device: Option<&Device> = x.doc.devices().get(&e.id);
        let property = |i: usize| Cell::ok(e.properties.get(i).cloned().flatten().unwrap_or_default());
        let main = |of: fn(&PartLine) -> Option<&str>| Cell::ok(device.and_then(|d| of(d.main.as_deref()?)).unwrap_or_default());
        let cell = match self {
            DeviceColumn::Tag => Cell::ok(e.shown().unwrap_or_default()),
            DeviceColumn::Description => property(1),
            DeviceColumn::DeviceType => device.map_or_else(Cell::default, |d| Cell::word(d.device_type.group().label())),
            DeviceColumn::Function => property(5),
            DeviceColumn::Location => Cell::ok(r.location.as_deref().map(|l| place(x.level, l).to_string()).unwrap_or_default()),
            DeviceColumn::Manufacturer => property(2),
            DeviceColumn::ManufacturerPartNo => property(3),
            DeviceColumn::Supplier => main(PartLine::supplier),
            DeviceColumn::SupplierPartNo => main(PartLine::supplier_part_no),
            // A part set has the main part first; a device with that alone has no set.
            DeviceColumn::Parts => match part_set(x.doc, e.id).len() {
                0 if property(3).text.trim().is_empty() => Cell::ok("0"),
                0 => Cell::ok("1"),
                n => Cell::ok(n.to_string()),
            },
            DeviceColumn::Rating => Cell::ok(rating(x.doc, e.id)),
            DeviceColumn::HeatLoss => {
                let watts = device.and_then(|d| d.datasheet.power.heat_loss);
                Cell::ok(watts.map(|w| ecad_model::geometry::units::number_text(w.0, "")).unwrap_or_default())
            }
            DeviceColumn::Size => Cell::ok(device.and_then(|d| d.datasheet.size).map(|s| s.words()).unwrap_or_default()),
            DeviceColumn::Mounting => device.and_then(|d| d.datasheet.mounting).map_or_else(Cell::default, |m| Cell::word(m.word())),
            DeviceColumn::InPartsList => {
                let left_out = device.and_then(|d| d.main.as_deref()?.on_bom) == Some(OnBom::LeftOut);
                Cell::word(if left_out { "no" } else { "yes" })
            }
            DeviceColumn::Symbol => {
                let mut names: Vec<&str> = Vec::new();
                for s in &e.symbols {
                    if !names.contains(&s.name.as_str()) {
                        names.push(&s.name);
                    }
                }
                Cell::ok(if names.is_empty() { e.given_symbol.clone().unwrap_or_default() } else { names.join(", ") })
            }
            // Each place once. A footprint on a panel layout is at no place of the circuits.
            DeviceColumn::Page => {
                let mut places: Vec<&str> = Vec::new();
                for s in e.symbols.iter().filter(|s| s.page_type != SymbolPage::Panel) {
                    if !places.contains(&s.place.as_str()) {
                        places.push(&s.place);
                    }
                }
                if e.is_collection {
                    Cell::default()
                } else if places.is_empty() {
                    Cell::word("not drawn")
                } else {
                    Cell::ok(places.join(", "))
                }
            }
            DeviceColumn::Datasheet => Cell::ok(r.web[0].as_ref().map(ToString::to_string).unwrap_or_default()),
            DeviceColumn::Link => Cell::ok(r.web[1].as_ref().map(ToString::to_string).unwrap_or_default()),
            DeviceColumn::User1 | DeviceColumn::User2 | DeviceColumn::User3 | DeviceColumn::User4 | DeviceColumn::User5 => {
                let no = self.user_field().filter(|f| f.object() == Object::Device).and_then(FieldId::user_no);
                Cell::ok(device.zip(no).map(|(d, n)| crate::user_fields::text(&d.user, n)).unwrap_or_default())
            }
        };
        cell.or_not_applicable(device.is_some_and(|d| !applies(self, &d.device_type)))
    }

    fn goes(self, r: &DeviceRow) -> Option<Goes> {
        match self {
            DeviceColumn::Page => r.go.map(Goes::spot),
            DeviceColumn::Datasheet => r.web[0].clone().map(Goes::Web),
            DeviceColumn::Link => r.web[1].clone().map(Goes::Web),
            _ => None,
        }
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<DeviceRow>) -> RowsOf {
        RowsOf::Devices(columns, rows)
    }

    /// Those of the ready-made list fill the page.
    fn width(self) -> Option<f64> {
        Some(match self {
            DeviceColumn::Description => return None,
            DeviceColumn::Tag => 34.0,
            DeviceColumn::Location | DeviceColumn::Function => 30.0,
            DeviceColumn::Manufacturer | DeviceColumn::Supplier | DeviceColumn::SupplierPartNo => 42.0,
            DeviceColumn::ManufacturerPartNo => 56.0,
            DeviceColumn::Rating | DeviceColumn::Size => 34.0,
            DeviceColumn::Page | DeviceColumn::DeviceType | DeviceColumn::Symbol => 40.0,
            DeviceColumn::Datasheet | DeviceColumn::Link => 50.0,
            DeviceColumn::Parts | DeviceColumn::HeatLoss | DeviceColumn::Mounting | DeviceColumn::InPartsList => 20.0,
            DeviceColumn::User1 | DeviceColumn::User2 | DeviceColumn::User3 | DeviceColumn::User4 | DeviceColumn::User5 => 30.0,
        })
    }

    /// Its places are broken between them.
    fn is_list(self) -> bool {
        self == DeviceColumn::Page
    }
}
