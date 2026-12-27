//! What a 3D program last said of a panel: where each device, rail, trunking run, cut-out and fitted plate stands there, and what
//! the plate and the door look like.
//!
//! # Semantics
//! - The `in_3d` of a [`PanelPlacement`](super::PanelPlacement), a [`PanelItem`](super::PanelItem) and an
//!   [`Enclosure`](super::Enclosure) is what 3D last said; the fields beside it are what ECAD says now. They are two
//!   facts even when equal: without the first, a device moved in ECAD could not be told from one moved in 3D. Changing
//!   ECAD's own values leaves `in_3d` as it is.
//! - A part view is what is seen of one part from in front of its face, or its outline from the cabinet's left
//!   ([`ShapeIn3d::from_left`]). It is kept in the project file's `assets` table
//!   as [`PART_VIEW_MEDIA`], named by the SHA-256 of its bytes, so parts with the same view name one asset. A project
//!   whose copy of one is lost still opens and saves.
//! - A device drawn in 3D as a stand-in box has a place and no [`ShapeIn3d`]: the box says nothing of the device.
//! - [`Picture::fits`] is ECAD's size of the device that the picture belongs to. While the device has another size, the
//!   picture is out of date. The one from the front and the one from the left have each their own, so a changed depth leaves the first as it is.
//!
//! This module excludes the file a 3D program writes, comparing it with the panel, and how a view is drawn.

use serde::{Deserialize, Serialize};

use super::{Axis, CutOutShape, DeviceSize, Face, FacePt, PanelItemKind, QuarterTurn, RailProfile, Size2, Size3, TrunkingType, pos_ok, size_ok};
use crate::Word;
use crate::geometry::units::{Mm, number_text};
use crate::naming::text::Text;
use crate::objects::devices::PartText;
use crate::objects::underlay::AssetHash;

/// The media type of a kept part view.
pub const PART_VIEW_MEDIA: &str = "application/vnd.ecad.part-view+json";

/// Most characters of a part's name in 3D.
pub const MAX_NAME: usize = 256;

/// A part's name in 3D.
pub type NameIn3d = Text<MAX_NAME>;

/// The fingerprint of a drawing from 3D: the SHA-256 the file gives of its own content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DrawingFingerprint(pub AssetHash);

/// The first digits of a hash, for people.
fn short(hash: &AssetHash) -> String {
    format!("{}\u{2026}", hash.hex().get(..8).unwrap_or_default())
}

fn mm(v: Mm) -> String {
    number_text(v.0, "")
}

fn at_words(at: &FacePt) -> String {
    format!("{}, {}", mm(at.x), mm(at.y))
}

fn front_words(s: &Size2) -> String {
    format!("{} \u{d7} {}", mm(s.width), mm(s.height))
}

fn part_words(part_no: Option<&PartText>) -> String {
    part_no.map_or_else(String::new, |p| format!(", part {p}"))
}

/// A picture of a device: its view, and ECAD's size of the device that it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    /// The part view, in the file's `assets` table.
    pub view: AssetHash,
    /// What ECAD's device measured, as the picture shows it, when it was taken: from the front the footprint's width and height before its turn;
    /// from the left its whole depth, behind its face too, and its height as it stands.
    pub fits: Size2,
}

/// What the model of a device is like in 3D.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeIn3d {
    /// Its size before the turn.
    pub size: DeviceSize,
    /// How far its foremost point stands from the face, outwards: what stands further out covers what is behind it.
    pub front: Mm,
    /// From in front of its face, before the turn.
    pub picture: Picture,
    /// Its outline from the cabinet's left as it stands, its turn and all, x towards the door. It belongs to [`DeviceIn3d::turn`] and
    /// [`DeviceIn3d::face`]. `None` on a wall, or when 3D gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_left: Option<Picture>,
}

impl ShapeIn3d {
    /// The part views it names: from the front, then from the left.
    pub fn views(&self) -> impl Iterator<Item = AssetHash> + use<> {
        std::iter::once(self.picture.view).chain(self.from_left.map(|p| p.view))
    }
}

/// A device as 3D last said it.
///
/// # Example
/// ```
/// use ecad_model::geometry::units::Mm;
/// use ecad_model::objects::panel::in_3d::{DeviceIn3d, Picture, ShapeIn3d};
/// use ecad_model::objects::panel::{DeviceSize, Face, FacePt, QuarterTurn, Size2};
/// let d = DeviceIn3d {
///     face: Face::Plate,
///     at: FacePt::new(102.5, 596.5),
///     turn: QuarterTurn::R0,
///     part_no: Some("CON-45-A".parse().unwrap()),
///     shape: Some(ShapeIn3d {
///         size: DeviceSize::new(45.0, 90.0, Some(75.0)),
///         front: Mm(82.5),
///         picture: Picture { view: ecad_model::objects::underlay::AssetHash([7; 32]), fits: Size2::new(45.0, 90.0) },
///         from_left: Some(Picture { view: ecad_model::objects::underlay::AssetHash([8; 32]), fits: Size2::new(75.0, 90.0) }),
///     }),
/// };
/// assert!(d.problem().is_none());
/// assert_eq!(d.words(), "on the plate at 102.5, 596.5, 45 × 90 × 75, part CON-45-A, front 82.5 mm, picture 07070707…, from the left 08080808…");
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceIn3d {
    pub face: Face,
    /// Its centre on the face.
    pub at: FacePt,
    #[serde(default, skip_serializing_if = "super::is_default")]
    pub turn: QuarterTurn,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_no: Option<PartText>,
    /// `None` for a stand-in box, which has no size of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<ShapeIn3d>,
}

impl DeviceIn3d {
    /// The part views it names; none for a stand-in box.
    pub fn views(&self) -> impl Iterator<Item = AssetHash> + use<> {
        self.shape.into_iter().flat_map(|s| s.views())
    }

    /// Why it is not well formed, if it is not: a position or size that is not a usable number.
    pub fn problem(&self) -> Option<String> {
        if !self.at.ok() || self.shape.is_some_and(|s| !pos_ok(s.front)) {
            return Some("its place in 3D must be within 100 m".into());
        }
        if self.shape.is_some_and(|s| !s.size.ok() || !s.picture.fits.ok() || s.from_left.is_some_and(|p| !p.fits.ok())) {
            return Some("its size in 3D must be more than 0 and at most 100000 mm each way".into());
        }
        None
    }

    /// `on the plate at 102.5, 596.5, 45 × 90 × 75, part CON-45-A, front 82.5 mm, picture 07070707…, from the left 08080808…`, or for a stand-in box
    /// `on the plate at 102.5, 596.5, no size, part CON-45-A`.
    pub fn words(&self) -> String {
        let turn = if self.turn == QuarterTurn::R0 { String::new() } else { format!(", turned {}", self.turn.word()) };
        let size = self.shape.map_or_else(|| "no size".to_string(), |s| s.size.words());
        let seen = self.shape.map_or_else(String::new, |s| {
            let from_left = s.from_left.map_or_else(String::new, |p| format!(", from the left {}", short(&p.view)));
            format!(", front {} mm, picture {}{from_left}", mm(s.front), short(&s.picture.view))
        });
        format!("on the {} at {}{turn}, {size}{}{seen}", self.face.name(), at_words(&self.at), part_words(self.part_no.as_ref()))
    }
}

/// A rail, trunking run, cut-out or fitted plate as 3D last said it: the same kind as the panel item it belongs to.
///
/// # Semantics
/// It holds all that ECAD asks about when the two differ, so that an answer given is not asked for again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ItemIn3d {
    Rail {
        face: Face,
        from: FacePt,
        axis: Axis,
        length: Mm,
        profile: RailProfile,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part_no: Option<PartText>,
    },
    Trunking {
        face: Face,
        from: FacePt,
        axis: Axis,
        length: Mm,
        width: Mm,
        depth: Mm,
        #[serde(rename = "type")]
        trunking_type: TrunkingType,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part_no: Option<PartText>,
    },
    CutOut {
        face: Face,
        at: FacePt,
        shape: CutOutShape,
    },
    FittedPlate {
        face: Face,
        /// Its centre.
        at: FacePt,
        size: Size2,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part_no: Option<PartText>,
    },
}

impl ItemIn3d {
    /// Why it is not well formed beside `kind`, if it is not: another kind of item, or a position or size that is not a
    /// usable number.
    pub fn problem(&self, kind: &PanelItemKind) -> Option<String> {
        let (same, usable) = match self {
            ItemIn3d::Rail { from, length, .. } => (matches!(kind, PanelItemKind::Rail { .. }), from.ok() && size_ok(*length)),
            ItemIn3d::Trunking { from, length, width, depth, .. } => {
                (matches!(kind, PanelItemKind::Trunking { .. }), from.ok() && [*length, *width, *depth].into_iter().all(size_ok))
            }
            ItemIn3d::CutOut { at, shape, .. } => (matches!(kind, PanelItemKind::CutOut { .. }), at.ok() && shape.ok()),
            ItemIn3d::FittedPlate { at, size, .. } => (matches!(kind, PanelItemKind::FittedPlate { .. }), at.ok() && size.ok()),
        };
        if !same {
            return Some("in 3D it is another kind of item".into());
        }
        (!usable).then(|| "its place in 3D must be within 100 m, and its size more than 0".into())
    }

    /// `rail ts35x7.5 450 mm on the plate from 40, 600, horizontal`.
    pub fn words(&self) -> String {
        let run = |face: &Face, from: &FacePt, axis: &Axis, part_no: &Option<PartText>| {
            format!("on the {} from {}, {}{}", face.word(), at_words(from), axis.word(), part_words(part_no.as_ref()))
        };
        match self {
            ItemIn3d::Rail { face, from, axis, length, profile, part_no } => {
                format!("rail {} {} mm {}", profile.word(), mm(*length), run(face, from, axis, part_no))
            }
            ItemIn3d::Trunking { face, from, axis, length, width, depth, trunking_type, part_no } => {
                format!("{} trunking {}x{} {} mm {}", trunking_type.name(), mm(*width), mm(*depth), mm(*length), run(face, from, axis, part_no))
            }
            ItemIn3d::CutOut { face, at, shape } => {
                let size = match shape {
                    CutOutShape::Round { diameter } => format!("\u{d8}{}", mm(*diameter)),
                    CutOutShape::Rect { width, height } => front_words(&Size2 { width: *width, height: *height }),
                };
                format!("cut-out {size} on the {} at {}", face.word(), at_words(at))
            }
            ItemIn3d::FittedPlate { face, at, size, part_no } => {
                format!("fitted plate {} on the {} at {}{}", front_words(size), face.word(), at_words(at), part_words(part_no.as_ref()))
            }
        }
    }
}

crate::word_enum! {
    /// Whether an enclosure's panel follows its 3D design.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum LinkTo3d {
        /// Update from 3D takes what changed there.
        #[default]
        Follows,
        /// The panel stays as it is.
        Detached,
    }
}

/// Why something in the 3D design is not on the panel, or is drawn plainer than asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum WhyLeftOut {
    /// No device is assigned to the part.
    NoDevice,
    /// It stands on no face.
    OffFace,
    /// All of it lies behind the door it is on, so nothing of it is seen.
    BehindDoor,
    /// One device is on two parts: neither is placed.
    UsedTwice,
    /// Its device is not in the project any more.
    NotInProject,
    /// Its device is in another enclosure now, or in none.
    OtherEnclosure,
    /// Its lines could not be made: its outline is drawn.
    TooHeavy,
    /// A rail of a profile ECAD does not have.
    UnknownProfile,
}

impl WhyLeftOut {
    /// The reason, in words.
    pub fn words(self) -> String {
        match self {
            WhyLeftOut::NoDevice => "no device assigned".into(),
            WhyLeftOut::OffFace => "on no face".into(),
            WhyLeftOut::BehindDoor => "behind the door".into(),
            WhyLeftOut::UsedTwice => "one device on two parts".into(),
            WhyLeftOut::NotInProject => "not in the project".into(),
            WhyLeftOut::OtherEnclosure => "not in this enclosure now".into(),
            WhyLeftOut::TooHeavy => "too heavy to draw in detail".into(),
            WhyLeftOut::UnknownProfile => "unknown rail profile".into(),
        }
    }
}

/// Something in the 3D design that is not on the panel, or is drawn plainer than asked, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    /// Its name in 3D, or its device's tag.
    pub name: NameIn3d,
    pub why: WhyLeftOut,
}

/// The plate or the door as 3D last said it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetIn3d {
    pub size: Size2,
    /// The part view of its outline with its holes, in the file's `assets` table.
    pub view: AssetHash,
}

/// An enclosure as 3D last said it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnclosureIn3d {
    #[serde(default, skip_serializing_if = "super::is_default")]
    pub link: LinkTo3d,
    /// The drawing last taken.
    pub taken: DrawingFingerprint,
    /// Its outer size.
    pub size: Size3,
    /// From the front of its plate to the shut door; left out when 3D could not measure it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<Mm>,
    pub plate: SheetIn3d,
    /// Its door; left out when it has none in 3D.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<SheetIn3d>,
    /// What the last update left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<LeftOut>,
}

impl EnclosureIn3d {
    /// The part views it names: the plate's, then the door's.
    pub fn views(&self) -> impl Iterator<Item = AssetHash> {
        std::iter::once(self.plate.view).chain(self.door.map(|d| d.view))
    }

    /// Why it is not well formed, if it is not: a size that is not a usable number.
    pub fn problem(&self) -> Option<String> {
        let ok = self.size.ok() && self.plate.size.ok() && self.door.is_none_or(|d| d.size.ok()) && self.room.is_none_or(size_ok);
        (!ok).then(|| "its sizes in 3D must be more than 0 and at most 100000 mm each way".into())
    }

    /// `follows 3D, drawing 9f2c11d0…, 600 × 800 × 250, plate 530 × 730, door 600 × 800, plate to door 180 mm, left out: Earth bar (no device assigned)`.
    pub fn words(&self) -> String {
        let link = match self.link {
            LinkTo3d::Follows => "follows 3D",
            LinkTo3d::Detached => "detached from 3D",
        };
        let door = self.door.map_or_else(|| "no door".to_string(), |d| format!("door {}", front_words(&d.size)));
        let mut out = format!(
            "{link}, drawing {}, {} \u{d7} {}, plate {}, {door}",
            short(&self.taken.0),
            front_words(&self.size.front()),
            mm(self.size.depth),
            front_words(&self.plate.size)
        );
        if let Some(room) = self.room {
            out.push_str(&format!(", plate to door {} mm", mm(room)));
        }
        if !self.left_out.is_empty() {
            let named: Vec<String> = self.left_out.iter().map(|l| format!("{} ({})", l.name, l.why.words())).collect();
            out.push_str(&format!(", left out: {}", named.join(", ")));
        }
        out
    }
}
