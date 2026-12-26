//! Which face of the cabinet something is at, measured from where it is in 3D now: what `auto-locate` fills in, and the check of `export`
//! that names what stands well off the location it has.
//!
//! # Semantics
//! - A device is **in front of** the plate or the door when the middle of its box lies within the face's width and height.
//! - It is **at** that face when it is in front of it and its box overlaps the face or is at most [`REACH_MM`] clear
//!   of it: room for a rail under it, and for models that overlap or miss by a little. The door has two sides, and a
//!   push button that goes through it overlaps it. The plate has one: a device wholly behind the plate's front is not
//!   on it.
//! - At one face only: it is on that face. At both (an isolator on the plate with its handle through the door): it could be on
//!   either, and the location it has decides. At neither, but at most [`RAISED_MM`] off the
//!   plate and at least twice as far from the door: on the plate (a rail on brackets).
//! - One at neither that touches a wall of the enclosure ([`WALL_MM`]), with its middle within the wall, is on the nearest such wall.
//! - What is not decided is no face, never a guess.
//!
//! Excludes: the faces themselves (`sheet`), which bodies make up a device (`design`), and what is kept (`location`).

use crate::block::Block;
use crate::facing::Side;
use crate::sheet::{Sheet, Sheets};

/// How far clear of a face a device may be and still be at it, in millimetres: the deepest rail (15 mm) and a little
/// play.
pub const REACH_MM: f64 = 20.0;
/// How far off the plate a device on a raised rail may stand, in millimetres.
pub const RAISED_MM: f64 = 60.0;
/// How far a part may stand clear of the outside of a wall it is on: far less than the room a box with no place in ECAD is given beside
/// the cabinet.
const WALL_MM: f64 = 3.0;

/// Whether the middle of `b`, seen from the front, lies within `sheet`.
fn in_front(b: &Block, sheet: &Block) -> bool {
    [0, 2].into_iter().all(|k| {
        let middle = (b.min[k] + b.max[k]) / 2.0;
        middle >= sheet.min[k] && middle <= sheet.max[k]
    })
}

/// The faces the device whose box is `b` stands at: one, the plate and the door when it reaches both, or none.
pub fn faces_of(b: &Block, plate: &Sheet, door: &Sheet) -> &'static [Side] {
    // The front is towards negative world Y, so a box's back is its largest Y.
    let plate_front = plate.block().filter(|p| in_front(b, p));
    let behind = plate_front.is_some_and(|p| b.min[1] >= p.min[1]);
    let off_plate = plate_front.filter(|_| !behind).map(|p| (p.min[1] - b.max[1]).max(0.0));
    let off_door = door.block().filter(|d| in_front(b, d)).map(|d| (b.min[1] - d.max[1]).max(d.min[1] - b.max[1]).max(0.0));
    let at = |off: Option<f64>| off.is_some_and(|v| v <= REACH_MM);
    match (at(off_plate), at(off_door)) {
        (true, false) => return &[Side::Plate],
        (false, true) => return &[Side::Door],
        (true, true) => return &[Side::Plate, Side::Door],
        (false, false) => {}
    }
    // With the plate or the door not found, a device between the two could be on either.
    let is_known = ![plate, door].into_iter().any(|s| matches!(s, Sheet::Unknown(_)));
    if is_known && off_plate.is_some_and(|p| p <= RAISED_MM && off_door.is_none_or(|d| d >= 2.0 * p)) { &[Side::Plate] } else { &[] }
}

/// How far `b` is from the outer face of the wall `side`, or `None` when its middle is not within that wall.
fn off_wall(b: &Block, side: Side, enclosure: &Block) -> Option<f64> {
    let (part, wall) = (side.flat_box(b), side.flat_box(enclosure));
    let middle = part.centre();
    let is_within = (0..2).all(|k| middle[k] >= wall.min[k] && middle[k] <= wall.max[k]);
    is_within.then_some((part.min[2] - wall.max[2]).max(wall.max[2] - part.max[2]).max(0.0))
}

/// Where the part whose box is `b` stands now; at both the plate and the door it is `now` when that is one of them, else the plate.
pub fn side_of(b: &Block, now: Side, sheets: &Sheets) -> Option<Side> {
    let sides = faces_of(b, &sheets.plate, &sheets.door);
    if let Some(side) = sides.iter().find(|s| **s == now).or(sides.first()) {
        return Some(*side);
    }
    let enclosure = sheets.enclosure.as_ref()?;
    let walls = [Side::Left, Side::Right, Side::Top, Side::Bottom].into_iter();
    let near = walls.filter_map(|side| Some((side, off_wall(b, side, enclosure)?))).filter(|(_, off)| *off <= WALL_MM);
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(side, _)| side)
}

/// Whether the part whose box is `b` stands well off `side`, which can be measured from.
pub fn is_well_off(b: &Block, side: Side, sheets: &Sheets) -> bool {
    let is_at = match side {
        Side::Plate | Side::Door => faces_of(b, &sheets.plate, &sheets.door).contains(&side),
        wall => sheets.enclosure.as_ref().and_then(|e| off_wall(b, wall, e)).is_some_and(|off| off <= REACH_MM),
    };
    !is_at
}
