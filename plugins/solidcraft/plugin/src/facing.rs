//! The twelve faces of an enclosure as one looks at them, and where a part stands on one.
//!
//! # Semantics
//! - A place on a face is `[right, up, out]` in millimetres: right and up as seen from in front of it, out towards the one who
//!   looks. The plate and the outside of the door are seen from the front of the enclosure, and the inside of the door from behind it. A
//!   side has up upwards. Of the top one sees the outside with the back upwards and the inside with the front upwards, and of the bottom
//!   the other way round. The inside of a wall is its outside mirrored.
//! - A wall is a side of the enclosure's outer box, for its inside as for its outside ([`Side::plane`]).
//! - A part's turn is how far it stands turned anticlockwise on its face from how it was made: a quarter, or none. A part that
//!   stands at any other angle counts as not turned.
//! - In the box of the part, before its turn, a place is `[right, up, behind]` from its bottom-left corner and its front.
//!
//! Excludes: which face a part is on (`standing`, `export`).

use serde::Deserialize;

use crate::block::Block;
use crate::part_view::Mm;

/// A face of the enclosure, by ECAD's word for it in both files. Left and right are as seen from the front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    Plate,
    DoorOutside,
    DoorInside,
    LeftOutside,
    LeftInside,
    RightOutside,
    RightInside,
    TopOutside,
    TopInside,
    BottomOutside,
    BottomInside,
    BackOutside,
}

/// How far, in degrees, a part may stand off a quarter turn and still be at it.
const SQUARE_DEG: f64 = 0.01;

/// A turn in space, as its three columns.
pub type Rotation = [[f64; 3]; 3];
pub const NOT_TURNED: Rotation = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// `r` applied to `v`.
pub fn turned(r: &Rotation, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| r[0][k] * v[0] + r[1][k] * v[1] + r[2][k] * v[2])
}

/// First `b`, then `a`.
pub fn after(a: &Rotation, b: &Rotation) -> Rotation {
    b.map(|column| turned(a, column))
}

/// The turn back.
pub fn back(r: &Rotation) -> Rotation {
    [0, 1, 2].map(|k| [r[0][k], r[1][k], r[2][k]])
}

impl Side {
    /// All of them, in ECAD's order, by which it numbers rails and trunking.
    pub const ALL: [Side; 12] = [
        Side::Plate,
        Side::DoorOutside,
        Side::DoorInside,
        Side::LeftOutside,
        Side::LeftInside,
        Side::RightOutside,
        Side::RightInside,
        Side::TopOutside,
        Side::TopInside,
        Side::BottomOutside,
        Side::BottomInside,
        Side::BackOutside,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Side::Plate => "plate",
            Side::DoorOutside => "door-outside",
            Side::DoorInside => "door-inside",
            Side::LeftOutside => "left-outside",
            Side::LeftInside => "left-inside",
            Side::RightOutside => "right-outside",
            Side::RightInside => "right-inside",
            Side::TopOutside => "top-outside",
            Side::TopInside => "top-inside",
            Side::BottomOutside => "bottom-outside",
            Side::BottomInside => "bottom-inside",
            Side::BackOutside => "back-outside",
        }
    }

    pub fn of_word(word: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|s| s.word() == word)
    }

    pub fn is_door(self) -> bool {
        matches!(self, Side::DoorOutside | Side::DoorInside)
    }

    /// Whether it is seen from outside the shut cabinet.
    pub fn is_outside(self) -> bool {
        match self {
            Side::DoorOutside | Side::LeftOutside | Side::RightOutside | Side::TopOutside | Side::BottomOutside | Side::BackOutside => true,
            Side::Plate | Side::DoorInside | Side::LeftInside | Side::RightInside | Side::TopInside | Side::BottomInside => false,
        }
    }

    /// The outside of the door or the wall that this is a side of; the plate is itself.
    pub fn outside(self) -> Side {
        match self {
            Side::Plate => Side::Plate,
            Side::DoorOutside | Side::DoorInside => Side::DoorOutside,
            Side::LeftOutside | Side::LeftInside => Side::LeftOutside,
            Side::RightOutside | Side::RightInside => Side::RightOutside,
            Side::TopOutside | Side::TopInside => Side::TopOutside,
            Side::BottomOutside | Side::BottomInside => Side::BottomOutside,
            Side::BackOutside => Side::BackOutside,
        }
    }

    /// The inside of the wall or the door that this is a side of, if one can be on it.
    pub fn inside(self) -> Option<Side> {
        Side::ALL.into_iter().find(|s| !s.is_outside() && *s != Side::Plate && s.outside() == self.outside())
    }

    /// The directions in the cabinet that are right, up and out here.
    pub fn axes(self) -> [[f64; 3]; 3] {
        match self {
            Side::Plate | Side::DoorOutside => [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
            Side::DoorInside | Side::BackOutside => [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
            Side::LeftOutside | Side::RightInside => [[0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]],
            Side::RightOutside | Side::LeftInside => [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
            Side::TopOutside | Side::BottomInside => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            Side::BottomOutside | Side::TopInside => [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]],
        }
    }

    /// SolidCraft's name for the view that looks at it in a design with no Front and Top of its own.
    pub fn view(self) -> &'static str {
        match self {
            Side::Plate | Side::DoorOutside => "front",
            Side::DoorInside | Side::BackOutside => "back",
            Side::LeftOutside | Side::RightInside => "left",
            Side::RightOutside | Side::LeftInside => "right",
            Side::TopOutside | Side::BottomInside => "top",
            Side::BottomOutside | Side::TopInside => "bottom",
        }
    }

    /// How far out this face is, of `of`, the box it is measured from ([`crate::sheet::Sheets::face`]). For the inside of a wall that is the
    /// whole enclosure, whose far side the wall is as one looks at it.
    pub fn plane(self, of: &Block) -> f64 {
        let flat = self.flat_box(of);
        match self {
            Side::LeftInside | Side::RightInside | Side::TopInside | Side::BottomInside => flat.min[2],
            _ => flat.max[2],
        }
    }

    /// The place in the cabinet that is right, up and out here by `p`.
    pub fn in_design(self, p: [f64; 3]) -> [f64; 3] {
        turned(&self.axes(), p)
    }

    /// The place in the cabinet `p` as right, up and out.
    pub fn flat(self, p: [f64; 3]) -> [f64; 3] {
        self.axes().map(|a| a[0] * p[0] + a[1] * p[1] + a[2] * p[2])
    }

    pub fn flat_box(self, b: &Block) -> Flat {
        let (p, q) = (self.flat(b.min), self.flat(b.max));
        Flat { min: [0, 1, 2].map(|k| p[k].min(q[k])), max: [0, 1, 2].map(|k| p[k].max(q[k])) }
    }

    /// The quarter turn at which a part stands here that is turned by `r` from how it was made, or `None` at any other angle.
    pub fn quarter(self, r: &Rotation) -> Option<u16> {
        let [right, up, out] = self.axes();
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        if dot(turned(r, out), out) < 1.0 - 1e-8 {
            return None;
        }
        let now = turned(r, right);
        let degrees = dot(now, up).atan2(dot(now, right)).to_degrees().rem_euclid(360.0);
        let quarters = (degrees / 90.0).round();
        ((degrees - 90.0 * quarters).abs() < SQUARE_DEG).then_some((quarters as u16 % 4) * 90)
    }
}

/// A box on a face: right, up and out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flat {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Flat {
    pub fn size(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| self.max[k] - self.min[k])
    }

    pub fn centre(&self) -> Mm {
        [0, 1].map(|k| (self.min[k] + self.max[k]) / 2.0)
    }
}

/// How one part stands on its face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub side: Side,
    /// Degrees anticlockwise: 0, 90, 180 or 270.
    pub turn: u16,
    /// Its box as it stands.
    pub flat: Flat,
}

/// `p` turned back by `turn`.
fn unturned(p: Mm, turn: u16) -> Mm {
    match turn {
        90 => [p[1], -p[0]],
        180 => [-p[0], -p[1]],
        270 => [-p[1], p[0]],
        _ => p,
    }
}

impl Pose {
    /// Width, height and depth before the turn.
    pub fn size(&self) -> [f64; 3] {
        let [w, h, d] = self.flat.size();
        if self.turn % 180 == 90 { [h, w, d] } else { [w, h, d] }
    }

    /// A place on the face, as it stands, in the part's box before its turn.
    pub fn on_part(&self, p: Mm) -> Mm {
        let (a, b) = (unturned([self.flat.min[0], self.flat.min[1]], self.turn), unturned([self.flat.max[0], self.flat.max[1]], self.turn));
        let q = unturned(p, self.turn);
        [q[0] - a[0].min(b[0]), q[1] - a[1].min(b[1])]
    }

    /// The part as it stands, seen from the cabinet's left: right is towards the door.
    pub fn from_left(&self) -> Pose {
        let (p, q) = (self.side.in_design(self.flat.min), self.side.in_design(self.flat.max));
        let block = Block { name: String::new(), min: [0, 1, 2].map(|k| p[k].min(q[k])), max: [0, 1, 2].map(|k| p[k].max(q[k])) };
        Pose { side: Side::LeftOutside, turn: 0, flat: Side::LeftOutside.flat_box(&block) }
    }

    /// The place `p` in the part's box before its turn ([`Pose::local`]), in the box of [`Pose::from_left`].
    pub fn stood(&self, [x, y, behind]: [f64; 3]) -> [f64; 3] {
        let [w, h, _] = self.size();
        let [right, up] = match self.turn {
            90 => [h - y, x],
            180 => [w - x, h - y],
            270 => [y, w - x],
            _ => [x, y],
        };
        let place = [self.flat.min[0] + right, self.flat.min[1] + up, self.flat.max[2] - behind];
        self.from_left().local(self.side.in_design(place))
    }

    /// A place in the design in the part's box before its turn.
    pub fn local(&self, p: [f64; 3]) -> [f64; 3] {
        let [right, up, out] = self.side.flat(p);
        let [x, y] = self.on_part([right, up]);
        [x, y, self.flat.max[2] - out]
    }
}
