//! Underlays: 2D drawings from another program shown on a page under ECAD's own content, and the drawing
//! map that says where each device lies in one.
//!
//! # Semantics
//! - An [`Underlay`] sits on one drawn page (at most one per page). Its DXF is kept in the project file's
//!   `assets` table, named by [`AssetHash`]; `source` and `map_source` are the paths a person gave, kept so
//!   that the files can be read again (Reload) and their status shown. An underlay placed from data (an
//!   agent's) has no `source`.
//! - Underlays are kept in `Document.underlays` by [`UnderlayId`], made, changed and removed by
//!   `CreateUnderlay`, `ModifyUnderlay` and `DeleteUnderlay` (the whole record before and after).
//! - A [`DrawingMap`] comes with one sheet's DXF: for each view on the sheet, each device's outline in sheet
//!   millimetres. It names the enclosure and the panel exchange file's fingerprint it was built from
//!   (`built_from`). Device ids it names need not be in the project: they are a status, not an error.
//! - A map may also say what each device was built from and how it stands in 3D ([`MapBuilt`]): its place, size and
//!   part. Every value is optional; one that is not given is not known, never a difference.
//! - `enclosure`, when set, is the enclosure the map names; deleting the enclosure leaves the underlay with
//!   `enclosure: None` (it is still a drawing).
//!
//! This module excludes reading a DXF or a drawing map file (the engine's import and ecad-electrical's
//! `panel::drawing_map`), how an underlay is drawn, and its status.

use serde::{Deserialize, Serialize};

pub use crate::document::doc::settings::ContentHash as AssetHash;
use crate::geometry::geom::Pt;
use crate::naming::id::{DeviceId, EnclosureId, PageId, PanelItemId};
use crate::naming::text::Text;
use crate::objects::panel::{Face, MAX_MM};

/// Most characters of a path an underlay keeps.
pub const MAX_PATH: usize = 1024;
/// Most characters of a text value in a drawing map (a name, a tag).
pub const MAX_MAP_TEXT: usize = 256;
/// The largest coordinate in a drawing map, in sheet millimetres.
pub const MAX_SHEET_MM: f64 = 10_000.0;
/// Most views in one drawing map.
pub const MAX_VIEWS: usize = 64;
/// Most device entries in one view.
pub const MAX_VIEW_DEVICES: usize = 10_000;
/// Most device entries in a whole drawing map.
pub const MAX_MAP_DEVICES: usize = 100_000;
/// Fewest and most points of an outline.
pub const OUTLINE_POINTS: (usize, usize) = (3, 64);
/// The smallest and largest scale an underlay is drawn at (paper mm per sheet mm).
pub const SCALE_RANGE: (f64, f64) = (0.01, 100.0);

/// The media type of a kept DXF.
pub const DXF_MEDIA: &str = "image/vnd.dxf";

/// A file's bytes kept in the project (an underlay's DXF), with its media type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub media: String,
    pub bytes: std::sync::Arc<[u8]>,
}

/// A path as a person gave it.
pub type SourcePath = Text<MAX_PATH>;
/// A text value of a drawing map.
pub type MapText = Text<MAX_MAP_TEXT>;

/// The DXF layer a 3D program puts its own device tags on. ECAD draws the tags from the map instead, so a drawing
/// with a map leaves this layer out.
pub const TAGS_LAYER: &str = "ECAD-TAGS";

crate::word_enum! {
    /// What a view of a drawing map shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum LooksAt {
        /// The mounting plate.
        Plate,
        /// The door.
        Door,
        /// Anything else (a section, a side).
        #[default]
        Other,
    }
}

/// A point on a sheet, in sheet millimetres from its bottom-left corner.
pub type SheetPt = [f64; 2];

fn sheet_ok(p: &SheetPt) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() <= MAX_SHEET_MM)
}

/// The sheet a drawing map describes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapSheet {
    pub name: MapText,
    /// Its width and height.
    pub size: SheetPt,
    /// Its space inside the border and outside the title block: bottom-left and top-right corners.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing_area: Option<[SheetPt; 2]>,
}

/// One device in one view: its outline as drawn there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapDevice {
    pub id: DeviceId,
    /// Its tag when the map was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<MapText>,
    /// A closed polygon, in sheet millimetres.
    pub outline: Vec<SheetPt>,
}

impl MapDevice {
    /// Whether sheet point `p` is inside its outline.
    pub fn contains(&self, p: SheetPt) -> bool {
        let pts = &self.outline;
        let mut inside = false;
        let mut j = pts.len().wrapping_sub(1);
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts.get(j).copied().unwrap_or(pts[i]));
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}

/// One view of the sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapView {
    pub name: MapText,
    pub looks_at: LooksAt,
    pub devices: Vec<MapDevice>,
    /// The scale the view is drawn at on the sheet: sheet mm per real mm (0.2 is 1:5), more than 0 and at most 1;
    /// none when the program does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
}

/// Where a device sits on a face.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPlace {
    pub face: Face,
    /// Its centre in face millimetres.
    pub at: [f64; 2],
    /// The rail it sits on, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<PanelItemId>,
}

/// A device's place, size and part as one side has them; what is not known is `None`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<MapPlace>,
    /// Width, height and depth, before any turn on the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<MapText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<MapText>,
}

impl MapState {
    /// Whether every length is a finite number within ± [`MAX_MM`], and no size below 0.
    fn is_well_formed(&self) -> bool {
        let ok = |v: &f64| v.is_finite() && v.abs() <= MAX_MM;
        self.place.as_ref().is_none_or(|p| p.at.iter().all(ok)) && self.size.is_none_or(|s| s.iter().all(|v| ok(v) && *v >= 0.0))
    }
}

/// One device of the 3D model: as the panel exchange file gave it, and as it stands in 3D.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapBuilt {
    pub id: DeviceId,
    /// As the panel exchange file gave it.
    pub exported: MapState,
    /// As it stood in 3D when the drawing was made; none when it is no longer there or the program does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_3d: Option<MapState>,
}

/// Where each device's outline lies on one sheet of a drawing from another program.
///
/// # Example
/// ```
/// use ecad_model::objects::underlay::{DrawingMap, LooksAt, MapDevice, MapSheet, MapView};
/// let map = DrawingMap {
///     made_by: None,
///     built_from: ecad_model::objects::underlay::AssetHash([7; 32]),
///     enclosure: ecad_model::EnclosureId(1),
///     sheet: MapSheet { name: "Panel +CP1".parse().unwrap(), size: [420.0, 297.0], drawing_area: None },
///     views: vec![MapView {
///         name: "Front".parse().unwrap(),
///         looks_at: LooksAt::Plate,
///         devices: vec![MapDevice { id: ecad_model::DeviceId(2), tag: None, outline: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 20.0]] }],
///         scale: Some(0.2),
///     }],
///     devices: Vec::new(),
/// };
/// assert!(map.problem().is_none());
/// assert!(map.views[0].devices[0].contains([6.0, 4.0]));
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawingMap {
    /// The program that made it (`A 3D program 1.0`), if it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_by: Option<MapText>,
    /// The fingerprint of the panel exchange file it was built from.
    pub built_from: AssetHash,
    /// The enclosure it shows.
    pub enclosure: EnclosureId,
    pub sheet: MapSheet,
    pub views: Vec<MapView>,
    /// What each device was built from and how it stands in 3D, once each; empty when the program does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<MapBuilt>,
}

impl DrawingMap {
    /// How many device entries it has, over all views.
    pub fn device_entries(&self) -> usize {
        self.views.iter().map(|v| v.devices.len()).sum()
    }

    /// Why it is not well formed, if it is not: too many views or devices, an outline of too few or too
    /// many points, a number that is not finite or not within ± [`MAX_SHEET_MM`], a drawing area or outline point
    /// outside `[0, size]`, a drawing area whose corners are not in order, a device twice in a view or in `devices`, a
    /// place or size that is not a length on a panel.
    pub fn problem(&self) -> Option<String> {
        if self.views.len() > MAX_VIEWS {
            return Some(format!("it has more than {MAX_VIEWS} views"));
        }
        if self.device_entries() > MAX_MAP_DEVICES {
            return Some(format!("it has more than {MAX_MAP_DEVICES} device entries"));
        }
        if !sheet_ok(&self.sheet.size) || self.sheet.size.iter().any(|v| *v <= 0.0) {
            return Some("its sheet size is not a number more than 0 and at most 10000 mm".into());
        }
        let size = self.sheet.size;
        let on_sheet = |p: &[f64; 2]| sheet_ok(p) && (0.0..=size[0]).contains(&p[0]) && (0.0..=size[1]).contains(&p[1]);
        if self.sheet.drawing_area.is_some_and(|a| !a.iter().all(on_sheet)) {
            return Some("its drawing area has a point outside the sheet".into());
        }
        if self.sheet.drawing_area.is_some_and(|[lo, hi]| !(lo[0] < hi[0] && lo[1] < hi[1])) {
            return Some("its drawing area's first corner is not below and left of its second".into());
        }
        for (i, v) in self.views.iter().enumerate() {
            let n = i + 1;
            if v.scale.is_some_and(|s| !(s.is_finite() && s > 0.0 && s <= 1.0)) {
                return Some(format!("view {n}'s scale is not a number more than 0 and at most 1"));
            }
            if v.devices.len() > MAX_VIEW_DEVICES {
                return Some(format!("view {n} has more than {MAX_VIEW_DEVICES} devices"));
            }
            let mut seen = std::collections::BTreeSet::new();
            for d in &v.devices {
                if !seen.insert(d.id) {
                    return Some(format!("view {n} names device {} twice", d.id));
                }
                if d.outline.len() < OUTLINE_POINTS.0 || d.outline.len() > OUTLINE_POINTS.1 {
                    return Some(format!("view {n} has an outline of {} points (3 to 64)", d.outline.len()));
                }
                if !d.outline.iter().all(on_sheet) {
                    return Some(format!("view {n} has a point outside the sheet"));
                }
            }
        }
        if self.devices.len() > MAX_VIEW_DEVICES {
            return Some(format!("it has more than {MAX_VIEW_DEVICES} devices"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for d in &self.devices {
            if !seen.insert(d.id) {
                return Some(format!("its devices name {} twice", d.id));
            }
            if !d.exported.is_well_formed() || d.in_3d.as_ref().is_some_and(|s| !s.is_well_formed()) {
                return Some(format!("device {} has a place or size that is not a number within {MAX_MM} mm", d.id));
            }
        }
        None
    }

    /// The first view that shows device `d`, and its outline there.
    pub fn first_view_of(&self, d: DeviceId) -> Option<(usize, &MapDevice)> {
        self.views.iter().enumerate().find_map(|(i, v)| v.devices.iter().find(|x| x.id == d).map(|x| (i, x)))
    }
}

/// A drawing from another program on a page (stored intent).
///
/// # Semantics
/// `at` is where the kept drawing's bottom-left corner sits on the page, in paper millimetres: the drawing
/// area's corner when `crop` is on and the map gives one, else the sheet's origin. `scale` is paper mm per
/// sheet mm (1.0 draws it as drawn).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Underlay {
    /// The page it is drawn on.
    pub page: PageId,
    /// The enclosure its map names; `None` with no map, or once that enclosure is deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<EnclosureId>,
    /// The DXF's path as given; `None` for an underlay placed from data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourcePath>,
    /// The drawing map's path as given; `None` when it has no map or was placed from data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_source: Option<SourcePath>,
    /// The kept copy of the DXF, in the file's `assets` table.
    pub dxf: AssetHash,
    /// The drawing map as read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<DrawingMap>,
    pub at: Pt,
    pub scale: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub crop: bool,
}

impl Underlay {
    /// Why it is not well formed, if it is not: a scale outside [`SCALE_RANGE`], a position that is not a
    /// finite number, a map that is not well formed or that names another enclosure.
    pub fn problem(&self) -> Option<String> {
        if !(self.scale.is_finite() && self.scale >= SCALE_RANGE.0 && self.scale <= SCALE_RANGE.1) {
            return Some("its scale must be from 0.01 to 100".into());
        }
        if !(self.at.x.is_finite() && self.at.y.is_finite() && self.at.x.abs() <= MAX_SHEET_MM && self.at.y.abs() <= MAX_SHEET_MM) {
            return Some("its position must be a number within 10000 mm".into());
        }
        if let Some(m) = &self.map {
            if let Some(e) = m.problem() {
                return Some(format!("its drawing map is not well formed: {e}"));
            }
            if self.enclosure.is_some_and(|e| e != m.enclosure) {
                return Some("its enclosure is not the one its drawing map names".into());
            }
        }
        if self.enclosure.is_some() && self.map.is_none() {
            return Some("it names an enclosure but has no drawing map".into());
        }
        None
    }
}
