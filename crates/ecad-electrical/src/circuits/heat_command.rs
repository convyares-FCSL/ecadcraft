//! `heat`: Power ▸ Heat as a command. Every enclosure's heat loss against its capacity, or one
//! enclosure with its heat sources, free faces, coolers and heaters. Reads only.

use ecad_model::{Document, EnclosureId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::panel::heat::{ClimateDevice, EnclosureBudget, NotCounted, UaFrom, budgets};

/// Each enclosure's heat budget: the heat loss of its devices against its capacity, what it can lose at its inside
/// limit; or one enclosure with its heat sources, the faces counted, its coolers and heaters and its heater need.
/// Every value is worked from what the user typed: devices' heat losses, the enclosure's heat
/// transfer, coolers' and heaters' figures. Its coolers are taken as running all the time: a thermostat is not worked out.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct HeatParams {
    /// One enclosure, by its location tag (`+CAB1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<String>,
}

/// One enclosure's card.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct EnclosureRow {
    /// Its location tag (`+CAB1`).
    pub enclosure: String,
    /// Its outer size and installation: `800 × 1200 × 300, wall`.
    pub size: String,
    /// The heat loss of its devices and other loads together, watts.
    pub heat_loss: f64,
    /// A load past one of its supplies or breakers has no known current: `heat_loss`, `load` and `inside` are at least this.
    pub at_least: bool,
    /// Its capacity, watts: what it can lose at its inside limit; none without a heat transfer, or with a limit not
    /// above its ambient.
    pub capacity: Option<f64>,
    /// Its load: the heat loss over the capacity, percent.
    pub load: Option<f64>,
    /// Its mean inside air temperature, °C.
    pub inside: Option<f64>,
    /// It may be cooler than `inside`: its cooling power is more than the heat, and is not stated for a cooler inside.
    pub inside_or_below: bool,
    pub ambient: f64,
    pub limit: f64,
    /// Its free surface, m².
    pub area: f64,
    /// What its surface loses per kelvin, W/K.
    pub ua: Option<f64>,
    /// The heat-transfer entry it uses (`Sheet steel · 5.5 W/m²K`), `typed`, or none.
    pub transfer: Option<String>,
    /// Its surface's, fans' and heat exchangers' W/K together.
    pub conductance: Option<f64>,
    /// The heating it needs, watts, when heated.
    pub heater_needed: Option<f64>,
    /// Its heaters' power together, watts.
    pub heating: f64,
    /// Its devices, those not placed yet and those with no heat loss typed.
    pub devices: usize,
    pub not_placed: usize,
    pub no_heat_loss: usize,
    /// `ok`, `above <n> %`, `over`, `limit not above ambient`, `no heat transfer`, `heater short`, `no load data`.
    pub check: String,
}

/// One heat source row.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct HeatSourceRow {
    pub device: String,
    /// `plate`, `door`, `not placed`.
    pub placed: String,
    /// Its heat loss at rated load, watts.
    pub rated_heat_loss: Option<f64>,
    /// Its load, percent.
    pub load: Option<f64>,
    /// `fixed`, `× load`, `× load²`.
    pub scaling: String,
    /// Its heat loss at its present load, watts.
    pub heat_loss: f64,
    /// A load past it has no known current: `load` and `heat_loss` are at least this.
    pub at_least: bool,
    /// `no heat loss typed`, `from efficiency`, or empty.
    pub note: String,
}

/// One device that cools or heats the enclosure.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ClimateRow {
    pub device: String,
    /// `fan`, `filter_fan`, `heater`, `air_conditioner`, `heat_exchanger` or `custom`.
    pub kind: String,
    /// What it removes for each kelvin the inside is above the ambient, W/K.
    pub per_kelvin: Option<f64>,
    /// The cooling power counted, W.
    pub cooling: Option<f64>,
    /// The heater power counted, W.
    pub heating: Option<f64>,
    /// Why it is not counted (`no airflow typed`); empty when all of it is.
    pub not_counted: String,
}

/// What `heat` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct HeatReply {
    pub enclosures: Vec<EnclosureRow>,
    /// With `enclosure`: its heat sources.
    pub sources: Vec<HeatSourceRow>,
    /// With `enclosure`: the faces counted and their m².
    pub faces: Vec<(String, f64)>,
    /// With `enclosure`: each device in it that cools or heats, and what of it is counted.
    pub climate: Vec<ClimateRow>,
    /// With `enclosure`: each load typed for it that is no device: what it is and its heat loss (W).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_loads: Vec<(String, f64)>,
}
impl Reply for HeatReply {}

/// `heat`: the enclosures' heat budgets.
pub enum Heat {}
impl Request for Heat {
    const ID: &'static str = "heat";
    type Params = HeatParams;
    type Reply = HeatReply;
}

/// Enclosure `e`'s location tag.
pub fn enclosure_tag(doc: &Document, e: EnclosureId) -> String {
    let loc = doc.enclosures().get(&e).map(|x| x.location);
    loc.and_then(|l| doc.project().location_designation(l)).unwrap_or_else(|| e.hex())
}

/// The check word of `b`, the warn level a share.
pub fn check_word(b: &EnclosureBudget, warn: f64) -> String {
    if b.limit_out_of_reach() {
        return "limit not above ambient".into();
    }
    if b.ua.is_none() {
        return "no heat transfer".into();
    }
    match b.load() {
        Some(u) if u > 1.0 => return "over".into(),
        Some(u) if u > warn => return format!("above {} %", (warn * 100.0).round()),
        _ => {}
    }
    if b.heater_needed().is_some_and(|n| b.heating() < n) {
        return "heater short".into();
    }
    if b.at_least() {
        return "no load data".into();
    }
    "ok".into()
}

/// Enclosure `b`'s card, `warn` the warn level as a share: what the `heat` command answers and Project ▸
/// Power ▸ Heat shows.
pub fn row(doc: &Document, b: &EnclosureBudget, warn: f64) -> EnclosureRow {
    let e = doc.enclosures().get(&b.enclosure);
    let size = e.map_or_else(String::new, |e| {
        let n = |v: ecad_model::geometry::units::Mm| ecad_model::geometry::units::number_text(v.0, "");
        let stand = match e.heat.as_ref().map(|h| h.installation.stand).unwrap_or_default() {
            ecad_model::objects::power::Stand::Wall => "wall",
            ecad_model::objects::power::Stand::FreeStanding => "free-standing",
        };
        format!("{} \u{d7} {} \u{d7} {}, {stand}", n(e.size.width), n(e.size.height), n(e.size.depth))
    });
    EnclosureRow {
        enclosure: enclosure_tag(doc, b.enclosure),
        size,
        heat_loss: b.heat_loss,
        at_least: b.at_least(),
        capacity: b.capacity(),
        load: b.load().map(|u| u * 100.0),
        inside: b.inside(),
        inside_or_below: b.or_below(),
        ambient: b.ambient,
        limit: b.limit,
        area: b.area,
        ua: b.ua.as_ref().map(|u| u.0),
        transfer: b.ua.as_ref().map(|(_, from)| match from {
            UaFrom::Typed => "typed".to_string(),
            UaFrom::Entry { name, k } => format!("{name} \u{b7} {k} W/m\u{b2}K"),
        }),
        conductance: b.conductance(),
        heater_needed: b.heater_needed(),
        heating: b.heating(),
        devices: b.sources.len(),
        not_placed: b.not_placed(),
        no_heat_loss: b.no_heat_loss(),
        check: check_word(b, warn),
    }
}

/// One heat source's row: what the `heat` command answers and the heat sources table shows.
pub fn source_row(doc: &Document, s: &crate::panel::heat::HeatSource) -> HeatSourceRow {
    HeatSourceRow {
        device: crate::devices::tags::tag_words(doc, s.device),
        placed: match s.placed {
            Some(face) => face.name().into(),
            None => "not placed".into(),
        },
        rated_heat_loss: s.rated_heat_loss,
        load: s.load.map(|l| l * 100.0),
        scaling: s.scaling.words().into(),
        heat_loss: s.heat_loss,
        at_least: s.at_least,
        note: if s.no_heat_loss() {
            "no heat loss typed".into()
        } else if s.from_efficiency {
            "from efficiency".into()
        } else {
            String::new()
        },
    }
}

/// One cooler's or heater's row.
fn climate_row(doc: &Document, c: &ClimateDevice) -> ClimateRow {
    use ecad_model::Word as _;
    ClimateRow {
        device: crate::devices::tags::tag_words(doc, c.device),
        kind: c.is.kind().word().into(),
        per_kelvin: c.per_kelvin,
        cooling: c.cooling.map(|c| c.0),
        heating: c.heating,
        not_counted: match &c.not_counted {
            Some(NotCounted::NotTyped(f)) => format!("no {} typed", f.iter().map(|f| f.words()).collect::<Vec<_>>().join(" or ")),
            Some(NotCounted::WarmerAmbient(t)) => format!("its cooling power is stated at {t} \u{b0}C ambient, below the enclosure's"),
            None => String::new(),
        },
    }
}

impl Generic for Heat {
    const TITLE: &'static str = "Heat";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: HeatParams, cx: &mut Cx<'_>) -> Result<Outcome<HeatReply>, CmdError> {
        let doc = cx.doc;
        let warn = crate::defaults::power::warn_level(doc);
        let all = budgets(doc);
        let Some(text) = p.enclosure else {
            return Ok(Outcome::answer(HeatReply {
                enclosures: all.iter().map(|b| row(doc, b, warn)).collect(),
                sources: Vec::new(),
                faces: Vec::new(),
                climate: Vec::new(),
                other_loads: Vec::new(),
            }));
        };
        let want = text.trim();
        let b = all
            .iter()
            .find(|b| enclosure_tag(doc, b.enclosure).eq_ignore_ascii_case(want))
            .ok_or_else(|| CmdError::not_found("enclosure", format!("No enclosure at {want}.")))?;
        let sources = b.sources.iter().map(|s| source_row(doc, s)).collect();
        Ok(Outcome::answer(HeatReply {
            enclosures: vec![row(doc, b, warn)],
            sources,
            faces: b.faces.iter().map(|(f, a)| ((*f).to_string(), *a)).collect(),
            climate: b.climate.iter().map(|c| climate_row(doc, c)).collect(),
            other_loads: b.other_loads.clone(),
        }))
    }
}
