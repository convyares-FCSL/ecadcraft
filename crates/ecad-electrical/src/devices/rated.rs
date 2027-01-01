//! What a protective device, a switching device or a supply is rated or set at: from its type, and a transformer from the circuit its points are in.
#![deny(clippy::wildcard_enum_match_arm)]
#![deny(clippy::indexing_slicing)]

use ecad_model::objects::devices::{DeviceType, PowerSupply, Protection};

/// The fields of [`rated_at`] on a protective device: its setting range or its current, and its curve or class.
const RATED_AT: &[&str] = &["curve", "current", "current_range", "trip_class", "class"];

/// One rating for a list: the parts of the rating line that say it (each field's word and its text, `curve B`
/// then `16 A`, or `2.5–4 A` then `class 10`), and the current it sorts by, in amperes (a range's top).
#[derive(Debug, Clone, PartialEq)]
pub struct RatedAt {
    pub parts: Vec<(&'static str, String)>,
    pub amps: Option<f64>,
}

/// What device `c`, a protective device, a switching device or a supply, is rated or set at: one [`RatedAt`], or for a fuse bank one
/// for each different fuse rating and for a protector one for each current its channels are set to. A contactor says its AC-3 current, else its thermal one; a power supply its output
/// current, else its power; a transformer its power, and sorts by its output current. Empty for any other device, and
/// when none of these is set.
pub fn rated_at(doc: &ecad_model::Document, c: ecad_model::DeviceId) -> Vec<RatedAt> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let DeviceType::PowerSupply(PowerSupply::Transformer(_)) = &d.device_type else { return rated_by_type(&d.device_type) };
    let parts: Vec<_> = d.device_type.rating_parts().into_iter().filter(|(word, _)| *word == "apparent_power").collect();
    let amps = crate::circuits::trace::amps_of(doc, c, None);
    if parts.is_empty() { Vec::new() } else { vec![RatedAt { parts, amps }] }
}

/// [`rated_at`] of a device whose type alone says it: every one but a transformer, whose current goes by its points too.
fn rated_by_type(t: &DeviceType) -> Vec<RatedAt> {
    let one = |words: &[&str], amps: Option<f64>| {
        let mut parts = t.rating_parts();
        parts.retain(|(word, _)| words.contains(word));
        Some(RatedAt { parts, amps }).filter(|r| !r.parts.is_empty()).into_iter().collect::<Vec<_>>()
    };
    let bank = match t {
        DeviceType::Protection(Protection::FuseBank(bank)) => bank,
        // Each current its channels are set to, once.
        DeviceType::Protection(Protection::ElectronicProtector(p)) => {
            let mut set: Vec<f64> = p.settings.values().map(|a| a.0).collect();
            set.sort_by(f64::total_cmp);
            set.dedup();
            let at = |a: f64| RatedAt { parts: vec![("current", ecad_model::geometry::units::Amps(a).to_string())], amps: Some(a) };
            return set.into_iter().map(at).collect();
        }
        // With a setting range typed, that says what it is set at.
        DeviceType::Protection(Protection::MotorBreaker(m)) if m.current_range.is_some() => {
            return one(&["current_range", "trip_class"], m.current_range.map(|r| r.high.0));
        }
        DeviceType::Protection(p) => return one(RATED_AT, p.rated_current(None).map(|a| a.0)),
        DeviceType::Switching(s) => {
            let word = if s.ac3_current.is_some() { "ac3_current" } else { "thermal_current" };
            return one(&[word], s.ac3_current.or(s.thermal_current).map(|a| a.0));
        }
        DeviceType::PowerSupply(PowerSupply::Psu(p)) => {
            let word = if p.output_current.is_some() { "current" } else { "power" };
            return one(&[word], p.output_current.map(|a| a.0));
        }
        DeviceType::PowerSupply(PowerSupply::Transformer(_))
        | DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::Busbar(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::General => return Vec::new(),
    };
    let mut out: Vec<RatedAt> = Vec::new();
    for rating in bank.outputs.values() {
        let fuse = Protection::Fuse(ecad_model::objects::devices::SingleFuse { rating: rating.clone(), serves: None });
        for r in rated_by_type(&DeviceType::Protection(fuse)) {
            if !out.contains(&r) {
                out.push(r);
            }
        }
    }
    out
}
