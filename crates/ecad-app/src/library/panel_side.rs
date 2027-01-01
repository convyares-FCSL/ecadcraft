//! The panel side of the symbol being drawn: how it mounts, its real size, and the terminals on its front.
//!
//! # Semantics
//! - Every value is blank until a person types it, and then the symbol says nothing of it. A size needs its width and its height.
//! - A front is a box with its tag until terminals are turned on, and then starts with none. Each that is added is one of the symbol's connection
//!   points at a place: an edge of the front, a row in from it and a place along it, as on a device. Those with no place are not on the front.
//! - A shape that the symbol has is kept as it is: nothing here draws or changes it.

use std::collections::BTreeMap;

use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{CutOutShape, DeviceSize, Mounting};
use ecad_model::{ConnectionPointDef, DeviceEdge, DeviceShape, PointKey, Pt, Seat};
use serde::{Deserialize, Serialize};

/// The most a length may be.
pub const MOST_MM: f64 = 2000.0;
/// The squares of the grid behind a front, in mm, each with its heavier line: the first that can be told apart on screen is drawn.
const SQUARES: [(f64, f64); 5] = [(1.0, 5.0), (5.0, 10.0), (10.0, 50.0), (50.0, 100.0), (100.0, 500.0)];
/// The least a square is wide on screen, in pixels.
const LEAST_SQUARE_PX: f64 = 9.0;

/// The square of the grid and its heavier line, in mm, where 1 mm is `scale` pixels.
pub fn squares(scale: f32) -> (f64, f64) {
    let fits = |(mm, _): &&(f64, f64)| mm * f64::from(scale) >= LEAST_SQUARE_PX;
    SQUARES.iter().find(fits).copied().unwrap_or(SQUARES[SQUARES.len() - 1])
}

/// The front that is shown while no size is typed.
const UNSIZED: [f64; 2] = [40.0, 40.0];
/// How far the first row of terminals is from its edge, and how far apart the rows are.
const IN_FROM_EDGE: f64 = 4.0;
const ROWS_APART: f64 = 10.0;

pub const EDGES: [DeviceEdge; 4] = [DeviceEdge::Top, DeviceEdge::Bottom, DeviceEdge::Left, DeviceEdge::Right];

/// One step out of the front at `edge`.
pub fn way(edge: DeviceEdge) -> Pt {
    match edge {
        DeviceEdge::Top => Pt::new(0.0, 1.0),
        DeviceEdge::Bottom => Pt::new(0.0, -1.0),
        DeviceEdge::Left => Pt::new(-1.0, 0.0),
        DeviceEdge::Right => Pt::new(1.0, 0.0),
    }
}

fn is_level(edge: DeviceEdge) -> bool {
    matches!(edge, DeviceEdge::Top | DeviceEdge::Bottom)
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSide {
    pub mounting: Option<Mounting>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// How far it stands out.
    pub depth: Option<f64>,
    /// How far the middle of its rail is above the lower edge of its front; blank for a front with its middle on the rail.
    pub rail_at: Option<f64>,
    /// How far it reaches behind a door or a wall.
    pub behind: Option<f64>,
    /// The hole in that door or wall.
    pub hole: Option<CutOutShape>,
    /// As the symbol had it when it was opened.
    pub shape: Option<DeviceShape>,
    /// Whether its front has terminals.
    pub has_terminals: bool,
    /// The places of the terminals on its front, by the keys of their connection points.
    pub seats: BTreeMap<PointKey, Seat>,
}

impl PanelSide {
    /// That of a symbol which is opened.
    pub fn of(stored: &ecad_model::PanelSide) -> PanelSide {
        let ecad_model::PanelSide { size, mounting, shape, rail_at, cut_out, behind, seats } = stored.clone();
        PanelSide {
            mounting,
            width: size.map(|s| s.width.0),
            height: size.map(|s| s.height.0),
            depth: size.and_then(|s| s.depth).map(|d| d.0),
            rail_at: rail_at.map(|r| r.0),
            behind: behind.map(|b| b.0),
            hole: cut_out,
            shape,
            has_terminals: !seats.is_empty(),
            seats,
        }
    }

    /// Whether it goes through what it is mounted in.
    pub fn goes_through(&self) -> bool {
        matches!(self.mounting, Some(Mounting::Door | Mounting::Wall))
    }

    /// Whether it says where its rail is: that of a front on a rail.
    pub fn is_on_a_rail(&self) -> bool {
        self.mounting == Some(Mounting::Rail)
    }

    /// Whether a length is typed that says nothing without the width and the height.
    pub fn is_half_a_size(&self) -> bool {
        self.stored(&[]).size.is_none() && (self.width.is_some() || self.height.is_some() || self.depth.is_some())
    }

    /// As the symbol keeps it, for the connection points `points`. A hole and a depth behind are those of a door or a wall alone, and its rail
    /// that of what stands on one.
    pub fn stored(&self, points: &[ConnectionPointDef]) -> ecad_model::PanelSide {
        let size = self.width.zip(self.height).map(|(w, h)| DeviceSize::new(w, h, self.depth));
        let is_there = |k: &PointKey| points.iter().any(|p| p.key == *k);
        ecad_model::PanelSide {
            size,
            mounting: self.mounting,
            shape: self.shape.clone(),
            rail_at: self.rail_at.filter(|_| self.mounting.is_none_or(|m| m == Mounting::Rail)).map(Mm),
            cut_out: self.hole.filter(|_| self.goes_through()),
            behind: self.behind.filter(|_| self.goes_through()).map(Mm),
            seats: self.seats.iter().filter(|(k, _)| is_there(k)).map(|(k, s)| (k.clone(), *s)).collect(),
        }
    }

    /// The front as it is shown: width and height.
    pub fn front(&self) -> [f64; 2] {
        self.width.zip(self.height).map_or(UNSIZED, |(w, h)| [w, h])
    }

    /// Turns the terminals on, which adds none, or off, which takes them all away.
    pub fn turn_terminals(&mut self, on: bool) {
        self.has_terminals = on;
        self.seats.clear();
    }

    /// The connection points on the front, in the order of their places: along the top, then the bottom, the left and the right.
    pub fn placed<'a>(&self, points: &'a [ConnectionPointDef]) -> Vec<(Seat, &'a ConnectionPointDef)> {
        let mut out: Vec<_> = points.iter().filter_map(|p| Some((*self.seats.get(&p.key)?, p))).collect();
        out.sort_by_key(|(s, _)| *s);
        out
    }

    /// The connection points that are not on the front, in the symbol's order. The first is the one a click adds.
    pub fn waiting<'a>(&self, points: &'a [ConnectionPointDef]) -> Vec<&'a ConnectionPointDef> {
        points.iter().filter(|p| !self.seats.contains_key(&p.key)).collect()
    }

    /// How many places an edge is divided in: two edges across from each other have theirs in line.
    fn places(&self, points: &[ConnectionPointDef], edge: DeviceEdge) -> u16 {
        self.placed(points).iter().filter(|(s, _)| is_level(s.edge()) == is_level(edge)).map(|(s, _)| s.place()).max().unwrap_or(1)
    }

    /// Where the seat `s` is, millimetres from the middle of the front, y up.
    pub fn at(&self, points: &[ConnectionPointDef], s: Seat) -> Pt {
        let [w, h] = self.front();
        let long = if is_level(s.edge()) { w } else { h };
        let along = long * (f64::from(s.place()) - 0.5) / f64::from(self.places(points, s.edge()));
        let inwards = IN_FROM_EDGE + ROWS_APART * f64::from(s.row() - 1);
        match s.edge() {
            DeviceEdge::Top => Pt::new(along - w / 2.0, h / 2.0 - inwards),
            DeviceEdge::Bottom => Pt::new(along - w / 2.0, inwards - h / 2.0),
            DeviceEdge::Left => Pt::new(inwards - w / 2.0, h / 2.0 - along),
            DeviceEdge::Right => Pt::new(w / 2.0 - inwards, h / 2.0 - along),
        }
    }

    /// Adds the next of `points` that waits at the place nearest to `at`: at the nearest edge, in the row it is in. On one that is there already it
    /// goes before or after that, and those after it move on. Whether there was one to add and room for it.
    pub fn add(&mut self, points: &[ConnectionPointDef], at: Pt) -> bool {
        self.seats.retain(|k, _| points.iter().any(|p| p.key == *k));
        let Some(key) = self.waiting(points).first().map(|p| p.key.clone()) else { return false };
        let [w, h] = self.front();
        let far = |edge| match edge {
            DeviceEdge::Top => h / 2.0 - at.y,
            DeviceEdge::Bottom => h / 2.0 + at.y,
            DeviceEdge::Left => w / 2.0 + at.x,
            DeviceEdge::Right => w / 2.0 - at.x,
        };
        let Some(edge) = EDGES.into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b))) else { return false };
        // A row that would be past the middle of the front is the other edge's.
        let (long, across) = if is_level(edge) { (w, h) } else { (h, w) };
        let most = ((across / 2.0 - IN_FROM_EDGE) / ROWS_APART).floor().max(0.0) + 1.0;
        let row = (((far(edge) - IN_FROM_EDGE) / ROWS_APART).round().max(0.0) + 1.0).min(most).min(f64::from(Seat::MAX_ROW)) as u8;
        let along = (if is_level(edge) { at.x + w / 2.0 } else { h / 2.0 - at.y }).clamp(0.0, long);
        let wide = long / f64::from(self.places(points, edge));
        let nearest = ((along / wide).ceil() as u16).max(1);
        let is_taken = |place: u16| self.seats.values().any(|s| (s.edge(), s.row(), s.place()) == (edge, row, place));
        let is_after = is_taken(nearest) && along >= wide * (f64::from(nearest) - 0.5);
        let place = nearest + u16::from(is_after);
        let free = (place..=Seat::MAX_PLACE).find(|p| !is_taken(*p));
        let (Some(free), Some(seat)) = (free, Seat::new(edge, row, place)) else { return false };
        for s in self.seats.values_mut().filter(|s| (s.edge(), s.row()) == (edge, row) && (place..free).contains(&s.place())) {
            *s = Seat::new(edge, row, s.place() + 1).unwrap_or(*s);
        }
        self.seats.insert(key, seat);
        true
    }

    /// Adds every one of `points` that waits where the drawing suggests it: those of its upper half along the top and the others along the bottom,
    /// each from the left and after what is there.
    pub fn add_all(&mut self, points: &[ConnectionPointDef]) {
        let (lo, hi) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.at.y), hi.max(p.at.y)));
        let mid = (lo + hi) / 2.0;
        let mut waiting = self.waiting(points);
        waiting.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        for p in waiting {
            let edge = if p.at.y >= mid { DeviceEdge::Top } else { DeviceEdge::Bottom };
            let last = self.placed(points).iter().filter(|(s, _)| s.edge() == edge && s.row() == 1).map(|(s, _)| s.place()).max().unwrap_or(0);
            if let Some(seat) = Seat::new(edge, 1, last.saturating_add(1)) {
                self.seats.insert(p.key.clone(), seat);
            }
        }
    }

    /// Makes the terminal that is `was` the connection point `to`; one that is on the front already takes the place of `was` in turn.
    pub fn allocate(&mut self, was: &PointKey, to: &PointKey) {
        let (Some(seat), theirs) = (self.seats.remove(was), self.seats.remove(to)) else { return };
        self.seats.insert(to.clone(), seat);
        if let Some(theirs) = theirs {
            self.seats.insert(was.clone(), theirs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::draft::Shape;
    use crate::library::smart::{Contact, Contacts, WorkedBy};
    use crate::library::works;

    #[test]
    fn a_square_is_never_too_small_to_count_and_is_a_whole_number_of_millimetres() {
        assert_eq!([14.0, 9.0, 8.0, 2.0, 1.0, 0.3, 0.1, 0.01].map(|s| squares(s).0), [1.0, 1.0, 5.0, 5.0, 10.0, 50.0, 100.0, 100.0]);
        assert!(SQUARES.iter().all(|(mm, heavy)| heavy % mm == 0.0));
    }

    fn points() -> Vec<ConnectionPointDef> {
        let list = vec![Contact { closed_in: [1].into() }; 3];
        let contacts = Contacts { list, spacing: 10.0, worked_by: WorkedBy::Nothing, at: [0.0, 0.0] };
        works::made(&Shape { contacts: Some(contacts), ..Shape::default() }, None).points
    }

    fn on(side: &PanelSide, points: &[ConnectionPointDef], edge: DeviceEdge) -> Vec<(u16, String)> {
        side.placed(points).into_iter().filter(|(s, _)| s.edge() == edge).map(|(s, p)| (s.place(), p.key.to_string())).collect()
    }

    fn at(list: &[(u16, &str)]) -> Vec<(u16, String)> {
        list.iter().map(|(n, k)| (*n, k.to_string())).collect()
    }

    #[test]
    fn nothing_is_said_until_it_is_typed() {
        let (mut side, points) = (PanelSide::default(), points());
        assert!(side.stored(&points).is_empty());
        side.turn_terminals(true);
        assert!(side.stored(&points).is_empty(), "turned on, with none added");
        assert_eq!((side.placed(&points).len(), side.waiting(&points).len()), (0, 6));
        let half = PanelSide { width: Some(45.0), depth: Some(60.0), ..PanelSide::default() };
        assert!(half.is_half_a_size() && half.stored(&points).size.is_none());
    }

    #[test]
    fn a_click_adds_the_next_connection_point_where_it_is() {
        let (mut side, points) = (PanelSide { has_terminals: true, ..PanelSide::default() }, points());
        let keys: Vec<String> = points.iter().map(|p| p.key.to_string()).collect();
        // The first at the top, the second after it, the third between the two.
        for x in [0.0, 10.0, -1.0] {
            assert!(side.add(&points, Pt::new(x, 17.0)));
        }
        assert_eq!(on(&side, &points, DeviceEdge::Top), at(&[(1, &keys[0]), (2, &keys[2]), (3, &keys[1])]));
        // Under the last one, in line with it, and at the left.
        side.add(&points, Pt::new(15.0, -17.0));
        side.add(&points, Pt::new(-19.0, 0.0));
        assert_eq!(on(&side, &points, DeviceEdge::Bottom), at(&[(3, &keys[3])]));
        assert_eq!(on(&side, &points, DeviceEdge::Left), at(&[(1, &keys[4])]));
        assert!(side.add(&points, Pt::new(0.0, -17.0)) && !side.add(&points, Pt::new(0.0, 17.0)), "six and no more");
        let all: Vec<PointKey> = points.iter().map(|p| p.key.clone()).collect();
        assert_eq!(side.stored(&points).problem(&all), None);
        assert_eq!(PanelSide::of(&side.stored(&points)), side);
        side.turn_terminals(false);
        assert!(side.stored(&points).is_empty());
    }

    #[test]
    fn two_terminals_swap_and_one_that_waits_takes_a_place() {
        let (mut side, points) = (PanelSide { has_terminals: true, ..PanelSide::default() }, points());
        let key = |n: usize| points[n].key.clone();
        side.add(&points, Pt::new(0.0, 17.0));
        side.add(&points, Pt::new(0.0, -17.0));
        let (first, second) = (side.seats[&key(0)], side.seats[&key(1)]);
        side.allocate(&key(0), &key(1));
        assert_eq!((side.seats[&key(0)], side.seats[&key(1)]), (second, first));
        side.allocate(&key(0), &key(5));
        assert_eq!((side.seats.get(&key(0)), side.seats[&key(5)]), (None, second));
        side.add_all(&points);
        assert!(side.waiting(&points).is_empty());
        assert_eq!((side.seats[&key(5)], side.seats[&key(1)]), (second, first), "those that are there stay");
    }

    #[test]
    fn all_are_added_where_the_drawing_has_them() {
        let (mut side, points) = (PanelSide { has_terminals: true, ..PanelSide::default() }, points());
        side.add_all(&points);
        assert_eq!(on(&side, &points, DeviceEdge::Top), at(&[(1, "c1-1"), (2, "c2-1"), (3, "c3-1")]));
        assert_eq!(on(&side, &points, DeviceEdge::Bottom), at(&[(1, "c1-2"), (2, "c2-2"), (3, "c3-2")]));
    }

    #[test]
    fn a_shape_is_kept_and_a_rail_is_for_what_stands_on_one() {
        let block = ecad_model::ShapeBlock::read("18x90 at 0,0 depth 44").unwrap();
        let stored = ecad_model::PanelSide {
            size: Some(DeviceSize::new(18.0, 90.0, Some(70.0))),
            mounting: Some(Mounting::Rail),
            shape: Some(DeviceShape::Custom { blocks: vec![block] }),
            rail_at: Some(Mm(50.0)),
            ..Default::default()
        };
        let mut side = PanelSide::of(&stored);
        assert_eq!(side.stored(&[]), stored);
        side.mounting = Some(Mounting::Plate);
        assert_eq!((side.stored(&[]).rail_at, side.stored(&[]).shape), (None, stored.shape));
    }
}
