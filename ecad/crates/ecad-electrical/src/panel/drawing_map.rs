//! The drawing map file (`ecad.panel-drawing`, version 1): where each device's outline lies on one sheet of a
//! drawing made by a 3D program from a panel exchange file, read strictly into the model's [`DrawingMap`].
//!
//! # Semantics
//! - The file names the enclosure as `enc-<32 hex>`, devices as `cmp-<32 hex>` and the exchange it was built
//!   from by its fingerprint (64 hex digits), as the panel exchange file writes them.
//! - Reading is strict: at most [`MAX_BYTES`], the exact format and version, no unknown field, every limit of
//!   [`DrawingMap::problem`]. Every refusal is in words (`The drawing map is not one ECAD can read: view 3 has a
//!   point outside the sheet.`), never a panic.
//!
//! Excludes: the DXF itself (read by the engine) and the underlay that holds the map.

use ecad_model::objects::underlay::{AssetHash, DrawingMap, LooksAt, MapDevice, MapSheet, MapText, MapView, SheetPt};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::CmdError;
use crate::panel::exchange::{device_id, enclosure_id, id_text};

/// The file's `format`.
pub const FORMAT: &str = "ecad.panel-drawing";
/// The one version read and written.
pub const VERSION: u32 = 1;
/// Largest file read, in bytes.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileMap {
    format: String,
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    made_by: Option<MapText>,
    built_from: String,
    enclosure: String,
    sheet: MapSheet,
    views: Vec<FileView>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileView {
    name: MapText,
    looks_at: LooksAt,
    devices: Vec<FileDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scale: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDevice {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tag: Option<MapText>,
    outline: Vec<SheetPt>,
}

fn bad(why: impl std::fmt::Display) -> CmdError {
    CmdError::refused(format!("The drawing map is not one ECAD can read: {why}."))
}

/// Read a drawing map file.
///
/// # Errors
/// More than [`MAX_BYTES`]; not JSON of this shape (an unknown field, a text over 256 characters, a number that
/// is not one); another format or version; an id or fingerprint that is not one; anything
/// [`DrawingMap::problem`] refuses.
///
/// # Example
/// ```
/// let text = r#"{"format":"ecad.panel-drawing","version":1,
///   "built_from":"9f2c000000000000000000000000000000000000000000000000000000000000",
///   "enclosure":"enc-00000000000000000000000000000020",
///   "sheet":{"name":"Panel +CP1","size":[420,297]},
///   "views":[{"name":"Front","looks_at":"plate","devices":[
///     {"id":"cmp-00000000000000000000000000000051","tag":"-K01","outline":[[0,0],[10,0],[10,20]]}]}]}"#;
/// let map = ecad_electrical::panel::drawing_map::read(text.as_bytes()).unwrap();
/// assert_eq!(map.device_entries(), 1);
/// ```
pub fn read(bytes: &[u8]) -> Result<DrawingMap, CmdError> {
    if bytes.len() > MAX_BYTES {
        return Err(bad(format!("it is larger than {} MiB", MAX_BYTES / (1024 * 1024))));
    }
    let head: Value = serde_json::from_slice(bytes).map_err(bad)?;
    if head.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(bad(format!("its format is not {FORMAT}")));
    }
    if head.get("version").and_then(Value::as_u64) != Some(u64::from(VERSION)) {
        return Err(bad(format!("only version {VERSION} is read")));
    }
    let f: FileMap = serde_json::from_value(head).map_err(bad)?;
    let built_from = AssetHash::parse(&f.built_from).ok_or_else(|| bad("its built_from is not a fingerprint (64 hex digits)"))?;
    let enclosure = enclosure_id(&f.enclosure).ok_or_else(|| bad(format!("its enclosure `{}` is not an enclosure id", f.enclosure)))?;
    let mut views = Vec::with_capacity(f.views.len());
    for (i, v) in f.views.into_iter().enumerate() {
        let mut devices = Vec::with_capacity(v.devices.len());
        for d in v.devices {
            let id = device_id(&d.id).ok_or_else(|| bad(format!("view {} names `{}`, which is not a device id", i + 1, d.id)))?;
            devices.push(MapDevice { id, tag: d.tag, outline: d.outline });
        }
        views.push(MapView { name: v.name, looks_at: v.looks_at, devices, scale: v.scale });
    }
    let map = DrawingMap { made_by: f.made_by, built_from, enclosure, sheet: f.sheet, views };
    if let Some(why) = map.problem() {
        return Err(bad(why));
    }
    Ok(map)
}

/// The file's text for `map`, as a 3D program writes it (for tests and for agents that build one).
///
/// # Errors
/// The map does not serialise (never for a well-formed map).
pub fn text(map: &DrawingMap) -> Result<String, CmdError> {
    let f = FileMap {
        format: FORMAT.to_string(),
        version: VERSION,
        made_by: map.made_by.clone(),
        built_from: map.built_from.hex(),
        enclosure: id_text("enc", &map.enclosure.hex()),
        sheet: map.sheet.clone(),
        views: map
            .views
            .iter()
            .map(|v| FileView {
                name: v.name.clone(),
                looks_at: v.looks_at,
                devices: v
                    .devices
                    .iter()
                    .map(|d| FileDevice { id: id_text("cmp", &d.id.hex()), tag: d.tag.clone(), outline: d.outline.clone() })
                    .collect(),
                scale: v.scale,
            })
            .collect(),
    };
    serde_json::to_string_pretty(&f).map_err(|e| CmdError::refused(format!("The drawing map could not be written: {e}.")))
}
