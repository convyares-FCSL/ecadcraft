//! Printed names in a command's parameters: a device, connection point, cable or wire a command takes by its ID may be
//! given by the name the app prints for it (`-B07 X01`, `-K01:A1`, `-W01`, `24V-05`). [`resolved`] finds those parameters by
//! the schema of the command's params struct (an ID's schema says what it is the ID of, [`OBJECT`]) and
//! writes the ID in their place, so every command takes names and none reads them itself.
//!
//! Excludes: what a name means ([`crate::devices::tags::device_named`], [`crate::devices::tags::point_named`],
//! [`crate::cables::commands::cables::cable_named`], [`crate::wires::words::wire_named`]), and parameters that are plain
//! text, which their commands read with the same readers.

use std::fmt;

use ecad_model::naming::id::OBJECT;
use ecad_model::{DeviceId, Document, Side, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::cables::commands::cables::cable_named;
use crate::commands::input::{kept_schema, resolve};
use crate::devices::tags::{device_named, device_or_half_named, point_named};
use crate::error::CmdError;
use crate::wires::words::wire_named;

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

/// What an ID parameter may be named by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Named {
    Device,
    DeviceOrHalf,
    Point,
    Image,
    Attachment,
    Cable,
    Wire,
}

impl Named {
    /// What schema `s` is the ID of, when that has a printed name.
    pub(crate) fn of(s: &Value) -> Option<Named> {
        match s[OBJECT].as_str()? {
            "DeviceId" => Some(Named::Device),
            "DeviceOrHalf" => Some(Named::DeviceOrHalf),
            "ConnectionPointId" => Some(Named::Point),
            "ImageId" => Some(Named::Image),
            "AttachmentId" => Some(Named::Attachment),
            "CableId" => Some(Named::Cable),
            "WireId" => Some(Named::Wire),
            _ => None,
        }
    }
}

/// The test of the simulation that the project keeps as `name`, in any case of letters; or the setup they share, by its name.
///
/// # Errors
/// None is called that.
fn test_named(doc: &Document, name: &str) -> Result<ecad_model::AttachmentId, CmdError> {
    let name = name.trim().to_lowercase();
    let mut named = doc.attachments().iter().filter(|(_, x)| x.name.to_lowercase() == name).map(|(k, x)| (x.kind, *k)).collect::<Vec<_>>();
    named.sort_unstable();
    let found = named.first().map(|(_, k)| *k);
    found.ok_or_else(|| CmdError::not_found("test", format!("No test in the project is called {name:?}; `tests` lists them.")))
}

/// Most choices a refusal lists.
const MAX_CHOICES: usize = 5;

/// The refusal of a name more than one object has: `what` ("3 wires are numbered 24V-05"), then each choice's words with
/// the ID that names it alone.
pub(crate) fn choose(what: &str, choices: impl ExactSizeIterator<Item = (String, String)>) -> CmdError {
    let more = choices.len().saturating_sub(MAX_CHOICES);
    let mut listed = choices.take(MAX_CHOICES).map(|(words, id)| format!("{words} is {id}")).collect::<Vec<_>>().join("; ");
    if more > 0 {
        listed.push_str(&format!("; and {more} more"));
    }
    CmdError::refused(format!("{what}: name one by its ID. {listed}."))
}

/// `params` of a command taking `P` with every printed name as its ID; `None` when it holds none.
///
/// # Errors
/// A name that is nothing's of its kind, or more than one's.
pub fn resolved<P: JsonSchema>(doc: &Document, params: &Value) -> Result<Option<Value>, CmdError> {
    let root = kept_schema::<P>();
    let mut out = params.clone();
    Ok(walk(doc, &root, &root, &mut out)?.then_some(out))
}

/// Replace the names in `v`, whose schema is `s`; whether there was one. Goes no deeper than `v` does.
fn walk(doc: &Document, root: &Value, s: &Value, v: &mut Value) -> Result<bool, CmdError> {
    let s = resolve(root, s);
    let mut any = false;
    if let Value::String(t) = v {
        // An ID stays as it is, and a blank is no name.
        if DeviceOrHalf::parse(t).is_some() || t.trim().is_empty() {
            return Ok(false);
        }
        let id = match Named::of(s) {
            Some(Named::Device) => Some(device_named(doc, t)?.hex()),
            Some(Named::DeviceOrHalf) => Some(device_or_half_named(doc, t)?.to_string()),
            Some(Named::Point) => Some(point_named(doc, t)?.hex()),
            Some(Named::Image) => Some(crate::images::image_named(doc, t)?.hex()),
            Some(Named::Attachment) => Some(test_named(doc, t)?.hex()),
            Some(Named::Cable) => Some(cable_named(doc, t)?.hex()),
            Some(Named::Wire) => Some(wire_named(doc, t)?.hex()),
            None => None,
        };
        if let Some(id) = id {
            *t = id;
            return Ok(true);
        }
    }
    for a in ["anyOf", "oneOf"].iter().filter_map(|k| s[*k].as_array()).flatten() {
        any |= walk(doc, root, a, v)?;
    }
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                let field = s["properties"].get(k).unwrap_or(&s["additionalProperties"]);
                any |= walk(doc, root, field, x)?;
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter_mut().enumerate() {
                any |= walk(doc, root, s["prefixItems"].get(i).unwrap_or(&s["items"]), x)?;
            }
        }
        _ => {}
    }
    Ok(any)
}
