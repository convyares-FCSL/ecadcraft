//! The drawing map file (`ecad.panel-drawing`, version 3): where each device's outline lies on one sheet of a
//! drawing made by a 3D program from a panel exchange file, read strictly into the model's [`DrawingMap`] and what only the file
//! says ([`MapFile`]).
//!
//! # Semantics
//! - The file names the enclosure as `enc-<32 hex>`, devices as `cmp-<32 hex>` and the exchange it was built
//!   from by its fingerprint (64 hex digits), as the panel exchange file writes them.
//! - Reading is strict: at most [`MAX_BYTES`], the exact format and version, no unknown field, every limit of
//!   [`DrawingMap::problem`]. Every refusal is in words (`The drawing map is not one ECAD can read: view 3 has a
//!   point outside the sheet.`), never a panic.
//! - Every entry, in a view and in `devices`, names the device's enclosure, which is the map's, and its own location as the
//!   exchange file gave it. The project keeps the [`DrawingMap`] and no locations, so they are known only while the file is
//!   there ([`MapFile::locations`]).
//! - A face is one word of a closed list (`plate`, `door`, `left`, `right`, `top`, `bottom`); a view may also look at
//!   `other` (a section). ECAD places on the plate and the door only: a view of another face is kept as `other`, and a
//!   place on one as not known.
//! - `dxf` says which DXF the map was written with ([`DxfMark`]): the two are files of their own, and a reader that comes
//!   between them, or after a run that stopped there, finds a new one beside an old one. Whoever reads both from files checks it.
//! - `devices`, when given, says what each device was built from and how it stands in 3D; what a side does not
//!   say is left out.
//!
//! Excludes: the DXF itself (read by the engine) and the underlay that holds the map.

use std::collections::BTreeMap;

use ecad_model::DeviceId;
use ecad_model::objects::underlay::{AssetHash, DrawingMap, LooksAt, MapBuilt, MapDevice, MapPlace, MapSheet, MapState, MapText, MapView, SheetPt};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::CmdError;
use crate::panel::exchange::{EnclosureFace, ExchangeLocation, device_id, device_text, enclosure_id, id_text, item_id, item_text, version_words};

/// The file's `format`.
pub const FORMAT: &str = "ecad.panel-drawing";
/// The one version read and written.
pub const VERSION: u32 = 3;
/// Largest file read, in bytes.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

/// A drawing map file as read.
#[derive(Debug, Clone, PartialEq)]
pub struct MapFile {
    /// What the project keeps of it.
    pub map: DrawingMap,
    /// The location of each device it names, as the panel exchange file gave it.
    pub locations: BTreeMap<DeviceId, ExchangeLocation>,
    /// The DXF it was written with.
    pub dxf: DxfMark,
}

/// What a map says of the DXF it was written with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DxfMark {
    /// Its length in bytes.
    pub bytes: u64,
    /// The SHA-256 of its bytes; `None` when the 3D program could not read its own file back.
    pub sha256: Option<AssetHash>,
}

impl DxfMark {
    /// Whether the DXF of `bytes` bytes whose SHA-256 is `hash` is the one meant.
    pub fn is_of(&self, bytes: usize, hash: &AssetHash) -> bool {
        u64::try_from(bytes) == Ok(self.bytes) && self.sha256.as_ref().is_none_or(|h| h == hash)
    }
}

/// What a view shows, in the file's words: a face, or anything else.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FileLooksAt {
    Plate,
    Door,
    Left,
    Right,
    Top,
    Bottom,
    Other,
}

impl From<FileLooksAt> for LooksAt {
    fn from(l: FileLooksAt) -> LooksAt {
        match l {
            FileLooksAt::Plate => LooksAt::Plate,
            FileLooksAt::Door => LooksAt::Door,
            FileLooksAt::Left | FileLooksAt::Right | FileLooksAt::Top | FileLooksAt::Bottom | FileLooksAt::Other => LooksAt::Other,
        }
    }
}

impl From<LooksAt> for FileLooksAt {
    fn from(l: LooksAt) -> FileLooksAt {
        match l {
            LooksAt::Plate => FileLooksAt::Plate,
            LooksAt::Door => FileLooksAt::Door,
            LooksAt::Other => FileLooksAt::Other,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileMap {
    format: String,
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    made_by: Option<MapText>,
    built_from: String,
    dxf: FileDxf,
    enclosure: String,
    sheet: MapSheet,
    views: Vec<FileView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    devices: Vec<FileBuilt>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDxf {
    bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileView {
    name: MapText,
    looks_at: FileLooksAt,
    devices: Vec<FileDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scale: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDevice {
    id: String,
    enclosure: String,
    location: ExchangeLocation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tag: Option<MapText>,
    outline: Vec<SheetPt>,
}

/// A device of the 3D model: as the panel exchange file gave it, and as it stands in 3D.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileBuilt {
    id: String,
    enclosure: String,
    location: ExchangeLocation,
    exported: FileState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    in_3d: Option<FileState>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    placement: Option<FilePlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manufacturer: Option<MapText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manufacturer_part_no: Option<MapText>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePlace {
    face: EnclosureFace,
    at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rail: Option<String>,
}

impl FileState {
    fn of(s: &MapState) -> FileState {
        FileState {
            placement: s.place.as_ref().map(|p| FilePlace { face: p.face.into(), at: p.at, rail: p.rail.map(item_text) }),
            size: s.size,
            manufacturer: s.manufacturer.clone(),
            manufacturer_part_no: s.manufacturer_part_no.clone(),
        }
    }

    fn read(self) -> Result<MapState, CmdError> {
        let place = match self.placement {
            Some(p) => {
                let rail = match p.rail {
                    Some(r) => Some(item_id(&r).ok_or_else(|| bad(format!("`{r}` is not a rail id")))?),
                    None => None,
                };
                p.face.placed_on().map(|face| MapPlace { face, at: p.at, rail })
            }
            None => None,
        };
        Ok(MapState { place, size: self.size, manufacturer: self.manufacturer, manufacturer_part_no: self.manufacturer_part_no })
    }
}

fn bad(why: impl std::fmt::Display) -> CmdError {
    CmdError::refused(format!("The drawing map is not one ECAD can read: {why}."))
}

/// The devices' locations as the entries give them, each entry checked.
struct Belonging {
    /// The map's enclosure, as the file writes it.
    enclosure: String,
    locations: BTreeMap<DeviceId, ExchangeLocation>,
}

impl Belonging {
    fn take(&mut self, id: DeviceId, enclosure: &str, location: ExchangeLocation) -> Result<(), CmdError> {
        let name = device_text(id);
        if enclosure != self.enclosure {
            return Err(bad(format!("{name} is in enclosure `{enclosure}`, and the map is for `{}`", self.enclosure)));
        }
        if !location.is_well_formed() {
            return Err(bad(format!("{name}'s location `{}` ({}) is not an id and a designation", location.id, location.designation)));
        }
        if self.locations.get(&id).is_some_and(|l| *l != location) {
            return Err(bad(format!("it gives {name} two locations")));
        }
        self.locations.insert(id, location);
        Ok(())
    }
}

/// Read a drawing map file.
///
/// # Errors
/// More than [`MAX_BYTES`]; not JSON of this shape (an unknown field, a text over 256 characters, a number that
/// is not one, a face not in the list); another format or version; an id or fingerprint that is not one; an entry of
/// another enclosure, or a device with two locations; anything
/// [`DrawingMap::problem`] refuses.
///
/// # Example
/// ```
/// let text = r#"{"format":"ecad.panel-drawing","version":3,
///   "built_from":"9f2c000000000000000000000000000000000000000000000000000000000000",
///   "dxf":{"bytes":4096},
///   "enclosure":"enc-00000000000000000000000000000020",
///   "sheet":{"name":"Panel +CP1","size":[420,297]},
///   "views":[{"name":"Front","looks_at":"plate","devices":[
///     {"id":"cmp-00000000000000000000000000000051","enclosure":"enc-00000000000000000000000000000020",
///      "location":{"id":"loc-00000000000000000000000000000011","designation":"+CP1+DOOR"},
///      "tag":"-K01","outline":[[0,0],[10,0],[10,20]]}]}]}"#;
/// let file = ecad_electrical::panel::drawing_map::read(text.as_bytes()).unwrap();
/// assert_eq!(file.map.device_entries(), 1);
/// assert_eq!(file.locations.values().next().unwrap().designation, "+CP1+DOOR");
/// ```
pub fn read(bytes: &[u8]) -> Result<MapFile, CmdError> {
    if bytes.len() > MAX_BYTES {
        return Err(bad(format!("it is larger than {} MiB", MAX_BYTES / (1024 * 1024))));
    }
    let head: Value = serde_json::from_slice(bytes).map_err(bad)?;
    if head.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(bad(format!("its format is not {FORMAT}")));
    }
    if head.get("version").and_then(Value::as_u64) != Some(u64::from(VERSION)) {
        let what = "update the 3D program's ECAD plugin, export the panel again, import it into a new 3D design and draw it there";
        return Err(bad(version_words(&head, VERSION, what)));
    }
    let f: FileMap = serde_json::from_value(head).map_err(bad)?;
    let built_from = AssetHash::parse(&f.built_from).ok_or_else(|| bad("its built_from is not a fingerprint (64 hex digits)"))?;
    let sha256 = f.dxf.sha256.map(|h| AssetHash::parse(&h).ok_or_else(|| bad("its dxf's sha256 is not 64 hex digits"))).transpose()?;
    let dxf = DxfMark { bytes: f.dxf.bytes, sha256 };
    let enclosure = enclosure_id(&f.enclosure).ok_or_else(|| bad(format!("its enclosure `{}` is not an enclosure id", f.enclosure)))?;
    let mut belonging = Belonging { enclosure: f.enclosure, locations: BTreeMap::new() };
    let mut views = Vec::with_capacity(f.views.len());
    for (i, v) in f.views.into_iter().enumerate() {
        let mut devices = Vec::with_capacity(v.devices.len());
        for d in v.devices {
            let id = device_id(&d.id).ok_or_else(|| bad(format!("view {} names `{}`, which is not a device id", i + 1, d.id)))?;
            belonging.take(id, &d.enclosure, d.location)?;
            devices.push(MapDevice { id, tag: d.tag, outline: d.outline });
        }
        views.push(MapView { name: v.name, looks_at: v.looks_at.into(), devices, scale: v.scale });
    }
    let mut built = Vec::with_capacity(f.devices.len());
    for d in f.devices {
        let id = device_id(&d.id).ok_or_else(|| bad(format!("its devices name `{}`, which is not a device id", d.id)))?;
        belonging.take(id, &d.enclosure, d.location)?;
        built.push(MapBuilt { id, exported: d.exported.read()?, in_3d: d.in_3d.map(FileState::read).transpose()? });
    }
    let map = DrawingMap { made_by: f.made_by, built_from, enclosure, sheet: f.sheet, views, devices: built };
    if let Some(why) = map.problem() {
        return Err(bad(why));
    }
    Ok(MapFile { map, locations: belonging.locations, dxf })
}

/// The text of `file`, as a 3D program writes it (for tests and for agents that build one).
///
/// # Errors
/// A device of the map has no location in `file`, or the map does not serialise (never for one [`read`] gave).
pub fn text(file: &MapFile) -> Result<String, CmdError> {
    let map = &file.map;
    let enclosure = id_text("enc", &map.enclosure.hex());
    let location = |id: &DeviceId| {
        let unknown = || CmdError::refused(format!("The drawing map could not be written: {} has no location.", device_text(*id)));
        file.locations.get(id).cloned().ok_or_else(unknown)
    };
    let mut views = Vec::with_capacity(map.views.len());
    for v in &map.views {
        let mut devices = Vec::with_capacity(v.devices.len());
        for d in &v.devices {
            devices.push(FileDevice {
                id: device_text(d.id),
                enclosure: enclosure.clone(),
                location: location(&d.id)?,
                tag: d.tag.clone(),
                outline: d.outline.clone(),
            });
        }
        views.push(FileView { name: v.name.clone(), looks_at: v.looks_at.into(), devices, scale: v.scale });
    }
    let mut devices = Vec::with_capacity(map.devices.len());
    for d in &map.devices {
        devices.push(FileBuilt {
            id: device_text(d.id),
            enclosure: enclosure.clone(),
            location: location(&d.id)?,
            exported: FileState::of(&d.exported),
            in_3d: d.in_3d.as_ref().map(FileState::of),
        });
    }
    let f = FileMap {
        format: FORMAT.to_string(),
        version: VERSION,
        made_by: map.made_by.clone(),
        built_from: map.built_from.hex(),
        dxf: FileDxf { bytes: file.dxf.bytes, sha256: file.dxf.sha256.map(|h| h.hex()) },
        enclosure,
        sheet: map.sheet.clone(),
        views,
        devices,
    };
    serde_json::to_string_pretty(&f).map_err(|e| CmdError::refused(format!("The drawing map could not be written: {e}.")))
}
