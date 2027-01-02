//! Which points of a device make a pole and which a contact: the one answer that loads, checks, references and the simulation go by.
//!
//! # Semantics
//! Each pole is told by the first of these that says it, and a later one never changes what an earlier one said:
//!
//! 1. **The sides of a breaker's or a fuse's points** ([`Document::point_role`]), which its symbol states or a person marks: each
//!    point on the supply side goes with the one its number is paired with on the load side, and those without such a pair go
//!    together in the order of their labels, when there are as many on each side.
//! 2. **What the symbol states** of its device, by its points and never by their labels
//!    ([`Behaviour`](ecad_model::objects::behaviour::Behaviour)), a built-in symbol and a copy of one alike. So two contact blocks
//!    may be marked alike, and a contact may be marked `A` and `B`. A way out of the point the electronics are fed at is an
//!    electronic output ([`Use::Electronic`]).
//! 3. **What it draws:** a symbol that is a contact and has two points is a contact between them.
//! 4. **The numbers** ([`pair`]), on points nothing above speaks of: `13` with `14`, `21` with `22`, a change-over's `11`, `12`
//!    and `14`. They say it only where they can mean nothing else ([`Read::may_be_numbered`]).
//!
//! - A neutral marked `N` on both sides is a pole from `N` to `N`. Which of the two is fed is not known, and nothing says it is.
//! - The outputs of a fuse bank and of an electronic circuit protector are fed at one point: they are no poles of their own, and
//!   there is none from one output to another.
//! - A terminal strip, a connector and a busbar have none: what joins their points is not told here.
//! - A device nobody can read for certain has none. It is never guessed; what a person may be asked is in
//!   [`crate::symbols::poles`].
//! - On which page a contact is drawn changes nothing here: a list or a trial leaves out the pages that are not its own.
//!
//! Excludes: what a trace does at a pole ([`crate::circuits::trace`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::Effect;
use ecad_model::objects::behaviour::{PointUse, WayMoves};
use ecad_model::objects::devices::{Operator, PoleKind, PowerSupply, ProtectionKind, Switching};
use ecad_model::{
    ConnectionPointId, Definition, DeviceId, DeviceType, Document, Form, PartRole, PointKey, PointRole, Pt, Representation, RepresentationId, Subject,
};

use super::traits::Protects;
use crate::locations::natural_key;

/// The paired pin of a contact or RCD pole (IEC 60947): 1–2, 3–4, 5–6, 7–8 and their two-digit
/// forms (13–14, 21–22, …), `L1`–`T1`, `N1`–`N2`.
pub fn pair(label: &str) -> Option<String> {
    let t = label.trim();
    if let Ok(n) = t.parse::<u32>() {
        let unit = n % 10;
        let other = match unit {
            1 | 3 | 5 | 7 => n + 1,
            2 | 4 | 6 | 8 => n - 1,
            _ => return None,
        };
        return (n < 100).then(|| other.to_string());
    }
    let up = t.to_ascii_uppercase();
    for (a, b) in [("L", "T"), ("T", "L")] {
        if let Some(d) = up.strip_prefix(a).filter(|d| d.len() == 1 && ecad_model::naming::words::is_digits(d)) {
            return Some(format!("{b}{d}"));
        }
    }
    match up.as_str() {
        "N1" => Some("N2".into()),
        "N2" => Some("N1".into()),
        _ => None,
    }
}

/// What a pole is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// A main pole: it carries the load, and switches with the device's other main poles.
    Main,
    /// An auxiliary contact, or any other contact that is no main pole.
    Contact,
    /// An output that the electronics of its device switch, from where they are fed: no contact that anything is traced through.
    Electronic,
}

/// One pole or contact of a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pole {
    /// Its line or common point.
    pub a: ConnectionPointId,
    /// The other side: of a change-over its closed side, then its open side.
    pub others: Vec<ConnectionPointId>,
    /// How it is at rest; `None` where nothing says it.
    pub kind: Option<PoleKind>,
    pub used: Use,
    /// When it moves, where its symbol states that.
    pub moves: WayMoves,
    /// The symbol that draws it; `None` for one that its points tell.
    pub drawn_by: Option<RepresentationId>,
}

impl Pole {
    /// Its points, the line or common one first.
    pub fn points(&self) -> impl Iterator<Item = ConnectionPointId> + '_ {
        std::iter::once(self.a).chain(self.others.iter().copied())
    }

    /// The points across from its point `t`, of a change-over never from one way out to the other; none for a point it does not have.
    fn across(&self, t: ConnectionPointId) -> &[ConnectionPointId] {
        if t == self.a {
            &self.others
        } else if self.others.contains(&t) {
            std::slice::from_ref(&self.a)
        } else {
            &[]
        }
    }
}

/// The poles and contacts of one device.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Poles {
    all: Vec<Pole>,
    /// The points numbered as one side of a contact whose other side the device does not have.
    halves: BTreeSet<ConnectionPointId>,
}

impl Poles {
    /// Those of device `c`.
    pub fn of(doc: &Document, c: DeviceId) -> Poles {
        use DeviceType as T;
        match doc.devices().get(&c).map(|d| &d.device_type) {
            None | Some(T::TerminalStrip(_) | T::Connector(_) | T::Busbar(_)) => Poles::default(),
            Some(ty) => Read::new(doc, c, ty).poles(),
        }
    }

    /// Every one, electronic outputs too.
    pub fn iter(&self) -> impl Iterator<Item = &Pole> {
        self.all.iter()
    }

    fn joined(&self, t: ConnectionPointId, is_asked: impl Fn(Use) -> bool) -> Vec<ConnectionPointId> {
        let mut out: Vec<ConnectionPointId> = Vec::new();
        for x in self.all.iter().filter(|p| is_asked(p.used)).flat_map(|p| p.across(t)) {
            if !out.contains(x) {
                out.push(*x);
            }
        }
        out
    }

    /// The points that the pole or contact at point `t` leads to.
    pub fn across(&self, t: ConnectionPointId) -> Vec<ConnectionPointId> {
        self.joined(t, |used| used != Use::Electronic)
    }

    /// Those its main pole leads to.
    pub fn across_main(&self, t: ConnectionPointId) -> Vec<ConnectionPointId> {
        self.joined(t, |used| used == Use::Main)
    }

    /// Those a contact that is no main pole leads to.
    pub fn across_contact(&self, t: ConnectionPointId) -> Vec<ConnectionPointId> {
        self.joined(t, |used| used == Use::Contact)
    }

    /// Whether point `t` is one side of a contact whose other side the device does not have.
    pub(crate) fn is_half(&self, t: ConnectionPointId) -> bool {
        self.halves.contains(&t)
    }
}

/// The device of which `effect` may make any point another pole's: a symbol or a point more or less, or a point marked anew, tells also
/// what the others are (a coil marked `A1` and `A2` says that 13 and 14 are a contact).
pub(crate) fn told_anew(doc: &Document, effect: &Effect<'_>) -> Option<DeviceId> {
    let device = |r: &Representation| if let Subject::Device(c) = r.subject { Some(c) } else { None };
    let c = if let Effect::Rep { before, after, .. } = effect
        && before.is_some() != after.is_some()
    {
        after.or(*before).and_then(device)
    } else if let Effect::ConnectionPoint { before, after, .. } = effect
        && before.map(|t| (t.role, &t.label)) != after.map(|t| (t.role, &t.label))
    {
        after.or(*before).and_then(|t| t.device())
    } else {
        None
    };
    c.filter(|c| doc.devices().get(c).is_some_and(|d| has_numbers(&d.device_type)))
}

/// Whether a number on a device of type `ty` can be that of a contact wherever it stands on it.
fn has_numbers(ty: &DeviceType) -> bool {
    matches!(ty, DeviceType::Switching(_) | DeviceType::Protection(_) | DeviceType::PowerSupply(PowerSupply::Psu(_)))
}

/// A way that a symbol states, with the points of the device it lies between; `None` for one the device does not have.
pub(crate) struct Stated {
    pub(crate) points: Vec<Option<ConnectionPointId>>,
    pub(crate) kind: PoleKind,
    pub(crate) power: bool,
    moves: WayMoves,
    /// It starts where the electronics are fed.
    is_electronic: bool,
}

/// The point of the device that a key of symbol `d` is, where `shown` are the points it draws.
fn at_key(d: &Definition, shown: &[(ConnectionPointId, Pt)], key: &PointKey) -> Option<ConnectionPointId> {
    let place = d.connection_points.iter().find(|p| p.key == *key)?.at;
    shown.iter().filter(|(_, x)| x.near(place, 1e-9)).map(|(t, _)| *t).min()
}

/// The contacts and poles that symbol `r` of device `c` states it draws.
pub(crate) fn stated(doc: &Document, c: DeviceId, r: &Representation) -> Vec<Stated> {
    let Some((d, _)) = super::tags::rep_definition(doc, r).filter(|_| r.form == Form::Symbol && r.subject == Subject::Device(c)) else {
        return Vec::new();
    };
    if d.behaviour.all().all(|(_, f)| f.ways.is_empty()) {
        return Vec::new();
    }
    let shown = doc.points_of_symbol(r);
    let at = |key: &PointKey| at_key(d, &shown, key);
    let of = |f: &ecad_model::objects::behaviour::Function| {
        let fed = [PointUse::Supply, PointUse::Input, PointUse::Coil, PointUse::Set, PointUse::Reset];
        let is_fed_at = |key: &PointKey| fed.iter().filter_map(|u| f.points.get(u)).flatten().any(|k| k == key);
        let way = |w: &ecad_model::objects::behaviour::FunctionWay| Stated {
            points: w.points.iter().map(at).collect(),
            kind: w.pole,
            power: w.power,
            moves: w.moves,
            is_electronic: w.points.first().is_some_and(is_fed_at),
        };
        // A symbol that repeats says every contact it may have: one that none of its points draw here is not drawn.
        let is_drawn = |w: &&ecad_model::objects::behaviour::FunctionWay| w.points.iter().any(|k| d.connection_points.iter().any(|p| p.key == *k));
        f.ways.iter().filter(is_drawn).map(way).collect::<Vec<_>>()
    };
    d.behaviour.all().flat_map(|(_, f)| of(f)).collect()
}

/// The points of symbol `r` that it says something else of than that they are a contact's: its coil, its supply, its inputs.
fn named(doc: &Document, r: &Representation) -> Vec<ConnectionPointId> {
    let Some((d, _)) = super::tags::rep_definition(doc, r) else { return Vec::new() };
    let keys: Vec<&PointKey> = d.behaviour.all().flat_map(|(_, f)| f.points.values().chain(&f.channels).chain(&f.joins)).flatten().collect();
    if keys.is_empty() {
        return Vec::new();
    }
    let shown = doc.points_of_symbol(r);
    keys.into_iter().filter_map(|key| at_key(d, &shown, key)).collect()
}

/// Whether `label` is a main pole's by IEC 60947: one digit (`1`, `5`) or a letter's (`L1`); an auxiliary contact's has two digits.
fn is_main(label: &str) -> bool {
    label.parse::<u32>().map_or(true, |n| n < 10)
}

/// A point that no symbol speaks of.
struct Left<'d> {
    t: ConnectionPointId,
    label: &'d str,
    /// The symbol that draws it.
    rep: Option<RepresentationId>,
    /// That symbol draws a contact.
    in_contact: bool,
    /// That symbol draws a part of its device that is neither the device itself nor a contact.
    in_part: bool,
}

/// A device while its poles are read.
struct Read<'d> {
    doc: &'d Document,
    c: DeviceId,
    ty: &'d DeviceType,
    out: Poles,
    /// The points that something already speaks of.
    told: BTreeSet<ConnectionPointId>,
    /// Those of a breaker or a fuse that have a side.
    sided: BTreeSet<ConnectionPointId>,
}

impl<'d> Read<'d> {
    fn new(doc: &'d Document, c: DeviceId, ty: &'d DeviceType) -> Read<'d> {
        Read { doc, c, ty, out: Poles::default(), told: BTreeSet::new(), sided: BTreeSet::new() }
    }

    fn poles(mut self) -> Poles {
        self.by_sides();
        let left = self.by_symbols();
        self.by_numbers(&left);
        self.out
    }

    fn add(&mut self, a: ConnectionPointId, others: Vec<ConnectionPointId>, kind: Option<PoleKind>, used: Use, drawn_by: Option<RepresentationId>) {
        self.told.insert(a);
        self.told.extend(&others);
        self.out.all.push(Pole { a, others, kind, used, moves: WayMoves::WithDevice, drawn_by });
    }

    /// Whether it is a breaker or a fuse: its points have sides.
    fn has_sides(&self) -> bool {
        matches!(self.ty, DeviceType::Protection(p) if p.overcurrent())
    }

    /// The poles that the sides of its points tell.
    fn by_sides(&mut self) {
        if !self.has_sides() {
            return;
        }
        let doc = self.doc;
        let mut sides: [BTreeMap<&str, Vec<ConnectionPointId>>; 2] = Default::default();
        for (t, x) in doc.connection_points_of(self.c) {
            let Some(side) = doc.point_role(t) else { continue };
            self.sided.insert(t);
            let [supply, load] = &mut sides;
            let side = if side == PointRole::Supply { supply } else { load };
            side.entry(x.label.as_deref().unwrap_or_default()).or_default().push(t);
        }
        self.told.extend(&self.sided);
        if matches!(self.ty, DeviceType::Protection(p) if p.kind().by_output()) {
            return;
        }
        let [supply, mut load] = sides;
        let mut in_order: Vec<(&str, Vec<ConnectionPointId>)> = Vec::new();
        for (label, from) in supply {
            match pair(label).and_then(|to| load.remove(to.as_str())) {
                Some(to) => self.sided(&from, &to),
                None => in_order.push((label, from)),
            }
        }
        if in_order.len() != load.len() {
            return;
        }
        let mut load: Vec<_> = load.into_iter().collect();
        in_order.sort_by_cached_key(|(l, _)| natural_key(l));
        load.sort_by_cached_key(|(l, _)| natural_key(l));
        for ((_, from), (_, to)) in in_order.into_iter().zip(load) {
            self.sided(&from, &to);
        }
    }

    fn sided(&mut self, from: &[ConnectionPointId], to: &[ConnectionPointId]) {
        for a in from {
            self.add(*a, to.to_vec(), Some(PoleKind::No), Use::Main, None);
        }
    }

    /// The poles that its symbols state or draw; the points that none of them speaks of.
    fn by_symbols(&mut self) -> Vec<Left<'d>> {
        let (doc, c) = (self.doc, self.c);
        // Only on these do numbers say anything by themselves.
        let numbered = has_numbers(self.ty);
        let points = |r: &Representation| super::points::shown_connection_points(doc, c, r).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
        let mut drawn: Vec<(RepresentationId, PartRole, Vec<ConnectionPointId>)> = Vec::new();
        for (rep, r) in doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.form == Form::Symbol) {
            let stated = stated(doc, c, r);
            self.told.extend(named(doc, r));
            let is_built_in = super::tags::rep_starter(doc, r).is_some();
            let part = crate::symbols::reps::rep_type(doc, r);
            if stated.is_empty() && !is_built_in && (numbered || part == PartRole::Contact) {
                drawn.push((rep, part, points(r)));
                continue;
            }
            for way in stated {
                let Some((a, others)) = way.points.into_iter().collect::<Option<Vec<_>>>().and_then(|p| Some((*p.first()?, p.get(1..)?.to_vec())))
                else {
                    continue;
                };
                // A pole of a breaker drawn as a contact is told by its sides, and a point given a side is no contact's; a contact can be
                // drawn twice.
                if self.sided.contains(&a)
                    || others.iter().any(|t| self.sided.contains(t))
                    || self.out.all.iter().any(|p| p.a == a && p.others == others)
                {
                    continue;
                }
                let used = match (way.is_electronic, way.power) {
                    (true, _) => Use::Electronic,
                    (false, true) => Use::Main,
                    (false, false) => Use::Contact,
                };
                self.add(a, others, Some(way.kind), used, Some(rep));
                if let Some(p) = self.out.all.last_mut() {
                    p.moves = way.moves;
                }
            }
            if numbered && is_built_in {
                // It says all there is to say of its points.
                self.told.extend(points(r));
            } else if numbered || part == PartRole::Contact {
                drawn.push((rep, part, points(r)));
            }
        }
        let mut of: BTreeMap<ConnectionPointId, (RepresentationId, PartRole)> = BTreeMap::new();
        for (rep, part, points) in drawn {
            if part == PartRole::Contact
                && let [a, b] = points.as_slice()
                && ![a, b].iter().any(|t| self.told.contains(t))
            {
                let used = if self.is_main_pair(*a, *b) { Use::Main } else { Use::Contact };
                self.add(*a, vec![*b], None, used, Some(rep));
            }
            of.extend(points.into_iter().map(|t| (t, (rep, part))));
        }
        if !numbered && of.is_empty() {
            return Vec::new();
        }
        let left = doc.connection_points_of(c).filter(|(t, x)| {
            // On a device of another type only what a symbol of a contact shows.
            !x.protective_earth && x.polarity.is_none() && !self.told.contains(t) && (numbered || of.contains_key(t))
        });
        let left = left.filter_map(|(t, x)| {
            let (rep, part) = of.get(&t).copied().unzip();
            let (in_contact, in_part) = (part == Some(PartRole::Contact), part == Some(PartRole::Pole));
            Some(Left { t, label: x.label.as_deref()?.trim(), rep, in_contact, in_part })
        });
        left.collect()
    }

    /// Whether `a` and `b` are numbered as a main pole, on a device whose main poles can be drawn as contacts.
    fn is_main_pair(&self, a: ConnectionPointId, b: ConnectionPointId) -> bool {
        let label = |t| self.doc.connection_points().get(&t).and_then(|x| x.label.as_deref()).unwrap_or_default();
        let (a, b) = (label(a), label(b));
        !matches!(self.ty, DeviceType::Protection(_)) && is_main(a) && pair(a).as_deref() == Some(b)
    }

    /// The poles that the numbers of the points `left` tell.
    fn by_numbers(&mut self, left: &[Left<'_>]) {
        if left.is_empty() {
            return;
        }
        let coil_told = self.coil_told();
        let mut may: Vec<&Left<'_>> = left.iter().filter(|x| self.may_be_numbered(x, coil_told)).collect();
        may.sort_by_cached_key(|x| (natural_key(x.label), x.t));
        // By the symbol that draws it; what is left of its label on the device when that is one point alone.
        let find = |from: &Left<'_>, label: &str| {
            let here: Vec<&&Left<'_>> = may.iter().filter(|x| x.label == label && x.rep == from.rep).collect();
            let all: Vec<&&Left<'_>> = if here.is_empty() {
                let alike = may.iter().filter(|x| x.label == from.label).count();
                may.iter().filter(|x| x.label == label && alike == 1).collect()
            } else {
                here
            };
            if let [one] = all.as_slice() { Some(one.t) } else { None }
        };
        for x in &may {
            if self.told.contains(&x.t) {
                continue;
            }
            let number = x.label.parse::<u32>().ok().filter(|n| *n < 100);
            // A change-over: its common, its closed side and its open side, with no second contact there.
            let protects = matches!(self.ty, DeviceType::Protection(_));
            let change_over = number.filter(|n| matches!(n % 10, 1 | 5) && (!protects || *n > 10)).and_then(|n| {
                let to = find(x, &(n + 3).to_string()).filter(|_| find(x, &(n + 2).to_string()).is_none())?;
                Some(find(x, &(n + 1).to_string()).into_iter().chain([to]).collect::<Vec<_>>())
            });
            let first = |other: &str| natural_key(x.label) < natural_key(other);
            let paired = || pair(x.label).filter(|other| first(other)).and_then(|other| find(x, &other)).map(|t| vec![t]);
            if let Some(others) = change_over.or_else(paired) {
                let used = if is_main(x.label) { Use::Main } else { Use::Contact };
                self.add(x.t, others, None, used, None);
            }
        }
        let halves = may.iter().filter(|x| pair(x.label).is_some() && !self.told.contains(&x.t)).map(|x| x.t);
        self.out.halves.extend(halves);
        self.neutral(left);
    }

    /// The pole of a neutral marked `N` on both sides, on a device with other main poles.
    fn neutral(&mut self, left: &[Left<'_>]) {
        let breaks = matches!(self.ty, DeviceType::Protection(p) if !p.kind().by_output())
            || matches!(self.ty, DeviceType::Switching(Switching { operator: Operator::Manual, .. }));
        let mut n = left.iter().filter(|x| x.label == "N");
        if let (true, Some(a), Some(b), None) = (breaks && self.out.all.iter().any(|p| p.used == Use::Main), n.next(), n.next(), n.next())
            && a.rep == b.rep
        {
            self.add(a.t, vec![b.t], None, Use::Main, None);
        }
    }

    /// Whether the number of point `x` can only be that of a contact or a pole.
    ///
    /// - Any, on a symbol that is drawn as a contact, on a switch worked by hand, an RCD and an overload relay.
    /// - Those of one digit are the main poles of a breaker, which its sides tell.
    /// - Those of two digits on any other relay, contactor or breaker; where it has a coil, only when its coil is told apart. The
    ///   coil of a small plug-in relay is at 13 and 14. Those on a power supply that are on neither side are its healthy contact.
    fn may_be_numbered(&self, x: &Left<'_>, coil_told: bool) -> bool {
        if x.in_contact {
            return true;
        }
        let two_digits = x.label.len() == 2 && x.label.parse::<u32>().is_ok_and(|n| n > 10);
        match self.ty {
            DeviceType::Protection(p) => two_digits || matches!(p.kind(), ProtectionKind::Rcd | ProtectionKind::Overload),
            DeviceType::Switching(s) => match &s.operator {
                Operator::Manual => true,
                Operator::SolidState(_) => x.in_part || (two_digits && coil_told),
                Operator::Coil(_) => two_digits && coil_told,
            },
            DeviceType::PowerSupply(PowerSupply::Psu(_)) => two_digits && self.doc.point_role(x.t).is_none(),
            _ => false,
        }
    }

    /// Whether its coil or its input is told: a symbol states it, or two points are marked `A1` and `A2`.
    fn coil_told(&self) -> bool {
        let doc = self.doc;
        let marked = |label: &str| doc.connection_points_of(self.c).any(|(_, x)| x.label.as_deref() == Some(label));
        let states = |r: &Representation| {
            super::tags::rep_definition(doc, r).is_some_and(|(d, _)| {
                let uses = [PointUse::Coil, PointUse::Supply, PointUse::Set];
                d.behaviour.all().any(|(_, f)| uses.iter().any(|u| f.points.contains_key(u)))
            })
        };
        matches!(self.ty, DeviceType::Switching(_))
            && (doc.representations_of(Subject::Device(self.c)).any(|(_, r)| states(r)) || (marked("A1") && marked("A2")))
    }
}
