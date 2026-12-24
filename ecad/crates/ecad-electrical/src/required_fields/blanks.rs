//! How many objects leave each field blank: the counts the Checks list's `required-blank` rows show
//! for the fields the project requires.
//!
//! Counted per object type from the document, again for a type only when a commit touches an object
//! of it (the report models' update calls [`Blanks::recount`]). Devices are counted from their kept
//! rows (only real devices have one, and a row's location and function are the ones its reports show),
//! and with them connectors (a half's location: its own, else the connector's); PLC slots and their channels
//! from the PLC model ([`Blanks::set_plc`]: only what is missing where it is needed); wires from their kept
//! rows too (a wire's number and size are derived); cable types with the cables, each type some cable
//! uses counted once (a type no cable uses buys nothing); locations and functions from the project's
//! lists. A cable's core count and the terminal strips' fields are kept by their own models and set
//! here ([`Blanks::set_kept`]). A device's rating is not counted here: `no-rating` lists each device
//! with none. Some fields always hold a value ([`never_blank`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::DeviceId;
use ecad_model::Document;
use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::objects::panel::PanelItemKind;
use ecad_model::objects::parts::PartLine;

use crate::checks::Sentence;
use crate::reports::DeviceRow;
use crate::required_fields::{Shown, required, shown};

/// Whether `field` always holds a value, so requiring it lists nothing: a page's title, a connector's
/// family (plain unless another is chosen), a PLC slot's type and an output's safe state (the project's default when it has
/// none of its own; an input has none to give).
pub fn never_blank(field: FieldId) -> bool {
    matches!(field, FieldId::PageTitle | FieldId::ConnectorFamily | FieldId::CardFunction | FieldId::ChannelSafeState)
}

/// Whether a `required-blank` row counts `field`: every field but a device's rating, whose
/// `no-rating` rows list each device.
fn counted(field: FieldId) -> bool {
    field != FieldId::DeviceRating
}

/// The channel fields of a PLC card, worded per channel rather than per card.
const CHANNEL_FIELDS: [FieldId; 3] = [FieldId::ChannelText, FieldId::ChannelAddress, FieldId::ChannelTag];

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
    /// The project's location or function list.
    pub designations: bool,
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
        l.packs.is_empty(),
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
        let all = Touched { devices: true, items: true, panel: true, cables: true, pages: true, designations: true, rules: true };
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
            keep(&[Object::Device, Object::Part, Object::Connector], &mut c);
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
                if let Some(k) = d.device_type.as_connector() {
                    add(&mut c, F::ConnectorSize, k.pins.is_none());
                    let own = |p: ecad_model::PartPlace| d.part_locations.contains_key(&p);
                    let halves = own(ecad_model::PartPlace::Socket) && own(ecad_model::PartPlace::Plug);
                    add(&mut c, F::ConnectorLocation, !halves && row.location.value.is_none());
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
                if let PanelItemKind::Rail { part, .. } | PanelItemKind::Trunking { part, .. } | PanelItemKind::Busbar { part, .. } = &i.kind {
                    line(&mut c, part, f);
                }
            }
        }
        if t.cables {
            keep(&[Object::Cable], &mut c);
            use FieldId as F;
            for (id, k) in doc.cables() {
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
                add(
                    &mut c,
                    F::CableGland,
                    crate::cables::Side::BOTH
                        .into_iter()
                        .any(|side| matches!(crate::cables::glands::at(doc, *id, side), Some(crate::cables::glands::AtEnd::NotChosen(_)))),
                );
            }
            // Each cable type some cable uses, once; values typed for one cable are left blank as the person likes.
            keep(&[Object::CableType], &mut c);
            let used: BTreeSet<&ecad_model::StyleRef> = doc
                .cables()
                .values()
                .filter_map(|k| k.cable_type.as_ref())
                .filter(|id| {
                    let cat = &crate::styles::cable::CATALOGUE;
                    ecad_model::registry::styles::exists(doc, cat, id) && !ecad_model::registry::styles::is_custom(doc, cat, id)
                })
                .collect();
            for id in used {
                let has = |key: &str| crate::styles::cable::type_text(doc, id, key).is_some();
                use crate::styles::cable as ct;
                for (f, key) in [
                    (F::TypeMaker, "maker"),
                    (F::TypeNumber, "part_number"),
                    (F::TypeSupplier, "supplier"),
                    (F::TypeOrderCode, "article_number"),
                    (F::TypeDescription, "description"),
                    (F::TypeSize, "size"),
                    (F::TypeCores, ct::TYPE_CORES),
                    (F::TypeShield, ct::TYPE_SHIELD),
                    (F::TypeDiameter, ct::TYPE_OUTER_DIAMETER),
                ] {
                    add(&mut c, f, !has(key));
                }
                add(&mut c, F::TypeColours, !has(ct::CORE_COLOURS) && !has(ct::CORE_SCHEME));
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
        if t.designations {
            keep(&[Object::Designation], &mut c);
            let p = doc.project();
            let entries = p.locations.iter().map(|e| (e.tag.is_none(), e.description().is_none()));
            for (no_tag, no_description) in entries.chain(p.functions.iter().map(|e| (e.tag.is_none(), e.description().is_none()))) {
                add(&mut c, FieldId::DesignationTag, no_tag);
                add(&mut c, FieldId::DesignationDescription, no_description);
            }
        }
        self.counts = c;
        if t.rules || t.devices || t.items || t.panel || t.cables || t.pages || t.designations {
            self.rules = FieldId::ALL.into_iter().filter(|f| counted(*f) && required(doc, *f).0).map(|f| (f, shown(doc, f).0)).collect();
        }
        *self != before
    }

    /// Count the PLC fields from the PLC model `plc`. Whether any count changed.
    ///
    /// A gap is a value that is missing where one is needed: a slot in no node or with no number; a used or reserved
    /// channel with no description, no PLC variable, or no address typed or given by the rule; a slot with channels
    /// that has no start, typed or given. A spare channel has nothing to say, so it is no gap.
    pub fn set_plc(&mut self, plc: &crate::plc::kept::Plc) -> bool {
        use crate::plc::{ChannelState, rack::RackRef};
        let (mut slot, mut start) = (0, 0);
        let mut channels = [0; CHANNEL_FIELDS.len()];
        for card in plc.cards.values() {
            slot += usize::from(card.rack == RackRef::None || card.slot.is_none());
            if !card.has_channels {
                continue;
            }
            start += usize::from(!plc.blocks.contains_key(&card.id));
            for (i, ch) in card.chans.range(..card.channels).filter(|(_, ch)| ch.state() != ChannelState::Spare && !ch.not_used) {
                let blank = [ch.text.is_none(), plc.address_of(card.id, *i).0.is_none(), ch.tag.is_none()];
                for (n, blank) in channels.iter_mut().zip(blank) {
                    *n += usize::from(blank);
                }
            }
        }
        let mut changed = self.set(FieldId::CardSlot, slot);
        changed |= self.set(FieldId::CardAddress, start);
        for (f, n) in CHANNEL_FIELDS.into_iter().zip(channels) {
            changed |= self.set(f, n);
        }
        changed
    }

    /// Set the counts kept by other models: cables with no core count (the cable rows'), strip
    /// accessories with no part number and the strips' own fields (the strip model's). Whether any changed.
    pub fn set_kept(&mut self, no_cores: usize, strips: &crate::terminal_strips::strip_model::Strips) -> bool {
        let mut changed = self.set(FieldId::CableCores, no_cores);
        changed |= self.set(FieldId::StripAccessoryNumber, strips.acc_no_part);
        for (f, n) in crate::terminal_strips::strip_model::BLANK_FIELDS.into_iter().zip(strips.blank_counts()) {
            changed |= self.set(f, n);
        }
        changed
    }

    /// Set the count of a field kept elsewhere (a cable's core count is its kept row's).
    fn set(&mut self, field: FieldId, n: usize) -> bool {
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

    /// Whether the project requires `field`, as last read.
    pub fn requires(&self, field: FieldId) -> bool {
        self.rules.iter().any(|(f, _)| *f == field)
    }

    /// One sentence per required field some object leaves blank: `7 part lines have no Article No`.
    pub fn rows(&self) -> Vec<(FieldId, Sentence)> {
        let mut out = Vec::new();
        for (f, name) in &self.rules {
            let n = self.count(*f);
            // A cable with no length has a row of its own (`cable-no-length`), not a count.
            if n == 0 || *f == FieldId::CableLength {
                continue;
            }
            let said = match (f.object(), n == 1) {
                (Object::Device, true) => Sentence::new("1 device has no {field}"),
                (Object::Device, false) => Sentence::new("{n} devices have no {field}"),
                (Object::Part, true) if *f == FieldId::AccessoryDescription => Sentence::new("1 accessory has no {field}"),
                (Object::Part, false) if *f == FieldId::AccessoryDescription => Sentence::new("{n} accessories have no {field}"),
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
                (Object::Strip, true) if *f == FieldId::StripAccessoryNumber => Sentence::new("1 strip accessory has no {field}"),
                (Object::Strip, false) if *f == FieldId::StripAccessoryNumber => Sentence::new("{n} strip accessories have no {field}"),
                (Object::Strip, true) if f.item().is_some() => Sentence::new("1 terminal strip's terminals have no {field}"),
                (Object::Strip, false) if f.item().is_some() => Sentence::new("{n} terminal strips' terminals have no {field}"),
                (Object::Strip, true) => Sentence::new("1 terminal strip has no {field}"),
                (Object::Strip, false) => Sentence::new("{n} terminal strips have no {field}"),
                (Object::CableType, true) => Sentence::new("1 cable type has no {field}"),
                (Object::CableType, false) => Sentence::new("{n} cable types have no {field}"),
                (Object::Connector, true) => Sentence::new("1 connector has no {field}"),
                (Object::Connector, false) => Sentence::new("{n} connectors have no {field}"),
                (Object::Plc, true) if CHANNEL_FIELDS.contains(f) => Sentence::new("1 PLC channel has no {field}"),
                (Object::Plc, false) if CHANNEL_FIELDS.contains(f) => Sentence::new("{n} PLC channels have no {field}"),
                (Object::Plc, true) => Sentence::new("1 PLC slot has no {field}"),
                (Object::Plc, false) => Sentence::new("{n} PLC slots have no {field}"),
                (Object::Designation, true) => Sentence::new("1 location or function has no {field}"),
                (Object::Designation, false) => Sentence::new("{n} locations and functions have no {field}"),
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
