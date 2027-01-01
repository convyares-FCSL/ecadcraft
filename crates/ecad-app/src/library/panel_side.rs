//! The panel side of the symbol being drawn: how it mounts, its real size, and where each terminal is on its front.
//!
//! # Semantics
//! - Every value is blank until a person types it, and then the symbol says nothing of it. A size needs its width and its height.
//! - A terminal's place is an edge of the front, a row in from it and a place along it, as on a device. While none has one, each stands where the
//!   drawing has it: those of the upper half along the top, the others along the bottom. Placing one gives all of them the place they are shown at.

use std::collections::BTreeMap;

use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{CutOutShape, DeviceSize, Mounting};
use ecad_model::{ConnectionPointDef, DeviceEdge, PointKey, Pt, Seat};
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

/// A seat, its row and its place held to the most there are.
fn seat(edge: DeviceEdge, row: u8, place: u16) -> Option<Seat> {
    Seat::new(edge, row.clamp(1, Seat::MAX_ROW), place.clamp(1, Seat::MAX_PLACE))
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSide {
    pub mounting: Option<Mounting>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// How far it stands out.
    pub depth: Option<f64>,
    /// How far it reaches behind a door or a wall.
    pub behind: Option<f64>,
    /// The hole in that door or wall.
    pub hole: Option<CutOutShape>,
    /// The places of the terminals, by their keys.
    pub seats: BTreeMap<PointKey, Seat>,
}

impl PanelSide {
    /// That of a symbol which is opened.
    pub fn of(stored: &ecad_model::PanelSide) -> PanelSide {
        let ecad_model::PanelSide { size, mounting, cut_out, behind, seats } = stored.clone();
        PanelSide {
            mounting,
            width: size.map(|s| s.width.0),
            height: size.map(|s| s.height.0),
            depth: size.and_then(|s| s.depth).map(|d| d.0),
            behind: behind.map(|b| b.0),
            hole: cut_out,
            seats,
        }
    }

    /// Whether it goes through what it is mounted in.
    pub fn goes_through(&self) -> bool {
        matches!(self.mounting, Some(Mounting::Door | Mounting::Wall))
    }

    /// Whether a length is typed that says nothing without the width and the height.
    pub fn is_half_a_size(&self) -> bool {
        self.stored(&[]).size.is_none() && (self.width.is_some() || self.height.is_some() || self.depth.is_some())
    }

    /// As the symbol keeps it, for the terminals `points`. A hole and a depth behind are those of a door or a wall alone.
    pub fn stored(&self, points: &[ConnectionPointDef]) -> ecad_model::PanelSide {
        let size = self.width.zip(self.height).map(|(w, h)| DeviceSize::new(w, h, self.depth));
        let is_there = |k: &PointKey| points.iter().any(|p| p.key == *k);
        ecad_model::PanelSide {
            size,
            mounting: self.mounting,
            cut_out: self.hole.filter(|_| self.goes_through()),
            behind: self.behind.filter(|_| self.goes_through()).map(Mm),
            seats: self.seats.iter().filter(|(k, _)| is_there(k)).map(|(k, s)| (k.clone(), *s)).collect(),
        }
    }

    /// The front as it is shown: width and height.
    pub fn front(&self) -> [f64; 2] {
        self.width.zip(self.height).map_or(UNSIZED, |(w, h)| [w, h])
    }

    /// The seat each of `points` is shown at. One with none beside others that have one follows them.
    pub fn shown(&self, points: &[ConnectionPointDef]) -> Vec<Seat> {
        let (lo, hi) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.at.y), hi.max(p.at.y)));
        let mid = (lo + hi) / 2.0;
        let mut order: Vec<usize> = (0..points.len()).collect();
        order.sort_by(|a, b| points.get(*a).map(|p| p.at.x).partial_cmp(&points.get(*b).map(|p| p.at.x)).unwrap_or(std::cmp::Ordering::Equal));
        let mut out: Vec<Option<Seat>> = points.iter().map(|p| self.seats.get(&p.key).copied()).collect();
        for i in order {
            let Some(p) = points.get(i).filter(|p| !self.seats.contains_key(&p.key)) else { continue };
            let edge = if p.at.y >= mid { DeviceEdge::Top } else { DeviceEdge::Bottom };
            let last = out.iter().flatten().filter(|s| s.edge() == edge && s.row() == 1).map(|s| s.place()).max().unwrap_or(0);
            if let Some(o) = out.get_mut(i) {
                *o = seat(edge, 1, last.saturating_add(1));
            }
        }
        out.into_iter().flatten().collect()
    }

    /// How many places an edge is divided in: two edges across from each other have theirs in line.
    fn places(shown: &[Seat], edge: DeviceEdge) -> u16 {
        shown.iter().filter(|s| is_level(s.edge()) == is_level(edge)).map(|s| s.place()).max().unwrap_or(1)
    }

    /// Where the seat `s` of `shown` is, millimetres from the middle of the front, y up.
    pub fn at(&self, shown: &[Seat], s: Seat) -> Pt {
        let [w, h] = self.front();
        let long = if is_level(s.edge()) { w } else { h };
        let along = long * (f64::from(s.place()) - 0.5) / f64::from(Self::places(shown, s.edge()));
        let inwards = IN_FROM_EDGE + ROWS_APART * f64::from(s.row() - 1);
        match s.edge() {
            DeviceEdge::Top => Pt::new(along - w / 2.0, h / 2.0 - inwards),
            DeviceEdge::Bottom => Pt::new(along - w / 2.0, inwards - h / 2.0),
            DeviceEdge::Left => Pt::new(inwards - w / 2.0, h / 2.0 - along),
            DeviceEdge::Right => Pt::new(w / 2.0 - inwards, h / 2.0 - along),
        }
    }

    /// Puts terminal `i` of `points` at the place nearest to `at`: at the nearest edge, in the row it is in, between those it is between.
    pub fn place(&mut self, points: &[ConnectionPointDef], i: usize, at: Pt) {
        let [w, h] = self.front();
        let far = |edge| match edge {
            DeviceEdge::Top => h / 2.0 - at.y,
            DeviceEdge::Bottom => h / 2.0 + at.y,
            DeviceEdge::Left => w / 2.0 + at.x,
            DeviceEdge::Right => w / 2.0 - at.x,
        };
        let Some(edge) = EDGES.into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b))) else { return };
        // A row that would be past the middle of the front is the other edge's.
        let across = if is_level(edge) { h } else { w };
        let most = ((across / 2.0 - IN_FROM_EDGE) / ROWS_APART).floor().max(0.0) + 1.0;
        let row = (((far(edge) - IN_FROM_EDGE) / ROWS_APART).round().max(0.0) + 1.0).min(most) as u8;
        let along = |p: Pt| if is_level(edge) { p.x } else { -p.y };
        let shown = self.shown(points);
        let here = shown.iter().enumerate().filter(|(n, s)| *n != i && s.edge() == edge && s.row() == row);
        let before = here.filter(|(_, s)| along(self.at(&shown, **s)) < along(at)).map(|(_, s)| s.place()).max().unwrap_or(0);
        self.put(points, i, edge, row, before.saturating_add(1));
    }

    /// Puts terminal `i` of `points` last in the first row of `edge`.
    pub fn put_last(&mut self, points: &[ConnectionPointDef], i: usize, edge: DeviceEdge) {
        let shown = self.shown(points);
        let last = shown.iter().filter(|s| s.edge() == edge && s.row() == 1).map(|s| s.place()).max().unwrap_or(0);
        self.put(points, i, edge, 1, last.saturating_add(1));
    }

    /// Puts terminal `i` at `place`: what stood there and after it moves on, and what it leaves behind closes up.
    fn put(&mut self, points: &[ConnectionPointDef], i: usize, edge: DeviceEdge, row: u8, mut place: u16) {
        let mut shown = self.shown(points);
        let Some(was) = shown.get(i).copied() else { return };
        for (_, s) in shown.iter_mut().enumerate().filter(|(n, _)| *n != i) {
            let mut to = s.place();
            if (s.edge(), s.row()) == (was.edge(), was.row()) && to > was.place() {
                to -= 1;
            }
            *s = seat(s.edge(), s.row(), to).unwrap_or(*s);
        }
        if (edge, row) == (was.edge(), was.row()) && place > was.place() {
            place -= 1;
        }
        let is_taken = shown.iter().enumerate().any(|(n, s)| n != i && (s.edge(), s.row(), s.place()) == (edge, row, place));
        for (_, s) in shown.iter_mut().enumerate().filter(|(n, s)| is_taken && *n != i && (s.edge(), s.row()) == (edge, row) && s.place() >= place) {
            *s = seat(edge, row, s.place().saturating_add(1)).unwrap_or(*s);
        }
        if let Some((s, to)) = shown.get_mut(i).zip(seat(edge, row, place)) {
            *s = to;
        }
        self.seats = points.iter().map(|p| p.key.clone()).zip(shown).collect();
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

    fn on(side: &PanelSide, points: &[ConnectionPointDef], edge: DeviceEdge) -> Vec<String> {
        let mut here: Vec<(Seat, String)> =
            side.shown(points).into_iter().zip(points).filter(|(s, _)| s.edge() == edge).map(|(s, p)| (s, p.key.to_string())).collect();
        here.sort();
        here.into_iter().map(|(_, k)| k).collect()
    }

    #[test]
    fn nothing_is_said_until_it_is_typed() {
        let (side, points) = (PanelSide::default(), points());
        assert!(side.stored(&points).is_empty());
        assert_eq!(on(&side, &points, DeviceEdge::Top), ["c1-1", "c2-1", "c3-1"]);
        assert_eq!(on(&side, &points, DeviceEdge::Bottom), ["c1-2", "c2-2", "c3-2"]);
        let half = PanelSide { width: Some(45.0), depth: Some(60.0), ..PanelSide::default() };
        assert!(half.is_half_a_size() && half.stored(&points).size.is_none());
    }

    #[test]
    fn a_terminal_goes_where_it_is_put_and_the_others_close_up() {
        let (mut side, points) = (PanelSide::default(), points());
        // The first one between the two others of the top.
        side.place(&points, 0, Pt::new(8.0, 17.0));
        assert_eq!(on(&side, &points, DeviceEdge::Top), ["c2-1", "c1-1", "c3-1"]);
        // To the left edge, and the top closes up.
        side.place(&points, 0, Pt::new(-19.0, 0.0));
        assert_eq!(on(&side, &points, DeviceEdge::Left), ["c1-1"]);
        assert_eq!(side.shown(&points)[2], Seat::new(DeviceEdge::Top, 1, 1).unwrap());
        side.put_last(&points, 0, DeviceEdge::Bottom);
        assert_eq!(on(&side, &points, DeviceEdge::Bottom), ["c1-2", "c2-2", "c3-2", "c1-1"]);
        let keys: Vec<PointKey> = points.iter().map(|p| p.key.clone()).collect();
        assert_eq!(side.stored(&points).problem(&keys), None);
        assert_eq!(PanelSide::of(&side.stored(&points)), side);
    }
}
