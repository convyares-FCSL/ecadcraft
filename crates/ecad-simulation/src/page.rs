//! What a circuit being tried shows on a page: its lines, its figures and its symbols.
//!
//! # Semantics
//! - **What stays** while a drawing is tried is read once: an [`Index`] of the circuit, and a [`Laid`] for each page. **What moves** is
//!   read from the [`Run`] each time: [`Laid::conductors`] and [`Laid::symbols`].
//! - **The potential of a piece** is that of what feeds it, so a 24 V wire past a contact is still of 24 V. Past a load it is that of
//!   the live side of the load. A line at the return of a source that is there has the potential of the return, and is not live.
//! - **What several wires share** carries all of them: it is live when one of them is, and its amps are their sum.
//! - **A wire that is cut** shows it at one place: in the middle of the longest piece it has to itself, on the page it was cut on when it
//!   is drawn there. Each side of that place shows what comes to it.
//! - **A figure** stands once for each net on a page, on the piece with the most free length of those that are live or carry a current.
//!   What comes in by the name of a potential counts in the amps of the arrow it comes in at.
//! - **A symbol is grey** when nothing says what its device is, or when it draws points the simulation has nothing for.
//!
//! Everything is in millimetres of the page. Excluded: colours, movement and how anything is drawn.

mod lines;
mod offers;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use ecad_model::connectivity::wiring::net_potential;
use ecad_model::{ConnectionPointId, DeviceId, Document, Form, ItemKind, NetKey, PageId, PotentialId, Primitive, Pt, RepresentationId, RouteId};
use ecad_model::{Representation, Subject, WireId};

use super::gaps::points_of;
use super::model::{Kind, Moves, Part, Point, Thing, reads_at};
use super::names::PositionNames;
use super::read::{Is, Read};
use super::run::{About, Run, State};
use super::signals::Beyond;
use super::solve::signals::{Source, sources};
use super::solve::{Current, Flow, drawing};
use ecad_electrical::checks::Sentence;
use lines::{Along, Lines, Piece, Via, cut_step, halves};
pub use offers::{Offer, offers};

/// A box along the axes of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Box2 {
    pub lo: Pt,
    pub hi: Pt,
}

impl Box2 {
    /// The box round `points`; none when there are none.
    pub fn round(points: impl IntoIterator<Item = Pt>) -> Option<Box2> {
        let mut points = points.into_iter().filter(|p| p.is_finite());
        let first = points.next()?;
        Some(points.fold(Box2 { lo: first, hi: first }, |b, p| Box2 {
            lo: Pt::new(b.lo.x.min(p.x), b.lo.y.min(p.y)),
            hi: Pt::new(b.hi.x.max(p.x), b.hi.y.max(p.y)),
        }))
    }

    /// Whether `p` is in it, or no further than `by` from it.
    pub fn holds(&self, p: Pt, by: f64) -> bool {
        p.x >= self.lo.x - by && p.x <= self.hi.x + by && p.y >= self.lo.y - by && p.y <= self.hi.y + by
    }

    fn area(&self) -> f64 {
        (self.hi.x - self.lo.x) * (self.hi.y - self.lo.y)
    }
}

/// A piece of a drawn line, as it stands now.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub route: RouteId,
    /// Corner by corner.
    pub points: Vec<Pt>,
    /// Every wire along it. None on a line that only brings a potential in, on one that leads nowhere and on part of a loop.
    pub wires: Vec<WireId>,
    /// It has a voltage against the return of what feeds it.
    pub live: bool,
    /// What feeds it, for its colour. `None`: nothing does, or that has no potential in the project.
    pub potential: Option<PotentialId>,
    /// Against the return.
    pub volts: f64,
    pub amps: f64,
    /// `false`: some of the current goes to a load that does not say what it draws, so it is at least this much.
    pub complete: bool,
    /// Which way to show the current going: ahead is from the first of its points to the last. `None`: no current.
    pub flow: Option<Flow>,
    /// A wire along it is cut.
    pub cut: bool,
    /// It is part of a loop, so it is not known what goes along it.
    pub looped: bool,
}

/// Where a wire that is cut shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    pub wire: WireId,
    pub at: Pt,
}

/// The volts and amps written on a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    pub route: RouteId,
    /// On the line, in the middle of where it is free.
    pub at: Pt,
    /// The line goes up and down there.
    pub upright: bool,
    /// The length of line that is free there; 0 when none is.
    pub free: f64,
    /// Against the return of what feeds it.
    pub volts: f64,
    pub amps: f64,
    /// As [`Line::complete`].
    pub complete: bool,
}

/// `230 V  1.25 A`; amps that are not complete have `≥` before them.
impl fmt::Display for Figure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Figure { volts, amps, .. } = *self;
        if volts < 99.95 {
            write!(f, "{volts:.1} V  ")?
        } else {
            write!(f, "{volts:.0} V  ")?
        }
        if !self.complete {
            write!(f, "≥ ")?;
        }
        match amps {
            a if a < 0.000_5 => write!(f, "0 A"),
            a if a < 0.099_5 => write!(f, "{:.0} mA", a * 1000.0),
            a if a < 9.995 => write!(f, "{a:.2} A"),
            a => write!(f, "{a:.1} A"),
        }
    }
}

/// The lines of a page as they stand now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conductors {
    pub lines: Vec<Line>,
    pub cuts: Vec<Cut>,
    pub figures: Vec<Figure>,
}

/// A pole or a contact a symbol draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// The two points it lies between.
    pub ends: [Pt; 2],
    pub closed: bool,
    pub power: bool,
}

/// A channel of a PLC card a symbol draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub number: u32,
    pub output: bool,
    /// What it gives or reads. Of an analogue one, whether it gives or reads anything.
    pub on: bool,
    /// The value of an analogue one, with its unit: `12.4 mA`, or `no value`.
    pub text: Option<String>,
    /// What an analogue one gives or reads beyond the range of its signal.
    pub beyond: Option<Beyond>,
    /// It reads what a person has it read.
    pub forced: bool,
    pub at: Pt,
}

/// A symbol of a part of the circuit, as it stands now.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub rep: RepresentationId,
    pub part: Part,
    pub at: Box2,
    pub state: State,
    pub contacts: Vec<Contact>,
    pub channels: Vec<Channel>,
    /// Nothing is known of what it draws.
    pub grey: bool,
    /// It tripped, shut down or broke. [`Symbol::says`] has why.
    pub flashes: bool,
    /// What is wrong with its part, in English.
    pub says: Vec<String>,
    /// The same as sentences, for a screen in another language.
    pub said: Vec<Sentence>,
    /// What it shows that is no volts and no amps: a speed, a time, a position, the value of a sensor.
    pub text: Option<String>,
    /// What a sensor gives beyond the range of its signal.
    pub beyond: Option<Beyond>,
}

/// Where a source comes out.
struct Pole {
    point: Point,
    potential: Option<PotentialId>,
    of: From,
}

#[derive(Clone, Copy)]
enum From {
    Mains(usize),
    Supply(usize),
}

/// What of a circuit is at each of its points, for all pages.
#[derive(Default)]
pub struct Index {
    wires: Vec<Vec<usize>>,
    joins: Vec<Vec<usize>>,
    busbars: BTreeSet<usize>,
    poles: Vec<Pole>,
}

impl Index {
    /// Of the circuit `read` from `doc`.
    pub fn of(doc: &Document, read: &Read) -> Index {
        let circuit = &read.circuit;
        let at_points = |ends: &mut dyn Iterator<Item = [Point; 2]>| {
            let mut at = vec![Vec::new(); circuit.points];
            for (i, ends) in ends.enumerate() {
                for p in ends {
                    if let Some(x) = at.get_mut(p) {
                        x.push(i);
                    }
                }
            }
            at
        };
        let (wires, joins) = (at_points(&mut circuit.wires.iter().map(|w| w.ends)), at_points(&mut circuit.joins.iter().copied()));
        let bar_ends = doc.wires().values().filter(|w| w.busbar.is_some()).filter_map(|w| {
            let (a, b) = (read.point_of(w.ends[0])?, read.point_of(w.ends[1])?);
            Some([a.min(b), a.max(b)])
        });
        let busbars = bar_ends.filter_map(|ends| joins.get(ends[0])?.iter().copied().find(|j| circuit.joins.get(*j) == Some(&ends))).collect();

        let mains = circuit.mains.iter().enumerate();
        let mut poles: Vec<Pole> = mains
            .flat_map(|(m, mains)| mains.lines.iter().map(move |l| Pole { point: l.point, potential: Some(l.potential), of: From::Mains(m) }))
            .collect();
        let potential = |p: Point| {
            let Some(Is::Point(t)) = read.points.get(p) else { return None };
            let conn = doc.connectivity();
            net_potential(doc, conn.net(conn.net_of_connection_point(*t)?)?).id
        };
        for (d, device) in circuit.devices.iter().enumerate() {
            if let Some(Kind::Supply(supply)) = &device.kind {
                poles.extend(supply.output.map(|point| Pole { point, potential: potential(point), of: From::Supply(d) }));
            }
            if let Some(Kind::Drive(drive)) = &device.kind {
                poles.extend(drive.output.map(|point| Pole { point, potential: potential(point), of: From::Supply(d) }));
            }
        }
        Index { wires, joins, busbars, poles }
    }

    fn wires_at(&self, p: Point) -> &[usize] {
        self.wires.get(p).map(Vec::as_slice).unwrap_or_default()
    }

    fn joins_at(&self, p: Point) -> &[usize] {
        self.joins.get(p).map(Vec::as_slice).unwrap_or_default()
    }

    fn is_busbar(&self, join: usize) -> bool {
        self.busbars.contains(&join)
    }

    /// The mains whose potential comes in at the arrow `arrow`.
    pub fn mains_of_arrow(&self, doc: &Document, read: &Read, arrow: ecad_model::AidId) -> Option<Thing> {
        let circuit = &read.circuit;
        let beside = |p: Point| {
            let ends = self.joins_at(p).iter().filter_map(|j| circuit.joins.get(*j));
            ends.map(move |ends| if ends[0] == p { ends[1] } else { ends[0] })
        };
        let of = |p: Point| circuit.mains.iter().position(|m| m.lines.iter().any(|l| l.point == p));
        let points = doc.connection_points_of(arrow).filter_map(|(t, _)| read.point_of(t));
        points.flat_map(beside).flat_map(beside).find_map(of).map(Thing::Mains)
    }

    /// The potential that feeds each node.
    fn potentials(&self, run: &Run) -> BTreeMap<usize, PotentialId> {
        let now = run.solution();
        let mut out: BTreeMap<usize, PotentialId> = BTreeMap::new();
        for pole in &self.poles {
            let is_there = match pole.of {
                From::Mains(m) => run.has_mains(m),
                // A drive that gives its phases turns.
                From::Supply(d) => matches!(run.state(Part(d)), Some(State::On | State::Turning { .. })),
            };
            if let (true, Some(node), Some(potential)) = (is_there, now.node(pole.point), pole.potential) {
                out.entry(node).or_insert(potential);
            }
        }
        // What a load lets a voltage through to.
        let mut beyond: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let loads = run.circuit().devices.iter().flat_map(drawing).flat_map(|(_, pairs)| pairs);
        for [a, b] in loads.chain(sources(run.circuit()).iter().map(Source::branch_ends)) {
            if let (true, true, Some(x), Some(y)) = (now.live(a), now.live(b), now.node(a), now.node(b)) {
                beyond.entry(x).or_default().push(y);
                beyond.entry(y).or_default().push(x);
            }
        }
        let mut next: VecDeque<(usize, PotentialId)> = out.iter().map(|(node, p)| (*node, *p)).collect();
        while let Some((node, potential)) = next.pop_front() {
            for to in beyond.get(&node).into_iter().flatten() {
                if !out.contains_key(to) {
                    out.insert(*to, potential);
                    next.push_back((*to, potential));
                }
            }
        }
        out
    }
}

/// A symbol where it is drawn, with what it draws of its part.
#[derive(Debug, Clone, PartialEq)]
struct Stood {
    rep: RepresentationId,
    part: Part,
    at: Box2,
    /// By their place among the ways of the part.
    contacts: Vec<(usize, [Pt; 2])>,
    channels: Vec<(u32, bool, Pt)>,
    /// All its points that belong to the part.
    points: Vec<Pt>,
    is_known: bool,
    /// What its positions are called.
    positions: PositionNames,
}

/// How far from its box a symbol is still pointed at where another's text lies over it: the line of a contact is the edge of its box.
const EDGE_MM: f64 = 0.5;

/// A page as it is drawn, ready to show a run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Laid {
    lines: Lines,
    symbols: Vec<Stood>,
}

impl Laid {
    /// `page` of `doc`, with the circuit `read` from it. The figures keep clear of the symbols, and of `texts`.
    pub fn of(doc: &Document, read: &Read, index: &Index, page: PageId, texts: &[Box2]) -> Laid {
        let mut symbols = Vec::new();
        let mut taken = texts.to_vec();
        for (id, r) in doc.representations_on(page) {
            let Subject::Device(device) = r.subject else { continue };
            if matches!(r.form, Form::Footprint(_)) {
                continue;
            }
            let Some(at) = box_of(doc, device, r) else { continue };
            taken.push(at);
            symbols.extend(stood(doc, read, id, r, device, at));
        }
        Laid { lines: Lines::of(doc, read, index, page, &taken), symbols }
    }

    /// The lines as they stand now. `cut_on`: the page each wire was cut on.
    pub fn conductors(&self, index: &Index, run: &Run, cut_on: &BTreeMap<WireId, PageId>) -> Conductors {
        let now = Now { run, potentials: index.potentials(run) };
        let circuit = run.circuit();
        let mut cuts = Cuts::new();
        for ((web, w), way) in &self.lines.ways {
            if let Some(wire) = circuit.wires.get(*w).filter(|wire| run.is_cut(wire.id)) {
                cuts.insert((*web, *w), cut_step(way, cut_on.get(&wire.id).copied()));
            }
        }
        let mut out = Conductors::default();
        let mut best: BTreeMap<NetKey, Figure> = BTreeMap::new();
        for piece in &self.lines.pieces {
            let marks: Vec<(WireId, Point, Point, bool)> = piece
                .along
                .iter()
                .filter_map(|a| {
                    let Via::Wire(w) = a.via else { return None };
                    let wire = circuit.wires.get(w)?;
                    (*cuts.get(&(piece.web, w))? == Some(a.step)).then_some((wire.id, wire.ends[0], wire.ends[1], a.ahead))
                })
                .collect();
            let middle = if marks.is_empty() { None } else { halves(&piece.points) };
            if let Some([first, second]) = middle {
                let at = second.first().copied().unwrap_or_default();
                out.cuts.extend(marks.iter().map(|(wire, ..)| Cut { wire: *wire, at }));
                if let ([_], [(_, a, b, ahead)]) = (piece.along.as_slice(), marks.as_slice()) {
                    let (from, to) = if *ahead { (*a, *b) } else { (*b, *a) };
                    out.lines.push(now.line(piece, first, &[from], &cuts));
                    out.lines.push(now.line(piece, second, &[to], &cuts));
                    continue;
                }
            }
            let line = now.line(piece, piece.points.clone(), &now.points(piece, &cuts), &cuts);
            if let (Some(net), Some(spot), true) = (piece.net, piece.spot, (line.live || line.flow.is_some()) && !line.looped)
                && best.get(&net).is_none_or(|f| spot.free > f.free)
            {
                let Line { route, volts, amps, complete, .. } = line;
                best.insert(net, Figure { route, at: spot.at, upright: spot.upright, free: spot.free, volts, amps, complete });
            }
            out.lines.push(line);
        }
        out.figures = best.into_values().collect();
        out
    }

    /// The symbols as they stand now.
    pub fn symbols(&self, run: &Run) -> Vec<Symbol> {
        self.symbols.iter().filter_map(|s| s.now(run)).collect()
    }

    /// The part, or the channel of a PLC card, that symbol `rep` draws nearest to `at`.
    pub fn part_of(&self, rep: RepresentationId, at: Pt) -> Option<Thing> {
        let of = self.symbols.iter().filter(|s| s.rep == rep);
        Some(of.map(|s| (s.far(at), s)).min_by(|a, b| a.0.total_cmp(&b.0))?.1.thing(at))
    }

    /// What a click at `at` that takes something of symbol `rep` means: what that symbol draws nearest. Where only a text of it reaches into
    /// another symbol, that other one; the texts of what stands inside a box are not the box's.
    pub fn meant_at(&self, rep: RepresentationId, at: Pt) -> Option<Thing> {
        let own = self.symbols.iter().find(|s| s.rep == rep)?.at;
        let is_inside = |b: &Box2| b.holds(own.lo, 0.0) && b.holds(own.hi, 0.0);
        let other = if own.holds(at, EDGE_MM) { None } else { self.smallest_at(at, EDGE_MM) };
        let meant = other.filter(|s| !is_inside(&s.at)).map_or(rep, |s| s.rep);
        self.part_of(meant, at)
    }

    fn smallest_at(&self, at: Pt, by: f64) -> Option<&Stood> {
        let holds = self.symbols.iter().filter(|s| s.at.holds(at, by));
        holds.min_by(|a, b| a.at.area().total_cmp(&b.at.area()))
    }

    /// What the smallest symbol whose box holds `at` draws there.
    pub fn part_at(&self, at: Pt) -> Option<Thing> {
        self.part_of(self.smallest_at(at, 0.0)?.rep, at)
    }

    /// The wire along line `route` at the place nearest to `at`: `usual` where that is one of several, and else the first of them.
    pub fn wire_at(&self, run: &Run, route: RouteId, at: Pt, usual: Option<WireId>) -> Option<WireId> {
        let far = |piece: &&Piece| {
            let legs = piece.points.iter().zip(piece.points.iter().skip(1));
            legs.map(|(a, b)| ecad_model::geometry::geom::nearest_on_segment(at, *a, *b).dist(at)).fold(f64::INFINITY, f64::min)
        };
        let pieces = self.lines.pieces.iter().filter(|p| p.route == route);
        let piece = pieces.min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let wires = wires_along(run, &piece.along);
        let of_circuit = usual.filter(|w| run.wire(*w).is_some());
        match of_circuit {
            Some(w) if wires.is_empty() || wires.contains(&w) => Some(w),
            _ => wires.first().copied(),
        }
    }
}

fn wires_along(run: &Run, along: &[Along]) -> Vec<WireId> {
    let wire = |a: &Along| if let Via::Wire(w) = a.via { Some(run.circuit().wires.get(w)?.id) } else { None };
    along.iter().filter_map(wire).collect()
}

/// Of each wire that is cut, by the lines it is drawn with, the step of its way where it shows it.
type Cuts = BTreeMap<(usize, usize), Option<usize>>;

/// A run at one moment, with what feeds each node.
struct Now<'r> {
    run: &'r Run,
    potentials: BTreeMap<usize, PotentialId>,
}

impl Now<'_> {
    fn potential(&self, p: Point) -> Option<PotentialId> {
        self.potentials.get(&self.run.solution().node(p)?).copied()
    }

    /// The points that have the voltages of `piece`: of each wire along it, the end on this side of its cut.
    fn points(&self, piece: &Piece, cuts: &Cuts) -> Vec<Point> {
        let circuit = self.run.circuit();
        let mut out = Vec::new();
        for a in &piece.along {
            match a.via {
                Via::Join(j) => out.extend(circuit.joins.get(j).map(|ends| ends[0])),
                Via::Wire(w) => {
                    let Some(ends) = circuit.wires.get(w).map(|w| w.ends) else { continue };
                    match cuts.get(&(piece.web, w)) {
                        None => out.push(ends[0]),
                        Some(Some(step)) if a.step < *step => out.push(ends[0]),
                        Some(Some(step)) if a.step > *step => out.push(ends[1]),
                        Some(_) => out.extend(ends),
                    }
                }
            }
        }
        if out.is_empty() { piece.near.into_iter().collect() } else { out }
    }

    /// `piece` between `points`, with the voltage of the first live one of `at`.
    fn line(&self, piece: &Piece, points: Vec<Pt>, at: &[Point], cuts: &Cuts) -> Line {
        let live = at.iter().copied().find(|p| self.run.is_live(*p));
        let fed = live.or_else(|| at.iter().copied().find(|p| self.potential(*p).is_some()));
        let sum = self.sum(&piece.along);
        Line {
            route: piece.route,
            points,
            wires: wires_along(self.run, &piece.along),
            live: live.is_some(),
            potential: fed.and_then(|p| self.potential(p)),
            volts: live.map_or(0.0, |p| self.run.volts(p).size()),
            amps: sum.amps(),
            complete: sum.complete,
            flow: sum.flow,
            cut: piece.along.iter().any(|a| matches!(a.via, Via::Wire(w) if cuts.contains_key(&(piece.web, w)))),
            looped: piece.looped,
        }
    }

    /// All that flows along a piece, from its first point to its last. It is shown going the way the most of it goes.
    fn sum(&self, along: &[Along]) -> Current {
        let mut sum = Current { ac: [0.0; 2], dc: 0.0, complete: true, flow: None };
        let mut most: Option<Current> = None;
        for a in along {
            let mut one = match a.via {
                Via::Wire(w) => self.run.solution().wire(w),
                Via::Join(j) => self.run.solution().join(j),
            };
            if !a.ahead {
                one = Current { ac: one.ac.map(|x| -x), dc: -one.dc, flow: one.flow.map(turned), ..one };
            }
            sum = Current {
                ac: [sum.ac[0] + one.ac[0], sum.ac[1] + one.ac[1]],
                dc: sum.dc + one.dc,
                complete: sum.complete && one.complete,
                flow: None,
            };
            if one.flow.is_some() && most.is_none_or(|m| one.amps() > m.amps()) {
                most = Some(one);
            }
        }
        // Where the sum is against the largest of them, it goes against it too.
        if let Some(most) = most.filter(|_| sum.amps() > CLEAR_AMPS) {
            let along = sum.ac[0] * most.ac[0] + sum.ac[1] * most.ac[1] + sum.dc * most.dc;
            sum.flow = if along >= 0.0 { most.flow } else { most.flow.map(turned) };
        }
        sum
    }
}

/// Under this the currents along a piece cancel out, in amperes.
const CLEAR_AMPS: f64 = 1e-6;

fn turned(flow: Flow) -> Flow {
    match flow {
        Flow::Ahead => Flow::Back,
        Flow::Back => Flow::Ahead,
    }
}

/// The box round what `r` draws of device `device`.
fn box_of(doc: &Document, device: DeviceId, r: &Representation) -> Option<Box2> {
    if let Some((definition, placement)) = ecad_electrical::devices::tags::rep_definition(doc, r) {
        let placed = ecad_electrical::devices::texts::placed_box(definition, &placement).filter(|_| placement.is_valid());
        return placed.map(|(lo, hi)| Box2 { lo, hi });
    }
    let drawn: Vec<Primitive> =
        r.items.iter().filter_map(|i| if let ItemKind::Primitive(p) = &doc.items().get(i)?.kind { Some(p.clone()) } else { None }).collect();
    let corners = ecad_model::geometry::geom::extents(&drawn).into_iter().flat_map(|(lo, hi)| [lo, hi]);
    let points = ecad_electrical::references::devices::classify::connection_point_points(doc, device, r).into_iter().map(|(_, p)| p);
    Box2::round(corners.chain(points))
}

/// What symbol `id` of `device` stands for: each part of it that it draws, and else the device as a whole.
fn stood(doc: &Document, read: &Read, id: RepresentationId, r: &Representation, device: DeviceId, at: Box2) -> Vec<Stood> {
    let shown = ecad_electrical::references::devices::classify::connection_point_points(doc, device, r);
    let place: BTreeMap<Point, Pt> = shown.iter().filter_map(|(t, p): &(ConnectionPointId, Pt)| Some((read.point_of(*t)?, *p))).collect();
    // The points of channels, and not the supply or the common they share.
    let is_channel = |t: ConnectionPointId| ecad_electrical::plc::channels::point_of(doc, t).is_some();
    let of_channels = shown.iter().filter(|(t, _)| is_channel(*t)).filter_map(|(t, p)| Some((read.point_of(*t)?, *p)));
    let of_channels: BTreeMap<Point, Pt> = of_channels.collect();
    let parts = read.devices_of(device);
    let of = |i: usize| {
        let device = read.circuit.devices.get(i)?;
        let points: Vec<Pt> = points_of(device).iter().filter_map(|p| place.get(p).copied()).collect();
        let both = |ends: [Point; 2]| Some([*place.get(&ends[0])?, *place.get(&ends[1])?]);
        let contacts = device.ways.iter().enumerate().filter_map(|(n, w)| Some((n, both(w.ends)?))).collect();
        let mut channels: Vec<(u32, bool, Pt)> = Vec::new();
        for way in &device.ways {
            if let Moves::Channel(n) = way.moves
                && let Some(p) = way.ends.iter().find_map(|p| of_channels.get(p))
            {
                channels.push((n, true, *p));
            }
        }
        if let Some(Kind::Card(card)) = &device.kind {
            let first = |points: &[Point]| points.iter().find_map(|p| of_channels.get(p)).copied();
            channels.extend(card.inputs.iter().filter_map(|x| Some((x.channel, false, first(&x.ends)?))));
            // The last of its points can be the common of all.
            channels.extend(card.value_outputs.iter().filter_map(|x| Some((x.channel, true, first(&x.ends[..1])?))));
            channels.extend(card.value_inputs.iter().filter_map(|x| Some((x.channel, false, first(reads_at(x).get(..1)?)?))));
        }
        let is_known = device.kind.is_some() && (!points.is_empty() || place.is_empty() || device.kind == Some(Kind::Passthrough));
        Some(Stood { rep: id, part: Part(i), at, contacts, channels, points, is_known, positions: PositionNames::of(doc, device) })
    };
    let all: Vec<Stood> = parts.iter().filter_map(|i| of(*i)).collect();
    if all.iter().any(|s| !s.points.is_empty()) {
        return all.into_iter().filter(|s| !s.points.is_empty()).collect();
    }
    // Of a strip, the strip; of a device in parts whose symbol draws none of them, the first.
    let whole = all.iter().position(|s| read.part_of(s.part.0).is_none()).unwrap_or(0);
    all.into_iter().nth(whole).into_iter().collect()
}

impl Stood {
    /// How far `at` is from what it draws of its part.
    fn far(&self, at: Pt) -> f64 {
        let ways = self.contacts.iter().map(|(_, [a, b])| ecad_model::geometry::geom::nearest_on_segment(at, *a, *b));
        ways.chain(self.points.iter().copied()).map(|p| p.dist(at)).fold(f64::INFINITY, f64::min)
    }

    fn thing(&self, at: Pt) -> Thing {
        match self.channels.iter().min_by(|a, b| a.2.dist(at).total_cmp(&b.2.dist(at))) {
            Some((n, true, _)) => Thing::Output(self.part, *n),
            Some((n, false, _)) => Thing::Input(self.part, *n),
            None => Thing::Part(self.part),
        }
    }

    fn now(&self, run: &Run) -> Option<Symbol> {
        let device = run.circuit().devices.get(self.part.0)?;
        let state = run.state(self.part)?;
        let contacts = self
            .contacts
            .iter()
            .filter_map(|(n, ends)| Some(Contact { ends: *ends, closed: run.is_closed(self.part, *n)?, power: device.ways.get(*n)?.power }));
        let channels = self.channels.iter().map(|(number, output, at)| {
            let thing = if *output { Thing::Output(self.part, *number) } else { Thing::Input(self.part, *number) };
            let value = run.value(thing);
            let on = if *output { run.output(self.part, *number) } else { run.input(self.part, *number) };
            Channel {
                number: *number,
                output: *output,
                on: on.unwrap_or_else(|| value.as_ref().is_some_and(|v| v.is.is_some())),
                text: value.map(|v| v.to_string()),
                beyond: run.beyond(thing),
                forced: !output && (run.forced(self.part, *number).is_some() || run.forced_to(self.part, *number).is_some()),
                at: *at,
            }
        });
        let mut said: Vec<Sentence> = run.notices().iter().filter(|n| n.about == About::Device(self.part)).map(|n| n.what.sentence()).collect();
        let flashes = matches!(state, State::Tripped | State::Broken);
        // What a person made of it is no notice.
        if said.is_empty() {
            match state {
                State::Tripped => said.push(Sentence::new("tripped by hand")),
                State::Broken => said.push(Sentence::new("burnt out")),
                State::Unknown
                | State::Joined
                | State::Off
                | State::On
                | State::PulledIn
                | State::Lit
                | State::Working
                | State::Turning { .. }
                | State::Jammed
                | State::At { .. }
                | State::WaitsForReset
                | State::WaitsForFeedback
                | State::WaitsForChannel
                | State::InFault => {}
            }
        }
        Some(Symbol {
            rep: self.rep,
            part: self.part,
            at: self.at,
            state,
            contacts: contacts.collect(),
            channels: channels.collect(),
            grey: !self.is_known,
            flashes,
            says: said.iter().map(Sentence::english).collect(),
            said,
            text: text(run, self.part, state, &self.positions),
            beyond: run.beyond(Thing::Part(self.part)),
        })
    }
}

/// What a part shows in words beside its symbol.
fn text(run: &Run, part: Part, state: State, positions: &PositionNames) -> Option<String> {
    if let Some(time) = run.timing(part) {
        return Some(format!("{:.1} s left", f64::from(time.of_ms.saturating_sub(time.ran_ms)) / 1000.0));
    }
    if let Some(value) = run.value(Thing::Part(part)) {
        return Some(value.to_string());
    }
    match state {
        State::Turning { forward, speed } => Some(format!("{} {:.0} %", if forward { "forward" } else { "backward" }, speed * 100.0)),
        State::Jammed => Some("jammed".into()),
        State::At { position } => Some(positions.own(position).map_or_else(|| format!("position {position}"), |name| format!("at {name}"))),
        State::WaitsForReset => Some("waits for its reset".into()),
        State::WaitsForFeedback => Some("waits for its feedback loop".into()),
        State::WaitsForChannel => Some("waits for both channels".into()),
        State::InFault => Some("in fault".into()),
        State::Unknown | State::Joined | State::Off | State::On | State::Tripped | State::PulledIn | State::Lit | State::Working | State::Broken => {
            None
        }
    }
}
