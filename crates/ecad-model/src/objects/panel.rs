//! Panel layout: enclosures, what is drawn on their faces, and where a device's footprint sits.
//!
//! # Semantics
//! - An [`Enclosure`] is the cabinet or box at one location entry (`+CP1`): its outer size, its mounting
//!   plate and its door. At most one enclosure names a location entry. Enclosures are kept in
//!   `Document.enclosures` by [`EnclosureId`], made, changed and removed by `CreateEnclosure`,
//!   `ModifyEnclosure` and `DeleteEnclosure` (the whole record before and after).
//! - A [`Face`] is the plate, or one side of the door or of a wall: inside or outside is part of its word, never worked out from a
//!   position or a name. A wall's size follows from the enclosure's ([`Enclosure::face`]). Every position on a panel layout page is a [`FacePt`]: millimetres
//!   on one face from its bottom-left corner as one sees it (an outside from outside, an inside from within), never page coordinates, so changing the page's [`Scale`]
//!   moves nothing stored.
//! - A [`PanelItem`] is something drawn on a face that is not a device: a rail, a trunking run, a cut-out,
//!   a dimension, a busbar or a fitted plate. Panel items are kept in `Document.panel_items` by [`PanelItemId`], made, changed and
//!   removed by `CreatePanelItem`, `ModifyPanelItem` and `DeletePanelItem`. Rails and trunking are straight
//!   runs along an [`Axis`]; `from` is the run's left or bottom end, on its centre line.
//! - A cut-out in the door or a wall goes through it: it is stored once, on the face it was drawn from, and is at
//!   [`Face::mirrored`] on the other.
//! - A fitted plate ([`PanelItemKind::FittedPlate`]: a gland plate, a connector plate, a side mounting plate) is a loose
//!   part screwed to a face. What stands on it (a rail, a trunking run, a cut-out, a device) names it in its `plate`, set
//!   by the person and never worked out from a position; a device on a rail names the rail alone. The opening in the wall
//!   behind it is a cut-out that names no plate.
//! - A page shows whole faces ([`Shows::Whole`]) or a part of one ([`Shows::Part`]). One page of whole faces for each enclosure is
//!   its overview, which holds the footprints of every face, also of those it does not show.
//! - A footprint is a device's representation on its enclosure's panel layout page
//!   ([`crate::Role::Footprint`], [`crate::Form::Footprint`]): its [`PanelPlacement`] says the face, the
//!   centre, the quarter turn and the rail or the fitted plate it sits on. Its outline comes from the device's [`Datasheet`].
//! - A dimension measures between two [`Anchor`]s and follows them; an anchor whose object is gone leaves
//!   the dimension in place (an orphan, which Checks lists).
//! - A busbar on a panel is where a busbar device lies: across devices side by side on one rail (a comb busbar cut to length). It
//!   names the device, the rail, what it lies across ([`BusbarEnds`]) and the edge of the devices it lies on. Its tag, size and
//!   part are the device's; its length runs from one end device's footprint to the other's, read where they are now, so it moves
//!   and stretches with them. An end device not on the rail draws no bar (Checks lists it).
//! - What a 3D program last said of a footprint, a panel item or an enclosure is kept beside ECAD's own values, in its
//!   `in_3d` ([`in_3d`]).
//! - [`Datasheet`] holds the typed values from a device's datasheet that the drawing needs: its size, how it
//!   mounts, its door cut-out, its depth behind a door or wall, where its rail is and, for a terminal strip, its pitch.
//!
//! This module excludes how a panel layout page is drawn, what Checks says about it
//! (ecad-electrical's `panel`), and the commands that edit it.

pub mod in_3d;

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::geometry::units::Mm;
use crate::naming::id::{DeviceId, EnclosureId, LocationId, PanelItemId, RepresentationId};
use crate::naming::text::Text;
use crate::objects::parts::PartLine;

/// The largest length on a panel, in millimetres (100 m): keeps sums far from overflow.
pub const MAX_MM: f64 = 100_000.0;

/// Most characters of a panel item's note.
pub const MAX_NOTE: usize = 80;

/// A panel item's note (`Fan`, `Rail 1 - motor starters`): one line, wrapped where it prints.
pub type ItemNote = Text<MAX_NOTE>;

/// Whether `v` is a usable size: a number more than 0 and at most [`MAX_MM`].
pub(crate) fn size_ok(v: Mm) -> bool {
    v.0.is_finite() && v.0 > 0.0 && v.0 <= MAX_MM
}

/// Whether `v` is a usable position: a number within ± [`MAX_MM`].
fn pos_ok(v: Mm) -> bool {
    v.0.is_finite() && v.0.abs() <= MAX_MM
}

crate::word_enum! {
    /// A face of an enclosure: the mounting plate, or one side of the door or of a wall. The back has an outside only, since the
    /// plate stands in front of its inside. Left and right are as seen from the front.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum Face {
        /// The mounting plate, seen from the front.
        #[default]
        #[strum(serialize = "plate")]
        Plate,
        #[strum(serialize = "door-outside")]
        DoorOutside,
        #[strum(serialize = "door-inside")]
        DoorInside,
        #[strum(serialize = "left-outside")]
        LeftOutside,
        #[strum(serialize = "left-inside")]
        LeftInside,
        #[strum(serialize = "right-outside")]
        RightOutside,
        #[strum(serialize = "right-inside")]
        RightInside,
        #[strum(serialize = "top-outside")]
        TopOutside,
        #[strum(serialize = "top-inside")]
        TopInside,
        #[strum(serialize = "bottom-outside")]
        BottomOutside,
        #[strum(serialize = "bottom-inside")]
        BottomInside,
        #[strum(serialize = "back-outside")]
        BackOutside,
    }
}

impl Face {
    /// Its name inside a sentence: `plate`, `door (outside)`, `right side (inside)`.
    pub fn name(self) -> &'static str {
        match self {
            Face::Plate => "plate",
            Face::DoorOutside => "door (outside)",
            Face::DoorInside => "door (inside)",
            Face::LeftOutside => "left side (outside)",
            Face::LeftInside => "left side (inside)",
            Face::RightOutside => "right side (outside)",
            Face::RightInside => "right side (inside)",
            Face::TopOutside => "top (outside)",
            Face::TopInside => "top (inside)",
            Face::BottomOutside => "bottom (outside)",
            Face::BottomInside => "bottom (inside)",
            Face::BackOutside => "back (outside)",
        }
    }

    /// Whether it is a side of the door.
    pub fn is_door(self) -> bool {
        matches!(self, Face::DoorOutside | Face::DoorInside)
    }

    /// Whether it is a side of a wall: neither the plate nor the door.
    pub fn is_wall(self) -> bool {
        self != Face::Plate && !self.is_door()
    }

    /// The other side of the same door or wall; `None` for the plate and the back, which are seen from one side.
    pub fn other_side(self) -> Option<Face> {
        match self {
            Face::Plate | Face::BackOutside => None,
            Face::DoorOutside => Some(Face::DoorInside),
            Face::DoorInside => Some(Face::DoorOutside),
            Face::LeftOutside => Some(Face::LeftInside),
            Face::LeftInside => Some(Face::LeftOutside),
            Face::RightOutside => Some(Face::RightInside),
            Face::RightInside => Some(Face::RightOutside),
            Face::TopOutside => Some(Face::TopInside),
            Face::TopInside => Some(Face::TopOutside),
            Face::BottomOutside => Some(Face::BottomInside),
            Face::BottomInside => Some(Face::BottomOutside),
        }
    }

    /// Where point `at` of this face, `size` large, is on its other side. The door and the upright walls turn over left to right.
    /// The top and the bottom turn over front to back: left stays left, as each is drawn above or below what is seen from the front.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::panel::{Face, FacePt, Size2};
    /// let side = Size2::new(210.0, 600.0);
    /// assert_eq!(Face::RightOutside.mirrored(FacePt::new(35.0, 250.0), side), FacePt::new(175.0, 250.0));
    /// assert_eq!(Face::TopOutside.mirrored(FacePt::new(35.0, 50.0), Size2::new(600.0, 210.0)), FacePt::new(35.0, 160.0));
    /// ```
    #[must_use]
    pub fn mirrored(self, at: FacePt, size: Size2) -> FacePt {
        match self {
            Face::TopOutside | Face::TopInside | Face::BottomOutside | Face::BottomInside => FacePt { x: at.x, y: Mm(size.height.0 - at.y.0) },
            _ => FacePt { x: Mm(size.width.0 - at.x.0), y: at.y },
        }
    }
}

crate::word_enum! {
    /// The direction of a straight run.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum Axis {
        #[default]
        Horizontal,
        Vertical,
    }
}

crate::word_enum! {
    /// A footprint's turn, in quarter turns anticlockwise.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum QuarterTurn {
        #[default]
        #[strum(serialize = "0")]
        R0,
        #[strum(serialize = "90")]
        R90,
        #[strum(serialize = "180")]
        R180,
        #[strum(serialize = "270")]
        R270,
    }
}

impl QuarterTurn {
    /// Whether width and height swap.
    pub fn is_sideways(self) -> bool {
        matches!(self, QuarterTurn::R90 | QuarterTurn::R270)
    }

    /// One step on the face in the way that is up on what is turned so.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::panel::QuarterTurn;
    /// assert_eq!(QuarterTurn::R0.up(), [0.0, 1.0]);
    /// assert_eq!(QuarterTurn::R90.up(), [-1.0, 0.0]);
    /// ```
    pub fn up(self) -> [f64; 2] {
        match self {
            QuarterTurn::R0 => [0.0, 1.0],
            QuarterTurn::R90 => [-1.0, 0.0],
            QuarterTurn::R180 => [0.0, -1.0],
            QuarterTurn::R270 => [1.0, 0.0],
        }
    }

    /// The next quarter turn anticlockwise.
    pub fn next(self) -> QuarterTurn {
        match self {
            QuarterTurn::R0 => QuarterTurn::R90,
            QuarterTurn::R90 => QuarterTurn::R180,
            QuarterTurn::R180 => QuarterTurn::R270,
            QuarterTurn::R270 => QuarterTurn::R0,
        }
    }
}

crate::word_enum! {
    /// A panel layout page's scale, `1:n`, from a fixed list.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum Scale {
        #[strum(serialize = "1:1")]
        S1,
        #[strum(serialize = "1:2")]
        S2,
        #[strum(serialize = "1:2.5")]
        S2_5,
        #[default]
        #[strum(serialize = "1:4")]
        S4,
        #[strum(serialize = "1:5")]
        S5,
        #[strum(serialize = "1:10")]
        S10,
        #[strum(serialize = "1:20")]
        S20,
    }
}

impl Scale {
    /// `n` of `1:n`: face millimetres per paper millimetre.
    pub fn n(self) -> f64 {
        match self {
            Scale::S1 => 1.0,
            Scale::S2 => 2.0,
            Scale::S2_5 => 2.5,
            Scale::S4 => 4.0,
            Scale::S5 => 5.0,
            Scale::S10 => 10.0,
            Scale::S20 => 20.0,
        }
    }
}

crate::word_enum! {
    /// A DIN rail's profile. Its width is 35 or 15 mm.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum RailProfile {
        #[default]
        #[strum(serialize = "ts35x7.5")]
        Ts35x7_5,
        #[strum(serialize = "ts35x15")]
        Ts35x15,
        #[strum(serialize = "ts15")]
        Ts15,
    }
}

impl RailProfile {
    /// Its width across the run.
    pub fn width(self) -> Mm {
        match self {
            RailProfile::Ts35x7_5 | RailProfile::Ts35x15 => Mm(35.0),
            RailProfile::Ts15 => Mm(15.0),
        }
    }

    /// How far its front stands from what it is screwed to: a device on it starts there.
    pub fn height(self) -> Mm {
        match self {
            RailProfile::Ts35x7_5 => Mm(7.5),
            RailProfile::Ts35x15 => Mm(15.0),
            RailProfile::Ts15 => Mm(5.5),
        }
    }
}

crate::word_enum! {
    /// What a fitted plate is for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum PlateUse {
        /// Cable glands go through it.
        #[default]
        Gland,
        /// Connectors are mounted in it.
        Connector,
        /// Devices, rails and trunking are mounted on it.
        Mounting,
    }
}

impl PlateUse {
    /// Its name inside a sentence: `gland plate`, `connector plate`, `side mounting plate`.
    pub fn name(self) -> &'static str {
        match self {
            PlateUse::Gland => "gland plate",
            PlateUse::Connector => "connector plate",
            PlateUse::Mounting => "side mounting plate",
        }
    }
}

/// The name typed for a trunking type of one's own.
pub type TrunkingTypeName = crate::objects::styles::StyleName;

/// A trunking run's type: a built-in one, or a name of one's own. It is words only: nothing is drawn or checked by it.
///
/// Its text form, for a command: the built-in's word (`slotted`), or `custom:` and the name.
///
/// # Example
/// ```
/// use ecad_model::objects::panel::TrunkingType;
/// let own = TrunkingType::parse("custom:Halogen-free").unwrap();
/// assert_eq!((own.to_string().as_str(), own.name()), ("custom:Halogen-free", "Halogen-free"));
/// assert_eq!(serde_json::to_string(&own).unwrap(), r#"{"custom":"Halogen-free"}"#);
/// assert_eq!(serde_json::to_string(&TrunkingType::Tray).unwrap(), r#""tray""#);
/// // A built-in's own name is that built-in, and a name with nothing before it is no type.
/// assert_eq!(TrunkingType::parse("custom:Closed"), Some(TrunkingType::Closed));
/// assert_eq!(TrunkingType::parse("Halogen-free"), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrunkingType {
    #[default]
    Slotted,
    Closed,
    Tray,
    /// A name of one's own.
    Custom(TrunkingTypeName),
}

impl TrunkingType {
    /// Before the name of a type of one's own, in its text form.
    pub const CUSTOM: &str = "custom:";
    /// The built-in types, in the order a list shows them.
    pub const BUILT_IN: [TrunkingType; 3] = [TrunkingType::Slotted, TrunkingType::Closed, TrunkingType::Tray];

    /// The word of a built-in type; `None` for one's own.
    pub fn word(&self) -> Option<&'static str> {
        match self {
            TrunkingType::Slotted => Some("slotted"),
            TrunkingType::Closed => Some("closed"),
            TrunkingType::Tray => Some("tray"),
            TrunkingType::Custom(_) => None,
        }
    }

    /// Its name: the built-in's word, or one's own name.
    pub fn name(&self) -> &str {
        match self {
            TrunkingType::Custom(name) => name.as_str(),
            built_in => built_in.word().unwrap_or_default(),
        }
    }

    /// The type of text form `text`, a word in any case; `None` for a word that is no built-in and for a name that is empty, too
    /// long or not one line.
    pub fn parse(text: &str) -> Option<TrunkingType> {
        let t = text.trim();
        let built_in = |w: &str| TrunkingType::BUILT_IN.into_iter().find(|k| k.word().is_some_and(|x| x.eq_ignore_ascii_case(w)));
        match t.get(..Self::CUSTOM.len()).filter(|p| p.eq_ignore_ascii_case(Self::CUSTOM)) {
            Some(p) => {
                let name = t.get(p.len()..)?.trim();
                built_in(name).or_else(|| TrunkingTypeName::new(name).ok().map(TrunkingType::Custom))
            }
            None => built_in(t),
        }
    }
}

impl std::fmt::Display for TrunkingType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TrunkingType::Custom(name) => write!(f, "{}{name}", Self::CUSTOM),
            built_in => f.write_str(built_in.name()),
        }
    }
}

crate::word_enum! {
    /// How a device mounts.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Mounting {
        /// On a DIN rail.
        Rail,
        /// Screwed to the plate.
        Plate,
        /// In the door.
        Door,
        /// In or on a wall: a side, the top, the bottom or the back.
        Wall,
        /// Not on this enclosure at all (in the field): never asked for on a face.
        Elsewhere,
    }
}

crate::word_enum! {
    /// A point of a face, a panel item or a footprint that a dimension can measure from.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ItemPoint {
        /// A run's left or bottom end.
        Start,
        /// A run's right or top end.
        End,
        /// The centre (a run's centre line at its middle).
        Centre,
        /// The left edge's midpoint.
        Left,
        /// The right edge's midpoint.
        Right,
        /// The bottom edge's midpoint.
        Bottom,
        /// The top edge's midpoint.
        Top,
        #[strum(serialize = "bottom-left")]
        BottomLeft,
        #[strum(serialize = "bottom-right")]
        BottomRight,
        #[strum(serialize = "top-left")]
        TopLeft,
        #[strum(serialize = "top-right")]
        TopRight,
    }
}

crate::word_enum! {
    /// The side of the cabinet a depth view looks from, left and right as seen from the front.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DepthFrom {
        /// The door is at the right of the view.
        Left,
        /// The door is at the left of the view.
        Right,
    }
}

/// One view of an enclosure that a panel layout page may show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum View {
    /// A whole face.
    Face(Face),
    /// The cabinet cut open, seen from one side: the plate, the door and what stands on both. It is worked out from the other views;
    /// nothing is placed in one.
    Depth(DepthFrom),
}

impl View {
    /// Every view, in the order a page has them from left to right, as the cabinet opens out. The top and the bottom stand above
    /// and below: the insides at the plate, the outsides at the door.
    pub const ALL: [View; 14] = [
        View::Depth(DepthFrom::Left),
        View::Face(Face::LeftInside),
        View::Face(Face::TopInside),
        View::Face(Face::Plate),
        View::Face(Face::BottomInside),
        View::Face(Face::RightInside),
        View::Depth(DepthFrom::Right),
        View::Face(Face::DoorInside),
        View::Face(Face::LeftOutside),
        View::Face(Face::TopOutside),
        View::Face(Face::DoorOutside),
        View::Face(Face::BottomOutside),
        View::Face(Face::RightOutside),
        View::Face(Face::BackOutside),
    ];

    /// The face it shows; `None` for a depth view.
    pub fn face(self) -> Option<Face> {
        match self {
            View::Face(f) => Some(f),
            View::Depth(_) => None,
        }
    }

    /// Its word in a file and a command: the face's, or `depth-left` and `depth-right`.
    pub fn word(self) -> &'static str {
        match self {
            View::Face(f) => crate::Word::word(f),
            View::Depth(DepthFrom::Left) => "depth-left",
            View::Depth(DepthFrom::Right) => "depth-right",
        }
    }

    fn bit(self) -> u16 {
        View::ALL.iter().position(|v| *v == self).map_or(0, |i| 1 << i)
    }
}

impl Serialize for View {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl<'de> Deserialize<'de> for View {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let words = || View::ALL.map(View::word);
        let found = View::ALL.into_iter().find(|v| v.word() == text);
        found.ok_or_else(|| serde::de::Error::custom(crate::naming::words::unknown_word_message(&text, "View", &words())))
    }
}

/// A set of views, written as the list of their words in the order of [`View::ALL`].
///
/// # Example
/// ```
/// use ecad_model::objects::panel::{Face, View, ViewSet};
/// let set: ViewSet = [Face::RightOutside, Face::Plate].into_iter().map(View::Face).collect();
/// assert_eq!(serde_json::to_string(&set).unwrap(), r#"["plate","right-outside"]"#);
/// assert!(set.has(View::Face(Face::Plate)) && !set.has(View::Face(Face::DoorOutside)));
/// assert_eq!(serde_json::from_str::<ViewSet>(r#"["right-outside","plate"]"#).unwrap(), set);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ViewSet(u16);

impl ViewSet {
    /// Whether it has `v`.
    pub fn has(self, v: View) -> bool {
        self.0 & v.bit() != 0
    }

    /// It with `v`, or without it.
    #[must_use]
    pub fn with(self, v: View, on: bool) -> ViewSet {
        ViewSet(if on { self.0 | v.bit() } else { self.0 & !v.bit() })
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// How many views it has.
    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    /// Its views, in the order of [`View::ALL`].
    pub fn iter(self) -> impl Iterator<Item = View> {
        View::ALL.into_iter().filter(move |v| self.has(*v))
    }
}

impl FromIterator<View> for ViewSet {
    fn from_iter<I: IntoIterator<Item = View>>(views: I) -> ViewSet {
        views.into_iter().fold(ViewSet::default(), |s, v| s.with(v, true))
    }
}

impl Serialize for ViewSet {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for ViewSet {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Vec::<View>::deserialize(d)?.into_iter().collect())
    }
}

impl schemars::JsonSchema for ViewSet {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ViewSet".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "array", "items": {"type": "string", "enum": View::ALL.map(View::word)}})
    }
}

crate::word_enum! {
    /// Whether a view prints the list of cables entering its enclosure in its side column.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum CableEntry {
        /// Printed (the default; `newpage` makes a rail's detail page with it hidden).
        #[default]
        Shown,
        /// Not printed.
        Hidden,
    }
}

crate::word_enum! {
    /// How the devices that have a picture from 3D or a shape are drawn on a view.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum DeviceDetail {
        /// By the page's scale: outlines alone where the lines would run together.
        #[default]
        Automatic,
        /// Always with their lines.
        On,
        /// Outlines alone.
        Off,
    }
}

/// The smallest scale at which [`DeviceDetail::Automatic`] draws a picture's inner lines, 1:n. At a smaller one the screws of a
/// contactor are under a millimetre wide on paper and a terminal strip closes up to a dark block.
const LINES_TO: f64 = 5.0;

impl DeviceDetail {
    /// Whether a picture is drawn with its inner lines at `scale`.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::panel::{DeviceDetail, Scale};
    /// assert!(DeviceDetail::Automatic.has_lines(Scale::S5) && !DeviceDetail::Automatic.has_lines(Scale::S10));
    /// assert!(DeviceDetail::On.has_lines(Scale::S20) && !DeviceDetail::Off.has_lines(Scale::S1));
    /// ```
    #[must_use]
    pub fn has_lines(self, scale: Scale) -> bool {
        match self {
            DeviceDetail::Automatic => scale.n() <= LINES_TO,
            DeviceDetail::On => true,
            DeviceDetail::Off => false,
        }
    }
}

crate::word_enum! {
    /// The corner of a face that its holes are dimensioned from, as one sees the face.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum FaceCorner {
        #[strum(serialize = "bottom-left")]
        BottomLeft,
        #[strum(serialize = "bottom-right")]
        BottomRight,
        #[strum(serialize = "top-left")]
        TopLeft,
        #[strum(serialize = "top-right")]
        TopRight,
    }
}

impl FaceCorner {
    pub fn is_right(self) -> bool {
        matches!(self, FaceCorner::BottomRight | FaceCorner::TopRight)
    }

    pub fn is_top(self) -> bool {
        matches!(self, FaceCorner::TopLeft | FaceCorner::TopRight)
    }
}

/// The part of its face a cropped page shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Crop {
    /// A rectangle round rail `PanelItemId` and the devices on it, drawn from the rail where it is now.
    Rail(PanelItemId),
    /// A band of the face across its whole width holding rails `first` to `last` (and anything between them): from
    /// halfway to what the next rail above holds to halfway to what the next rail below holds (its bar and devices), or
    /// the face's edge; worked out from the rails where they are now, so a moved or resized rail moves the band.
    Rails { first: PanelItemId, last: PanelItemId },
    /// A fixed rectangle of the face, face millimetres.
    Rect { lo: FacePt, hi: FacePt },
}

/// What of its enclosure a panel layout page shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Shows {
    /// Whole faces, each with its caption. `overview`: this page holds the footprints of every face of the enclosure, also of those
    /// it does not show. Each enclosure has one such page.
    Whole {
        views: ViewSet,
        #[serde(default, skip_serializing_if = "is_default")]
        overview: bool,
    },
    /// A part of one face.
    Part { face: Face, crop: Crop },
    /// The drilling drawing of one fitted plate by itself.
    Plate(PanelItemId),
}

/// What a drilling drawing shows the holes of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drilled {
    Face(Face),
    /// A fitted plate, by itself.
    Plate(PanelItemId),
}

impl Default for Shows {
    /// The overview with the plate and the outside of the door.
    fn default() -> Shows {
        Shows::Whole { views: [Face::Plate, Face::DoorOutside].into_iter().map(View::Face).collect(), overview: true }
    }
}

/// What one panel layout page shows of its enclosure: the overview with the plate and the door unless it says otherwise. An
/// enclosure may have several pages (the overview, one for its walls, and a detail page for each rail, say), each at its own scale.
/// `cable_entry` says whether it prints the cable-entry list, and `device_detail` how devices with a picture from 3D are drawn.
/// `holes_from` makes a page of one whole face its drilling drawing: the face with its holes alone, dimensioned from that corner. The
/// page of a fitted plate is always one, and always has a corner.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelView {
    #[serde(default, skip_serializing_if = "is_default")]
    pub shows: Shows,
    #[serde(default, skip_serializing_if = "is_default")]
    pub cable_entry: CableEntry,
    #[serde(default, skip_serializing_if = "is_default")]
    pub device_detail: DeviceDetail,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holes_from: Option<FaceCorner>,
}

// A view's corners are numbers ([`PanelView::problem`] refuses any other), so equality is total.
impl Eq for PanelView {}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl PanelView {
    /// The part `crop` of `face`, with no cable-entry list.
    pub fn part(face: Face, crop: Crop) -> PanelView {
        PanelView { shows: Shows::Part { face, crop }, cable_entry: CableEntry::Hidden, ..PanelView::default() }
    }

    /// The drilling drawing of fitted plate `plate` from its corner `from`.
    pub fn of_plate(plate: PanelItemId, from: FaceCorner) -> PanelView {
        PanelView { shows: Shows::Plate(plate), cable_entry: CableEntry::Hidden, holes_from: Some(from), ..PanelView::default() }
    }

    /// Whether it is its enclosure's overview.
    pub fn is_overview(&self) -> bool {
        matches!(self.shows, Shows::Whole { overview: true, .. })
    }

    /// The whole faces it shows; `None` for a part of one and for a fitted plate.
    pub fn views(&self) -> Option<ViewSet> {
        match self.shows {
            Shows::Whole { views, .. } => Some(views),
            Shows::Part { .. } | Shows::Plate(_) => None,
        }
    }

    /// What it is the drilling drawing of, and the corner its holes are dimensioned from. `None` while it shows several faces, or a
    /// part of one.
    pub fn drilling(&self) -> Option<(Drilled, FaceCorner)> {
        let of = match self.shows {
            Shows::Whole { views, .. } => Drilled::Face(views.iter().next().filter(|_| views.len() == 1)?.face()?),
            Shows::Part { .. } => return None,
            Shows::Plate(plate) => Drilled::Plate(plate),
        };
        Some((of, self.holes_from?))
    }

    /// The fitted plate it is the drilling drawing of.
    pub fn plate(&self) -> Option<PanelItemId> {
        match self.shows {
            Shows::Plate(plate) => Some(plate),
            Shows::Whole { .. } | Shows::Part { .. } => None,
        }
    }

    /// The part of a face it shows; `None` for whole faces and for a fitted plate.
    pub fn crop(&self) -> Option<Crop> {
        match self.shows {
            Shows::Whole { .. } | Shows::Plate(_) => None,
            Shows::Part { crop, .. } => Some(crop),
        }
    }

    /// Whether it shows `face`, whole or in part. The page of a fitted plate shows no face: only the plate's holes.
    pub fn shows_face(&self, face: Face) -> bool {
        match self.shows {
            Shows::Whole { views, .. } => views.has(View::Face(face)),
            Shows::Part { face: f, .. } => f == face,
            Shows::Plate(_) => false,
        }
    }

    /// Whether it shows a depth view.
    pub fn shows_depth(&self) -> bool {
        self.views().is_some_and(|v| v.iter().any(|v| v.face().is_none()))
    }

    /// Whether every field is its default (left out of the page's record).
    pub fn is_default(&self) -> bool {
        *self == PanelView::default()
    }

    /// Why it is not well formed, if it is not: no view at all, a rectangle crop with an empty or unusable rectangle, a band of
    /// rails naming one rail twice, or a fitted plate's page with no corner.
    pub fn problem(&self) -> Option<&'static str> {
        match self.shows {
            Shows::Plate(_) if self.holes_from.is_none() => Some("the page of a fitted plate has its holes dimensioned from a corner"),
            Shows::Whole { views, .. } if views.is_empty() => Some("a panel layout page shows at least one view"),
            Shows::Part { crop: Crop::Rails { first, last }, .. } if first == last => {
                Some("a band of rails names two rails; one rail is a rail crop")
            }
            Shows::Part { crop: Crop::Rect { lo, hi }, .. } if !(lo.ok() && hi.ok() && hi.x.0 > lo.x.0 && hi.y.0 > lo.y.0) => {
                Some("a view's rectangle needs a low corner below and left of its high corner, within 100 m")
            }
            _ => None,
        }
    }
}

/// A point on a face: millimetres from the face's bottom-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FacePt {
    pub x: Mm,
    pub y: Mm,
}

impl FacePt {
    pub const fn new(x: f64, y: f64) -> FacePt {
        FacePt { x: Mm(x), y: Mm(y) }
    }

    fn ok(&self) -> bool {
        pos_ok(self.x) && pos_ok(self.y)
    }
}

/// Millimetre numbers typed as `45x90x75` (`x`, `X`, `×` or `*` between them, spaces allowed): exactly `n`
/// of them, each more than 0 and at most 100 000 mm; `None` when the text does not read so.
///
/// # Example
/// ```
/// use ecad_model::objects::panel::{CutOutShape, Size3, read_mm};
/// assert_eq!(read_mm("45 x 90\u{d7}75", 3), Some(vec![45.0, 90.0, 75.0]));
/// assert_eq!(read_mm("45x90", 3), None);
/// assert_eq!(Size3::read("45x90x75"), Some(Size3::new(45.0, 90.0, 75.0)));
/// assert!(matches!(CutOutShape::read("22.5"), Some(CutOutShape::Round { .. })));
/// assert!(matches!(CutOutShape::read("92x92"), Some(CutOutShape::Rect { .. })));
/// ```
pub fn read_mm(text: &str, n: usize) -> Option<Vec<f64>> {
    let v: Vec<f64> = text
        .split(['x', 'X', '\u{d7}', '*'])
        .map(|t| t.trim().trim_end_matches("mm").trim().parse::<f64>().ok().filter(|v| size_ok(Mm(*v))))
        .collect::<Option<Vec<f64>>>()?;
    (v.len() == n).then_some(v)
}

/// A width and height.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Size2 {
    pub width: Mm,
    pub height: Mm,
}

impl Size2 {
    pub const fn new(width: f64, height: f64) -> Size2 {
        Size2 { width: Mm(width), height: Mm(height) }
    }

    /// `60x80` ([`read_mm`]).
    pub fn read(text: &str) -> Option<Size2> {
        let v = read_mm(text, 2)?;
        Some(Size2::new(v[0], v[1]))
    }

    fn ok(&self) -> bool {
        size_ok(self.width) && size_ok(self.height)
    }
}

/// A width, height and depth.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Size3 {
    pub width: Mm,
    pub height: Mm,
    pub depth: Mm,
}

impl Size3 {
    pub const fn new(width: f64, height: f64, depth: f64) -> Size3 {
        Size3 { width: Mm(width), height: Mm(height), depth: Mm(depth) }
    }

    /// `45x90x75` ([`read_mm`]).
    pub fn read(text: &str) -> Option<Size3> {
        let v = read_mm(text, 3)?;
        Some(Size3::new(v[0], v[1], v[2]))
    }

    fn ok(&self) -> bool {
        size_ok(self.width) && size_ok(self.height) && size_ok(self.depth)
    }

    /// Its front: width and height.
    pub fn front(&self) -> Size2 {
        Size2 { width: self.width, height: self.height }
    }
}

/// A device's size from its datasheet: width and height, and its depth when it is known (a front view gives none;
/// the panel layout needs only the front, a 3D model the depth too).
///
/// # Example
/// ```
/// use ecad_model::objects::panel::DeviceSize;
/// assert_eq!(DeviceSize::read("45x90"), Some(DeviceSize::new(45.0, 90.0, None)));
/// assert_eq!(DeviceSize::read("45x90x75"), Some(DeviceSize::new(45.0, 90.0, Some(75.0))));
/// assert_eq!(DeviceSize::new(45.0, 90.0, None).words(), "45 \u{d7} 90 \u{d7} \u{2014}");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeviceSize {
    pub width: Mm,
    pub height: Mm,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<Mm>,
}

impl From<Size3> for DeviceSize {
    fn from(s: Size3) -> Self {
        DeviceSize { width: s.width, height: s.height, depth: Some(s.depth) }
    }
}

impl DeviceSize {
    pub fn new(width: f64, height: f64, depth: Option<f64>) -> DeviceSize {
        DeviceSize { width: Mm(width), height: Mm(height), depth: depth.map(Mm) }
    }

    /// `45x90x75`, or `45x90` with no depth ([`read_mm`]).
    pub fn read(text: &str) -> Option<DeviceSize> {
        if let Some(v) = read_mm(text, 3) {
            return Some(DeviceSize::new(v[0], v[1], Some(v[2])));
        }
        read_mm(text, 2).map(|v| DeviceSize::new(v[0], v[1], None))
    }

    fn ok(&self) -> bool {
        size_ok(self.width) && size_ok(self.height) && self.depth.is_none_or(size_ok)
    }

    /// Its front: width and height.
    pub fn front(&self) -> Size2 {
        Size2 { width: self.width, height: self.height }
    }

    /// Width, height and depth, when it has a depth.
    pub fn whole(&self) -> Option<Size3> {
        self.depth.map(|d| Size3 { width: self.width, height: self.height, depth: d })
    }

    /// `45 × 90 × 75`; a depth not known is `—`.
    pub fn words(&self) -> String {
        let n = |v: Mm| crate::geometry::units::number_text(v.0, "");
        format!("{} \u{d7} {} \u{d7} {}", n(self.width), n(self.height), self.depth.map_or_else(|| "\u{2014}".to_string(), n))
    }

    /// As typed: `45x90x75`, or `45x90` with no depth.
    pub fn typed(&self) -> String {
        let n = |v: Mm| crate::geometry::units::number_text(v.0, "");
        match self.depth {
            Some(d) => format!("{}x{}x{}", n(self.width), n(self.height), n(d)),
            None => format!("{}x{}", n(self.width), n(self.height)),
        }
    }
}

/// The cabinet or box at one location entry (stored intent).
///
/// # Example
/// ```
/// use ecad_model::objects::panel::{Enclosure, Size2, Size3};
/// let e = Enclosure::new(ecad_model::LocationId(1), Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0));
/// assert!(e.problem().is_none());
/// let json = serde_json::to_string(&e).unwrap();
/// assert!(json.contains(r#""door":{"width":600.0,"height":800.0}"#), "{json}");
/// assert!(serde_json::from_str::<Enclosure>(&json.replace("\"door\"", "\"lid\"")).is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enclosure {
    /// The location entry it is.
    pub location: LocationId,
    /// Its outer size.
    pub size: Size3,
    /// Its mounting plate.
    pub plate: Size2,
    /// Its door; `None` for an enclosure without one.
    pub door: Option<Size2>,
    /// From the front of the plate to the shut door, by the enclosure's datasheet: the room inside. `None` while nobody typed it;
    /// then nothing on the plate is judged against the door.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<Mm>,
    /// Its degree of protection with the door shut, by its datasheet. No check goes by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_rating: Option<crate::objects::devices::IpCode>,
    /// Its own part, for the BOM ([`PartLine`]: every field may be blank).
    #[serde(default, skip_serializing_if = "PartLine::is_blank")]
    pub part: PartLine,
    /// Its heat conditions, once any is typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heat: Option<crate::objects::power::EnclosureHeat>,
    /// Its values of an enclosure's user fields; left out while it has none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub user: crate::objects::user::UserValues,
    /// What 3D last said of it; left out until a drawing from 3D is taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_3d: Option<Box<in_3d::EnclosureIn3d>>,
}

impl Enclosure {
    /// An enclosure at `location` of outer size `size` with plate `plate` and a door the size of its front.
    pub fn new(location: LocationId, size: Size3, plate: Size2) -> Enclosure {
        Enclosure {
            location,
            size,
            plate,
            door: Some(size.front()),
            room: None,
            ip_rating: None,
            part: PartLine::default(),
            heat: None,
            user: Default::default(),
            in_3d: None,
        }
    }

    /// The part views its `in_3d` names.
    pub fn views(&self) -> impl Iterator<Item = crate::objects::underlay::AssetHash> {
        self.in_3d.iter().flat_map(|d| d.views())
    }

    /// The size of `face` as one sees it, if the enclosure has it: a wall's follows from the outer size.
    pub fn face(&self, face: Face) -> Option<Size2> {
        let Size3 { width, height, depth } = self.size;
        match face {
            Face::Plate => Some(self.plate),
            Face::DoorOutside | Face::DoorInside => self.door,
            Face::LeftOutside | Face::LeftInside | Face::RightOutside | Face::RightInside => Some(Size2 { width: depth, height }),
            Face::TopOutside | Face::TopInside | Face::BottomOutside | Face::BottomInside => Some(Size2 { width, height: depth }),
            Face::BackOutside => Some(self.size.front()),
        }
    }

    /// Why it is not well formed, if it is not: a size that is not a number more than 0 and at most 100 m.
    pub fn problem(&self) -> Option<String> {
        if !self.size.ok() {
            return Some("its outer size must be more than 0 and at most 100000 mm each way".into());
        }
        if !self.plate.ok() {
            return Some("its plate must be more than 0 and at most 100000 mm each way".into());
        }
        if self.door.is_some_and(|d| !d.ok()) {
            return Some("its door must be more than 0 and at most 100000 mm each way".into());
        }
        if self.room.is_some_and(|r| !size_ok(r)) {
            return Some("its plate to door must be more than 0 and at most 100000 mm".into());
        }
        self.heat.as_ref().and_then(|h| h.problem()).or_else(|| self.in_3d.as_ref().and_then(|d| d.problem()))
    }
}

/// A cut-out's shape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CutOutShape {
    Rect { width: Mm, height: Mm },
    Round { diameter: Mm },
}

impl CutOutShape {
    fn ok(&self) -> bool {
        match self {
            CutOutShape::Rect { width, height } => size_ok(*width) && size_ok(*height),
            CutOutShape::Round { diameter } => size_ok(*diameter),
        }
    }

    /// `22.5` (round, its diameter) or `92x92` (a rectangle) ([`read_mm`]).
    pub fn read(text: &str) -> Option<CutOutShape> {
        if let Some(v) = read_mm(text, 1) {
            return Some(CutOutShape::Round { diameter: Mm(v[0]) });
        }
        let v = read_mm(text, 2)?;
        Some(CutOutShape::Rect { width: Mm(v[0]), height: Mm(v[1]) })
    }

    /// Its bounding width and height.
    pub fn extent(&self) -> Size2 {
        match *self {
            CutOutShape::Rect { width, height } => Size2 { width, height },
            CutOutShape::Round { diameter } => Size2 { width: diameter, height: diameter },
        }
    }
}

/// What a dimension measures from or to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Anchor {
    /// A face's corner, edge midpoint or centre.
    Face { face: Face, point: ItemPoint },
    /// A run's end or centre line, a cut-out's centre or edge.
    Item { item: PanelItemId, point: ItemPoint },
    /// A footprint's corner, edge midpoint or centre.
    Footprint { rep: RepresentationId, point: ItemPoint },
}

/// What a panel item is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PanelItemKind {
    /// A DIN rail run.
    Rail {
        from: FacePt,
        length: Mm,
        axis: Axis,
        profile: RailProfile,
        #[serde(default, skip_serializing_if = "PartLine::is_blank")]
        part: PartLine,
    },
    /// A wiring duct run.
    Trunking {
        from: FacePt,
        length: Mm,
        axis: Axis,
        width: Mm,
        depth: Mm,
        #[serde(rename = "type")]
        trunking_type: TrunkingType,
        #[serde(default, skip_serializing_if = "PartLine::is_blank")]
        part: PartLine,
    },
    /// A hole drawn by hand, by its centre.
    CutOut { at: FacePt, shape: CutOutShape },
    /// A dimension between two anchors, its line `offset` from the measured points.
    Dimension { a: Anchor, b: Anchor, axis: Axis, offset: Mm },
    /// Where busbar device `device` lies: across devices on rail `rail`, on `edge` of them; its length is theirs, read from
    /// their footprints.
    Busbar {
        device: DeviceId,
        rail: PanelItemId,
        #[serde(default, skip_serializing_if = "is_default")]
        ends: BusbarEnds,
        #[serde(default, skip_serializing_if = "is_default")]
        edge: BusbarEdge,
    },
    /// A loose plate fitted to the face, by its centre, its size as seen on the face.
    FittedPlate {
        #[serde(rename = "use")]
        usage: PlateUse,
        at: FacePt,
        size: Size2,
        #[serde(default, skip_serializing_if = "PartLine::is_blank")]
        part: PartLine,
    },
}

/// What a busbar on a panel lies across.
///
/// # Example
/// ```
/// use ecad_model::DeviceId;
/// use ecad_model::objects::panel::BusbarEnds;
/// assert_eq!(serde_json::to_string(&BusbarEnds::Auto).unwrap(), r#""auto""#);
/// let picked = BusbarEnds::Between { from: DeviceId(1), to: DeviceId(2) };
/// assert!(serde_json::to_string(&picked).unwrap().starts_with(r#"{"between":{"from":"#));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum BusbarEnds {
    /// From the first to the last device on its rail that its runs join.
    #[default]
    Auto,
    /// From one picked device to another, in either order.
    Between { from: DeviceId, to: DeviceId },
}

crate::word_enum! {
    /// The edge of the devices a busbar lies on. On an upright rail the top is their right edge and the bottom their left one,
    /// as they lie turned a quarter.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum BusbarEdge {
        #[default]
        Top,
        Bottom,
    }
}

/// Something drawn on a face that is not a device (stored intent).
///
/// # Example
/// ```
/// use ecad_model::objects::panel::{Axis, Face, FacePt, PanelItem, PanelItemKind, RailProfile};
/// use ecad_model::geometry::units::Mm;
/// let rail = PanelItem {
///     enclosure: ecad_model::EnclosureId(1),
///     face: Face::Plate,
///     note: None,
///     plate: None,
///     in_3d: None,
///     kind: PanelItemKind::Rail { from: FacePt::new(20.0, 600.0), length: Mm(500.0), axis: Axis::Horizontal, profile: RailProfile::Ts35x7_5, part: Default::default() },
/// };
/// assert!(rail.problem().is_none());
/// let json = serde_json::to_string(&rail).unwrap();
/// assert!(json.contains(r#""rail":{"from":{"x":20.0,"y":600.0},"length":500.0,"axis":"horizontal","profile":"ts35x7.5"}"#), "{json}");
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelItem {
    /// The enclosure it is in.
    pub enclosure: EnclosureId,
    /// The face it is on.
    pub face: Face,
    pub kind: PanelItemKind,
    /// Its note (`Rail 1 - motor starters`), printed beside a view of it with a leader. A dimension's is printed on its line in
    /// place of the length it measures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<ItemNote>,
    /// The fitted plate it stands on: one on the same face of the same enclosure. Only a rail, a trunking run and a cut-out
    /// stand on one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<PanelItemId>,
    /// What 3D last said of it; left out for one 3D never held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_3d: Option<in_3d::ItemIn3d>,
}

impl PanelItem {
    /// Whether it is a rail.
    pub fn is_rail(&self) -> bool {
        matches!(self.kind, PanelItemKind::Rail { .. })
    }

    /// Whether it is a fitted plate.
    pub fn is_fitted_plate(&self) -> bool {
        matches!(self.kind, PanelItemKind::FittedPlate { .. })
    }

    /// Whether it can stand on a fitted plate: a rail, a trunking run or a cut-out.
    pub fn stands_on_plates(&self) -> bool {
        matches!(self.kind, PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. } | PanelItemKind::CutOut { .. })
    }

    /// The busbar device it is the place of, if it is one's.
    pub fn busbar(&self) -> Option<DeviceId> {
        match self.kind {
            PanelItemKind::Busbar { device, .. } => Some(device),
            _ => None,
        }
    }

    /// Whether it is a dimension.
    pub fn is_dimension(&self) -> bool {
        matches!(self.kind, PanelItemKind::Dimension { .. })
    }

    /// Why it is not well formed, if it is not: a position or size that is not a usable number.
    pub fn problem(&self) -> Option<String> {
        match &self.kind {
            PanelItemKind::Rail { from, length, .. } => {
                if !from.ok() || !size_ok(*length) {
                    return Some("a rail needs a start within 100 m and a length more than 0 and at most 100000 mm".into());
                }
            }
            PanelItemKind::Trunking { from, length, width, depth, .. } => {
                if !from.ok() || !size_ok(*length) || !size_ok(*width) || !size_ok(*depth) {
                    return Some("a trunking run needs a start within 100 m and a length, width and depth more than 0".into());
                }
            }
            PanelItemKind::CutOut { at, shape, .. } => {
                if !at.ok() || !shape.ok() {
                    return Some("a cut-out needs a centre within 100 m and a size more than 0".into());
                }
            }
            PanelItemKind::Dimension { offset, .. } => {
                if !pos_ok(*offset) {
                    return Some("a dimension's offset must be a number within 100 m".into());
                }
            }
            PanelItemKind::Busbar { .. } => {}
            PanelItemKind::FittedPlate { at, size, .. } => {
                if !at.ok() || !size_ok(size.width) || !size_ok(size.height) {
                    return Some("a fitted plate needs a centre within 100 m and a size more than 0".into());
                }
            }
        }
        if self.plate.is_some() && !self.stands_on_plates() {
            return Some("only a rail, a trunking run and a cut-out stand on a fitted plate".into());
        }
        self.in_3d.as_ref().and_then(|d| d.problem(&self.kind))
    }
}

/// Where a footprint sits: the data of [`crate::Form::Footprint`].
///
/// # Semantics
/// `at` is the footprint's centre on `face`; `turn` turns its outline; `rail`, when set, is a rail of the
/// same enclosure and face that the footprint sits on. Where the device or its symbol says where the rail is on it ([`Datasheet::rail_at`]),
/// only the place along the rail is read from `at`: across it the front stands as that value has it ([`crate::Document::middle_of`]).
/// `plate`, when set, a fitted plate of the same enclosure and face it
/// sits on. It never has both: a device on a rail is where its rail is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelPlacement {
    pub face: Face,
    pub at: FacePt,
    #[serde(default, skip_serializing_if = "is_r0")]
    pub turn: QuarterTurn,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<PanelItemId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<PanelItemId>,
    /// What 3D last said of the device; left out for one 3D never held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_3d: Option<Box<in_3d::DeviceIn3d>>,
}

fn is_r0(t: &QuarterTurn) -> bool {
    *t == QuarterTurn::R0
}

impl PanelPlacement {
    /// `on the plate at 100, 600`, and what 3D last said: `on the plate at 100, 600; in 3D on the plate at 110, 600, …`.
    pub fn words(&self) -> String {
        let n = |v: Mm| crate::geometry::units::number_text(v.0, "");
        let own = format!("on the {} at {}, {}", self.face.name(), n(self.at.x), n(self.at.y));
        match &self.in_3d {
            Some(d) => format!("{own}; in 3D {}", d.words()),
            None => own,
        }
    }

    /// Whether its centre is a usable position, and what 3D said of it well formed.
    pub fn is_valid(&self) -> bool {
        self.at.ok() && self.in_3d.as_ref().is_none_or(|d| d.problem().is_none())
    }
}

/// The typed values from a device's datasheet that the drawing needs. Each is optional; the record leaves out
/// what is not set and the whole struct while empty.
///
/// # Semantics
/// - `size` is the whole assembled device, front width × height as mounted, and depth.
/// - A terminal strip's footprint is its positions × `pitch` wide and `size`'s height high; `pitch` is set
///   only on a terminal strip.
///
/// # Example
/// ```
/// use ecad_model::objects::panel::{Datasheet, DeviceSize, Mounting};
/// let d = Datasheet { size: Some(DeviceSize::new(45.0, 90.0, Some(75.0))), mounting: Some(Mounting::Rail), ..Datasheet::default() };
/// assert_eq!(serde_json::to_string(&d).unwrap(), r#"{"size":{"width":45.0,"height":90.0,"depth":75.0},"mounting":"rail"}"#);
/// assert!(Datasheet::default().is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Merge3)]
#[serde(deny_unknown_fields)]
pub struct Datasheet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<DeviceSize>,
    /// Its shape within its size; none is a box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<crate::objects::device_front::DeviceShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounting: Option<Mounting>,
    /// Where the rail is on a device that stands on one: how far its centre line is above the lower edge of the front, as mounted. None is the
    /// middle of the height. It is kept, and says nothing, while it is not less than the height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "rail above the lower edge")]
    pub rail_at: Option<Mm>,
    /// The door hole it needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "cut-out")]
    pub cut_out: Option<CutOutShape>,
    /// How far a device that goes through a door or a wall reaches behind it: the installation depth. 0 is a device with nothing
    /// behind; its `size`'s depth is what stands in front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "depth behind")]
    pub behind: Option<Mm>,
    /// A terminal strip's width per position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<Mm>,
    /// Its power values: dissipation, currents, efficiency, derating, fan or heater, diversity group.
    #[serde(default, skip_serializing_if = "crate::objects::power::PowerValues::is_empty")]
    #[merge(nested)]
    pub power: crate::objects::power::PowerValues,
}

/// Whether a rail `rail` above the lower edge of a front of `size` is behind it.
pub(crate) fn rail_is_behind(rail: Mm, size: &DeviceSize) -> bool {
    rail.0 > 0.0 && rail.0 < size.height.0
}

impl Datasheet {
    /// Whether nothing is set (left out of the device's record).
    pub fn is_empty(&self) -> bool {
        *self == Datasheet::default()
    }

    /// How far the middle of the front is above the centre line of its rail, as the device reads. `None` while nobody said where the rail is, while
    /// the height is not known, and where the rail would not be behind the front.
    pub fn middle_above_rail(&self) -> Option<f64> {
        let (rail, size) = (self.rail_at?, self.size?);
        rail_is_behind(rail, &size).then(|| size.height.0 / 2.0 - rail.0)
    }

    /// Why it is not well formed, if it is not: a size that is not a number more than 0 and at most 100 m.
    pub fn problem(&self) -> Option<String> {
        if self.size.is_some_and(|s| !s.ok()) {
            return Some("its size must be more than 0 and at most 100000 mm each way".into());
        }
        if self.rail_at.is_some_and(|r| !size_ok(r)) {
            return Some("its rail must be more than 0 and at most 100000 mm above its lower edge".into());
        }
        if let Some(why) = self.shape.as_ref().and_then(|s| s.problem()) {
            return Some(why);
        }
        if self.cut_out.is_some_and(|c| !c.ok()) {
            return Some("its cut-out must be more than 0 and at most 100000 mm".into());
        }
        if self.behind.is_some_and(|b| b.0 != 0.0 && !size_ok(b)) {
            return Some("its depth behind must be 0 to 100000 mm".into());
        }
        if self.pitch.is_some_and(|p| !size_ok(p)) {
            return Some("its pitch must be more than 0 and at most 100000 mm".into());
        }
        self.power.problem()
    }
}
