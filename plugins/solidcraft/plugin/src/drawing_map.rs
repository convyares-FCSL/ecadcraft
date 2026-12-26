//! The drawing map (`ecad.panel-drawing`, version 3) the plugin writes beside each sheet's DXF: where each
//! device's outline lies on the sheet, view by view, and the fingerprint of the panel exchange file the drawing
//! was built from.
//!
//! # Semantics
//! - Written to `docs/reference/panel-exchange.md`'s limits: at most 64 views, a device at most once in a view,
//!   outlines of 3 to 64 points inside the sheet, texts at most 256 characters, numbers rounded to 0.001 mm.
//! - The sheet's `drawing_area`, when given, is where the views lie, so ECAD crops the sheet's border off.
//! - Each view gives its `scale`, paper millimetres per real millimetre, unrounded.
//! - `devices` says, for each device of the export, its place, size and part as exported and as it stands in 3D, so
//!   ECAD can name one that was moved, resized or given another part on either side.
//! - Every entry, in a view and in `devices`, names the device's enclosure and its own location ([`Home`]), as the export
//!   gave them. A face is ECAD's word for it.
//! - `dxf` says which DXF it belongs to ([`DxfMark`]): the two files are put in place one after the other, so ECAD goes by it
//!   to tell a new DXF from the earlier map's.
//! - Devices keep the exchange's ids; a tag is written as the device had it when it was drawn.
//!
//! Excludes: reading maps (ECAD does) and the DXF (SolidCraft writes it).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::Error;
use crate::exchange::{Face, Location};

/// The file's `format`.
pub const FORMAT: &str = "ecad.panel-drawing";
/// The version written.
pub const VERSION: u64 = 3;
/// Longest text a map holds, in characters.
pub const MAX_TEXT: usize = 256;

/// Which face a view shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LooksAt {
    Plate,
    Door,
}

impl LooksAt {
    pub fn word(self) -> &'static str {
        match self {
            LooksAt::Plate => Face::Plate.word(),
            LooksAt::Door => Face::Door.word(),
        }
    }
}

/// Where a device belongs in ECAD: the enclosure it is in and its own location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Home {
    /// The enclosure's `enc-…` id.
    pub enclosure: String,
    pub location: Location,
}

impl Home {
    fn put_in(&self, entry: &mut Value) {
        entry["enclosure"] = json!(self.enclosure);
        entry["location"] = json!({"id": self.location.id, "designation": self.location.designation});
    }
}

/// One device's outline in one view.
#[derive(Debug, Clone, PartialEq)]
pub struct MapDevice {
    pub id: String,
    pub home: Home,
    pub tag: Option<String>,
    pub outline: Vec<[f64; 2]>,
}

/// One view of the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct MapView {
    pub name: String,
    pub looks_at: LooksAt,
    /// Paper millimetres per real millimetre the view is drawn at (0.2 for 1:5), as SolidCraft reports it.
    pub scale: f64,
    pub devices: Vec<MapDevice>,
}

/// A device's place, size and part on one side; what is not known is left out of the file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    /// The face, the centre in face millimetres and the rail's `pni-…` id.
    pub placement: Option<(Face, [f64; 2], Option<String>)>,
    /// Width, height and depth, before any turn on the face.
    pub size: Option<[f64; 3]>,
    pub manufacturer: Option<String>,
    pub manufacturer_part_no: Option<String>,
}

impl State {
    /// The state as the map writes it.
    pub fn to_json(&self) -> Value {
        let mut o = json!({});
        if let Some((face, at, rail)) = &self.placement {
            o["placement"] = json!({"face": face.word(), "at": [mm(at[0]), mm(at[1])]});
            if let Some(r) = rail {
                o["placement"]["rail"] = json!(r);
            }
        }
        if let Some(s) = self.size {
            o["size"] = json!(s.map(mm));
        }
        if let Some(m) = &self.manufacturer {
            o["manufacturer"] = json!(text(m));
        }
        if let Some(n) = &self.manufacturer_part_no {
            o["manufacturer_part_no"] = json!(text(n));
        }
        o
    }
}

/// One device of the export.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltDevice {
    pub id: String,
    pub home: Home,
    /// Its state in the export, as [`State::to_json`] wrote it when the panel was imported.
    pub exported: Value,
    /// Its state in 3D now; `None` when it is no longer there.
    pub in_3d: Option<State>,
}

/// The DXF a map belongs to: its length and, when the plugin has its bytes, their SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DxfMark {
    pub bytes: u64,
    pub sha256: Option<String>,
}

impl DxfMark {
    /// The mark of the DXF `data`.
    pub fn of(data: &[u8]) -> DxfMark {
        let hash = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
        DxfMark { bytes: data.len() as u64, sha256: Some(hash) }
    }

    /// The mark of a DXF of which only the length is known.
    pub fn of_length(bytes: u64) -> DxfMark {
        DxfMark { bytes, sha256: None }
    }
}

/// One sheet's map.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub made_by: String,
    pub built_from: String,
    /// The DXF it belongs to; `None` when none was written or returned.
    pub dxf: Option<DxfMark>,
    pub enclosure: String,
    pub sheet_name: String,
    pub sheet_size: [f64; 2],
    /// The part of the sheet the views take up, bottom-left and top-right, inside the sheet's border: what ECAD
    /// crops to. `None` writes no area.
    pub drawing_area: Option<[[f64; 2]; 2]>,
    pub views: Vec<MapView>,
    /// Every device of the export the panel was built from.
    pub devices: Vec<BuiltDevice>,
}

fn mm(v: f64) -> f64 {
    let r = (v * 1000.0).round() / 1000.0;
    if r == 0.0 { 0.0 } else { r }
}

fn text(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}

impl Map {
    /// The map as JSON, in the reference's shape.
    pub fn to_json(&self) -> Value {
        let views: Vec<Value> = self
            .views
            .iter()
            .map(|v| {
                let mut seen = std::collections::BTreeSet::new();
                let devices: Vec<Value> = v
                    .devices
                    .iter()
                    .filter(|d| d.outline.len() >= 3 && seen.insert(d.id.clone()))
                    .map(|d| {
                        let outline: Vec<Value> = d.outline.iter().take(64).map(|p| json!([mm(p[0]), mm(p[1])])).collect();
                        let mut o = json!({"id": d.id, "outline": outline});
                        d.home.put_in(&mut o);
                        if let Some(t) = &d.tag {
                            o["tag"] = json!(text(t));
                        }
                        o
                    })
                    .collect();
                let mut o = json!({"name": text(&v.name), "looks_at": v.looks_at.word(), "devices": devices});
                // Not rounded: a small scale (1:5000 is 0.0002) would round away.
                if v.scale.is_finite() && v.scale > 0.0 {
                    o["scale"] = json!(v.scale);
                }
                o
            })
            .take(64)
            .collect();
        let mut sheet = json!({"name": text(&self.sheet_name), "size": [mm(self.sheet_size[0]), mm(self.sheet_size[1])]});
        if let Some([a, b]) = self.drawing_area {
            sheet["drawing_area"] = json!([[mm(a[0]), mm(a[1])], [mm(b[0]), mm(b[1])]]);
        }
        let devices: Vec<Value> = self
            .devices
            .iter()
            .map(|d| {
                let mut o = json!({"id": d.id, "exported": d.exported});
                d.home.put_in(&mut o);
                if let Some(s) = &d.in_3d {
                    o["in_3d"] = s.to_json();
                }
                o
            })
            .collect();
        let mut map = json!({
            "format": FORMAT,
            "version": VERSION,
            "made_by": text(&self.made_by),
            "built_from": self.built_from,
            "enclosure": self.enclosure,
            "sheet": sheet,
            "views": views,
            "devices": devices,
        });
        if let Some(d) = &self.dxf {
            map["dxf"] = json!({"bytes": d.bytes});
            if let Some(h) = &d.sha256 {
                map["dxf"]["sha256"] = json!(h);
            }
        }
        map
    }

    /// The map's file: its JSON, laid out for people, and a newline.
    ///
    /// # Errors
    /// `other` in words if the JSON cannot be written, so an empty map is never written in its place.
    pub fn to_file(&self) -> Result<Vec<u8>, Error> {
        let mut s = serde_json::to_string_pretty(&self.to_json()).map_err(|e| Error::Other(format!("the drawing map could not be written: {e}")))?;
        s.push('\n');
        Ok(s.into_bytes())
    }
}
