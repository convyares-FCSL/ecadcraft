//! `panelexport`: one enclosure as a panel exchange file, written to a file or returned as data.
//!
//! # Semantics
//! - The enclosure is named by its location (`+CP1`) or its id. With `path` the file is written there and
//!   the reply says where; without, the reply holds the file's JSON (`exchange`). Either way nothing is
//!   recorded.
//! - The echo counts what was written: `Wrote +CP1 for 3D: 38 devices, 4 rails, 6 trunking runs, <path>.`

use cadcraft_engine::Session;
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
    /// How many of them have no datasheet size.
    pub without_size: usize,
    /// How many of them have no footprint yet.
    pub not_in_panel: usize,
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
        ecad_store::disk::write(&super::commands::resolve(p, path), &bytes)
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
    let mut notes = Vec::new();
    if c.without_size > 0 {
        notes.push(format!("{} without a size", c.without_size));
    }
    if c.not_in_panel > 0 {
        notes.push(format!("{} not in panel yet", c.not_in_panel));
    }
    let notes = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(", ")) };
    let to = path.map_or_else(|| "as data".to_string(), str::to_string);
    let message = format!("Wrote {} for 3D: {}{notes}, {to}.", x.enclosure.location, what.join(", "));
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
        not_in_panel: c.not_in_panel,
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
            let x = exchange::export(doc, e)?;
            finish(p, e, &x, params.path.as_deref())
        })?;
        s.echo(v.message.clone());
        Ok(v)
    }
}
