//! A device or one half of a connector, as a command names it.

use ecad_model::naming::id::OBJECT;
use ecad_model::{DeviceId, Document, Side, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// A device, or one half of a connector (`-X10.P`): what a command with a value per half takes. Written as the
/// device's ID, a half with its side after it (`<id>.plug`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceOrHalf {
    pub device: DeviceId,
    /// The half named (`None`: the whole device).
    pub half: Option<Side>,
}

impl DeviceOrHalf {
    /// Its printed name: the half's tag for a half.
    pub fn words(self, doc: &Document) -> String {
        match self.half {
            Some(h) => crate::connectors::half_tag(doc, self.device, h.into()),
            None => crate::devices::tags::tag_words(doc, self.device),
        }
    }

    /// The form [`fmt::Display`] writes.
    pub fn parse(text: &str) -> Option<DeviceOrHalf> {
        let (id, half) = match text.split_once('.') {
            Some((id, side)) => (id, Some(Side::parse(side)?)),
            None => (text, None),
        };
        Some(DeviceOrHalf { device: DeviceId::parse(id)?, half })
    }
}

impl From<DeviceId> for DeviceOrHalf {
    fn from(device: DeviceId) -> Self {
        DeviceOrHalf { device, half: None }
    }
}

impl fmt::Display for DeviceOrHalf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.device.hex())?;
        self.half.map_or(Ok(()), |h| write!(f, ".{}", h.word()))
    }
}

impl Serialize for DeviceOrHalf {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for DeviceOrHalf {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        DeviceOrHalf::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("{text:?} is not an ID (32 hex digits)")))
    }
}

impl JsonSchema for DeviceOrHalf {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "DeviceOrHalf".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "format": "hex-id", OBJECT: "DeviceOrHalf"})
    }
}
