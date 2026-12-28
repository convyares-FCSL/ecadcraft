//! Gland types: the `gland` catalogue's typed record. A gland type is a cable gland as it is bought: its size, the cable
//! diameters it takes, whether it is for a shielded or an armoured cable, and its part. A standard size is its size only.
//!
//! What a type means for a cable end (which one is chosen, whether one suits) is `ecad-electrical`'s `cables::glands`.

use serde::{Deserialize, Serialize};

use crate::geometry::units::Mm;
use crate::naming::text::Text;

/// The longest gland size.
pub const MAX_SIZE: usize = 16;

/// A gland type: what a standard or a project says about one. `None` inherits.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlandType {
    /// Its thread size (`M20`, `PG16`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<Text<MAX_SIZE>>,
    /// The thinnest cable it takes, by outer diameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_from: Option<Mm>,
    /// The thickest cable it takes, by outer diameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_to: Option<Mm>,
    /// Whether it connects a cable's shield.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_shielded: Option<bool>,
    /// Whether it clamps a cable's armour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_armoured: Option<bool>,
    /// What it is bought as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<crate::objects::parts::PartLine>,
}

impl GlandType {
    /// The fields it sets, as `(key, stored text)`, in field order.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let part = self.part.as_ref();
        let flag = |b: bool| crate::naming::words::flag_word(b).to_string();
        [
            ("size", self.size.as_ref().map(ToString::to_string)),
            ("diameter_from", self.diameter_from.map(|v| v.0.to_string())),
            ("diameter_to", self.diameter_to.map(|v| v.0.to_string())),
            ("for_shielded", self.for_shielded.map(flag)),
            ("for_armoured", self.for_armoured.map(flag)),
            ("manufacturer_part_no", part.and_then(|p| p.manufacturer_part_no()).map(str::to_string)),
            ("manufacturer", part.and_then(|p| p.manufacturer()).map(str::to_string)),
            ("description", part.and_then(|p| p.description.as_ref()).map(ToString::to_string)),
            ("supplier", part.and_then(|p| p.supplier()).map(str::to_string)),
            ("supplier_part_no", part.and_then(|p| p.supplier_part_no()).map(str::to_string)),
        ]
        .into_iter()
        .filter_map(|(k, v)| Some((k, v?)))
        .collect()
    }
}
