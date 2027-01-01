//! A DC device connected the wrong way round: its + on `0V`, or its − on `24V`.
//!
//! # Semantics
//! - Only a device that has a polarity is judged ([`crate::devices::polarity`]): a plain coil or lamp works either way.
//! - Which point is + and which is − is each point's stored polarity, never its label. A point with none is not judged.
//! - What a point is on is the potential its net names, else the one it comes to through terminals, plugs, fuses and
//!   breakers. A contact is not crossed: what it switches may be reversed on purpose (a DC motor's reversing contacts).
//! - The + is wrong on a return and the − on a line, by the kind the potentials table gives them. A line whose supply is
//!   below zero (`-15 V DC`) is the other way round: the − belongs on it, with the + on the return. A potential with no
//!   kind, an earth, one with an AC supply, one left out of the checks and a net that comes to both kinds say nothing.
//! - A − on one line with the + on another is a supply on top of another or a load between two lines, not a fault, as long
//!   as the + is on the higher voltage. A line with no voltage typed is not compared with another.
//! - One row per device, with both points in it when both are wrong: it is one mistake.
//! - Points joined to each other are the short's row ([`super::miswired`]), not one here.

use crate::circuits::paths::Paths;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::{DeviceType, Polarity};

use super::miswired::{device_shorts, net_of};
use super::places::connection_point_place;
use super::*;
use crate::circuits::trace::{MAX_TRACE_NETS, Step, step};
use crate::devices::poles::Poles;
use crate::devices::traits::Protects;

/// The points on the other side of `t` in what always conducts: a terminal, a plug, a fuse or a breaker.
fn across(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { return Vec::new() };
    match doc.devices().get(&c).map(|d| &d.device_type) {
        Some(DeviceType::TerminalStrip(_)) => crate::terminal_strips::terminal_blocks::positions(doc, c)
            .into_iter()
            .find_map(|p| p.levels.into_values().find(|ts| ts.contains(&t)))
            .unwrap_or_default(),
        Some(DeviceType::Connector(_)) => match step(&Paths::new(doc), t) {
            Step::Cross(ts) => ts,
            Step::Found(..) | Step::Stop => Vec::new(),
        },
        Some(DeviceType::Protection(p)) if p.overcurrent() => {
            if p.kind().by_output() {
                // Every output is fed from its one + point.
                let feeds = |y: &ecad_model::ConnectionPoint| y.polarity == Some(Polarity::Plus);
                let way = doc.load_side(t);
                doc.connection_points_of(c).filter(|(_, y)| way && feeds(y)).map(|(id, _)| id).collect()
            } else {
                Poles::of(doc, c).across_main(t)
            }
        }
        _ => Vec::new(),
    }
}

/// Where a potential is against the return.
#[derive(Clone, Copy, PartialEq)]
enum Level {
    Return,
    /// A DC line of this voltage, below zero for a negative one.
    Dc(f64),
    /// A line with no voltage typed: above the return.
    Unknown,
}

impl Level {
    fn is_below(self) -> bool {
        matches!(self, Level::Dc(v) if v < 0.0)
    }

    fn is_above(self) -> bool {
        match self {
            Level::Dc(v) => v > 0.0,
            Level::Unknown => true,
            Level::Return => false,
        }
    }

    /// Whether both are lines and this one is on the lower voltage.
    fn is_line_under(self, other: Level) -> bool {
        matches!((self, other), (Level::Dc(a), Level::Dc(b)) if a < b)
    }
}

/// The potential point `t` is on, as its name and its level; none when that can't be told. The nets read are added to
/// `nets`.
fn pole_of(doc: &Document, t: ConnectionPointId, nets: &mut BTreeSet<NetKey>) -> Option<(String, Level)> {
    let table = &doc.settings().wiring;
    let mut next = vec![net_of(doc, t)?.0];
    let mut seen = BTreeSet::new();
    let mut found: Option<(String, Level)> = None;
    while let Some(id) = next.pop() {
        if !seen.insert(id) {
            continue;
        }
        nets.insert(id);
        if seen.len() > MAX_TRACE_NETS {
            return None;
        }
        let Some(net) = doc.connectivity().net(id) else { continue };
        let on = wiring::net_potential(doc, net);
        let Some(name) = on.name else {
            next.extend(net.connection_points.iter().flat_map(|t| across(doc, *t)).filter_map(|t| Some(net_of(doc, t)?.0)));
            continue;
        };
        let row = table.potential(&name)?;
        if on.mixed || !row.checked || matches!(row.supply, Some(Supply::Ac1 { .. } | Supply::Ac3 { .. })) {
            return None;
        }
        let level = match row.kind? {
            PotentialKind::Phase | PotentialKind::DcPlus | PotentialKind::DcMinus | PotentialKind::Control | PotentialKind::Safety => {
                match row.supply {
                    Some(Supply::Dc { nominal }) => Level::Dc(nominal.0),
                    Some(Supply::Ac1 { .. } | Supply::Ac3 { .. }) | None => Level::Unknown,
                }
            }
            PotentialKind::Neutral | PotentialKind::Dc0V => Level::Return,
            PotentialKind::Earth | PotentialKind::Pen | PotentialKind::Signal | PotentialKind::Custom => return None,
        };
        if found.as_ref().is_some_and(|f| f.1 != level) {
            return None;
        }
        found.get_or_insert((name, level));
    }
    found
}

/// Whether the two outputs of a supply, its + and its -, are connected the wrong way round: the + on a return, or the - on a line.
/// The same rule gives the Checks row of a reversed device. Where neither point is on a net that says which it is, they are not.
pub fn is_swapped(doc: &Document, [plus, minus]: [ConnectionPointId; 2]) -> bool {
    let level = |t| pole_of(doc, t, &mut BTreeSet::new()).map(|(_, level)| level);
    match (level(plus), level(minus)) {
        (Some(plus), Some(minus)) if plus.is_line_under(minus) => true,
        (Some(Level::Return), minus) => !minus.is_some_and(Level::is_below),
        (plus, Some(minus)) => minus.is_above() && !plus.is_some_and(Level::is_above),
        (Some(_) | None, None) => false,
    }
}

/// The row of device `c` when it is connected the wrong way round, and the nets read to tell.
pub(super) fn reversed(doc: &Document, c: DeviceId) -> (Vec<Check>, BTreeSet<NetKey>) {
    let mut nets = BTreeSet::new();
    if !crate::devices::polarity::has_polarity(doc, c) {
        return (Vec::new(), nets);
    }
    let mut on: Vec<(ConnectionPointId, Polarity, String, Level)> = Vec::new();
    for (t, x) in doc.connection_points_of(c) {
        if let Some(polarity) = x.polarity
            && let Some((name, level)) = pole_of(doc, t, &mut nets)
        {
            on.push((t, polarity, name, level));
        }
    }
    let any = |polarity: Polarity, at: &dyn Fn(&str, Level) -> bool| on.iter().any(|(_, p, name, level)| *p == polarity && at(name, *level));
    // Where the − is higher than a + on another line, both are wrong.
    let plus = on.iter().find(|(_, p, _, level)| {
        *p == Polarity::Plus
            && match *level {
                Level::Return => !any(Polarity::Minus, &|_, l| l.is_below()),
                l if any(Polarity::Minus, &|_, m| l.is_line_under(m)) => true,
                l => l.is_below() && any(Polarity::Minus, &|_, m| !m.is_below()),
            }
    });
    let minus = on.iter().find(|(_, p, name, level)| {
        *p == Polarity::Minus
            && (any(Polarity::Plus, &|_, l| l.is_line_under(*level))
                || (level.is_above() && !any(Polarity::Plus, &|other, l| l.is_above() && other != name)))
    });
    let Some(first) = plus.or(minus) else { return (Vec::new(), nets) };
    if device_shorts(doc, c).iter().any(|r| matches!(r.kind, Kind::LoadShorted | Kind::SupplyShorted)) {
        return (Vec::new(), nets);
    }
    let label = |t: ConnectionPointId| crate::devices::merge::label_of(doc, t);
    let said = match (plus, minus) {
        (Some(a), Some(b)) => {
            // `1 (+)`; a point labelled with its sign is just that.
            let named =
                |t, p: Polarity| Some(label(t)).filter(|l| l != p.sign()).map_or_else(|| p.sign().to_string(), |l| format!("{l} ({})", p.sign()));
            Sentence::new("{tag} is reversed: {a} is on {potential} and {b} is on {other}")
                .with("a", Fill::own(named(a.0, a.1)))
                .with("potential", a.2.clone())
                .with("b", Fill::name(About::ConnectionPoint(b.0), named(b.0, b.1)))
                .with("other", b.2.clone())
        }
        _ => Sentence::new("{tag}: {point} is a {sign} point, but it is on {potential}")
            .with("point", Fill::own(label(first.0)))
            .with("sign", first.1.sign().to_string())
            .with("potential", first.2.clone()),
    };
    let said = said.with("tag", Fill::own(crate::devices::tags::tag_words(doc, c)));
    let (page, at) = connection_point_place(doc, first.0);
    (vec![Check { kind: Kind::Reversed, page, at, object: Object::ConnectionPoint(first.0), said, fix: None }], nets)
}
