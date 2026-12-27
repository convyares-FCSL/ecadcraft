//! `panelexport`: one enclosure as a panel exchange file, written to a file or returned as data.
//!
//! # Semantics
//! - The enclosure is named by its location (`+CP1`) or its id. With `path` the file is written there and
//!   the reply says where; without, the reply holds the file's JSON (`exchange`). Either way nothing is
//!   recorded.
//! - The file is written beside its place and renamed into it: whoever reads it sees the old one or the new one, whole.
//! - The echo counts what was written: `Wrote +CP1 for 3D: 38 devices, 4 rails, 6 trunking runs, <path>.`

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::panel::exchange::{self, PanelExchange};
use ecad_model::EnclosureId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_any_page;
use crate::commands::input::Command;

/// Writes one enclosure as a panel exchange file for a 3D program (`{location | enclosure, path?}`). Records
/// nothing.
///
/// Without `path` the reply's `exchange` holds the file's JSON. Every device of the enclosure's location is
/// written except those mounted elsewhere; a device not in panel yet has `placement: null`, one with no
/// datasheet size `size: null`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PanelexportParams {
    /// The enclosure's location, by its code (`+CP1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The enclosure, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<EnclosureId>,
    /// The file to write (`… +CP1.panel.json`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// What `panelexport` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PanelexportReply {
    /// The enclosure.
    pub enclosure: EnclosureId,
    /// The file written; null when the file is in `exchange`.
    pub path: Option<String>,
    /// The file's JSON, when it was not written to a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<serde_json::Value>,
    /// The file's fingerprint (64 hex digits).
    pub fingerprint: String,
    /// Its size in bytes.
    pub bytes: usize,
    /// How many devices it holds.
    pub devices: usize,
    /// How many of them have no datasheet size (a size with no depth counts here too).
    pub without_size: usize,
    /// The tags of those whose size has no depth: a 3D model needs one.
    pub without_depth: Vec<String>,
    /// How many of them have no footprint yet.
    pub not_in_panel: usize,
    /// How many of them stand on a face the file has no word for (the inside of the door, a wall): they are in it with no place.
    pub on_other_faces: usize,
    /// How many rails, trunking runs and cut-outs on such faces the file leaves out.
    pub items_on_other_faces: usize,
    /// How many fitted plates the file leaves out: it has no word for one yet. What is cut in one is in it as a hole of the face.
    pub fitted_plates: usize,
    /// How many rails.
    pub rails: usize,
    /// How many trunking runs.
    pub trunking: usize,
    /// How many cut-outs.
    pub cut_outs: usize,
    /// What was written, in words.
    pub message: String,
}

impl Reply for PanelexportReply {}

/// `panelexport`: one enclosure for a 3D program.
pub enum Panelexport {}
impl Request for Panelexport {
    const ID: &'static str = "panelexport";
    type Params = PanelexportParams;
    type Reply = PanelexportReply;
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// The export's reply for `x`, written to `path` when given (a relative path from the project's folder).
///
/// # Errors
/// The file cannot be written.
pub(crate) fn finish(p: &crate::project::Project, e: EnclosureId, x: &PanelExchange, path: Option<&str>) -> Result<PanelexportReply, CmdError> {
    let bytes = exchange::canonical(x)?;
    if let Some(path) = path {
        ecad_store::disk::write_replacing(&super::commands::resolve(p, path), &bytes)
            .map_err(|err| CmdError::refused(format!("Cannot write {path}: {err}.")))?;
    }
    let c = x.counts();
    let mut what = vec![plural(c.devices, "device", "devices")];
    if c.rails > 0 {
        what.push(plural(c.rails, "rail", "rails"));
    }
    if c.trunking > 0 {
        what.push(plural(c.trunking, "trunking run", "trunking runs"));
    }
    if c.cut_outs > 0 {
        what.push(plural(c.cut_outs, "cut-out", "cut-outs"));
    }
    // Those with a size from a front view (no depth) are named: a 3D model needs the depth.
    let doc = p.ledger.document();
    let in_file: std::collections::BTreeSet<&str> = x.devices.iter().map(|d| d.id.as_str()).collect();
    let without_depth: Vec<String> = doc
        .devices()
        .iter()
        .filter(|(id, d)| d.datasheet.size.is_some_and(|s| s.depth.is_none()) && in_file.contains(exchange::device_text(**id).as_str()))
        .map(|(id, _)| ecad_electrical::devices::tags::tag_words(doc, *id))
        .collect();
    let mut notes = Vec::new();
    let no_size = c.without_size.saturating_sub(without_depth.len());
    if no_size > 0 {
        notes.push(format!("{no_size} without a size"));
    }
    if !without_depth.is_empty() {
        notes.push(format!("no depth for {}", without_depth.join(", ")));
    }
    let (on_other_faces, items_on_other_faces) = exchange::on_other_faces(doc, e);
    let not_in_panel = c.not_in_panel.saturating_sub(on_other_faces);
    if not_in_panel > 0 {
        notes.push(format!("{not_in_panel} not in panel yet"));
    }
    // The file has the plate and the outside of the door: what is elsewhere is said, and not that it is still to place.
    if on_other_faces > 0 {
        notes.push(format!("{} with no place, on faces 3D does not have", plural(on_other_faces, "device", "devices")));
    }
    if items_on_other_faces > 0 {
        notes.push(format!("{} left out, on faces 3D does not have", plural(items_on_other_faces, "item", "items")));
    }
    let fitted_plates = doc.panel_items().values().filter(|it| it.enclosure == e && it.is_fitted_plate()).count();
    if fitted_plates > 0 {
        notes.push(format!("{} left out, 3D does not take one yet", plural(fitted_plates, "fitted plate", "fitted plates")));
    }
    let notes = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(", ")) };
    let to = path.map_or_else(|| "as data".to_string(), str::to_string);
    let message = format!("Wrote {} for 3D: {}{notes}, {to}.", x.enclosure.location.designation, what.join(", "));
    let exchange = match path {
        Some(_) => None,
        None => Some(serde_json::to_value(x).map_err(|err| CmdError::refused(format!("The panel exchange file could not be written: {err}.")))?),
    };
    Ok(PanelexportReply {
        enclosure: e,
        path: path.map(str::to_string),
        exchange,
        fingerprint: x.fingerprint.0.clone(),
        bytes: bytes.len(),
        devices: c.devices,
        without_size: c.without_size,
        without_depth,
        not_in_panel,
        on_other_faces,
        items_on_other_faces,
        fitted_plates,
        rails: c.rails,
        trunking: c.trunking,
        cut_outs: c.cut_outs,
        message,
    })
}

impl Command for Panelexport {
    fn run(params: PanelexportParams, s: &mut Session) -> Result<PanelexportReply, CmdError> {
        let v = in_any_page(s, |p, _| {
            let doc = p.ledger.document();
            let e = exchange::enclosure_of(doc, params.location.as_deref(), params.enclosure)?;
            let x = exchange::export(doc, p.id, e)?;
            finish(p, e, &x, params.path.as_deref())
        })?;
        s.echo(v.message.clone());
        Ok(v)
    }
}
