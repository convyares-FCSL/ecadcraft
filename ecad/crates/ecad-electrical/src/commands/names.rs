//! Printed names in a command's parameters: a device or connection point a command takes by its ID may be
//! given by the name the app prints for it (`-B07 X01`, `-K01:A1`). [`resolved`] finds those parameters by
//! the schema of the command's params struct (an ID's schema says what it is the ID of, [`OBJECT`]) and
//! writes the ID in their place, so every command takes names and none reads them itself.
//!
//! Excludes: what a name means ([`crate::devices::tags::device_named`], [`crate::devices::tags::point_named`]),
//! and parameters that are plain text, which their commands read with the same two readers.

use ecad_model::Document;
use ecad_model::naming::id::OBJECT;
use schemars::JsonSchema;
use serde_json::Value;

use crate::commands::input::{resolve, schema};
use crate::devices::tags::{device_named, point_named};
use crate::error::CmdError;

/// What an ID parameter may be named by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Named {
    Device,
    Point,
}

impl Named {
    /// What schema `s` is the ID of, when that has a printed name.
    pub(crate) fn of(s: &Value) -> Option<Named> {
        match s[OBJECT].as_str()? {
            "DeviceId" => Some(Named::Device),
            "ConnectionPointId" => Some(Named::Point),
            _ => None,
        }
    }
}

/// `params` of a command taking `P` with every printed name as its ID; `None` when it holds none.
///
/// # Errors
/// A name that is no device's or connection point's, or more than one's.
pub fn resolved<P: JsonSchema>(doc: &Document, params: &Value) -> Result<Option<Value>, CmdError> {
    let root = schema::<P>();
    let mut out = params.clone();
    Ok(walk(doc, &root, &root, &mut out)?.then_some(out))
}

/// Replace the names in `v`, whose schema is `s`; whether there was one. Goes no deeper than `v` does.
fn walk(doc: &Document, root: &Value, s: &Value, v: &mut Value) -> Result<bool, CmdError> {
    let s = resolve(root, s);
    let mut any = false;
    if let Value::String(t) = v {
        // An ID stays as it is, and a blank is no name.
        if ecad_model::hex_id(t).is_some() || t.trim().is_empty() {
            return Ok(false);
        }
        let id = match Named::of(s) {
            Some(Named::Device) => Some(device_named(doc, t)?.hex()),
            Some(Named::Point) => Some(point_named(doc, t)?.hex()),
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
