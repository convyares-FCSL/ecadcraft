//! What a device nothing is known of can be, and the form for a kind a person picks for it, filled in from the marks of its points.
//!
//! # Semantics
//! - **It is a proposal** a person looks over, changes and agrees to. Nothing is ever run on it by itself.
//! - **The usual marks:** A1 and A2 a coil or a supply; 11-12, 21-22 closed at rest, 13-14, 23-24 open at rest, 11-12-14 a change-over;
//!   15-16, 17-18, 15-16-18 the same after a time; 95-96, 97-98 on a trip; 1-2, 3-4, 5-6 and L1-T1 to L3-T3 power; S11-S12 and S21-S22
//!   channels, S33-S34 or S34 alone a reset, Y1-Y2 a feedback loop; U, V, W a motor; X1 and X2 a lamp; + and -, L and N a supply.
//! - **A further function** is proposed in `also` where the marks say one beside the kind: X1 and X2 a lamp in a switch, C1 and C2 a shunt release
//!   in a breaker, D1 and D2 an undervoltage release.
//! - What the marks do not say is left out of the form. No marks, no form ([`proposal`]).
//! - **A reset of which one point is marked** goes back to where its wires do: from S34 through the button and the contacts of the feedback loop
//!   to a point of the relay. When that is not one point the form has S34 alone, and is refused until the other is there too.
//! - It is for the symbol when that is one of the person's own and has all points of the device, and else for the device.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::naming::words::is_digits;
use ecad_model::objects::devices::PoleKind;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, Polarity, Subject};

use super::super::super::kinds::{Says, symbol_name};
use super::super::super::names::{device_called, held_device};
use super::{FunctionKind, GivenKind, GivenWay, Of, PointUse, WayMoves};
use ecad_electrical::devices::poles::Poles;

/// The marks of a device's points, but for its earth.
struct Marks {
    labels: BTreeSet<String>,
    count: usize,
    /// The points that are stored as the plus and the minus, when there is one of each.
    poles: Option<[String; 2]>,
}

/// What one group of contact numbers is: the units of the points it has.
type Units = BTreeSet<u32>;

impl Marks {
    fn of(doc: &Document, c: DeviceId) -> Marks {
        let points = || doc.connection_points_of(c).filter(|(_, x)| !x.protective_earth);
        let label = |x: &ecad_model::ConnectionPoint| x.label.as_deref().map(|l| l.trim().to_string()).filter(|l| !l.is_empty());
        let one = |p: Polarity| {
            let mut of = points().filter(|(_, x)| x.polarity == Some(p)).filter_map(|(_, x)| label(x));
            of.next().filter(|_| of.next().is_none())
        };
        let labels: BTreeSet<String> = points().filter_map(|(_, x)| label(x)).collect();
        let poles = one(Polarity::Plus).zip(one(Polarity::Minus)).map(|(plus, minus)| [plus, minus]);
        Marks { count: points().count(), labels, poles }
    }

    fn has(&self, label: &str) -> bool {
        self.labels.contains(label)
    }

    /// `labels`, when all of them are there.
    fn all(&self, labels: &[&str]) -> Option<Vec<String>> {
        labels.iter().all(|l| self.has(l)).then(|| labels.iter().map(ToString::to_string).collect())
    }

    fn first(&self, of: &[&[&str]]) -> Option<Vec<String>> {
        of.iter().find_map(|labels| self.all(labels))
    }

    fn coil(&self) -> Option<Vec<String>> {
        self.all(&["A1", "A2"])
    }

    fn plus_minus(&self) -> Option<Vec<String>> {
        self.poles.clone().map(Vec::from).or_else(|| self.first(&[&["+", "-"], &["L+", "L-"], &["L+", "M"]]))
    }

    fn lines(&self) -> Option<Vec<String>> {
        self.first(&[&["L", "N"], &["L1", "N"], &["L1", "L2"]])
    }

    fn phases(&self) -> Option<Vec<String>> {
        self.first(&[&["U1", "V1", "W1", "U2", "V2", "W2"], &["U1", "V1", "W1"], &["U", "V", "W"]])
    }

    fn channels(&self) -> Vec<Vec<String>> {
        [["S11", "S12"], ["S21", "S22"]].iter().filter_map(|pair| self.all(pair)).collect()
    }

    fn reset(&self) -> Option<Vec<String>> {
        self.first(&[&["S33", "S34"], &["S34"]])
    }

    fn feedback(&self) -> Option<Vec<String>> {
        self.first(&[&["Y1", "Y2"], &["Y11", "Y12"], &["Y21", "Y22"], &["Y31", "Y32"]])
    }

    fn power(&self) -> Vec<Vec<String>> {
        let numbered: Vec<_> = [["1", "2"], ["3", "4"], ["5", "6"], ["7", "8"]].iter().filter_map(|pair| self.all(pair)).collect();
        if numbered.is_empty() { [["L1", "T1"], ["L2", "T2"], ["L3", "T3"]].iter().filter_map(|pair| self.all(pair)).collect() } else { numbered }
    }

    /// The contacts by the tens of their numbers.
    fn contacts(&self) -> BTreeMap<u32, Units> {
        let mut out: BTreeMap<u32, Units> = BTreeMap::new();
        let is_number = |l: &&String| (2..=3).contains(&l.len()) && is_digits(l) && !l.starts_with('0');
        for n in self.labels.iter().filter(is_number).filter_map(|l| l.parse::<u32>().ok()) {
            out.entry(n / 10).or_default().insert(n % 10);
        }
        out.retain(|_, units| [[1, 2], [3, 4], [5, 6], [7, 8]].iter().any(|pair| pair.iter().all(|n| units.contains(n))));
        out
    }

    /// The contacts as ways, each with whether its number says that it moves later or on a trip.
    fn contact_ways(&self) -> Vec<(GivenWay, bool)> {
        let mut out = Vec::new();
        for (tens, units) in self.contacts() {
            for (first, later) in [(0, false), (4, true)] {
                let has = |n: u32| units.contains(&(first + n));
                let mut add = |pole: PoleKind, of: &[u32]| {
                    let points: Vec<String> = of.iter().map(|n| (tens * 10 + first + n).to_string()).collect();
                    out.push((GivenWay::contact(pole, &points.iter().map(String::as_str).collect::<Vec<_>>()), later));
                };
                if has(1) && has(2) && has(4) && !has(3) {
                    add(PoleKind::Co, &[1, 2, 4]);
                    continue;
                }
                if has(1) && has(2) {
                    add(PoleKind::Nc, &[1, 2]);
                }
                if has(3) && has(4) {
                    add(PoleKind::No, &[3, 4]);
                }
            }
        }
        out
    }

    fn trips(&self) -> bool {
        self.contacts().get(&TRIP).is_some_and(|units| units.contains(&5) || units.contains(&7))
    }

    fn ways(&self, is: FunctionKind) -> Vec<GivenWay> {
        let pole = |points: Vec<String>, kind: PoleKind, moves: WayMoves| GivenWay { pole: kind, points, power: true, moves, closed_in: Vec::new() };
        let mut out: Vec<GivenWay> = match is {
            FunctionKind::OverloadRelay => self.power().into_iter().map(|p| pole(p, PoleKind::Nc, WayMoves::Never)).collect(),
            FunctionKind::Disconnect
            | FunctionKind::Breaker
            | FunctionKind::Fuse
            | FunctionKind::ResidualCurrentDevice
            | FunctionKind::Switch
            | FunctionKind::Relay
            | FunctionKind::LatchingRelay
            | FunctionKind::PulseRelay => self.power().into_iter().map(|p| pole(p, PoleKind::No, WayMoves::WithDevice)).collect(),
            FunctionKind::Button | FunctionKind::Selector | FunctionKind::Sensor | FunctionKind::Timer | FunctionKind::SafetyRelay => Vec::new(),
            FunctionKind::Passthrough
            | FunctionKind::SwitchedSensor
            | FunctionKind::Transmitter
            | FunctionKind::PowerSupply
            | FunctionKind::Lamp
            | FunctionKind::Motor
            | FunctionKind::Load
            | FunctionKind::Drive
            | FunctionKind::ShuntRelease
            | FunctionKind::UndervoltageRelease => return Vec::new(),
        };
        let trips = matches!(is, FunctionKind::Breaker | FunctionKind::Fuse | FunctionKind::OverloadRelay | FunctionKind::ResidualCurrentDevice);
        let delays = matches!(is, FunctionKind::Timer | FunctionKind::SafetyRelay);
        for (mut way, later) in self.contact_ways() {
            let of_trip = later && way.points.first().is_some_and(|p| p.starts_with('9') && p.len() == 2);
            way.moves = match (of_trip, later) {
                (true, _) if trips => WayMoves::OnTrip,
                // Numbers of a trip, on what has none.
                (true, _) => continue,
                (false, true) if delays => WayMoves::AfterItsTime,
                (false, _) => WayMoves::WithDevice,
            };
            out.push(way);
        }
        out
    }

    /// The points marked for `role` of a device that is `is`.
    fn role(&self, is: FunctionKind, role: PointUse) -> Option<Vec<String>> {
        match role {
            PointUse::Coil | PointUse::Set => self.coil(),
            PointUse::Reset if is == FunctionKind::SafetyRelay => self.reset(),
            PointUse::Reset => None,
            PointUse::Supply if is == FunctionKind::SafetyRelay => self.coil().or_else(|| self.plus_minus()),
            PointUse::Supply => self.plus_minus(),
            PointUse::Input if is == FunctionKind::Drive => self.all(&["L1", "L2", "L3"]).or_else(|| self.lines()),
            PointUse::Input => self.lines(),
            PointUse::Output if is == FunctionKind::PowerSupply => self.plus_minus(),
            PointUse::Output if is == FunctionKind::Drive => self.first(&[&["U", "V", "W"], &["U1", "V1", "W1"]]),
            // Which of its inputs does what no mark says alike.
            PointUse::Enable | PointUse::SpeedSignal | PointUse::Direction | PointUse::SafeStop => None,
            PointUse::Output => None,
            PointUse::Feedback => self.feedback(),
            PointUse::Points => match is {
                FunctionKind::Motor => self.phases().or_else(|| self.coil()),
                FunctionKind::Lamp => self.all(&["X1", "X2"]).or_else(|| self.plus_minus()),
                FunctionKind::Load => self.coil().or_else(|| self.all(&["X1", "X2"])).or_else(|| self.plus_minus()),
                _ => None,
            },
        }
    }

    /// What a device that is `is` has in it beside that.
    fn also(&self, of: &Of, is: FunctionKind) -> Vec<GivenKind> {
        let trips = matches!(is, FunctionKind::Breaker | FunctionKind::ResidualCurrentDevice);
        let by_hand = matches!(is, FunctionKind::Button | FunctionKind::Switch | FunctionKind::Selector);
        let known = [
            (by_hand, FunctionKind::Lamp, PointUse::Points, ["X1", "X2"]),
            (trips, FunctionKind::ShuntRelease, PointUse::Coil, ["C1", "C2"]),
            (trips, FunctionKind::UndervoltageRelease, PointUse::Coil, ["D1", "D2"]),
        ];
        let made = |(_, is, role, marks): (bool, FunctionKind, PointUse, [&str; 2])| {
            let points = self.all(&marks)?;
            let mut form = GivenKind::new(of.clone(), is);
            form.points.insert(role, points);
            Some(form)
        };
        known.into_iter().filter(|(fits, ..)| *fits).filter_map(made).collect()
    }

    /// How well the marks fit a kind; 0: it cannot be that.
    fn fits(&self, is: FunctionKind) -> u32 {
        let (coil, channels, power) = (self.coil().is_some(), !self.channels().is_empty(), self.power().len());
        let contacts = self.contact_ways();
        let (has_contacts, later) = (!contacts.is_empty(), contacts.iter().any(|(_, later)| *later));
        let (fed, lines) = (self.plus_minus().is_some(), self.lines().is_some());
        let least = match is {
            FunctionKind::SafetyRelay => 6,
            FunctionKind::Drive => 5,
            // They are in a breaker, and no device.
            FunctionKind::ShuntRelease | FunctionKind::UndervoltageRelease => return 0,
            FunctionKind::PowerSupply | FunctionKind::LatchingRelay | FunctionKind::SwitchedSensor => 3,
            _ => 2,
        };
        if self.count < least {
            return 0;
        }
        let (alone, two) = (has_contacts && !coil && !channels && power == 0, self.count == 2);
        let poles = power > 0 && !coil;
        let when = |is_so: bool, fit: u32| if is_so { fit } else { 1 };
        let drives = lines && self.role(FunctionKind::Drive, PointUse::Output).is_some();
        match is {
            FunctionKind::SafetyRelay => when(channels, 9),
            FunctionKind::Drive => when(drives, 9),
            FunctionKind::ShuntRelease | FunctionKind::UndervoltageRelease => 0,
            FunctionKind::Motor => when(self.phases().is_some(), if drives { 2 } else { 9 }),
            FunctionKind::PowerSupply => when(fed && lines, 9),
            FunctionKind::OverloadRelay => when(poles && self.trips(), 8),
            FunctionKind::Timer => when(coil, if later { 8 } else { 5 }),
            FunctionKind::Relay => when(coil, 7),
            FunctionKind::LatchingRelay => when(coil, 4),
            FunctionKind::PulseRelay => when(coil, 3),
            FunctionKind::Breaker => when(poles, if self.trips() { 7 } else { 5 }),
            FunctionKind::Disconnect => when(poles, 6),
            FunctionKind::Fuse => when(poles && power == 1, 4),
            FunctionKind::ResidualCurrentDevice => when(poles, 3),
            // Several contacts that all open are an emergency stop more often than anything else.
            FunctionKind::Switch => when(alone, if contacts.len() > 1 && contacts.iter().all(|(w, _)| w.pole == PoleKind::Nc) { 8 } else { 5 }),
            FunctionKind::Button => when(alone, 7),
            FunctionKind::Sensor => when(alone, 6),
            FunctionKind::Selector => when(alone, 4),
            FunctionKind::SwitchedSensor => when(fed && !lines && !coil, 8),
            FunctionKind::Transmitter => when(fed && !lines && !coil, 6),
            FunctionKind::Lamp => when(two, if self.has("X1") && self.has("X2") { 8 } else { 3 }),
            // A coil that moves no contact of its own is a valve more often than a relay.
            FunctionKind::Load => when(two, if coil { 8 } else { 4 }),
            FunctionKind::Passthrough => 2,
        }
    }
}

/// The tens of the numbers of trip contacts.
const TRIP: u32 = 9;

/// The kinds device `c` can be, the likeliest first: the list a person picks from. None for a slot of a PLC, and for a device with less
/// than two points.
pub fn can_be(doc: &Document, c: DeviceId) -> Vec<FunctionKind> {
    use ecad_model::Word;
    if matches!(doc.devices().get(&c).map(|d| &d.device_type), None | Some(DeviceType::PlcSlot(_) | DeviceType::PlcNode(_))) {
        return Vec::new();
    }
    let marks = Marks::of(doc, c);
    let mut fit: Vec<(u32, FunctionKind)> = FunctionKind::ALL.iter().map(|is| (marks.fits(*is), *is)).filter(|(fit, _)| *fit > 0).collect();
    fit.sort_by_key(|(fit, is)| (std::cmp::Reverse(*fit), *is));
    fit.into_iter().map(|(_, is)| is).collect()
}

/// The form for device `c` as a device of kind `is`, filled in as far as its marks say. `None`: they say nothing for that kind.
pub fn proposal(doc: &Document, c: DeviceId, is: FunctionKind) -> Option<GivenKind> {
    use super::{Asks, Takes, Told};
    use ecad_model::Word;
    let marks = Marks::of(doc, c);
    let mut form = GivenKind::new(named(doc, c)?, is);
    let takes = is.takes();
    let has = |what: Takes| takes.must.contains(&what) || takes.may.contains(&what);
    for role in PointUse::ALL.iter().filter(|role| has(Takes::Points(**role))) {
        form.points.extend(marks.role(is, *role).map(|points| (*role, points)));
    }
    if has(Takes::Told(Told::Channels)) {
        form.channels = marks.channels();
    }
    if is == FunctionKind::SafetyRelay
        && let Some([end]) = form.points.get(&PointUse::Reset).map(Vec::as_slice)
        && let Some(other) = loop_back(doc, c, end)
    {
        let both = vec![other, end.clone()];
        form.points.insert(PointUse::Reset, both);
    }
    form.ways = marks.ways(is);
    form.also = marks.also(&form.of, is);
    (!(form.points.is_empty() && form.channels.is_empty() && form.ways.is_empty())).then_some(form)
}

/// The point of device `c` that the loop from its point `end` comes back at, through the contacts of others. `None`: at none, or at several.
fn loop_back(doc: &Document, c: DeviceId, end: &str) -> Option<String> {
    let conn = doc.connectivity();
    let of = |t: ConnectionPointId| doc.connection_points().get(&t).and_then(|x| x.device());
    let label = |t: ConnectionPointId| doc.connection_points().get(&t).and_then(|x| x.label.as_deref()).map(|l| l.trim().to_string());
    let (from, _) = doc.connection_points_of(c).find(|(t, _)| label(*t).as_deref() == Some(end))?;
    let mut found: BTreeSet<String> = BTreeSet::new();
    let mut seen: BTreeSet<ConnectionPointId> = BTreeSet::new();
    let mut open = vec![from];
    while let Some(at) = open.pop() {
        let Some(net) = conn.net_of_connection_point(at).and_then(|n| conn.net(n)) else { continue };
        // A point is on one net alone: all of these are new, or none.
        if !net.connection_points.iter().all(|t| seen.insert(*t)) {
            continue;
        }
        let back: Vec<ConnectionPointId> = net.connection_points.iter().copied().filter(|t| *t != from && of(*t) == Some(c)).collect();
        if back.is_empty() {
            open.extend(
                net.connection_points
                    .iter()
                    .filter(|t| of(**t) != Some(c))
                    .flat_map(|t| of(*t).map(|d| Poles::of(doc, d).across(*t)).unwrap_or_default()),
            );
        } else {
            found.extend(back.into_iter().filter_map(label));
        }
    }
    let first = found.pop_first()?;
    found.is_empty().then_some(first)
}

/// What a kind of device `c` is given for.
pub fn named(doc: &Document, c: DeviceId) -> Option<Of> {
    let shown = doc.representations_of(Subject::Device(c)).map(|(_, r)| r);
    let own = shown.filter(|r| Says::of(doc, r).is_none_or(|says| !says.is_built_in)).find_map(|r| Some((symbol_name(doc, r)?, r)));
    let points = |of: &mut dyn Iterator<Item = ecad_model::ConnectionPointId>| of.collect::<BTreeSet<_>>();
    let all = points(&mut doc.connection_points_of(c).map(|(t, _)| t));
    match own {
        Some((symbol, r)) if points(&mut ecad_electrical::devices::merge::shown_connection_points(doc, c, r).into_iter().map(|(t, _)| t)) == all => {
            Some(Of::Symbol(symbol))
        }
        _ => {
            let held = held_device(doc, c);
            (device_called(doc, &held.name) == Some(c)).then_some(Of::Device(held))
        }
    }
}
