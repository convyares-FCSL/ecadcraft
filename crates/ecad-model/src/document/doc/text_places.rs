//! Where a symbol's own texts go: its tag and its connection point labels ([`TextPlaces`], a representation's
//! `texts`).
//!
//! A text with no stored place takes its symbol's default: a starter's default anchor, else the automatic
//! placement. A stored place is an anchor around the symbol (or around the point, for a label) or a point with a
//! justification, both in the symbol's own frame, so the place turns and mirrors with the symbol. The text itself
//! reads upright, or upwards when its stored rotation is a quarter turn ([`TextTurn`]), whatever its symbol's turn.
//!
//! Excludes: what the text says, its style and the show rules of the text styles (the look), and the placement
//! itself (ecad-electrical).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geometry::geom::Pt;
use crate::geometry::point::PointKey;
use crate::naming::words::Word;

use super::drawing::{TextHAlign, TextVAlign};

crate::word_enum! {
    /// One of eight places around a symbol (or a point), in the symbol's own frame: north is up before the
    /// symbol is turned.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Compass8 {
        N,
        Ne,
        E,
        Se,
        S,
        Sw,
        W,
        Nw,
    }
}

impl Compass8 {
    /// Its direction as a step of -1, 0 or 1 on each axis (y up).
    pub fn step(self) -> (i8, i8) {
        match self {
            Compass8::N => (0, 1),
            Compass8::Ne => (1, 1),
            Compass8::E => (1, 0),
            Compass8::Se => (1, -1),
            Compass8::S => (0, -1),
            Compass8::Sw => (-1, -1),
            Compass8::W => (-1, 0),
            Compass8::Nw => (-1, 1),
        }
    }

    /// The anchor nearest to the direction `(dx, dy)`; `None` for no direction.
    pub fn nearest(dx: f64, dy: f64) -> Option<Compass8> {
        if !(dx.is_finite() && dy.is_finite()) || (dx == 0.0 && dy == 0.0) {
            return None;
        }
        // Eighths of a turn from east, counter-clockwise.
        let eighth = (dy.atan2(dx) / std::f64::consts::FRAC_PI_4).round().rem_euclid(8.0);
        Some(match eighth as u8 {
            0 => Compass8::E,
            1 => Compass8::Ne,
            2 => Compass8::N,
            3 => Compass8::Nw,
            4 => Compass8::W,
            5 => Compass8::Sw,
            6 => Compass8::S,
            _ => Compass8::Se,
        })
    }

    /// The justification of a text placed at this anchor: it starts away from what it is beside (`E`: left middle,
    /// `N`: centre bottom, `SW`: right top).
    pub fn justify(self) -> Justify {
        let (dx, dy) = self.step();
        let h = match dx {
            1 => TextHAlign::Left,
            -1 => TextHAlign::Right,
            _ => TextHAlign::Center,
        };
        let v = match dy {
            1 => TextVAlign::Bottom,
            -1 => TextVAlign::Top,
            _ => TextVAlign::Middle,
        };
        Justify::of(h, v)
    }
}

crate::word_enum! {
    /// A text's justification: where its alignment point is, left, centre or right, then top, middle or bottom.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Justify {
        #[strum(serialize = "lt")]
        LeftTop,
        #[strum(serialize = "ct")]
        CentreTop,
        #[strum(serialize = "rt")]
        RightTop,
        #[strum(serialize = "lm")]
        LeftMiddle,
        #[strum(serialize = "cm")]
        CentreMiddle,
        #[strum(serialize = "rm")]
        RightMiddle,
        #[strum(serialize = "lb")]
        LeftBottom,
        #[strum(serialize = "cb")]
        CentreBottom,
        #[strum(serialize = "rb")]
        RightBottom,
    }
}

impl Justify {
    /// The justification of these alignments (a baseline counts as bottom).
    pub fn of(h: TextHAlign, v: TextVAlign) -> Justify {
        use Justify as J;
        use TextHAlign as H;
        use TextVAlign as V;
        match (h, v) {
            (H::Left, V::Top) => J::LeftTop,
            (H::Center, V::Top) => J::CentreTop,
            (H::Right, V::Top) => J::RightTop,
            (H::Left, V::Middle) => J::LeftMiddle,
            (H::Center, V::Middle) => J::CentreMiddle,
            (H::Right, V::Middle) => J::RightMiddle,
            (H::Left, V::Bottom | V::Baseline) => J::LeftBottom,
            (H::Center, V::Bottom | V::Baseline) => J::CentreBottom,
            (H::Right, V::Bottom | V::Baseline) => J::RightBottom,
        }
    }

    /// Its horizontal and vertical alignment.
    pub fn align(self) -> (TextHAlign, TextVAlign) {
        use Justify as J;
        use TextHAlign as H;
        use TextVAlign as V;
        match self {
            J::LeftTop => (H::Left, V::Top),
            J::CentreTop => (H::Center, V::Top),
            J::RightTop => (H::Right, V::Top),
            J::LeftMiddle => (H::Left, V::Middle),
            J::CentreMiddle => (H::Center, V::Middle),
            J::RightMiddle => (H::Right, V::Middle),
            J::LeftBottom => (H::Left, V::Bottom),
            J::CentreBottom => (H::Center, V::Bottom),
            J::RightBottom => (H::Right, V::Bottom),
        }
    }

    /// Its two-letter code in capitals (`LT`, `CM`).
    pub fn code(self) -> String {
        self.word().to_ascii_uppercase()
    }
}

/// How a text is turned on the page: upright (reads left to right) or a quarter turn counter-clockwise (reads
/// upwards, bottom to top). Never upside down, whatever its symbol's turn. Written as degrees: `0` or `90`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TextTurn {
    #[default]
    Upright,
    Quarter,
}

impl TextTurn {
    /// Its degrees, counter-clockwise: 0 or 90.
    pub fn degrees(self) -> u16 {
        match self {
            TextTurn::Upright => 0,
            TextTurn::Quarter => 90,
        }
    }

    /// The turn of `d` degrees, if it is 0 or 90.
    pub fn of_degrees(d: u16) -> Option<TextTurn> {
        match d {
            0 => Some(TextTurn::Upright),
            90 => Some(TextTurn::Quarter),
            _ => None,
        }
    }

    /// Its angle in radians, counter-clockwise.
    pub fn radians(self) -> f64 {
        match self {
            TextTurn::Upright => 0.0,
            TextTurn::Quarter => std::f64::consts::FRAC_PI_2,
        }
    }

    /// The nearest turn to `radians` on the page that reads upright or upwards (a slot drawn at 270° reads upwards).
    pub fn nearest(radians: f64) -> TextTurn {
        let q = radians.rem_euclid(std::f64::consts::PI);
        if (q - std::f64::consts::FRAC_PI_2).abs() < std::f64::consts::FRAC_PI_4 { TextTurn::Quarter } else { TextTurn::Upright }
    }

    /// Whether it is upright.
    pub fn is_upright(&self) -> bool {
        *self == TextTurn::Upright
    }
}

impl Serialize for TextTurn {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u16(self.degrees())
    }
}

impl<'de> Deserialize<'de> for TextTurn {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = u16::deserialize(d)?;
        TextTurn::of_degrees(n).ok_or_else(|| serde::de::Error::custom(format!("a text turn is 0 or 90 degrees, not {n}")))
    }
}

impl schemars::JsonSchema for TextTurn {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TextTurn".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "integer", "enum": [0, 90]})
    }
}

/// Where a text goes.
///
/// # Semantics
/// - `Anchor`: beside the symbol (a tag) or its point (a label) on that side, justified away from it
///   ([`Compass8::justify`]); the side turns and mirrors with the symbol.
/// - `At`: at a point in the symbol's own frame with that justification on the page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    Anchor(Compass8),
    At { at: Pt, justify: Justify },
}

impl Place {
    /// Whether its values are usable (a finite point).
    pub fn is_finite(&self) -> bool {
        match self {
            Place::Anchor(_) => true,
            Place::At { at, .. } => at.is_finite(),
        }
    }
}

/// One text's stored place and whether it is shown.
///
/// # Semantics
/// `place: None` keeps the default place. `shown: false` hides the text on the page and in print; it is still
/// listed (reports, the wire list, search, the page's texts). `shown: true` leaves it to the show rules of the text
/// styles. `rotation` turns the text on the page; a tag turns with its description and part number lines. Left out
/// of records: an unset place, `shown` while true, and an upright rotation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextPlace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    #[serde(default = "shown", skip_serializing_if = "is_shown")]
    pub shown: bool,
    #[serde(default, skip_serializing_if = "TextTurn::is_upright")]
    pub rotation: TextTurn,
}

fn shown() -> bool {
    true
}

fn is_shown(b: &bool) -> bool {
    *b
}

impl Default for TextPlace {
    fn default() -> Self {
        TextPlace { place: None, shown: true, rotation: TextTurn::Upright }
    }
}

impl TextPlace {
    /// Whether it says nothing a default does not (no place, shown, upright).
    pub fn is_default(&self) -> bool {
        self.place.is_none() && self.shown && self.rotation.is_upright()
    }
}

/// A symbol's stored text places: its tag's, its rating's (a fuse terminal's position rating), and its connection point
/// labels' by the point's key in the symbol definition.
///
/// # Example
/// ```
/// use ecad_model::{Compass8, Place, PointKey, TextPlace, TextPlaces, TextTurn};
/// let mut t = TextPlaces::default();
/// assert!(t.is_empty());
/// t.tag = Some(TextPlace { place: Some(Place::Anchor(Compass8::N)), shown: true, rotation: TextTurn::Quarter });
/// t.labels.insert(PointKey::def("A1"), TextPlace { shown: false, ..TextPlace::default() });
/// let json = serde_json::to_string(&t).unwrap();
/// assert_eq!(json, r#"{"tag":{"place":{"anchor":"n"},"rotation":90},"labels":{"A1":{"shown":false}}}"#);
/// assert_eq!(serde_json::from_str::<TextPlaces>(&json).unwrap(), t);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextPlaces {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<TextPlace>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<PointKey, TextPlace>,
    /// The rating's place, where the symbol shows one (a fuse terminal: its position's rating).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<TextPlace>,
    /// The place of the text under a contact that says where its coil is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<TextPlace>,
}

impl TextPlaces {
    /// Whether nothing is stored.
    pub fn is_empty(&self) -> bool {
        self.tag.is_none() && self.labels.is_empty() && self.rating.is_none() && self.reference.is_none()
    }

    /// The label place of the point keyed `key`.
    pub fn label(&self, key: &PointKey) -> Option<&TextPlace> {
        self.labels.get(key)
    }

    /// Set the tag's place (`None` or a default one removes it).
    pub fn set_tag(&mut self, t: Option<TextPlace>) {
        self.tag = t.filter(|t| !t.is_default());
    }

    /// Set the rating's place (`None` or a default one removes it).
    pub fn set_rating(&mut self, t: Option<TextPlace>) {
        self.rating = t.filter(|t| !t.is_default());
    }

    /// Set the reference's place (`None` or a default one removes it).
    pub fn set_reference(&mut self, t: Option<TextPlace>) {
        self.reference = t.filter(|t| !t.is_default());
    }

    /// Set the label place of the point keyed `key` (`None` or a default one removes it).
    pub fn set_label(&mut self, key: PointKey, t: Option<TextPlace>) {
        match t.filter(|t| !t.is_default()) {
            Some(t) => {
                self.labels.insert(key, t);
            }
            None => {
                self.labels.remove(&key);
            }
        }
    }

    /// Whether every stored place is usable.
    pub fn is_finite(&self) -> bool {
        self.tag
            .iter()
            .chain(self.rating.iter())
            .chain(self.reference.iter())
            .chain(self.labels.values())
            .all(|t| t.place.is_none_or(|p| p.is_finite()))
    }
}
