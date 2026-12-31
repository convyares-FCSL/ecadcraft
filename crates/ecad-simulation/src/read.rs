//! A drawing read into a [`Circuit`](super::model::Circuit).
//!
//! # Semantics
//! - **Points:** every connection point of the drawing, in the order of their ids, then a point for each potential of the
//!   mains. The same drawing gives the same circuit, in the same order.
//! - **Wires:** each stored wire is one link, so that it can be cut. A run of a busbar is no wire: the bar joins its ends.
//! - **Joins:** what a symbol bridges, jumper bars, the clamps of a terminal's level and the halves of a plugged connector.
//!   An arrow to another page is joined to the point its line comes to first, so that it can show what is there; a wire runs
//!   from device to device through arrows, so the arrows of one name are not joined to each other.
//! - **Devices** ([`devices`]) have the kind their stored type gives. One device can be several of a circuit's: each fuse or
//!   disconnect terminal of a strip, each output of a fuse bank or a protector and each coil of a valve is one, all with the
//!   device's id; [`Read::part_of`] tells which part each is. So is each further function of a device: the lamp in a push button.
//!   They stand in the order they are drawn: by page, from the top, from the left, so that which of two alike comes first does not hang on an id.
//! - **Which way round** a device is to be connected is told for those that have a polarity only ([`Circuit::polarised`]), by the rule
//!   Checks has for one that is reversed.
//! - **Potentials** ([`potentials`]): the mains, and a potential drawn again fed from where it is made.
//! - **Test pulses** ([`pulses`]): the points, channels and safety potentials that give one or expect one.
//! - **What a person gives** of a device ([`GivenKind`]) comes before what the drawing says ([`read_given`]): it goes in where the device is
//!   made, so that nothing after it knows the difference.
//! - **What stands in the way** is told ([`Read::behind`]): each device that nothing is known of, with what is dead only because of it.
//! - **What nothing feeds** is told ([`Read::unfed`]). A supply can be assumed for a trial ([`read_with`]); it is never assumed by
//!   itself, and never kept in the project.
//! - **What brings the current back** to a supply is told where the drawing leaves it open ([`Read::doubts`]): several 0 V that no one says the
//!   supply of, and a line that meets earth with nothing that leads back from there.
//! - **What opens and takes nothing away** is told ([`past`]), whatever rule of the reading led to that: in [`Read::supposed`], or in
//!   [`Read::doubts`] where the name that leads past it is no potential.
//! - A device drawn only on pages without checks and references (Plain ones), or with no connection points, is left out.
//!
//! Excluded: what the circuit does ([`super::solve`], [`super::run`]).

mod behind;
mod devices;
mod doubts;
mod earthed;
mod leads;
mod past;
mod phases;
mod potentials;
mod pulses;
pub mod steps;
mod table;

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::{bridged, wire_order};
use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, DeviceId, Document, PageId, PotentialId, Pt, RouteId, WireId};

use super::model::{Circuit, Device, Part, Point, Wire};
use super::script::Wrong;
use super::setup::kinds::GivenKind;
pub use behind::Behind;
pub use doubts::Doubt;
use ecad_electrical::checks::Sentence;
use ecad_electrical::circuits::paths::Paths;
use past::{Made, Past};
use table::Table;

/// What a point of the circuit is in the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Is {
    /// A connection point of a device or of an arrow.
    Point(ConnectionPointId),
    /// A potential of the mains.
    Potential(PotentialId),
}

/// What a person assumes for a trial, where the drawing does not say it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Assumed {
    /// The supply that comes in: of the potentials that follow the incoming supply, or when no line of these is drawn, of those in
    /// [`Read::unfed`] together, in the order of the potentials table: three lines and a return are three phases.
    pub incoming: Option<Supply>,
}

/// Where on the drawing something is that is told of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    One(ConnectionPointId),
    /// Two places that are joined by a name.
    Both([ConnectionPointId; 2]),
}

impl Where {
    pub fn first(self) -> ConnectionPointId {
        match self {
            Where::One(at) | Where::Both([at, _]) => at,
        }
    }

    pub fn all(self) -> impl Iterator<Item = ConnectionPointId> {
        let second = if let Where::Both([_, second]) = self { Some(second) } else { None };
        std::iter::once(self.first()).chain(second)
    }

    /// The names of the places, one after the other. `name` gives that of a point.
    pub fn words(self, name: impl Fn(ConnectionPointId) -> String) -> String {
        self.all().map(name).collect::<Vec<_>>().join(", ")
    }
}

/// What a line was taken for where the drawing could mean something else as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Supposed {
    pub line: PotentialId,
    pub taken: TakenFor,
    /// The device whose contact leads to it, or could, or what it is at both sides of.
    pub by: Part,
    /// Where on the drawing.
    pub at: Option<Where>,
}

impl Supposed {
    /// What the line was taken for and why, and what says it otherwise. `line`, `by` and `at` are the names of its three things.
    pub fn sentence(&self, line: &str, by: &str, at: &str) -> Sentence {
        let sentence = match self.taken {
            TakenFor::LedTo => Sentence::new(
                "{line} is taken to have only what comes through {by}, though it comes in at {at} too. If it is a supply of its own, type what it is fed by in the potentials table: the power supply, or the terminals or the plug it comes in at",
            ),
            TakenFor::ItsOwn => Sentence::new(
                "{line} is taken for a supply of its own that comes in at {at}, though {by} could lead to it. If it has only what comes through that, type {by} as what it is fed by in the potentials table",
            ),
            TakenFor::BehindItself => Sentence::new(
                "{line} is drawn again at {at}, behind {by} that it feeds itself, and is taken to have only what comes through that. If it is another line, give it a name of its own",
            ),
            TakenFor::FedHere => Sentence::new(
                "{line} is taken to come in at {at} and to go on from there through {by}, though the supply could come to the other side of that as well. If it does, type what {line} is fed by in the potentials table: the terminals or the plug it comes in at. Or give the two sides names of their own, and type {by} as what feeds the one behind it",
            ),
            TakenFor::PastIt => Sentence::new(
                "The name {line} joins {at} past {by}, so opening {by} takes nothing away. Give the line at one of these places a name of its own. If they are terminals, one where it comes in and one where it goes out, type what {line} is fed by in the potentials table: the terminals or the plug it comes in at",
            ),
        };
        sentence.with("line", line).with("by", by).with("at", at)
    }
}

ecad_model::word_enum! {
    /// What a line can be taken for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TakenFor {
        /// It has what comes through a contact, and nothing else, though something comes in at it too.
        LedTo,
        /// It is a supply of its own, though a contact could lead to it.
        ItsOwn,
        /// Its name is drawn again behind a contact that it feeds itself: there it has only what comes through that.
        BehindItself,
        /// It comes in at one side of a breaker, a fuse or a switch and goes on through that, though it could come in at the other.
        FedHere,
        /// Its name leads past something that opens, which then takes nothing away.
        PastIt,
    }
}

/// A drawing as a circuit, and where each thing of it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub circuit: Circuit,
    /// What each point is.
    pub points: Vec<Is>,
    /// The line potentials that are drawn and that nothing feeds, in the order of the potentials table: no supply is typed or
    /// assumed for them, and no device makes them. All that is on them is dead, and what they lead to: a line past a breaker of one
    /// of them is not listed.
    pub unfed: Vec<PotentialId>,
    /// The lines that could be fed otherwise than they were taken for, in the order of the potentials table. Typed as fed by a device
    /// one is settled, and not here any more, but for a line whose name leads past something that opens: that is told as long as it does.
    pub supposed: Vec<Supposed>,
    /// What the drawing leaves open of the ways back to its supplies: first those of the lines that come in, then the lines that meet earth,
    /// then those of one phase each that something lies between.
    /// Last what opens and is led past by the name of an arrow that is no potential, and the names that stand behind two breakers.
    pub doubts: Vec<Doubt>,
    /// The devices that nothing is known of and that have something dead behind them, from the supply on.
    pub behind: Vec<Behind>,
    /// Which part of its device each of [`Circuit::devices`] is.
    parts: Vec<Option<String>>,
    by_point: BTreeMap<ConnectionPointId, Point>,
    by_potential: BTreeMap<PotentialId, Point>,
    by_wire: BTreeMap<WireId, usize>,
    by_device: BTreeMap<DeviceId, Vec<usize>>,
}

impl Read {
    /// The point connection point `t` is.
    pub fn point_of(&self, t: ConnectionPointId) -> Option<Point> {
        self.by_point.get(&t).copied()
    }

    /// The point potential `p` of the mains is; none for a potential that a device makes or that nothing feeds.
    pub fn potential(&self, p: PotentialId) -> Option<Point> {
        self.by_potential.get(&p).copied()
    }

    /// Where wire `w` is in [`Circuit::wires`]; none for a run of a busbar.
    pub fn wire(&self, w: WireId) -> Option<usize> {
        self.by_wire.get(&w).copied()
    }

    /// Where device `c` is in [`Circuit::devices`]: once for each of its parts.
    pub fn devices_of(&self, c: DeviceId) -> &[usize] {
        self.by_device.get(&c).map(Vec::as_slice).unwrap_or_default()
    }

    /// Which part of its device the one at `index` of [`Circuit::devices`] is: a terminal's position, an output's number, a
    /// coil's points, those of a lamp in a button. None when it is the device itself.
    pub fn part_of(&self, index: usize) -> Option<&str> {
        self.parts.get(index)?.as_deref()
    }
}

/// The pairs of points always joined, each once.
#[derive(Default)]
struct Joins(BTreeSet<[Point; 2]>);

impl Joins {
    fn join(&mut self, a: Point, b: Point) {
        if a != b {
            self.0.insert([a.min(b), a.max(b)]);
        }
    }

    /// Join all of `points`, one after the other.
    fn chain(&mut self, points: impl IntoIterator<Item = Point>) {
        let mut last = None;
        for p in points {
            if let Some(l) = last {
                self.join(l, p);
            }
            last = Some(p);
        }
    }
}

/// A document as it is read, with the number of each connection point.
struct Source<'d> {
    doc: Paths<'d>,
    table: Table<'d>,
    points: BTreeMap<ConnectionPointId, Point>,
    pages: BTreeMap<PageId, usize>,
}

/// Where something is drawn, in reading order: the page, from the top, from the left.
type Place = (usize, i64, i64);

/// Hundredths of a millimetre: nearer than that is one place.
fn place(page: usize, at: Pt) -> Place {
    (page, (-at.y * 100.0).round() as i64, (at.x * 100.0).round() as i64)
}

impl<'d> Source<'d> {
    fn of(doc: &'d Document) -> Source<'d> {
        Source {
            doc: Paths::new(doc),
            table: Table::of(doc),
            points: doc.connection_points().keys().enumerate().map(|(i, t)| (*t, i)).collect(),
            pages: doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect(),
        }
    }
}

impl Source<'_> {
    fn at(&self, t: ConnectionPointId) -> Option<Point> {
        self.points.get(&t).copied()
    }

    fn both(&self, [a, b]: [ConnectionPointId; 2]) -> Option<[Point; 2]> {
        Some([self.at(a)?, self.at(b)?])
    }

    /// The numbers of the connection points `ts`.
    fn all<'t>(&'t self, ts: impl IntoIterator<Item = &'t ConnectionPointId> + 't) -> impl Iterator<Item = Point> + 't {
        ts.into_iter().filter_map(|t| self.at(*t))
    }

    /// The first place connection point `t` is drawn at, with its page.
    fn drawn_at(&self, t: ConnectionPointId) -> Option<(Place, PageId, Pt)> {
        let doc: &Document = &self.doc;
        let mut shown: Vec<_> = doc.representations_showing(t).map(|(_, r)| r).collect();
        if shown.is_empty() {
            // A symbol that lists no points shows its device's by their keys.
            shown = doc.representations_of(doc.connection_points().get(&t)?.owner.subject()).map(|(_, r)| r).collect();
        }
        let places = shown.into_iter().filter_map(|r| {
            let (_, p) = ecad_model::connectivity::derive::shown_by(doc, r).into_iter().find(|(x, _)| *x == t)?;
            Some((place(self.pages.get(&r.page).copied().unwrap_or(usize::MAX), p), r.page, p))
        });
        places.min_by_key(|(place, ..)| *place)
    }

    /// The first place device `c` is drawn at.
    fn first_place(&self, c: DeviceId) -> Option<Place> {
        let doc: &Document = &self.doc;
        let shown = doc.representations_of(ecad_model::Subject::Device(c)).flat_map(|(_, r)| {
            let page = self.pages.get(&r.page).copied().unwrap_or(usize::MAX);
            ecad_model::connectivity::derive::shown_by(doc, r).into_iter().map(move |(_, p)| place(page, p))
        });
        shown.min()
    }

    /// The device point that arrow point `t` stands for: the nearest one its own line comes to on its page, else one its line
    /// leads to by other arrows.
    fn beside(&self, t: ConnectionPointId) -> Option<ConnectionPointId> {
        let doc: &Document = &self.doc;
        let lines: Vec<RouteId> = doc.routes_at(t).collect();
        let (mut open, mut seen, mut found) = (lines.clone(), BTreeSet::new(), BTreeSet::new());
        while let Some(r) = open.pop() {
            if !seen.insert(r) {
                continue;
            }
            open.extend(doc.tees_of(r));
            for end in doc.routes().get(&r).into_iter().flat_map(|x| x.ends) {
                match end {
                    RouteEnd::Point(p) if doc.connection_points().get(&p).is_some_and(|x| x.device().is_some()) => {
                        found.insert(p);
                    }
                    RouteEnd::On { route, .. } => open.push(route),
                    RouteEnd::Point(_) | RouteEnd::Free => {}
                }
            }
        }
        let Some((_, page, from)) = self.drawn_at(t) else { return found.first().copied() };
        let far = |p: &ConnectionPointId| {
            let at = ecad_model::connectivity::derive::connection_point_position(doc, page, *p);
            at.map_or(f64::MAX, |at| (at.x - from.x).hypot(at.y - from.y))
        };
        let near = found.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        near.or_else(|| lines.first().and_then(|r| wire_order::points_of_line(doc, *r).first().copied()))
    }
}

/// The circuit of `doc`, with nothing assumed.
///
/// # Example
/// ```
/// let read = ecad_simulation::read::read(&ecad_model::Document::default());
/// assert_eq!(read.circuit, Default::default());
/// ```
pub fn read(doc: &Document) -> Read {
    read_with(doc, &Assumed::default())
}

/// The circuit of `doc` with what is `assumed` for a trial.
pub fn read_with(doc: &Document, assumed: &Assumed) -> Read {
    read_given(doc, assumed, &[])
}

/// All that is wrong with `kinds` given for `doc`: what one is missing, a name or a point that is not there. Each with the place of its kind among
/// them, from 0.
pub fn wrong_kinds(doc: &Document, kinds: &[GivenKind]) -> Vec<(usize, Wrong)> {
    if kinds.is_empty() { Vec::new() } else { devices::wrong_kinds(&Source::of(doc), kinds) }
}

/// The circuit of `doc` with what is `assumed` for a trial, and with the devices that `kinds` are given for as these have it. One that is
/// wrong ([`wrong_kinds`]) changes nothing.
pub fn read_given(doc: &Document, assumed: &Assumed, kinds: &[GivenKind]) -> Read {
    let source = Source::of(doc);
    let mut joins = Joins::default();
    let mut circuit = Circuit::default();
    let mut points: Vec<Is> = doc.connection_points().keys().map(|t| Is::Point(*t)).collect();

    let mut by_wire = BTreeMap::new();
    for (id, w) in doc.wires() {
        let Some(ends) = source.both(w.ends) else { continue };
        if w.busbar.is_some() {
            joins.join(ends[0], ends[1]);
            continue;
        }
        by_wire.insert(*id, circuit.wires.len());
        circuit.wires.push(Wire { id: *id, ends });
    }

    let mut found = devices::read(&source, kinds, &mut joins);
    // The parts of one device stay in their order.
    let mut places: BTreeMap<DeviceId, Option<Place>> = BTreeMap::new();
    found.devices.sort_by_cached_key(|(d, _)| *places.entry(d.id).or_insert_with(|| source.first_place(d.id)));
    let mut arrows = Joins::default();
    for (t, x) in doc.connection_points() {
        let (into, to) = match x.device() {
            // A terminal that can be opened joins nothing, whatever its symbol bridges.
            Some(_) if found.opened.contains(t) => continue,
            Some(_) => (&mut joins, bridged(doc, *t)),
            // The tail and the tip of an arrow are one place.
            None => (&mut arrows, source.beside(*t).into_iter().chain(doc.connection_points_of(x.owner).map(|(t, _)| t)).collect()),
        };
        if let Some(a) = source.at(*t) {
            source.all(&to).for_each(|b| into.join(a, b));
        }
    }
    let mut by_device: BTreeMap<DeviceId, Vec<usize>> = BTreeMap::new();
    let mut parts = Vec::new();
    for (d, _) in &found.devices {
        circuit.polarised.extend(devices::polarised(&source, d, &points));
    }
    for (i, (d, part)) in found.devices.into_iter().enumerate() {
        by_device.entry(d.id).or_default().push(i);
        circuit.devices.push(d);
        parts.push(part);
    }

    for (id, of) in &by_device {
        let parts: Vec<(Part, &Device)> = of.iter().filter_map(|i| Some((Part(*i), circuit.devices.get(*i)?))).collect();
        circuit.not_known.extend(devices::not_known(&source, &parts, found.given.contains(id)));
    }

    let mut names = Joins::default();
    let potentials::Found { by_potential, unfed, mut supposed, mut doubts, turned, one_phase } =
        potentials::read(&source, &mut circuit, &found.inside, assumed.incoming, &mut points, &mut names);
    circuit.pulses = pulses::read(&source, &circuit, &found.inside, &by_potential);
    let made =
        Made { inside: joins.0.iter().copied().collect(), arrows: arrows.0.iter().copied().collect(), names: names.0.iter().copied().collect() };
    circuit.joins = joins.0.into_iter().chain(arrows.0).chain(names.0).collect::<BTreeSet<_>>().into_iter().collect();
    circuit.points = points.len();
    doubts.extend(earthed::earthed(&source, &circuit));
    doubts.extend(phases::in_one_phase(&circuit, &points, &one_phase));
    let past = past::past(&source, &circuit, &points, &made);
    // Which side of it is fed is no question where it takes nothing away.
    let behind_two = past::behind_two(&source, &circuit, &points, &made, &turned);
    let led_past: BTreeSet<Part> = past.iter().map(|p| p.by).chain(behind_two.iter().flat_map(|(parts, _)| *parts)).collect();
    supposed.retain(|s| s.taken != TakenFor::FedHere || !led_past.contains(&s.by));
    for Past { by, line, at } in past {
        match line {
            Some(line) => supposed.push(Supposed { line, taken: TakenFor::PastIt, by, at: Some(Where::Both(at)) }),
            None => doubts.push(Doubt::Joined { at }),
        }
    }
    doubts.extend(behind_two.into_iter().map(|(_, doubt)| doubt));
    supposed.sort_by_cached_key(|s| source.table.place(s.line));
    let behind = behind::behind(&circuit);
    Read { circuit, points, unfed, supposed, doubts, behind, parts, by_point: source.points, by_potential, by_wire, by_device }
}
