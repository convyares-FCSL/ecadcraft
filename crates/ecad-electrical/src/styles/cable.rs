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
use ecad_model::{Document, StyleRef, Word};
use serde::Deserialize;

use crate::CmdError;
use crate::styles::rating_fields as fields;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Catalogue, Field};
use ecad_model::registry::{Kind, Value};

pub use crate::cables::type_cores::{
    OpenCore, core_colours, core_labels, core_size, has_own_size, is_unused, of, offer, offer_of, offer_value, open_cores, size, users,
};
pub(crate) use crate::cables::type_cores::{
    colour_op, core_area, core_at, core_sizes, given_size, group_op, has_own_sizes, keep_under_a_list, own_core_size, place_core, purpose_ops,
    size_of_core_on, sizes_differ, sync_offered_cores, with_sizes,
};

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

/// The core offer cable type `id` holds in its `cores` field.
pub fn type_offer(doc: &Document, id: &StyleRef) -> Option<CoreOffer> {
    match ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, TYPE_CORES, None)?.value {
        Value::CoreOffer(o) => Some(o.clone()),
        _ => None,
    }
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

/// Whether `key` ticks a core's purpose (`unused.<core>` or `drain.<core>`).
pub(crate) fn is_purpose_key(key: &str) -> bool {
    key.starts_with(UNUSED_PREFIX) || key.starts_with(DRAIN_PREFIX)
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
