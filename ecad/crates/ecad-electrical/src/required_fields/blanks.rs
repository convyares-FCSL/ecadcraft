//! How many objects leave each field blank: the counts the Checks list's `required-blank` rows show
//! for the fields the project requires.
//!
//! Counted per object type from the document, again for a type only when a commit touches an object
//! of it (the report models' update calls [`Blanks::recount`]). Devices are counted from their kept
//! rows (only real devices have one, and a row's location and function are the ones its reports show);
//! wires from their kept rows too (a wire's number and size are derived); a cable's core count and a strip accessory's part number are kept by
//! their own models and set here ([`Blanks::set`]). Cable types, terminal strips, connectors, PLC
//! fields and locations and functions are not counted yet ([`counted`]): their switches say so. A device's
//! rating is not counted here either: `no-rating` lists each device with none.

use std::collections::BTreeMap;

use ecad_model::DeviceId;
use ecad_model::Document;
use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::objects::panel::PanelItemKind;
use ecad_model::objects::parts::PartLine;

use crate::checks::Sentence;
use crate::reports::DeviceRow;
use crate::required_fields::{Shown, required, shown};

/// Whether the Checks list counts blanks of `field` yet.
pub fn counted(field: FieldId) -> bool {
    // A device with no rating is its own row per device (`no-rating`), so the rating field adds no count row.
    let counted_type =
        matches!(field.object(), Object::Device | Object::Part | Object::Item | Object::PanelPart | Object::Wire | Object::Cable | Object::Page);
    field == FieldId::StripAccessoryNumber || (field != FieldId::DeviceRating && counted_type)
}

/// Blank counts by field, and the project's rules as last read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Blanks {
    counts: BTreeMap<FieldId, usize>,
    /// Each counted field the project requires, with the name it is shown by.
    rules: Vec<(FieldId, Shown)>,
}

/// The object types a commit touched, for [`Blanks::recount`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Touched {
    pub devices: bool,
    pub items: bool,
    pub panel: bool,
    pub cables: bool,
    pub pages: bool,
    pub rules: bool,
}

fn add(counts: &mut BTreeMap<FieldId, usize>, f: FieldId, blank: bool) {
    if blank {
        *counts.entry(f).or_default() += 1;
    }
}

/// A part line's blank fields among `fields` (maker, part number, supplier, order code, description,
/// quantity, unit, pack; `None` skips one).
fn line(counts: &mut BTreeMap<FieldId, usize>, l: &PartLine, f: [Option<FieldId>; 8]) {
    let made = l.made_by.as_ref();
    let bought = l.bought_from.as_ref();
    let blanks = [
        made.is_none_or(|r| r.company.is_none()),
        made.is_none_or(|r| r.part_number.is_none()),
        bought.is_none_or(|r| r.company.is_none()),
        bought.is_none_or(|r| r.part_number.is_none()),
        l.description.is_none(),
        l.quantity.is_none(),
        l.unit.is_none(),
        l.pack.is_none(),
    ];
    for (field, blank) in f.into_iter().zip(blanks) {
        if let Some(field) = field {
            add(counts, field, blank);
        }
    }
}

impl Blanks {
    /// Every count and the rules, from scratch (`devices`: the kept device rows; `wires`: each wire row's
    /// number, type, size, colours and potential, `None` when blank).
    pub fn build<'a>(doc: &Document, devices: &BTreeMap<DeviceId, DeviceRow>, wires: impl Iterator<Item = [bool; 5]> + 'a) -> Blanks {
        let mut b = Blanks::default();
        let all = Touched { devices: true, items: true, panel: true, cables: true, pages: true, rules: true };
        b.recount(doc, all, devices, Some(wires));
        b
    }

    /// Count again the types `t` names (`wires`: the wire rows' blanks, when they changed). Whether the
    /// rows the Checks list shows changed.
    pub fn recount<'a>(
        &mut self, doc: &Document, t: Touched, devices: &BTreeMap<DeviceId, DeviceRow>, wires: Option<impl Iterator<Item = [bool; 5]> + 'a>,
    ) -> bool {
        let before = self.clone();
        let keep = |objects: &[Object], counts: &mut BTreeMap<FieldId, usize>| {
            counts.retain(|f, _| !objects.contains(&f.object()));
        };
        let mut c = std::mem::take(&mut self.counts);
        if t.devices {
            keep(&[Object::Device, Object::Part], &mut c);
            for (row, d) in devices.values().filter_map(|r| Some((r, doc.devices().get(&r.component)?))) {
                add(&mut c, FieldId::DeviceDescription, d.description.is_none());
                add(&mut c, FieldId::DeviceLocation, row.location.value.is_none());
                add(&mut c, FieldId::DeviceFunction, row.function.key.is_none());
                add(&mut c, FieldId::DeviceRating, d.has_no_rating());
                add(&mut c, FieldId::DeviceTypeText, d.type_text.is_none());
                add(&mut c, FieldId::DeviceDatasheet, d.datasheet.is_empty());
                use FieldId as F;
                let part = [
                    Some(F::PartMaker),
                    Some(F::PartNumber),
                    Some(F::PartSupplier),
                    Some(F::PartOrderCode),
                    Some(F::PartDescription),
                    Some(F::PartQuantity),
                    Some(F::PartUnit),
                    Some(F::PartPack),
                ];
                match &d.main {
                    Some(m) => line(&mut c, m, part),
                    // A device with no part: no maker and no part number (its other part fields are no line's).
                    None => {
                        add(&mut c, F::PartMaker, true);
                        add(&mut c, F::PartNumber, true);
                    }
                }
                let acc = [
                    Some(F::PartMaker),
                    Some(F::PartNumber),
                    Some(F::PartSupplier),
                    Some(F::PartOrderCode),
                    Some(F::AccessoryDescription),
                    Some(F::PartQuantity),
                    Some(F::PartUnit),
                    Some(F::PartPack),
                ];
                for a in &d.accessories {
                    line(&mut c, &a.line, acc);
                }
            }
        }
        if t.items {
            keep(&[Object::Item], &mut c);
            use FieldId as F;
            for i in doc.loose_parts().values() {
                add(&mut c, F::ItemDescription, i.description.is_none());
                add(&mut c, F::ItemLocation, i.location.is_none());
                add(&mut c, F::ItemFunction, i.function.is_none());
                line(
                    &mut c,
                    &i.part,
                    [
                        Some(F::ItemMaker),
                        Some(F::ItemNumber),
                        Some(F::ItemSupplier),
                        Some(F::ItemOrderCode),
                        None,
                        Some(F::ItemQuantity),
                        Some(F::ItemUnit),
                        Some(F::ItemPack),
                    ],
                );
            }
        }
        if t.panel {
            keep(&[Object::PanelPart], &mut c);
            use FieldId as F;
            let f = [
                Some(F::PanelMaker),
                Some(F::PanelNumber),
                Some(F::PanelSupplier),
                Some(F::PanelOrderCode),
                Some(F::PanelDescription),
                None,
                None,
                Some(F::PanelPack),
            ];
            for e in doc.enclosures().values() {
                line(&mut c, &e.part, f);
            }
            for i in doc.panel_items().values() {
                if let PanelItemKind::Rail { part, .. } | PanelItemKind::Trunking { part, .. } = &i.kind {
                    line(&mut c, part, f);
                }
            }
        }
        if t.cables {
            keep(&[Object::Cable], &mut c);
            use FieldId as F;
            for k in doc.cables().values() {
                add(&mut c, F::CableDescription, k.description.is_none());
                add(&mut c, F::CableType, k.cable_type.is_none());
                add(&mut c, F::CableShield, k.shield.is_none());
                add(&mut c, F::CableLength, k.length.is_none());
                let (part, _) = crate::cables::part_of(doc, k);
                line(
                    &mut c,
                    &part,
                    [Some(F::CableMaker), Some(F::CableNumber), Some(F::CableSupplier), Some(F::CableOrderCode), None, None, None, None],
                );
                add(&mut c, F::CableEndLocation, k.ends.from.location.is_none() || k.ends.to.location.is_none());
                add(&mut c, F::CableGland, k.ends.from.gland.is_none() || k.ends.to.gland.is_none());
            }
        }
        if let Some(rows) = wires {
            keep(&[Object::Wire], &mut c);
            use FieldId as F;
            for r in rows {
                for (f, blank) in [F::WireNumber, F::WireType, F::WireSize, F::WireColours, F::WirePotential].into_iter().zip(r) {
                    add(&mut c, f, blank);
                }
            }
        }
        if t.pages {
            keep(&[Object::Page], &mut c);
            use FieldId as F;
            for p in doc.pages().values() {
                // A page always has a title (`PageTitle` is never blank).
                add(&mut c, F::PageFolder, p.folder.is_none());
                add(&mut c, F::PageType, p.page_type.is_none());
                add(&mut c, F::PageLocation, p.location.is_none());
                add(&mut c, F::PageFunction, p.function.is_none());
            }
        }
        self.counts = c;
        if t.rules || t.devices || t.items || t.panel || t.cables || t.pages {
            self.rules = FieldId::ALL.into_iter().filter(|f| counted(*f) && required(doc, *f).0).map(|f| (f, shown(doc, f).0)).collect();
        }
        *self != before
    }

    /// Set the count of a field kept elsewhere (a cable's core count is its kept row's).
    pub fn set(&mut self, field: FieldId, n: usize) -> bool {
        let before = self.count(field);
        if n == 0 {
            self.counts.remove(&field);
        } else {
            self.counts.insert(field, n);
        }
        before != n
    }

    /// How many objects leave `field` blank.
    pub fn count(&self, field: FieldId) -> usize {
        self.counts.get(&field).copied().unwrap_or(0)
    }

    /// One sentence per required field some object leaves blank: `7 part lines have no Article No`.
    pub fn rows(&self) -> Vec<(FieldId, Sentence)> {
        let mut out = Vec::new();
        for (f, name) in &self.rules {
            let n = self.count(*f);
            if n == 0 {
                continue;
            }
            let said = match (f.object(), n == 1) {
                (Object::Device, true) => Sentence::new("1 device has no {field}"),
                (Object::Device, false) => Sentence::new("{n} devices have no {field}"),
                (Object::Part, true) => Sentence::new("1 part has no {field}"),
                (Object::Part, false) => Sentence::new("{n} parts have no {field}"),
                (Object::Item, true) => Sentence::new("1 item has no {field}"),
                (Object::Item, false) => Sentence::new("{n} items have no {field}"),
                (Object::PanelPart, true) => Sentence::new("1 enclosure, rail or trunking run has no {field}"),
                (Object::PanelPart, false) => Sentence::new("{n} enclosures, rails and trunking runs have no {field}"),
                (Object::Wire, true) => Sentence::new("1 wire has no {field}"),
                (Object::Wire, false) => Sentence::new("{n} wires have no {field}"),
                (Object::Cable, true) => Sentence::new("1 cable has no {field}"),
                (Object::Cable, false) => Sentence::new("{n} cables have no {field}"),
                (Object::Page, true) => Sentence::new("1 page has no {field}"),
                (Object::Page, false) => Sentence::new("{n} pages have no {field}"),
                (Object::Strip, true) => Sentence::new("1 strip accessory has no {field}"),
                (Object::Strip, false) => Sentence::new("{n} strip accessories have no {field}"),
                (Object::CableType | Object::Connector | Object::Plc | Object::Designation, _) => continue,
            };
            // A field's own label is translated where the row is shown; a name a level gave it is shown as typed.
            let field = match name {
                Shown::Own(label) => crate::checks::Fill::from(Sentence::new(label)),
                Shown::Named(n) => crate::checks::Fill::from(n.clone()),
            };
            out.push((*f, said.with("n", n).with("field", field)));
        }
        out
    }
}
