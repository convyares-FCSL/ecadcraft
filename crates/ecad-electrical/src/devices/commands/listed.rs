//! What `symbols`, `devices` and `deviceprops` answer: the starter symbols, and the devices with their properties.

use crate::circuits::paths::Paths;
use crate::devices::json::devices;
use crate::devices::*;

/// `symbols`' answer: the starter symbols and the devices that match.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct SymbolsReply {
    /// The starter symbols.
    pub symbols: Vec<SymbolRow>,
    /// The devices, at most [`MAX_LISTED`].
    pub devices: Vec<DeviceRow>,
    /// How many more devices match, when some are left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<usize>,
}

impl crate::commands::run::Reply for SymbolsReply {}

/// A starter symbol as `symbols` lists it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct SymbolRow {
    /// Its key (what `place` takes).
    pub key: String,
    /// Its name.
    pub name: String,
    /// Other words it is found by.
    pub aliases: Vec<String>,
    /// The tag prefix a new device of it gets (`-K`).
    pub prefix: String,
    /// Its connection points' labels.
    pub connection_points: Vec<String>,
    /// Its size, [width, height].
    #[serde(rename = "box")]
    pub size: [f64; 2],
    /// Whether it can join a device as another symbol of it.
    pub joinable: bool,
}

/// A device as `symbols` lists it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct DeviceRow {
    /// The device.
    pub device: DeviceId,
    /// Its tag, in words.
    pub tag: String,
    /// Its description.
    pub description: String,
    /// How many symbols it has.
    pub representations: usize,
    /// The pages it is drawn on, by position.
    pub pages: Vec<usize>,
}

/// `symbols {query?}`'s result: of the built-in symbols those that the project draws, as it draws them.
pub(crate) fn symbols(doc: &Document, query: Option<&str>) -> SymbolsReply {
    let q = query.unwrap_or("");
    let symbols = symbols::project::search(doc, q)
        .into_iter()
        .filter_map(|s| {
            let drawn = symbols::drawn::drawn(doc, s).ok()?;
            let (w, h) = drawn.size(s);
            Some(SymbolRow {
                key: s.key.to_string(),
                name: drawn.name.to_string(),
                aliases: s.aliases.to_vec(),
                prefix: format!("-{}", prefix_for(doc, s)),
                connection_points: drawn.labels(),
                size: [w, h],
                joinable: s.joinable(),
            })
        })
        .collect();
    let found = if q.trim().is_empty() { devices(doc, None) } else { devices(doc, Some(q)) };
    let more = found.len().saturating_sub(MAX_LISTED);
    let devices = found
        .into_iter()
        .take(MAX_LISTED)
        .map(|c| DeviceRow {
            device: c,
            tag: tag_words(doc, c),
            description: description(doc, c),
            representations: doc.representations_of(Subject::Device(c)).count(),
            pages: page_numbers(doc, c),
        })
        .collect();
    SymbolsReply { symbols, devices, more: (more > 0).then_some(more) }
}

/// `devices`' answer: the devices that match.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct DevicesReply {
    /// The devices, at most [`MAX_LISTED`].
    pub devices: Vec<DeviceProps>,
    /// How many more match, when some are left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<usize>,
}

impl crate::commands::run::Reply for DevicesReply {}

/// `devices {tag?}`'s result.
pub(crate) fn devices_listed(doc: &Document, query: Option<&str>) -> DevicesReply {
    let found = devices(doc, query);
    let more = found.len().saturating_sub(MAX_LISTED);
    let devices = found.into_iter().take(MAX_LISTED).map(|c| device_props(doc, c)).collect();
    DevicesReply { devices, more: (more > 0).then_some(more) }
}

/// A device's properties, as `deviceprops` answers and `devices` lists them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct DeviceProps {
    /// The device.
    pub device: DeviceId,
    /// Its tag with its state.
    pub tag: ecad_model::naming::tag::TagSlot,
    /// Its tag as drawn (a provisional one with its `?`).
    pub tag_shown: Option<String>,
    /// Its description.
    pub description: Option<String>,
    /// Its manufacturer.
    pub manufacturer: Option<String>,
    /// Its part number.
    pub manufacturer_part_no: Option<String>,
    /// Its location, as its tag.
    pub location: Option<String>,
    /// Its location as stored.
    pub location_key: Option<String>,
    /// Its function, as its tag.
    pub function: Option<String>,
    /// Its function as stored.
    pub function_key: Option<String>,
    /// The location it shows (its own, or what a box, page or the project gives it).
    pub location_shown: Option<String>,
    /// Where that location comes from (`device`, `override`, `box`, `page`, `project`, `none`).
    pub location_from: String,
    /// Its symbols, in page order.
    pub representations: Vec<DeviceSymbol>,
    /// Its connection points, each with its ID and label: what `connectpoints` and `nets` take.
    pub connection_points: Vec<DevicePoint>,
    /// The rating fields it takes.
    pub rating_fields: Vec<RatingFieldRow>,
    /// Its user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
}

impl crate::commands::run::Reply for DeviceProps {}

/// One connection point of a device.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct DevicePoint {
    /// The connection point.
    pub connection_point: ecad_model::ConnectionPointId,
    /// Its label (`A1`).
    pub label: String,
}

/// One symbol of a device.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct DeviceSymbol {
    /// The symbol.
    pub representation: RepresentationId,
    /// Its page.
    pub page: PageId,
    /// The page's position in the book.
    pub page_number: Option<usize>,
    /// What it is for the device.
    pub role: ecad_model::Role,
    /// The symbol it was placed from: a starter's key, or a project symbol's key (else its name).
    pub symbol: Option<String>,
    /// Its connection points' labels.
    pub connection_points: Vec<String>,
    /// The location a box or page there proposes.
    pub context: Option<String>,
    /// Its own location (an override).
    pub location: Option<String>,
    /// Its part type's word.
    #[serde(rename = "type")]
    pub kind: String,
}

/// A rating field: what an agent reads before writing one with `setprop`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct RatingFieldRow {
    /// Its `setprop` key.
    pub key: String,
    /// Its label.
    pub label: String,
    /// Where its value comes from.
    pub source: RatingSource,
    /// Its type's word.
    #[serde(rename = "type")]
    pub kind: String,
    /// Its unit.
    pub unit: String,
    /// An example it reads.
    pub example: String,
    /// Its choices, for a choice field.
    pub choices: Vec<String>,
    /// Its value as shown (none: not set).
    pub value: Option<String>,
    /// What the rest of a motor's plate and its supply give for it when it is not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worked_out: Option<String>,
}

/// Where a rating field's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RatingSource {
    /// What the device is: from its symbol, or changed by a person.
    Kind,
    /// The nameplate.
    Nameplate,
    /// The design.
    Design,
    /// The datasheet.
    Datasheet,
}

/// Device `c`'s properties.
pub(crate) fn device_props(doc: &Document, c: DeviceId) -> DeviceProps {
    let comp = doc.devices().get(&c).cloned().unwrap_or_default();
    let order: BTreeMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i + 1)).collect();
    let mut boxes = crate::locations::BoxCache::default();
    let mut reps: Vec<(usize, RepresentationId, DeviceSymbol)> = doc
        .representations_of(Subject::Device(c))
        .map(|(rid, r)| {
            let labels: Vec<String> = shown_connection_points(doc, c, r).iter().map(|(t, _)| label_of(doc, *t)).collect();
            let n = order.get(&r.page).copied().unwrap_or(usize::MAX);
            let symbol = DeviceSymbol {
                representation: rid,
                page: r.page,
                page_number: order.get(&r.page).copied(),
                role: r.role,
                // A starter by its key; a project symbol by its own key, else its name.
                symbol: rep_starter(doc, r).map(|s| s.key.to_string()).or_else(|| {
                    crate::devices::tags::rep_definition(doc, r)
                        .map(|(d, _)| crate::symbols::project::registry_key(d).unwrap_or_else(|| d.name.to_string()))
                }),
                connection_points: labels,
                context: crate::locations::rep_context(doc, r, &mut boxes).value,
                location: crate::locations::rep_location(doc, c, r).value,
                kind: crate::symbols::reps::rep_type(doc, r).word().to_string(),
            };
            (n, rid, symbol)
        })
        .collect();
    reps.sort_by_key(|(n, rid, _)| (*n, *rid));
    // A function or location shows its tag; its stored value is `<key>_key`.
    let shown = |key: &str| comp.value(key).map(|x| crate::locations::designations::display(doc, key, &x));
    let loc = crate::locations::resolve_with(doc, c, &mut boxes);
    DeviceProps {
        device: c,
        user_fields: crate::user_fields::rows(doc, ecad_model::objects::user::object_of(&comp.device_type), &comp.user),
        tag_shown: crate::devices::tags::tag_shown_of(doc, c),
        description: shown("description"),
        manufacturer: shown("manufacturer"),
        manufacturer_part_no: shown("manufacturer_part_no"),
        location: shown("location"),
        location_key: comp.value("location"),
        function: shown("function"),
        function_key: comp.value("function"),
        location_shown: loc.value,
        location_from: loc.source.word().to_string(),
        representations: reps.into_iter().map(|(_, _, x)| x).collect(),
        connection_points: doc.connection_points_of(c).map(|(t, _)| DevicePoint { connection_point: t, label: label_of(doc, t) }).collect(),
        rating_fields: rating_fields(&comp.device_type, crate::circuits::motor_figures::of(&Paths::new(doc), c)),
        tag: comp.tag,
    }
}

/// The rating fields a device takes, each with its `setprop` key, label, source, type, unit,
/// an example it reads, its choices and value as shown (none when not set); `figures` a motor's worked out.
fn rating_fields(t: &ecad_model::DeviceType, figures: Option<crate::circuits::motor_figures::Figures>) -> Vec<RatingFieldRow> {
    use ecad_model::objects::devices::{FieldSource, RATING_OF_PREFIX};
    let filled = figures.map(|f| ecad_model::DeviceType::Motor(f.motor));
    t.rating_fields()
        .map(|f| RatingFieldRow {
            key: format!("{RATING_OF_PREFIX}{}", f.word),
            label: f.label.to_string(),
            source: match f.source {
                FieldSource::Kind => RatingSource::Kind,
                FieldSource::Plate => RatingSource::Nameplate,
                FieldSource::Design => RatingSource::Design,
                FieldSource::Datasheet => RatingSource::Datasheet,
            },
            kind: f.ty.word().to_string(),
            unit: f.ty.unit().to_string(),
            example: f.ty.example().to_string(),
            choices: f.ty.choices().iter().map(|c| (*c).to_string()).collect(),
            value: (f.get)(t),
            worked_out: if (f.get)(t).is_none() { filled.as_ref().and_then(|x| (f.get)(x)) } else { None },
        })
        .collect()
}
