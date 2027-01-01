//! The panel side of the symbol being drawn: how it mounts, its real size, and where each terminal is.
//!
//! # Semantics
//! - Lengths are real millimetres from the middle of its front, y up.
//! - A terminal nobody placed stands where the drawing has it: those of the upper half in a row at the top, the others at the bottom.
//! - It is kept in the draft alone: no symbol stores it.

use std::collections::BTreeMap;

use ecad_model::{ConnectionPointDef, Pt};
use serde::{Deserialize, Serialize};

/// The most a length may be.
pub const MOST_MM: f64 = 2000.0;
/// How far a row of terminals is from the edge.
const IN_FROM_EDGE: f64 = 4.0;

/// Where it is mounted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mount {
    #[default]
    Rail,
    Plate,
    Door,
}

impl Mount {
    pub const ALL: [Mount; 3] = [Mount::Rail, Mount::Plate, Mount::Door];
}

/// The side a wire leaves a terminal at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leaves {
    Up,
    Down,
    Left,
    Right,
}

impl Leaves {
    pub const ALL: [Leaves; 4] = [Leaves::Up, Leaves::Down, Leaves::Left, Leaves::Right];

    /// One step that way.
    pub fn way(self) -> Pt {
        match self {
            Leaves::Up => Pt::new(0.0, 1.0),
            Leaves::Down => Pt::new(0.0, -1.0),
            Leaves::Left => Pt::new(-1.0, 0.0),
            Leaves::Right => Pt::new(1.0, 0.0),
        }
    }
}

/// Where a terminal is, and where its wire goes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Terminal {
    pub at: [f64; 2],
    pub leaves: Leaves,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSide {
    pub mount: Mount,
    pub width: f64,
    pub height: f64,
    /// How far it stands out, or behind a door.
    pub depth: f64,
    /// The hole in a door.
    pub hole: f64,
    /// The terminals a person placed, by their keys.
    pub placed: BTreeMap<String, Terminal>,
}

impl Default for PanelSide {
    fn default() -> Self {
        PanelSide { mount: Mount::Rail, width: 30.0, height: 40.0, depth: 45.0, hole: 22.5, placed: BTreeMap::new() }
    }
}

impl PanelSide {
    /// Where each of `points` is.
    pub fn terminals(&self, points: &[ConnectionPointDef]) -> Vec<Terminal> {
        let mut rows: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        let [upper, lower] = &mut rows;
        for (i, p) in points.iter().enumerate() {
            if p.at.y >= 0.0 { upper.push(i) } else { lower.push(i) }
        }
        let mut out = vec![Terminal { at: [0.0, 0.0], leaves: Leaves::Up }; points.len()];
        for (row, leaves) in rows.iter_mut().zip([Leaves::Up, Leaves::Down]) {
            row.sort_by(|a, b| points.get(*a).map(|p| p.at.x).partial_cmp(&points.get(*b).map(|p| p.at.x)).unwrap_or(std::cmp::Ordering::Equal));
            let step = self.width / row.len().max(1) as f64;
            let y = (self.height / 2.0 - IN_FROM_EDGE).max(0.0) * leaves.way().y;
            for (n, i) in row.iter().enumerate() {
                if let Some(t) = out.get_mut(*i) {
                    *t = Terminal { at: [(n as f64 + 0.5) * step - self.width / 2.0, y], leaves };
                }
            }
        }
        for (t, p) in out.iter_mut().zip(points) {
            if let Some(placed) = self.placed.get(&p.key.to_string()) {
                *t = *placed;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::draft::Shape;
    use crate::library::smart::{Contact, Contacts, WorkedBy};
    use crate::library::works;

    #[test]
    fn terminals_stand_in_two_rows_inside_the_front_until_one_is_placed() {
        let list = vec![Contact { closed_in: [1].into() }; 2];
        let contacts = Contacts { list, spacing: 10.0, worked_by: WorkedBy::Nothing, at: [0.0, 0.0] };
        let points = works::made(&Shape { contacts: Some(contacts), ..Shape::default() }, None).points;
        let mut side = PanelSide::default();
        let all = side.terminals(&points);
        assert!(all.iter().all(|t| t.at[0].abs() < side.width / 2.0 && t.at[1].abs() < side.height / 2.0));
        assert_eq!(all.iter().map(|t| t.leaves).collect::<Vec<_>>(), [Leaves::Up, Leaves::Down, Leaves::Up, Leaves::Down]);
        let own = Terminal { at: [1.0, 2.0], leaves: Leaves::Left };
        side.placed.insert("c2-1".into(), own);
        assert_eq!(side.terminals(&points).get(2), Some(&own));
    }
}
