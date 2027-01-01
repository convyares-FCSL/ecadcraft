//! What a symbol says of the device it draws on a panel ([`PanelSide`]), and which drawing a symbol is made for ([`DrawnFor`]).
//!
//! # Semantics
//! - The values are those of a device's datasheet, in its types: a device says its own first, and its symbol what it leaves blank
//!   ([`crate::Document::sheet_of`]). Nothing of a symbol is copied onto a device.
//! - Each is blank until a person says it: a size is never made up.
//! - The blocks of a symbol's custom shape are for the size the symbol says. On a device that is as high and as deep and has another width
//!   they are made wider or narrower with it; on one of another height or depth, or with no size of the symbol's, they say nothing and the
//!   device is a plain box.
//!
//! This module excludes drawing a front, and which symbol of a device is asked.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geometry::point::PointKey;
use crate::geometry::units::Mm;
use crate::objects::device_front::{DeviceShape, Seat, ShapeBlock};
use crate::objects::panel::{Axis, CutOutShape, Datasheet, DeviceSize, FacePt, Mounting, PanelItemKind, PanelPlacement, Size2, rail_is_behind};

crate::word_enum! {
    /// The kind of drawing a symbol is made for. Said by whoever draws it, and never worked out from its group or its name.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum DrawnFor {
        /// A wiring diagram with every wire. Left out of the file.
        #[default]
        Schematic,
        /// A drawing where one line stands for a whole circuit.
        SingleLine,
        /// The layout of a panel.
        Panel,
    }
}

impl DrawnFor {
    pub fn is_schematic(&self) -> bool {
        *self == DrawnFor::Schematic
    }
}

/// How the device a symbol draws stands on a panel: each value is left out while nobody has said it.
///
/// # Example
/// ```
/// use ecad_model::objects::panel::{DeviceSize, Mounting};
/// use ecad_model::objects::panel_side::PanelSide;
/// let side = PanelSide { size: Some(DeviceSize::new(45.0, 90.0, None)), mounting: Some(Mounting::Rail), ..PanelSide::default() };
/// assert_eq!(serde_json::to_string(&side).unwrap(), r#"{"size":{"width":45.0,"height":90.0},"mounting":"rail"}"#);
/// assert!(PanelSide::default().is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelSide {
    /// The whole device, front width × height as mounted, and how far it stands out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<DeviceSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounting: Option<Mounting>,
    /// Its shape within its size; none is a box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<DeviceShape>,
    /// Where the rail is on a device that stands on one: how far its centre line is above the lower edge of the front. None is the middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail_at: Option<Mm>,
    /// The hole it needs in a door or a wall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_out: Option<CutOutShape>,
    /// How far it reaches behind that door or wall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<Mm>,
    /// Where each of its connection points is printed on the front.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seats: BTreeMap<PointKey, Seat>,
}

impl PanelSide {
    /// Whether it says nothing (left out of the symbol's record).
    pub fn is_empty(&self) -> bool {
        *self == PanelSide::default()
    }

    fn says_a_value(&self) -> bool {
        let PanelSide { size, mounting, shape, rail_at, cut_out, behind, seats: _ } = self;
        size.is_some() || mounting.is_some() || shape.is_some() || rail_at.is_some() || cut_out.is_some() || behind.is_some()
    }

    /// Why it is not well formed for a symbol with the connection points `keys`, if it is not.
    pub fn problem(&self, keys: &[PointKey]) -> Option<String> {
        // Its rail is set by itself, as one that is not behind the front is not handed on.
        if let Some(why) = (Datasheet { rail_at: self.rail_at, ..self.with(&Datasheet::default()).into_owned() }).problem() {
            return Some(why);
        }
        if let Some((rail, size)) = self.rail_at.zip(self.size).filter(|(r, s)| !rail_is_behind(*r, s)) {
            return Some(format!("its rail is {rail} mm above its lower edge, and it is {} mm high: the rail must be lower than that", size.height));
        }
        if let Some(k) = self.seats.keys().find(|k| !keys.contains(k)) {
            return Some(format!("it gives terminal {k} a place, and the symbol has no such terminal"));
        }
        let mut taken: BTreeMap<Seat, &PointKey> = BTreeMap::new();
        for (k, s) in &self.seats {
            if let Some(other) = taken.insert(*s, k) {
                return Some(format!("terminals {other} and {k} have one place"));
            }
        }
        None
    }

    /// `own` with what it leaves blank as this says it.
    pub fn with<'a>(&self, own: &'a Datasheet) -> Cow<'a, Datasheet> {
        let size = own.size.or(self.size);
        // That of a symbol is for the height the symbol has in mind: on a device that is lower than that it says nothing.
        let rail_at = own.rail_at.or(self.rail_at.filter(|r| size.is_none_or(|s| rail_is_behind(*r, &s))));
        let shape = own.shape.clone().or_else(|| self.shape_for(own.size));
        let is_said = (own.size.is_some() || self.size.is_none())
            && (own.mounting.is_some() || self.mounting.is_none())
            && own.shape == shape
            && own.rail_at == rail_at
            && (own.cut_out.is_some() || self.cut_out.is_none())
            && (own.behind.is_some() || self.behind.is_none());
        if is_said {
            return Cow::Borrowed(own);
        }
        Cow::Owned(Datasheet {
            size,
            mounting: own.mounting.or(self.mounting),
            shape,
            rail_at,
            cut_out: own.cut_out.or(self.cut_out),
            behind: own.behind.or(self.behind),
            ..own.clone()
        })
    }

    /// Its shape on a device whose own size is `own`: the blocks of a custom one fitted to that, or none that would leave part of it out.
    fn shape_for(&self, own: Option<DeviceSize>) -> Option<DeviceShape> {
        let (Some(DeviceShape::Custom { blocks }), Some(own)) = (&self.shape, own) else { return self.shape.clone() };
        let size = self.size.filter(|s| (s.height, s.depth) == (own.height, own.depth))?;
        let fitted = |v: Mm| Mm(v.0 * own.width.0 / size.width.0);
        let fit =
            |b: &ShapeBlock| ShapeBlock { at: FacePt { x: fitted(b.at.x), ..b.at }, size: Size2 { width: fitted(b.size.width), ..b.size }, ..*b };
        Some(DeviceShape::Custom { blocks: blocks.iter().map(fit).collect() })
    }
}

impl crate::Document {
    /// What the symbols of device `d` say of it on a panel: its own symbol, else the first one placed of it that says a value. `None` where none
    /// does, and for a terminal strip, which is as long as its positions: one terminal's size says nothing of it.
    pub fn panel_side_of(&self, d: crate::DeviceId) -> Option<&PanelSide> {
        let device = self.devices().get(&d)?;
        if matches!(device.device_type, crate::DeviceType::TerminalStrip(_)) {
            return None;
        }
        let own = device.definition.and_then(|id| self.definitions().get(&id));
        let placed = self.representations_of(crate::Subject::Device(d)).filter_map(|(_, r)| self.rep_definition(r));
        own.into_iter().chain(placed).map(|def| &*def.panel).find(|side| side.says_a_value())
    }

    /// The datasheet values of device `d` as a panel uses them: what it says itself, and where that is blank what its symbol says.
    pub fn sheet_of(&self, d: crate::DeviceId) -> Option<Cow<'_, Datasheet>> {
        let own = &*self.devices().get(&d)?.datasheet;
        Some(self.panel_side_of(d).map_or(Cow::Borrowed(own), |side| side.with(own)))
    }

    /// Where the middle of the front of device `d` is on its face at `place`: the one place that says how a front stands to its rail.
    ///
    /// On a rail the front stands across it as the device or its symbol says ([`Datasheet::rail_at`]), and `place` gives the place along the rail.
    /// Without a rail, while nobody said it, and for a device that lies across its rail instead of along it, it is `place`'s own centre.
    pub fn middle_of(&self, d: crate::DeviceId, place: &PanelPlacement) -> FacePt {
        self.off_rail(d, place).map_or(place.at, |(on, [x, y])| FacePt::new(on.x.0 + x, on.y.0 + y))
    }

    /// The point where device `d` at `place` is clipped to its rail, on the rail's centre line, where it is known how the front stands to it;
    /// else `place`'s own centre.
    pub fn clip_of(&self, d: crate::DeviceId, place: &PanelPlacement) -> FacePt {
        self.off_rail(d, place).map_or(place.at, |(on, _)| on)
    }

    /// The point of the rail's centre line that `place` is at, and the way from there to the middle of the front.
    fn off_rail(&self, d: crate::DeviceId, place: &PanelPlacement) -> Option<(FacePt, [f64; 2])> {
        let PanelItemKind::Rail { from, axis, .. } = self.panel_items().get(&place.rail?)?.kind else { return None };
        if (axis == Axis::Vertical) != place.turn.is_sideways() {
            return None;
        }
        let up = self.sheet_of(d)?.middle_above_rail()?;
        let on = match axis {
            Axis::Horizontal => FacePt { x: place.at.x, y: from.y },
            Axis::Vertical => FacePt { x: from.x, y: place.at.y },
        };
        Some((on, place.turn.up().map(|way| way * up)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::device_front::DeviceEdge;

    fn key(k: &str) -> PointKey {
        PointKey::Def(k.to_string())
    }

    #[test]
    fn a_device_says_its_own_first() {
        let side = PanelSide { size: Some(DeviceSize::new(45.0, 90.0, None)), mounting: Some(Mounting::Rail), ..PanelSide::default() };
        let own = Datasheet { size: Some(DeviceSize::new(54.0, 80.0, None)), ..Datasheet::default() };
        let both = side.with(&own);
        assert_eq!((both.size, both.mounting), (own.size, Some(Mounting::Rail)));
        let all = Datasheet { mounting: Some(Mounting::Plate), ..own };
        assert!(matches!(side.with(&all), Cow::Borrowed(_)), "nothing is blank, so nothing is copied");
    }

    #[test]
    fn a_rail_is_behind_the_front_or_says_nothing() {
        let size = |h: f64| Some(DeviceSize::new(18.0, h, None));
        let side = PanelSide { size: size(90.0), rail_at: Some(Mm(50.0)), ..PanelSide::default() };
        assert_eq!((side.problem(&[]), side.with(&Datasheet::default()).middle_above_rail()), (None, Some(-5.0)));
        // A lower device than the symbol's: the symbol's rail is not behind it, and a value of its own is.
        let low = Datasheet { size: size(40.0), ..Datasheet::default() };
        assert_eq!(side.with(&low).rail_at, None);
        assert_eq!(side.with(&Datasheet { rail_at: Some(Mm(10.0)), ..low }).middle_above_rail(), Some(10.0));
        // Nothing is made up of a height nobody said.
        let no_size = PanelSide { size: None, ..side.clone() };
        assert_eq!((no_size.problem(&[]), no_size.with(&Datasheet::default()).middle_above_rail()), (None, None));
        for bad in [0.0, -1.0, 90.0, f64::NAN] {
            assert!(PanelSide { rail_at: Some(Mm(bad)), ..side.clone() }.problem(&[]).is_some_and(|w| w.contains("rail")), "{bad}");
        }
        let blank = PanelSide { rail_at: None, ..side };
        assert_eq!(blank.with(&Datasheet::default()).middle_above_rail(), None);
    }

    #[test]
    fn a_step_of_the_symbol_is_the_devices_until_it_has_a_shape_of_its_own() {
        let stepped = DeviceShape::Stepped { nose: Some(Mm(45.0)), shoulder: Some(Mm(44.0)) };
        let side = PanelSide { shape: Some(stepped.clone()), ..PanelSide::default() };
        assert_eq!(side.with(&Datasheet::default()).shape, Some(stepped));
        let round = Datasheet { shape: Some(DeviceShape::Round), ..Datasheet::default() };
        assert_eq!(side.with(&round).shape, Some(DeviceShape::Round));
        let bad = PanelSide { shape: Some(DeviceShape::Stepped { nose: Some(Mm(0.0)), shoulder: None }), ..PanelSide::default() };
        assert!(bad.problem(&[]).unwrap().contains("shape"));
    }

    #[test]
    fn blocks_of_the_symbol_cover_a_device_of_another_width_or_say_nothing() {
        let block = |x: f64, w: f64, d: f64| ShapeBlock { at: FacePt::new(x, 0.0), size: Size2::new(w, 90.0), depth: Some(Mm(d)) };
        let custom = |blocks: &[ShapeBlock]| Some(DeviceShape::Custom { blocks: blocks.to_vec() });
        let size = |w, h, d| Some(DeviceSize::new(w, h, d));
        let side =
            PanelSide { size: size(18.0, 90.0, Some(70.0)), shape: custom(&[block(0.0, 18.0, 44.0), block(0.0, 9.0, 70.0)]), ..PanelSide::default() };
        let on = |side: &PanelSide, size| side.with(&Datasheet { size, ..Datasheet::default() }).shape.clone();
        assert_eq!(on(&side, None), side.shape);
        assert_eq!(on(&side, side.size), side.shape);
        assert_eq!(on(&side, size(54.0, 90.0, Some(70.0))), custom(&[block(0.0, 54.0, 44.0), block(0.0, 27.0, 70.0)]));
        assert_eq!(on(&side, size(9.0, 90.0, Some(70.0))), custom(&[block(0.0, 9.0, 44.0), block(0.0, 4.5, 70.0)]));
        for other in [size(54.0, 100.0, Some(70.0)), size(18.0, 90.0, Some(60.0)), size(18.0, 90.0, None)] {
            assert_eq!(on(&side, other), None, "{other:?}");
        }
        assert_eq!(on(&PanelSide { size: None, ..side.clone() }, side.size), None, "blocks of no size fit nothing");
        let own = Datasheet { size: size(54.0, 100.0, None), shape: Some(DeviceShape::Round), ..Datasheet::default() };
        assert_eq!(side.with(&own).shape, Some(DeviceShape::Round));
    }

    #[test]
    fn a_place_is_for_one_terminal_that_is_there() {
        let seat = Seat::new(DeviceEdge::Top, 1, 1).unwrap();
        let of = |keys: &[&str]| PanelSide { seats: keys.iter().map(|k| (key(k), seat)).collect(), ..PanelSide::default() };
        let points = [key("1"), key("2")];
        assert_eq!(of(&["1"]).problem(&points), None);
        assert!(of(&["3"]).problem(&points).unwrap().contains("no such terminal"));
        assert!(of(&["1", "2"]).problem(&points).unwrap().contains("one place"));
    }
}
