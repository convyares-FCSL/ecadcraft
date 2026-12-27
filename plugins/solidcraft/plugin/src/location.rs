//! Where each device, and each component of rails or trunking, is located: inside, on the door, or on the outside of a wall.
//!
//! # Semantics
//! - A location is kept and not worked out: it is what the person chose, or what `auto-locate` measured. Until then a device is
//!   where ECADCraft had it at the last import, on the door or else inside, and rails and trunking are inside.
//! - A device's is kept in the plugin's own data in the design, by its id, so it stays when the device gets another part. That of rails or
//!   trunking is on their component, `ecad.location`, with `ecad.located_by` when a person chose it.
//! - One set by hand is never changed by `auto-locate`.
//! - **Inside** is the mounting plate for the drawing file: every place inside is measured from it.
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

/// Every location: its word in what is kept and in a parameter, what the list calls it, and how a sentence says it.
const ALL: [(Side, &str, &str, &str); 6] = [
    (Side::Plate, "inside", "Inside", "inside"),
    (Side::Door, "door", "Door", "on the door"),
    (Side::Left, "left", "Left", "on the left side"),
    (Side::Right, "right", "Right", "on the right side"),
    (Side::Top, "top", "Top", "on the top"),
    (Side::Bottom, "bottom", "Bottom", "on the bottom"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Location {
    pub(crate) side: Side,
    pub(crate) is_by_hand: bool,
}

/// All of them, in the order the form has them.
pub(crate) fn sides() -> impl Iterator<Item = Side> {
    ALL.iter().map(|(side, ..)| *side)
}

/// The words of `side`.
fn words(side: Side) -> (&'static str, &'static str, &'static str) {
    ALL.iter().find(|(s, ..)| *s == side).map_or(("inside", "Inside", "inside"), |(_, word, name, on)| (*word, *name, *on))
}

/// The word kept for `side`.
pub(crate) fn word(side: Side) -> &'static str {
    words(side).0
}

/// What the list calls it.
pub(crate) fn name(side: Side) -> &'static str {
    words(side).1
}

/// `on the door`.
pub(crate) fn on(side: Side) -> &'static str {
    words(side).2
}

pub(crate) fn of_word(word: &str) -> Option<Side> {
    ALL.iter().find(|(_, w, ..)| *w == word).map(|(side, ..)| *side)
}

impl Location {
    /// Inside, chosen by nobody.
    pub(crate) const INSIDE: Location = Location { side: Side::Plate, is_by_hand: false };

    /// That of a component with `properties`.
    pub(crate) fn of_properties(properties: &Value) -> Location {
        let side = properties[AT].as_str().and_then(of_word);
        side.map_or(Location::INSIDE, |side| Location { side, is_by_hand: properties[BY] == HAND })
    }

    /// The properties that keep it on a component.
    pub(crate) fn properties(self) -> Value {
        json!({AT: word(self.side), BY: self.is_by_hand.then_some(HAND)})
    }

    /// `, set by hand`, or nothing.
    pub(crate) fn by(self) -> &'static str {
        if self.is_by_hand { ", set by hand" } else { "" }
    }
}

/// Where each device of the panel is located.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Locations(BTreeMap<String, Location>);

impl Locations {
    /// As the plugin's `document` has them.
    pub(crate) fn of(document: &Value) -> Locations {
        let of = |d: &Value| {
            let id = d["id"].as_str()?;
            let kept = &document[KEY][id];
            let set = kept["at"].as_str().and_then(of_word).map(|side| Location { side, is_by_hand: kept["by_hand"] == true });
            let is_on_door = d["exported"]["placement"]["face"] == "door";
            let first = Location { side: if is_on_door { Side::Door } else { Side::Plate }, is_by_hand: false };
            Some((id.to_string(), set.unwrap_or(first)))
        };
        Locations(record::devices(&document["panel"]).filter_map(of).collect())
    }

    /// Where the device `id` is.
    pub(crate) fn of_device(&self, id: &str) -> Location {
        self.0.get(id).copied().unwrap_or(Location::INSIDE)
    }
}

/// Keep `location` for the device `id` in the plugin's `document`.
pub(crate) fn set(document: &mut Value, id: &str, location: Location) {
    document[KEY][id] = json!({"at": word(location.side), "by_hand": location.is_by_hand});
}
