//! Which face, or faces, a device stands on, read from where it is in 3D now.
//!
//! # Semantics
//! - A face is known by its own component (`Mounting plate`, `Door`) as it is now, whoever made its bodies: the box
//!   round its large parts, so its screws, hinges and lock do not move it. It must lie flat across the front; a
//!   door left open is not a face to measure from.
//! - A device is **in front of** a face when the middle of its box lies within the face's width and height.
//! - It is **at** a face when it is in front of it and its box overlaps the face or is at most [`REACH_MM`] clear
//!   of it: room for a rail under it, and for models that overlap or miss by a little. The door has two sides, and a
//!   push button that goes through it overlaps it. The plate has one: a device wholly behind the plate's front is not
//!   on it.
//! - At one face only: it is on that face. At both (an isolator on the plate with its handle through the door): it is on
//!   both, and `export` takes the one ECAD has it on. At neither, but at most [`RAISED_MM`] off the
//!   plate and at least twice as far from the door: on the plate (a rail on brackets). Anything else is on no face.
//! - What is not decided is no face, never a guess.
//!
//! Excludes: the enclosure's walls, which may be replaced or deleted without a device changing face, and which
//! bodies make up a device (`design`).

use crate::block::Block;
use crate::exchange::Face;

/// How far clear of a face a device may be and still be at it, in millimetres: the deepest rail (15 mm) and a little
/// play.
pub const REACH_MM: f64 = 20.0;
/// How far off the plate a device on a raised rail may stand, in millimetres.
pub const RAISED_MM: f64 = 60.0;

/// One face of the panel as it is in 3D now.
#[derive(Debug, Clone, PartialEq)]
pub enum Sheet {
    /// The box round its large parts.
    At(Block),
    /// It cannot be measured from; the words say why.
    Unknown(String),
    /// The panel has no such face.
    Absent,
}

impl Sheet {
    /// The face made of `parts`, the boxes of its component's bodies; `name` is what a person calls it.
    pub fn of(name: &str, parts: &[Block]) -> Sheet {
        let area = |b: &Block| {
            let [x, y, z] = b.size();
            (x * z).max(x * y).max(y * z)
        };
        let largest = parts.iter().map(area).fold(0.0, f64::max);
        let Some(b) = Block::around(name, parts.iter().filter(|p| area(p) >= largest / 2.0)) else {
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

/// Whether the middle of `b`, seen from the front, lies within `sheet`.
fn in_front(b: &Block, sheet: &Block) -> bool {
    [0, 2].into_iter().all(|k| {
        let middle = (b.min[k] + b.max[k]) / 2.0;
        middle >= sheet.min[k] && middle <= sheet.max[k]
    })
}

/// Whether the device whose box is `b` stands on the door, and so in view while the door is shut.
pub(crate) fn is_on_door(b: &Block, plate: &Sheet, door: &Sheet) -> bool {
    faces_of(b, plate, door).contains(&Face::Door)
}

/// The faces the device whose box is `b` stands on: one, the plate and the door when it reaches both, or none.
pub fn faces_of(b: &Block, plate: &Sheet, door: &Sheet) -> &'static [Face] {
    // The front is towards negative world Y, so a box's back is its largest Y.
    let plate_front = plate.block().filter(|p| in_front(b, p));
    let behind = plate_front.is_some_and(|p| b.min[1] >= p.min[1]);
    let off_plate = plate_front.filter(|_| !behind).map(|p| (p.min[1] - b.max[1]).max(0.0));
    let off_door = door.block().filter(|d| in_front(b, d)).map(|d| (b.min[1] - d.max[1]).max(d.min[1] - b.max[1]).max(0.0));
    let at = |off: Option<f64>| off.is_some_and(|v| v <= REACH_MM);
    match (at(off_plate), at(off_door)) {
        (true, false) => return &[Face::Plate],
        (false, true) => return &[Face::Door],
        (true, true) => return &[Face::Plate, Face::Door],
        (false, false) => {}
    }
    // With the plate or the door not found, a device between the two could be on either.
    let is_known = ![plate, door].into_iter().any(|s| matches!(s, Sheet::Unknown(_)));
    if is_known && off_plate.is_some_and(|p| p <= RAISED_MM && off_door.is_none_or(|d| d >= 2.0 * p)) { &[Face::Plate] } else { &[] }
}
