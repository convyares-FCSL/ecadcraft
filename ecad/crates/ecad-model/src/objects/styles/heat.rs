//! Heat transfer: the `heattransfer` catalogue's typed record. An entry is what one square metre of an
//! enclosure's surface loses per kelvin, typed by the user from the enclosure manufacturer's data. There are
//! no built-in entries. How an enclosure uses one is `ecad-electrical`'s (`panel::heat`).

use serde::{Deserialize, Serialize};

use crate::naming::text::Text;

/// The range of a heat-transfer coefficient, W/m²K.
pub const COEFFICIENTS: std::ops::RangeInclusive<f64> = 0.1..=100.0;

/// A heat-transfer entry: what a standard or a project stores about one. `None` is not typed.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatTransferEntry {
    /// Watts lost per square metre of free surface per kelvin (W/m²K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub k: Option<f64>,
    /// Where the value comes from, in the user's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Text<{ super::rating::MAX_SOURCE }>>,
}

impl HeatTransferEntry {
    /// The fields it sets, as `(key, stored text)`, in field order.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if let Some(v) = self.k {
            out.push(("k", v.to_string()));
        }
        if let Some(v) = &self.source {
            out.push(("source", v.to_string()));
        }
        out
    }

    /// Its coefficient, when typed and in range; a file made elsewhere may hold one out of range,
    /// which is not read.
    pub fn coefficient(&self) -> Option<f64> {
        self.k.filter(|k| k.is_finite() && COEFFICIENTS.contains(k))
    }
}
