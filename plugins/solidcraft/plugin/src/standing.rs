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
//!   both, and drawn in both views. At neither, but at most [`RAISED_MM`] off the
//!   plate and at least twice as far from the door: on the plate (a rail on brackets). Anything else is on no face.
//! - What is not decided is said in words for the person to act on, never guessed.
//!
//! Excludes: the enclosure's walls, which may be replaced or deleted without a device changing face, and which
//! bodies make up a device (`design`).

use crate::exchange::Face;
use crate::layout::Block;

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

    fn unknown(&self) -> Option<&str> {
        match self {
            Sheet::Unknown(why) => Some(why),
            Sheet::At(_) | Sheet::Absent => None,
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

/// The faces the device whose box is `b` stands on: one, or the plate and the door when it reaches both.
///
/// # Errors
/// Why it is on neither, or why that cannot be told, in words that follow the device's name.
pub fn faces_of(b: &Block, plate: &Sheet, door: &Sheet) -> Result<&'static [Face], String> {
    // The front is towards negative world Y, so a box's back is its largest Y.
    let plate_front = plate.block().filter(|p| in_front(b, p));
    let behind = plate_front.is_some_and(|p| b.min[1] >= p.min[1]);
    let off_plate = plate_front.filter(|_| !behind).map(|p| (p.min[1] - b.max[1]).max(0.0));
    let off_door = door.block().filter(|d| in_front(b, d)).map(|d| (b.min[1] - d.max[1]).max(d.min[1] - b.max[1]).max(0.0));
    let at = |off: Option<f64>| off.is_some_and(|v| v <= REACH_MM);
    match (at(off_plate), at(off_door)) {
        (true, false) => return Ok(&[Face::Plate]),
        (false, true) => return Ok(&[Face::Door]),
        (true, true) => return Ok(&[Face::Plate, Face::Door]),
        (false, false) => {}
    }
    let unknown: Vec<&str> = [plate, door].into_iter().filter_map(Sheet::unknown).collect();
    // With the door not found, a device between the two could be on either.
    if unknown.is_empty() && off_plate.is_some_and(|p| p <= RAISED_MM && off_door.is_none_or(|d| d >= 2.0 * p)) {
        return Ok(&[Face::Plate]);
    }
    let mut clear = Vec::new();
    if behind {
        clear.push("behind the mounting plate".to_string());
    }
    clear.extend(off_plate.map(|v| format!("{v:.0} mm off the mounting plate")));
    clear.extend(off_door.map(|v| format!("{v:.0} mm off the door")));
    let unknown = unknown.join(" and ");
    Err(match (clear.is_empty(), unknown.is_empty()) {
        (true, true) => "stands outside the panel".into(),
        (false, true) => format!("stands {}", clear.join(" and ")),
        (true, false) => format!("its face cannot be told: {unknown}"),
        (false, false) => format!("stands {}, and {unknown}", clear.join(" and ")),
    })
}
