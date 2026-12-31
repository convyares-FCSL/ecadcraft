//! Cable types: the `cable` catalogue.
//!
//! A cable type holds what a field cable's rating needs from its datasheet: the size, the
//! conductor's material, maximum temperature and class, and a rated current at a reference
//! temperature; and the part number, manufacturer and description, shown only (2.7 and the BOM later).
//! There are **no built-in cable types**. A cable chooses one with its field
//! [`ecad_model::Cable::cable_type`]; the registry has no cable level.
//! The cable's free `type` text is unchanged and still drives its core offer.

use ecad_model::objects::fields::FieldId;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use ecad_model::geometry::units::{Amps, Celsius, Mm};
use ecad_model::objects::parts::OnBom;
use ecad_model::objects::styles::cable::{CableVoltage, CoreColours, CoreOffer, CoreScheme, Supplied};
use ecad_model::objects::styles::{CableType, StyleLayer};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{CableId, Document, StyleRef, Word};
use serde::Deserialize;

use crate::CmdError;
use crate::styles::rating_fields as fields;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Catalogue, Field};
use ecad_model::registry::{Kind, Value};

/// The input word (and style-choice index key) naming a cable's cable type; stored in
/// [`ecad_model::Cable::cable_type`], never as a property.
pub(crate) const CABLE_TYPE: &str = ecad_model::document::doc::cable::CABLE_TYPE_KEY;

fn any_text(_: &str) -> bool {
    true
}

const TEXT64: Kind = Kind::Parsed { max_chars: 64, parse: any_text };

/// The field naming the cores' colours, in core order (`BN,BK,GY,GN/YE`), each core drawn in its colour.
pub(crate) const CORE_COLOURS: &str = "core_colours";

fn is_colour_list(s: &str) -> bool {
    CoreColours::parse(s).is_some()
}

/// The field naming a scheme the cores' colours come from.
pub(crate) const CORE_SCHEME: &str = "core_scheme";

fn is_size(s: &str) -> bool {
    WireSize::parse(s).is_some()
}

static FIELDS: [Field; 25] = [
    Field {
        key: "size",
        label: "Size",
        kind: Kind::Parsed { max_chars: 24, parse: is_size },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    fields::MATERIAL,
    fields::MAX_TEMPERATURE,
    fields::CONDUCTOR_CLASS,
    fields::RATED_CURRENT,
    fields::RATED_AT,
    Field {
        key: CORE_COLOURS,
        label: "Core colours",
        kind: Kind::Parsed { max_chars: 256, parse: is_colour_list },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: CORE_SCHEME,
        label: "Core colour scheme",
        kind: Kind::Choice(<CoreScheme as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "manufacturer_part_no",
        label: FieldId::TypeNumber.label(),
        kind: TEXT64,
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field { key: "manufacturer", label: FieldId::TypeMaker.label(), kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field { key: "description", label: "Description", kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field { key: "supplier", label: FieldId::TypeSupplier.label(), kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field { key: "supplier_part_no", label: FieldId::TypeOrderCode.label(), kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    super::datasheet_field(),
    super::link_field(),
    super::pack_field(),
    super::on_bom_field(),
    // The cable's defaults.
    Field {
        key: TYPE_SUPPLIED,
        label: "Supplied",
        kind: Kind::Choice(<Supplied as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: TYPE_CORES,
        label: "Cores",
        kind: Kind::Parsed { max_chars: 256, parse: is_offer },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: TYPE_SHIELD,
        label: "Shield",
        kind: Kind::Parsed { max_chars: 16, parse: is_shield },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field { key: TYPE_ARMOURED, label: "Armoured", kind: Kind::Flag, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field {
        key: TYPE_OUTER_DIAMETER,
        label: "Outer diameter (mm)",
        kind: Kind::Parsed { max_chars: 16, parse: is_outer_diameter },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: TYPE_RATED_VOLTAGE,
        label: "Rated voltage",
        kind: Kind::Parsed { max_chars: 24, parse: is_voltage },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field { key: TYPE_SHEATH, label: "Sheath", kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field { key: TYPE_APPROVAL, label: "Approval", kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
];

/// The cable type's core offer (`4G`, `BN,BK,GY,GNYE`), used when the cable has no
/// `cores` of its own.
pub(crate) const TYPE_CORES: &str = "cores";
/// The cable type's shield (`none`, `overall`, `pairs`, `overall+pairs`).
pub(crate) const TYPE_SHIELD: &str = "shield";
/// How the cable type is supplied (`reel`, `premade`): what the BOM counts.
pub(crate) const TYPE_SUPPLIED: &str = "supplied";
/// Whether the cable type has armour.
pub(crate) const TYPE_ARMOURED: &str = "armoured";
/// The cable type's outer diameter in millimetres, 1 to 200: what its glands are chosen for.
pub(crate) const TYPE_OUTER_DIAMETER: &str = "outer_diameter";
/// The voltage the cable type is made for (`300/500 V`), checked against its supply.
pub(crate) const TYPE_RATED_VOLTAGE: &str = "rated_voltage";
/// What the cable type's sheath is made of (`PVC`).
pub(crate) const TYPE_SHEATH: &str = "sheath";
/// The approvals the cable type has (`VDE, UL/CSA`).
pub(crate) const TYPE_APPROVAL: &str = "approval";
/// The shield words, as stored.
pub const SHIELDS: [&str; 4] = ["none", "overall", "pairs", "overall+pairs"];

fn is_offer(s: &str) -> bool {
    crate::cables::cores::parse_core_offer(s).is_ok()
}

fn is_shield(s: &str) -> bool {
    SHIELDS.iter().any(|w| w.eq_ignore_ascii_case(s.trim()))
}

/// An outer diameter: a number of millimetres from 1 to 200 (`9.5`, `9,5`).
pub fn outer_diameter(s: &str) -> Option<f64> {
    ecad_model::objects::devices::reading::decimal(s).filter(|v| v.is_finite() && (1.0..=200.0).contains(v))
}

fn is_voltage(s: &str) -> bool {
    CableVoltage::parse(s).is_some()
}

fn is_outer_diameter(s: &str) -> bool {
    outer_diameter(s).is_some()
}

fn choices() -> Vec<&'static ecad_model::registry::Entry> {
    Vec::new()
}

/// The cable type catalogue: no built-in entries.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: ecad_model::StyleCatalogue::Cable,
    plural: "Cable types",
    one: "Cable type",
    fields: &FIELDS,
    builtins: &[],
    choices,
    project_field: None,
    body,
    typed: None,
    adjust: None,
    set: set_body,
    implicit: ecad_model::registry::styles::no_implicit,
    reach: ecad_model::registry::styles::no_reach,
};

/// The value field `key` of a cable style record holds.
fn body<'a>(_: &'a ecad_model::Document, b: &'a ecad_model::objects::styles::StyleBody, key: &str) -> Option<Value<'a>> {
    match b {
        ecad_model::objects::styles::StyleBody::Cable(t) => get(t, key),
        _ => None,
    }
}

/// The cable type cable `k` names, when it names one that exists.
pub fn of(doc: &Document, k: CableId) -> Option<StyleRef> {
    doc.cables().get(&k)?.cable_type.clone().filter(|id| ecad_model::registry::styles::exists(doc, &crate::styles::cable::CATALOGUE, id))
}

/// The cable type `text` names: by ID or name, else the one whose name differs only in case and spaces.
///
/// # Errors
/// In words: no such type, or several have the name.
pub fn named(doc: &Document, text: &str) -> Result<StyleRef, CmdError> {
    super::find(doc, &CATALOGUE, text).or_else(|why| {
        let plain = |name: &str| name.split_whitespace().collect::<String>().to_lowercase();
        let want = plain(text);
        let mut hits = ecad_model::registry::styles::rows(doc, &CATALOGUE).into_iter().filter(|r| plain(&r.name) == want);
        match (hits.next(), hits.next()) {
            (Some(one), None) => Ok(one.id),
            _ => Err(why),
        }
    })
}

/// The text of cable type `id`'s field `key`, when set (empty counts as unset).
pub fn type_text(doc: &Document, id: &StyleRef, key: &str) -> Option<String> {
    ecad_model::registry::styles::field_of(doc, &crate::styles::cable::CATALOGUE, id, key, None)
        .map(|r| r.text())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

/// Cable `k`'s core offer and where it comes from: its own offer,
/// else its cable type's `cores`; `None` when unknown.
pub fn offer(doc: &Document, k: CableId) -> Option<(Vec<String>, crate::cables::cores::OfferSource, String)> {
    offer_of(doc, doc.cables().get(&k)?)
}

/// [`offer`] for cable `cab` (one about to be written): the offered labels, where they come
/// from, and the offer as typed.
pub fn offer_of(doc: &Document, cab: &ecad_model::Cable) -> Option<(Vec<String>, crate::cables::cores::OfferSource, String)> {
    offer_value(doc, cab).map(|(o, src)| (o.labels(), src, o.to_string()))
}

/// The typed core offer of cable `cab` and where it comes from ([`offer`]'s order).
pub fn offer_value(doc: &Document, cab: &ecad_model::Cable) -> Option<(CoreOffer, crate::cables::cores::OfferSource)> {
    if let Some(o) = &cab.offer {
        return Some((o.clone(), crate::cables::cores::OfferSource::Cores));
    }
    let ty = cab.cable_type.as_ref().filter(|id| ecad_model::registry::styles::exists(doc, &crate::styles::cable::CATALOGUE, id));
    Some((type_offer(doc, ty?)?, crate::cables::cores::OfferSource::Type))
}

/// The core offer cable type `id` holds in its `cores` field.
pub fn type_offer(doc: &Document, id: &StyleRef) -> Option<CoreOffer> {
    match ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, TYPE_CORES, None)?.value {
        Value::CoreOffer(o) => Some(o.clone()),
        _ => None,
    }
}

/// The cross-section of core `core` of cable `cab`, the one answer every calculation, check, list and label reads: its own
/// ([`own_size`]), else the one its cable gives it ([`size_given_to`]).
pub fn core_size(doc: &Document, cab: &ecad_model::Cable, core: &ecad_model::Core) -> Option<WireSize> {
    own_size(doc, core).or_else(|| size_given_to(doc, cab, core))
}

/// The size cable `cab` gives `core` when it has none of its own: that of its part where the cable's cores are said by size, by its
/// label (a core of another name has none), else the one for every core ([`given_size`]).
fn size_given_to(doc: &Document, cab: &ecad_model::Cable, core: &ecad_model::Core) -> Option<WireSize> {
    match offer_value(doc, cab) {
        Some((offer @ CoreOffer::BySize(_), _)) => {
            let label = core.label_str()?.trim();
            offer.cores().into_iter().find(|o| o.label.eq_ignore_ascii_case(label))?.size
        }
        _ => given_size(doc, cab),
    }
}

/// Whether the cores of cable `cab` may have more than one size: one has a size of its own, or they are said by size.
pub(crate) fn sizes_differ(doc: &Document, cab: &ecad_model::Cable) -> bool {
    has_own_sizes(doc, cab) || matches!(offer_value(doc, cab), Some((CoreOffer::BySize(_), _)))
}

/// [`core_size`] in mm²; `None` too for a gauge, which has none.
pub(crate) fn core_area(doc: &Document, cab: &ecad_model::Cable, core: &ecad_model::Core) -> Option<f64> {
    core_size(doc, cab, core).and_then(super::wire::area)
}

/// The size `core` has of its own: its wire's (what the wire list shows and a technician builds from), else the core's.
fn own_size(doc: &Document, core: &ecad_model::Core) -> Option<WireSize> {
    core.wire().and_then(|w| doc.wires().get(&w)).and_then(|w| w.size).or(core.size)
}

/// The cross-section cable `cab` gives every core with none of its own: that of its offer (its own cores, else its cable type's),
/// else its cable type's `size`. None where its cores are said by size.
pub(crate) fn given_size(doc: &Document, cab: &ecad_model::Cable) -> Option<WireSize> {
    let offer = offer_value(doc, cab).map(|(o, _)| o);
    if matches!(offer, Some(CoreOffer::BySize(_))) {
        return None;
    }
    offer.and_then(|o| o.size()).or_else(|| {
        cab.cable_type.as_ref().and_then(|id| ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, "size", None)).and_then(|r| match r.value {
            Value::Size(s) => Some(s),
            _ => None,
        })
    })
}

/// The size of its own the core has that wire `w` is; `None` when it takes its cable's, or `w` is no core.
pub(crate) fn own_core_size(doc: &Document, w: ecad_model::WireId) -> Option<WireSize> {
    doc.cables_of(w).into_iter().find_map(|k| own_size(doc, doc.cables().get(&k)?.cores.iter().find(|m| m.wire() == Some(w))?))
}

/// The size of each core of cable `cab` that has a label and a size known, by the label in capitals.
pub(crate) fn core_sizes(doc: &Document, cab: &ecad_model::Cable) -> std::collections::BTreeMap<String, String> {
    let of = |m: &ecad_model::Core| Some((m.label_str()?.trim().to_ascii_uppercase(), core_size(doc, cab, m)?.to_string()));
    cab.cores.iter().filter_map(of).collect()
}

/// The cross-section of the core that wire `w` is ([`core_size`]); `None` when it is no core.
pub(crate) fn size_of_core_on(doc: &Document, w: ecad_model::WireId) -> Option<WireSize> {
    let k = *doc.cables_of(w).first()?;
    let cab = doc.cables().get(&k)?;
    core_size(doc, cab, cab.cores.iter().find(|m| m.wire() == Some(w))?)
}

/// Whether a core of cable `cab` has a size of its own, on the core or on its wire.
pub(crate) fn has_own_sizes(doc: &Document, cab: &ecad_model::Cable) -> bool {
    cab.cores.iter().any(|m| has_own_size(doc, m))
}

/// Whether `core` has a size of its own, on it or on its wire.
pub fn has_own_size(doc: &Document, core: &ecad_model::Core) -> bool {
    own_size(doc, core).is_some()
}

/// `name`, what a cable is called, with its cores by size after it ([`crate::cables::by_size::words`]) where the name does not say them.
pub(crate) fn with_sizes(doc: &Document, cab: &ecad_model::Cable, name: Option<String>) -> Option<String> {
    let Some(sizes) = crate::cables::by_size::words(doc, cab) else { return name };
    Some(match name {
        Some(name) if name.contains(&sizes) => name,
        Some(name) => format!("{name} ({sizes})"),
        None => sizes,
    })
}

/// Store the cores `after`'s offer names (a write rule): every offered core no
/// core of the cable holds by label goes to a placed core with no label (in core order), else
/// becomes an unplaced in-use core, and an unplaced core the old offer
/// (`before`'s) named and the new one does not goes. Placed cores never move. Run by
/// the commands that set `cores`, `type` or `cable_type`; reading never does it. Labels compare
/// without case.
pub(crate) fn sync_offered_cores(doc: &Document, before: &ecad_model::Cable, after: &mut ecad_model::Cable) {
    let labels = |cab: &ecad_model::Cable| -> Vec<String> { offer_of(doc, cab).map(|(o, _, _)| o).unwrap_or_default() };
    let (old, new) = (labels(before), labels(after));
    let named = |list: &[String], l: &str| list.iter().any(|x| x.eq_ignore_ascii_case(l.trim()));
    after.cores.retain(|m| m.position != ecad_model::CorePosition::Unplaced || m.label_str().is_none_or(|l| !named(&old, l) || named(&new, l)));
    let held = |cores: &[ecad_model::Core], l: &str| cores.iter().any(|m| m.label_str().is_some_and(|x| x.trim().eq_ignore_ascii_case(l)));
    // A placed core with no label takes the next offered label no core holds, in core order.
    for i in 0..after.cores.len() {
        let unlabelled = after.cores.get(i).is_some_and(|m| m.position != ecad_model::CorePosition::Unplaced && m.label.is_none());
        if !unlabelled {
            continue;
        }
        let Some(label) = new.iter().find(|l| !held(&after.cores, l)).and_then(|l| ecad_model::CoreLabel::new(l).ok()) else { break };
        if let Some(m) = after.cores.get_mut(i) {
            m.label = Some(label);
        }
    }
    for l in &new {
        if after.cores.len() >= crate::cables::slash::MAX_CABLE_MEMBERS {
            break;
        }
        let has = after.cores.iter().any(|m| m.label_str().is_some_and(|x| x.trim().eq_ignore_ascii_case(l)));
        if !has && let Ok(label) = ecad_model::CoreLabel::new(l) {
            after.add_core(ecad_model::Core::unplaced(Some(label)));
        }
    }
    // Each offered core's group, and the earth core's green-yellow when it has no colours of its own.
    // A core keeps the group a person put it in, or its place in none, while the offer says the same of it as before.
    let held_before = |m: &ecad_model::Core| before.cores.iter().any(|b| b.id == m.id && b.label == m.label);
    let offered = offer_value(doc, after).map(|(o, _)| o.cores()).unwrap_or_default();
    let was = offer_value(doc, before).map(|(o, _)| o.cores()).unwrap_or_default();
    for m in &mut after.cores {
        let Some(o) = m.label_str().and_then(|l| offered.iter().find(|o| o.label.eq_ignore_ascii_case(l.trim()))) else { continue };
        let same = was.iter().find(|w| w.label.eq_ignore_ascii_case(&o.label)).is_some_and(|w| w.group == o.group);
        if !same || (m.group.is_none() && !held_before(m)) {
            m.group = o.group;
        }
        if o.earth && m.colours.is_none() {
            m.colours = ecad_model::objects::wire::Colours::parse(ecad_model::objects::styles::cable::EARTH_LABEL);
        }
    }
}

/// Gives the cores `after` has kept from `before` the size and the pair the cable's own cores gave them, where its cores are now a
/// list of names (a write rule, run after [`sync_offered_cores`]): a list says neither, as when one core of `4G1.5` or `4x2x0.25`
/// is taken away. Another cable type set with it gives the cores what it says.
pub(crate) fn keep_under_a_list(doc: &Document, before: &ecad_model::Cable, after: &mut ecad_model::Cable) {
    if !matches!(after.offer, Some(CoreOffer::Listed(_))) || after.offer == before.offer || after.cable_type != before.cable_type {
        return;
    }
    let given: Vec<Option<WireSize>> = after.cores.iter().map(|m| size_given_to(doc, after, m)).collect();
    for (m, is) in after.cores.iter_mut().zip(given) {
        let Some(b) = before.cores.iter().find(|b| b.id == m.id && b.label == m.label) else { continue };
        let was = size_given_to(doc, before, b);
        m.group = b.group;
        if m.size.is_none() && was != is {
            m.size = was;
        }
    }
}

/// Place a core of `cable` at `position`, reached along line `line` where one is named (a write rule): the first unplaced in-use
/// core labelled `label` moves there; with none (or no label), a new in-use core labelled `label`
/// is added at the end. The core's id.
pub(crate) fn place_core(
    cable: &mut ecad_model::Cable, label: Option<ecad_model::CoreLabel>, position: ecad_model::CorePosition, line: Option<ecad_model::RouteId>,
) -> ecad_model::CoreId {
    let free = |m: &ecad_model::Core| m.position == ecad_model::CorePosition::Unplaced && !m.is_spare();
    let at = label
        .as_ref()
        .and_then(|l| cable.cores.iter().position(|m| free(m) && m.label_str().is_some_and(|x| x.trim().eq_ignore_ascii_case(l.as_str().trim()))));
    match at.and_then(|i| cable.cores.get_mut(i)) {
        Some(m) => {
            *m = m.clone().placed(position, line);
            m.id
        }
        None => cable.add_core(ecad_model::Core::at(position, label).placed(position, line)),
    }
}

/// The core colours of cable `k`, in core order, from its cable type: the type's own list, else
/// its scheme's colours for the cable's core offer; empty when neither gives any.
pub fn core_colours(doc: &Document, k: CableId) -> Vec<String> {
    let Some(id) = of(doc, k) else { return Vec::new() };
    type_colours(doc, &id, &|| offer(doc, k).map(|(labels, _, text)| (labels.len(), offer_has_earth(&text))))
}

/// The core colours cable type `id` gives, in core order: its own list, else its scheme's colours for `offered`, how many
/// cores the cable has and whether one is its earth.
pub(crate) fn type_colours(doc: &Document, id: &StyleRef, offered: &dyn Fn() -> Option<(usize, bool)>) -> Vec<String> {
    let own = |get: &dyn Fn(&CableType) -> bool| -> Option<&CableType> {
        [StyleLayer::Project, StyleLayer::Standard]
            .into_iter()
            .filter_map(|l| ecad_model::registry::styles::record(doc, l, ecad_model::StyleCatalogue::Cable, id).and_then(|r| r.body.cable()))
            .find(|t| get(t))
    };
    if let Some(list) = own(&|t| t.core_colours.is_some()).and_then(|t| t.core_colours.as_ref()) {
        return list.list().iter().map(ToString::to_string).collect();
    }
    let Some(scheme) = own(&|t| t.core_scheme.is_some()).and_then(|t| t.core_scheme) else { return Vec::new() };
    let Some((cores, earth)) = offered() else { return Vec::new() };
    scheme_colours(scheme, cores, earth).map(|v| v.iter().map(ToString::to_string).collect()).unwrap_or_default()
}

/// The `setprop` key word ticking core `<label>` as **Spare**:
/// `unused.<label>` = `yes`. Nothing is stored under it: it sets the core's
/// [`ecad_model::Purpose`]. An in-use core that is not connected at both ends is
/// an open end (an error).
pub(crate) const UNUSED_PREFIX: &str = "unused.";
/// The `setprop` key word ticking core `<label>` as the cable's **Drain**:
/// `drain.<label>` = `yes`. Like [`UNUSED_PREFIX`], it sets the core's [`ecad_model::Purpose`].
pub(crate) const DRAIN_PREFIX: &str = "drain.";
/// The longest core label read in an `unused.` key.
pub const MAX_LABEL_CHARS: usize = ecad_model::MAX_CORE_LABEL;

/// The `setprop` key ticking core `label` as spare.
pub fn unused_key(label: &str) -> String {
    format!("{UNUSED_PREFIX}{}", label.trim().chars().take(MAX_LABEL_CHARS).collect::<String>())
}

/// The `setprop` key ticking core `label` as the cable's drain.
pub fn drain_key(label: &str) -> String {
    format!("{DRAIN_PREFIX}{}", label.trim().chars().take(MAX_LABEL_CHARS).collect::<String>())
}

/// The `setprop` key word putting core `<label>` in a pair or group of the cable: `group.<label>` = its number, from 1.
/// A pair's own shield and twist are drawn round the cores of one group.
pub(crate) const GROUP_PREFIX: &str = "group.";
/// The highest group number a person types.
pub(crate) const MAX_GROUP: u16 = 999;

/// The `setprop` key putting core `label` in a group.
pub fn group_key(label: &str) -> String {
    format!("{GROUP_PREFIX}{}", label.trim().chars().take(MAX_LABEL_CHARS).collect::<String>())
}

/// The `setprop` key word giving core `<label>` of the cable a colour of its own, over its label's and its cable type's:
/// `colour.<label>` = up to three colours (`GN/YE`).
pub(crate) const COLOUR_PREFIX: &str = "colour.";

/// The `setprop` key giving core `label` a colour.
pub fn colour_key(label: &str) -> String {
    format!("{COLOUR_PREFIX}{}", label.trim().chars().take(MAX_LABEL_CHARS).collect::<String>())
}

/// The op giving core `label` of cable `k` colour `value` (`None`: as its label or its cable type says). `None` when it has
/// it already.
///
/// # Errors
/// No such core; a value that is no colour.
pub(crate) fn colour_op(doc: &Document, k: CableId, label: &str, value: Option<&str>) -> Result<Option<ecad_model::Op>, CmdError> {
    let colours = value.map(str::trim).filter(|v| !v.is_empty()).map(crate::wires::by_hand::colours).transpose()?;
    core_op(doc, k, label, |m| m.colours = colours)
}

/// The op putting core `label` of cable `k` in group `value` (`None`: in none). `None` when it is there already.
///
/// # Errors
/// No such core; a value that is not a whole number from 1.
pub(crate) fn group_op(doc: &Document, k: CableId, label: &str, value: Option<&str>) -> Result<Option<ecad_model::Op>, CmdError> {
    let group = match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => None,
        Some(v) => Some(v.parse::<u16>().ok().filter(|g| (1..=MAX_GROUP).contains(g)).ok_or_else(|| {
            CmdError::refused(format!("{:?} is not a pair or group: give its number, 1 to {MAX_GROUP}, or nothing for none.", crate::cables::clip(v)))
        })?),
    };
    core_op(doc, k, label, |m| m.group = group)
}

/// The op making `edit` to core `label` of cable `k` ([`core_at`]). `None` when it changes nothing.
///
/// # Errors
/// No such core.
fn core_op(doc: &Document, k: CableId, label: &str, edit: impl FnOnce(&mut ecad_model::Core)) -> Result<Option<ecad_model::Op>, CmdError> {
    let cab = doc.cables().get(&k).ok_or_else(|| CmdError::not_found("cable", "No cable with that ID."))?;
    let at = core_at(doc, k, cab, label)?;
    let mut after = cab.clone();
    if let Some(m) = after.cores.get_mut(at) {
        edit(m);
    }
    Ok(ecad_model::Op::modify_cable(k, cab, after))
}

/// Where core `label` stands in `cab`, which is cable `k`. A core with no label is named by its place, as [`core_labels`]
/// lists it.
///
/// # Errors
/// No such core.
pub(crate) fn core_at(doc: &Document, k: CableId, cab: &ecad_model::Cable, label: &str) -> Result<usize, CmdError> {
    let label = label.trim();
    let named = |m: &ecad_model::Core| m.label_str().is_some_and(|l| l.trim().eq_ignore_ascii_case(label));
    let by_place = || label.parse::<usize>().ok()?.checked_sub(1).filter(|i| cab.cores.get(*i).is_some_and(|m| m.label.is_none()));
    cab.cores
        .iter()
        .position(named)
        .or_else(by_place)
        .ok_or_else(|| CmdError::refused(format!("{} has no core {}.", crate::cables::cable_title(doc, k), crate::cables::clip(label))))
}

/// Whether `key` ticks a core's purpose (`unused.<core>` or `drain.<core>`).
pub(crate) fn is_purpose_key(key: &str) -> bool {
    key.starts_with(UNUSED_PREFIX) || key.starts_with(DRAIN_PREFIX)
}

/// Whether core `label` of cable `k` is ticked **Spare**: a stored core of that label is
/// [`ecad_model::Purpose::Spare`].
pub fn is_unused(doc: &Document, k: CableId, label: &str) -> bool {
    doc.cables().get(&k).is_some_and(|c| c.cores.iter().any(|m| m.is_spare() && m.label_str() == Some(label)))
}

/// The cores of cable `k`, by label: its offer (`4G1.5`: 1, 2, 3, GNYE), then each stored core's
/// label not in it (its place `1`, `2`… when it has none). Read as stored.
pub fn core_labels(doc: &Document, k: CableId) -> Vec<String> {
    let Some(cab) = doc.cables().get(&k) else { return Vec::new() };
    let mut out: Vec<String> = offer(doc, k).map(|(o, _, _)| o).unwrap_or_default();
    for (i, m) in cab.cores.iter().enumerate().take(crate::cables::slash::MAX_CABLE_MEMBERS) {
        let l = m.label_str().map(str::trim).filter(|l| !l.is_empty()).map_or_else(|| (i + 1).to_string(), str::to_string);
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&l)) {
            out.push(l);
        }
    }
    out
}

/// The ops of `setprop unused.<core>` or `drain.<core>` on cable `k`: the core is one
/// of the cable's ([`core_labels`]), named by 1 to [`MAX_LABEL_CHARS`] characters with no control
/// characters; the value is `yes` (ticked) or `no` / null (not ticked). Ticking sets the purpose
/// of the stored core of that label to Spare (or Drain), storing the core unplaced when no line
/// carries it yet; unticking sets it back to InUse, and an unplaced core stored only for that goes.
/// Empty when nothing changes; unticking a core that has the other purpose changes nothing. A drain may name a core
/// the cable does not have yet: it is stored, unplaced, after the others, so the next wire slashed takes it.
///
/// # Errors
/// In plain words, bounded: the core is not the cable's, or the value is not yes or no.
pub(crate) fn purpose_ops(doc: &Document, k: CableId, key: &str, value: Option<&str>) -> Result<Vec<ecad_model::Op>, CmdError> {
    use ecad_model::{Core, CoreLabel, CorePosition, Op, Purpose};
    let (label, ticked, word, prefix) = match key.strip_prefix(DRAIN_PREFIX) {
        Some(l) => (l, Purpose::Drain, "Drain", DRAIN_PREFIX),
        None => (key.strip_prefix(UNUSED_PREFIX).unwrap_or_default(), Purpose::Spare, "Spare", UNUSED_PREFIX),
    };
    let tick = match value.map(str::trim) {
        None | Some("") => false,
        Some(v) => ecad_model::naming::words::flag(v).ok_or_else(|| CmdError::refused(format!("{word} is yes or no (or null to clear it).")))?,
    };
    let Ok(text) = CoreLabel::new(label).map_err(|_| ()).and_then(|t| if t.as_str() == label { Ok(t) } else { Err(()) }) else {
        return Err(CmdError::refused(format!(
            "{word} names a core of the cable: {prefix}<core>, the core 1 to {MAX_LABEL_CHARS} characters with no control characters."
        )));
    };
    let cab = doc.cables().get(&k).ok_or_else(|| CmdError::not_found("cable", "No cable with that ID."))?;
    // A core with no label is named by its place (`core_labels`): ticking it labels it so.
    let by_place = label.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|i| cab.cores.get(*i).is_some_and(|m| m.label.is_none()));
    let stored = cab.cores.iter().position(|m| m.label.as_ref() == Some(&text)).or(by_place.filter(|_| tick));
    // A drain is beyond the offer (a screened pair cable's drain is not one of its pairs): it may name a new core.
    if stored.is_none() && tick && ticked != Purpose::Drain {
        let cores = core_labels(doc, k);
        if !cores.iter().any(|c| c == label) {
            let shown: Vec<&str> = cores.iter().take(12).map(String::as_str).collect();
            let more = if cores.len() > shown.len() { ", …" } else { "" };
            let list = if cores.is_empty() { "none".to_string() } else { format!("{}{more}", shown.join(", ")) };
            return Err(CmdError::refused(format!("This cable has no core {label}; its cores are {list}.")));
        }
    }
    let purpose = if tick { ticked } else { Purpose::InUse };
    let offered = offer(doc, k).is_some_and(|(o, _, _)| o.iter().any(|x| x.eq_ignore_ascii_case(label)));
    let mut after = cab.clone();
    match stored {
        Some(i) if after.cores.get(i).is_some_and(|m| m.purpose == purpose) => return Ok(Vec::new()),
        // Unticking one purpose leaves the other as it is.
        Some(i) if !tick && after.cores.get(i).is_some_and(|m| m.purpose != ticked) => return Ok(Vec::new()),
        // An unplaced core stored only for its tick goes; an offered one stays, in use again.
        Some(i) if !tick && !offered && after.cores.get(i).is_some_and(|m| m.position == CorePosition::Unplaced) => {
            after.cores.remove(i);
        }
        Some(i) => {
            if let Some(m) = after.cores.get_mut(i) {
                m.purpose = purpose;
                m.label.get_or_insert(text);
            }
        }
        None if tick => {
            after.add_core(Core { purpose, ..Core::unplaced(Some(text)) });
        }
        None => return Ok(Vec::new()),
    }
    Ok(Op::modify_cable(k, cab, after).into_iter().collect())
}

/// A stored core on no line (neither a wire nor a loose line) and in use (not
/// marked spare). (A wire always runs between two connection points, so a core with a wire is
/// never open at an end.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCore {
    pub label: String,
}

impl OpenCore {
    /// The check's sentence: `Core 3 is open at an end: connect it, or mark it spare.`
    pub fn sentence(&self) -> crate::checks::Sentence {
        crate::checks::Sentence::new("Core {label} is open at an end: connect it, or mark it spare.").with("label", self.label.clone())
    }

    /// [`OpenCore::sentence`] in English.
    pub fn message(&self) -> String {
        self.sentence().english()
    }
}

/// The open cores of cable `k`: its stored in-use cores on no line, in core order.
/// Read as stored; bounded by the cable's member bound.
pub fn open_cores(doc: &Document, k: CableId) -> Vec<OpenCore> {
    let Some(cab) = doc.cables().get(&k) else { return Vec::new() };
    cab.cores
        .iter()
        .take(crate::cables::slash::MAX_CABLE_MEMBERS)
        .filter(|m| m.position == ecad_model::CorePosition::Unplaced && !m.is_spare())
        .filter_map(|m| m.label_str().map(|l| OpenCore { label: l.to_string() }))
        .collect()
}

/// The size cable `k` gives a core with none of its own ([`given_size`]).
pub fn size(doc: &Document, k: CableId) -> Option<String> {
    given_size(doc, doc.cables().get(&k)?).map(|s| s.to_string())
}

/// The cables that name cable type `id`, through the style-choice index.
/// A catalogue edit of the type's cores syncs none of their stored cores yet:
/// they follow when the cable's own `cores`, `type` or `cable_type` is next set.
pub fn users(doc: &Document, id: &StyleRef) -> Vec<CableId> {
    doc.style_users(CABLE_TYPE, &id.text())
        .filter_map(|o| match o {
            ecad_model::ObjectRef::Cable(k) => Some(k),
            _ => None,
        })
        .collect()
}

/// The value of field `key` that `t` sets, if it sets one.
pub fn get<'a>(t: &'a CableType, key: &str) -> Option<Value<'a>> {
    let r = &t.rating;
    match key {
        "size" => t.size.map(Value::Size),
        "material" => r.material.map(|v| Value::Choice(v.word())),
        "max_temperature" => r.max_temperature.map(|v| Value::Number(v.0)),
        "conductor_class" => r.conductor_class.map(|v| Value::Choice(v.word())),
        "rated_current" => t.rated_current.map(|v| Value::Number(v.0)),
        "rated_at" => r.rated_at.map(|v| Value::Number(v.0)),
        CORE_COLOURS => t.core_colours.as_ref().map(Value::CoreColours),
        CORE_SCHEME => t.core_scheme.map(|v| Value::Choice(v.word())),
        TYPE_CORES => t.cores.as_ref().map(Value::CoreOffer),
        TYPE_SHIELD => t.shield.map(|v| Value::Choice(v.word())),
        TYPE_ARMOURED => t.armoured.map(Value::Flag),
        TYPE_SUPPLIED => t.supplied.map(|v| Value::Choice(v.word())),
        "pack_size" => t.part.as_ref().map(|p| &p.pack_size).filter(|p| !p.is_empty()).map(Value::Packs),
        "on_bom" => t.part.as_ref().and_then(|p| p.on_bom).map(|v| Value::Flag(v != OnBom::LeftOut)),
        TYPE_OUTER_DIAMETER => t.outer_diameter.map(|v| Value::Number(v.0)),
        TYPE_RATED_VOLTAGE => t.rated_voltage.map(Value::CableVoltage),
        TYPE_SHEATH => t.sheath.as_deref().map(Value::Text),
        TYPE_APPROVAL => t.approval.as_deref().map(Value::Text),
        _ => t.part.as_ref().and_then(|p| super::part_text(p, key)).map(Value::Text),
    }
}

/// Set (`Some`) or clear (`None`) field `key` of `t` from its text, as the `style` command
/// checked it.
///
/// # Errors
/// An unknown field, or text the field does not take, in words.
pub fn set(t: &mut CableType, key: &str, value: Option<&str>) -> Result<(), CmdError> {
    let bad = |what: &str| CmdError::refused(format!("{key} takes {what}, not {:?}.", value.unwrap_or_default()));
    let number = |v: &str| v.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| bad("a number"));
    if super::PART_KEYS.contains(&key) {
        return super::set_part_text(&mut t.part, key, value);
    }
    if key == "pack_size" || key == "on_bom" {
        let mut line = t.part.take().unwrap_or_default();
        if key == "pack_size" {
            line.pack_size = super::packs_of(value)?;
        } else {
            line.on_bom = super::include_of(value)?.map(super::listed);
        }
        t.part = (!line.is_blank()).then_some(line);
        return Ok(());
    }
    let r = &mut t.rating;
    match (key, value) {
        ("size", None) => t.size = None,
        ("material", None) => r.material = None,
        ("max_temperature", None) => r.max_temperature = None,
        ("conductor_class", None) => r.conductor_class = None,
        ("rated_current", None) => t.rated_current = None,
        ("rated_at", None) => r.rated_at = None,
        (CORE_COLOURS, None) => t.core_colours = None,
        (CORE_SCHEME, None) => t.core_scheme = None,
        (TYPE_CORES, None) => t.cores = None,
        (TYPE_SHIELD, None) => t.shield = None,
        (TYPE_ARMOURED, None) => t.armoured = None,
        (TYPE_SUPPLIED, None) => t.supplied = None,
        (TYPE_OUTER_DIAMETER, None) => t.outer_diameter = None,
        (TYPE_RATED_VOLTAGE, None) => t.rated_voltage = None,
        (TYPE_SHEATH, None) => t.sheath = None,
        (TYPE_APPROVAL, None) => t.approval = None,
        ("size", Some(v)) => t.size = Some(WireSize::parse(v).ok_or_else(|| bad("a wire size"))?),
        ("material", Some(v)) => r.material = Some(Word::parse(v).ok_or_else(|| bad("cu"))?),
        ("max_temperature", Some(v)) => r.max_temperature = Some(Celsius(number(v)?)),
        ("conductor_class", Some(v)) => r.conductor_class = Some(Word::parse(v).ok_or_else(|| bad("1, 2, 5 or 6"))?),
        ("rated_current", Some(v)) => t.rated_current = Some(Amps(crate::devices::ratings::parse::current(v).ok_or_else(|| bad("a current"))?)),
        ("rated_at", Some(v)) => r.rated_at = Some(Celsius(number(v)?)),
        (CORE_COLOURS, Some(v)) => t.core_colours = Some(CoreColours::parse(v).ok_or_else(|| bad("a list of core colours"))?),
        (CORE_SCHEME, Some(v)) => t.core_scheme = Some(Word::parse(v).ok_or_else(|| bad(&<CoreScheme as Word>::WORDS.join(", ")))?),
        (TYPE_CORES, Some(v)) => {
            t.cores = Some(crate::cables::cores::parse_core_offer(v)?);
        }
        (TYPE_SHIELD, Some(v)) => t.shield = Some(Word::parse(v).ok_or_else(|| bad(&SHIELDS.join(", ")))?),
        (TYPE_ARMOURED, Some(v)) => t.armoured = Some(ecad_model::naming::words::flag(v).ok_or_else(|| bad("yes or no"))?),
        (TYPE_SUPPLIED, Some(v)) => t.supplied = Some(Word::parse(v).ok_or_else(|| bad(&<Supplied as Word>::WORDS.join(" or ")))?),
        (TYPE_OUTER_DIAMETER, Some(v)) => t.outer_diameter = Some(Mm(outer_diameter(v).ok_or_else(|| bad("1 to 200 mm"))?)),
        (TYPE_RATED_VOLTAGE, Some(v)) => t.rated_voltage = Some(CableVoltage::parse(v).ok_or_else(|| bad("a voltage such as 300/500 V or 600 V"))?),
        (TYPE_SHEATH, Some(v)) => t.sheath = Some(ecad_model::naming::text::Text::new(v).map_err(|_| bad("up to 64 characters"))?),
        (TYPE_APPROVAL, Some(v)) => t.approval = Some(ecad_model::naming::text::Text::new(v).map_err(|_| bad("up to 64 characters"))?),
        _ => return Err(CmdError::refused(format!("Cable types have no field {key:?}."))),
    }
    Ok(())
}

// ---------------------------------------------------------------- core colour schemes

/// The built-in core colour schemes' data.
pub(crate) const SCHEMES: &str = include_str!("../../defaults/core_schemes.toml");

/// One scheme's data (see the file's own description).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SchemeData {
    #[serde(default)]
    pub with_earth: BTreeMap<String, Vec<Colours>>,
    #[serde(default)]
    pub without_earth: BTreeMap<String, Vec<Colours>>,
    #[serde(default)]
    pub sequence: Vec<Colours>,
    #[serde(default)]
    pub core: Option<Colours>,
    #[serde(default)]
    pub earth: Option<Colours>,
    #[serde(default)]
    pub then: Option<CoreScheme>,
}

/// Read the built-in schemes.
///
/// # Errors
/// [`set`] on a record body of this catalogue.
fn set_body(b: &mut ecad_model::objects::styles::StyleBody, key: &str, value: Option<&str>) -> Result<(), ecad_model::registry::styles::Refused> {
    match b {
        ecad_model::objects::styles::StyleBody::Cable(x) => set(x, key, value).map_err(|e| ecad_model::registry::styles::Refused(e.to_string())),
        other => Err(crate::styles::wrong_body(other, CATALOGUE.one)),
    }
}

#[cfg(test)]
const SCHEMES_FILE: &str = "core_schemes.toml";

/// The data's first problem (`core_schemes.toml`'s key, value or syntax).
pub(crate) fn read_schemes(text: &str) -> Result<BTreeMap<CoreScheme, SchemeData>, toml::de::Error> {
    toml::from_str(text)
}

fn schemes() -> &'static BTreeMap<CoreScheme, SchemeData> {
    static READ: OnceLock<BTreeMap<CoreScheme, SchemeData>> = OnceLock::new();
    // A damaged built-in file gives no scheme colours; `core_schemes_data_reads` keeps it from
    // shipping.
    READ.get_or_init(|| read_schemes(SCHEMES).unwrap_or_default())
}

/// The colours scheme `scheme` gives a cable of `n` cores, with an earth core (`G`) or without
/// (`X`); `None` when the scheme (and the ones it hands on to) does not cover `n`.
pub(crate) fn scheme_colours(scheme: CoreScheme, n: usize, earth: bool) -> Option<Vec<Colours>> {
    scheme_colours_in(schemes(), scheme, n, earth, 0)
}

fn scheme_colours_in(all: &BTreeMap<CoreScheme, SchemeData>, scheme: CoreScheme, n: usize, earth: bool, depth: usize) -> Option<Vec<Colours>> {
    let d = all.get(&scheme)?;
    let then = || d.then.filter(|_| depth < <CoreScheme as Word>::ALL.len()).and_then(|t| scheme_colours_in(all, t, n, earth, depth + 1));
    let table = if earth { &d.with_earth } else { &d.without_earth };
    if let Some(v) = table.get(&n.to_string()) {
        return (v.len() == n).then(|| v.clone());
    }
    let body = if earth { n.checked_sub(1)? } else { n };
    let mut out: Vec<Colours> = if let Some(core) = &d.core {
        vec![core.clone(); body]
    } else if !d.sequence.is_empty() && body <= d.sequence.len() {
        d.sequence.iter().take(body).cloned().collect()
    } else {
        return then();
    };
    if earth {
        match &d.earth {
            Some(e) => out.push(e.clone()),
            None => return then(),
        }
    }
    Some(out)
}

/// Whether a core offer's text has an earth core: `4G`, `4G1.5` (`X`, or a list of labels, has
/// none).
pub(crate) fn offer_has_earth(text: &str) -> bool {
    text.trim().trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(['G', 'g'])
}

#[cfg(test)]
mod scheme_tests {
    use super::*;

    fn codes(v: Option<Vec<Colours>>) -> Vec<String> {
        v.unwrap_or_default().iter().map(ToString::to_string).collect()
    }

    /// The schemes read as typed data, every scheme has data, and a misspelt key
    /// or a colour in another form is refused.
    #[test]
    fn core_schemes_data_reads() {
        let all = read_schemes(SCHEMES).unwrap();
        for s in <CoreScheme as Word>::ALL {
            assert!(all.contains_key(s), "{} has no data in {SCHEMES_FILE}", s.word());
        }
        for (s, d) in &all {
            for (n, v) in d.with_earth.iter().chain(&d.without_earth) {
                assert_eq!(n.parse::<usize>().ok(), Some(v.len()), "{}: {n} cores", s.word());
            }
        }
        assert!(read_schemes("[numbered]\ncolour = \"BK\"\n").is_err());
        assert!(read_schemes("[numbered]\ncore = \"GNYE\"\n").is_err());
        assert!(read_schemes("[rainbow]\ncore = \"BK\"\n").is_err());
    }

    #[test]
    fn a_scheme_gives_colours_by_core_count() {
        assert_eq!(codes(scheme_colours(CoreScheme::Harmonised, 5, true)), ["BN", "BK", "GY", "BU", "GN/YE"]);
        assert_eq!(codes(scheme_colours(CoreScheme::Harmonised, 3, false)), ["BN", "BK", "GY"]);
        // Six cores and up: numbered black cores and the earth.
        assert_eq!(codes(scheme_colours(CoreScheme::Harmonised, 7, true)), ["BK", "BK", "BK", "BK", "BK", "BK", "GN/YE"]);
        assert_eq!(codes(scheme_colours(CoreScheme::Din47100, 4, false)), ["WH", "BN", "GN", "YE"]);
        assert_eq!(codes(scheme_colours(CoreScheme::IceaK2, 3, true)), ["BK", "RD", "GN/YE"]);
        assert_eq!(scheme_colours(CoreScheme::Din47100, 61, false).map(|v| v.len()), Some(61));
        assert!(offer_has_earth("4G1.5") && offer_has_earth("3g") && !offer_has_earth("4X") && !offer_has_earth("BN,BK"));
    }
}
