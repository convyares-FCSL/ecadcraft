//! Printed names in a command's parameters: a device, connection point, cable or wire a command takes by its ID may be
//! given by the name the app prints for it (`-B07 X01`, `-K01:A1`, `-W01`, `24V-05`). [`resolved`] finds those parameters by
//! the schema of the command's params struct (an ID's schema says what it is the ID of, [`OBJECT`](ecad_model::naming::id::OBJECT)) and
//! writes the ID in their place, so every command takes names and none reads them itself.
//!
//! Excludes: what a name means ([`crate::devices::tags::device_named`], [`crate::devices::tags::point_named`],
//! [`crate::cables::commands::cables::cable_named`], [`crate::wires::words::wire_named`]), and parameters that are plain
//! text, which their commands read with the same readers.

use ecad_model::Document;
use schemars::JsonSchema;
use serde_json::Value;

use crate::cables::commands::cables::cable_named;
use crate::commands::input::{kept_schema, resolve};
use crate::devices::tags::{device_named, device_or_half_named, point_named};
use crate::error::CmdError;
use crate::wires::words::wire_named;

pub(crate) use crate::commands::parameters::Named;

pub(crate) use crate::commands::input::choose;
pub use crate::connectors::half::DeviceOrHalf;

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
