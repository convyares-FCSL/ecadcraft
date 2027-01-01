//! A symbol's smart options: ready-drawn contacts, and a part of the drawing that repeats.
//!
//! # Semantics
//! - A draft holds what a person drew once, and [`made`] gives the symbol of it with a number of repeats and contacts. Nothing is drawn by this module.
//! - What a piece does when there are more is its [`Role`]; one without a role is drawn once. Roles stand in lists beside the pieces
//!   ([`Roles`]), and a list that is shorter than its pieces says nothing of the rest.
//! - Contacts and repeats are added and taken away at the end, so those before keep their places.
//! - A terminal's key is made of its place and never of its printed label ([`way_key`], [`contact_key`]).
//! - Lengths are millimetres on paper, y up.

use std::collections::BTreeSet;

use ecad_model::geometry::units::Radians;
use ecad_model::{ConnectionPointDef, Graphic, PointKey, PointLabel, Primitive, Pt, TextHAlign, TextVAlign};
use serde::{Deserialize, Serialize};

use crate::library::draft::{Shape, moved};

/// The most of one thing a symbol repeats.
pub const MOST: usize = 64;
/// How far one contact or repeat is from the next, when nobody says.
pub const SPACING: f64 = 10.0;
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

/// What a piece of the drawing does when there are more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

/// The roles of a shape's graphics and points, by their places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Roles {
    pub graphics: Vec<Option<Role>>,
    pub points: Vec<Option<Role>>,
}

/// The role at `i` of `list`.
pub fn role_at(list: &[Option<Role>], i: usize) -> Option<Role> {
    list.get(i).copied().flatten()
}

/// Gives place `i` of `list` the role `to`.
pub fn set_role_at(list: &mut Vec<Option<Role>>, i: usize, to: Option<Role>) {
    if list.len() <= i {
        list.resize(i + 1, None);
    }
    if let Some(role) = list.get_mut(i) {
        *role = to;
    }
}

/// Takes place `i` out of `list`, as its piece was.
pub fn forget_at(list: &mut Vec<Option<Role>>, i: usize) {
    if i < list.len() {
        list.remove(i);
    }
}

/// Which way the repeats go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Direction {
    #[default]
    Across,
    Down,
}

impl Direction {
    /// `mm` further on.
    fn by(self, mm: f64) -> Pt {
        match self {
            Direction::Across => Pt::new(mm, 0.0),
            Direction::Down => Pt::new(0.0, -mm),
        }
    }

    /// How far on `p` is.
    fn along(self, p: Pt) -> f64 {
        match self {
            Direction::Across => p.x,
            Direction::Down => -p.y,
        }
    }

    fn aside(self, p: Pt) -> f64 {
        match self {
            Direction::Across => p.y,
            Direction::Down => p.x,
        }
    }
}

/// How the labels of repeated terminals go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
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

/// How many there may be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
pub struct Repeat {
    pub direction: Direction,
    pub spacing: f64,
    pub allowed: Allowed,
    /// How many it starts with.
    pub count: usize,
    pub numbers: Numbers,
}

impl Default for Repeat {
    fn default() -> Self {
        Repeat { direction: Direction::Across, spacing: SPACING, allowed: Allowed::default(), count: 2, numbers: Numbers::CountOn }
    }
}

/// One contact: the positions it is closed in, by their places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    pub closed_in: BTreeSet<usize>,
}

/// What works the contacts, as it is drawn before the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WorkedBy {
    #[default]
    Nothing,
    Push,
    Turn,
}

/// Ready-drawn contacts beside one another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Contacts {
    pub list: Vec<Contact>,
    pub spacing: f64,
    pub worked_by: WorkedBy,
    /// Where the first one stands.
    #[serde(default)]
    pub at: [f64; 2],
}

/// How contacts stand. `names` is empty where the drawing has no scale of them.
#[derive(Debug, Clone, Copy)]
pub struct Stands<'a> {
    pub names: &'a [String],
    pub rest: usize,
    /// The one it is drawn in.
    pub at: usize,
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

/// The symbol of `shape` with `count` repeats, without the contacts.
pub fn repeated(shape: &Shape, count: usize) -> Shape {
    let Some(repeat) = &shape.repeat else { return shape.clone() };
    let count = count.max(1);
    let step = |n: usize| repeat.direction.by(repeat.spacing * n as f64);
    let mut out = Shape { graphics: Vec::new(), points: Vec::new(), ..shape.clone() };
    for (i, g) in shape.graphics.iter().enumerate() {
        let mut put = |p: Primitive| out.graphics.push(Graphic { shape: p, hidden_in: g.hidden_in.clone() });
        match role_at(&shape.roles.graphics, i) {
            None => put(g.shape.clone()),
            Some(Role::Repeats) => (0..count).for_each(|n| put(moved(&g.shape, step(n)))),
            Some(Role::Between) => (0..count - 1).for_each(|n| put(moved(&g.shape, step(n)))),
            Some(Role::Stretches) => put(stretched(&g.shape, repeat.direction, step(count - 1))),
            Some(Role::End) => put(moved(&g.shape, step(count - 1))),
        }
    }
    let at = |p: &ConnectionPointDef, n: usize| Pt::new(p.at.x + step(n).x, p.at.y + step(n).y);
    let repeats = |i: usize| role_at(&shape.roles.points, i) == Some(Role::Repeats);
    for (i, p) in shape.points.iter().enumerate().filter(|(i, _)| !repeats(*i)) {
        let far = matches!(role_at(&shape.roles.points, i), Some(Role::End | Role::Stretches));
        out.points.push(ConnectionPointDef { at: at(p, if far { count - 1 } else { 0 }), ..p.clone() });
    }
    let ways: Vec<&ConnectionPointDef> = shape.points.iter().enumerate().filter(|(i, _)| repeats(*i)).map(|(_, p)| p).collect();
    for n in 0..count {
        for (k, p) in ways.iter().enumerate() {
            let label = way_label(p.label.as_ref(), repeat.numbers, n, k, ways.len());
            out.points.push(ConnectionPointDef { key: way_key(&p.key, n), label, at: at(p, n), ..(*p).clone() });
        }
    }
    out
}

/// The whole symbol of `shape`, with its contacts standing as `stands` says.
pub fn made(shape: &Shape, stands: Stands<'_>) -> Shape {
    let count = shape.repeat.as_ref().map_or(1, |r| r.count);
    let mut out = repeated(shape, count);
    if let Some(contacts) = &shape.contacts {
        out.graphics.extend(contact_graphics(contacts, stands).into_iter().map(Graphic::from));
        out.points.extend(contact_points(contacts, stands.rest));
    }
    out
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

/// How far contact `i` is from the first.
pub fn contact_x(contacts: &Contacts, i: usize) -> f64 {
    contacts.spacing * i as f64
}

/// What is drawn of `contacts`, as they stand.
pub fn contact_graphics(contacts: &Contacts, stands: Stands<'_>) -> Vec<Primitive> {
    let mut out = Vec::new();
    let mut meets = Vec::new();
    let has_scale = !stands.names.is_empty();
    for (i, contact) in contacts.list.iter().enumerate() {
        let x = contact_x(contacts, i);
        let at_rest = contact.closed_in.contains(&stands.rest);
        out.push(line((x, END), (x, LEAD)));
        out.push(line((x, -END), (x, -LEAD)));
        if at_rest {
            out.push(line((x, LEAD), (x + 1.5, LEAD)));
        }
        let (drawn, meet) = blade(x, at_rest, contact.closed_in.contains(&stands.at));
        out.push(drawn);
        meets.push(meet);
        if has_scale && !at_rest && contacts.worked_by == WorkedBy::Turn {
            let closed: Vec<&str> = contact.closed_in.iter().filter_map(|p| stands.names.get(*p)).map(String::as_str).collect();
            if !closed.is_empty() {
                // At the left of its lead: its terminal's label stands at the right.
                out.push(name(&closed.join(" "), x - 0.8, -4.4, TextHAlign::Right));
            }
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
            if has_scale {
                let x = |i: usize| scale_at(i, stands.names.len()).x;
                out.push(line((x(0), 3.2), (x(stands.names.len() - 1), 3.2)));
                for (i, words) in stands.names.iter().enumerate() {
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
    let [x, y] = contacts.at;
    out.iter().map(|g| moved(g, Pt::new(x, y))).collect()
}

/// The sign of what works a switch at `x`; `feet`: to which side its upper and its lower end go.
fn handle(x: f64, feet: [f64; 2]) -> Primitive {
    let [upper, lower] = feet;
    let vertices = vec![Pt::new(x + upper, 1.5), Pt::new(x, 1.5), Pt::new(x, -1.0), Pt::new(x + lower, -1.0)];
    Primitive::Polyline { vertices, closed: false, bulges: Default::default() }
}

/// The connection points of `contacts`.
pub fn contact_points(contacts: &Contacts, rest: usize) -> Vec<ConnectionPointDef> {
    let of = |i: usize, contact: &Contact| {
        let [upper, lower] = contact_labels(i, contact.closed_in.contains(&rest));
        let x = contact_x(contacts, i);
        [(upper, END, false), (lower, -END, true)].map(|(label, y, is_lower)| ConnectionPointDef {
            key: contact_key(i, is_lower),
            label: PointLabel::new(label.as_str()).ok(),
            at: Pt::new(contacts.at[0] + x, contacts.at[1] + y),
            accepts: Default::default(),
            polarity: None,
            role: None,
        })
    };
    contacts.list.iter().enumerate().flat_map(|(i, c)| of(i, c)).collect()
}

/// The roles to begin with when Repeat is added to `shape`: the `picked` pieces repeat, or all of them when none is. A line from one to the next lies
/// between, and a closed shape round them all stretches. `picked` counts the graphics first, then the points.
pub fn first_roles(shape: &Shape, picked: &BTreeSet<usize>, repeat: &Repeat) -> Roles {
    let direction = repeat.direction;
    let joins = |g: &Primitive| match g {
        Primitive::Line { a, b } => {
            (direction.aside(*a) - direction.aside(*b)).abs() < NEAR
                && ((direction.along(*a) - direction.along(*b)).abs() - repeat.spacing).abs() < NEAR
        }
        _ => false,
    };
    let graphics = shape.graphics.len();
    let is_picked = |i: usize| picked.is_empty() || picked.contains(&i);
    let of = |i: usize, g: &Primitive| match g {
        _ if joins(g) => Some(Role::Between),
        _ if is_picked(i) => Some(Role::Repeats),
        Primitive::Polyline { vertices, closed: true, .. } if is_round(shape, picked, vertices) => Some(Role::Stretches),
        _ => None,
    };
    Roles {
        graphics: shape.graphics.iter().enumerate().map(|(i, g)| of(i, &g.shape)).collect(),
        points: (0..shape.points.len()).map(|i| is_picked(graphics + i).then_some(Role::Repeats)).collect(),
    }
}

/// Whether the corners `round` have every picked graphic within them.
fn is_round(shape: &Shape, picked: &BTreeSet<usize>, round: &[Pt]) -> bool {
    let all: Vec<Primitive> = picked.iter().filter_map(|i| shape.graphics.get(*i)).map(|g| g.shape.clone()).collect();
    let outer = Primitive::Polyline { vertices: round.to_vec(), closed: true, bulges: Default::default() };
    let (Some((lo, hi)), Some((low, high))) = (ecad_model::geometry::geom::extents(&[outer]), ecad_model::geometry::geom::extents(&all)) else {
        return false;
    };
    low.x >= lo.x - NEAR && low.y >= lo.y - NEAR && high.x <= hi.x + NEAR && high.y <= hi.y + NEAR
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(key: &str, label: Option<&str>, x: f64, y: f64) -> ConnectionPointDef {
        let label = label.map(|l| PointLabel::new(l).unwrap());
        ConnectionPointDef { key: PointKey::def(key), label, at: Pt::new(x, y), accepts: Default::default(), polarity: None, role: None }
    }

    /// One fuse under a busbar, in a box, with an earth mark after the last.
    fn bank() -> Shape {
        let boxed = vec![Pt::new(-3.0, -4.0), Pt::new(3.0, -4.0), Pt::new(3.0, 8.0), Pt::new(-3.0, 8.0)];
        let mut shape = Shape {
            graphics: [
                line((0.0, 5.0), (0.0, -3.0)),
                line((0.0, 5.0), (10.0, 5.0)),
                Primitive::Polyline { vertices: boxed, closed: true, bulges: Default::default() },
                line((4.0, 0.0), (6.0, 0.0)),
            ]
            .into_iter()
            .map(Graphic::from)
            .collect(),
            points: vec![point("1", Some("L"), 0.0, 10.0), point("2", None, 0.0, -5.0)],
            repeat: Some(Repeat::default()),
            ..Shape::default()
        };
        shape.roles = first_roles(&shape, &BTreeSet::from([0, 5]), &Repeat::default());
        set_role_at(&mut shape.roles.graphics, 3, Some(Role::End));
        shape
    }

    fn labels(shape: &Shape) -> Vec<String> {
        shape.points.iter().map(|p| p.label.as_ref().map(ToString::to_string).unwrap_or_default()).collect()
    }

    #[test]
    fn what_joins_and_what_goes_round_is_found() {
        let roles = bank().roles;
        assert_eq!(roles.graphics, [Some(Role::Repeats), Some(Role::Between), Some(Role::Stretches), Some(Role::End)]);
        assert_eq!(roles.points, [None, Some(Role::Repeats)], "the feed is there once");
    }

    #[test]
    fn each_role_does_its_part_when_there_are_more() {
        let one = repeated(&bank(), 1);
        assert_eq!(one.graphics.len(), 3, "nothing lies between when there is one");
        let four = repeated(&bank(), 4);
        assert_eq!(four.graphics.len(), 4 + 3 + 1 + 1);
        assert_eq!(labels(&four), ["L", "1", "2", "3", "4"]);
        let all: Vec<Primitive> = four.graphics.iter().map(|g| g.shape.clone()).collect();
        assert!(all.contains(&line((34.0, 0.0), (36.0, 0.0))), "the mark went to the end");
        let wide = all.iter().find_map(|g| if let Primitive::Polyline { vertices, .. } = g { Some(vertices.clone()) } else { None }).unwrap();
        assert_eq!(wide, [Pt::new(-3.0, -4.0), Pt::new(33.0, -4.0), Pt::new(33.0, 8.0), Pt::new(-3.0, 8.0)], "the box grew on one side");
    }

    #[test]
    fn a_terminal_keeps_its_key_and_its_place_when_more_are_added() {
        let (few, many) = (repeated(&bank(), 3), repeated(&bank(), 8));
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
        let mut shape = bank();
        if let Some(r) = &mut shape.repeat {
            (r.direction, r.spacing) = (Direction::Down, 15.0);
        }
        let two = repeated(&shape, 2);
        assert_eq!(two.points.last().map(|p| p.at), Some(Pt::new(0.0, -20.0)));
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

    #[test]
    fn a_contact_keeps_its_keys_when_it_turns_from_open_to_closed() {
        let of = |closed: [usize; 2]| Contacts {
            list: closed.iter().map(|p| Contact { closed_in: BTreeSet::from([*p]) }).collect(),
            spacing: SPACING,
            worked_by: WorkedBy::Turn,
            at: [0.0, 0.0],
        };
        let (open, mixed) = (contact_points(&of([1, 1]), 0), contact_points(&of([1, 0]), 0));
        let keys = |all: &[ConnectionPointDef]| all.iter().map(|p| (p.key.clone(), p.at)).collect::<Vec<_>>();
        assert_eq!(keys(&open), keys(&mixed));
        let printed = |all: &[ConnectionPointDef]| all.iter().filter_map(|p| p.label.as_ref().map(ToString::to_string)).collect::<Vec<_>>();
        assert_eq!(printed(&open), ["13", "14", "23", "24"]);
        assert_eq!(printed(&mixed), ["13", "14", "21", "22"]);
    }
}
