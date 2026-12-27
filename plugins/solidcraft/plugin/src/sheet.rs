//! The faces of the cabinet that places are measured from: the enclosure, the door and the mounting plate as they stand in 3D now.
//!
//! # Semantics
//! - A face is known by its own component (`Mounting plate`, `Door`) as it is now, whoever made its bodies: the box
//!   round its large parts, so its screws, hinges and lock do not move it. It must lie flat across the front; a
//!   door left open is not a face to measure from.
//! - The enclosure is the box round its large bodies, and each of its walls is a side of that box, for the inside of the wall too: how thick it
//!   is, is not measured.
//!
//! Excludes: which face a device is at (`standing`) and which one it is kept on (`location`).

use crate::block::Block;
use crate::design::Built;
use crate::facing::Side;
use crate::role::Role;

/// The plate or the door as it is in 3D now.
#[derive(Debug, Clone, PartialEq)]
pub enum Sheet {
    /// The box round its large parts.
    At(Block),
    /// It cannot be measured from; the words say why.
    Unknown(String),
    /// The panel has no such face.
    Absent,
}

/// The largest side of `b`.
fn area(b: &Block) -> f64 {
    let [x, y, z] = b.size();
    (x * z).max(x * y).max(y * z)
}

/// The box round those of `parts` whose largest side is at least the largest of all by `share`.
pub(crate) fn around_large(name: &str, parts: &[Block], share: f64) -> Option<Block> {
    let largest = parts.iter().map(area).fold(0.0, f64::max);
    Block::around(name, parts.iter().filter(|p| area(p) >= largest * share))
}

impl Sheet {
    /// The face made of `parts`, the boxes of its component's bodies; `name` is what a person calls it.
    pub fn of(name: &str, parts: &[Block]) -> Sheet {
        let Some(b) = around_large(name, parts, 0.5) else {
            return Sheet::Unknown(format!("the {name} has no body in 3D"));
        };
        let [x, y, z] = b.size();
        if y * 2.0 < x.min(z) { Sheet::At(b) } else { Sheet::Unknown(format!("the {name} does not lie flat across the front")) }
    }

    pub(crate) fn block(&self) -> Option<&Block> {
        match self {
            Sheet::At(b) => Some(b),
            Sheet::Unknown(_) | Sheet::Absent => None,
        }
    }
}

/// All faces of one cabinet.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheets {
    pub plate: Sheet,
    pub door: Sheet,
    /// The enclosure's outer box, when it is in 3D.
    pub enclosure: Option<Block>,
}

impl Sheets {
    /// The faces as they stand among `built`.
    pub(crate) fn of(built: &[Built]) -> Sheets {
        let blocks =
            |role: Role| -> Vec<Block> { built.iter().filter(|c| c.role == role).flat_map(|c| c.bodies.iter().map(|b| b.block.clone())).collect() };
        let door = blocks(Role::Door);
        Sheets {
            plate: Sheet::of("mounting plate", &blocks(Role::Plate)),
            door: if door.is_empty() { Sheet::Absent } else { Sheet::of("door", &door) },
            enclosure: around_large("enclosure", &blocks(Role::Enclosure), 0.1),
        }
    }

    /// The box that places on `side` are measured from, if there is one.
    pub(crate) fn face(&self, side: Side) -> Option<&Block> {
        match side {
            Side::Plate => self.plate.block(),
            side if side.is_door() => self.door.block(),
            _ => self.enclosure.as_ref(),
        }
    }

    /// From the front of the plate to the outer front face of the door, with both in 3D.
    pub(crate) fn room(&self) -> Option<f64> {
        Some(self.plate.block()?.min[1] - self.door.block()?.min[1])
    }
}
