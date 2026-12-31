//! Which face of the cabinet something is at, measured from where it is in 3D now: what `auto-locate` fills in, and the check of `export`
//! that names what stands well off the location it has.
//!
//! # Semantics
//! - Something can only be at a face within whose width and height the middle of its box lies.
//! - It is **at the plate** when it stands in front of it, overlapping it or at most [`REACH_MM`] clear of it: room for a rail under it, and
//!   for models that overlap or miss by a little. What is wholly behind the plate's front is not on it.
//! - It is **at the door** when it overlaps the door or is at most [`REACH_MM`] clear of it: on the outside when it stands more than [`OUT_MM`] out
//!   of the door's front, as a push button that goes through it does, and else on the inside.
//! - It is **on the outside of a wall** when it stands more than [`OUT_MM`] out of the wall's outer face and overlaps the wall or is at most
//!   [`WALL_MM`] clear of it, and **on the inside** when it stands no further out than that and is at most [`REACH_MM`] from the wall.
//! - At neither the plate nor the door, but at most [`RAISED_MM`] off the plate and at least twice as far from the door, it is at the plate too
//!   (a rail on brackets).
//! - At one face only: it is on that face. At several (an isolator on the plate with its handle through the door, a device on the plate
//!   beside a wall) the face ECADCraft has it on decides, then the location it has. With neither of them among those, it is the first of: the
//!   outside of a wall, the plate, the outside of the door, the inside of the door or of a wall; of two walls, and of the door and a wall from inside,
//!   the nearest.
//! - A fitted plate lies flat on its face, so a wall that only its edge touches does not count. In the opening of a wall, or at most [`WALL_MM`]
//!   from its outer face, it is at both sides of the wall, and ECADCraft has the say. Else it is outside when it is level with that face.
//! - At no face it is on none: that is never guessed.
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
/// How far, in millimetres, a part has to stand out of the outer face of the door or a wall to be on the outside of it.
pub const OUT_MM: f64 = 1.0;
/// The outsides of the walls.
const WALLS: [Side; 5] = [Side::LeftOutside, Side::RightOutside, Side::TopOutside, Side::BottomOutside, Side::BackOutside];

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
    let is_out = door.block().is_some_and(|d| d.min[1] - b.min[1] > OUT_MM);
    match (at(off_plate), at(off_door), is_out) {
        (true, false, _) => return &[Side::Plate],
        (false, true, true) => return &[Side::DoorOutside],
        (false, true, false) => return &[Side::DoorInside],
        (true, true, true) => return &[Side::Plate, Side::DoorOutside],
        (true, true, false) => return &[Side::Plate, Side::DoorInside],
        (false, false, _) => {}
    }
    // With the plate or the door not found, a device between the two could be on either.
    let is_known = ![plate, door].into_iter().any(|s| matches!(s, Sheet::Unknown(_)));
    if is_known && off_plate.is_some_and(|p| p <= RAISED_MM && off_door.is_none_or(|d| d >= 2.0 * p)) { &[Side::Plate] } else { &[] }
}

/// How far `b` stands out of the outer face of the wall whose outside is `wall`, and how far it is clear of that face on either side of it; or
/// `None` when its middle is not within that wall.
fn at_wall(b: &Block, wall: Side, enclosure: &Block) -> Option<(f64, f64)> {
    let (part, all) = (wall.flat_box(b), wall.flat_box(enclosure));
    let middle = part.centre();
    let is_within = (0..2).all(|k| middle[k] >= all.min[k] && middle[k] <= all.max[k]);
    let face = all.max[2];
    is_within.then_some((part.max[2] - face, (part.min[2] - face).max(face - part.max[2]).max(0.0)))
}

/// The faces a part is at, each with how far it is clear of it.
type Near = Vec<(Side, f64)>;

/// The first of `deciding` that is one of `at`, else the first of those.
fn decided(at: &[Side], deciding: &[Side]) -> Option<Side> {
    deciding.iter().find(|s| at.contains(s)).or(at.first()).copied()
}

/// Where the part whose box is `b` stands now. At several faces it is the first of `deciding` that is one of them.
pub fn side_of(b: &Block, deciding: &[Side], sheets: &Sheets) -> Option<Side> {
    decided(&sides_at(b, sheets), deciding)
}

/// As [`side_of`], for a fitted plate: it is on a face it lies flat on, so not on a wall its edge touches. One that lies in the opening of a
/// wall, or right behind it, is on both sides of that. One that is no sheet, as with its connectors in it, is taken as any part.
pub fn side_of_plate(b: &Block, deciding: &[Side], sheets: &Sheets) -> Option<Side> {
    let lies_flat = |s: &Side| {
        let [w, h, depth] = s.flat_box(b).size();
        depth <= w.min(h)
    };
    let mut at = Vec::new();
    for side in sides_at(b, sheets).into_iter().filter(lies_flat) {
        let wall = side.outside();
        let is_wall = side != Side::Plate && !side.is_door();
        let near = sheets.enclosure.as_ref().filter(|_| is_wall).and_then(|e| at_wall(b, wall, e)).filter(|(_, clear)| *clear <= WALL_MM);
        match (near, wall.inside()) {
            // Level with the wall's outer face, or before it.
            (Some((out, _)), Some(inside)) if out >= -OUT_MM => at.extend([wall, inside]),
            (Some(_), Some(inside)) => at.extend([inside, wall]),
            _ => at.push(side),
        }
    }
    let mut size = b.size();
    size.sort_by(f64::total_cmp);
    let is_sheet = size[0] * 2.0 < size[1];
    if at.is_empty() && !is_sheet { side_of(b, deciding, sheets) } else { decided(&at, deciding) }
}

/// The faces the part whose box is `b` is at, the likeliest first.
fn sides_at(b: &Block, sheets: &Sheets) -> Vec<Side> {
    // Each wall it is at, outside or inside, with how far it is clear of it.
    let (mut outsides, mut insides) = (Near::new(), Near::new());
    for wall in WALLS {
        let Some((out, clear)) = sheets.enclosure.as_ref().and_then(|e| at_wall(b, wall, e)) else { continue };
        if out > OUT_MM {
            outsides.extend((clear <= WALL_MM).then_some((wall, clear)));
        } else if let Some(inside) = wall.inside() {
            insides.extend((clear <= REACH_MM).then_some((inside, clear)));
        }
    }
    let faces = faces_of(b, &sheets.plate, &sheets.door);
    let is_behind_door = |s: &Side| *s == Side::DoorInside;
    if let Some(door) = sheets.door.block().filter(|_| faces.iter().any(is_behind_door)) {
        // Before the walls, so that it comes first of two as near.
        insides.insert(0, (Side::DoorInside, (b.min[1] - door.max[1]).max(0.0)));
    }
    let nearest = |mut of: Near| {
        of.sort_by(|a, b| a.1.total_cmp(&b.1));
        of.into_iter().map(|(side, _)| side)
    };
    nearest(outsides).chain(faces.iter().copied().filter(|s| !is_behind_door(s))).chain(nearest(insides)).collect()
}

/// Whether the part whose box is `b` stands well off `side`, which can be measured from. Which side of the door or of the wall it is on does not
/// count.
pub fn is_well_off(b: &Block, side: Side, sheets: &Sheets) -> bool {
    let is_at = if side == Side::Plate || side.is_door() {
        faces_of(b, &sheets.plate, &sheets.door).iter().any(|s| s.outside() == side.outside())
    } else {
        sheets.enclosure.as_ref().and_then(|e| at_wall(b, side.outside(), e)).is_some_and(|(_, clear)| clear <= REACH_MM)
    };
    !is_at
}
