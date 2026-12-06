//! The drawing map (`ecad.panel-drawing`, version 1) the plugin writes beside each sheet's DXF: where each
//! device's outline lies on the sheet, view by view, and the fingerprint of the panel exchange file the drawing
//! was built from.
//!
//! # Semantics
//! - Written to `docs/reference/panel-exchange.md`'s limits: at most 64 views, a device at most once in a view,
//!   outlines of 3 to 64 points inside the sheet, texts at most 256 characters, numbers rounded to 0.001 mm.
//! - The sheet's `drawing_area`, when given, is where the views lie, so ECAD crops the sheet's border off.
//! - Each view gives its `scale`, paper millimetres per real millimetre, unrounded.
//! - Devices keep the exchange's ids; a tag is written as the device had it when it was drawn.
//!
//! Excludes: reading maps (ECAD does) and the DXF (SolidCraft writes it).

use serde_json::{Value, json};

use crate::Error;

/// The file's `format`.
pub const FORMAT: &str = "ecad.panel-drawing";
/// The version written.
pub const VERSION: u64 = 1;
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
            LooksAt::Plate => "plate",
            LooksAt::Door => "door",
        }
    }
}

/// One device's outline in one view.
#[derive(Debug, Clone, PartialEq)]
pub struct MapDevice {
    pub id: String,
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

/// One sheet's map.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub made_by: String,
    pub built_from: String,
    pub enclosure: String,
    pub sheet_name: String,
    pub sheet_size: [f64; 2],
    /// The part of the sheet the views take up, bottom-left and top-right, inside the sheet's border: what ECAD
    /// crops to. `None` writes no area.
    pub drawing_area: Option<[[f64; 2]; 2]>,
    pub views: Vec<MapView>,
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
        json!({
            "format": FORMAT,
            "version": VERSION,
            "made_by": text(&self.made_by),
            "built_from": self.built_from,
            "enclosure": self.enclosure,
            "sheet": sheet,
            "views": views,
        })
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
