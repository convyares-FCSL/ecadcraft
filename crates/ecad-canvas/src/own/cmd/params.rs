// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Reading a command's parameters. A value that can't be used is an error that says what is wanted.

use serde_json::{Value, json};

use crate::own::doc::Handle;
use crate::own::geom::Vec2;
use crate::own::session::{EngineError, Result, Session, parse_point};

pub(super) fn bad(cmd: &str, msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.into() }
}

/// An error in the words shown at a prompt.
pub(super) fn say(msg: &str) -> EngineError {
    EngineError::Other(msg.into())
}

pub(super) fn f64_req(cmd: &str, p: &Value, key: &str) -> Result<f64> {
    p.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).ok_or_else(|| bad(cmd, format!("`{key}` (number) is required")))
}

pub(super) fn bool_or(p: &Value, key: &str, default: bool) -> bool {
    p.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// `[x, y]`, `{x, y}` or `"x,y"`.
pub(super) fn point_value(v: &Value) -> Option<Vec2> {
    if let Some(s) = v.as_str() {
        return parse_point(s, Vec2::ZERO);
    }
    let (x, y) = match v.as_array() {
        Some(a) => (a.first()?, a.get(1)?),
        None => (v.get("x")?, v.get("y")?),
    };
    Some(Vec2::new(x.as_f64()?, y.as_f64()?)).filter(|p| p.is_finite())
}

pub(super) fn point_param(p: &Value, key: &str) -> Option<Vec2> {
    p.get(key).and_then(point_value)
}

pub(super) fn point_req(cmd: &str, p: &Value, key: &str) -> Result<Vec2> {
    point_param(p, key).ok_or_else(|| bad(cmd, format!("`{key}` ([x, y]) is required")))
}

pub(super) fn points_param(p: &Value, key: &str) -> Option<Vec<Vec2>> {
    p.get(key)?.as_array()?.iter().map(point_value).collect()
}

/// The shapes to work on: `handles`, `handle`, or else what is selected.
pub(super) fn targets(s: &Session, p: &Value) -> Result<Vec<Handle>> {
    let read = |key: &str, v: &Value| {
        let handle = v.as_str().and_then(Handle::parse_hex).or_else(|| v.as_u64().map(Handle));
        handle.ok_or_else(|| EngineError::Other(format!("`{key}`: {v} is not an object handle (a hex string such as \"1A2\")")))
    };
    match (p.get("handles").filter(|v| !v.is_null()), p.get("handle").filter(|v| !v.is_null())) {
        (Some(Value::Array(a)), _) => a.iter().map(|v| read("handles", v)).collect(),
        (Some(v), _) => Err(EngineError::Other(format!("`handles` must be an array of object handles, got {v}"))),
        (None, Some(v)) => Ok(vec![read("handle", v)?]),
        (None, None) => Ok(s.selection()),
    }
}

/// The handles as a command answers with them.
pub(super) fn hex(handles: &[Handle]) -> Value {
    json!(handles.iter().map(|h| h.hex()).collect::<Vec<_>>())
}

/// The answer of a command that made one shape.
pub(super) fn made(h: Handle) -> Result<Value> {
    Ok(json!({ "handle": h.hex() }))
}

pub(super) fn f64_opt(p: &Value, key: &str) -> Option<f64> {
    p.get(key).and_then(Value::as_f64).filter(|v| v.is_finite())
}

pub(super) fn str_param<'a>(p: &'a Value, key: &str) -> Option<&'a str> {
    p.get(key).and_then(Value::as_str)
}

/// A size, when it is given: above 0, or 0 itself where that means something.
pub(super) fn size_param(cmd: &str, p: &Value, key: &str, zero_ok: bool) -> Result<Option<f64>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64().filter(|x| x.is_finite() && (*x > 0.0 || (zero_ok && *x == 0.0))) {
            Some(x) => Ok(Some(x)),
            None => Err(bad(cmd, format!("`{key}` must be {}", if zero_ok { "zero or positive" } else { "positive" }))),
        },
    }
}
