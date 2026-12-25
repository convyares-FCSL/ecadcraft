//! A motor's power, voltage, current, power factor and efficiency: the one not typed is worked out from the others.
//!
//! # Semantics
//! - `P = k × U × I × cos φ × η`, `P` at the shaft, `k` √3 for a three-phase motor and 1 for a single-phase one. With four
//!   of the five known the fifth is worked out, whichever it is; with fewer, nothing is: no power factor and no
//!   efficiency is assumed. What is typed is never changed.
//! - The voltage, when it is not typed, is the one the motor is fed at: that of the potentials its wires come from, traced
//!   back through terminals, plugs, contacts and breakers ([`super::supply`]); for a motor that nothing says what feeds,
//!   the project's incoming supply. Behind a transformer, a power supply or a drive with no potential named after it, and on a
//!   potential whose supply is not typed or does not suit the motor, it is not known.
//! - A figure worked out has three digits, as a nameplate has. One that no motor can have (a power factor over 1) is
//!   left out: what is typed does not agree.
//!
//! This module computes; it stores nothing.

use ecad_model::connectivity::supply::Supply;
use ecad_model::geometry::units::{Amps, Percent, Volts, Watts};
use ecad_model::objects::devices::motor::{MAX_CURRENT_AMPS, MAX_POWER_WATTS, MAX_VOLTAGE_VOLTS};
use ecad_model::objects::devices::{Motor, Phases};
use ecad_model::{DeviceId, DeviceType, Document, NetKey, Node};

/// `v` to three digits, when it is above 0 and at most `max`.
fn figure(v: f64, max: f64) -> Option<f64> {
    if !(v.is_finite() && v > 0.0) {
        return None;
    }
    let scale = 10f64.powi(2 - v.log10().floor() as i32);
    let rounded = (v * scale).round() / scale;
    (rounded <= max).then_some(rounded)
}

/// `m` with the one figure it lacks worked out, `fed` the voltage it is fed at when none is typed.
pub(crate) fn filled(m: &Motor, fed: Option<Volts>) -> Motor {
    let k = match m.phases {
        Phases::Single => 1.0,
        Phases::Three => 3f64.sqrt(),
    };
    let mut out = m.clone();
    out.rated_voltage = m.rated_voltage.or(fed);
    let (p, u, i) = (m.rated_power.map(|x| x.0), out.rated_voltage.map(|x| x.0), m.rated_current.map(|x| x.0));
    let (cos, eta) = (m.power_factor, m.efficiency.map(|x| x.0 / 100.0));
    match (p, u, i, cos, eta) {
        (None, Some(u), Some(i), Some(cos), Some(eta)) => out.rated_power = figure(k * u * i * cos * eta, MAX_POWER_WATTS).map(Watts),
        (Some(p), None, Some(i), Some(cos), Some(eta)) => out.rated_voltage = figure(p / (k * i * cos * eta), MAX_VOLTAGE_VOLTS).map(Volts),
        (Some(p), Some(u), None, Some(cos), Some(eta)) => out.rated_current = figure(p / (k * u * cos * eta), MAX_CURRENT_AMPS).map(Amps),
        (Some(p), Some(u), Some(i), None, Some(eta)) => out.power_factor = figure(p / (k * u * i * eta), 1.0),
        (Some(p), Some(u), Some(i), Some(cos), None) => out.efficiency = figure(100.0 * p / (k * u * i * cos), 100.0).map(Percent),
        _ => {}
    }
    out
}

/// The voltage motor `c` is fed at, by what its wires come from, else by the project's incoming supply.
fn fed_at(doc: &Document, c: DeviceId, m: &Motor) -> Option<Volts> {
    let conn = doc.connectivity();
    let points = doc.connection_points_of(c).filter(|(_, p)| !p.protective_earth);
    let nets: Vec<NetKey> = points.filter_map(|(t, _)| conn.net_of(&Node::ConnectionPoint(t))).collect();
    let traced = match m.phases {
        Phases::Three => super::supply::one_supply_of(doc, &nets).filter(|s| matches!(s, Supply::Ac3 { .. })).and_then(|s| line_to_line(&s)),
        Phases::Single => super::supply::of_load(doc, nets.iter().copied()).filter(|g| g.system == "ac1").and_then(|g| g.volts.ok()).map(Volts),
    };
    if traced.is_some() || !super::supply::from_nowhere(doc, c, &nets) {
        return traced;
    }
    let incoming = crate::wires::incoming::chosen(doc).0?;
    match m.phases {
        Phases::Three => line_to_line(&incoming),
        Phases::Single => match incoming {
            Supply::Ac3 { line_to_neutral, .. } => line_to_neutral,
            Supply::Ac1 { line_to_neutral, .. } => Some(line_to_neutral),
            Supply::Dc { .. } => None,
        },
    }
}

/// The voltage between two lines of a three-phase supply.
fn line_to_line(s: &Supply) -> Option<Volts> {
    match s {
        Supply::Ac3 { line_to_line, .. } => Some(*line_to_line),
        Supply::Ac1 { .. } | Supply::Dc { .. } => None,
    }
}

/// A motor's figures: the typed ones, and what they and its supply give.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Figures {
    /// The motor with the figure it lacks filled in.
    pub(crate) motor: Motor,
    /// Its voltage is not typed: it is its supply's.
    pub(crate) supplied: bool,
}

/// What motor `c` has with the figure it lacks filled in; `None` for a device that is no motor, and for a motor of which
/// nothing can be worked out.
pub(crate) fn of(doc: &Document, c: DeviceId) -> Option<Figures> {
    let Some(DeviceType::Motor(m)) = doc.devices().get(&c).map(|d| &d.device_type) else { return None };
    let typed = [m.rated_power.is_some(), m.rated_current.is_some(), m.power_factor.is_some(), m.efficiency.is_some()];
    // Asked of every motor after every edit: what feeds it is traced only where a voltage leads to a figure.
    if typed.into_iter().filter(|x| *x).count() < 3 {
        return None;
    }
    let fed = if m.rated_voltage.is_none() { fed_at(doc, c, m) } else { None };
    let motor = filled(m, fed);
    (motor != *m).then_some(Figures { motor, supplied: fed.is_some() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plate of a 7.5 kW motor.
    fn plate() -> Motor {
        Motor {
            rated_power: Some(Watts(7500.0)),
            rated_voltage: Some(Volts(400.0)),
            rated_current: Some(Amps(14.7)),
            power_factor: Some(0.82),
            efficiency: Some(Percent(90.0)),
            ..Motor::empty(Phases::Three)
        }
    }

    #[test]
    fn whichever_figure_is_missing_is_worked_out_from_the_others() {
        let near = |a: Option<f64>, b: Option<f64>| a.zip(b).is_some_and(|(a, b)| (a - b).abs() <= b * 0.01);
        let p = plate();
        let read = |m: &Motor| {
            [m.rated_power.map(|x| x.0), m.rated_voltage.map(|x| x.0), m.rated_current.map(|x| x.0), m.power_factor, m.efficiency.map(|x| x.0)]
        };
        let lacking = [
            Motor { rated_power: None, ..p.clone() },
            Motor { rated_voltage: None, ..p.clone() },
            Motor { rated_current: None, ..p.clone() },
            Motor { power_factor: None, ..p.clone() },
            Motor { efficiency: None, ..p.clone() },
        ];
        for (n, m) in lacking.iter().enumerate() {
            let f = filled(m, None);
            assert!(near(read(&f)[n], read(&p)[n]), "{n}: {f}");
            for (j, (typed, now)) in read(m).into_iter().zip(read(&f)).enumerate() {
                assert!(j == n || typed == now, "what is typed stays: {f}");
            }
        }
    }

    #[test]
    fn nothing_is_assumed_and_nothing_impossible_is_said() {
        let two = Motor { rated_current: None, power_factor: None, ..plate() };
        assert_eq!(filled(&two, None), two);
        let too_strong = Motor { rated_power: Some(Watts(75_000.0)), power_factor: None, ..plate() };
        assert_eq!(filled(&too_strong, None), too_strong, "a power factor over 1");
    }
}
