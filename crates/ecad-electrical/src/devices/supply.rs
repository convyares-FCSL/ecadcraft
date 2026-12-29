//! What feeds a device, whether its rating agrees with it, and reading a typed supply.
//!
//! # Semantics
//! - A motor is fed by the supply typed on the potentials its connection points come from
//!   ([`ecad_model::connectivity::supply`]): those of their own nets, else the nearest back through terminals, plugs,
//!   cables, contacts, overload relays, breakers and fuses, by every way. Potentials with no supply, and earths, are left
//!   out; when the supplied ones disagree, its supply is not known and nothing is compared.
//! - What a drive, a soft starter, a transformer or a power supply gives out is not the supply before it. When one of the
//!   ways back comes to its output the supply is not known, though a contactor round it leads on to the lines. A device
//!   ECAD does not know the inside of counts as one, but for a point where it takes its supply.
//! - A three-phase motor's rated voltage is compared with the supply's line-to-line voltage, a
//!   single-phase motor's with its line-to-neutral voltage, or the one between two lines when it is connected
//!   to two, within the project's tolerance
//!   (`rating.supply_tolerance`, percent). No voltage is computed from another: a single-phase motor
//!   on a three-phase supply with no line-to-neutral voltage is a row of its own. A motor on a
//!   supply of the wrong system (three-phase on single-phase, an AC motor on DC, a DC motor on AC) is a row too. The
//!   rated frequency is compared when both it and the supply's are known.
//! - A DC motor's rated voltage is compared with the size of the DC supply's voltage: a negative line feeds it as well.
//! - A motor with no rated voltage is offered the voltage it sees (`suggested_voltage`); the offer
//!   is taken only by the person, never written by itself.
//! - The voltage of a coil, an SSR input, a load, an indicator, a power supply's or transformer's input and a sensor is
//!   compared in the same way ([`mismatch`]): traced back from the points it is supplied at, within the same tolerance. It
//!   sees the voltage of what those points come to: to the neutral, between two lines or over three, or the DC supply's.
//!   Where that can't be told (one line of a three-phase supply and nothing known on the other side) or is not typed,
//!   nothing is compared. A rating in AC on a DC supply, or the reverse, never agrees.
//! - [`read`] reads the typed form: `400/230 V 3~ 50 Hz` fills both voltages of a three-phase
//!   supply, `230 V 1~` a single-phase one, `120/240 V 1~` a split-phase one
//!   (either voltage first: the lower is line-to-neutral), `24 V DC` a DC one, `-15 V DC` a negative one.
//!
//! This module excludes how a way back is found ([`crate::circuits::supply`]).

use crate::circuits::paths::Paths;
use std::collections::BTreeSet;

use ecad_model::Word as _;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::geometry::units::{Current, Hertz, RatedVoltage, Volts};
use ecad_model::objects::devices::{Motor, MotorKind, Operator, PowerSupply};
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, PointRole};

use crate::checks::{Fill, Sentence};
use crate::circuits::supply;
use crate::error::CmdError;
use ecad_model::objects::devices::reading::{decimal, pieces};

/// How far two frequencies may differ, in hertz, and still be the same.
const FREQUENCY_TOLERANCE: f64 = 0.5;

/// A device's supply and the potential it is typed on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fed {
    /// The first potential carrying it, in the table's order.
    pub(crate) potential: String,
    pub(crate) supply: Supply,
    /// The device is single-phase between two of its lines, not from a line to the neutral.
    pub(crate) between_lines: bool,
}

impl Fed {
    /// `supply` alone, on no potential.
    pub(crate) fn by(supply: Supply) -> Fed {
        Fed { potential: String::new(), supply, between_lines: false }
    }

    /// Where an offer comes from: `From L1: 400/230 V 3~ 50 Hz`.
    pub(crate) fn source_words(&self) -> String {
        format!("From {}: {}", self.potential, self.supply)
    }
}

/// What feeds a device, by the way back from its connection points.
#[derive(Debug, Default)]
pub(crate) struct Traced {
    /// The supply, when all that feeds it agrees on one and nothing on the way makes one of its own.
    pub(crate) fed: Option<Fed>,
    /// It comes from a potential left out of the checks.
    pub(crate) left_out: bool,
    /// Nothing drawn says what feeds it: no named potential on the way back, and nothing that makes a supply.
    pub(crate) nowhere: bool,
    /// One way back comes to a return or a neutral.
    returns: bool,
    /// The nets read to tell.
    pub(crate) nets: BTreeSet<ecad_model::NetKey>,
}

/// What feeds motor `c`: the supply typed on the potentials its points come from ([`supply::ways_back`]).
pub(crate) fn traced(doc: &Paths<'_>, c: DeviceId) -> Traced {
    // The earth is the building's, whatever feeds the device.
    let points = doc.connection_points_of(c).filter(|(_, x)| !x.protective_earth);
    let mut traced = traced_from(doc, points.map(|(t, _)| t));
    if let Some(f) = &mut traced.fed {
        f.between_lines = supply::between_lines(doc, c).is_some();
    }
    traced
}

/// What feeds the connection points `points`, one line to the neutral as far as it goes.
fn traced_from(doc: &Paths<'_>, points: impl IntoIterator<Item = ConnectionPointId>) -> Traced {
    let conn = doc.connectivity();
    let wiring = &doc.settings().wiring;
    let back = supply::ways_back(doc, points.into_iter().filter_map(|t| conn.net_of_connection_point(t)));
    let named = || back.named.iter().filter_map(|n| conn.net(*n));
    let left_out = named().any(|n| crate::checks::choice::carries_left_out(doc, n));
    let ids: BTreeSet<ecad_model::PotentialId> =
        named().flat_map(|n| n.potentials.keys().copied().chain(ecad_model::connectivity::wiring::net_potential(doc, n).id)).collect();
    // In the table's order.
    let supplied = wiring.potentials.iter().filter(|p| !matches!(p.kind, Some(PotentialKind::Earth | PotentialKind::Signal)) && ids.contains(&p.id));
    let supplied = supplied.filter_map(|p| Some((p.name.to_string(), p.supply?)));
    let mut fed: Option<Fed> = None;
    let mut one = !back.made;
    for (potential, supply) in supplied {
        match &fed {
            None => fed = Some(Fed { potential, supply, between_lines: false }),
            Some(f) => one &= f.supply == supply,
        }
    }
    let returns = back.named.iter().any(|n| supply::is_return(doc, *n));
    Traced { fed: fed.filter(|_| one), left_out, nowhere: back.named.is_empty() && !back.made, returns, nets: back.passed }
}

/// Why a motor's voltage on a supply is not known or the motor cannot run there.
enum Unseen {
    AcOnDc,
    DcOnAc,
    ThreePhaseOnSingle,
    NoNeutral,
    NoLines,
}

/// The voltage a motor of `kind` sees on `supply`, `between_lines` or not, or why it is not known or cannot run there.
fn seen(kind: MotorKind, Fed { supply, between_lines, .. }: &Fed) -> Result<Volts, Unseen> {
    match (kind, supply) {
        (MotorKind::Dc, Supply::Dc { nominal }) => Ok(Volts(nominal.0.abs())),
        (MotorKind::Dc, Supply::Ac3 { .. } | Supply::Ac1 { .. }) => Err(Unseen::DcOnAc),
        (MotorKind::SinglePhase | MotorKind::ThreePhase, Supply::Dc { .. }) => Err(Unseen::AcOnDc),
        (MotorKind::ThreePhase, Supply::Ac3 { line_to_line, .. }) => Ok(*line_to_line),
        (MotorKind::ThreePhase, Supply::Ac1 { .. }) => Err(Unseen::ThreePhaseOnSingle),
        (MotorKind::SinglePhase, Supply::Ac3 { line_to_line, .. }) if *between_lines => Ok(*line_to_line),
        (MotorKind::SinglePhase, Supply::Ac1 { line_to_line, .. }) if *between_lines => line_to_line.ok_or(Unseen::NoLines),
        (MotorKind::SinglePhase, Supply::Ac3 { line_to_neutral: Some(v), .. } | Supply::Ac1 { line_to_neutral: v, .. }) => Ok(*v),
        (MotorKind::SinglePhase, Supply::Ac3 { line_to_neutral: None, .. }) => Err(Unseen::NoNeutral),
    }
}

/// The voltage a motor of `kind` sees on `fed`, when it is known and the motor can run there.
pub(crate) fn voltage(kind: MotorKind, fed: &Fed) -> Option<Volts> {
    seen(kind, fed).ok()
}

/// The rated voltage to offer a motor that has none: the voltage it sees on its supply, when known.
pub(crate) fn suggested_voltage(motor: &Motor, fed: &Fed) -> Option<Volts> {
    match motor.rated_voltage {
        Some(_) => None,
        None => voltage(motor.kind, fed),
    }
}

/// The project's tolerance on a rated voltage against its supply, in percent.
pub(crate) fn tolerance(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &crate::defaults::rating::SUPPLY_TOLERANCE, ecad_model::registry::Scope::project()).number()
}

/// How motor `tag`'s rating or kind disagrees with what feeds it, in words, a rated voltage
/// within `tolerance` percent of the supply's agreeing; `None` when it agrees or a value is not
/// known.
pub(crate) fn motor_mismatch(tag: &str, motor: &Motor, fed: &Fed, tolerance: f64) -> Option<Sentence> {
    let from = format!("{} ({})", fed.potential, fed.supply);
    let said = |s: Sentence| s.with("tag", Fill::own(tag)).with("from", Fill::own(from.clone())).also(fed.supply.to_string());
    match seen(motor.kind, fed) {
        Err(Unseen::AcOnDc) => return Some(said(Sentence::new("{tag} is on a DC supply, {from}"))),
        Err(Unseen::DcOnAc) => return Some(said(Sentence::new("{tag} is a DC motor on an AC supply, {from}"))),
        Err(Unseen::ThreePhaseOnSingle) => return Some(said(Sentence::new("{tag} is a three-phase motor on a single-phase supply, {from}"))),
        Err(Unseen::NoNeutral) => return Some(said(Sentence::new("{tag} is single-phase: supply line-to-neutral voltage unknown, {from}"))),
        Err(Unseen::NoLines) => return Some(said(Sentence::new("{tag} is between two lines: the voltage between them is not typed, {from}"))),
        Ok(v) => {
            if let Some(rated) = motor.rated_voltage
                && (rated.0 - v.0).abs() > v.0 * tolerance / 100.0
            {
                let between = match motor.kind {
                    MotorKind::Dc => None,
                    MotorKind::ThreePhase => Some("line-to-line"),
                    MotorKind::SinglePhase if fed.between_lines => Some("line-to-line"),
                    MotorKind::SinglePhase => Some("line-to-neutral"),
                };
                let sentence = match between {
                    Some(words) => {
                        Sentence::new("{tag} is rated {rated}; its supply gives {volts} {between}, {from}").with("between", Fill::Word(words))
                    }
                    None => Sentence::new("{tag} is rated {rated}; its supply gives {volts}, {from}"),
                };
                return Some(said(sentence).with("rated", rated.to_string()).with("volts", v.to_string()));
            }
        }
    }
    match (motor.rated_frequency, fed.supply.frequency()) {
        (Some(r), Some(s)) if !r.covers(s, FREQUENCY_TOLERANCE) => Some(
            said(Sentence::new("{tag} is rated {rated}; its supply is {supply}, {from}")).with("rated", r.to_string()).with("supply", s.to_string()),
        ),
        _ => None,
    }
}

/// The voltage device type `t` is supplied at, as rated, and the part of the device it is of, round its `{tag}` (none: the
/// device's own); none when it is blank or is no such device. A motor's is its own ([`motor_mismatch`]).
fn rated(t: &DeviceType) -> Option<(RatedVoltage, Option<Sentence>)> {
    let input = || Some(Sentence::new("{tag}'s input"));
    let (volts, of) = match t {
        DeviceType::Switching(s) => match &s.operator {
            Operator::Coil(c) => (c.voltage, Some(Sentence::new("{tag}'s coil"))),
            Operator::SolidState(c) => (c.voltage, input()),
            Operator::Manual => return None,
        },
        DeviceType::PowerSupply(PowerSupply::Psu(p)) => (p.input, input()),
        DeviceType::PowerSupply(PowerSupply::Transformer(t)) => (t.input, input()),
        DeviceType::Load(l) => (l.rated_voltage, None),
        DeviceType::Indicator(i) => (i.rated_voltage, None),
        DeviceType::Sensor(s) => (s.supply, None),
        _ => return None,
    };
    Some((volts?, of))
}

/// Whether a device of type `t` is compared with its supply.
pub(crate) fn is_compared(t: &DeviceType) -> bool {
    matches!(t, DeviceType::Motor(_)) || rated(t).is_some()
}

/// The points device `c`, no motor, takes its supply at.
fn supplied_at(doc: &Document, c: DeviceId) -> Vec<ConnectionPointId> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let supply = |x: &ecad_model::ConnectionPoint| match &d.device_type {
        DeviceType::Sensor(_) => x.role == Some(PointRole::Supply) || crate::checks::miswired::supplied_at(x),
        _ => x.role == Some(PointRole::Supply),
    };
    match &d.device_type {
        DeviceType::Sensor(_) | DeviceType::PowerSupply(_) => {
            doc.connection_points_of(c).filter(|(_, x)| !x.protective_earth && supply(x)).map(|(t, _)| t).collect()
        }
        _ => crate::checks::miswired::sides_of_load(doc, c),
    }
}

/// How the rated voltage of device `c`, a coil, a load, an indicator, a power supply or a sensor, disagrees with the supply
/// that feeds it, in words, and the nets read to tell; no words when it agrees within `tolerance` percent of the supply's
/// or something is not known.
pub(crate) fn mismatch(doc: &Paths<'_>, c: DeviceId, tolerance: f64) -> (Option<Sentence>, BTreeSet<ecad_model::NetKey>) {
    let Some((rated, of)) = doc.devices().get(&c).and_then(|d| rated(&d.device_type)) else { return Default::default() };
    let points = supplied_at(doc, c);
    let Traced { fed, left_out, returns, nets, .. } = traced_from(doc, points.iter().copied());
    let Some(fed) = fed.filter(|_| !left_out) else { return (None, nets) };
    let tag = Fill::own(crate::devices::tags::tag_words(doc, c));
    let who = match of {
        Some(part) => Fill::own(part.with("tag", tag)),
        None => tag,
    };
    let from = format!("{} ({})", fed.potential, fed.supply);
    let said = |s: Sentence| s.with("tag", who).with("from", Fill::own(from)).with("rated", rated.to_string()).also(fed.supply.to_string());
    let direct = matches!(fed.supply, Supply::Dc { .. });
    if direct != (rated.current == Current::Dc) {
        let sentence = match direct {
            true => Sentence::new("{tag} is rated {rated} and is on a DC supply, {from}"),
            false => Sentence::new("{tag} is rated {rated} and is on an AC supply, {from}"),
        };
        return (Some(said(sentence)), nets);
    }
    let conn = doc.connectivity();
    let Some(given) = supply::of_load(doc, points.into_iter().filter_map(|t| conn.net_of_connection_point(t))) else { return (None, nets) };
    // One line of a split-phase supply: to the neutral or to the other line, when the other side does not say.
    let either = matches!(fed.supply, Supply::Ac1 { line_to_line: Some(_), .. }) && given.between.is_none() && !returns;
    let Some(volts) = given.volts.ok().filter(|_| !either) else { return (None, nets) };
    if (rated.volts.0 - volts).abs() <= volts * tolerance / 100.0 {
        return (None, nets);
    }
    let sentence = match direct {
        true => Sentence::new("{tag} is rated {rated}; its supply gives {volts}, {from}"),
        false => Sentence::new("{tag} is rated {rated}; its supply gives {volts} {between}, {from}").with(
            "between",
            Fill::Word(if given.between.is_some() || given.system == ecad_model::objects::wire::SupplySystem::Ac3.word() {
                "line-to-line"
            } else {
                "line-to-neutral"
            }),
        ),
    };
    (Some(said(sentence).with("volts", Volts(volts).to_string())), nets)
}

/// The motor of device `c`, if it is one.
pub(crate) fn motor_of(doc: &Document, c: DeviceId) -> Option<&Motor> {
    match &doc.devices().get(&c)?.device_type {
        DeviceType::Motor(m) => Some(m),
        _ => None,
    }
}

/// Whether a typed supply is 0 V: that potential is a return, which has no voltage of its own.
pub(crate) fn is_zero(text: &str) -> bool {
    text.trim_start().starts_with(['0', '+', '-']) && ecad_model::connectivity::potential_names::said_by(text).kind == Some(PotentialKind::Dc0V)
}

/// Read a typed supply: `400/230 V 3~ 50 Hz`, `400 V 3~`, `230 V 1~`, `120/240 V 1~`, `24 V DC`, `-15 V DC` (`3ph`, `1ph`,
/// `AC` and a decimal comma also read). Phases and system are said, never guessed.
///
/// # Errors
/// What is missing or does not read, in words.
pub(crate) fn read(text: &str) -> Result<Supply, CmdError> {
    let mut volts: Option<(f64, Option<f64>)> = None;
    let mut hertz: Option<f64> = None;
    let (mut three, mut one, mut dc) = (false, false, false);
    // `+24 V DC` is `24 V DC`.
    let words = pieces(text.trim_start().trim_start_matches('+'));
    let mut i = 0;
    while let Some(w) = words.get(i) {
        i += 1;
        match w.as_str() {
            "3~" | "3ph" | "3-phase" => three = true,
            "1~" | "1ph" | "1-phase" => one = true,
            "dc" | "vdc" => dc = true,
            "ac" | "vac" | "v" => {}
            _ => {
                let (num, mut unit) = match w.find(|c: char| c.is_ascii_alphabetic() || c == '~') {
                    Some(at) => w.split_at(at),
                    None => (w.as_str(), ""),
                };
                // A unit after a bare number: `400 V`, `50 Hz`.
                if unit.is_empty()
                    && let Some(u) = words.get(i).filter(|n| matches!(n.as_str(), "v" | "vac" | "vdc" | "hz"))
                {
                    unit = u;
                    i += 1;
                }
                match unit {
                    "hz" if hertz.is_none() => hertz = Some(decimal(num).ok_or_else(|| CmdError::refused(format!("'{w}' is not a frequency")))?),
                    "v" | "vac" | "vdc" | "" if volts.is_none() && !num.is_empty() => {
                        dc |= unit == "vdc";
                        let (a, b) = match num.split_once('/') {
                            Some((a, b)) => (a, Some(b)),
                            None => (num, None),
                        };
                        let a = decimal(a).ok_or_else(|| CmdError::refused(format!("'{w}' is not a voltage")))?;
                        let b = b.map(|b| decimal(b).ok_or_else(|| CmdError::refused(format!("'{w}' is not a voltage")))).transpose()?;
                        volts = Some((a, b));
                    }
                    "~" if num == "3" => three = true,
                    "~" if num == "1" => one = true,
                    _ => return Err(CmdError::refused(format!("'{w}' does not read as part of a supply"))),
                }
            }
        }
    }
    let (v, second) = volts.ok_or_else(|| CmdError::refused("a supply needs its voltage, for example 400/230 V 3~ 50 Hz"))?;
    let frequency = hertz.map(Hertz);
    let supply = match (dc, three, one, second) {
        (true, false, false, None) if frequency.is_none() => Supply::Dc { nominal: Volts(v) },
        (true, ..) => return Err(CmdError::refused("a DC supply has one voltage and no phases or frequency")),
        (false, true, true, _) => return Err(CmdError::refused("it says both 3~ and 1~")),
        (false, true, false, ln) => Supply::Ac3 { line_to_line: Volts(v), line_to_neutral: ln.map(Volts), frequency },
        (false, false, true, None) => Supply::Ac1 { line_to_neutral: Volts(v), line_to_line: None, frequency },
        // Split phase, written either way round: a line is always less to the neutral than to the other line.
        (false, false, true, Some(u)) => Supply::Ac1 { line_to_neutral: Volts(v.min(u)), line_to_line: Some(Volts(v.max(u))), frequency },
        (false, false, false, _) => return Err(CmdError::refused("say the phases (3~ or 1~) or DC")),
    };
    match supply.problem() {
        Some(p) => Err(CmdError::refused(p)),
        None => Ok(supply),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::objects::devices::{FrequencyRange, RatedFrequency};

    fn fed(supply: Supply) -> Fed {
        Fed { potential: "L1".into(), supply, between_lines: false }
    }
    const THREE: Supply = Supply::Ac3 { line_to_line: Volts(400.0), line_to_neutral: Some(Volts(230.0)), frequency: Some(Hertz(50.0)) };
    const THREE_NO_N: Supply = Supply::Ac3 { line_to_line: Volts(400.0), line_to_neutral: None, frequency: None };

    #[test]
    fn a_motor_is_compared_with_the_voltage_its_phases_see() {
        let m = |kind, v: f64| Motor { rated_voltage: Some(Volts(v)), ..Motor::empty(kind) };
        assert_eq!(motor_mismatch("-M1", &m(MotorKind::ThreePhase, 400.0), &fed(THREE), 5.0), None);
        assert_eq!(motor_mismatch("-M1", &m(MotorKind::ThreePhase, 415.0), &fed(THREE), 5.0), None, "within 5 %");
        assert!(motor_mismatch("-M1", &m(MotorKind::ThreePhase, 415.0), &fed(THREE), 2.0).is_some(), "the tolerance is the project's");
        assert_eq!(motor_mismatch("-M1", &m(MotorKind::SinglePhase, 230.0), &fed(THREE), 5.0), None, "line-to-neutral as typed");
        assert_eq!(
            motor_mismatch("-M1", &m(MotorKind::ThreePhase, 230.0), &fed(THREE), 5.0).map(|s| s.english()).as_deref(),
            Some("-M1 is rated 230 V; its supply gives 400 V line-to-line, L1 (400/230 V 3~ 50 Hz)")
        );
        let one = Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None };
        assert_eq!(
            motor_mismatch("-M1", &Motor::empty(MotorKind::ThreePhase), &fed(one), 5.0).map(|s| s.english()).as_deref(),
            Some("-M1 is a three-phase motor on a single-phase supply, L1 (230 V 1~)")
        );
        assert!(motor_mismatch("-M1", &Motor::empty(MotorKind::ThreePhase), &fed(Supply::Dc { nominal: Volts(24.0) }), 5.0).is_some());
    }

    #[test]
    fn a_dc_motor_belongs_on_a_dc_supply_of_its_voltage() {
        let dc = |v| fed(Supply::Dc { nominal: Volts(v) });
        let m = |v: f64| Motor { rated_voltage: Some(Volts(v)), ..Motor::empty(MotorKind::Dc) };
        let said = |m: &Motor, f: &Fed| motor_mismatch("-M1", m, f, 5.0).map(|s| s.english());
        assert_eq!(said(&m(24.0), &dc(24.0)), None);
        assert_eq!(said(&m(24.0), &dc(-24.0)), None, "a negative line");
        assert_eq!(said(&Motor::empty(MotorKind::Dc), &dc(24.0)), None, "a blank voltage asks for nothing");
        assert_eq!(said(&m(12.0), &dc(24.0)).as_deref(), Some("-M1 is rated 12 V; its supply gives 24 V, L1 (24 V DC)"));
        assert_eq!(said(&m(24.0), &fed(THREE)).as_deref(), Some("-M1 is a DC motor on an AC supply, L1 (400/230 V 3~ 50 Hz)"));
        assert_eq!(suggested_voltage(&Motor::empty(MotorKind::Dc), &dc(-24.0)), Some(Volts(24.0)));
        assert_eq!(said(&Motor::empty(MotorKind::SinglePhase), &dc(24.0)).as_deref(), Some("-M1 is on a DC supply, L1 (24 V DC)"));
    }

    #[test]
    fn a_single_phase_motor_on_a_supply_with_no_line_to_neutral_voltage_is_a_row_not_a_guess() {
        assert_eq!(
            motor_mismatch("-M1", &Motor::empty(MotorKind::SinglePhase), &fed(THREE_NO_N), 5.0).map(|s| s.english()).as_deref(),
            Some("-M1 is single-phase: supply line-to-neutral voltage unknown, L1 (400 V 3~)")
        );
        assert_eq!(suggested_voltage(&Motor::empty(MotorKind::SinglePhase), &fed(THREE_NO_N)), None);
    }

    #[test]
    fn frequencies_are_compared_only_when_both_are_known() {
        let rated = |f| Motor { rated_frequency: Some(f), ..Motor::empty(MotorKind::ThreePhase) };
        let at = |hz: f64| rated(RatedFrequency::One(Hertz(hz)));
        assert!(motor_mismatch("-M1", &at(60.0), &fed(THREE), 5.0).is_some_and(|w| w.english().contains("rated 60 Hz")));
        assert_eq!(motor_mismatch("-M1", &at(50.0), &fed(THREE), 5.0), None);
        assert_eq!(motor_mismatch("-M1", &at(60.0), &fed(THREE_NO_N), 5.0), None);
        // Made for both, or for all of a range.
        let both = |a, b| rated(RatedFrequency::Either([Hertz(a), Hertz(b)]));
        let range = |low, high| rated(RatedFrequency::Range(FrequencyRange { low: Hertz(low), high: Hertz(high) }));
        assert_eq!(motor_mismatch("-M1", &both(50.0, 60.0), &fed(THREE), 5.0), None);
        assert_eq!(motor_mismatch("-M1", &range(47.0, 63.0), &fed(THREE), 5.0), None);
        assert!(motor_mismatch("-M1", &range(55.0, 65.0), &fed(THREE), 5.0).is_some_and(|w| w.english().contains("rated 55–65 Hz")));
    }

    #[test]
    fn only_a_motor_with_no_rated_voltage_is_offered_one() {
        assert_eq!(suggested_voltage(&Motor::empty(MotorKind::ThreePhase), &fed(THREE)), Some(Volts(400.0)));
        assert_eq!(suggested_voltage(&Motor::empty(MotorKind::SinglePhase), &fed(THREE)), Some(Volts(230.0)));
        let rated = Motor { rated_voltage: Some(Volts(690.0)), ..Motor::empty(MotorKind::ThreePhase) };
        assert_eq!(suggested_voltage(&rated, &fed(THREE)), None);
        assert_eq!(suggested_voltage(&Motor::empty(MotorKind::ThreePhase), &fed(Supply::Dc { nominal: Volts(24.0) })), None);
    }

    #[test]
    fn a_typed_supply_reads_into_its_fields_and_back() {
        for (text, want) in [
            ("400/230 V 3~ 50 Hz", "400/230 V 3~ 50 Hz"),
            ("400/230V 3~ 50Hz", "400/230 V 3~ 50 Hz"),
            ("400 V 3ph", "400 V 3~"),
            ("400 VAC 3~", "400 V 3~"),
            ("230 V 1~ 60 Hz", "230 V 1~ 60 Hz"),
            ("120/240 V 1~ 60 Hz", "120/240 V 1~ 60 Hz"),
            ("+24 V DC", "24 V DC"),
            ("240/120 V 1ph 60 Hz", "120/240 V 1~ 60 Hz"),
            ("24 V DC", "24 V DC"),
            ("24VDC", "24 V DC"),
            ("-15VDC", "-15 V DC"),
            ("12,5 V DC", "12.5 V DC"),
        ] {
            let got = read(text).ok().map(|s| s.to_string());
            assert_eq!(got.as_deref(), Some(want), "{text}");
            assert_eq!(read(want).ok().map(|s| s.to_string()).as_deref(), Some(want), "{want} reads back");
        }
        for (text, start) in [
            ("-230 V 1~", "A supply's voltage is more than 0"),
            ("400 V", "say the phases"),
            ("50 Hz 3~", "a supply needs its voltage"),
            ("230/400 V 3~", "A supply's line-to-neutral voltage is below"),
            ("240/240 V 1~", "A supply's line-to-neutral voltage is below"),
            ("24 V DC 50 Hz", "a DC supply has one voltage"),
            ("400 V 3~ 1~", "it says both"),
            ("400 kV 3~", "'kv' does not read"),
            ("mains", "'mains' does not read"),
            ("0 V DC", "A supply's voltage"),
        ] {
            let got = read(text).err().map(|e| e.to_string()).unwrap_or_default();
            assert!(got.starts_with(start), "{text}: {got}");
        }
    }
}
