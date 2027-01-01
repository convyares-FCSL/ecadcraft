//! How the device of a symbol stands on a panel and which drawing a symbol is made for, as the symbol commands take them.
//!
//! # Semantics
//! - A version that says neither keeps those of the one before it; a terminal that has gone takes its place on the front with it.
//! - Only a symbol made for a schematic goes on a page: a line to any other would count as a wire.
//!
//! Excludes: what a device on a panel takes from its symbol ([`ecad_model::objects::panel_side`]).

use ecad_model::{Definition, DrawnFor, PanelSide, PointKey};
use serde_json::{Map, Value};

use super::commands::Content;
use crate::error::CmdError;

/// How a device stands on a panel, as the file's record of it.
///
/// # Errors
/// It is no such record.
pub(crate) fn read(given: Option<Map<String, Value>>) -> Result<Option<PanelSide>, CmdError> {
    given
        .map(|m| serde_json::from_value(Value::Object(m)))
        .transpose()
        .map_err(|e| CmdError::input(format!("How the symbol stands on a panel could not be read: {e}")))
}

/// `d`, made of `content`, with what the version before it says where `content` says nothing.
pub(super) fn goes_on(d: &mut Definition, content: &Content, panel: &PanelSide, drawn_for: DrawnFor) {
    if content.panel.is_none() {
        *d.panel = panel.clone();
        let is_there = |k: &PointKey| d.connection_points.iter().any(|p| p.key == *k);
        d.panel.seats.retain(|k, _| is_there(k));
    }
    if content.drawn_for.is_none() {
        d.drawn_for = drawn_for;
    }
}

/// Why `content` does not say well how its device stands on a panel, if it does not.
pub(super) fn problem(content: &Content) -> Option<String> {
    let keys: Vec<PointKey> = content.points.iter().map(|p| p.key.clone()).collect();
    content.panel.as_ref()?.problem(&keys).map(|why| format!("The symbol's panel side: {why}."))
}

/// Why `d` can't be put on a page; `None` when it can.
#[must_use]
pub fn not_on_a_page(d: &Definition) -> Option<&'static str> {
    match d.drawn_for {
        DrawnFor::Schematic => None,
        DrawnFor::SingleLine => Some("This symbol is for a single-line drawing, so it can't go on a schematic page."),
        DrawnFor::Panel => Some("This symbol is for a panel layout, so it can't go on a schematic page."),
    }
}
