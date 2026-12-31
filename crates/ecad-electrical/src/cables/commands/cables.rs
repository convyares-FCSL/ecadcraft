//! The rules of cable manager: `cablenew` and `cableedit` (every value
//! checked first; any refusal writes nothing), `cableremove` (refused for a drawn cable), and the
//! assign rule a slash onto a cable not drawn follows. The three commands are generic, one definition each
//! ([`Cablenew`], [`Cableedit`], [`Cableremove`]) with typed params and replies
//! ([`crate::commands::run`]).
//!
//! # Semantics
//! - Every refusal is a [`CmdError`] whose words are fixed, every echoed value clipped
//!   ([`clip`]) and the whole cut at [`MAX_WORDS`] characters.
//! - Every key read or written is named by [`CableField::key`].
//!
//! Excludes: the pickers and the UI (the Cables tab).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::naming::words::Word;
use ecad_model::objects::styles::cable::CoreOffer;
use ecad_model::{CableId, Document, IdAllocator, Ledger, ObjectRef, Op, PageId, Properties, StyleRef};

use crate::cables::typed_sizes::Typed;
use crate::cables::{CableField, MAX_LENGTH, MAX_TEXT, MAX_WORDS, MIN_LENGTH, Side, clip, drawn_pages, is_drawn, length_of, plan_words, planned};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{TextOrNumber, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::tags::TagHigh;
use crate::error::CmdError;
use crate::locations::designations::{self, Aspect};
use crate::styles::{self, cable};
use ecad_model::objects::styles::cable::{Shield, Supplied};

/// Why a value is refused.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BadReason {
    Empty,
    TooLong(usize),
    NotANumber,
    OutOfRange { min: f64, max: f64 },
    UnknownEntry,
    BadOffer(String),
    NotAWord,
}

/// A refusal in `words`, cut at [`MAX_WORDS`] characters.
fn said(words: String) -> CmdError {
    if words.chars().nth(MAX_WORDS).is_some() {
        let cut: String = words.chars().take(MAX_WORDS).collect();
        CmdError::refused(format!("{cut}\u{2026}"))
    } else {
        CmdError::refused(words)
    }
}

/// `a, b and c`.
pub fn and_list(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `m` with each quoted value (between backticks) clipped.
fn clip_quoted(m: &str) -> String {
    let mut out = String::new();
    for (i, part) in m.split('`').enumerate() {
        if i > 0 {
            out.push('`');
        }
        if i % 2 == 1 { out.push_str(&clip(part)) } else { out.push_str(part) }
    }
    out
}

/// The refusal of `value` for `field`.
pub(crate) fn bad_value(field: CableField, value: &str, reason: &BadReason) -> CmdError {
    let shown = clip(value);
    said(match (field, reason) {
        (CableField::Length, _) => format!("Length must be a number of metres from {MIN_LENGTH} to {MAX_LENGTH}."),
        (CableField::Cores | CableField::Tag, BadReason::BadOffer(why)) => {
            format!("{}: {}", field.label(), clip_quoted(&why.replace(value, &shown)))
        }
        (CableField::Tag, BadReason::Empty) => "A cable always has a tag. Type a new tag (such as -W05) instead of clearing it.".to_string(),
        (_, BadReason::NotAWord) if ecad_model::naming::text::has_hidden(value) => {
            format!("{} holds a control or invisible character; type it again without one.", field.label())
        }
        (CableField::CableType, BadReason::UnknownEntry) => format!("No cable type {shown:?} in this project's standards."),
        (CableField::Shield, _) => "Shield is none, overall, pairs or overall+pairs.".to_string(),
        (_, BadReason::TooLong(n)) => format!("{} is at most {n} characters.", field.label()),
        (_, BadReason::Empty) => format!("{} needs a value, or null to clear it.", field.label()),
        (CableField::Gland(_), _) => {
            format!("No gland type {shown:?}: pick one of the project's gland types, or none for an end without a gland.")
        }
        (CableField::PackSize, _) => crate::reports::bom::pack_words(),
        (CableField::Datasheet | CableField::Link, _) => match ecad_model::naming::web::WebAddress::new(value) {
            Err(why) => format!("{} is refused: {why}.", field.label()),
            Ok(_) => format!("{} is refused.", field.label()),
        },
        (CableField::Supplied, _) => "Supplied is reel or premade.".to_string(),
        (CableField::OnBom, _) => format!("{} is yes or no.", field.label()),
        (CableField::ShieldInside(_), _) => "Shield connected inside is yes or no.".to_string(),
        (CableField::ShieldEarthed(_), _) => {
            format!("{shown:?} is not what is earthed at a cable's end: give none, overall, pairs or overall+pairs.")
        }
        (_, BadReason::UnknownEntry) => format!("{}: no entry {shown:?}.", field.label()),
        (_, _) => format!("{}: {shown:?} is not a value ECAD reads.", field.label()),
    })
}

/// "No cable "-W9"." for the cable `t` does not name.
fn no_cable(t: &str) -> CmdError {
    said(format!("No cable {:?}.", clip(t)))
}

/// A cable end's plan and gland as given: absent (`None`), null (`Some(None)`) or text.
#[derive(Debug, Clone, Default)]
pub struct EndInput {
    pub location: Option<Option<String>>,
    pub function: Option<Option<String>>,
    pub gland: Option<Option<String>>,
    pub shield_inside: Option<Option<String>>,
    pub shield_earthed: Option<Option<String>>,
}

/// The fields `cablenew` takes and `cableedit`'s `set` changes, as given: absent (`None`), null
/// (`Some(None)`, clears in `cableedit`) or the text written (a number as JSON writes it).
#[derive(Debug, Clone, Default)]
pub struct CableInput {
    pub tag: Option<Option<String>>,
    pub cable_type: Option<Option<String>>,
    pub cores: Option<Option<String>>,
    pub length: Option<Option<String>>,
    pub shield: Option<Option<String>>,
    pub manufacturer: Option<Option<String>>,
    pub manufacturer_part_no: Option<Option<String>>,
    pub supplier: Option<Option<String>>,
    pub supplier_part_no: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub datasheet: Option<Option<String>>,
    pub link: Option<Option<String>>,
    pub pack_size: Option<Option<String>>,
    pub supplied: Option<Option<String>>,
    pub on_bom: Option<Option<String>>,
    pub from: Option<EndInput>,
    pub to: Option<EndInput>,
}

impl CableInput {
    /// The plan and gland of end `side`.
    pub fn end_mut(&mut self, side: Side) -> &mut EndInput {
        match side {
            Side::From => self.from.get_or_insert_default(),
            Side::To => self.to.get_or_insert_default(),
        }
    }

    /// The slot of a part field, a gland or the length (`setprop` on a cable gives one of these).
    pub fn slot(&mut self, f: CableField) -> &mut Option<Option<String>> {
        match f {
            CableField::Manufacturer => &mut self.manufacturer,
            CableField::ManufacturerPartNo => &mut self.manufacturer_part_no,
            CableField::Supplier => &mut self.supplier,
            CableField::SupplierPartNo => &mut self.supplier_part_no,
            CableField::Datasheet => &mut self.datasheet,
            CableField::Link => &mut self.link,
            CableField::PackSize => &mut self.pack_size,
            CableField::Supplied => &mut self.supplied,
            CableField::OnBom => &mut self.on_bom,
            CableField::Gland(side) => &mut self.end_mut(side).gland,
            CableField::ShieldInside(side) => &mut self.end_mut(side).shield_inside,
            CableField::ShieldEarthed(side) => &mut self.end_mut(side).shield_earthed,
            _ => &mut self.length,
        }
    }

    /// Every given field with its value (`None`: null), in [`CableField::ALL`] order.
    fn entries(&self) -> Vec<(CableField, Option<&str>)> {
        let mut v: Vec<(CableField, Option<&str>)> = Vec::new();
        fn push<'a>(v: &mut Vec<(CableField, Option<&'a str>)>, f: CableField, x: &'a Option<Option<String>>) {
            if let Some(x) = x {
                v.push((f, x.as_deref()));
            }
        }
        push(&mut v, CableField::Tag, &self.tag);
        push(&mut v, CableField::CableType, &self.cable_type);
        push(&mut v, CableField::Cores, &self.cores);
        push(&mut v, CableField::Shield, &self.shield);
        push(&mut v, CableField::Manufacturer, &self.manufacturer);
        push(&mut v, CableField::ManufacturerPartNo, &self.manufacturer_part_no);
        push(&mut v, CableField::Supplier, &self.supplier);
        push(&mut v, CableField::SupplierPartNo, &self.supplier_part_no);
        push(&mut v, CableField::Description, &self.description);
        push(&mut v, CableField::Datasheet, &self.datasheet);
        push(&mut v, CableField::Link, &self.link);
        push(&mut v, CableField::PackSize, &self.pack_size);
        push(&mut v, CableField::Supplied, &self.supplied);
        push(&mut v, CableField::OnBom, &self.on_bom);
        push(&mut v, CableField::Length, &self.length);
        for (side, end) in [(Side::From, &self.from), (Side::To, &self.to)] {
            if let Some(e) = end {
                push(&mut v, CableField::EndFunction(side), &e.function);
                push(&mut v, CableField::EndLocation(side), &e.location);
                push(&mut v, CableField::Gland(side), &e.gland);
                push(&mut v, CableField::ShieldInside(side), &e.shield_inside);
                push(&mut v, CableField::ShieldEarthed(side), &e.shield_earthed);
            }
        }
        v
    }
}

/// A value as stored text: `None` for null or blank.
///
/// # Errors
/// A control or invisible character.
fn as_text(field: CableField, v: Option<&str>) -> Result<Option<String>, CmdError> {
    match v {
        None => Ok(None),
        Some(s) if s.trim().is_empty() => Ok(None),
        // No control or invisible character in any value (a planned tag, a manufacturer…).
        Some(s) if ecad_model::naming::text::has_hidden(s) => Err(bad_value(field, s, &BadReason::NotAWord)),
        Some(s) => Ok(Some(s.trim().to_string())),
    }
}

/// Check one value and give the text stored (`None` clears). A planned tag not in the project's
/// list adds its entry through `pending`.
fn checked(
    doc: &Document, ids: &mut IdAllocator, pending: &mut designations::Pending, field: CableField, v: Option<&str>, ops: &mut Vec<Op>,
) -> Result<Option<String>, CmdError> {
    let Some(t) = as_text(field, v)? else { return Ok(None) };
    let bad = |reason: BadReason| bad_value(field, &t, &reason);
    match field {
        CableField::Tag => Ok(Some(t)),
        CableField::Length => match length_of(&t) {
            Some(_) => Ok(Some(t)),
            None if t.trim().trim_end_matches('m').trim().parse::<f64>().is_ok() => {
                Err(bad(BadReason::OutOfRange { min: MIN_LENGTH, max: MAX_LENGTH }))
            }
            None => Err(bad(BadReason::NotANumber)),
        },
        CableField::Gland(_) if styles::custom::is_word(&t) => {
            Ok(Some(styles::custom::make(ids, ecad_model::objects::styles::StyleBody::Gland(Default::default()), ops).text()))
        }
        CableField::Gland(_) => gland_named(doc, &t).map(|g| g.text()).ok_or_else(|| bad(BadReason::UnknownEntry)),
        CableField::ShieldInside(_) => {
            let on = ecad_model::naming::words::flag(&t).ok_or_else(|| bad(BadReason::NotAWord))?;
            Ok(on.then(|| ecad_model::naming::words::flag_word(true).to_string()))
        }
        CableField::Datasheet | CableField::Link => {
            let a = crate::reports::commands::parts::web_address(&field.label(), Some(&t))?;
            Ok(a.map(|a| a.to_string()))
        }
        CableField::PackSize => {
            let p = ecad_model::objects::bom::PackSizes::parse(&t).ok_or_else(|| bad(BadReason::NotANumber))?;
            Ok((!p.is_empty()).then(|| p.to_string()))
        }
        CableField::Supplied => {
            let s = <Supplied as Word>::parse(&t).ok_or_else(|| bad(BadReason::NotAWord))?;
            Ok(Some(s.word().to_string()))
        }
        CableField::OnBom => {
            let on = ecad_model::naming::words::flag(&t).ok_or_else(|| bad(BadReason::NotAWord))?;
            Ok(Some(ecad_model::naming::words::flag_word(on).to_string()))
        }
        CableField::Shield | CableField::ShieldEarthed(_) => {
            <Shield as Word>::parse(&t).map(|s| Some(s.word().to_string())).ok_or_else(|| bad(BadReason::NotAWord))
        }
        CableField::Manufacturer | CableField::ManufacturerPartNo | CableField::Supplier | CableField::SupplierPartNo | CableField::Description => {
            if t.chars().count() > MAX_TEXT {
                return Err(bad(BadReason::TooLong(MAX_TEXT)));
            }
            if ecad_model::naming::text::has_hidden(&t) {
                return Err(bad(BadReason::NotAWord));
            }
            Ok(Some(t))
        }
        CableField::Cores => crate::cables::cores::parse_cable_cores(&t)
            .map(|(o, _)| Some(crate::cables::cores::offer_record(&o)))
            .map_err(|e| bad(BadReason::BadOffer(e.to_string()))),
        CableField::CableType if styles::custom::is_word(&t) => {
            Ok(Some(styles::custom::make(ids, ecad_model::objects::styles::StyleBody::Cable(Default::default()), ops).text()))
        }
        CableField::CableType => match styles::cable::named(doc, &t) {
            Ok(id) => Ok(Some(id.text())),
            // A name that is no cable type makes one, its cores and size read from the name.
            Err(_) => new_cable_type(doc, ids, &t, ops).map(|id| Some(id.text())).map_err(|_| bad(BadReason::UnknownEntry)),
        },
        CableField::EndLocation(_) => pending.store(doc, ids, Aspect::Location, &t, ops).map(Some).map_err(|_| bad(BadReason::UnknownEntry)),
        CableField::EndFunction(_) => pending.store(doc, ids, Aspect::Function, &t, ops).map(Some).map_err(|_| bad(BadReason::UnknownEntry)),
    }
}

/// The values typed for cable `k` where `field` picks a type, when it has its own (**Custom**).
fn own_values(doc: &Document, k: CableId, field: CableField) -> Option<StyleRef> {
    match field {
        CableField::CableType => styles::custom::On::Cable(k).values(doc),
        CableField::Gland(side) => styles::custom::On::Gland(k, side).values(doc),
        _ => None,
    }
}

/// The sizes typed with the cores in `fields`, which go on the cores once they are named.
fn typed_sizes(fields: &CableInput) -> Option<Typed> {
    crate::cables::cores::parse_cable_cores(fields.cores.as_ref()?.as_deref()?).ok()?.1
}

/// The gland `text` names for a cable's end: a gland type by ID or name, or [`NO_GLAND`].
///
/// [`NO_GLAND`]: ecad_model::document::doc::cable::NO_GLAND
fn gland_named(doc: &Document, text: &str) -> Option<ecad_model::document::doc::cable::EndGland> {
    use ecad_model::document::doc::cable::{EndGland, NO_GLAND};
    if text.trim().eq_ignore_ascii_case(NO_GLAND) {
        return Some(EndGland::None);
    }
    styles::find(doc, &styles::gland::CATALOGUE, text).ok().map(EndGland::Type)
}

/// `doc` with the styles `ops` make, when they make any (a cable type typed by name): what follows in the same
/// edit reads them.
fn with_new_styles(doc: &Document, ops: &[Op]) -> Option<Document> {
    let styles: Vec<&Op> = ops.iter().filter(|o| matches!(o, Op::SetStyle { .. })).collect();
    if styles.is_empty() {
        return None;
    }
    let mut d = doc.clone();
    for o in styles {
        o.apply(&mut d).ok()?;
    }
    Some(d)
}
/// The ops making a project cable type called `name` (`H07RN-F 4G1.5`), with the cores and size its name
/// writes (`4G1.5`), pushed on `ops`; its reference.
///
/// # Errors
/// A name a style cannot take.
fn new_cable_type(doc: &Document, ids: &mut IdAllocator, name: &str, ops: &mut Vec<Op>) -> Result<StyleRef, CmdError> {
    use crate::styles::commands::styles::{StyleEdit, plan_style};
    let plan = plan_style(doc, ids, &cable::CATALOGUE, StyleEdit { new: true, name: Some(name.to_string()), ..StyleEdit::default() })?;
    ops.extend(plan.ops);
    Ok(plan.id)
}
/// What tells cable `k` from another of its tag: the devices at its two ends.
fn ends_words(doc: &Document, k: CableId) -> String {
    let ends = crate::cables::ends::ends(doc, k);
    let at = |side| {
        let mut tags: Vec<String> = ends.devices(side).map(|d| crate::devices::tags::tag_words(doc, d)).collect();
        tags.sort();
        if tags.is_empty() { "nothing".to_string() } else { crate::wires::words::first_words(&tags, 2) }
    };
    format!("{} to {}", at(crate::cables::Side::From), at(crate::cables::Side::To))
}

/// The cable `text` names: an ID or a tag, through the tag index.
///
/// # Errors
/// No such cable ("No cable "-W9"."), or a tag two cables have, with both named.
pub fn cable_named(doc: &Document, text: &str) -> Result<CableId, CmdError> {
    let t = text.trim();
    if let Some(k) = CableId::parse(t).filter(|k| doc.cables().contains_key(k)) {
        return Ok(k);
    }
    match crate::references::cables::cables_tagged(doc, t).as_slice() {
        [one] => Ok(*one),
        [] => Err(no_cable(&t.chars().take(32).collect::<String>())),
        many => {
            let choices = many.iter().map(|k| (ends_words(doc, *k), k.hex()));
            Err(crate::commands::names::choose(&format!("{} cables are tagged {}", many.len(), clip(t)), choices))
        }
    }
}

/// Whether core `m` is on a line: a stored unplaced core is offered, not in use.
fn placed(m: &ecad_model::Core) -> bool {
    m.position != ecad_model::CorePosition::Unplaced
}

/// The cores cable `k`'s members use, by label (their matched or stored labels, else their place).
fn cores_in_use(doc: &Document, k: CableId) -> Vec<String> {
    let Some(cab) = doc.cables().get(&k) else { return Vec::new() };
    cab.cores.iter().enumerate().filter(|(_, m)| placed(m)).map(|(i, m)| m.label_str().map_or_else(|| (i + 1).to_string(), str::to_string)).collect()
}

/// A new offer (from `next`, the cable as it would be written) must hold every core cable
/// `k`'s members use.
fn check_offer(doc: &Document, k: CableId, next: &ecad_model::Cable) -> Result<(), CmdError> {
    let Some(cab) = doc.cables().get(&k) else { return Ok(()) };
    if !cab.cores.iter().any(placed) {
        return Ok(());
    }
    let Some((offer, _, text)) = cable::offer_of(doc, next) else { return Ok(()) };
    // Counted as the offer's write would leave the cores (unlabelled ones take free labels).
    let mut synced = next.clone();
    cable::sync_offered_cores(doc, cab, &mut synced);
    let count = crate::cables::cores::count_cores(Some((offer.clone(), crate::cables::cores::OfferSource::Cores, text.clone())), &synced.cores);
    if count.over.is_empty() {
        return Ok(());
    }
    let tag = crate::cables::cable_title(doc, k);
    let in_use = cores_in_use(doc, k);
    let n = offer.len();
    // Enough cores, but labels the offer does not name: say which, and how to go on.
    if in_use.len() <= n {
        let named = |l: &String| offer.iter().any(|o| o.eq_ignore_ascii_case(l));
        let unnamed: Vec<String> = in_use.iter().filter(|l| !named(l)).cloned().collect();
        return Err(said(format!(
            "{tag} has wires on cores {}; {text} names its cores {} and does not name {}. Label those cores as {text} names them (Core labels), or give the cores by name ({}).",
            and_list(&in_use),
            and_list(&offer),
            and_list(&unnamed),
            in_use.join(", ")
        )));
    }
    Err(said(format!(
        "{tag} has wires on cores {}; {text} has {n} core{}. Remove wires on their page first, or choose a type with at least {} cores.",
        and_list(&in_use),
        if n == 1 { "" } else { "s" },
        in_use.len()
    )))
}

/// The refusal when another device or cable holds `typed`.
pub(crate) fn refuse_taken(doc: &Document, typed: &str, except: Option<CableId>) -> Result<(), CmdError> {
    let Ok(ecad_model::naming::tag::Entry::Tag(given)) = ecad_model::naming::tag::enter(typed, crate::defaults::print::tag_style(doc)) else {
        return Ok(());
    };
    if given.state.is_provisional() {
        return Ok(());
    }
    let t = given.shown();
    match crate::devices::tags::variable_holder(doc, &given.key(), except.map(ObjectRef::Cable)) {
        Some(h) => {
            let by = match h {
                crate::devices::tags::Holder::Device(c) => {
                    format!("{} (device)", crate::devices::tags::tag_shown_of(doc, c).unwrap_or_else(|| "?".into()))
                }
                crate::devices::tags::Holder::Cable(k) => format!("{} (cable)", crate::cables::cable_title(doc, k)),
            };
            Err(said(format!("{} is already the tag of {}. Choose another tag.", clip(&t), clip(&by))))
        }
        None => Ok(()),
    }
}

/// `cable` with the shield, the core offer, the cable type, and its planned ends moved from its properties (where the checked inputs
/// put them) to their fields: a field is cleared when the properties hold none.
/// The tag's `state` is given, never read off the text.
fn take_fields(mut cable: ecad_model::Cable, state: ecad_model::naming::tag::TagState) -> ecad_model::Cable {
    cable.shield = cable.properties.remove(CableField::Shield.key()).and_then(|w| <Shield as Word>::parse(&w));
    cable.supplied = cable.properties.remove(CableField::Supplied.key()).and_then(|w| <Supplied as Word>::parse(&w));
    cable.cable_type = cable.properties.remove(CableField::CableType.key()).and_then(|v| StyleRef::parse(&v));
    cable.offer = cable.properties.remove(CableField::Cores.key()).and_then(|v| crate::cables::cores::parse_core_offer(&v).ok());
    // The tag, its state and the description, likewise.
    let tag = cable.properties.remove(CableField::Tag.key());
    cable.tag = ecad_model::naming::tag::TagSlot::of_text(tag.as_deref().map(str::trim), state);
    cable.description = cable
        .properties
        .remove(CableField::Description.key())
        .and_then(|d| Some(d.trim().to_string()).filter(|d| !d.is_empty()))
        .and_then(|d| ecad_model::objects::devices::Description::new(&d).ok());
    // The planned ends: their fields (the inputs are checked before).
    let ports = [cable.ends.from.port.take(), cable.ends.to.port.take()];
    cable.ends = Box::default();
    [cable.ends.from.port, cable.ends.to.port] = ports;
    let moved: Vec<(String, String)> =
        cable.properties.iter().filter(|(k, _)| k.starts_with("gland.") || k.starts_with("end.")).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in moved {
        cable.properties.remove(&k);
        let _ = cable.set_value(&k, Some(&v));
    }
    cable
}

/// Moves cable `cable`'s part and run length out of the scratch properties into their fields. Each half of a part
/// may be blank (completeness is a Check); the part's other fields (description, pack) stay as they were in
/// `before`; its ordered quantity, in metres, follows the run length until a quantity of its own is typed (a drum).
///
/// # Errors
/// A company or tag that is too long or holds a hidden character: nothing is written.
fn take_part(cable: &mut ecad_model::Cable, before: &ecad_model::Cable) -> Result<(), CmdError> {
    use crate::reports::commands::parts::web_address;
    use ecad_model::objects::devices::{MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, PartText, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY};
    use ecad_model::objects::loose_part::{ItemUnit, Qty};
    use ecad_model::objects::parts::{DATASHEET, LINK, PartLine};
    let mut take = |k: &str| cable.properties.remove(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let (manufacturer, number, supplier, article) =
        (take(MANUFACTURER_KEY), take(MANUFACTURER_PART_NO_KEY), take(SUPPLIER_KEY), take(SUPPLIER_PART_NO_KEY));
    let (datasheet, link) = (take(CableField::Datasheet.key()), take(CableField::Link.key()));
    let length = take(CableField::Length.key());
    let (pack_size, on_bom) = (take(CableField::PackSize.key()), take(CableField::OnBom.key()));
    cable.length = length.as_deref().and_then(length_of).map(|m| Qty((m * 1000.0).round() as u64));
    let text = |v: Option<String>| -> Result<Option<PartText>, CmdError> {
        v.map(|v| PartText::new(&v).map_err(|e| said(format!("A cable's part text is refused ({e}): one line of at most 64 characters."))))
            .transpose()
    };
    let old = before.part.as_deref();
    let mut line = old.cloned().unwrap_or_else(|| PartLine { unit: Some(ItemUnit::Metres), ..PartLine::default() });
    line.manufacturer = text(manufacturer)?;
    line.manufacturer_part_no = text(number)?;
    line.supplier = text(supplier)?;
    line.supplier_part_no = text(article)?;
    line.datasheet = web_address(DATASHEET, datasheet.as_deref())?;
    line.link = web_address(LINK, link.as_deref())?;
    line.pack_size = pack_size.and_then(|v| ecad_model::objects::bom::PackSizes::parse(&v)).unwrap_or_default();
    line.on_bom = on_bom.and_then(|v| ecad_model::naming::words::flag(&v)).map(crate::styles::listed);
    // The ordered length follows the run until one is typed.
    let followed = old.is_none_or(|o| o.qty == before.length);
    if followed {
        line.qty = cable.length;
    }
    let bought = line.is_bought() || line.description.is_some() || line.datasheet.is_some() || line.link.is_some();
    cable.part = (bought || !line.pack_size.is_empty() || line.on_bom.is_some()).then(|| Box::new(line));
    Ok(())
}

/// The part fields of `cab` as scratch properties, for an edit to change them ([`take_part`] reads them back).
fn put_part(after: &mut ecad_model::Properties, cab: &ecad_model::Cable) {
    use ecad_model::objects::devices::{DATASHEET_KEY, LINK_KEY, MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY};
    for k in [MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY, DATASHEET_KEY, LINK_KEY] {
        if let Some(v) = cab.get(k) {
            after.insert(k.to_string(), v.to_string());
        }
    }
    for (f, v) in cab.part.as_deref().into_iter().flat_map(|p| [CableField::PackSize, CableField::OnBom].map(|f| (f, crate::cables::bom_text(p, f))))
    {
        after.extend(v.map(|v| (f.key().to_string(), v)));
    }
    if let Some(l) = cab.length {
        after.insert(CableField::Length.key().to_string(), l.to_string());
    }
}

/// A planned `cablenew`.
#[derive(Debug, Clone)]
pub struct NewCable {
    pub id: CableId,
    /// Its tag as drawn.
    pub tag: String,
    /// The `CreateCable` (after the project list entries a new planned tag adds).
    pub ops: Vec<Op>,
    /// The words of the entries added, if any.
    pub added: Option<String>,
}

/// `cablenew`: a cable not drawn, the next free -W unless `tag`.
///
/// # Errors
/// A bad value or a taken tag; nothing is written.
pub fn plan_new(ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, fields: &CableInput) -> Result<NewCable, CmdError> {
    let doc = ledger.document();
    let mut ops = Vec::new();
    let mut pending = designations::Pending::default();
    let mut props = Properties::new();
    let typed_tag = match &fields.tag {
        Some(v) => as_text(CableField::Tag, v.as_deref())?,
        None => None,
    };
    for (field, v) in fields.entries() {
        if field == CableField::Tag {
            continue;
        }
        if let Some(t) = checked(doc, ids, &mut pending, field, v, &mut ops)? {
            props.insert(field.key().to_string(), t);
        }
    }
    // A cable type made here is read from a copy holding it.
    let scratch = with_new_styles(doc, &ops);
    let doc = scratch.as_ref().unwrap_or(doc);
    if let Some(t) = typed_tag.as_deref() {
        refuse_taken(doc, t, None)?;
    }
    let tag = crate::devices::tags::new_cable_tag(ledger, high, typed_tag.as_deref())?;
    props.insert(CableField::Tag.key().to_string(), tag.text.clone());
    let id: CableId = ids.fresh();
    let mut cable = take_fields(ecad_model::Cable { properties: props, ..ecad_model::Cable::default() }, tag.state);
    take_part(&mut cable, &ecad_model::Cable::default())?;
    let tag = tag.shown();
    crate::styles::cable::sync_offered_cores(doc, &ecad_model::Cable::default(), &mut cable);
    if let Some(sizes) = typed_sizes(fields) {
        ops.extend(sizes.give(doc, &ecad_model::Cable::default(), &mut cable));
    }
    ops.push(Op::CreateCable { id, cable });
    Ok(NewCable { id, tag, ops, added: pending.words() })
}

/// The ops of `cableedit` on `doc`: every value checked first; any refusal writes nothing.
/// Returns the ops, the fields given, and the words of project list entries added.
///
/// # Errors
/// A bad value, a taken tag, or cores in use.
pub(crate) fn edit_ops(
    doc: &Document, ids: &mut IdAllocator, tag_high: &mut TagHigh, k: CableId, set: &CableInput, swap_ends: bool,
) -> Result<(Vec<Op>, Vec<CableField>, Option<String>), CmdError> {
    let cab = doc.cables().get(&k).ok_or_else(|| no_cable(&k.hex()))?;
    let mut ops = Vec::new();
    let mut pending = designations::Pending::default();
    let mut after = cab.properties.clone();
    put_part(&mut after, cab);
    // The typed fields are read back from the properties at the end (`take_fields`, `take_part`).
    after.extend(cab.cable_type.as_ref().map(|t| (CableField::CableType.key().to_string(), t.text())));
    after.extend(cab.supplied.map(|s| (CableField::Supplied.key().to_string(), s.word().to_string())));
    after.extend(cab.shield.map(|s| (CableField::Shield.key().to_string(), s.word().to_string())));
    after.extend(cab.offer.as_ref().map(|o| (CableField::Cores.key().to_string(), crate::cables::cores::offer_record(o))));
    after.extend(cab.tag().map(|t| (CableField::Tag.key().to_string(), t.to_string())));
    after.extend(cab.description().map(|d| (CableField::Description.key().to_string(), d.to_string())));
    // Its planned ends, likewise.
    for side in [Side::From, Side::To] {
        for f in [
            CableField::EndLocation(side),
            CableField::EndFunction(side),
            CableField::Gland(side),
            CableField::ShieldInside(side),
            CableField::ShieldEarthed(side),
        ] {
            after.extend(cab.value(f.key()).map(|v| (f.key().to_string(), v)));
        }
    }
    // The tag's state is kept beside the bag, never in it.
    let mut state = cab.tag.state().unwrap_or_default();
    let mut changed = Vec::new();
    // Swapped ends take each end's plan and gland with them.
    if swap_ends {
        for [from, to] in [
            [CableField::EndLocation(Side::From), CableField::EndLocation(Side::To)],
            [CableField::EndFunction(Side::From), CableField::EndFunction(Side::To)],
            [CableField::Gland(Side::From), CableField::Gland(Side::To)],
            [CableField::ShieldInside(Side::From), CableField::ShieldInside(Side::To)],
            [CableField::ShieldEarthed(Side::From), CableField::ShieldEarthed(Side::To)],
        ] {
            let (a, b) = (after.remove(from.key()), after.remove(to.key()));
            after.extend(b.map(|v| (from.key().to_string(), v)));
            after.extend(a.map(|v| (to.key().to_string(), v)));
        }
    }
    let sizes = typed_sizes(set);
    for (field, v) in set.entries() {
        // Cores by size that stand there already: nothing of them is written.
        if field == CableField::Cores && set.cable_type.is_none() && sizes.as_ref().is_some_and(|s| s.stands(doc, cab)) {
            continue;
        }
        let value = if field == CableField::Tag {
            match as_text(field, v)? {
                // Clearing the tag would leave the cable without one.
                None => return Err(bad_value(field, "", &BadReason::Empty)),
                Some(t) => {
                    refuse_taken(doc, &t, Some(k))?;
                    let given = match ecad_model::naming::tag::enter(&t, crate::defaults::print::tag_style(doc))
                        .map_err(|e| bad_value(field, &t, &BadReason::BadOffer(e.to_string())))?
                    {
                        ecad_model::naming::tag::Entry::Next(px) => ecad_model::naming::tag::Given::new(
                            tag_high.next_provisional_in(doc, &px),
                            ecad_model::naming::tag::TagState::Provisional,
                        ),
                        ecad_model::naming::tag::Entry::Tag(g) => g,
                    };
                    // A typed tag is fixed, as Set property on `tag` makes it.
                    state = given.state;
                    Some(given.text)
                }
            }
        } else if let Some(own) = v.filter(|v| styles::custom::is_word(v)).and_then(|_| own_values(doc, k, field)) {
            // Custom already: its values stay.
            Some(own.text())
        } else {
            checked(doc, ids, &mut pending, field, v, &mut ops)?
        };
        match &value {
            Some(x) => after.insert(field.key().to_string(), x.clone()),
            None => after.remove(field.key()),
        };
        changed.push(field);
    }
    // A cable type made here is read from a copy holding it.
    let scratch = with_new_styles(doc, &ops);
    let doc = scratch.as_ref().unwrap_or(doc);
    // Never fewer cores than those in use.
    check_offer(doc, k, &take_fields(ecad_model::Cable { properties: after.clone(), ..cab.clone() }, state))?;
    let mut cable = take_fields(ecad_model::Cable { properties: after, ..cab.clone() }, state);
    take_part(&mut cable, cab)?;
    if swap_ends {
        // The end now at To becomes the From end: any device there says so.
        let to = crate::cables::ends(doc, k).devices(crate::cables::Side::To).next();
        cable.from_end = to.or(cab.from_end);
        std::mem::swap(&mut cable.ends.from.port, &mut cable.ends.to.port);
    }
    crate::styles::cable::sync_offered_cores(doc, cab, &mut cable);
    crate::styles::cable::keep_under_a_list(doc, cab, &mut cable);
    if let Some(sizes) = sizes.filter(|_| changed.contains(&CableField::Cores)) {
        ops.extend(sizes.give(doc, cab, &mut cable));
    }
    ops.extend(Op::modify_cable(k, cab, cable));
    Ok((ops, changed, pending.words()))
}

/// A drawn cable, which the list cannot remove: its title and the pages it is drawn on (the
/// UI's Go to links).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub tag: String,
    pub pages: Vec<(PageId, String)>,
}

impl Drawn {
    /// "-W01 is drawn on 3 and 5. Delete it on its page."
    pub fn words(&self) -> String {
        let names: Vec<String> = self.pages.iter().map(|(_, n)| n.clone()).collect();
        said(format!("{} is drawn on {}. Delete it on its page.", self.tag, and_list(&names))).to_string()
    }
}

/// Cable `k` when it is drawn: what refuses its removal from the list.
pub fn drawn(doc: &Document, k: CableId) -> Option<Drawn> {
    (doc.cables().contains_key(&k) && is_drawn(doc, k)).then(|| Drawn { tag: crate::cables::cable_title(doc, k), pages: drawn_pages(doc, k) })
}

/// Whether cable `k` may be removed from the list: only when it is not drawn.
///
/// # Errors
/// No such cable, or it is drawn ([`Drawn::words`]; [`drawn`] gives its pages).
pub(crate) fn check_remove(doc: &Document, k: CableId) -> Result<(), CmdError> {
    if !doc.cables().contains_key(&k) {
        return Err(no_cable(&k.hex()));
    }
    match drawn(doc, k) {
        Some(d) => Err(CmdError::refused(d.words())),
        None => Ok(()),
    }
}

/// The cores `n` new wires of not-drawn cable `k` take, in order: the offer's free cores, else
/// `1…n` with no offer.
///
/// # Errors
/// No such cable, or the offer has fewer free cores than `n`.
pub fn assign_cores(doc: &Document, k: CableId, n: usize) -> Result<Vec<Option<String>>, CmdError> {
    let Some(count) = crate::cables::cores::cable_cores(doc, k) else { return Err(no_cable(&k.hex())) };
    if count.offer.is_none() {
        let start = doc.cables().get(&k).map_or(0, |c| c.cores.len());
        return Ok((0..n).map(|i| Some((start + i + 1).to_string())).collect());
    }
    if n > count.free.len() {
        let free = &count.free;
        return Err(said(format!(
            "{} has {} free core{}{}; the slash crosses {n} wires. Slash fewer wires, or add cores first.",
            crate::cables::cable_title(doc, k),
            free.len(),
            if free.len() == 1 { "" } else { "s" },
            if free.is_empty() { String::new() } else { format!(" ({})", free.join(", ")) }
        )));
    }
    let mut free: VecDeque<String> = count.free.into_iter().collect();
    Ok((0..n).map(|_| free.pop_front()).collect())
}

/// The refusal of a slash whose wires are in a cable already (`words`), cut at [`MAX_WORDS`].
pub(crate) fn already_in_cable(words: String) -> CmdError {
    said(words)
}

/// The refusal of a slash crossing more than the most members a cable takes.
pub fn too_many() -> CmdError {
    said(crate::cables::slash::too_many())
}

/// The offer **Add a core** sets, as its record ([`crate::cables::cores::offer_record`]): cable `k`'s offer plus
/// one core (`4G` → `5G`, `7X1.5` → `8X1.5`; one more pair or triple of a grouped offer; a list gains the next
/// number), or its member count plus one with no offer.
pub fn next_offer(doc: &Document, k: CableId) -> String {
    let Some(cab) = doc.cables().get(&k) else { return "1".to_string() };
    let next = match cable::offer_value(doc, cab).map(|(o, _)| o) {
        Some(CoreOffer::Counted { n, earth, size }) => CoreOffer::Counted { n: n.saturating_add(1), earth, size },
        Some(CoreOffer::Grouped { groups, per_group, size }) => CoreOffer::Grouped { groups: groups.saturating_add(1), per_group, size },
        Some(by @ (CoreOffer::BySize(_) | CoreOffer::Listed(_))) => {
            let mut v: Vec<ecad_model::CoreLabel> = by.labels().iter().filter_map(|l| ecad_model::CoreLabel::new(l).ok()).collect();
            let high = v.iter().filter_map(|c| c.as_str().parse::<usize>().ok()).max().unwrap_or(0);
            v.extend(ecad_model::CoreLabel::new(&(high + 1).to_string()).ok());
            CoreOffer::Listed(v)
        }
        None => CoreOffer::Counted { n: u16::try_from(cab.cores.len() + 1).unwrap_or(u16::MAX), earth: Default::default(), size: None },
    };
    crate::cables::cores::offer_record(&next)
}

/// Why a core cannot be taken off a cable's offer ([`offer_without`]) or marked spare ([`mark_spare_check`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreKept {
    /// It is the cable's only core: a cable keeps at least one.
    LastOne,
    /// It is the green/yellow earth (PE) core of a `G` cable, which a `G` cable always has.
    Earth,
    /// It carries a wire: it is in use.
    Wired,
    /// The cable has no core offer, or no such core.
    NotOffered,
}

/// Whether core `label` of cable `k` is an earth core: its offer marks it so (the `G` of `7G`), or its stored core is
/// green-yellow.
fn is_earth(doc: &Document, k: CableId, label: &str) -> bool {
    let Some(cab) = doc.cables().get(&k) else { return false };
    let offered = crate::styles::cable::offer_value(doc, cab).is_some_and(|(o, _)| o.cores().iter().any(|c| c.earth && c.label == label));
    let gnye = ecad_model::objects::wire::Colours::parse(ecad_model::objects::styles::cable::EARTH_LABEL);
    offered || cab.cores.iter().any(|m| m.label_str() == Some(label) && m.colours.is_some() && m.colours == gnye)
}

/// The offer of cable `k` without its core `label`, as `cableedit` takes it: for a cable with no cable type (one
/// with a type keeps its type's cores, and a core is marked spare instead, [`mark_spare_check`]).
///
/// # Semantics
/// - The core leaves the list of the cable's cores (`BN, BK, GY` → `BN, GY`; a count turns into its cores less that
///   one, `4G` → `1, 2, GNYE`).
/// - A cable keeps its green/yellow earth (PE) core.
///
/// # Errors
/// [`CoreKept`]: the only core, an earth core, a core with a wire, or a core the offer does not have.
pub fn offer_without(doc: &Document, k: CableId, label: &str) -> Result<CoreOffer, CoreKept> {
    let (cores, _, _) = crate::styles::cable::offer(doc, k).ok_or(CoreKept::NotOffered)?;
    if !cores.iter().any(|c| c == label) {
        return Err(CoreKept::NotOffered);
    }
    if cores.len() <= 1 {
        return Err(CoreKept::LastOne);
    }
    if is_earth(doc, k, label) {
        return Err(CoreKept::Earth);
    }
    if wired(doc, k, label) {
        return Err(CoreKept::Wired);
    }
    Ok(CoreOffer::Listed(cores.iter().filter(|c| c.as_str() != label).filter_map(|c| ecad_model::CoreLabel::new(c).ok()).collect()))
}

/// Whether core `label` of cable `k` may be marked spare (the cable keeps its type and its cores; the core is set
/// aside, as **Spare** marks it).
///
/// # Errors
/// [`CoreKept::Earth`] for the green/yellow earth (PE) core, [`CoreKept::Wired`] for a core that carries a wire,
/// [`CoreKept::NotOffered`] for a core the cable does not have.
pub fn mark_spare_check(doc: &Document, k: CableId, label: &str) -> Result<(), CoreKept> {
    let (cores, _, _) = crate::styles::cable::offer(doc, k).ok_or(CoreKept::NotOffered)?;
    if !cores.iter().any(|c| c == label) {
        return Err(CoreKept::NotOffered);
    }
    if is_earth(doc, k, label) {
        return Err(CoreKept::Earth);
    }
    if wired(doc, k, label) {
        return Err(CoreKept::Wired);
    }
    Ok(())
}

/// Whether core `label` of cable `k` carries a wire.
fn wired(doc: &Document, k: CableId, label: &str) -> bool {
    doc.cables().get(&k).is_some_and(|c| c.cores.iter().any(|m| m.label_str() == Some(label) && m.wire().is_some()))
}

/// One item of the slash and Add to cable pickers.
#[derive(Debug, Clone, PartialEq)]
pub struct PickItem {
    pub cable: CableId,
    pub tag: String,
    /// `-W03  H07RN-F 4G1.5 · +CAB1 → +FIELD`.
    pub line: String,
    /// `H07RN-F 4G1.5`, when the cable has a type.
    pub kind: Option<String>,
    /// How many cores are spare; `None` for a cable that does not say its cores (it takes any number of wires).
    pub spare: Option<usize>,
    /// The cores a wire can take: spare, and not marked Spare. Each with its colour where it or the cable type has one.
    pub cores: Vec<(String, Option<String>)>,
    pub drawn: bool,
    /// A cable not drawn whose planned end location is this page's (or one of its location boxes').
    pub matches: bool,
}

/// Cable `k`'s cores a wire can take, in core order, with their colours.
fn free_cores(doc: &Document, k: CableId, count: &crate::cables::cores::CoreCount) -> Vec<(String, Option<String>)> {
    let Some(cab) = doc.cables().get(&k).filter(|_| !count.spare.is_empty()) else { return Vec::new() };
    let colours = crate::styles::cable::core_colours(doc, k);
    let place: BTreeMap<&str, usize> = count.offer.iter().flatten().enumerate().map(|(i, l)| (l.as_str(), i)).collect();
    let free = cab.cores.iter().filter(|c| c.position == ecad_model::CorePosition::Unplaced && !c.is_spare());
    free.filter_map(|c| {
        let l = c.label_str()?;
        let given = || place.get(l).and_then(|i| crate::cables::words::core_colour(l, *i, &colours));
        Some((l.to_string(), c.colours.as_ref().map(ToString::to_string).or_else(given)))
    })
    .collect()
}

/// The picker's cables on `page`: not drawn first (those whose planned end location matches
/// the page's location, or one of its location boxes', before the rest, marked), then drawn cables
/// (a drawn cable may be slashed again, here too). Each group by tag. O(cables), built once when a picker opens.
pub fn picker(doc: &Document, page: PageId) -> Vec<PickItem> {
    let mut here: BTreeSet<String> = crate::locations::boxes_on(doc, page).into_iter().filter_map(|b| b.location).collect();
    let page_loc = doc.pages().get(&page).and_then(|x| designations::page_key(x, Aspect::Location));
    if let Some(tag) = designations::shown(doc, Aspect::Location, page_loc.as_deref()) {
        here.insert(tag);
    }
    let mut out: Vec<PickItem> = Vec::new();
    for k in doc.cables().keys() {
        let drawn = is_drawn(doc, *k);
        let tag = crate::cables::cable_title(doc, *k);
        let matches = !drawn
            && Side::BOTH.into_iter().any(|s| planned(doc, *k, s, Aspect::Location).is_some_and(|c| here.iter().any(|h| h.eq_ignore_ascii_case(&c))));
        let dash = "\u{2014}";
        let ends = format!(
            "{} \u{2192} {}",
            plan_words(doc, *k, Side::From).unwrap_or_else(|| dash.into()),
            plan_words(doc, *k, Side::To).unwrap_or_else(|| dash.into())
        );
        let kind = crate::cables::kind_words(doc, *k);
        let line = match &kind {
            Some(t) => format!("{tag}  {t} \u{b7} {ends}"),
            None => format!("{tag}  {ends}"),
        };
        let count = crate::cables::cores::cable_cores(doc, *k).unwrap_or_default();
        out.push(PickItem { cable: *k, tag, line, kind, spare: count.spare_count(), cores: free_cores(doc, *k, &count), drawn, matches });
    }
    out.sort_by(|a, b| (a.drawn, !a.matches).cmp(&(b.drawn, !b.matches)).then_with(|| crate::locations::natural_cmp(&a.tag, &b.tag)));
    out
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// An end's plan and gland. A field left out is left as it is; null clears it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndParams {
    /// The planned location (+CAB1); null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub location: Option<Option<TextOrNumber>>,
    /// The planned function (=PUMP); null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub function: Option<Option<TextOrNumber>>,
    /// The gland: a gland type's ID or name (M20), which stays when the cable changes, `custom` for values of its own
    /// (`customtype` types them), or `none` for an end without one (a connector, a trunking entry); null has it chosen
    /// for the cable's diameter, shield and armour.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub gland: Option<Option<TextOrNumber>>,
    /// The cable's shield is connected inside, so a gland for a cable without a shield is right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield_inside: Option<bool>,
    /// Which of the cable's shields are earthed at this end: `none`, `overall`, `pairs` or `overall+pairs`; null: not
    /// said.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub shield_earthed: Option<Option<Shield>>,
}

/// A cable not drawn yet, tagged with the next free -W unless `tag` is given. One transaction. The same fields
/// are `cableedit`'s `set`, where null clears one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablenewParams {
    /// The tag (-W05).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub tag: Option<Option<TextOrNumber>>,
    /// The cable type: a style ID or name from the project's standards, or `custom` for values of its own (`customtype`
    /// types them).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub cable_type: Option<Option<TextOrNumber>>,
    /// The cores offered (4G, 7X, or a list).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub cores: Option<Option<TextOrNumber>>,
    /// The length in metres.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub length: Option<Option<TextOrNumber>>,
    /// The shield.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub shield: Option<Option<Shield>>,
    /// The manufacturer.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<Option<TextOrNumber>>,
    /// The part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<Option<TextOrNumber>>,
    /// Who it is ordered from.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier: Option<Option<TextOrNumber>>,
    /// Its number at the supplier (Supplier Part No).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<Option<TextOrNumber>>,
    /// The description.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<TextOrNumber>>,
    /// The web address of the manufacturer's page or document about it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<Option<TextOrNumber>>,
    /// The web address of the company's own place for it (http:// or https://).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub link: Option<Option<TextOrNumber>>,
    /// The sizes it is sold in: reel lengths in metres, or pieces of a premade cable (`50, 100`).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: Option<Option<TextOrNumber>>,
    /// Bought ready made or cut from a reel (null: as its cable type says).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplied: Option<Option<Supplied>>,
    /// Whether the BOM lists it (null: as its cable type says, else the BOM's setup).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<bool>>,
    /// The from end's plan and gland.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<EndParams>,
    /// The to end's plan and gland.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<EndParams>,
}

impl CablenewParams {
    /// The fields that set `field` to `text` (empty or spaces: null, which clears it).
    pub fn one(field: CableField, text: &str) -> CablenewParams {
        let v = (!text.trim().is_empty()).then(|| TextOrNumber::Text(text.trim().to_string()));
        let end = |e: EndParams| Some(e);
        let mut p = CablenewParams::default();
        match field {
            CableField::Tag => p.tag = Some(v),
            CableField::CableType => p.cable_type = Some(v),
            CableField::Cores => p.cores = Some(v),
            CableField::Length => p.length = Some(v),
            CableField::Shield => p.shield = Some(Shield::ALL.iter().copied().find(|s| s.word() == text.trim())),
            CableField::Manufacturer => p.manufacturer = Some(v),
            CableField::ManufacturerPartNo => p.manufacturer_part_no = Some(v),
            CableField::Supplier => p.supplier = Some(v),
            CableField::SupplierPartNo => p.supplier_part_no = Some(v),
            CableField::Description => p.description = Some(v),
            CableField::Datasheet => p.datasheet = Some(v),
            CableField::Link => p.link = Some(v),
            CableField::PackSize => p.pack_size = Some(v),
            CableField::Supplied => p.supplied = Some(ecad_model::Word::parse(text.trim())),
            CableField::OnBom => p.on_bom = Some(ecad_model::naming::words::flag(text)),
            CableField::Gland(s) => *p.end_mut(s) = end(EndParams { gland: Some(v), ..EndParams::default() }),
            CableField::ShieldInside(s) => {
                let on = ecad_model::naming::words::flag(text).unwrap_or(false);
                *p.end_mut(s) = end(EndParams { shield_inside: Some(on), ..EndParams::default() });
            }
            CableField::ShieldEarthed(s) => {
                *p.end_mut(s) = end(EndParams { shield_earthed: Some(<Shield as Word>::parse(text.trim())), ..EndParams::default() });
            }
            CableField::EndLocation(s) => *p.end_mut(s) = end(EndParams { location: Some(v), ..EndParams::default() }),
            CableField::EndFunction(s) => *p.end_mut(s) = end(EndParams { function: Some(v), ..EndParams::default() }),
        }
        p
    }

    /// The `from` or `to` end's fields.
    pub fn end_mut(&mut self, side: Side) -> &mut Option<EndParams> {
        match side {
            Side::From => &mut self.from,
            Side::To => &mut self.to,
        }
    }
}

/// `cablenew`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablenewReply {
    /// The new cable.
    pub cable: CableId,
    /// Its tag (-W05).
    pub tag: String,
    /// The part fields it takes from its cable type ([`crate::cables::part_of`]): `manufacturer`, `manufacturer_part_no`,
    /// `supplier`, `supplier_part_no`, `description`, `datasheet`, `link`.
    #[serde(default)]
    pub inherited: Vec<String>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for CablenewReply {}

/// `cablenew`: a cable not drawn yet.
pub enum Cablenew {}
impl Request for Cablenew {
    const ID: &'static str = "cablenew";
    type Params = CablenewParams;
    type Reply = CablenewReply;
}

/// Changes a cable's fields in one transaction; null clears a field. Reducing the cores below those in use is
/// refused. `swap_ends` swaps its ends in the same transaction: From becomes To and To becomes From, with
/// each end's plan and gland; `set` then names the ends as they are after the swap. `set` may be left out with
/// `swap_ends`; without either the edit is refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CableeditParams {
    /// The cable: an ID or a tag.
    pub cable: String,
    /// The fields to change, as `cablenew` takes them; null clears one (`{}` to change none; may be left out with
    /// `swap_ends`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<CablenewParams>,
    /// Swap the cable's From and To ends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swap_ends: bool,
}

/// The refusal of a `cableedit` that names nothing to do.
pub const SET_OR_SWAP: &str = "`set` (object) is required, or `swap_ends`: true to swap the ends only";

/// The key `cableedit`'s answer lists as changed when the ends were swapped.
pub const FROM_END: &str = "from_end";

/// `cableedit`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CableeditReply {
    /// The cable.
    pub cable: CableId,
    /// The keys of the fields that changed ([`CableField::key`]).
    pub changed: Vec<String>,
    /// Whether a transaction was recorded (false: every value was already so).
    pub written: bool,
    /// The part fields it takes from its cable type after the edit ([`crate::cables::part_of`]): `manufacturer`,
    /// `manufacturer_part_no`, `supplier`, `supplier_part_no`, `description`, `datasheet`, `link`.
    #[serde(default)]
    pub inherited: Vec<String>,
    /// What to tell the person, when something was written.
    #[serde(default)]
    pub message: Option<String>,
}
impl Reply for CableeditReply {}

/// `cableedit`: change a cable's fields.
pub enum Cableedit {}
impl Request for Cableedit {
    const ID: &'static str = "cableedit";
    type Params = CableeditParams;
    type Reply = CableeditReply;
}

/// Deletes a cable that is not drawn. A drawn cable is refused with the pages it is drawn on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CableremoveParams {
    /// The cable: an ID or a tag.
    pub cable: String,
}

/// `cableremove`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CableremoveReply {
    /// The cable removed.
    pub cable: CableId,
    /// Always true: a cable that cannot be removed is refused.
    pub removed: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for CableremoveReply {}

/// `cableremove`: delete a cable not drawn.
pub enum Cableremove {}
impl Request for Cableremove {
    const ID: &'static str = "cableremove";
    type Params = CableremoveParams;
    type Reply = CableremoveReply;
}

impl From<EndParams> for EndInput {
    fn from(e: EndParams) -> Self {
        EndInput {
            location: TextOrNumber::nullable_text(e.location),
            function: TextOrNumber::nullable_text(e.function),
            gland: TextOrNumber::nullable_text(e.gland),
            shield_inside: e.shield_inside.map(|on| Some(ecad_model::naming::words::flag_word(on).to_string())),
            shield_earthed: e.shield_earthed.map(|s| s.map(|s| s.word().to_string())),
        }
    }
}

impl From<CablenewParams> for CableInput {
    fn from(p: CablenewParams) -> Self {
        CableInput {
            tag: TextOrNumber::nullable_text(p.tag),
            cable_type: TextOrNumber::nullable_text(p.cable_type),
            cores: TextOrNumber::nullable_text(p.cores),
            length: TextOrNumber::nullable_text(p.length),
            shield: p.shield.map(|s| s.map(|s| s.word().to_string())),
            manufacturer: TextOrNumber::nullable_text(p.manufacturer),
            manufacturer_part_no: TextOrNumber::nullable_text(p.manufacturer_part_no),
            supplier: TextOrNumber::nullable_text(p.supplier),
            supplier_part_no: TextOrNumber::nullable_text(p.supplier_part_no),
            description: TextOrNumber::nullable_text(p.description),
            datasheet: TextOrNumber::nullable_text(p.datasheet),
            link: TextOrNumber::nullable_text(p.link),
            pack_size: TextOrNumber::nullable_text(p.pack_size),
            supplied: p.supplied.map(|s| s.map(|s| ecad_model::Word::word(s).to_string())),
            on_bom: p.on_bom.map(|on| on.map(|on| ecad_model::naming::words::flag_word(on).to_string())),
            from: p.from.map(EndInput::from),
            to: p.to.map(EndInput::from),
        }
    }
}

/// The part fields cable `k` takes from its cable type once `ops` are applied, as words (`manufacturer_part_no`).
fn inherited_after(doc: &Document, k: CableId, ops: &[Op]) -> Vec<String> {
    let after = ops.iter().rev().find_map(|op| match op {
        Op::CreateCable { id, cable } | Op::ModifyCable { id, after: cable, .. } if *id == k => Some(cable),
        _ => None,
    });
    after
        .or_else(|| doc.cables().get(&k))
        .map_or_else(Vec::new, |c| crate::cables::part_of(doc, c).1.into_iter().map(|f| f.word().to_string()).collect())
}

/// The sentence naming the inherited part fields, when there are any.
fn inherited_words(fields: &[String]) -> Option<String> {
    (!fields.is_empty()).then(|| format!("Part fields inherited from its cable type: {}.", fields.join(", ").replace('_', " ")))
}

impl Generic for Cablenew {
    const TITLE: &'static str = "New Cable";

    fn run(p: CablenewParams, cx: &mut Cx<'_>) -> Result<Outcome<CablenewReply>, CmdError> {
        let fields = CableInput::from(p);
        let plan = plan_new(cx.ledger, cx.ids, cx.tag_high, &fields)?;
        let tag = plan.tag;
        let mut message = format!("Created {tag} (not drawn). Fill it in on the right, then assign it in the drawing.");
        if let Some(w) = plan.added {
            message = format!("{message} {w}");
        }
        let inherited = inherited_after(cx.doc, plan.id, &plan.ops);
        if let Some(w) = inherited_words(&inherited) {
            message = format!("{message} {w}");
        }
        Ok(Outcome::edit("Create cable", plan.ops, CablenewReply { cable: plan.id, tag, inherited, message }).echo_message())
    }
}

impl Generic for Cableedit {
    const TITLE: &'static str = "Edit Cable";

    fn run(p: CableeditParams, cx: &mut Cx<'_>) -> Result<Outcome<CableeditReply>, CmdError> {
        let set = match (p.set, p.swap_ends) {
            (Some(s), _) => CableInput::from(s),
            (None, true) => CableInput::from(CablenewParams::default()),
            (None, false) => return Err(CmdError::input(SET_OR_SWAP)),
        };
        cx.tag_high.catch_up(cx.ledger);
        let k = cable_named(cx.doc, &p.cable)?;
        let (ops, changed, words) = edit_ops(cx.doc, cx.ids, cx.tag_high, k, &set, p.swap_ends)?;
        let mut changed: Vec<String> = changed.iter().map(|f| f.key().to_string()).collect();
        let inherited = inherited_after(cx.doc, k, &ops);
        if ops.is_empty() {
            return Ok(Outcome::answer(CableeditReply { cable: k, changed, written: false, inherited, message: None }));
        }
        let mut message = words;
        if let Some(w) = inherited_words(&inherited) {
            message = Some(message.map_or_else(|| w.clone(), |m| format!("{m} {w}")));
        }
        if p.swap_ends {
            changed.push(FROM_END.to_string());
            // `cx.doc` is the project before the edit.
            let swapped =
                format!("{}'s ends are swapped: what was its To end is now its From end. Undo with Ctrl Z.", crate::cables::cable_title(cx.doc, k));
            message = Some(message.map_or_else(|| swapped.clone(), |w| format!("{w} {swapped}")));
        }
        Ok(Outcome::edit("Edit cable", ops, CableeditReply { cable: k, changed, written: true, inherited, message }).echo_message())
    }
}

impl Generic for Cableremove {
    const TITLE: &'static str = "Remove Cable";

    fn run(p: CableremoveParams, cx: &mut Cx<'_>) -> Result<Outcome<CableremoveReply>, CmdError> {
        let doc = cx.doc;
        let k = cable_named(doc, &p.cable)?;
        check_remove(doc, k)?;
        let cable = doc.cables().get(&k).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
        let tag = crate::cables::cable_title(doc, k);
        let answer = CableremoveReply { cable: k, removed: true, message: format!("Removed {tag}. Undo with Ctrl Z.") };
        Ok(Outcome::edit("Remove cable", vec![Op::DeleteCable { id: k, cable }], answer).echo_message())
    }
}
