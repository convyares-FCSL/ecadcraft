//! A symbol that draws itself for the number that is asked of it: a part of it that repeats, and contacts that are ready drawn.
//!
//! # Semantics
//! - A symbol keeps what was drawn once ([`Smart`]), and its picture is worked out of that ([`Smart::picture`]). Working one out reads the symbol, the
//!   number and the contacts, and nothing else.
//! - What a piece does when there are more is its [`Role`]; one without a role is drawn once.
//! - **The contacts are the ways of its behaviour** whose points have the keys of ready contacts ([`contact_key`]), in order. Whether one is closed at rest
//!   and in which positions it is closed is said there, and nowhere else.
//! - A terminal's key is made of its place and never of its printed label ([`way_key`], [`contact_key`]), so that it stays when there are more, and when a
//!   contact is changed from open to closed. A typed key that a place could give is refused ([`Smart::problem`]).
//! - Lengths are millimetres on paper, y up.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::geometry::point::PointKey;
use crate::geometry::units::Radians;
use crate::objects::behaviour::{Function, FunctionWay};
use crate::objects::devices::PoleKind;
use crate::{ConnectionPointDef, Graphic, PointLabel, Primitive, Pt, TextHAlign, TextVAlign};

/// The most of one thing a symbol repeats, and the most contacts it has ready.
pub const MOST: usize = 64;
/// How far one contact or repeat is from the next, when nobody says.
pub const SPACING: f64 = 10.0;
/// The furthest one is from the next.
const MOST_SPACING: f64 = 1000.0;
/// A dash and a gap of a link.
const DASH: f64 = 0.75;
const GAP: f64 = 0.5;
/// How high a contact's link lies.
const LINK_Y: f64 = 0.25;
/// Where a contact's lead ends, and its connection point.
const LEAD: f64 = 2.0;
const END: f64 = 5.0;
/// The height of the names of positions.
const NAME_MM: f64 = 1.3;
/// Two lengths this near are the same.
const NEAR: f64 = 1e-6;

crate::word_enum! {
    /// What a piece of the drawing does when there are more.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Role {
        /// Drawn again for each.
        Repeats,
        /// Drawn from each to the next.
        Between,
        /// Its far side moves out.
        Stretches,
        /// It moves out whole.
        End,
    }
}

crate::word_enum! {
    /// Which way the repeats go.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Direction {
        #[default]
        Across,
        Down,
    }
}

crate::word_enum! {
    /// How the labels of repeated terminals go on.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Numbers {
        /// 1, 2, 3, and with two terminals in each 1 2, 3 4.
        #[default]
        CountOn,
        /// 13 14, 23 24.
        ByTens,
        /// L1, L2.
        Behind,
        /// As drawn.
        Alike,
    }
}

crate::word_enum! {
    /// What works the contacts, as it is drawn before the first.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum WorkedBy {
        #[default]
        Nothing,
        Push,
        Turn,
    }
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl Direction {
    /// A step of `mm` that way.
    pub fn by(self, mm: f64) -> Pt {
        match self {
            Direction::Across => Pt::new(mm, 0.0),
            Direction::Down => Pt::new(0.0, -mm),
        }
    }

    /// How far on `p` is.
    pub fn along(self, p: Pt) -> f64 {
        match self {
            Direction::Across => p.x,
            Direction::Down => -p.y,
        }
    }

    /// Where `p` is across that way.
    pub fn aside(self, p: Pt) -> f64 {
        match self {
            Direction::Across => p.y,
            Direction::Down => p.x,
        }
    }
}

/// How many there may be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, expecting = "{\"fewest\": 1, \"most\": 12}, or a list of numbers")]
pub enum Allowed {
    Range { fewest: usize, most: usize },
    Only(BTreeSet<usize>),
}

impl Default for Allowed {
    fn default() -> Self {
        Allowed::Range { fewest: 1, most: 12 }
    }
}

impl Allowed {
    /// It read from `1-12`, `4` or `9, 15, 25`.
    pub fn parse(text: &str) -> Option<Allowed> {
        let number = |s: &str| s.trim().parse::<usize>().ok().filter(|n| (1..=MOST).contains(n));
        if let Some((from, to)) = text.split_once(['-', '\u{2013}']) {
            let (fewest, most) = (number(from)?, number(to)?);
            return (fewest <= most).then_some(Allowed::Range { fewest, most });
        }
        text.split(',').map(number).collect::<Option<BTreeSet<usize>>>().map(Allowed::Only)
    }

    pub fn text(&self) -> String {
        match self {
            Allowed::Range { fewest, most } => format!("{fewest}-{most}"),
            Allowed::Only(all) => all.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
        }
    }

    pub fn all(&self) -> Vec<usize> {
        match self {
            Allowed::Range { fewest, most } => (*fewest..=*most).collect(),
            Allowed::Only(all) => all.iter().copied().collect(),
        }
    }

    /// Whether each of them is from 1 to [`MOST`], and there is one.
    fn is_right(&self) -> bool {
        match self {
            Allowed::Range { fewest, most } => *fewest >= 1 && fewest <= most && *most <= MOST,
            Allowed::Only(all) => !all.is_empty() && all.iter().all(|n| (1..=MOST).contains(n)),
        }
    }

    /// The next one up from `n`.
    pub fn above(&self, n: usize) -> Option<usize> {
        self.all().into_iter().find(|x| *x > n)
    }

    pub fn below(&self, n: usize) -> Option<usize> {
        self.all().into_iter().rev().find(|x| *x < n)
    }

    /// `n`, or the nearest to it that is allowed.
    pub fn nearest(&self, n: usize) -> usize {
        self.all().into_iter().min_by_key(|x| x.abs_diff(n)).unwrap_or(1)
    }

    /// Three to show what comes of it: the fewest, one between, and the most that can still be read.
    pub fn shown(&self) -> Vec<usize> {
        let all = self.all();
        let readable: Vec<usize> = all.iter().copied().filter(|n| *n <= 8).collect();
        let of = if readable.is_empty() { &all } else { &readable };
        let picks: BTreeSet<usize> =
            [0, of.len().saturating_sub(1) / 2, of.len().saturating_sub(1)].into_iter().filter_map(|i| of.get(i).copied()).collect();
        picks.into_iter().collect()
    }
}

/// The part of the drawing that repeats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repeat {
    #[serde(default, skip_serializing_if = "is_default")]
    pub direction: Direction,
    pub spacing: f64,
    pub allowed: Allowed,
    /// How many it starts with.
    pub count: usize,
    #[serde(default, skip_serializing_if = "is_default")]
    pub numbers: Numbers,
}

impl Default for Repeat {
    fn default() -> Self {
        Repeat { direction: Direction::Across, spacing: SPACING, allowed: Allowed::default(), count: 2, numbers: Numbers::CountOn }
    }
}

/// Contacts that are ready drawn, beside one another. Which there are is said by the symbol's behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contacts {
    /// Where the first one stands.
    pub at: Pt,
    pub spacing: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub worked_by: WorkedBy,
}

/// A piece that was drawn once, and what it does when there are more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Once<T> {
    pub piece: T,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<Role>,
}

/// What a symbol that draws itself is made of.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Smart {
    pub graphics: Vec<Once<Graphic>>,
    pub points: Vec<Once<ConnectionPointDef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contacts: Option<Contacts>,
}

/// What one placed symbol draws, where that is not what its symbol starts with.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draws {
    /// How many of what repeats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// The ready contacts that are drawn here by their numbers, counted from 1. Left out: all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contacts: Option<BTreeSet<usize>>,
}

impl Draws {
    /// Whether it draws what its symbol starts with.
    pub fn is_empty(&self) -> bool {
        *self == Draws::default()
    }

    /// It as far as `smart` with the contacts of `f` has it: the nearest number that is allowed, and no contact that is not there.
    pub fn on(&self, smart: &Smart, f: &Function) -> Draws {
        let count = smart.repeat.as_ref().and_then(|r| Some(r.allowed.nearest(self.count?)).filter(|n| *n != r.count));
        let ready = if smart.contacts.is_some() { stands(f, false).len() } else { 0 };
        let contacts = self.contacts.as_ref().map(|c| c.iter().copied().filter(|n| (1..=ready).contains(n)).collect::<BTreeSet<_>>());
        Draws { count, contacts: contacts.filter(|c| !c.is_empty() && c.len() != ready) }
    }

    /// Why a symbol made of `smart` with the contacts of `f` can't be drawn so, if it can't.
    pub fn problem(&self, smart: Option<&Smart>, f: &Function) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let Some(smart) = smart else { return Some("says how many are drawn, and its symbol draws the same always".into()) };
        if let Some(n) = self.count {
            match &smart.repeat {
                None => return Some(format!("draws {n}, and nothing in its symbol repeats")),
                Some(r) if !r.allowed.all().contains(&n) => return Some(format!("draws {n}, and its symbol may have {}", r.allowed.text())),
                Some(_) => {}
            }
        }
        let ready = if smart.contacts.is_some() { stands(f, false).len() } else { 0 };
        let contacts = self.contacts.as_ref()?;
        if contacts.is_empty() {
            return Some("draws none of its contacts".into());
        }
        contacts.iter().find(|n| !(1..=ready).contains(*n)).map(|n| format!("draws contact {n}, and its symbol has {ready}"))
    }
}

/// All that a picture is worked out of beside its symbol.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Asked {
    pub count: Option<usize>,
    pub stands: Vec<ContactStand>,
    /// The names of the positions, where they are drawn.
    pub scale: Vec<String>,
}

/// The ready contacts of a device that are closed in other positions than its symbol says, by their numbers, counted from 1: the positions, counted
/// from 0.
pub type ClosedIn = BTreeMap<usize, Vec<u32>>;

/// A ready contact as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContactStand {
    /// Its number, counted from 0. Its terminals are called after it.
    pub number: usize,
    pub closed_at_rest: bool,
    /// Whether it is closed in the position it is drawn in.
    pub closed: bool,
    /// The names of the positions it is closed in, where the symbol has a scale of them.
    pub closed_in: Vec<String>,
}

/// What is drawn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    pub graphics: Vec<Graphic>,
    pub points: Vec<ConnectionPointDef>,
}

/// The key of terminal `key` in repeat `way`, counted from 0. In the first it keeps its own.
pub fn way_key(key: &PointKey, way: usize) -> PointKey {
    if way == 0 { key.clone() } else { PointKey::Def(format!("{key}-{}", way + 1)) }
}

/// The key of a contact's upper or lower terminal.
pub fn contact_key(contact: usize, lower: bool) -> PointKey {
    PointKey::Def(format!("c{}-{}", contact + 1, if lower { 2 } else { 1 }))
}

/// What is printed at the two terminals of contact `i`.
pub fn contact_labels(i: usize, closed_at_rest: bool) -> [String; 2] {
    let ends = if closed_at_rest { [1, 2] } else { [3, 4] };
    ends.map(|end| format!("{}{end}", i + 1))
}

/// The way of `f` that is ready contact `number`.
pub fn contact_way(f: &Function, number: usize) -> Option<&FunctionWay> {
    let keys = [contact_key(number, false), contact_key(number, true)];
    f.ways.iter().find(|w| w.points == keys)
}

/// [`contact_way`], to change it.
pub(crate) fn contact_way_mut(f: &mut Function, number: usize) -> Option<&mut FunctionWay> {
    let keys = [contact_key(number, false), contact_key(number, true)];
    f.ways.iter_mut().find(|w| w.points == keys)
}

/// The ready contacts of `f` at rest, the first to the last. `has_scale`: with the names of the positions they are closed in.
pub fn stands(f: &Function, has_scale: bool) -> Vec<ContactStand> {
    let names = &f.figures.position_names;
    let of = |number: usize| {
        let way = contact_way(f, number)?;
        let at_rest = way.pole == PoleKind::Nc;
        let named = |p: &u32| usize::try_from(*p).ok().and_then(|p| names.get(p)).map(ToString::to_string);
        let closed_in = if has_scale { way.closed_in.iter().filter_map(named).collect() } else { Vec::new() };
        Some(ContactStand { number, closed_at_rest: at_rest, closed: at_rest, closed_in })
    };
    (0..MOST).map_while(of).collect()
}

/// Label `label` as it is in repeat `way`; `at` of `of` terminals in each.
fn way_label(label: Option<&PointLabel>, numbers: Numbers, way: usize, at: usize, of: usize) -> Option<PointLabel> {
    let text = match (numbers, label) {
        (Numbers::CountOn, _) => (way * of + at + 1).to_string(),
        (_, None) => return None,
        (Numbers::Alike, Some(label)) => label.to_string(),
        (Numbers::ByTens, Some(label)) => match label.parse::<usize>() {
            Ok(n) => (n + 10 * way).to_string(),
            Err(_) => numbered(label, way),
        },
        (Numbers::Behind, Some(label)) => numbered(label, way),
    };
    PointLabel::new(text.as_str()).ok()
}

/// `label` with the number behind it `way` higher: `L` and `L1` give `L1`, `L2`.
fn numbered(label: &str, way: usize) -> String {
    let word = label.trim_end_matches(|c: char| c.is_ascii_digit());
    let first = label.strip_prefix(word).and_then(|n| n.parse::<usize>().ok()).unwrap_or(1);
    format!("{word}{}", first + way)
}

/// `g` with what lies beyond its middle moved by `by`. A circle, an arc or a text has no side to move, and stays.
fn stretched(g: &Primitive, direction: Direction, by: Pt) -> Primitive {
    let ends: Vec<f64> = match g {
        Primitive::Line { a, b } => vec![direction.along(*a), direction.along(*b)],
        Primitive::Polyline { vertices, .. } => vertices.iter().map(|v| direction.along(*v)).collect(),
        Primitive::Arc { .. } | Primitive::Circle { .. } | Primitive::Text { .. } | Primitive::Point { .. } => return g.clone(),
    };
    let (low, high) = ends.iter().fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    let middle = (low + high) / 2.0;
    let out = |p: Pt| if direction.along(p) > middle + NEAR { Pt::new(p.x + by.x, p.y + by.y) } else { p };
    let mut g = g.clone();
    match &mut g {
        Primitive::Line { a, b } => (*a, *b) = (out(*a), out(*b)),
        Primitive::Polyline { vertices, .. } => vertices.iter_mut().for_each(|v| *v = out(*v)),
        Primitive::Arc { .. } | Primitive::Circle { .. } | Primitive::Text { .. } | Primitive::Point { .. } => {}
    }
    g
}

/// Whether `g` can stretch.
pub fn can_stretch(g: &Primitive) -> bool {
    matches!(g, Primitive::Line { .. } | Primitive::Polyline { .. })
}

/// `g` moved by `by`.
pub fn moved(g: &Primitive, by: Pt) -> Primitive {
    let to = |p: Pt| Pt::new(p.x + by.x, p.y + by.y);
    let mut g = g.clone();
    match &mut g {
        Primitive::Line { a, b } => (*a, *b) = (to(*a), to(*b)),
        Primitive::Polyline { vertices, .. } => vertices.iter_mut().for_each(|v| *v = to(*v)),
        Primitive::Arc { center, .. } | Primitive::Circle { center, .. } => *center = to(*center),
        Primitive::Text { at, .. } | Primitive::Point { at } => *at = to(*at),
    }
    g
}

impl Smart {
    /// Whether the drawing has a scale with the names of the positions of `f`: of a switch that turns through more than two.
    pub fn has_scale(&self, f: &Function) -> bool {
        self.contacts.is_some_and(|c| c.worked_by == WorkedBy::Turn) && f.figures.position_names.len() > 2
    }

    /// The symbol of `count` repeats, or of as many as it starts with, and with the contacts `stands`. `scale`: the names of the positions, where
    /// they are drawn.
    pub fn picture(&self, count: Option<usize>, stands: &[ContactStand], scale: &[String]) -> Picture {
        let mut out = self.repeated(count);
        if let Some(contacts) = &self.contacts {
            out.graphics.extend(contact_graphics(contacts, stands, scale).into_iter().map(Graphic::from));
            out.points.extend(contact_points(contacts, stands));
        }
        out
    }

    /// The symbol as it is where nothing else is said: with the number it starts with, and every contact `f` has.
    pub fn first_picture(&self, f: &Function) -> Picture {
        let has_scale = self.has_scale(f);
        let scale: Vec<String> = if has_scale { f.figures.position_names.iter().map(ToString::to_string).collect() } else { Vec::new() };
        self.picture(None, &stands(f, has_scale), &scale)
    }

    /// What is asked of it where it is placed with `draws` on a device that does `f`.
    pub fn asked(&self, f: &Function, draws: &Draws) -> Asked {
        let has_scale = self.has_scale(f);
        let is_drawn = |s: &ContactStand| draws.contacts.as_ref().is_none_or(|c| c.contains(&(s.number + 1)));
        Asked {
            count: draws.count,
            stands: if self.contacts.is_some() { stands(f, has_scale).into_iter().filter(is_drawn).collect() } else { Vec::new() },
            scale: if has_scale { f.figures.position_names.iter().map(ToString::to_string).collect() } else { Vec::new() },
        }
    }

    /// The keys of every point it can have, with the most it may draw and every contact that `f` has. What a symbol says of its points may name any of them.
    pub fn every_key(&self, f: &Function) -> Vec<PointKey> {
        let most = self.repeat.as_ref().and_then(|r| r.allowed.all().last().copied());
        self.picture(most, &stands(f, false), &[]).points.into_iter().map(|p| p.key).collect()
    }

    fn repeated(&self, count: Option<usize>) -> Picture {
        let plain = || Picture {
            graphics: self.graphics.iter().map(|g| g.piece.clone()).collect(),
            points: self.points.iter().map(|p| p.piece.clone()).collect(),
        };
        let Some(repeat) = &self.repeat else { return plain() };
        let count = count.unwrap_or(repeat.count).clamp(1, MOST);
        let step = |n: usize| repeat.direction.by(repeat.spacing * n as f64);
        let mut out = Picture::default();
        for Once { piece: g, more } in &self.graphics {
            let mut put = |p: Primitive| out.graphics.push(Graphic { shape: p, hidden_in: g.hidden_in.clone() });
            match more {
                None => put(g.shape.clone()),
                Some(Role::Repeats) => (0..count).for_each(|n| put(moved(&g.shape, step(n)))),
                Some(Role::Between) => (0..count - 1).for_each(|n| put(moved(&g.shape, step(n)))),
                Some(Role::Stretches) => put(stretched(&g.shape, repeat.direction, step(count - 1))),
                Some(Role::End) => put(moved(&g.shape, step(count - 1))),
            }
        }
        let at = |p: &ConnectionPointDef, n: usize| Pt::new(p.at.x + step(n).x, p.at.y + step(n).y);
        for Once { piece: p, more } in self.points.iter().filter(|p| p.more != Some(Role::Repeats)) {
            let far = matches!(more, Some(Role::End | Role::Stretches));
            out.points.push(ConnectionPointDef { at: at(p, if far { count - 1 } else { 0 }), ..p.clone() });
        }
        let ways: Vec<&ConnectionPointDef> = self.repeating().collect();
        for n in 0..count {
            for (k, p) in ways.iter().enumerate() {
                let label = way_label(p.label.as_ref(), repeat.numbers, n, k, ways.len());
                out.points.push(ConnectionPointDef { key: way_key(&p.key, n), label, at: at(p, n), ..(*p).clone() });
            }
        }
        out
    }

    /// The terminals that are there again for each.
    fn repeating(&self) -> impl Iterator<Item = &ConnectionPointDef> {
        self.points.iter().filter(|p| p.more == Some(Role::Repeats)).map(|p| &p.piece)
    }

    /// Why it is not well formed, if it is not.
    pub fn problem(&self) -> Option<String> {
        let is_far = |mm: f64| mm.is_finite() && mm > 0.0 && mm <= MOST_SPACING;
        let says_more = self.graphics.iter().any(|g| g.more.is_some()) || self.points.iter().any(|p| p.more.is_some());
        if self.repeat.is_none() && says_more {
            return Some("a piece of it says what it does when there are more, and nothing says how it repeats".into());
        }
        if let Some(repeat) = &self.repeat {
            if !is_far(repeat.spacing) {
                return Some(format!("what repeats is not above 0, to {MOST_SPACING} mm apart"));
            }
            if !repeat.allowed.is_right() {
                return Some(format!("how many there may be is not from 1 to {MOST}"));
            }
            if !repeat.allowed.all().contains(&repeat.count) {
                return Some(format!("it starts with {}, and may have {}", repeat.count, repeat.allowed.text()));
            }
        }
        if self.contacts.is_some_and(|c| !is_far(c.spacing) || !c.at.is_finite()) {
            return Some(format!("its contacts are not above 0, to {MOST_SPACING} mm apart"));
        }
        self.key_taken().map(|k| format!("a connection point has the key {k}, which the symbol gives by itself when there are more"))
    }

    /// The typed key that a place gives as well, now or when there are more.
    fn key_taken(&self) -> Option<&PointKey> {
        let most = self.repeat.as_ref().and_then(|r| r.allowed.all().last().copied()).unwrap_or(1);
        let mut given: BTreeSet<PointKey> = self.repeating().flat_map(|p| (1..most).map(|n| way_key(&p.key, n))).collect();
        if self.contacts.is_some() {
            given.extend((0..MOST).flat_map(|i| [contact_key(i, false), contact_key(i, true)]));
        }
        self.points.iter().map(|p| &p.piece.key).find(|k| given.contains(*k))
    }
}

fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
    Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) }
}

/// Short lines level from `from` to `to`.
fn link(from: f64, to: f64) -> impl Iterator<Item = Primitive> {
    let count = ((to - from).max(0.0) / (DASH + GAP)).ceil() as usize;
    (0..count).map(move |n| {
        let start = from + n as f64 * (DASH + GAP);
        line((start, LINK_Y), ((start + DASH).min(to), LINK_Y))
    })
}

fn name(text: &str, x: f64, y: f64, halign: TextHAlign) -> Primitive {
    Primitive::Text {
        at: Pt::new(x, y),
        height: NAME_MM,
        rotation: Radians(0.0),
        value: text.to_string(),
        halign,
        valign: TextVAlign::Baseline,
        width: None,
    }
}

/// The blade of a contact at `x`: where it goes to, and where the link meets it.
fn blade(x: f64, closed_at_rest: bool, closed: bool) -> (Primitive, f64) {
    let (to, meets) = match (closed_at_rest, closed) {
        (false, false) => ((x - 2.0, 2.5), x - 1.0),
        (false, true) => ((x, LEAD), x),
        (true, true) => ((x + 2.0, 2.75), x + 0.95),
        (true, false) => ((x + 3.9, 1.7), x + 2.4),
    };
    (line((x, -LEAD), to), meets)
}

/// Where position `i` of `count` stands on the scale of a switch that turns, from its first contact.
pub fn scale_at(i: usize, count: usize) -> Pt {
    Pt::new(-6.0 - count.saturating_sub(1) as f64 + 2.0 * i as f64, 3.2)
}

/// What is drawn of `contacts`, as they stand. Each stands in the next place, whatever its number.
fn contact_graphics(contacts: &Contacts, stands: &[ContactStand], scale: &[String]) -> Vec<Primitive> {
    let mut out = Vec::new();
    let mut meets = Vec::new();
    for (i, stand) in stands.iter().enumerate() {
        let x = contacts.spacing * i as f64;
        out.push(line((x, END), (x, LEAD)));
        out.push(line((x, -END), (x, -LEAD)));
        if stand.closed_at_rest {
            out.push(line((x, LEAD), (x + 1.5, LEAD)));
        }
        let (drawn, meet) = blade(x, stand.closed_at_rest, stand.closed);
        out.push(drawn);
        meets.push(meet);
        if !stand.closed_at_rest && !stand.closed_in.is_empty() && !scale.is_empty() {
            // At the left of its lead: its terminal's label stands at the right.
            out.push(name(&stand.closed_in.join(" "), x - 0.8, -4.4, TextHAlign::Right));
        }
    }
    let first = match contacts.worked_by {
        WorkedBy::Nothing => None,
        WorkedBy::Push => {
            out.push(handle(-4.0, [-1.0, -1.0]));
            Some(-4.0)
        }
        WorkedBy::Turn => {
            out.push(handle(-6.0, [-1.0, 1.0]));
            if let Some(last) = scale.len().checked_sub(1) {
                let x = |i: usize| scale_at(i, scale.len()).x;
                out.push(line((x(0), 3.2), (x(last), 3.2)));
                for (i, words) in scale.iter().enumerate() {
                    out.push(line((x(i), 3.2), (x(i), 3.9)));
                    out.push(name(words, x(i), 4.3, TextHAlign::Center));
                }
            }
            Some(-6.0)
        }
    };
    // From the handle, or the first contact, to the last one.
    let starts: Vec<f64> = first.into_iter().chain(meets).collect();
    if let (Some(from), Some(to), true) = (starts.first(), starts.last(), starts.len() > 1) {
        out.extend(link(*from, *to));
    }
    out.iter().map(|g| moved(g, contacts.at)).collect()
}

/// The sign of what works a switch at `x`; `feet`: to which side its upper and its lower end go.
fn handle(x: f64, feet: [f64; 2]) -> Primitive {
    let [upper, lower] = feet;
    let vertices = vec![Pt::new(x + upper, 1.5), Pt::new(x, 1.5), Pt::new(x, -1.0), Pt::new(x + lower, -1.0)];
    Primitive::Polyline { vertices, closed: false, bulges: Default::default() }
}

/// The connection points of `contacts`.
fn contact_points(contacts: &Contacts, stands: &[ContactStand]) -> Vec<ConnectionPointDef> {
    let of = |(i, stand): (usize, &ContactStand)| {
        let [upper, lower] = contact_labels(stand.number, stand.closed_at_rest);
        let x = contacts.at.x + contacts.spacing * i as f64;
        [(upper, END, false), (lower, -END, true)].map(|(label, y, is_lower)| ConnectionPointDef {
            key: contact_key(stand.number, is_lower),
            label: PointLabel::new(label.as_str()).ok(),
            at: Pt::new(x, contacts.at.y + y),
            accepts: Default::default(),
            polarity: None,
            role: None,
            earth: None,
        })
    };
    stands.iter().enumerate().flat_map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::behaviour::WayMoves;

    fn point(key: &str, label: Option<&str>, x: f64, y: f64) -> ConnectionPointDef {
        let label = label.map(|l| PointLabel::new(l).unwrap());
        ConnectionPointDef { key: PointKey::def(key), label, at: Pt::new(x, y), accepts: Default::default(), polarity: None, role: None, earth: None }
    }

    fn once<T>(piece: T, more: Option<Role>) -> Once<T> {
        Once { piece, more }
    }

    /// One fuse under a busbar, in a box, with an earth mark after the last.
    fn bank() -> Smart {
        let round = vec![Pt::new(-3.0, -4.0), Pt::new(3.0, -4.0), Pt::new(3.0, 8.0), Pt::new(-3.0, 8.0)];
        let round = Primitive::Polyline { vertices: round, closed: true, bulges: Default::default() };
        let drawn = [
            (line((0.0, 5.0), (0.0, -3.0)), Role::Repeats),
            (line((0.0, 5.0), (10.0, 5.0)), Role::Between),
            (round, Role::Stretches),
            (line((4.0, 0.0), (6.0, 0.0)), Role::End),
        ];
        Smart {
            graphics: drawn.into_iter().map(|(g, role)| once(g.into(), Some(role))).collect(),
            points: vec![once(point("1", Some("L"), 0.0, 10.0), None), once(point("2", None, 0.0, -5.0), Some(Role::Repeats))],
            repeat: Some(Repeat::default()),
            contacts: None,
        }
    }

    fn of(smart: &Smart, count: usize) -> Picture {
        smart.picture(Some(count), &[], &[])
    }

    fn labels(p: &Picture) -> Vec<String> {
        p.points.iter().map(|p| p.label.as_ref().map(ToString::to_string).unwrap_or_default()).collect()
    }

    #[test]
    fn each_role_does_its_part_when_there_are_more() {
        assert_eq!(of(&bank(), 1).graphics.len(), 3, "nothing lies between when there is one");
        let four = of(&bank(), 4);
        assert_eq!(four.graphics.len(), 4 + 3 + 1 + 1);
        assert_eq!(labels(&four), ["L", "1", "2", "3", "4"]);
        let all: Vec<Primitive> = four.graphics.iter().map(|g| g.shape.clone()).collect();
        assert!(all.contains(&line((34.0, 0.0), (36.0, 0.0))), "the mark went to the end");
        let wide = all.iter().find_map(|g| if let Primitive::Polyline { vertices, .. } = g { Some(vertices.clone()) } else { None }).unwrap();
        assert_eq!(wide, [Pt::new(-3.0, -4.0), Pt::new(33.0, -4.0), Pt::new(33.0, 8.0), Pt::new(-3.0, 8.0)], "the box grew on one side");
    }

    #[test]
    fn a_terminal_keeps_its_key_and_its_place_when_more_are_added() {
        let (few, many) = (of(&bank(), 3), of(&bank(), 8));
        for p in &few.points {
            let same = many.points.iter().find(|q| q.key == p.key);
            assert_eq!(same.map(|q| (q.at, q.label.clone())), Some((p.at, p.label.clone())), "{}", p.key);
        }
        let keys: BTreeSet<String> = many.points.iter().map(|p| p.key.to_string()).collect();
        assert_eq!(keys.len(), many.points.len(), "no key twice");
        assert!(keys.iter().all(|k| PointKey::parse(k).is_ok()));
    }

    #[test]
    fn repeats_go_down_as_well() {
        let down = Smart { repeat: Some(Repeat { direction: Direction::Down, spacing: 15.0, ..Repeat::default() }), ..bank() };
        assert_eq!(of(&down, 2).points.last().map(|p| p.at), Some(Pt::new(0.0, -20.0)));
    }

    #[test]
    fn terminals_are_numbered_by_the_rule_that_is_picked() {
        let label = |l: &str| Some(PointLabel::new(l).unwrap());
        let of = |l: &str, numbers, way| way_label(label(l).as_ref(), numbers, way, 1, 2).unwrap().to_string();
        assert_eq!(of("x", Numbers::CountOn, 2), "6");
        assert_eq!(of("14", Numbers::ByTens, 2), "34");
        assert_eq!((of("L", Numbers::Behind, 0), of("L", Numbers::Behind, 2)), ("L1".into(), "L3".into()));
        assert_eq!(of("N1", Numbers::Behind, 1), "N2");
        assert_eq!(of("PE", Numbers::Alike, 3), "PE");
    }

    #[test]
    fn how_many_reads_as_a_range_or_a_list() {
        assert_eq!(Allowed::parse("1-12"), Some(Allowed::Range { fewest: 1, most: 12 }));
        let only = Allowed::parse("25, 9,15").unwrap();
        assert_eq!((only.text().as_str(), only.above(9), only.below(9), only.nearest(14)), ("9, 15, 25", Some(15), None, 15));
        for wrong in ["", "0-3", "5-2", "x", "1-9999", "3,,4"] {
            assert_eq!(Allowed::parse(wrong), None, "{wrong}");
        }
        assert_eq!(Allowed::default().shown(), [1, 4, 8]);
    }

    fn contacts(poles: &[PoleKind]) -> (Smart, Function) {
        let way = |(i, pole): (usize, &PoleKind)| FunctionWay {
            pole: *pole,
            points: vec![contact_key(i, false), contact_key(i, true)],
            power: false,
            moves: WayMoves::WithDevice,
            closed_in: Vec::new(),
        };
        let smart = Smart { contacts: Some(Contacts { at: Pt::new(0.0, 0.0), spacing: SPACING, worked_by: WorkedBy::Turn }), ..Smart::default() };
        (smart, Function { ways: poles.iter().enumerate().map(way).collect(), ..Function::default() })
    }

    #[test]
    fn a_contact_keeps_its_keys_when_it_turns_from_open_to_closed() {
        let of = |poles: &[PoleKind]| {
            let (smart, f) = contacts(poles);
            smart.first_picture(&f)
        };
        let (open, mixed) = (of(&[PoleKind::No, PoleKind::No]), of(&[PoleKind::No, PoleKind::Nc]));
        let keys = |p: &Picture| p.points.iter().map(|p| (p.key.clone(), p.at)).collect::<Vec<_>>();
        assert_eq!(keys(&open), keys(&mixed));
        assert_eq!(
            (labels(&open), labels(&mixed)),
            (["13", "14", "23", "24"].map(String::from).to_vec(), ["13", "14", "21", "22"].map(String::from).to_vec())
        );
    }

    /// Two contacts of a relay on a page of their own: they stand side by side, and are called by their numbers.
    #[test]
    fn some_of_the_contacts_stand_beside_one_another_under_their_own_numbers() {
        let (smart, f) = contacts(&[PoleKind::No; 4]);
        let some: Vec<ContactStand> = stands(&f, false).into_iter().filter(|s| [1, 3].contains(&s.number)).collect();
        let picture = smart.picture(None, &some, &[]);
        assert_eq!(labels(&picture), ["23", "24", "43", "44"]);
        assert_eq!(picture.points.iter().map(|p| p.at.x).collect::<Vec<_>>(), [0.0, 0.0, 10.0, 10.0]);
    }

    #[test]
    fn a_typed_key_that_a_place_gives_is_refused() {
        let with = |key: &str| {
            let mut smart = bank();
            smart.points.push(once(point(key, None, 50.0, 0.0), None));
            smart.problem()
        };
        assert_eq!(with("3"), None);
        for taken in ["2-2", "2-12"] {
            assert!(with(taken).is_some_and(|why| why.contains(taken)), "{taken} is given when there are more");
        }
        assert_eq!(with("2-13"), None, "there are never so many");
        let mut ready = contacts(&[PoleKind::No]).0;
        ready.points.push(once(point("c9-1", None, 50.0, 0.0), None));
        assert!(ready.problem().is_some(), "a contact that can be added has it");
    }

    #[test]
    fn what_can_not_go_on_says_why() {
        let with = |repeat: Repeat| Smart { repeat: Some(repeat), ..bank() }.problem();
        assert!(with(Repeat { spacing: 0.0, ..Repeat::default() }).is_some());
        assert!(with(Repeat { spacing: f64::NAN, ..Repeat::default() }).is_some());
        assert!(with(Repeat { count: 13, ..Repeat::default() }).is_some());
        assert!(with(Repeat { allowed: Allowed::Only(BTreeSet::new()), ..Repeat::default() }).is_some());
        assert!(Smart { repeat: None, ..bank() }.problem().is_some(), "a role and nothing that repeats");
        assert_eq!(bank().problem(), None);
    }
}
