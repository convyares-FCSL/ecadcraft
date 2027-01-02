//! How many objects leave each field blank: the counts the Checks list's `required-blank` rows show
//! for the fields the project requires.
//!
//! Kept by object: the Checks list reads an object's blanks again when that object changes ([`Blanks::set`]), and the
//! counts follow, and what each counts ([`Counted`]). Only object types with a required field are read ([`Blanks::wants`]). A cable type some cable uses is
//! counted once (a type no cable uses buys nothing). A device's rating is not counted here: `no-rating` lists each device
//! with none. Some fields always hold a value ([`never_blank`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::Document;
use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::objects::parts::PartLine;

use crate::checks::counted::Counted;
use crate::checks::shown::Place;
use crate::checks::{About, Key, Sentence};
use crate::reports::DeviceRow;
use crate::required_fields::{Shown, required, shown};

/// Whether `field` always holds a value, so requiring it lists nothing: a page's title, a connector's
/// family (plain unless another is chosen), a PLC slot's type and an output's safe state (the project's default when it has
/// none of its own; an input has none to give).
pub fn never_blank(field: FieldId) -> bool {
    matches!(field, FieldId::PageTitle | FieldId::ConnectorFamily | FieldId::PlcType | FieldId::ChannelSafeState)
}

/// Whether a `required-blank` row counts `field`: every field but a device's rating, whose
/// `no-rating` rows list each device, and the user fields, which are never required.
fn counted(field: FieldId) -> bool {
    field != FieldId::DeviceRating && field.user_no().is_none()
}

/// The channel fields of a PLC slot, worded per channel rather than per slot.
const CHANNEL_FIELDS: [FieldId; 3] = [FieldId::ChannelText, FieldId::ChannelAddress, FieldId::PlcVariable];

/// The blank fields of one object (or of a few counted together), each with how many times.
pub(crate) type Blank = BTreeMap<FieldId, usize>;

/// Of objects counted together, which leave each field blank.
pub(crate) type Who = BTreeMap<FieldId, Vec<Place>>;

/// What the object kept under `key` is; `None` for one no check can name (a loose part, a cable type) and for the objects
/// counted together.
fn place_of(key: Key) -> Option<Place> {
    Some(Place::About(match key {
        Key::Bought(d) | Key::Strip(d) => About::Device(d),
        Key::Wire(w) => About::Wire(w),
        Key::Cores(k) => About::Cable(k),
        Key::Enclosure(e) => About::Enclosure(e),
        Key::Page(p) => About::Page(p),
        _ => return None,
    }))
}

fn add(counts: &mut Blank, f: FieldId, blank: bool) {
    if blank {
        *counts.entry(f).or_default() += 1;
    }
}

/// A part line's blank fields among `fields` (manufacturer, part number, supplier, supplier part number, description,
/// quantity, unit, pack; `None` skips one).
fn line(counts: &mut Blank, l: &PartLine, f: [Option<FieldId>; 8]) {
    let blanks = [
        l.manufacturer.is_none(),
        l.manufacturer_part_no.is_none(),
        l.supplier.is_none(),
        l.supplier_part_no.is_none(),
        l.description.is_none(),
        l.qty.is_none(),
        l.unit.is_none(),
        l.pack_size.is_empty(),
    ];
    for (field, blank) in f.into_iter().zip(blanks) {
        if let Some(field) = field {
            add(counts, field, blank);
        }
    }
}

/// The blank fields of the device `row` lists.
pub(crate) fn of_device(doc: &Document, row: &DeviceRow) -> Blank {
    let mut c = Blank::new();
    let Some(d) = doc.devices().get(&row.component) else { return c };
    add(&mut c, FieldId::DeviceDescription, d.description.is_none());
    add(&mut c, FieldId::DeviceLocation, row.location.value.is_none());
    add(&mut c, FieldId::DeviceFunction, row.function.key.is_none());
    add(&mut c, FieldId::DeviceRating, d.has_no_rating());
    add(&mut c, FieldId::DeviceDatasheet, doc.sheet_of(row.component).is_none_or(|s| s.is_empty()));
    use FieldId as F;
    // A strip is counted by its terminals: nobody types how many there are of it.
    let typed = |f: FieldId| Some(f).filter(|_| crate::terminal_strips::strip_of(doc, row.component).is_none());
    let part = [
        Some(F::PartMaker),
        Some(F::ManufacturerPartNo),
        Some(F::PartSupplier),
        Some(F::PartOrderCode),
        Some(F::PartDescription),
        typed(F::PartQuantity),
        typed(F::PartUnit),
        Some(F::PartPack),
    ];
    match &d.main {
        Some(m) => line(&mut c, m, part),
        // A device with no part: no manufacturer and no part number (its other part fields are no line's).
        None => {
            add(&mut c, F::PartMaker, true);
            add(&mut c, F::ManufacturerPartNo, true);
        }
    }
    let acc = [
        Some(F::PartMaker),
        Some(F::ManufacturerPartNo),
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
        // A half with nothing to buy is not asked for the rest; its words and count have defaults.
        for half in [&k.socket, &k.plug].into_iter().filter(|h| h.is_bought()) {
            let own =
                [Some(F::PartMaker), Some(F::ManufacturerPartNo), Some(F::PartSupplier), Some(F::PartOrderCode), None, None, None, Some(F::PartPack)];
            line(&mut c, half, own);
        }
        add(&mut c, F::ConnectorSize, k.pins.is_none());
        let own = |p: ecad_model::PartPlace| d.part_locations.contains_key(&p);
        let halves = own(ecad_model::PartPlace::Socket) && own(ecad_model::PartPlace::Plug);
        add(&mut c, F::ConnectorLocation, !halves && row.location.value.is_none());
    }
    c
}

/// The blank fields of loose part `i`.
pub(crate) fn of_item(i: &ecad_model::objects::loose_part::LoosePart) -> Blank {
    use FieldId as F;
    let mut c = Blank::new();
    add(&mut c, F::ItemTag, i.tag.is_none());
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
            Some(F::ItemDescription),
            Some(F::ItemQuantity),
            Some(F::ItemUnit),
            Some(F::ItemPack),
        ],
    );
    c
}

/// The blank fields of the parts of enclosure `e` and the runs `items` on it.
pub(crate) fn of_panel(doc: &Document, e: ecad_model::EnclosureId, items: &[ecad_model::PanelItemId]) -> Blank {
    use FieldId as F;
    let mut c = Blank::new();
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
    if let Some(e) = doc.enclosures().get(&e) {
        line(&mut c, &e.part, f);
    }
    for i in items.iter().filter_map(|i| doc.panel_items().get(i)) {
        if let Some(part) = crate::panel::run_part(&i.kind) {
            line(&mut c, part, f);
        }
    }
    c
}

/// The blank fields of cable `id`.
pub(crate) fn of_cable(doc: &Document, id: ecad_model::CableId) -> Blank {
    use FieldId as F;
    let mut c = Blank::new();
    let Some(k) = doc.cables().get(&id) else { return c };
    add(&mut c, F::CableDescription, k.description.is_none());
    add(&mut c, F::CableType, k.cable_type.is_none());
    add(&mut c, F::CableShield, k.shield.is_none());
    add(&mut c, F::CableLength, k.length.is_none());
    let (part, _) = crate::cables::part_of(doc, k);
    line(&mut c, &part, [Some(F::CableMaker), Some(F::CableNumber), Some(F::CableSupplier), Some(F::CableOrderCode), None, None, None, None]);
    add(&mut c, F::CableEndLocation, k.ends.from.location.is_none() || k.ends.to.location.is_none());
    add(
        &mut c,
        F::CableGland,
        crate::cables::Side::BOTH
            .into_iter()
            .any(|side| matches!(crate::cables::glands::at(doc, id, side), Some(crate::cables::glands::AtEnd::NotChosen(_)))),
    );
    let custom = crate::styles::custom::On::Cable(id).values(doc).is_some();
    // A cable not drawn has no core-count row, nor one whose type is its own values.
    add(&mut c, F::CableCores, !custom && crate::styles::cable::offer(doc, id).is_none() && crate::cables::is_drawn(doc, id));
    c
}

/// The blank fields of the cable types some cable uses; values typed for one cable are left blank as the person likes.
pub(crate) fn of_cable_types(doc: &Document) -> Blank {
    use FieldId as F;
    let mut c = Blank::new();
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
            (F::TypeMaker, "manufacturer"),
            (F::TypeNumber, "manufacturer_part_no"),
            (F::TypeSupplier, "supplier"),
            (F::TypeOrderCode, "supplier_part_no"),
            (F::TypeDescription, "description"),
            (F::TypeCores, ct::TYPE_CORES),
            (F::TypeShield, ct::TYPE_SHIELD),
            (F::TypeDiameter, ct::TYPE_OUTER_DIAMETER),
        ] {
            add(&mut c, f, !has(key));
        }
        // Cores such as `4G1.5` say the size too.
        let in_cores = || ct::type_text(doc, id, ct::TYPE_CORES).and_then(|t| crate::cables::cores::notation_size(&t)).is_some();
        add(&mut c, F::TypeSize, !has("size") && !in_cores());
        add(&mut c, F::TypeColours, !has(ct::CORE_COLOURS) && !has(ct::CORE_SCHEME));
    }
    c
}

/// What the wires of one net take from it: whether the project numbers cores, the potential it carries, and whether that
/// potential has a name.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OfNet {
    cores: bool,
    pub(crate) potential: Option<ecad_model::PotentialId>,
    named: bool,
}

impl OfNet {
    pub(crate) fn of(doc: &Document, net: &ecad_model::connectivity::NetData) -> OfNet {
        use ecad_model::connectivity::wiring;
        let p = wiring::net_potential(doc, net);
        OfNet { cores: wiring::Numbering::of(doc).cores, potential: p.id, named: p.name.is_some() }
    }
}

/// The blank fields of wire `w` of net `net`, which shows `number`. A core the project does not number has no number to
/// miss. What the wire says itself (its type, size and colours) is taken from `own` when given: the blanks kept for it,
/// right while neither the wire nor its net's potential changed.
pub(crate) fn of_wire(
    doc: &Document, draws: &crate::styles::wire::WireDraws, w: ecad_model::WireId, number: Option<&str>, net: OfNet, own: Option<&Blank>,
) -> Blank {
    use FieldId as F;
    let mut c = match own {
        Some(kept) => kept.iter().filter(|(f, _)| !matches!(f, F::WireNumber | F::WirePotential)).map(|(f, n)| (*f, *n)).collect(),
        None => {
            let mut c = Blank::new();
            let draw = draws.draw(doc, w);
            // What a core is, its cable says.
            let core = doc.cables_of(w).into_iter().next().and_then(|k| Some((k, doc.cables().get(&k)?)));
            match core.and_then(|(k, cable)| Some((k, cable, cable.cores.iter().enumerate().find(|(_, m)| m.wire() == Some(w))?))) {
                Some((k, cable, (i, m))) => {
                    add(&mut c, F::WireSize, draw.cross_section.is_none() && crate::styles::cable::core_size(doc, cable, m).is_none());
                    add(&mut c, F::WireColours, draw.colour.is_none() && crate::cables::colour_of_core(doc, k, i, m).is_none());
                }
                None => {
                    add(&mut c, F::WireType, draw.wire_type.is_none());
                    add(&mut c, F::WireSize, draw.cross_section.is_none());
                    add(&mut c, F::WireColours, draw.colour.is_none());
                }
            }
            c
        }
    };
    add(&mut c, F::WireNumber, number.is_none() && (net.cores || !ecad_model::connectivity::wiring::is_core(doc, w)));
    add(&mut c, F::WirePotential, !net.named);
    c
}

/// The blank fields of a page, which always has a title.
pub(crate) fn of_page(p: &ecad_model::Page) -> Blank {
    use FieldId as F;
    let mut c = Blank::new();
    add(&mut c, F::PageFolder, p.folder.is_none());
    add(&mut c, F::PageType, p.page_type.is_none());
    add(&mut c, F::PageLocation, p.location.is_none());
    add(&mut c, F::PageFunction, p.function.is_none());
    c
}

/// The blank fields of the project's details, and of its lists of locations and functions, with the entries that leave one
/// blank.
pub(crate) fn of_project(doc: &Document) -> (Blank, Who) {
    let (mut c, mut who) = (Blank::new(), Who::new());
    let p = doc.project();
    for f in FieldId::of(Object::Project) {
        add(&mut c, f, f.info().is_some_and(|i| p.info.get(i).is_none()));
    }
    let entries = p.locations.iter().map(|e| (About::Location(e.id), e.descriptions.is_empty()));
    for (entry, no_description) in entries.chain(p.functions.iter().map(|e| (About::Function(e.id), e.descriptions.is_empty()))) {
        add(&mut c, FieldId::DesignationDescription, no_description);
        if no_description {
            who.entry(FieldId::DesignationDescription).or_default().push(Place::About(entry));
        }
    }
    (c, who)
}

/// The blank fields of strip `d` and its accessories.
pub(crate) fn of_strip(d: &crate::terminal_strips::strip_model::StripData) -> Blank {
    let mut c = Blank::new();
    for (f, blank) in crate::terminal_strips::strip_model::BLANK_FIELDS.into_iter().zip(d.blanks()) {
        add(&mut c, f, blank);
    }
    if d.acc.no_part > 0 {
        c.insert(FieldId::StripAccessoryNumber, d.acc.no_part);
    }
    c
}

/// The blank fields of the PLC slots and their channels.
///
/// A gap is a value that is missing where one is needed: a slot in no node or with no number; a used or reserved
/// channel with no description, no PLC variable, or no address typed or given by the rule; a slot with channels
/// that has no start, typed or given. A spare channel has nothing to say, so it is no gap.
pub(crate) fn of_plc(plc: &crate::plc::kept::Plc) -> (Blank, Who) {
    use crate::plc::node::NodeRef;
    let (mut c, mut who) = (Blank::new(), Who::new());
    let mut count = |f: FieldId, blank: bool, of: &[Place]| {
        add(&mut c, f, blank);
        if blank {
            who.entry(f).or_default().extend(of);
        }
    };
    for slot in plc.slots.values() {
        let own = Place::About(About::Device(slot.id));
        count(FieldId::SlotNumber, slot.node == NodeRef::None || slot.slot_number.is_none(), &[own]);
        if !slot.has_channels {
            continue;
        }
        count(FieldId::SlotAddress, !plc.blocks.contains_key(&slot.id), &[own]);
        for (i, ch) in slot.chans.range(..slot.channels).filter(|(_, ch)| !ch.state().is_free() && !ch.not_used) {
            let blank = [ch.text.is_none(), plc.address_of(slot.id, *i).0.is_none(), ch.plc_variable.is_none()];
            for (f, blank) in CHANNEL_FIELDS.into_iter().zip(blank) {
                count(f, blank, &[own, Place::Channel(slot.id, *i)]);
            }
        }
    }
    (c, who)
}

/// Blank counts by field, what each object leaves blank, and the project's rules as last read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Blanks {
    counts: Blank,
    of: BTreeMap<Key, Blank>,
    /// Which objects leave each required field blank.
    who: BTreeMap<FieldId, Counted>,
    /// The same of the objects counted together, by the key they are kept under.
    together: BTreeMap<Key, Who>,
    /// Each counted field the project requires, with the name it is shown by.
    rules: Vec<(FieldId, Shown)>,
}

impl Blanks {
    /// No object read yet, with the rules of `doc`.
    pub(crate) fn new(doc: &Document) -> Blanks {
        let rules = FieldId::ALL.into_iter().filter(|f| counted(*f) && required(doc, *f).0).map(|f| (f, shown(doc, f).0)).collect();
        Blanks { rules, ..Blanks::default() }
    }

    /// Whether the project requires a field of any of `objects`: only those are read.
    pub(crate) fn wants(&self, objects: &[Object]) -> bool {
        self.rules.iter().any(|(f, _)| objects.contains(&f.object()))
    }

    /// The object kept under `key` leaves `blank` blank now.
    pub(crate) fn set(&mut self, key: Key, blank: Blank) {
        if let Some(p) = place_of(key) {
            let was = self.of.get(&key);
            for (f, _) in &self.rules {
                let has = |b: &Blank| b.contains_key(f);
                match (was.is_some_and(has), has(&blank)) {
                    (false, true) => self.who.entry(*f).or_default().insert(p),
                    (true, false) => self.who.entry(*f).or_default().remove(p),
                    _ => {}
                }
            }
        }
        self.recount(key, blank);
    }

    /// The objects counted together under `key` leave `blank` blank now, those of `who`.
    pub(crate) fn set_together(&mut self, key: Key, (blank, who): (Blank, Who)) {
        let was = self.together.insert(key, who).unwrap_or_default();
        let now = self.together.get(&key).into_iter().flatten();
        for (f, _) in was.iter().chain(now).filter(|(f, _)| self.rules.iter().any(|(r, _)| r == *f)) {
            let (was, now) = [&was, &self.together[&key]].map(|w| w.get(f).into_iter().flatten().copied().collect::<BTreeSet<Place>>()).into();
            let kept = self.who.entry(*f).or_default();
            was.difference(&now).for_each(|p| kept.remove(*p));
            now.difference(&was).for_each(|p| kept.insert(*p));
        }
        self.recount(key, blank);
    }

    fn recount(&mut self, key: Key, blank: Blank) {
        for (f, n) in self.of.remove(&key).into_iter().flatten() {
            if let Some(c) = self.counts.get_mut(&f) {
                *c = c.saturating_sub(n);
            }
        }
        for (f, n) in &blank {
            *self.counts.entry(*f).or_default() += n;
        }
        if !blank.is_empty() {
            self.of.insert(key, blank);
        }
    }

    /// What the object kept under `key` leaves blank; empty when nothing.
    pub(crate) fn kept(&self, key: Key) -> Blank {
        self.of.get(&key).cloned().unwrap_or_default()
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
                // Its fields are user fields, which are never required.
                (Object::TerminalBlock, _) => continue,
                (Object::CableType, true) => Sentence::new("1 cable type has no {field}"),
                (Object::CableType, false) => Sentence::new("{n} cable types have no {field}"),
                (Object::Connector, true) => Sentence::new("1 connector has no {field}"),
                (Object::Connector, false) => Sentence::new("{n} connectors have no {field}"),
                (Object::Plc, true) if CHANNEL_FIELDS.contains(f) => Sentence::new("1 PLC channel has no {field}"),
                (Object::Plc, false) if CHANNEL_FIELDS.contains(f) => Sentence::new("{n} PLC channels have no {field}"),
                (Object::Plc, true) => Sentence::new("1 PLC slot has no {field}"),
                (Object::Plc, false) => Sentence::new("{n} PLC slots have no {field}"),
                (Object::Project, _) => Sentence::new("The project has no {field}"),
                (Object::Designation, true) => Sentence::new("1 location or function has no {field}"),
                (Object::Designation, false) => Sentence::new("{n} locations and functions have no {field}"),
            };
            // A field's own label is translated where the row is shown; a name a level gave it is shown as typed.
            let field = match name {
                Shown::Own(label) => crate::checks::Fill::from(Sentence::new(label)),
                Shown::Named(n) => crate::checks::Fill::from(n.clone()),
            };
            out.push((*f, said.with("n", n).with("field", field).counting(self.who.get(f).cloned().unwrap_or_default())));
        }
        out
    }
}
