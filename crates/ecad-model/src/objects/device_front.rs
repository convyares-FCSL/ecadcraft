//! What a device looks like on its panel beyond its size: its shape ([`DeviceShape`]) and where each connection point is printed on its
//! front ([`Seat`]).
//!
//! # Semantics
//! - All of it is typed from the datasheet's drawing or read off the device, and says nothing of its circuit.
//! - A device reads as it stands on a level rail: its top, left and right are its own, and turn with it.
//!
//! This module excludes working out where a point with no seat goes, what a shape covers, and drawing.

use serde::{Deserialize, Serialize};

use crate::geometry::units::{Mm, number_text};
use crate::objects::panel::{FacePt, Size2, read_mm, size_ok};

crate::word_enum! {
    /// An edge of a device's front.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DeviceEdge {
        Top,
        Bottom,
        Left,
        Right,
    }
}

/// Where a connection point is printed on its device's front: the edge, the row inwards from it and the place along it, from
/// the left or from the top, each counted from 1.
///
/// # Example
/// ```
/// use ecad_model::objects::device_front::{DeviceEdge, Seat};
/// let s = Seat::new(DeviceEdge::Top, 2, 4).unwrap();
/// let json = serde_json::to_string(&s).unwrap();
/// assert_eq!(json, r#"{"edge":"top","row":2,"place":4}"#);
/// assert_eq!(serde_json::from_str::<Seat>(&json).unwrap(), s);
/// assert!(serde_json::from_str::<Seat>(&json.replace('4', "0")).is_err());
/// assert!(Seat::new(DeviceEdge::Top, 9, 1).is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "Unchecked")]
pub struct Seat {
    edge: DeviceEdge,
    row: u8,
    place: u16,
}

/// A seat as it is read, before its row and place are checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unchecked {
    edge: DeviceEdge,
    row: u8,
    place: u16,
}

/// Why a seat that was read is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a seat's row is 1 to {} and its place 1 to {}", Seat::MAX_ROW, Seat::MAX_PLACE)]
pub struct SeatError;

impl TryFrom<Unchecked> for Seat {
    type Error = SeatError;

    fn try_from(s: Unchecked) -> Result<Seat, SeatError> {
        Seat::new(s.edge, s.row, s.place).ok_or(SeatError)
    }
}

impl Seat {
    /// The most rows an edge has.
    pub const MAX_ROW: u8 = 8;
    /// The most places a row has.
    pub const MAX_PLACE: u16 = 200;

    /// `None` for a row or a place out of range.
    pub fn new(edge: DeviceEdge, row: u8, place: u16) -> Option<Seat> {
        ((1..=Self::MAX_ROW).contains(&row) && (1..=Self::MAX_PLACE).contains(&place)).then_some(Seat { edge, row, place })
    }

    pub fn edge(self) -> DeviceEdge {
        self.edge
    }

    pub fn row(self) -> u8 {
        self.row
    }

    pub fn place(self) -> u16 {
        self.place
    }
}

crate::word_enum! {
    /// The kinds of shape a person picks from; a box is a device with no [`DeviceShape`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ShapeKind {
        Box,
        Round,
        Stepped,
        Custom,
    }
}

impl ShapeKind {
    /// Its name (an English key).
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Box => "Plain box",
            ShapeKind::Round => "Round",
            ShapeKind::Stepped => "Stepped",
            ShapeKind::Custom => "Custom",
        }
    }

    /// The kind `text` is the word or the name of, in any case.
    pub fn named(text: &str) -> Option<ShapeKind> {
        use crate::Word as _;
        ShapeKind::ALL.iter().copied().find(|k| [k.word(), k.label()].iter().any(|w| w.eq_ignore_ascii_case(text.trim())))
    }
}

/// The shape of a device that is not a box of its size. Every length is in mm, and a blank one is not known.
///
/// # Example
/// ```
/// use ecad_model::geometry::units::Mm;
/// use ecad_model::objects::device_front::DeviceShape;
/// let s = DeviceShape::Stepped { nose: Some(Mm(45.0)), shoulder: None };
/// assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"stepped":{"nose":45.0}}"#);
/// assert_eq!(serde_json::to_string(&DeviceShape::Round).unwrap(), r#""round""#);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DeviceShape {
    /// A circle as wide as the size.
    Round,
    /// A raised middle, as breakers and other modular devices have.
    Stepped {
        /// The height of the raised middle, which is as deep as the size.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nose: Option<Mm>,
        /// The depth above and below it, at the terminals.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shoulder: Option<Mm>,
    },
    /// 1 to [`DeviceShape::MAX_BLOCKS`] blocks.
    Custom { blocks: Vec<ShapeBlock> },
}

impl DeviceShape {
    /// The most blocks a custom shape has.
    pub const MAX_BLOCKS: usize = 8;

    pub fn kind(&self) -> ShapeKind {
        match self {
            DeviceShape::Round => ShapeKind::Round,
            DeviceShape::Stepped { .. } => ShapeKind::Stepped,
            DeviceShape::Custom { .. } => ShapeKind::Custom,
        }
    }

    /// Why it is not well formed, if it is not. Blocks that reach past the device's size are no fault: the size may have changed since.
    pub fn problem(&self) -> Option<String> {
        let ok = |v: &Option<Mm>| v.is_none_or(size_ok);
        match self {
            DeviceShape::Round => None,
            DeviceShape::Stepped { nose, shoulder } => {
                (!ok(nose) || !ok(shoulder)).then(|| "its shape's lengths must be more than 0 and at most 100000 mm".into())
            }
            DeviceShape::Custom { blocks } if !(1..=Self::MAX_BLOCKS).contains(&blocks.len()) => {
                Some(format!("its shape must have 1 to {} blocks", Self::MAX_BLOCKS))
            }
            DeviceShape::Custom { blocks } => {
                let at = |v: Mm| v.0 == 0.0 || size_ok(v);
                let good = |b: &ShapeBlock| at(b.at.x) && at(b.at.y) && size_ok(b.size.width) && size_ok(b.size.height) && ok(&b.depth);
                (!blocks.iter().all(good)).then(|| "its shape's blocks must be more than 0 and at most 100000 mm each way".into())
            }
        }
    }
}

/// A block of a custom shape: what it covers of the front, from the front's bottom-left corner, and its depth.
///
/// # Example
/// ```
/// use ecad_model::objects::device_front::ShapeBlock;
/// let b = ShapeBlock::read("45x45 at 0,22.5 depth 68").unwrap();
/// assert_eq!((b.at.y.0, b.size.width.0, b.depth.map(|d| d.0)), (22.5, 45.0, Some(68.0)));
/// assert_eq!(b.typed(), "45x45 at 0,22.5 depth 68");
/// assert_eq!(ShapeBlock::read("45x90").unwrap().typed(), "45x90 at 0,0", "in the corner, its depth not known");
/// assert!(ShapeBlock::read("45x45 at 3").is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeBlock {
    pub at: FacePt,
    pub size: Size2,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<Mm>,
}

impl ShapeBlock {
    /// `45x45 at 0,22.5 depth 68`; with no `at` it stands in the corner, and with no `depth` that is blank.
    pub fn read(text: &str) -> Option<ShapeBlock> {
        let number = |t: &str| t.trim().trim_end_matches("mm").trim().parse::<f64>().ok().filter(|v| *v == 0.0 || size_ok(Mm(*v)));
        let text = text.to_lowercase();
        let (text, depth) = match text.split_once("depth") {
            Some((rest, d)) => (rest, Some(Mm(*read_mm(d, 1)?.first()?))),
            None => (text.as_str(), None),
        };
        let (size, at) = match text.split_once("at") {
            Some((size, at)) => {
                let (x, y) = at.split_once(',')?;
                (size, FacePt::new(number(x)?, number(y)?))
            }
            None => (text, FacePt::new(0.0, 0.0)),
        };
        Some(ShapeBlock { at, size: Size2::read(size)?, depth })
    }

    /// It as it is typed.
    pub fn typed(&self) -> String {
        let n = |v: Mm| number_text(v.0, "");
        let depth = self.depth.map(|d| format!(" depth {}", n(d))).unwrap_or_default();
        format!("{}x{} at {},{}{depth}", n(self.size.width), n(self.size.height), n(self.at.x), n(self.at.y))
    }
}
