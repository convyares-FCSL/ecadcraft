//! Where each device, each fitted plate and each component of rails or trunking is located: on which of the twelve faces.
//!
//! # Semantics
//! - A location is kept and not worked out: it is what the person chose, or what `auto-locate` measured. Until then a device or a fitted
//!   plate is on the face ECADCraft had it on at the last import, and rails, trunking and a device with no place are on the mounting plate.
//! - A device's and a fitted plate's is kept in the plugin's own data in the design, by its id, so it stays when it gets another part. That of
//!   rails or trunking is on their component, `ecad.location`, with `ecad.located_by` when a person chose it.
//! - One set by hand is never changed by `auto-locate`.
//! - It is kept, and given as a parameter, by the word both files have for the face.
//!
//! Excludes: measuring where something stands (`standing`) and the entries that set a location (`locate`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::facing::Side;
use crate::record;

/// Where the plugin's document keeps the locations.
const KEY: &str = "locations";
/// The properties of a component of rails or trunking.
pub(crate) const AT: &str = "ecad.location";
pub(crate) const BY: &str = "ecad.located_by";
const HAND: &str = "hand";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Location {
    pub(crate) side: Side,
    pub(crate) is_by_hand: bool,
}

/// What the list calls `side`: short, as a column of a panel 350 points wide has room for some ten letters.
pub(crate) fn name(side: Side) -> &'static str {
    match side {
        Side::Plate => "Plate",
        Side::DoorOutside => "Door out",
        Side::DoorInside => "Door in",
        Side::LeftOutside => "Left out",
        Side::LeftInside => "Left in",
        Side::RightOutside => "Right out",
        Side::RightInside => "Right in",
        Side::TopOutside => "Top out",
        Side::TopInside => "Top in",
        Side::BottomOutside => "Bottom out",
        Side::BottomInside => "Bottom in",
        Side::BackOutside => "Back out",
    }
}

/// `on the mounting plate`, as a sentence says it.
pub(crate) fn on(side: Side) -> &'static str {
    match side {
        Side::Plate => "on the mounting plate",
        Side::DoorOutside => "on the outside of the door",
        Side::DoorInside => "on the inside of the door",
        Side::LeftOutside => "on the outside of the left side",
        Side::LeftInside => "on the inside of the left side",
        Side::RightOutside => "on the outside of the right side",
        Side::RightInside => "on the inside of the right side",
        Side::TopOutside => "on the outside of the top",
        Side::TopInside => "on the inside of the top",
        Side::BottomOutside => "on the outside of the bottom",
        Side::BottomInside => "on the inside of the bottom",
        Side::BackOutside => "on the outside of the back",
    }
}

impl Location {
    /// On the mounting plate, chosen by nobody.
    pub(crate) const PLATE: Location = Location { side: Side::Plate, is_by_hand: false };

    /// That of a component with `properties`.
    pub(crate) fn of_properties(properties: &Value) -> Location {
        let side = properties[AT].as_str().and_then(Side::of_word);
        side.map_or(Location::PLATE, |side| Location { side, is_by_hand: properties[BY] == HAND })
    }

    /// The properties that keep it on a component.
    pub(crate) fn properties(self) -> Value {
        json!({AT: self.side.word(), BY: self.is_by_hand.then_some(HAND)})
    }

    /// `, set by hand`, or nothing.
    pub(crate) fn by(self) -> &'static str {
        if self.is_by_hand { ", set by hand" } else { "" }
    }
}

/// Where each device and each fitted plate of the panel is located.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Locations(BTreeMap<String, Kept>);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Kept {
    now: Location,
    /// The face ECADCraft had it on at the last import.
    in_ecad: Option<Side>,
}

impl Locations {
    /// As the plugin's `document` has them.
    pub(crate) fn of(document: &Value) -> Locations {
        let of = |thing: &Value, face: &Value| {
            let id = thing["id"].as_str()?;
            let kept = &document[KEY][id];
            let set = kept["at"].as_str().and_then(Side::of_word).map(|side| Location { side, is_by_hand: kept["by_hand"] == true });
            let in_ecad = face.as_str().and_then(Side::of_word);
            let first = Location { side: in_ecad.unwrap_or(Side::Plate), is_by_hand: false };
            Some((id.to_string(), Kept { now: set.unwrap_or(first), in_ecad }))
        };
        let panel = &document["panel"];
        let devices = record::devices(panel).filter_map(|d| of(d, &d["exported"]["placement"]["face"]));
        Locations(devices.chain(record::fitted_plates(panel).filter_map(|p| of(p, &p["face"]))).collect())
    }

    /// Where the device or the fitted plate `id` is.
    pub(crate) fn at(&self, id: &str) -> Location {
        self.0.get(id).map_or(Location::PLATE, |k| k.now)
    }

    /// The faces that say on which one `id` is that stands at several: ECADCraft's, then the one it is located at.
    pub(crate) fn deciding(&self, id: &str) -> Vec<Side> {
        self.0.get(id).into_iter().flat_map(|k| k.in_ecad.into_iter().chain([k.now.side])).collect()
    }
}

/// Keep `location` for the device or the fitted plate `id` in the plugin's `document`.
pub(crate) fn set(document: &mut Value, id: &str, location: Location) {
    document[KEY][id] = json!({"at": location.side.word(), "by_hand": location.is_by_hand});
}
