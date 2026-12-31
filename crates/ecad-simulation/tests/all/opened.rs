//! What opens is opened, in circuits made by chance: what is live then is held against a plain way of working out what is joined to what, and
//! against what was told of the drawing.
//!
//! The plain way knows the lines, the names and the devices that were put on the drawing, and goes along them. It takes from the reading only
//! where a supply was taken to come in.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::{ConnectionPointOwner, DeviceId, Document, WireId};
use ecad_simulation::model::{Figures, Kind, Part, Point};
use ecad_simulation::read::{Doubt, Is, Read, TakenFor, read};
use ecad_simulation::run::{Act, Run, State};

use super::fed_side::protects;
use super::reader::{At, Board};

/// The same numbers on every run.
struct Dice(u64);

impl Dice {
    fn of(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn throw(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % sides
    }
}

/// What a device does as it is opened.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    Breaker,
    Disconnect,
    /// A push button: it is held for as long as it is to be closed.
    Contact,
}

/// Something that opens, with the poles of it that lie in a line and in the way back.
#[derive(Debug, Clone)]
struct Opens {
    device: DeviceId,
    sort: Sort,
    poles: Vec<[&'static str; 2]>,
    returns: Option<[&'static str; 2]>,
}

/// A circuit as it was put on the drawing.
#[derive(Default)]
struct Made {
    opens: Vec<Opens>,
    lamps: Vec<DeviceId>,
    /// Where the line and the way back of each lamp are.
    lines: Vec<[At; 2]>,
    names: Vec<(At, &'static str)>,
}

/// The names there are: that of the supply first.
const NAMES: [&str; 3] = ["L1", "1L1", "2L1"];

fn make(seed: u64, most: usize) -> (Document, Made) {
    let mut dice = Dice::of(seed);
    let mut b = Board::new();
    b.incoming();
    for name in ["1L1", "2L1"] {
        b.potential(name, |p| (p.kind, p.supply, p.follows_incoming) = (Some(PotentialKind::Phase), None, false));
    }
    let mut made = Made::default();
    let mut ends: Vec<At> = Vec::new();
    for _ in 0..2 + dice.throw(most) {
        let (key, sort, poles, returns): (K, Sort, Vec<[&'static str; 2]>, _) = match dice.throw(8) {
            0..=2 => (K::Mcb1, Sort::Breaker, vec![["1", "2"]], None),
            3 => (K::Fuse, Sort::Breaker, vec![["1", "2"]], None),
            4 => (K::Mcb2, Sort::Breaker, vec![["1", "2"]], Some(["3", "4"])),
            5 => (K::Isolator3, Sort::Disconnect, vec![["1", "2"], ["3", "4"]], None),
            _ => (K::Pbno, Sort::Contact, vec![["13", "14"]], None),
        };
        let device = if matches!(key, K::Mcb1 | K::Fuse) { protects(&mut b, key) } else { b.place(1, key) };
        for (n, pole) in poles.iter().enumerate() {
            // The second pole of a disconnect is not always there.
            if n == 0 || dice.throw(3) == 0 {
                ends.extend(pole.map(|end| (device, end)));
            }
        }
        made.opens.push(Opens { device, sort, poles, returns });
    }
    let line = |b: &mut Board, made: &mut Made, from: At, to: At| {
        b.wire(1, &[from, to]);
        made.lines.push([from, to]);
    };
    let name = |b: &mut Board, made: &mut Made, at: At, name: &'static str| {
        b.arrow_to(1, name, at);
        made.names.push((at, name));
    };
    for of in made.opens.clone() {
        of.returns.into_iter().for_each(|[from, _]| name(&mut b, &mut made, (of.device, from), "N"));
    }
    let mut wired = BTreeSet::new();
    for _ in 0..dice.throw(ends.len() / 2 + 1) {
        let (a, z) = (dice.throw(ends.len()), dice.throw(ends.len()));
        if a != z && wired.insert([a.min(z), a.max(z)]) {
            line(&mut b, &mut made, ends[a], ends[z]);
        }
    }
    for at in ends.clone() {
        match dice.throw(8) {
            0 | 1 => name(&mut b, &mut made, at, NAMES[0]),
            2..=4 => name(&mut b, &mut made, at, NAMES[1 + dice.throw(2)]),
            5 => {
                let x = b.terminal(1, K::TerminalBlock2, None, "1");
                line(&mut b, &mut made, (x, "1"), at);
                if dice.throw(2) == 0 {
                    b.carries(at, "L1");
                }
            }
            6 => {
                let lamp = b.place(1, K::Lamp);
                line(&mut b, &mut made, at, (lamp, "X1"));
                // Back by a breaker that opens the way back too, where there is one.
                let back = made.opens.iter().find_map(|of| Some((of.device, of.returns?[1]))).filter(|_| dice.throw(2) == 0);
                match back {
                    Some(back) => line(&mut b, &mut made, (lamp, "X2"), back),
                    None => name(&mut b, &mut made, (lamp, "X2"), "N"),
                }
                made.lamps.push(lamp);
            }
            _ => {}
        }
    }
    (b.finish(), made)
}

/// The plain way: what comes to what, by going along every link again and again until nothing new comes.
fn reach<T: Ord + Copy>(from: impl IntoIterator<Item = T>, links: &[[T; 2]]) -> BTreeSet<T> {
    let mut out: BTreeSet<T> = from.into_iter().collect();
    loop {
        let before = out.len();
        for [a, b] in links {
            if out.contains(a) || out.contains(b) {
                out.extend([*a, *b]);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// A place of the plain way: a point of a device, a name, or a supply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    At(At),
    Name(&'static str),
    /// An arrow by itself.
    Other(Point),
    Supply,
}

type Link = [Place; 2];

impl Made {
    /// It in words, for a test that fails: `-Q01:1 - -F02:2, -Q01:2 = L1`.
    fn words(&self, doc: &Document) -> String {
        let of = |(device, end): At| {
            let tag = ecad_electrical::devices::tags::tag_shown_of(doc, device).unwrap_or_else(|| "terminal".to_string());
            format!("{tag}:{end}")
        };
        let lines = self.lines.iter().map(|[a, b]| format!("{} - {}", of(*a), of(*b)));
        lines.chain(self.names.iter().map(|(at, name)| format!("{} = {name}", of(*at)))).collect::<Vec<_>>().join(", ")
    }

    fn lines(&self) -> Vec<Link> {
        self.lines.iter().map(|ends| ends.map(Place::At)).collect()
    }

    fn names(&self, but: Option<&str>) -> Vec<Link> {
        self.names.iter().filter(|(_, name)| Some(*name) != but).map(|(at, name)| [Place::At(*at), Place::Name(name)]).collect()
    }

    /// The poles of every device but the one at `but`, of the sorts `of`.
    fn closed(&self, but: usize, of: &[Sort]) -> Vec<Link> {
        let others = self.opens.iter().enumerate().filter(|(i, x)| *i != but && of.contains(&x.sort));
        others.flat_map(|(_, x)| x.poles.iter().chain(&x.returns).map(|ends| ends.map(|end| Place::At((x.device, end))))).collect()
    }
}

/// A circuit being tried, with every button held.
struct Trial {
    doc: Document,
    made: Made,
    read: Read,
    run: Run,
    /// What the reading joins because of a name: where L1 comes in, and where it is drawn again.
    comes_in: Vec<Link>,
}

const ALL: [Sort; 3] = [Sort::Breaker, Sort::Disconnect, Sort::Contact];

impl Trial {
    fn of(seed: u64, most: usize) -> Trial {
        let (doc, made) = make(seed, most);
        let read = read(&doc);
        super::past::is_told(&doc, &read);
        let mut run = Run::new(read.circuit.clone(), Figures::default());
        let mut out = Trial { comes_in: Vec::new(), run: run.clone(), doc, made, read };
        for of in out.made.opens.iter().filter(|of| of.sort == Sort::Contact) {
            run.act(Act::Press(out.part(of.device))).unwrap();
        }
        out.run = run;
        out.comes_in = out.joined(true);
        out
    }

    /// What the reading joins. An arrow leads to all of its name, or is the one place it is drawn at.
    fn joined(&self, by_names: bool) -> Vec<Link> {
        let at: BTreeMap<Point, At> = self.points().into_iter().map(|at| (self.point(at), at)).collect();
        let place = |p: Point| match self.read.points[p] {
            Is::Potential(id) => match self.doc.settings().wiring.potential_name(id).as_str() {
                "N" => Some(Place::Name("N")),
                name => (name == NAMES[0]).then_some(Place::Supply),
            },
            Is::Point(_) if at.contains_key(&p) => Some(Place::At(at[&p])),
            Is::Point(_) if !by_names => Some(Place::Other(p)),
            Is::Point(t) => {
                let ConnectionPointOwner::Aid(aid) = self.doc.connection_points()[&t].owner else { return None };
                let name = self.doc.aids()[&aid].continuation_name()?;
                NAMES.into_iter().find(|own| *own == name.as_str()).map(Place::Name)
            }
        };
        self.read.circuit.joins.iter().filter_map(|[a, b]| Some([place(*a)?, place(*b)?])).filter(|[a, b]| a != b).collect()
    }

    fn part(&self, c: DeviceId) -> Part {
        Part(self.read.devices_of(c)[0])
    }

    fn point(&self, (c, label): At) -> Point {
        let (t, _) = self.doc.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(label)).unwrap();
        self.read.point_of(t).unwrap()
    }

    /// Every point that something is wired or named at, or that opens.
    fn points(&self) -> BTreeSet<At> {
        let ends = self.made.opens.iter().flat_map(|x| x.poles.iter().chain(&x.returns).flatten().map(|end| (x.device, *end)));
        self.made.lines.iter().flatten().copied().chain(self.made.names.iter().map(|(at, _)| *at)).chain(ends).collect()
    }

    /// Holds what is live against the plain way, by these links and the lamps. What the supply comes to with no lamp on the way.
    fn is_live_as(&self, links: &[Link], case: &str) -> BTreeSet<Place> {
        let live = reach([Place::Supply], links);
        let back = reach([Place::Name("N")], links);
        let lamps = self.made.lamps.iter().map(|lamp| ["X1", "X2"].map(|end| Place::At((*lamp, end))));
        // Behind a lamp whose way back is off there is a voltage too.
        let through = reach([Place::Supply], &links.iter().copied().chain(lamps).collect::<Vec<_>>());
        for at in self.points() {
            let place = Place::At(at);
            let should = if live.contains(&place) {
                true
            } else if back.contains(&place) || !through.contains(&place) {
                false
            } else {
                continue;
            };
            let label = ecad_electrical::wires::words::point_words(
                &self.doc,
                self.doc.connection_points_of(at.0).find(|(_, p)| p.label.as_deref() == Some(at.1)).unwrap().0,
            );
            assert_eq!(self.run.is_live(self.point(at)), should, "{case}: {label}. Drawn: {}", self.made.words(&self.doc));
        }
        live
    }

    fn set(&mut self, i: usize, on: bool) {
        let Opens { device, sort, .. } = self.made.opens[i];
        let device = self.part(device);
        let is_fuse = matches!(&self.read.circuit.devices[device.0].kind, Some(Kind::Breaker(b)) if !b.by_hand);
        let act = match (sort, on) {
            (Sort::Contact, true) => Act::Press(device),
            (Sort::Contact, false) => Act::LetGo(device),
            (Sort::Breaker, false) if is_fuse => Act::Trip(device),
            (Sort::Breaker | Sort::Disconnect, on) => Act::Switch { device, on },
        };
        self.run.act(act).unwrap();
        self.run.advance(5);
    }

    /// Whether the device at `i` is told to take nothing away.
    fn is_told(&self, i: usize) -> bool {
        let part = self.part(self.made.opens[i].device);
        let own: BTreeSet<_> = self.doc.connection_points_of(self.made.opens[i].device).map(|(t, _)| t).collect();
        self.read.supposed.iter().any(|s| match s.taken {
            TakenFor::PastIt => s.by == part,

            TakenFor::LedTo | TakenFor::ItsOwn | TakenFor::BehindItself | TakenFor::FedHere => false,
        }) || self.read.doubts.iter().any(|d| match d {
            Doubt::Joined { at } => at.iter().all(|t| own.contains(t)),
            Doubt::BehindTwo { at, .. } => at.iter().any(|t| own.contains(t)),
            Doubt::SeveralReturns { .. } | Doubt::AnothersReturn { .. } | Doubt::OnEarth { .. } | Doubt::OnePhase { .. } => false,
        })
    }

    /// Whether a pole that keeps its voltage with the device at `i` off has to be told: whether what leads past it can't be seen on the page.
    fn is_to_be_told(&self, i: usize, pole: [At; 2]) -> bool {
        let [lines, names] = [self.made.lines(), self.made.names(None)];
        let [a, b] = pole.map(Place::At);
        let are_one = |links: &[&[Link]]| reach([a], &links.concat()).contains(&b);
        if are_one(&[&lines]) {
            return false;
        }
        if are_one(&[&lines, &names]) {
            return true;
        }
        if !are_one(&[&lines, &names, &self.made.closed(i, &ALL)]) {
            // It takes what the reading made of a name.
            return true;
        }
        // Past other things that open, by lines and by names. The side that is fed is the one with fewer devices on its way from the supply.
        let far = |place: Place| {
            let fixed = [&lines[..], &names, &self.comes_in].concat();
            let mut on = reach([Place::Supply], &fixed);
            let mut far = 0;
            while !on.contains(&place) {
                let next: Vec<Place> = self.made.closed(i, &ALL).into_iter().filter(|link| link.iter().any(|p| on.contains(p))).flatten().collect();
                let grown = reach(on.iter().copied().chain(next), &fixed);
                if grown.len() == on.len() {
                    return usize::MAX;
                }
                (on, far) = (grown, far + 1);
            }
            far
        };
        let behind = if far(a) <= far(b) { b } else { a };
        let behind_name =
            reach([behind], &[&lines[..], &names].concat()).into_iter().find_map(|p| if let Place::Name(name) = p { Some(name) } else { None });
        let is_drawn = are_one(&[&lines, &self.made.names(behind_name), &self.made.closed(i, &ALL)]);
        // Contacts and disconnects side by side are there to choose between.
        !is_drawn && self.made.opens[i].sort == Sort::Breaker && are_one(&[&lines, &names, &self.made.closed(i, &[Sort::Breaker])])
    }
}

/// How many devices were opened, how many of these took nothing away, and how many wires were cut.
fn open_each_in_turn(seeds: std::ops::Range<u64>, most: usize) -> [usize; 3] {
    let mut counted = [0; 3];
    for seed in seeds {
        let mut t = Trial::of(seed, most);
        let fixed = [t.made.lines(), t.made.names(None), t.comes_in.clone()].concat();
        t.is_live_as(&[&fixed[..], &t.made.closed(usize::MAX, &ALL)].concat(), &format!("seed {seed}, all closed"));
        for i in 0..t.made.opens.len() {
            let of = t.made.opens[i].clone();
            let case =
                format!("seed {seed}, {} {:?} open", ecad_electrical::devices::tags::tag_shown_of(&t.doc, of.device).unwrap_or_default(), of.sort);
            let poles: Vec<[At; 2]> = of.poles.iter().map(|ends| ends.map(|end| (of.device, end))).collect();
            let has = |t: &Trial, pole: &[At; 2]| pole.iter().all(|at| t.run.is_live(t.point(*at)));
            let before: Vec<[At; 2]> = poles.iter().copied().filter(|pole| has(&t, pole)).collect();
            t.set(i, false);
            assert!(t.run.notices().is_empty() && t.run.state(t.part(of.device)) != Some(State::On), "{case}");
            let live = t.is_live_as(&[&fixed[..], &t.made.closed(i, &ALL)].concat(), &case);
            // What comes back through a lamp whose way back is off is no supply.
            let stays: Vec<[At; 2]> = before.iter().copied().filter(|pole| pole.iter().all(|at| live.contains(&Place::At(*at)))).collect();
            let should = stays.iter().any(|pole| t.is_to_be_told(i, *pole));
            {
                let told = t.is_told(i);
                let says = || {
                    format!(
                        "{case}: {} keep their voltage. {:?} had it. Comes in at {:?}. Told: {:?} {:?}. Drawn: {}",
                        stays.len(),
                        before,
                        t.comes_in,
                        t.read.supposed,
                        t.read.doubts,
                        t.made.words(&t.doc)
                    )
                };
                assert!(told || !should, "not told, {}", says());
                // One pole that is led past is told, though another of the device takes it away as well.
                let is_past = |pole: &[At; 2]| {
                    let own = pole.map(Place::At);
                    let others: Vec<Link> = t.made.closed(usize::MAX, &ALL).into_iter().filter(|ends| *ends != own).collect();
                    reach([own[0]], &[&fixed[..], &others].concat()).contains(&own[1])
                };
                assert!(!told || !stays.is_empty() || poles.iter().any(is_past), "told, {}", says());
            }
            t.set(i, true);
            assert!(before.iter().all(|pole| has(&t, pole)), "{case}, and closed again");
            counted[0] += 1;
            counted[1] += usize::from(!stays.is_empty());
        }
        let closed = t.made.closed(usize::MAX, &ALL);
        let wires: Vec<WireId> = t.doc.wires().keys().copied().collect();
        for wire in wires {
            t.run.act(Act::Cut(wire)).unwrap();
            t.has_what_the_wires_lead_to(wire, &closed, &format!("seed {seed}, {wire:?} cut"));
            t.run.act(Act::MendWire(wire)).unwrap();
            counted[2] += 1;
        }
    }
    counted
}

impl Trial {
    /// With `cut` cut, what is live is what the other wires lead to.
    fn has_what_the_wires_lead_to(&self, cut: WireId, closed: &[Link], case: &str) {
        let points = self.points();
        let at: BTreeMap<_, At> = points
            .iter()
            .filter_map(|at| Some((self.doc.connection_points_of(at.0).find(|(_, p)| p.label.as_deref() == Some(at.1))?.0, *at)))
            .collect();
        let wires = self.doc.wires().iter().filter(|(id, _)| **id != cut);
        let mut links: Vec<Link> = wires.filter_map(|(_, w)| Some([Place::At(*at.get(&w.ends[0])?), Place::At(*at.get(&w.ends[1])?)])).collect();
        links.extend(closed.iter().copied().chain(self.joined(false)));
        self.is_live_as(&links, case);
    }
}

#[test]
fn what_opens_and_takes_nothing_away_is_told_and_no_other() {
    let [opened, stayed, cut] = open_each_in_turn(0..30, 5);
    println!("{opened} opened, {stayed} took nothing away, {cut} cut");
    assert!(opened > 100 && (20..opened / 2).contains(&stayed) && cut > 100, "{opened} opened, {stayed} took nothing away, {cut} cut");
}

#[test]
#[ignore = "slow: four hundred circuits of up to fourteen devices"]
fn what_opens_and_takes_nothing_away_is_told_in_larger_circuits_too() {
    let [opened, stayed, cut] = open_each_in_turn(1_000..1_400, 13);
    println!("{opened} opened, {stayed} took nothing away, {cut} cut");
    assert!(stayed > 1_000);
}
