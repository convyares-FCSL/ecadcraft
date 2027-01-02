//! A part that the project took from a library: the `part` catalogue's record, one for each part the project uses.
//!
//! # Semantics
//! - A record's name is the part's Manufacturer Part No, and its origin the library it came from. A device has the part by its own
//!   Manufacturer and Manufacturer Part No ([`crate::Document::kept_part_of`]), so nothing else of a device names it.
//! - A device has the part's values in its own fields. The record says what the part itself has, so that a value typed on the device can be
//!   told from the part's with no library open.
//! - Its place in the catalogue is made from the two ([`part_ref`]), so two branches that take one part have one record.
//!
//! Excluded: what a device takes from it (`ecad-electrical`'s `parts`), and reading a library (`ecad-library`).

use serde::{Deserialize, Serialize};

use crate::document::doc::device::PointLabel;
use crate::geometry::point::PointKey;
use crate::naming::id::id_of;
use crate::naming::prefix::SymbolId;
use crate::objects::device_front::Seat;
use crate::objects::devices::{DeviceType, PartText};
use crate::objects::panel::Datasheet;
use crate::objects::parts::PartLine;
use crate::objects::styles::{StyleRecord, StyleRef};
use crate::{Device, DeviceId, Document, StyleCatalogue};

/// The most connection points a part says something of. Guard, not a default.
pub const MAX_PART_POINTS: usize = 1_000;

/// What a library says of a part, as the project keeps it. What the library leaves out is blank here too.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPart {
    /// Who makes it, who sells it and how, and the contacts it has; its Manufacturer Part No is the record's name.
    #[serde(default, skip_serializing_if = "PartLine::is_blank")]
    pub line: PartLine,
    /// What kind of device it is, with its ratings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_type: Option<DeviceType>,
    /// The symbol it is drawn by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<SymbolId>,
    /// Its size, how it is mounted, its hole, heat and currents.
    #[serde(default, skip_serializing_if = "Datasheet::is_empty")]
    pub datasheet: Datasheet,
    /// The numbers of the parts that are bought with it each time, as accessories of its device. They go with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comes_with: Vec<PartText>,
    /// Its terminals, in the library's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<PartPoint>,
}

/// A connection point of a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartPoint {
    /// What is printed at it.
    pub label: PointLabel,
    /// The point of its symbol that it is. Left out for a contact, which has its numbers in the part's contacts, and for one that no symbol
    /// draws.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<PointKey>,
    /// Where it is on the front of the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
}

/// Where the part `number` of `manufacturer` stands in the `part` catalogue: in upper or lower case, one part has one place.
#[must_use]
pub fn part_ref(manufacturer: Option<&str>, number: &str) -> StyleRef {
    let said = format!("part\n{}\n{}", manufacturer.unwrap_or_default().trim().to_lowercase(), number.trim().to_lowercase());
    StyleRef::Own(id_of(said.bytes()))
}

impl KeptPart {
    /// Why it is not well formed, if it is not.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        if self.points.len() > MAX_PART_POINTS {
            return Some(format!("a part has at most {MAX_PART_POINTS} connection points"));
        }
        self.line.problem().or_else(|| self.datasheet.problem()).or_else(|| self.device_type.as_ref().and_then(DeviceType::problem))
    }

    /// What it says of the connection point of a device that is drawn at `key` and is labelled `label`: by the point of its symbol, else by
    /// its number.
    #[must_use]
    pub fn point_of(&self, key: Option<&PointKey>, label: Option<&str>) -> Option<&PartPoint> {
        let named = key.and_then(|k| self.points.iter().find(|p| p.point.as_ref() == Some(k)));
        named.or_else(|| self.points.iter().find(|p| p.point.is_none() && label == Some(p.label.as_str())))
    }

    /// The fields it sets, as `(key, stored text)`, in field order.
    #[must_use]
    pub fn entries(&self) -> Vec<(String, String)> {
        use crate::objects::devices::{DATASHEET_KEY, DESCRIPTION_KEY, LINK_KEY, MANUFACTURER_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY};
        const LINE: [&str; 13] = [
            MANUFACTURER_KEY,
            SUPPLIER_KEY,
            SUPPLIER_PART_NO_KEY,
            DESCRIPTION_KEY,
            DATASHEET_KEY,
            LINK_KEY,
            "qty",
            "unit",
            "pack_size",
            "on_bom",
            "stock_length",
            "contacts",
            "wire_sizes",
        ];
        let mut out: Vec<(String, String)> = LINE.iter().filter_map(|k| Some(((*k).to_string(), self.line.text(k)?))).collect();
        if let Some(t) = &self.device_type {
            out.push(("device_type".into(), crate::Word::word(t.group()).into()));
            out.extend(t.rating_parts().into_iter().map(|(word, text)| (format!("rating.{word}"), text)));
        }
        out.extend(self.symbol.map(|s| ("symbol".into(), s.to_string())));
        let sheet = &self.datasheet;
        out.extend(sheet.size.map(|s| ("size".into(), s.words())));
        out.extend(sheet.mounting.map(|m| ("mounting".into(), crate::Word::word(m).into())));
        let with: Vec<&str> = self.comes_with.iter().map(|n| n.as_str()).collect();
        out.extend((!with.is_empty()).then(|| ("comes_with".into(), with.join(", "))));
        let points: Vec<&str> = self.points.iter().map(|p| p.label.as_str()).collect();
        out.extend((!points.is_empty()).then(|| ("points".into(), points.join(", "))));
        out
    }
}

impl Document {
    /// What the project keeps of the part `number` of `manufacturer`, with its place in the `part` catalogue. A manufacturer said on one
    /// side only does not tell two parts apart.
    #[must_use]
    pub fn kept_part(&self, number: &str, manufacturer: Option<&str>) -> Option<(&StyleRef, &StyleRecord, &KeptPart)> {
        let same = |p: &KeptPart| match (p.line.manufacturer(), manufacturer) {
            (Some(a), Some(b)) => a.to_lowercase() == b.trim().to_lowercase(),
            _ => true,
        };
        let records = self.index.kept_parts.get(&number.trim().to_lowercase())?;
        records.keys().find_map(|id| {
            let record = crate::objects::styles::record(self, crate::StyleLayer::Project, StyleCatalogue::Part, id)?;
            let part = record.body.part().filter(|p| same(p))?;
            Some((id, record, part))
        })
    }

    /// What the project keeps of the main part of `d`; `None` for a part that came from no library.
    #[must_use]
    pub fn kept_part_of(&self, d: &Device) -> Option<(&StyleRef, &StyleRecord, &KeptPart)> {
        let main = d.main.as_deref()?;
        self.kept_part(main.manufacturer_part_no()?, main.manufacturer())
    }

    /// What the project keeps of each part that has the number `number`, whoever makes it.
    pub fn kept_parts_numbered(&self, number: &str) -> impl Iterator<Item = (&StyleRef, &StyleRecord)> {
        let records = self.index.kept_parts.get(&number.trim().to_lowercase());
        let of = |id| Some((id, crate::objects::styles::record(self, crate::StyleLayer::Project, StyleCatalogue::Part, id)?));
        records.into_iter().flat_map(|r| r.keys()).filter_map(of)
    }

    /// The devices whose main part has the number `number`, whoever makes it.
    pub fn devices_with_part(&self, number: &str) -> impl Iterator<Item = DeviceId> + use<'_> {
        crate::document::index::referrers(&self.index.part_devices, &number.trim().to_lowercase())
    }
}
