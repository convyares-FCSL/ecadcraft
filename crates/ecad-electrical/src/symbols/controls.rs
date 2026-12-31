//! The symbols of emergency stops, selectors of three positions, safety relays, drives, power supplies with a healthy contact, earth
//! and the black box, as they print: their drawings, their points and what they say of their device.
//!
//! # Semantics
//! - Millimetres on paper, y up. Every point is on the 5 mm grid. A contact is 10 mm from point to point, as the ones of
//!   [`super::printed`] are.
//! - A safety relay has its two test pulses side by side and its two inputs side by side, each pair at the pitch of the poles of a
//!   two-pole emergency stop, and its contacts are far enough apart that a coil and its tag stand under each.
//! - Its reset is one point: a voltage at it resets, from the supply through a button or from an output of a PLC.
//! - A drive is drawn in two: its power, and its control terminals beside it on another page with the same tag.
//!
//! Excluded: the catalogue's rows ([`super::catalogue`]), and what a kind does ([`ecad_model::objects::behaviour`]).

use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::objects::behaviour::{Behaviour, Figures, Function, FunctionKind, FunctionWay, PointUse, WayMoves};
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::plc::AnalogSignal;
use ecad_model::{ConnectionPointDef, PointKey, Polarity, Primitive, Pt};

use super::graphics::{line, poly, rect, text};
use super::{StarterKey, StarterKey as K};

/// The symbols of this module: what is said of one of them is said of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Here {
    Estop1,
    Estop2,
    Estop3,
    Sel3,
    Safetyrelay,
    Safetyhead,
    Drive3,
    Drive1,
    Drivectl,
    Earth,
    Earthpe,
    Earthbar5,
    Earthbar10,
    Earthbar20,
    Blackbox,
    Psuok1,
    Psuok3,
    Psu3,
}

/// The symbol `key` is here; `None` for one of another module.
fn here(key: StarterKey) -> Option<Here> {
    const ALL: [(StarterKey, Here); 18] = [
        (K::Estop1, Here::Estop1),
        (K::Estop2, Here::Estop2),
        (K::Estop3, Here::Estop3),
        (K::Sel3, Here::Sel3),
        (K::Safetyrelay, Here::Safetyrelay),
        (K::Safetyhead, Here::Safetyhead),
        (K::Drive3, Here::Drive3),
        (K::Drive1, Here::Drive1),
        (K::Drivectl, Here::Drivectl),
        (K::Earth, Here::Earth),
        (K::Earthpe, Here::Earthpe),
        (K::Earthbar5, Here::Earthbar5),
        (K::Earthbar10, Here::Earthbar10),
        (K::Earthbar20, Here::Earthbar20),
        (K::Blackbox, Here::Blackbox),
        (K::Psuok1, Here::Psuok1),
        (K::Psuok3, Here::Psuok3),
        (K::Psu3, Here::Psu3),
    ];
    ALL.iter().find(|(k, _)| *k == key).map(|(_, here)| *here)
}

/// A point: its name and where it is.
type At = (&'static str, f64, f64);

/// The points of `key`; `None` for a symbol of another module.
pub(super) fn points(key: StarterKey) -> Option<Vec<ConnectionPointDef>> {
    Some(spots(here(key)?).into_iter().map(|(name, x, y)| point(name, x, y)).collect())
}

fn point(name: &str, x: f64, y: f64) -> ConnectionPointDef {
    let polarity = match name.as_bytes() {
        // Of a supply and of what is fed with DC alone; the plus and the minus of a signal say no more than which is which.
        [b'+', ..] => Some(Polarity::Plus),
        [b'-', ..] => Some(Polarity::Minus),
        _ => None,
    };
    ConnectionPointDef {
        key: PointKey::def(name),
        label: ecad_model::PointLabel::new(name).ok(),
        at: Pt::new(x, y),
        accepts: Default::default(),
        polarity,
        role: None,
    }
}

const ONE_PHASE: [At; 3] = [("L", -5.0, 10.0), ("N", 0.0, 10.0), ("PE", 5.0, 10.0)];
const THREE_PHASES: [At; 4] = [("L1", -5.0, 10.0), ("L2", 0.0, 10.0), ("L3", 5.0, 10.0), ("PE", 10.0, 10.0)];
/// Two outputs, apart from each other, and the healthy contact at the right, of a power supply.
const TWO_OUTPUTS: [At; 6] =
    [("+1", -5.0, -15.0), ("+2", 0.0, -15.0), ("-1", 10.0, -15.0), ("-2", 15.0, -15.0), ("13", 25.0, 5.0), ("14", 25.0, -5.0)];
const TO_MOTOR: [At; 4] = [("U", -5.0, -15.0), ("V", 0.0, -15.0), ("W", 5.0, -15.0), ("PE2", 10.0, -15.0)];
/// The terminals of a safety relay but for its contacts. The mushroom head of an emergency stop over its test pulses keeps clear of the
/// wire to A1. In order: its test pulses, then its inputs, then its reset at the top.
const RELAY: [At; 8] = [
    ("A1", 0.0, 10.0),
    ("A2", 0.0, -10.0),
    ("S11", 15.0, 10.0),
    ("S21", 25.0, 10.0),
    ("S12", 35.0, 10.0),
    ("S22", 45.0, 10.0),
    ("S34", 55.0, 10.0),
    ("Y32", 55.0, -10.0),
];
/// The contacts of a safety relay: its three that close and its one that opens.
const RELAY_CONTACTS: [(f64, &str, &str, PoleKind); 4] =
    [(70.0, "13", "14", PoleKind::No), (85.0, "23", "24", PoleKind::No), (100.0, "33", "34", PoleKind::No), (115.0, "41", "42", PoleKind::Nc)];
/// The control terminals of a drive, from the left.
const CONTROL: [&str; 8] = ["24V", "EN", "DIR", "STO1", "STO2", "AI+", "AI-", "0V"];
/// Where the ready contact of a drive stands.
const READY_X: f64 = 50.0;
const NUMBERS: [&str; 20] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20"];

fn spots(key: Here) -> Vec<At> {
    let pole = |x: f64, a: &'static str, b: &'static str| [(a, x, 5.0), (b, x, -5.0)];
    match key {
        Here::Estop1 => pole(0.0, "11", "12").to_vec(),
        Here::Estop2 => [pole(0.0, "11", "12"), pole(10.0, "21", "22")].concat(),
        Here::Estop3 => [pole(0.0, "11", "12"), pole(10.0, "21", "22"), pole(20.0, "33", "34")].concat(),
        Here::Sel3 => [pole(0.0, "13", "14"), pole(10.0, "23", "24")].concat(),
        Here::Safetyrelay => RELAY.into_iter().chain(RELAY_CONTACTS.into_iter().flat_map(|(x, a, b, _)| [(a, x, 10.0), (b, x, -10.0)])).collect(),
        Here::Safetyhead => RELAY.to_vec(),
        Here::Drive3 => THREE_PHASES.into_iter().map(|(name, x, _)| (name, x, 15.0)).chain(TO_MOTOR).collect(),
        Here::Drive1 => [("L", -5.0, 15.0), ("N", 0.0, 15.0), ("PE", 10.0, 15.0)].into_iter().chain(TO_MOTOR).collect(),
        Here::Drivectl => {
            let row = CONTROL.into_iter().zip(0_u8..).map(|(name, i)| (name, 5.0 * f64::from(i), 10.0));
            row.chain([("13", READY_X, 10.0), ("14", READY_X, -10.0)]).collect()
        }
        Here::Earth | Here::Earthpe => vec![("PE", 0.0, 0.0)],
        Here::Earthbar5 | Here::Earthbar10 | Here::Earthbar20 => {
            NUMBERS.into_iter().take(of_bar(key)).zip(0_u8..).map(|(n, i)| (n, 5.0 * f64::from(i), 0.0)).collect()
        }
        Here::Blackbox => {
            NUMBERS.into_iter().take(8).zip(0_u8..).map(|(n, i)| (n, 5.0 * f64::from(i % 4), if i < 4 { 10.0 } else { -10.0 })).collect()
        }
        Here::Psuok1 => ONE_PHASE.into_iter().map(|(name, x, _)| (name, x, 15.0)).chain(TWO_OUTPUTS).collect(),
        Here::Psuok3 => THREE_PHASES.into_iter().map(|(name, x, _)| (name, x, 15.0)).chain(TWO_OUTPUTS).collect(),
        Here::Psu3 => THREE_PHASES.into_iter().chain([("+", 0.0, -5.0), ("-", 5.0, -5.0)]).collect(),
    }
}

/// How many screws an earth bar has; none for anything else.
pub(super) fn screws(key: StarterKey) -> usize {
    here(key).map_or(0, of_bar)
}

fn of_bar(key: Here) -> usize {
    match key {
        Here::Earthbar5 => 5,
        Here::Earthbar10 => 10,
        Here::Earthbar20 => 20,
        Here::Estop1
        | Here::Estop2
        | Here::Estop3
        | Here::Sel3
        | Here::Safetyrelay
        | Here::Safetyhead
        | Here::Drive3
        | Here::Drive1
        | Here::Drivectl
        | Here::Earth
        | Here::Earthpe
        | Here::Blackbox
        | Here::Psuok1
        | Here::Psuok3
        | Here::Psu3 => 0,
    }
}

// ---- What they are drawn of.

fn leads(x: f64, reach: f64) -> Vec<Primitive> {
    vec![line((x, reach), (x, 2.0)), line((x, -reach), (x, -2.0))]
}

/// A contact at `x` whose points are `reach` from its middle.
fn contact(pole: PoleKind, x: f64, reach: f64) -> Vec<Primitive> {
    let mut g = leads(x, reach);
    if pole == PoleKind::Nc {
        g.extend([line((x, 2.0), (x + 1.5, 2.0)), line((x, -2.0), (x + 2.0, 2.75))]);
    } else {
        g.push(line((x, -2.0), (x - 2.0, 2.5)));
    }
    g
}

/// A mechanical link: 0.75 mm dashes with 0.5 mm between.
fn link(from: f64, to: f64) -> Vec<Primitive> {
    // Not so long that this runs away.
    (0_u8..100).map(|i| from + 1.25 * f64::from(i)).take_while(|x| *x < to).map(|x| line((x, 0.25), ((x + 0.75).min(to), 0.25))).collect()
}

fn circle(x: f64, y: f64, radius: f64) -> Primitive {
    Primitive::Circle { center: Pt::new(x, y), radius }
}

/// Part of an ellipse round `c` from angle `from` to `to`, in degrees, drawn as short lines.
fn curve(c: (f64, f64), (rx, ry): (f64, f64), from: f64, to: f64) -> Primitive {
    let at = |i: u8| {
        let (s, k) = Radians::from(Degrees(from + (to - from) * f64::from(i) / 8.0)).0.sin_cos();
        (c.0 + rx * k, c.1 + ry * s)
    };
    poly(&(0..=8).map(at).collect::<Vec<_>>(), false)
}

/// The mark of a contact that is forced open, on its link at `x`.
fn forced(x: f64) -> Vec<Primitive> {
    vec![circle(x, 0.25, 0.75), line((x - 0.5, 0.25), (x + 0.5, 0.25)), poly(&[(x + 0.2, 0.55), (x + 0.5, 0.25), (x + 0.2, -0.05)], false)]
}

/// A mushroom head that stays in (the notch) and is turned to let it go (the arrow), with `poles` 10 mm apart.
fn emergency_stop(poles: &[PoleKind]) -> Vec<Primitive> {
    let x = -8.0;
    let mut g = vec![
        line((x, -1.5), (x, 2.0)),
        curve((x, 0.25), (2.1, 1.75), 90.0, 270.0),
        poly(&[(x, 0.25), (x + 1.2, 0.25), (x + 1.9, -0.9), (x + 2.6, 0.25)], false),
        curve((x + 0.15, 2.27), (1.5, 1.5), 146.0, 34.0),
        poly(&[(x + 0.7, 3.35), (x + 1.4, 3.1), (x + 1.35, 3.85)], false),
    ];
    let mut to = x;
    for (pole, i) in poles.iter().zip(0_u8..) {
        let at = 10.0 * f64::from(i);
        g.extend(contact(*pole, at, 5.0));
        if *pole == PoleKind::Nc {
            g.extend(forced(at - 1.9));
        }
        to = if *pole == PoleKind::Nc { at + 0.95 } else { at - 1.0 };
    }
    g.extend(link(x + 2.6, to));
    g
}

/// The handle of a selector with the scale of its positions over it. The number at a contact is the position it is closed in.
fn selector() -> Vec<Primitive> {
    let x = -6.0;
    let mut g = vec![poly(&[(x - 1.0, 1.5), (x, 1.5), (x, -1.0), (x + 1.0, -1.0)], false), line((x - 2.0, 3.2), (x + 2.0, 3.2))];
    for (name, dx) in [("1", -2.0), ("0", 0.0), ("2", 2.0)] {
        g.extend([line((x + dx, 3.2), (x + dx, 3.9)), text((x + dx - 0.4, 4.3), 1.3, name)]);
    }
    g.extend(link(x, 9.0));
    for (name, at) in [("1", 0.0), ("2", 10.0)] {
        g.extend(contact(PoleKind::No, at, 5.0));
        g.push(text((at + 1.0, -2.2), 1.3, name));
    }
    g
}

/// The box of a safety relay, `right` its right edge, with its terminals but for its contacts.
fn relay(right: f64) -> Vec<Primitive> {
    let mut g = vec![rect((-5.0, -7.5), (right, 7.5)), line((0.0, 7.5), (0.0, 10.0)), line((0.0, -7.5), (0.0, -10.0))];
    for (name, x) in [("TP1", 15.0), ("TP2", 25.0)] {
        g.extend([line((x, 10.0), (x, 5.2)), text((x - 1.6, 0.6), 1.3, name)]);
        let pulse = [(-1.6, 3.0), (-0.8, 3.0), (-0.8, 4.4), (0.0, 4.4), (0.0, 3.0), (0.8, 3.0), (0.8, 4.4), (1.6, 4.4)];
        g.push(poly(&pulse.map(|(dx, y)| (x + dx, y)), false));
    }
    for (name, x, half) in [("IN1", 35.0, 1.4), ("IN2", 45.0, 1.4), ("RESET", 55.0, 2.5)] {
        g.extend([line((x, 10.0), (x, 3.6)), poly(&[(x - 0.7, 4.9), (x, 3.6), (x + 0.7, 4.9)], false), text((x - half, 0.6), 1.3, name)]);
    }
    g.extend([line((55.0, -10.0), (55.0, -4.6)), poly(&[(54.3, -5.9), (55.0, -7.2), (55.7, -5.9)], false), text((50.4, -4.9), 1.3, "OUT")]);
    g
}

fn drive(supply: &str, in_at: &[f64]) -> Vec<Primitive> {
    let mut g = vec![rect((-10.0, -10.0), (15.0, 10.0)), line((-10.0, -10.0), (15.0, 10.0))];
    g.extend([text((-8.6, 3.6), 2.5, supply), text((6.6, -6.6), 2.5, "3~ f")]);
    g.extend(in_at.iter().map(|x| line((*x, 10.0), (*x, 15.0))));
    g.extend([-5.0, 0.0, 5.0, 10.0].map(|x| line((x, -10.0), (x, -15.0))));
    g
}

/// A plain power supply for three phases, on the pattern of the one for a single phase.
fn supply() -> Vec<Primitive> {
    vec![rect((-7.5, -5.0), (12.5, 10.0)), line((-7.5, -5.0), (12.5, 10.0)), text((-6.5, 5.0), 2.5, "3~"), text((8.0, -3.6), 2.5, "=")]
}

/// A power supply with two outputs, fed at `in_at`: its healthy contact stands inside at the right and its wires leave there.
fn supply_told(phases: &str, in_at: &[f64]) -> Vec<Primitive> {
    let mut g =
        vec![rect((-10.0, -10.0), (20.0, 10.0)), line((-10.0, -10.0), (20.0, 10.0)), text((-8.6, 3.6), 2.5, phases), text((4.4, -7.0), 2.5, "=")];
    g.extend(in_at.iter().map(|x| line((*x, 10.0), (*x, 15.0))));
    g.extend([-5.0, 0.0, 10.0, 15.0].map(|x| line((x, -10.0), (x, -15.0))));
    g.extend([poly(&[(25.0, 5.0), (16.5, 5.0), (16.5, 2.0)], false), poly(&[(25.0, -5.0), (16.5, -5.0), (16.5, -2.0), (14.5, 2.5)], false)]);
    g.push(text((9.0, -2.0), 1.3, "DC OK"));
    g
}

/// Three bars across, the first at `y`, each shorter than the one before.
fn earth(y: f64, half: [f64; 3], step: f64) -> Vec<Primitive> {
    half.into_iter().zip(0_u8..).map(|(w, i)| line((-w, y - step * f64::from(i)), (w, y - step * f64::from(i)))).collect()
}

/// The drawing of `key`; `None` for a symbol of another module.
pub(super) fn drawing(key: StarterKey) -> Option<Vec<Primitive>> {
    use PoleKind::{Nc, No};
    let key = here(key)?;
    Some(match key {
        Here::Estop1 => emergency_stop(&[Nc]),
        Here::Estop2 => emergency_stop(&[Nc, Nc]),
        Here::Estop3 => emergency_stop(&[Nc, Nc, No]),
        Here::Sel3 => selector(),
        Here::Safetyrelay => {
            let mut g = relay(120.0);
            g.extend(RELAY_CONTACTS.into_iter().flat_map(|(x, _, _, pole)| contact(pole, x, 10.0)));
            g.push(rect((62.5, -1.0), (65.0, 1.5)));
            g.extend(link(65.0, 115.9));
            g
        }
        Here::Safetyhead => relay(60.0),
        Here::Drive3 => drive("3~", &[-5.0, 0.0, 5.0, 10.0]),
        Here::Drive1 => drive("1~", &[-5.0, 0.0, 10.0]),
        Here::Drivectl => {
            let mut g = vec![rect((-5.0, -5.0), (57.5, 5.0)), text((39.0, -2.6), 1.3, "READY")];
            g.extend((0_u8..8).map(|i| line((5.0 * f64::from(i), 5.0), (5.0 * f64::from(i), 10.0))));
            g.extend(contact(No, READY_X, 10.0));
            g
        }
        Here::Earth => [vec![line((0.0, 0.0), (0.0, -2.5))], earth(-2.5, [2.5, 1.6, 0.7], 0.9)].concat(),
        Here::Earthpe => [vec![line((0.0, 0.0), (0.0, -3.9)), circle(0.0, -4.7, 2.6)], earth(-3.9, [1.7, 1.1, 0.5], 0.9)].concat(),
        Here::Earthbar5 | Here::Earthbar10 | Here::Earthbar20 => {
            let end = spots(key).last()?.1 + 2.5;
            let mut g = vec![rect((-2.5, -1.15), (end, 1.15)), line((end, 0.0), (end + 3.0, 0.0))];
            g.extend(spots(key).iter().map(|(_, x, _)| circle(*x, 0.0, 0.8)));
            g.extend([(3.0, 1.8), (3.9, 1.1), (4.8, 0.5)].map(|(dx, half)| line((end + dx, -half), (end + dx, half))));
            g
        }
        Here::Blackbox => {
            let mut g = vec![rect((-5.0, -7.5), (20.0, 7.5))];
            g.extend([0.0, 5.0, 10.0, 15.0].into_iter().flat_map(|x| [line((x, 7.5), (x, 10.0)), line((x, -7.5), (x, -10.0))]));
            g
        }
        Here::Psuok1 => supply_told("1~", &[-5.0, 0.0, 5.0]),
        Here::Psuok3 => supply_told("3~", &[-5.0, 0.0, 5.0, 10.0]),
        Here::Psu3 => supply(),
    })
}

// ---- What they say of their device.

fn keys(names: &[&str]) -> Vec<PointKey> {
    names.iter().map(|name| PointKey::def(name)).collect()
}

fn way(pole: PoleKind, a: &str, b: &str) -> FunctionWay {
    FunctionWay { pole, points: keys(&[a, b]), power: false, moves: WayMoves::WithDevice, closed_in: Vec::new() }
}

/// What the symbol `key` says of its device; `None` for a symbol of another module.
pub(super) fn says(key: StarterKey) -> Option<Behaviour> {
    use PoleKind::{Nc, No};
    let key = here(key)?;
    let of = |kind: FunctionKind| Function { kind: Some(kind), ..Function::default() };
    let nc = [way(Nc, "11", "12"), way(Nc, "21", "22")];
    let main = match key {
        Here::Estop1 => Function { ways: nc.into_iter().take(1).collect(), ..of(FunctionKind::Switch) },
        Here::Estop2 => Function { ways: nc.to_vec(), ..of(FunctionKind::Switch) },
        Here::Estop3 => Function { ways: nc.into_iter().chain([way(No, "33", "34")]).collect(), ..of(FunctionKind::Switch) },
        // Its positions are counted from the one it stands in at first: 0, off.
        Here::Sel3 => Function {
            ways: vec![FunctionWay { closed_in: vec![1], ..way(No, "13", "14") }, FunctionWay { closed_in: vec![2], ..way(No, "23", "24") }],
            figures: Figures { positions: Some(3), ..Figures::default() },
            ..of(FunctionKind::Selector)
        },
        Here::Safetyrelay | Here::Safetyhead => {
            let contacts = RELAY_CONTACTS.into_iter().filter(|_| key == Here::Safetyrelay).map(|(_, a, b, pole)| way(pole, a, b));
            Function {
                points: [(PointUse::Supply, keys(&["A1", "A2"])), (PointUse::Reset, keys(&["S34"]))].into(),
                channels: vec![keys(&["S11", "S12"]), keys(&["S21", "S22"])],
                // Its signal out has the voltage it is fed with while its contacts are closed.
                ways: contacts.chain([way(No, "A1", "Y32")]).collect(),
                ..of(FunctionKind::SafetyRelay)
            }
        }
        Here::Drive3 | Here::Drive1 => {
            let input = if key == Here::Drive3 { keys(&["L1", "L2", "L3"]) } else { keys(&["L", "N"]) };
            Function { points: [(PointUse::Input, input), (PointUse::Output, keys(&["U", "V", "W"]))].into(), ..of(FunctionKind::Drive) }
        }
        Here::Drivectl => Function {
            points: [
                (PointUse::Enable, keys(&["EN", "0V"])),
                (PointUse::Direction, keys(&["DIR", "0V"])),
                (PointUse::SafeStop, keys(&["STO1", "0V", "STO2", "0V"])),
                (PointUse::SpeedSignal, keys(&["AI+", "AI-"])),
            ]
            .into(),
            ways: vec![way(No, "13", "14")],
            figures: Figures { signal: AnalogSignal::parse("0..10 V"), ..Figures::default() },
            ..of(FunctionKind::Drive)
        },
        Here::Psuok1 | Here::Psuok3 => Function { ways: vec![way(No, "13", "14")], ..Function::default() },
        // Earth joins nothing that is not one already, a plain supply is what its type says, and a black box is not known.
        Here::Earth | Here::Earthpe | Here::Earthbar5 | Here::Earthbar10 | Here::Earthbar20 | Here::Blackbox | Here::Psu3 => Function::default(),
    };
    Some(Behaviour { main, ..Behaviour::default() })
}

/// The points of an earth bar are one piece of copper. `None` for anything else.
pub(super) fn bridges(key: StarterKey) -> Option<Vec<Vec<PointKey>>> {
    let n = screws(key);
    (n > 0).then(|| vec![NUMBERS.iter().take(n).map(|name| PointKey::def(name)).collect()])
}
