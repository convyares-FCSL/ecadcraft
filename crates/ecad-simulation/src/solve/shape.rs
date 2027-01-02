//! What a solve needs of a circuit and that no act, no fault and no time changes.
//!
//! # Semantics
//! - It is made once for a trial and holds everything the circuit **has**: every wire, cut or not, and every way, open or closed. What is
//!   closed, there and whole at a moment is in the [`Setting`], and is looked at anew in every solve.
//! - **The rails** are where a solve cuts the circuit into parts: the N, the 0 V and the like, on which so much lands that they join nearly all
//!   of a plant into one. A cut there leaves what hangs together by itself.
//! - It belongs to the circuit it was made of. With another one its places mean nothing.

use super::super::model::{Circuit, Device, Kind, Point};
use super::super::pulses::lower_first;
use super::network::Joined;
use super::signals::{Source, sources};
use super::{Link, Setting, drawing, siemens};

/// One load between two points, as it is when it takes its rated current.
#[derive(Debug, Clone)]
pub(super) struct Draws {
    pub(super) ends: [Point; 2],
    pub(super) siemens: f64,
    /// Whether it says what it draws.
    pub(super) known: bool,
}

/// What a device lies between, whatever it does.
#[derive(Debug, Clone)]
pub(super) struct Lies {
    pub(super) draws: Vec<Draws>,
    /// Of a drive, the pairs of points it is fed between.
    pub(super) fed: Vec<[Point; 2]>,
}

impl Lies {
    fn of(device: &Device) -> Lies {
        let mut draws = Vec::new();
        for (rated, pairs) in drawing(device) {
            let (siemens, known) = siemens(&rated, pairs.len() > 1);
            draws.extend(pairs.into_iter().map(|ends| Draws { ends, siemens, known }));
        }
        Lies { draws, fed: if let Some(Kind::Drive(drive)) = &device.kind { drive.fed_between() } else { Vec::new() } }
    }
}

/// The points, wires, joins, ways, loads and sources of a circuit, as a solve goes through them.
#[derive(Debug, Clone)]
pub(in super::super) struct Shape {
    /// Everything that can join two points: the wires, the joins and then the ways.
    pub(super) links: Vec<([Point; 2], Link)>,
    /// Of each point, what a link leads to, with the place of the link.
    pub(super) beside: Vec<Vec<(Point, usize)>>,
    /// Of each device.
    pub(super) lies: Vec<Lies>,
    pub(super) sources: Vec<Source>,
    pub(super) has_drives: bool,
    /// Of each link, whether it leads a test pulse out of the device that gives it.
    pub(super) leads_out: Vec<bool>,
    /// How many turns a solve takes at most.
    pub(super) turns: usize,
    /// Every point of a rail, the lowest first.
    pub(super) rails: Vec<Point>,
    /// A solve works out the whole circuit each time.
    pub(super) is_whole: bool,
}

impl Shape {
    pub(in super::super) fn of(circuit: &Circuit) -> Shape {
        let links = links(circuit);
        let mut beside: Vec<Vec<(Point, usize)>> = vec![Vec::new(); circuit.points];
        for (i, ([a, b], _)) in links.iter().enumerate() {
            beside[*a].push((*b, i));
            beside[*b].push((*a, i));
        }
        let ways_out = circuit.pulses.ways_out();
        let sources = sources(circuit);
        let lies: Vec<Lies> = circuit.devices.iter().map(Lies::of).collect();
        // One supply may feed the next, so a load takes as many turns to be felt at the first of them.
        let feeds = circuit.devices.iter().filter(|d| matches!(d.kind, Some(Kind::Supply(_) | Kind::Drive(_)))).count();
        Shape {
            rails: rails(circuit, &links, &lies, &sources),
            is_whole: false,
            leads_out: links.iter().map(|(ends, link)| !matches!(link, Link::Wire(_)) && ways_out.contains(&lower_first(*ends))).collect(),
            links,
            beside,
            lies,
            has_drives: circuit.devices.iter().any(|d| matches!(d.kind, Some(Kind::Drive(_)))),
            turns: 10 + feeds + if sources.is_empty() { 0 } else { 20 },
            sources,
        }
    }

    /// It with no cut in the circuit, so that every solve works out the whole of it.
    pub(in super::super) fn whole(self) -> Shape {
        Shape { rails: Vec::new(), is_whole: true, ..self }
    }

    /// Every source of a signal, as [`sources`] has them.
    pub(in super::super) fn sources(&self) -> &[Source] {
        &self.sources
    }

    /// Of each link, whether it joins its points at this moment.
    pub(super) fn closed(&self, circuit: &Circuit, setting: &Setting) -> Vec<bool> {
        let is_closed = |link: &Link| match *link {
            Link::Wire(wire) => !setting.is_cut(wire),
            Link::Join(_) => true,
            Link::Way(device, way) => {
                let made = circuit.devices.get(device).and_then(|d| d.ways.get(way));
                made.is_some_and(|made| setting.is_closed(device, way, made.closed_at_rest))
            }
        };
        self.links.iter().map(|(_, link)| is_closed(link)).collect()
    }
}

/// Everything that can join two points.
fn links(circuit: &Circuit) -> Vec<([Point; 2], Link)> {
    let wires = circuit.wires.iter().enumerate().map(|(i, w)| (w.ends, Link::Wire(i)));
    let joins = circuit.joins.iter().enumerate().map(|(i, ends)| (*ends, Link::Join(i)));
    // Nobody knows what a device with no kind does, so it lets nothing through.
    let devices = circuit.devices.iter().enumerate().filter(|(_, device)| device.kind.is_some());
    let ways = devices.flat_map(|(d, device)| device.ways.iter().enumerate().map(move |(w, way)| (way.ends, Link::Way(d, w))));
    wires.chain(joins).chain(ways).filter(|(ends, _)| ends.iter().all(|p| *p < circuit.points)).collect()
}

/// The points of every rail: of what wires and joins hold together, where more lands than the square root of all that lands anywhere. So there are
/// never many of them, however large the circuit is, and what is no rail has little on it.
fn rails(circuit: &Circuit, links: &[([Point; 2], Link)], lies: &[Lies], sources: &[Source]) -> Vec<Point> {
    let mut joined = Joined::new(circuit.points);
    let mut lands: Vec<Point> = Vec::new();
    for (ends, link) in links {
        match link {
            Link::Wire(_) | Link::Join(_) => joined.join(ends[0], ends[1]),
            Link::Way(..) => lands.extend(ends),
        }
    }
    lands.extend(lies.iter().flat_map(|l| l.draws.iter().map(|d| d.ends).chain(l.fed.iter().copied())).flatten());
    lands.extend(circuit.mains.iter().flat_map(|m| m.lines.iter().map(|line| line.point)));
    lands.extend(sources.iter().flat_map(Source::branch_ends));
    for device in &circuit.devices {
        if let Some(Kind::Supply(supply)) = &device.kind {
            lands.extend(supply.input.iter().flatten().chain(&supply.output));
        } else if let Some(Kind::Drive(drive)) = &device.kind {
            lands.extend(drive.output);
        }
    }
    let mut on = vec![0_usize; circuit.points];
    let mut all = 0;
    for point in lands.into_iter().filter(|p| *p < circuit.points) {
        on[joined.root(point)] += 1;
        all += 1;
    }
    (0..circuit.points).filter(|p| on[joined.root(*p)].pow(2) > all).collect()
}
