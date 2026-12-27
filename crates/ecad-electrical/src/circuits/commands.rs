//! The rules of the rating commands: which wires or cable `rating` and
//! `ratings` name, the values `rating` sets, a location's panel temperature, and the record
//! `ratingtable` writes. All three are generic commands ([`crate::commands::run::Generic`]): the
//! engine's runner reads and writes the CSV files `ratingtable` names, commits the ops and answers in
//! JSON.

use crate::circuits::paths::Paths;
use ecad_model::geometry::units::{Amps, Celsius, Percent, Volts};
use ecad_model::objects::styles::{StyleLayer, StyleRecord, StyleRef, is_name};
use ecad_model::objects::wire::{InstallMethod, SupplySystem};
use ecad_model::{CableId, Document, IdAllocator, Op, Wire, WireId, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::circuits::load::Beside;
use crate::circuits::{self, RatedSubject};
use crate::commands::input::{Bounded, TextOrNumber, nullable};
use crate::commands::run::{Access, Cx, Generic, Got, Io, Outcome, Pages, Read, Reply, Request};
use crate::error::CmdError;
use crate::styles::{self, cable, ratingtable};
use ecad_model::objects::wire::Basis;

/// Most subjects one `rating {many}` call sets.
pub(crate) const MAX_MANY: usize = 500;
/// Most results one `ratings {}` call returns.
pub const PAGE: usize = 200;

// ---------------------------------------------------------------------------------------------
// Subjects

/// The conductors `text` names: a conductor ID, or every panel wire carrying that wire number.
///
/// # Errors
/// No panel wire by that number or ID.
pub fn wires(doc: &Document, text: &str) -> Result<Vec<WireId>, CmdError> {
    let t = text.trim();
    if let Some(c) = WireId::parse(t).filter(|c| doc.wires().contains_key(c)) {
        return Ok(vec![c]);
    }
    let conn = doc.connectivity();
    let mut out: Vec<WireId> = conn.nets_numbered(t).filter_map(|(n, _)| conn.net(n)).flat_map(|n| n.wires.iter().copied()).collect();
    out.retain(|c| circuits::circuit::is_panel_wire(doc, *c));
    out.sort();
    out.dedup();
    if out.is_empty() {
        let shown: String = t.chars().take(32).collect();
        return Err(CmdError::refused(format!(
            "No panel wire {shown:?} (give a wire number or a conductor ID; a cable's cores are rated with the cable)."
        )));
    }
    Ok(out)
}

/// The subjects `wire` or `cable` names (exactly one of them).
///
/// # Errors
/// Both, neither, or one that names nothing.
pub(crate) fn subjects_of(doc: &Document, wire: Option<&str>, cable: Option<&str>) -> Result<Vec<RatedSubject>, CmdError> {
    match (wire, cable) {
        (Some(w), None) => Ok(wires(doc, w)?.into_iter().map(RatedSubject::Wire).collect()),
        (None, Some(c)) => Ok(vec![RatedSubject::Cable(crate::cables::commands::cables::cable_named(doc, c)?)]),
        (Some(_), Some(_)) => Err(CmdError::input("Give `wire` or `cable`, not both.")),
        (None, None) => Err(CmdError::input("Give `wire` (a wire number or conductor ID) or `cable` (a tag or ID).")),
    }
}

// ---------------------------------------------------------------------------------------------
// rating

/// The keys `rating` takes: (JSON key, property key, for wires, for cables).
pub const KEYS: &[(&str, &str, bool, bool)] = &[
    ("basis", circuits::BASIS, true, true),
    ("manual", circuits::MANUAL, true, true),
    ("bundling", circuits::BUNDLING, true, false),
    ("current_drawn", circuits::CURRENT_DRAWN, true, true),
    ("protected_by", circuits::PROTECTED_BY, true, true),
    ("method", circuits::METHOD, false, true),
    ("ambient", circuits::AMBIENT, false, true),
    ("grouped", circuits::GROUPED, false, true),
    ("voltage", circuits::VOLTAGE, false, true),
    ("system", circuits::SYSTEM, false, true),
    ("vd_limit", circuits::VD_LIMIT, false, true),
    ("cable_type", cable::CABLE_TYPE, false, true),
];

/// The refusal for a key `rating` does not take here.
pub(crate) fn not_a_key(key: &str) -> CmdError {
    CmdError::refused(format!("{key} is not a rating key; the keys are {}.", KEYS.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")))
}

/// Check `value` for `key` and give the text stored.
///
/// # Errors
/// The key and its range, in words.
pub(crate) fn check_value(doc: &Document, key: &str, value: &str) -> Result<String, CmdError> {
    let v = value.trim();
    let shown: String = v.chars().take(32).collect();
    let no = |why: &'static str| CmdError::refused(why);
    match key {
        "basis" => Basis::parse(v).map(|b| b.word().to_string()).ok_or_else(|| no("basis is datasheet, table or manual.")),
        "manual" | "current_drawn" => crate::devices::ratings::parse::current(v)
            .map(|_| v.to_string())
            .ok_or_else(|| CmdError::refused(format!("{key} is a current above 0 and up to 6300 A, not {shown:?}."))),
        "bundling" => crate::devices::ratings::parse::bundling(v)
            .map(|_| v.to_string())
            .ok_or_else(|| no("bundling is a factor 0.30 to 1.00, or a circuit count 1 to 20 (\"3 bunched\").")),
        "protected_by" => match circuits::trace::protected_by(doc, v).and_then(|_| circuits::trace::named(doc, v)) {
            Some((c, fuse)) => {
                let tag = circuits::trace::device_words(doc, c, fuse.as_deref());
                if circuits::trace::amps_of(doc, c, fuse.as_deref()).is_none() {
                    if circuits::trace::is_power_supply(doc, c) {
                        return Err(CmdError::refused(format!("{tag} has no output current; type its Output current first (for example 10 A).")));
                    }
                    return Err(CmdError::refused(format!("{tag} has no rated current; set its rating first (for example C16).")));
                }
                Ok(tag)
            }
            None => Err(CmdError::refused(format!(
                "There is no device or fuse {shown:?}; give a tag such as -Q01, -F01:3 for a fuse of a bank or -X01:F2 for a fuse terminal of a strip."
            ))),
        },
        "method" => crate::devices::ratings::dataset::method(v)
            .map(str::to_string)
            .ok_or_else(|| CmdError::refused(format!("method is an IEC 60364-5-52 name: {}.", crate::devices::ratings::dataset::METHODS.join(", ")))),
        "ambient" => crate::devices::ratings::parse::ambient(v).map(|_| v.to_string()).ok_or_else(|| no("ambient is \u{2212}40 to 90 \u{b0}C.")),
        "grouped" => crate::devices::ratings::parse::count(v).map(|n| n.to_string()).ok_or_else(|| no("grouped is a circuit count 1 to 20.")),
        "voltage" => crate::devices::ratings::parse::voltage(v).map(|_| v.to_string()).ok_or_else(|| no("voltage is 1 to 1000 V.")),
        "system" => {
            ["ac1", "ac3", "dc"].into_iter().find(|w| w.eq_ignore_ascii_case(v)).map(str::to_string).ok_or_else(|| no("system is ac1, ac3 or dc."))
        }
        "vd_limit" => crate::devices::ratings::parse::percent(v).map(|_| v.to_string()).ok_or_else(|| no("vd_limit is 0.5 to 20 %.")),
        "cable_type" => styles::cable::named(doc, v).map(|id| id.text()),
        _ => Err(CmdError::refused(format!("{key} is not a rating key."))),
    }
}

/// One subject of `rating`: a wire or a cable, and the keys set (JSON key, value; `None` clears).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RatingItem {
    pub wire: Option<String>,
    pub cable: Option<String>,
    /// In [`KEYS`] order.
    pub sets: Vec<(&'static str, Option<String>)>,
}

/// The ops one item of `rating` asks for, and the subjects it names.
///
/// # Errors
/// The subject does not read, a key is not for that kind of subject, or a value breaks its range.
pub(crate) fn item_ops(doc: &Document, item: &RatingItem) -> Result<(Vec<Op>, Vec<RatedSubject>), CmdError> {
    let subjects = subjects_of(doc, item.wire.as_deref(), item.cable.as_deref())?;
    let cable = matches!(subjects.first(), Some(RatedSubject::Cable(_)));
    let mut sets: Vec<(&'static str, &'static str, Option<String>)> = Vec::new();
    for (json_key, value) in &item.sets {
        let Some((key, prop, for_wire, for_cable)) = KEYS.iter().find(|k| k.0 == *json_key) else { return Err(not_a_key(json_key)) };
        if (cable && !for_cable) || (!cable && !for_wire) {
            return Err(CmdError::refused(format!("{json_key} is for {}.", if *for_wire { "panel wires" } else { "cables" })));
        }
        let after = match value {
            None => None,
            Some(t) => Some(check_value(doc, json_key, t)?),
        };
        sets.push((key, prop, after));
    }
    let mut ops = Vec::new();
    for s in &subjects {
        match s {
            RatedSubject::Wire(c) => {
                let Some(w) = doc.wires().get(c) else { continue };
                let mut after = w.clone();
                for (key, _, value) in &sets {
                    set_wire(doc, &mut after, key, value.as_deref());
                }
                if after != *w {
                    ops.push(Op::ModifyWire { id: *c, before: w.clone(), after });
                }
            }
            RatedSubject::Cable(k) => {
                let Some(cab) = doc.cables().get(k) else { continue };
                let mut after = cab.clone();
                for (key, _, value) in &sets {
                    set_cable(doc, &mut after, key, value.as_deref());
                }
                ops.extend(Op::modify_cable(*k, cab, after));
            }
        }
    }
    Ok((ops, subjects))
}

/// Set a wire's input `key` (a JSON key of [`KEYS`] for wires) to `value`, already checked by
/// [`check_value`] (`None` clears it).
pub(crate) fn set_wire(doc: &Document, w: &mut Wire, key: &str, value: Option<&str>) {
    match key {
        "basis" => w.rating.basis = value.and_then(Basis::parse),
        "manual" => w.rating.manual = value.and_then(crate::devices::ratings::parse::current).map(Amps),
        "bundling" => w.rating.bundling = value.and_then(crate::devices::ratings::parse::bundling),
        "current_drawn" => w.current_drawn = value.and_then(crate::devices::ratings::parse::current).map(Amps),
        "protected_by" => w.protected_by = value.and_then(|v| circuits::trace::protected_by(doc, v)),
        _ => {}
    }
}

/// Set a cable's input `key` (a JSON key of [`KEYS`] for cables) to `value`, already checked by
/// [`check_value`] (`None` clears it): a field (the cable type is [`ecad_model::Cable::cable_type`]).
pub(crate) fn set_cable(doc: &Document, c: &mut ecad_model::Cable, key: &str, value: Option<&str>) {
    let r = &mut c.rating;
    match key {
        "basis" => r.basis = value.and_then(Basis::parse),
        "manual" => r.manual = value.and_then(crate::devices::ratings::parse::current).map(Amps),
        "method" => r.method = value.and_then(InstallMethod::parse),
        "ambient" => r.ambient = value.and_then(crate::devices::ratings::parse::ambient).map(Celsius),
        "grouped" => r.grouped = value.and_then(crate::devices::ratings::parse::count).and_then(|n| u8::try_from(n).ok()),
        "voltage" => r.voltage = value.and_then(crate::devices::ratings::parse::voltage).map(Volts),
        "system" => r.system = value.and_then(SupplySystem::parse),
        "vd_limit" => r.vd_limit = value.and_then(crate::devices::ratings::parse::percent).map(Percent),
        "current_drawn" => c.current_drawn = value.and_then(crate::devices::ratings::parse::current).map(Amps),
        "protected_by" => c.protected_by = value.and_then(|v| circuits::trace::protected_by(doc, v)),
        "cable_type" => c.cable_type = value.and_then(ecad_model::StyleRef::parse),
        _ => {}
    }
}

/// What `rating` records: the ops of every item, the subjects named, and the label.
#[derive(Debug, Clone, PartialEq)]
pub struct Rated {
    pub ops: Vec<Op>,
    pub subjects: Vec<RatedSubject>,
    pub label: String,
}

/// `rating {wire | cable | many, …}`: the ops of every item, in one transaction.
///
/// # Errors
/// The first item's refusal ([`item_ops`]); nothing is written.
pub(crate) fn plan_rating(doc: &Document, items: &[RatingItem]) -> Result<Rated, CmdError> {
    let mut ops = Vec::new();
    let mut all = Vec::new();
    for item in items {
        let (o, s) = item_ops(doc, item)?;
        ops.extend(o);
        all.extend(s);
    }
    let who: Vec<String> = all.iter().take(3).map(|s| s.words(doc)).collect();
    let more = if all.len() > 3 { format!(" and {} more", all.len() - 3) } else { String::new() };
    Ok(Rated { ops, label: format!("Rating {}{more}", who.join(", ")), subjects: all })
}

/// What `rating {location, temperature}` records.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PanelTemperature {
    /// Empty when every box already has that value.
    pub ops: Vec<Op>,
    /// The location's code.
    pub location: String,
    /// The location boxes of the location.
    pub boxes: usize,
    pub label: String,
}

/// A panel temperature as typed (°C), read.
///
/// # Errors
/// Outside −40 to 90 °C.
pub fn panel_temperature(text: &str) -> Result<ecad_model::geometry::units::Celsius, CmdError> {
    crate::devices::ratings::parse::ambient(text.trim())
        .map(ecad_model::geometry::units::Celsius)
        .ok_or(CmdError::refused("temperature is \u{2212}40 to 90 \u{b0}C."))
}

/// Check a panel temperature (°C) and give the text stored.
///
/// # Errors
/// Outside −40 to 90 °C.
pub(crate) fn check_temperature(text: &str) -> Result<String, CmdError> {
    let t = text.trim();
    match crate::devices::ratings::parse::ambient(t) {
        Some(_) => Ok(t.to_string()),
        None => Err(CmdError::refused("temperature is \u{2212}40 to 90 \u{b0}C.")),
    }
}

/// `rating {location, temperature}`: the location boxes of `typed` (a
/// code or an entry key) take panel temperature `after` (`None` clears it), one `ModifyAid` per
/// box that changes.
///
/// # Errors
/// No location box of that location.
pub(crate) fn plan_temperature(doc: &Document, typed: &str, after: Option<&str>) -> Result<PanelTemperature, CmdError> {
    // `location` is a code (or an entry key); boxes store the entry's key.
    let entry = crate::locations::designations::find(doc, crate::locations::designations::Aspect::Location, typed);
    let loc = entry.as_ref().map_or_else(|| typed.to_string(), |e| e.designation.clone());
    let boxes: Vec<ecad_model::AidId> = match &entry {
        None => Vec::new(),
        Some(e) => doc
            .aids()
            .iter()
            .filter(|(_, x)| {
                x.as_box()
                    .and_then(|b| crate::locations::designations::box_key(b, crate::locations::designations::Aspect::Location))
                    .is_some_and(|l| l == e.key)
            })
            .map(|(a, _)| *a)
            .collect(),
    };
    if boxes.is_empty() {
        return Err(CmdError::not_found("location box", format!("No location box is {loc}; draw one with Location Box first.")));
    }
    let temp = after.map(panel_temperature).transpose()?;
    let mut ops = Vec::new();
    for a in &boxes {
        if let Some(op) = crate::continuations::commands::box_op(doc, *a, |b| b.panel_temperature = temp) {
            ops.push(op);
        }
    }
    let words = after.map_or_else(|| "project default".to_string(), |t| format!("{t} \u{b0}C"));
    Ok(PanelTemperature { ops, label: format!("Panel temperature {loc}: {words}"), location: loc, boxes: boxes.len() })
}

// ---------------------------------------------------------------------------------------------
// ratingtable

/// The table `ratingtable {export, name?}` writes: the one named, else the one chosen.
///
/// # Errors
/// No such table, or none chosen and no name.
pub(crate) fn export_table(doc: &Document, name: Option<&str>) -> Result<ratingtable::Table, CmdError> {
    let id = match name {
        Some(n) => styles::find(doc, &styles::ratingtable::CATALOGUE, n)?,
        None => ratingtable::chosen(doc).ok_or(CmdError::refused("No rating table chosen; give `name`."))?,
    };
    Ok(ratingtable::read(doc, &id))
}

/// The refusal for a CSV file over [`crate::devices::ratings::dataset::MAX_BYTES`].
pub(crate) fn too_big() -> CmdError {
    CmdError::refused(format!("The table is over {} KiB. Nothing was written.", crate::devices::ratings::dataset::MAX_BYTES / 1024))
}

/// A `ratingtable` write: the rows (CSV), the table's name and source, and its layer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TableWrite {
    pub csv: String,
    pub name: String,
    pub source: Option<String>,
    pub layer: StyleLayer,
}

/// What `ratingtable` records.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TablePlan {
    /// Empty when the table is already so.
    pub ops: Vec<Op>,
    pub id: StyleRef,
    pub rows: usize,
    /// What reads oddly in the rows, in words.
    pub odd: Option<String>,
    pub label: String,
}

/// Check a `ratingtable` write before the project is taken: the rows, the name and the source.
///
/// # Errors
/// A bad row (the whole import is refused), a name or source that does not read.
pub(crate) fn check_table(w: &TableWrite) -> Result<crate::devices::ratings::dataset::Dataset, CmdError> {
    let data = crate::devices::ratings::dataset::parse_strict(&w.csv)?;
    if !is_name(&w.name) {
        return Err(CmdError::refused("A rating table needs a name (1 to 64 characters, no control characters)."));
    }
    if w.source.as_ref().is_some_and(|s| s.chars().count() > ratingtable::MAX_SOURCE_CHARS || s.chars().any(char::is_control)) {
        return Err(CmdError::refused(format!("source is at most {} characters, no control characters.", ratingtable::MAX_SOURCE_CHARS)));
    }
    Ok(data)
}

/// `ratingtable {name, source?, csv, layer?}`: create or replace the table named `w.name` (one
/// `SetStyle`).
///
/// # Errors
/// [`check_table`]'s refusals, a standard layer without a standard, or a record the catalogue
/// refuses.
pub(crate) fn plan_table(doc: &Document, ids: &mut IdAllocator, w: &TableWrite) -> Result<TablePlan, CmdError> {
    let data = check_table(w)?;
    if w.layer == StyleLayer::Standard && doc.standard().is_none() {
        return Err(CmdError::refused(crate::styles::commands::styles::STANDARD_FIRST));
    }
    let cat = &ratingtable::CATALOGUE;
    let existing = ecad_model::registry::styles::rows(doc, cat).into_iter().find(|r| r.name.eq_ignore_ascii_case(&w.name)).map(|r| r.id);
    let id = existing.clone().unwrap_or_else(|| StyleRef::Own(ids.fresh::<u128>()));
    let before = ecad_model::registry::styles::record(doc, w.layer, cat.catalogue, &id).cloned();
    let mut rec = before.clone().unwrap_or_else(|| StyleRecord::new(w.name.clone(), ecad_model::objects::styles::StyleBody::empty(cat.catalogue)));
    if rec.name.is_none() && existing.is_none() {
        rec.name = ecad_model::objects::styles::StyleName::new(&w.name).ok();
    }
    let mut set = vec![(ratingtable::ROWS.to_string(), Some(w.csv.clone()))];
    if let Some(src) = &w.source {
        set.push((ratingtable::SOURCE.to_string(), Some(src.clone())));
    }
    let rec = styles::with_fields(cat, Some(&rec), None, &set)?;
    styles::check_record(doc, cat, &id, w.layer, &rec)?;
    let rows = data.rows.len();
    let label = format!("Rating table {}: {rows} row{}", w.name, if rows == 1 { "" } else { "s" });
    let ops = if before.as_ref() == Some(&rec) {
        Vec::new()
    } else {
        vec![Op::SetStyle { layer: w.layer, catalogue: cat.catalogue, id: id.clone(), before, after: Some(rec) }]
    };
    Ok(TablePlan { ops, id, rows, odd: data.odd(), label })
}

/// The wire or cable a result is for, in words with its id.
///
/// Untagged, so each keeps its keys (`wire` or `cable`, each with `id`).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(untagged)]
pub enum RatingSubject {
    /// A panel wire.
    Wire {
        /// Its words (`wire 12`).
        wire: String,
        /// The wire.
        id: WireId,
    },
    /// A cable.
    Cable {
        /// Its words (`-W01`).
        cable: String,
        /// The cable.
        id: CableId,
    },
}

impl RatingSubject {
    fn of(doc: &Document, s: RatedSubject) -> RatingSubject {
        match s {
            RatedSubject::Wire(id) => RatingSubject::Wire { wire: s.words(doc), id },
            RatedSubject::Cable(id) => RatingSubject::Cable { cable: s.words(doc), id },
        }
    }
}

/// A datasheet rating: the rated current at its reference temperature.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq)]
pub struct RatedAt {
    /// The rated current (A).
    pub amps: f64,
    /// Its reference temperature (\°C).
    pub at: f64,
}

/// A rating table's value: the capacity for the size and method.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TableValue {
    /// The capacity (A).
    pub amps: f64,
    /// The cross-section (mm\²).
    pub size: f64,
    /// The installation method.
    pub method: String,
}

/// The rating table used.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct TableUsed {
    /// Its name.
    pub name: String,
    /// Where its values come from.
    pub source: String,
}

/// One factor of a result.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FactorRow {
    /// `panel`, `bundling`, `ambient` or `grouping`.
    pub name: String,
    /// The factor.
    pub factor: f64,
    /// Its input (`40 \°C`, `3 on tray`, `0.80`).
    pub input: String,
    /// Where the input came from, in words.
    pub from: String,
}

/// The device a result is checked against.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ProtectingDevice {
    /// Its tag (`-Q01`, `-F01:3`); `the incoming supply`, or a potential's name, for a supply on no page that says what it is
    /// protected at.
    pub tag: String,
    /// Its In (A), when its rating reads.
    #[serde(rename = "in", deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub amps: Option<f64>,
    /// Named by `protected_by` or found by the trace.
    pub how: circuits::trace::How,
    /// The devices that feed it at once, when it is more than one: `in` is theirs added up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub together: Vec<String>,
}

/// The current a wire or cable is sized for.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SizedFor {
    /// In (A) of the device upstream, or of those that feed it at once added up, but where the two below say why it is less.
    pub amps: f64,
    /// The protective devices it feeds, and nothing else, from a DC power supply: their In added up counts, not all the
    /// supply can give. The first few, when there are many.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breakers: Vec<String>,
    /// The circuits it is the return of, whose In added up counts, never more than their supply can give. The first few,
    /// when there are many.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub return_of: Vec<String>,
    /// How many conductors between the same two places share the current, itself among them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_parallel: Option<usize>,
    /// They are taken to share it equally, as a size or a length of one is not known.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub taken_as_equal: bool,
}

impl SizedFor {
    fn of(l: &circuits::upstream::Limit) -> Self {
        SizedFor {
            amps: l.amps,
            breakers: l.breakers.iter().flat_map(|b| b.first.iter().map(|(_, tag)| tag.clone())).collect(),
            return_of: l.back.iter().flat_map(|b| b.first.iter().map(|(_, tag)| tag.clone())).collect(),
            in_parallel: l.share.map(|s| s.among),
            taken_as_equal: l.share.is_some_and(|s| s.taken_as_equal),
        }
    }
}

/// The current drawn through it (the design current, Ib).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct CurrentRow {
    /// The current (A).
    pub amps: f64,
    /// Typed on the subject, or from Power.
    pub from: circuits::load::LoadFrom,
    /// As shown: `2 A`; `at least 2 A` when a load's current is not known.
    pub shown: String,
    /// What it is: `typed`, `from Power`, `known loads only`.
    pub why: String,
    /// The net all of whose current it counts, as which way the wire is fed is not known: never less than its own.
    /// Empty for a net with no number, potential or name.
    pub all_of: Option<String>,
    /// The most it can carry with the contacts in parallel with it closed too, which is more than its own loads draw. Its
    /// share is not known, as it depends on the resistances. `whole` false: it can be more, as a load has no current.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<Beside>,
}

/// A wire's or cable's volt drop.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct VoltdropRow {
    /// The drop (V).
    pub volts: f64,
    /// The drop (%).
    pub percent: f64,
    /// The drop as shown (`2.1 %`; `at least 8.0 %` on the known loads only).
    pub shown: String,
    /// The length it is worked out for (m), one way.
    pub length: f64,
    /// The current it is worked out for (A).
    pub amps: f64,
    /// What this current is: `typed`, `from Power`; `known loads only` (other loads' current is not known, so the drop
    /// is at least this); `-Q01 rating` (the load is not known, so a cable's protective device's rating stands for it).
    pub why: String,
    /// The line it is the drop of, the worst of a cable on three lines whose loads differ: `L2`, or `L1–L2` for a load between
    /// two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// The current counted in that cable's neutral (A).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutral: Option<f64>,
    /// The limit (%).
    pub limit: f64,
    /// The supply it is worked out on (`400 V 3~`, `24 V DC`).
    pub supply: String,
    /// Where its voltage came from: `set here`, `from L1–L3` (the potentials).
    pub supply_from: String,
}

/// One result as `rating` and `ratings` return it: what the Rating section shows.
///
/// The optional parts are always written, null when there is none.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RatingRow {
    /// The wire or cable.
    pub subject: RatingSubject,
    /// How the rating is found.
    pub basis: ecad_model::objects::wire::Basis,
    /// The datasheet rating.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub rated: Option<RatedAt>,
    /// The rating table's value.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub table_value: Option<TableValue>,
    /// The rating table used.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub table: Option<TableUsed>,
    /// The factors applied.
    pub factors: Vec<FactorRow>,
    /// Iz (A), unrounded.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub iz: Option<f64>,
    /// Iz as shown (`18.8 A`).
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub iz_shown: Option<String>,
    /// The folded line (`18.8 A \≥ 4 A`, `no data`).
    pub summary: String,
    /// The device it is checked against.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub device: Option<ProtectingDevice>,
    /// The current it is sized for by that device.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sized_for: Option<SizedFor>,
    /// The current drawn through it (the design current, Ib).
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub current_drawn: Option<CurrentRow>,
    /// The volt drop of this wire or cable alone.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub voltdrop: Option<VoltdropRow>,
    /// The volt drop added up from the incoming supply to its far end, this one's own counted; from the last power supply or
    /// transformer on the way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_supply: Option<FromSupplyRow>,
    /// With no volt drop: everything that is missing for one, or `return` (counted in its line's figure) or `earth`.
    pub no_voltdrop: Vec<circuits::circuit::NoDrop>,
    /// The cross-section used (mm\²).
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub size: Option<f64>,
    /// The checks it fails.
    pub checks: Vec<crate::checks::Kind>,
}

/// A volt drop added up from the supply.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FromSupplyRow {
    pub percent: f64,
    /// As shown: `2.1 %`; `at least 2.1 %` when something on the way is missing from it.
    pub shown: String,
    /// How many cables are counted in it.
    pub cables: usize,
    /// What is missing: `-W12 has no volt drop`, `3 panel wires have no length`.
    pub missing: Vec<String>,
}

impl FromSupplyRow {
    pub(super) fn of(doc: &Document, d: &circuits::from_supply::Dropped) -> Self {
        FromSupplyRow { percent: d.percent, shown: d.shown(), cables: d.cables, missing: d.why(doc) }
    }
}

/// The volt drop from the supply to what is on the nets `to`.
pub(super) fn from_supply(
    doc: &Document, ctx: &mut circuits::circuit::Context, tree: &circuits::load_tree::LoadTree, to: &std::collections::BTreeSet<ecad_model::NetKey>,
) -> circuits::from_supply::FromSupply {
    use circuits::from_supply::{FromSupply, Own};
    let paths = &Paths::new(doc);
    FromSupply::new(doc, tree, to, &mut |s| {
        let found = ctx.traces.of(paths, s);
        Own::of(Some(&circuits::circuit::evaluate(paths, ctx, s, &found)))
    })
}

/// The results of `subjects`, each with its volt drop from the supply.
fn rated(doc: &Document, subjects: &[RatedSubject]) -> Vec<RatingRow> {
    let doc = &Paths::new(doc);
    let mut ctx = circuits::circuit::Context::new_without_power(doc);
    let tree = circuits::load_tree::tree(doc);
    ctx.set_power(std::sync::Arc::new(circuits::load::NetLoads::of(doc, &tree)));
    let to = subjects.iter().flat_map(|s| circuits::supply::nets_of(doc, *s)).collect();
    let sums = from_supply(doc, &mut ctx, &tree, &to);
    let row = |s: &RatedSubject| {
        let found = ctx.traces.of(doc, *s);
        let r = circuits::circuit::evaluate(doc, &mut ctx, *s, &found);
        let mut row = rating_row(doc, &r);
        row.from_supply = r.has_drop().then(|| sums.of(doc, *s)).flatten().map(|d| FromSupplyRow::of(doc, &d));
        row
    };
    subjects.iter().map(row).collect()
}

/// One result as `ratings` returns it.
pub(crate) fn rating_row(doc: &Document, r: &circuits::circuit::Rating) -> RatingRow {
    RatingRow {
        subject: RatingSubject::of(doc, r.subject),
        basis: r.basis,
        rated: r.rated.map(|(amps, at)| RatedAt { amps, at }),
        table_value: r.table_value.map(|(amps, size, m)| TableValue { amps, size, method: m.to_string() }),
        table: r.table.as_ref().map(|(name, source)| TableUsed { name: name.clone(), source: source.clone() }),
        factors: r
            .factors
            .iter()
            .map(|f| FactorRow { name: f.name.to_string(), factor: f.factor, input: f.input.clone(), from: f.from.words() })
            .collect(),
        iz: r.iz,
        iz_shown: r.iz.map(|x| format!("{} A", circuits::circuit::fmt_amps(x, r.sized_for()))),
        summary: r.summary(),
        device: r.device.as_ref().map(|d| ProtectingDevice {
            tag: d.tag.clone(),
            amps: d.amps,
            how: d.how,
            together: d.together.iter().map(|p| p.tag.clone()).collect(),
        }),
        sized_for: r.limit.as_ref().map(SizedFor::of),
        current_drawn: r.load.map(|l| {
            let on = circuits::circuit::RestsOn::of_loads(l.from, l.whole);
            let shown = on.shown(crate::devices::ratings::dataset::amps_text(l.amps));
            CurrentRow { amps: l.amps, from: l.from, shown, why: on.words(), all_of: r.all_of.clone(), beside: r.beside }
        }),
        from_supply: None,
        no_voltdrop: r.voltdrop.as_ref().err().cloned().unwrap_or_default(),
        voltdrop: r.voltdrop.as_ref().ok().map(|v| VoltdropRow {
            length: v.metres,
            volts: v.volts,
            percent: v.percent,
            shown: v.shown(),
            amps: v.amps,
            why: v.rests_on.words(),
            line: v.line.clone(),
            neutral: v.neutral,
            limit: v.limit,
            supply: v.supply.clone(),
            supply_from: v.supply_from.words(),
        }),
        size: r.size,
        checks: circuits::rows::rows(doc, r).iter().map(|c| c.kind).collect(),
    }
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// A rating key as typed: absent (unchanged), null (cleared) or a value.
type KeyValue = Option<Option<TextOrNumber>>;

/// The keys given, each with its value as text (`None`: cleared).
fn sets_of(given: [(&'static str, &KeyValue); 12]) -> Vec<(&'static str, Option<String>)> {
    given.into_iter().filter_map(|(k, v)| v.as_ref().map(|v| (k, v.as_ref().map(|t| t.text().trim().to_string())))).collect()
}

/// The twelve rating keys of a params struct, with their values.
macro_rules! keys_of {
    ($p:expr) => {
        [
            ("basis", &$p.basis),
            ("manual", &$p.manual),
            ("bundling", &$p.bundling),
            ("current_drawn", &$p.current_drawn),
            ("protected_by", &$p.protected_by),
            ("method", &$p.method),
            ("ambient", &$p.ambient),
            ("grouped", &$p.grouped),
            ("voltage", &$p.voltage),
            ("system", &$p.system),
            ("vd_limit", &$p.vd_limit),
            ("cable_type", &$p.cable_type),
        ]
    };
}

/// One subject of `rating {many}`: a wire or a cable, and the keys to set (null clears a key).
#[derive(Serialize, Deserialize, JsonSchema, Default, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RatingItemParams {
    /// A panel wire: its conductor id or wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<String>,
    /// A cable: its tag or id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// How the rating is found: datasheet, table or manual.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub basis: KeyValue,
    /// The rated current (A) when the basis is manual.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manual: KeyValue,
    /// Panel wires: a factor 0.30 to 1.00, or a circuit count ("3 bunched").
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub bundling: KeyValue,
    /// The current drawn (A): what its loads take together.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub current_drawn: KeyValue,
    /// The protecting device: a tag such as -Q01, -F01:3 for a fuse of a bank, or -X01:F2 for a fuse terminal of a strip;
    /// a power supply (-G01) protects by its output current.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub protected_by: KeyValue,
    /// Cables: the IEC 60364-5-52 installation method.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub method: KeyValue,
    /// Cables: the ambient temperature (°C).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub ambient: KeyValue,
    /// Cables: the circuits grouped, 1 to 20.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub grouped: KeyValue,
    /// Cables: the voltage (V), for the voltage drop.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub voltage: KeyValue,
    /// Cables: ac1, ac3 or dc.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub system: KeyValue,
    /// Cables: the voltage drop limit (%).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub vd_limit: KeyValue,
    /// Cables: the cable type, an id or a name.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub cable_type: KeyValue,
}

/// Sets the rating properties of a panel wire (`wire`), a cable (`cable`) or several (`many`) in one transaction:
/// null clears a key, an absent key is untouched. Or `{location, temperature}` sets a location's panel
/// temperature on its location boxes (null clears it).
#[derive(Serialize, Deserialize, JsonSchema, Default, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RatingParams {
    /// A panel wire: its conductor id or wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<String>,
    /// A cable: its tag or id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// Several subjects at once (at most 500), each `{wire | cable, …}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub many: Option<Bounded<RatingItemParams, 0, MAX_MANY>>,
    /// How the rating is found: datasheet, table or manual.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub basis: KeyValue,
    /// The rated current (A) when the basis is manual.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manual: KeyValue,
    /// Panel wires: a factor 0.30 to 1.00, or a circuit count ("3 bunched").
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub bundling: KeyValue,
    /// The current drawn (A): what its loads take together.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub current_drawn: KeyValue,
    /// The protecting device: a tag such as -Q01, -F01:3 for a fuse of a bank, or -X01:F2 for a fuse terminal of a strip;
    /// a power supply (-G01) protects by its output current.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub protected_by: KeyValue,
    /// Cables: the IEC 60364-5-52 installation method.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub method: KeyValue,
    /// Cables: the ambient temperature (°C).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub ambient: KeyValue,
    /// Cables: the circuits grouped, 1 to 20.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub grouped: KeyValue,
    /// Cables: the voltage (V), for the voltage drop.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub voltage: KeyValue,
    /// Cables: ac1, ac3 or dc.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub system: KeyValue,
    /// Cables: the voltage drop limit (%).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub vd_limit: KeyValue,
    /// Cables: the cable type, an id or a name.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub cable_type: KeyValue,
    /// A location (such as +CAB1) whose panel temperature is set, with `temperature`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// With `location`: the panel temperature (°C), or null to clear it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub temperature: KeyValue,
}

/// Creates or replaces a rating table from CSV text (`{name, source?, csv, layer?}`, one transaction), reads one
/// from a CSV file (`{import, name?, source?}`), or writes one to a CSV file (`{export, name?}`).
#[derive(Serialize, Deserialize, JsonSchema, Default, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RatingtableParams {
    /// The table's name (default: the imported file's name, or "Rating table"); with `export`, the
    /// table to write (default: the one chosen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Where the values come from (at most 200 characters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The rows, as CSV.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csv: Option<String>,
    /// Project (the default) or standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<crate::commands::input::Said<StyleLayer>>,
    /// Read the rows from this CSV file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<String>,
    /// Write the table to this CSV file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<String>,
}

/// The rating results the panel shows, a page at a time. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RatingsParams {
    /// Only this panel wire: its conductor id or wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<String>,
    /// Only this cable: its tag or id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// Skip this many (the `next` of the last call).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u64>,
}

impl RatingItemParams {
    fn item(&self) -> RatingItem {
        RatingItem { wire: self.wire.clone(), cable: self.cable.clone(), sets: sets_of(keys_of!(self)) }
    }
}

impl RatingParams {
    /// The parameters for wire or cable `s`, with no keys yet.
    pub fn of(s: RatedSubject) -> RatingParams {
        match s {
            RatedSubject::Wire(c) => RatingParams { wire: Some(c.hex()), ..RatingParams::default() },
            RatedSubject::Cable(k) => RatingParams { cable: Some(k.hex()), ..RatingParams::default() },
        }
    }

    /// The parameters that set a location's panel temperature (`None`: clear it).
    pub fn temperature(location: &str, value: Option<TextOrNumber>) -> RatingParams {
        RatingParams { location: Some(location.to_string()), temperature: Some(value), ..RatingParams::default() }
    }

    /// Set rating key `key` (one of [`KEYS`]) to `value` (`None`: clear it); false for a key that is not one.
    pub fn set(&mut self, key: &str, value: Option<TextOrNumber>) -> bool {
        let slot = match key {
            "basis" => &mut self.basis,
            "manual" => &mut self.manual,
            "bundling" => &mut self.bundling,
            "current_drawn" => &mut self.current_drawn,
            "protected_by" => &mut self.protected_by,
            "method" => &mut self.method,
            "ambient" => &mut self.ambient,
            "grouped" => &mut self.grouped,
            "voltage" => &mut self.voltage,
            "system" => &mut self.system,
            "vd_limit" => &mut self.vd_limit,
            "cable_type" => &mut self.cable_type,
            _ => return false,
        };
        *slot = Some(value);
        true
    }

    fn single(&self) -> RatingItem {
        RatingItem { wire: self.wire.clone(), cable: self.cable.clone(), sets: sets_of(keys_of!(self)) }
    }

    /// The parameters given besides `location` and `temperature`, in name order.
    fn others(&self) -> Vec<&'static str> {
        let mut given: Vec<&'static str> = [("cable", self.cable.is_some()), ("many", self.many.is_some()), ("wire", self.wire.is_some())]
            .into_iter()
            .filter(|g| g.1)
            .map(|g| g.0)
            .collect();
        given.extend(self.single().sets.iter().map(|(k, _)| *k));
        given.sort_unstable();
        given
    }
}

impl RatingParams {
    /// A location's panel temperature as given: the location and the value (`None`: cleared).
    fn location_temperature(&self, loc: &str) -> Result<(String, Option<String>), CmdError> {
        let typed = loc.trim().to_string();
        if typed.is_empty() {
            return Err(CmdError::refused("`location` names a location, such as +CAB1."));
        }
        if let Some(k) = self.others().first() {
            return Err(CmdError::refused(format!("{k} is not a location rating key; give `temperature`.")));
        }
        let after = match &self.temperature {
            Some(None) => None,
            Some(Some(t)) => Some(check_temperature(&t.text())?),
            None => return Err(CmdError::refused("Give `temperature` (\u{b0}C), or null to clear it.")),
        };
        Ok((typed, after))
    }
}

/// What `rating` answers: the wires and cables it set, or a location's panel temperature. What they are rated at rests on the
/// whole project's loads: `ratings` works it out.
///
/// Untagged, so each keeps its keys (`set` only in `Set`, `location` only in `Location`).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum RatingReply {
    /// Wires or cables given their inputs.
    Set {
        /// Whether anything changed.
        changed: bool,
        /// The wires and cables named (the first 200); `ratings` gives their results.
        set: Vec<RatingSubject>,
    },
    /// A location's panel temperature set.
    Location {
        /// Whether anything changed.
        changed: bool,
        /// The location.
        location: String,
        /// How many of its boxes carry it.
        boxes: usize,
        /// The temperature (\°C) as stored (null: cleared).
        #[serde(deserialize_with = "Option::deserialize")]
        #[schemars(required)]
        temperature: Option<String>,
    },
}
impl Reply for RatingReply {}

/// `rating`.
pub enum Rating {}
impl Request for Rating {
    const ID: &'static str = "rating";
    type Params = RatingParams;
    type Reply = RatingReply;
}

impl Generic for Rating {
    const TITLE: &'static str = "Rating";

    fn check(p: &RatingParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        match &p.location {
            Some(loc) => p.location_temperature(loc).map(|_| ()),
            None if p.temperature.is_some() => Err(not_a_key("temperature")),
            None => Ok(()),
        }
    }

    fn run(p: RatingParams, cx: &mut Cx<'_>) -> Result<Outcome<RatingReply>, CmdError> {
        Self::check(&p, cx.registry)?;
        if let Some(loc) = &p.location {
            let (typed, after) = p.location_temperature(loc)?;
            let planned = plan_temperature(cx.doc, &typed, after.as_deref())?;
            let changed = !planned.ops.is_empty();
            let answer = RatingReply::Location { changed, location: planned.location, boxes: planned.boxes, temperature: after };
            return Ok(Outcome::edit_if_any(planned.label, planned.ops, answer));
        }
        let items: Vec<RatingItem> = match &p.many {
            Some(many) => many.0.iter().map(RatingItemParams::item).collect(),
            None => vec![p.single()],
        };
        let planned = plan_rating(cx.doc, &items)?;
        let changed = !planned.ops.is_empty();
        let set = planned.subjects.iter().take(PAGE).map(|s| RatingSubject::of(cx.doc, *s)).collect();
        Ok(Outcome::edit_if_any(planned.label, planned.ops, RatingReply::Set { changed, set }))
    }
}

impl RatingtableParams {
    /// Refuse a call that gives neither rows nor a file, or both.
    fn source_given(&self) -> Result<(), CmdError> {
        if self.export.is_some() {
            return Ok(());
        }
        match (&self.import, &self.csv) {
            (Some(_), Some(_)) => Err(CmdError::refused("Give `csv` or `import`, not both.")),
            (None, None) => Err(CmdError::refused("Give `csv` (the rows), `import` (a CSV file) or `export` (a CSV file).")),
            _ => Ok(()),
        }
    }
}

/// What `ratingtable` answers: the table written, or the file it was exported to.
///
/// Untagged, so each keeps its keys (`exported` only in `Exported`).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(untagged)]
pub enum RatingtableReply {
    /// Written to a CSV file.
    Exported {
        /// The file.
        exported: String,
        /// How many rows.
        rows: usize,
    },
    /// Created or replaced.
    Written {
        /// Its style id.
        id: String,
        /// Its name.
        name: String,
        /// How many rows.
        rows: usize,
        /// Whether anything changed.
        changed: bool,
        /// What reads oddly in the rows, in words.
        #[serde(deserialize_with = "Option::deserialize")]
        #[schemars(required)]
        odd: Option<String>,
    },
}
impl Reply for RatingtableReply {}

/// `ratingtable`.
pub enum Ratingtable {}
impl Request for Ratingtable {
    const ID: &'static str = "ratingtable";
    type Params = RatingtableParams;
    type Reply = RatingtableReply;
}

impl Generic for Ratingtable {
    const TITLE: &'static str = "Rating Table";
    const PAGES: Pages = Pages::ReadAnywhere;
    const IO: Io = Io { reads: &[("import", Read::Bytes(crate::devices::ratings::dataset::MAX_BYTES))], writes: &["export"] };

    fn check(p: &RatingtableParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        p.source_given()
    }

    fn run(p: RatingtableParams, cx: &mut Cx<'_>) -> Result<Outcome<RatingtableReply>, CmdError> {
        let trim = |v: &Option<String>| v.as_deref().map(|t| t.trim().to_string());
        let name = trim(&p.name);
        if let Some(exported) = trim(&p.export) {
            let t = export_table(cx.doc, name.as_deref())?;
            let mut out = Outcome::answer(RatingtableReply::Exported { exported, rows: t.data.rows.len() });
            out.writes.push(("export", crate::devices::ratings::dataset::to_csv(&t.data).into_bytes()));
            return Ok(out);
        }
        p.source_given()?;
        let (csv, from_file) = match (trim(&p.import), p.csv) {
            (Some(path), _) => {
                let bytes = match cx.read.get("import") {
                    Some(Ok(Got::Bytes(b))) => b,
                    Some(Err(e)) => return Err(CmdError::refused(format!("Could not read {path}: {e}"))),
                    Some(Ok(Got::Standard(_))) | None => return Err(CmdError::refused(format!("Could not read {path}"))),
                };
                if bytes.len() > crate::devices::ratings::dataset::MAX_BYTES {
                    return Err(too_big());
                }
                let text = String::from_utf8(bytes.clone())
                    .map_err(|_| CmdError::refused(format!("Could not read {path} as text: stream did not contain valid UTF-8")))?;
                (text, Some(path))
            }
            (None, c) => (c.unwrap_or_default(), None),
        };
        let default_name = from_file
            .as_deref()
            .and_then(|f| std::path::Path::new(f).file_stem().and_then(|s| s.to_str()))
            .map(str::to_string)
            .unwrap_or_else(|| "Rating table".to_string());
        let w = TableWrite { csv, name: name.unwrap_or(default_name), source: trim(&p.source), layer: StyleLayer::Project };
        // The rows, name and source are checked before the layer (as before).
        check_table(&w)?;
        let w = TableWrite { layer: p.layer.map_or(StyleLayer::Project, |l| l.0), ..w };
        let plan = plan_table(cx.doc, cx.ids, &w)?;
        let changed = !plan.ops.is_empty();
        let answer = RatingtableReply::Written { id: plan.id.text(), name: w.name, rows: plan.rows, changed, odd: plan.odd };
        Ok(Outcome::edit_if_any(plan.label, plan.ops, answer))
    }
}

/// What `ratings` answers: a page of results.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RatingsReply {
    /// The results on this page (at most 200).
    pub ratings: Vec<RatingRow>,
    /// How many there are in all.
    pub total: usize,
    /// The `from` of the next page (null: this is the last).
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    pub next: Option<usize>,
}
impl Reply for RatingsReply {}

/// `ratings`.
pub enum Ratings {}
impl Request for Ratings {
    const ID: &'static str = "ratings";
    type Params = RatingsParams;
    type Reply = RatingsReply;
}

impl Generic for Ratings {
    const TITLE: &'static str = "Ratings";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: RatingsParams, cx: &mut Cx<'_>) -> Result<Outcome<RatingsReply>, CmdError> {
        let from = usize::try_from(p.from.unwrap_or(0)).unwrap_or(usize::MAX);
        let doc = cx.doc;
        let ctx = circuits::circuit::Context::new_without_power(doc);
        let subjects: Vec<RatedSubject> = if p.wire.is_some() || p.cable.is_some() {
            subjects_of(doc, p.wire.as_deref(), p.cable.as_deref())?
        } else {
            circuits::circuit::subjects(doc, &ctx)
        };
        let total = subjects.len();
        let page: Vec<RatedSubject> = subjects.into_iter().skip(from).take(PAGE).collect();
        let ratings = rated(doc, &page);
        let next = (from.saturating_add(PAGE) < total).then_some(from.saturating_add(PAGE));
        Ok(Outcome::answer(RatingsReply { ratings, total, next }))
    }
}
