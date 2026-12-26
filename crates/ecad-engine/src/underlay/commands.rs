//! The underlay's session commands: `underlay` (place), `reloadunderlay`, `modifyunderlay`, `deleteunderlay` and
//! `underlayinfo`.
//!
//! # Semantics
//! - A person names files (`path`, `map_path`, `source`, `map_source`); an agent passes the DXF's text (`dxf`)
//!   and the map's JSON (`map`), and its underlay has no path ("placed from data"). Relative paths are read
//!   from the project's folder; a file of the exchange folder is kept from the home folder (`~/…`) and found again after the
//!   project's subfolder was made anew.
//! - From files, the DXF must be the one its map was written with: a reader between the 3D program's two files, or after a run
//!   that stopped there, is refused in words. In the exchange folder a DXF without a map is refused for the same reason.
//! - Placing reads the DXF (and `<same name>.map.json` beside it when there is one), keeps its bytes in the
//!   project, and adds a drawn page of type `plain` after the enclosure's panel layout page with the underlay on
//!   it, fitted inside the frame above the title block, in one transaction; or puts it on an empty drawn page given as `page`.
//! - The DXF's bytes and the step go into the file before the command answers.
//! - Reload reads the files (or the data) again: unchanged bytes record nothing; otherwise one `ModifyUnderlay`.
//! - A DXF that is not there yet is refused with the file's path and the steps that make it (the 3D program
//!   writes it), not as a file that cannot be read.
//! - Every refusal is in words and records nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::Point;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::pages::commands::sheets as page_rules;
use ecad_electrical::panel::underlay as rules;
use ecad_electrical::panel::{drawing_map, exchange, exchange_names};
use ecad_model::objects::underlay::{Asset, AssetHash, DXF_MEDIA, DrawingMap, SourcePath};
use ecad_model::{Document, EnclosureId, Op, PageId, Pt, Underlay, UnderlayId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Command;
use crate::commands::{in_any_page, in_project};
use crate::import::dxf::{Caps, Read, read};
use crate::project::Project;
use crate::underlay::exchange_folder::Folder;

/// A DXF read for an underlay: its bytes' hash, the bytes and what they hold.
struct Dxf {
    hash: AssetHash,
    bytes: Vec<u8>,
    read: Read,
}

fn dxf_of(bytes: Vec<u8>) -> Result<Dxf, CmdError> {
    let r = read(&bytes, &Caps::UNDERLAY).map_err(CmdError::from)?;
    if let Some(over) = r.over {
        return Err(CmdError::refused(over.words(&Caps::UNDERLAY)));
    }
    if r.prims.is_empty() {
        return Err(CmdError::refused(crate::title_blocks::dxf::EMPTY));
    }
    Ok(Dxf { hash: AssetHash(ecad_file::schema::asset_hash(&bytes)), bytes, read: r })
}

/// `path` read from the home folder when it starts with `~`, and from the project's folder when relative; a file of the
/// project's subfolder of the exchange folder is found where that is now.
pub(crate) fn resolve(p: &Project, path: &str) -> PathBuf {
    let home = crate::file::home();
    let given = ecad_file::binding::expand_home(path.trim(), home.as_deref()).unwrap_or_else(|_| PathBuf::from(path.trim()));
    let at = match p.path.as_deref().map(Path::new).and_then(Path::parent) {
        Some(folder) if given.is_relative() => folder.join(given),
        _ => given,
    };
    Folder::of_file(&at, p.id).and_then(|f| f.found_again(&at, p.id)).unwrap_or(at)
}

fn read_file(p: &Project, path: &str, cap: usize) -> Result<Vec<u8>, CmdError> {
    let at = resolve(p, path);
    if ecad_store::disk::len(&at).unwrap_or(0) > cap as u64 {
        return Err(CmdError::refused(format!("{path} is larger than {} MB.", cap / (1024 * 1024))));
    }
    ecad_store::disk::read_all(&at, cap as u64).map_err(|e| CmdError::refused(format!("Cannot read {path}: {e}.")))
}

/// The map beside a DXF: `<same name>.map.json`.
fn map_beside(dxf: &str) -> String {
    let stem = dxf.strip_suffix(".dxf").or_else(|| dxf.strip_suffix(".DXF")).unwrap_or(dxf);
    format!("{stem}.map.json")
}

/// `path` as kept: from the home folder for a file of the exchange folder, relative to the project's folder (with `/`) when it
/// lies under it, else as given.
fn source(p: &Project, path: &str) -> Result<SourcePath, CmdError> {
    let given = Path::new(path.trim());
    let too_long = |_| CmdError::input("The path is longer than 1,024 characters or holds a hidden character.");
    if let Some(kept) = exchange_names::from_home(given, p.id, crate::file::home().as_deref()) {
        return kept.parse().map_err(too_long);
    }
    let folder = p.path.as_deref().map(Path::new).and_then(Path::parent);
    let kept = match folder.and_then(|f| given.strip_prefix(f).ok()) {
        Some(rel) if given.is_absolute() && !rel.as_os_str().is_empty() => {
            rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
        }
        _ => path.trim().to_string(),
    };
    kept.parse().map_err(too_long)
}

/// Refused unless the DXF at `path` (its `bytes`) is the one the map at `map_path` was written with: the 3D program writes the
/// two one after the other, the map last. A map that names no hash must also not be older than its DXF.
fn check_pair(p: &Project, (path, bytes): (&str, &[u8]), map_path: &str, mark: &drawing_map::DxfMark) -> Result<(), CmdError> {
    let changed = |path: &str| ecad_store::disk::modified(&resolve(p, path)).ok();
    let in_order = || mark.sha256.is_some() || changed(path) <= changed(map_path);
    if mark.is_of(bytes.len(), &AssetHash(ecad_file::schema::asset_hash(bytes))) && in_order() {
        return Ok(());
    }
    Err(CmdError::refused(format!(
        "The drawing {} and its map do not belong together: the 3D program is still writing them, or stopped between the two. Send the \
         drawing again from the 3D program, then try again.",
        path.trim()
    )))
}

/// The DXF and map a command names: from files (with the paths to keep) or from data.
struct Input {
    dxf: Dxf,
    map: Option<DrawingMap>,
    source: Option<SourcePath>,
    map_source: Option<SourcePath>,
}

fn input(p: &Project, path: Option<&str>, map_path: Option<&str>, dxf: Option<String>, map: Option<String>) -> Result<Input, CmdError> {
    match (path, dxf) {
        (Some(path), None) => {
            if map.is_some() {
                return Err(CmdError::input("Give the map as `map_path` with `path`."));
            }
            if !ecad_store::disk::is_file(&resolve(p, path)) {
                return Err(CmdError::refused(format!(
                    "No drawing at {} yet. The 3D program makes it: Export for 3D writes the enclosure, SolidCraft's ECAD Panel \
                     plugin draws it to this DXF with its map beside it, then Place drawing reads it.",
                    path.trim()
                )));
            }
            let bytes = read_file(p, path, Caps::UNDERLAY.max_bytes)?;
            let beside = map_beside(path);
            let map_at = map_path.or_else(|| ecad_store::disk::is_file(&resolve(p, &beside)).then_some(beside.as_str()));
            let map = match map_at {
                Some(m) => {
                    let file = drawing_map::read(&read_file(p, m, drawing_map::MAX_BYTES)?)?;
                    check_pair(p, (path, &bytes), m, &file.dxf)?;
                    Some(file.map)
                }
                None if exchange_names::holds(&resolve(p, path), p.id) => {
                    return Err(CmdError::refused(format!(
                        "The drawing {} has no map beside it: the 3D program is still writing it, or stopped before the map. Send the \
                         drawing again from the 3D program, then try again.",
                        path.trim()
                    )));
                }
                None => None,
            };
            let map_source = map_at.map(|m| source(p, m)).transpose()?;
            Ok(Input { dxf: dxf_of(bytes)?, map, source: Some(source(p, path)?), map_source })
        }
        (None, Some(text)) => {
            if map_path.is_some() {
                return Err(CmdError::input("Give the map as `map` (its JSON) with `dxf`."));
            }
            let dxf = dxf_of(text.into_bytes())?;
            let map = map.map(|m| drawing_map::read(m.as_bytes())).transpose()?.map(|f| f.map);
            Ok(Input { dxf, map, source: None, map_source: None })
        }
        (Some(_), Some(_)) => Err(CmdError::input("Give `path` or `dxf`, not both.")),
        (None, None) => Err(CmdError::input("Give the DXF: `path` (a file) or `dxf` (its text).")),
    }
}

/// Keep `dxf`'s bytes in the project and its read copy in the session.
fn keep(p: &mut Project, dxf: Dxf) {
    p.ledger.keep_asset(dxf.hash, Asset { media: DXF_MEDIA.to_string(), bytes: dxf.bytes.into() });
    super::cache::put(dxf.hash, Ok(Arc::new(dxf.read)));
}

// ---------------------------------------------------------------------------------------------
// underlay

/// Places a drawing from 3D (a DXF and its drawing map) on a page of its own (`{location | enclosure, path |
/// dxf, map?, map_path?, page?, scale?, crop?}`).
///
/// A person gives `path` (the map is read from `map_path`, or `<same name>.map.json` beside the DXF when there
/// is one); an agent gives the DXF's text as `dxf` and the map's JSON as `map`. Without `page` a drawn page of
/// type `plain` is added after the enclosure's panel layout page; with `page`, that empty drawn page takes it.
/// The drawing is cropped to the map's drawing area unless `crop` is false, and fitted inside the frame above the title block unless
/// `scale` (paper mm per sheet mm, 0.01 to 100) is given. Refused: a file that is not a DXF, over 16 MB,
/// 200,000 shapes, 4,000,000 points or 2,000,000 entities once its blocks are exploded; a map for another enclosure.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct UnderlayParams {
    /// The enclosure's location, by its code (`+CP1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The enclosure, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<EnclosureId>,
    /// The DXF file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The drawing map file (default: `<same name>.map.json` beside the DXF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_path: Option<String>,
    /// The DXF's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dxf: Option<String>,
    /// The drawing map's JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    /// An empty drawn page to put it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Paper mm per sheet mm (default: the largest that fits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// Draw only the map's drawing area (default: on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<bool>,
}

/// What `underlay` placed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnderlayReply {
    pub underlay: UnderlayId,
    pub page: PageId,
    /// The page's number.
    pub number: String,
    pub scale: f64,
    /// How many device entries its map has (0 without one).
    pub devices: usize,
    /// How many shapes of the DXF were skipped, and which.
    pub skipped: usize,
    pub message: String,
}
impl Reply for UnderlayReply {}

/// `underlay`: place a drawing from 3D.
pub enum Place {}
impl Request for Place {
    const ID: &'static str = "underlay";
    type Params = UnderlayParams;
    type Reply = UnderlayReply;
}

fn enclosure_for(doc: &Document, params: &UnderlayParams, map: Option<&DrawingMap>) -> Result<Option<EnclosureId>, CmdError> {
    let named = if params.location.is_some() || params.enclosure.is_some() {
        Some(exchange::enclosure_of(doc, params.location.as_deref(), params.enclosure)?)
    } else {
        map.map(|m| m.enclosure).filter(|e| doc.enclosures().contains_key(e))
    };
    if let (Some(m), Some(e)) = (map, named) {
        rules::check_map_enclosure(doc, m, e)?;
    }
    Ok(named.filter(|_| map.is_some()))
}

impl Command for Place {
    fn run(params: UnderlayParams, s: &mut Session) -> Result<UnderlayReply, CmdError> {
        let reply = in_project(s, |p, pg, _| {
            let inp = input(p, params.path.as_deref(), params.map_path.as_deref(), params.dxf.clone(), params.map.clone())?;
            let doc = p.ledger.document();
            let enclosure = enclosure_for(doc, &params, inp.map.as_ref())?;
            if params.page.is_none() && enclosure.is_none() && params.location.is_none() && params.enclosure.is_none() {
                return Err(CmdError::input("Give `location`, `enclosure` or `page`."));
            }
            let crop = params.crop.unwrap_or(true) && inp.map.as_ref().is_some_and(|m| m.sheet.drawing_area.is_some());
            let title = inp.map.as_ref().map_or_else(|| "Drawing from 3D".to_string(), |m| format!("{} (3D)", m.sheet.name));
            let (page, mut ops) = match params.page {
                Some(page) => {
                    rules::check_page(doc, page)?;
                    if doc.items_on(page).next().is_some() {
                        return Err(CmdError::refused("That page is not empty; place the drawing on a new page."));
                    }
                    (page, Vec::new())
                }
                None => {
                    let after = enclosure.and_then(|e| ecad_electrical::panel::page_of(doc, e));
                    let kind = page_rules::NewPageKind::default();
                    let (ty, _) = page_rules::new_page_type(doc, &kind, after, Some("plain"))?;
                    let (id, _, mut add) = crate::pages::commands::sheets::new_page_ops_at(p, title.clone(), None, None, after, &[])?;
                    page_rules::stamp_new_page(&mut add, &kind, ty.as_ref());
                    (id, add)
                }
            };
            // The page as it will be, for fitting: the new page's own sheet.
            let mut after_doc = p.ledger.document().clone();
            for op in &ops {
                op.apply(&mut after_doc).map_err(|e| CmdError::refused(e.to_string()))?;
            }
            let size = rules::shown_size(inp.map.as_ref(), crop).unwrap_or_else(|| extents(&inp.dxf.read));
            let (at, scale) = match params.scale {
                Some(sc) => (rules::centred(&after_doc, page, size, sc), sc),
                None => rules::fit(&after_doc, page, size),
            };
            let devices = inp.map.as_ref().map_or(0, DrawingMap::device_entries);
            let skipped = inp.dxf.read.skipped;
            let u = Underlay { page, enclosure, source: inp.source, map_source: inp.map_source, dxf: inp.dxf.hash, map: inp.map, at, scale, crop };
            if let Some(why) = u.problem() {
                return Err(CmdError::refused(format!("The drawing cannot be placed: {why}.")));
            }
            let id: UnderlayId = p.ids.fresh();
            ops.push(Op::CreateUnderlay { id, underlay: Box::new(u) });
            keep(p, inp.dxf);
            p.apply_edit(pg, Place::ID, &format!("Place {title}"), ops)?;
            p.write_bytes_now(pg);
            p.pages.entry(page).or_default();
            let doc = p.ledger.document();
            let number = ecad_model::document::book::page_number(doc, page);
            let message = format!("Placed {title} on page {number} ({}, {devices} devices).", rules::scale_words(scale));
            pg.echo(message.clone());
            Ok(UnderlayReply { underlay: id, page, number, scale, devices, skipped, message })
        })?;
        in_any_page(s, |p, pg| p.open_page(pg, reply.page).map_err(CmdError::from))?;
        Ok(reply)
    }
}

/// The largest x and y a DXF's shapes reach (its sheet when it has no map).
fn extents(r: &Read) -> [f64; 2] {
    let mut out = [1.0f64, 1.0f64];
    let mut see = |p: &Pt| {
        out[0] = out[0].max(p.x);
        out[1] = out[1].max(p.y);
    };
    for p in &r.prims {
        match p {
            ecad_model::Primitive::Line { a, b } => {
                see(a);
                see(b);
            }
            ecad_model::Primitive::Polyline { vertices, .. } => vertices.iter().for_each(&mut see),
            ecad_model::Primitive::Arc { center, radius, .. } | ecad_model::Primitive::Circle { center, radius } => {
                see(&Pt::new(center.x + radius, center.y + radius));
            }
            ecad_model::Primitive::Text { at, .. } | ecad_model::Primitive::Point { at } => see(at),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// reloadunderlay

/// Reads a drawing from 3D again (`{underlay | page, dxf?, map?}`): from its files, or from the data an agent
/// passes. Unchanged bytes record nothing; otherwise one transaction. A map now for another enclosure is
/// refused.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ReloadunderlayParams {
    /// The drawing from 3D, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<UnderlayId>,
    /// The page it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// The DXF's text (an agent's reload).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dxf: Option<String>,
    /// The drawing map's JSON (an agent's reload; without it the kept map stays).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
}

/// What `reloadunderlay` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ReloadunderlayReply {
    /// Whether anything changed (and was recorded).
    pub changed: bool,
    pub message: String,
}
impl Reply for ReloadunderlayReply {}

/// `reloadunderlay`'s message when nothing changed (the app shows it in the person's language).
pub const UNCHANGED: &str = "The drawing has not changed.";

/// `reloadunderlay`: read the drawing again.
pub enum Reloadunderlay {}
impl Request for Reloadunderlay {
    const ID: &'static str = "reloadunderlay";
    type Params = ReloadunderlayParams;
    type Reply = ReloadunderlayReply;
}

impl Command for Reloadunderlay {
    fn run(params: ReloadunderlayParams, s: &mut Session) -> Result<ReloadunderlayReply, CmdError> {
        in_project(s, |p, pg, _| {
            let (id, u) = rules::named(p.ledger.document(), params.underlay, params.page)?;
            let inp = match (&params.dxf, &u.source) {
                (Some(_), _) => {
                    // An agent's reload without `map` keeps the kept map.
                    let mut i = input(p, None, None, params.dxf.clone(), params.map.clone())?;
                    if params.map.is_none() {
                        i.map.clone_from(&u.map);
                        i.map_source.clone_from(&u.map_source);
                    }
                    i
                }
                (None, Some(path)) => {
                    // A map named before is read again from where it was, or kept when its file is gone; none is
                    // looked for when there was none.
                    let named = u.map_source.as_ref().map(|m| m.as_str()).filter(|m| ecad_store::disk::is_file(&resolve(p, m)));
                    let mut i = input(p, Some(path.as_str()), named, None, None)?;
                    if named.is_none() {
                        i.map.clone_from(&u.map);
                        i.map_source.clone_from(&u.map_source);
                    }
                    i
                }
                (None, None) => return Err(CmdError::input("This drawing was placed from data: give `dxf` (and `map`) to reload it.")),
            };
            let doc = p.ledger.document();
            if let (Some(m), Some(e)) = (&inp.map, u.enclosure) {
                rules::check_map_enclosure(doc, m, e)?;
            }
            let after = Underlay {
                dxf: inp.dxf.hash,
                map: inp.map.clone(),
                enclosure: u.enclosure.or_else(|| inp.map.as_ref().map(|m| m.enclosure).filter(|e| doc.enclosures().contains_key(e))),
                ..u.clone()
            };
            let title = doc.pages().get(&u.page).map_or_else(String::new, |pg| pg.title.to_string());
            if after == u {
                let message = UNCHANGED.to_string();
                pg.echo(message.clone());
                return Ok(ReloadunderlayReply { changed: false, message });
            }
            if let Some(why) = after.problem() {
                return Err(CmdError::refused(format!("The drawing cannot be reloaded: {why}.")));
            }
            keep(p, inp.dxf);
            p.apply_edit(
                pg,
                Reloadunderlay::ID,
                &format!("Reload {title}"),
                vec![Op::ModifyUnderlay { id, before: Box::new(u), after: Box::new(after) }],
            )?;
            p.write_bytes_now(pg);
            let message = format!("Reloaded {title}.");
            pg.echo(message.clone());
            Ok(ReloadunderlayReply { changed: true, message })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// modifyunderlay

/// Changes a drawing from 3D's files, place, scale or crop (`{underlay | page, dxf_path?, map_path?, at?, scale?,
/// crop?}`), in one transaction. `at` is where its bottom-left corner sits on the page, paper mm.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ModifyunderlayParams {
    /// The drawing from 3D, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<UnderlayId>,
    /// The page it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// The DXF's file (empty: none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dxf_path: Option<String>,
    /// The map's file (empty: none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_path: Option<String>,
    /// Its bottom-left corner on the page, paper mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Paper mm per sheet mm, 0.01 to 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// Draw only the map's drawing area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<bool>,
}

/// What `modifyunderlay` or `deleteunderlay` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnderlayDone {
    pub message: String,
}
impl Reply for UnderlayDone {}

/// `modifyunderlay`: change a drawing from 3D.
pub enum Modifyunderlay {}
impl Request for Modifyunderlay {
    const ID: &'static str = "modifyunderlay";
    type Params = ModifyunderlayParams;
    type Reply = UnderlayDone;
}

fn optional_path(p: &Project, text: &str) -> Result<Option<SourcePath>, CmdError> {
    if text.trim().is_empty() { Ok(None) } else { source(p, text).map(Some) }
}

impl Command for Modifyunderlay {
    fn run(params: ModifyunderlayParams, s: &mut Session) -> Result<UnderlayDone, CmdError> {
        in_project(s, |p, pg, _| {
            let (id, u) = rules::named(p.ledger.document(), params.underlay, params.page)?;
            let mut after = u.clone();
            if let Some(t) = &params.dxf_path {
                after.source = optional_path(p, t)?;
            }
            if let Some(t) = &params.map_path {
                after.map_source = optional_path(p, t)?;
            }
            if let Some(at) = params.at {
                after.at = at.0;
            }
            if let Some(sc) = params.scale {
                after.scale = sc;
            }
            if let Some(c) = params.crop {
                after.crop = c;
            }
            if after == u {
                return Ok(UnderlayDone { message: "Nothing to change.".into() });
            }
            if let Some(why) = after.problem() {
                return Err(CmdError::refused(format!("The drawing cannot be changed: {why}.")));
            }
            p.apply_edit(
                pg,
                Modifyunderlay::ID,
                "Change drawing from 3D",
                vec![Op::ModifyUnderlay { id, before: Box::new(u), after: Box::new(after) }],
            )?;
            Ok(UnderlayDone { message: "Changed the drawing from 3D.".into() })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// deleteunderlay

/// Deletes a drawing from 3D from its page (`{underlay | page}`); the page stays. Its kept copy stays in history.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct DeleteunderlayParams {
    /// The drawing from 3D, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<UnderlayId>,
    /// The page it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `deleteunderlay`: delete a drawing from 3D.
pub enum Deleteunderlay {}
impl Request for Deleteunderlay {
    const ID: &'static str = "deleteunderlay";
    type Params = DeleteunderlayParams;
    type Reply = UnderlayDone;
}

impl Command for Deleteunderlay {
    fn run(params: DeleteunderlayParams, s: &mut Session) -> Result<UnderlayDone, CmdError> {
        in_project(s, |p, pg, _| {
            let (id, u) = rules::named(p.ledger.document(), params.underlay, params.page)?;
            let number = ecad_model::document::book::page_number(p.ledger.document(), u.page);
            p.apply_edit(pg, Deleteunderlay::ID, "Delete drawing from 3D", vec![Op::DeleteUnderlay { id, underlay: Box::new(u) }])?;
            let message = format!("Deleted the drawing from 3D on page {number}. Press u to bring it back.");
            pg.echo(message.clone());
            Ok(UnderlayDone { message })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// underlayinfo

/// What a drawing from 3D shows and its status (`{underlay | page}`). Records nothing.
///
/// The status is `current`, `changed` (its file differs from the kept copy), `missing` (its file is gone),
/// `out of date` (the panel changed since the map was built), `differs` (devices changed in 3D only),
/// `unknown devices`, `no device map` or `from data`.
/// `changes` lists what differs between the 3D and the panel now, by tag: added, removed, another tag, moved, resized
/// or another part, here since the export or `in 3D`. A length within 0.5 mm is the same. A location renamed or changed here
/// since the export is named while the map's file is there; a drawing placed from data does not say whose it was.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct UnderlayinfoParams {
    /// The drawing from 3D, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<UnderlayId>,
    /// The page it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// One device of the map, with its tag now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct MapDeviceInfo {
    pub device: ecad_model::DeviceId,
    /// Its tag now; null for a device not in the project.
    pub tag: Option<String>,
    /// The first view that shows it.
    pub view: String,
}

/// What `underlayinfo` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnderlayinfoReply {
    pub underlay: UnderlayId,
    pub page: PageId,
    /// The status word.
    pub status: String,
    /// The status as the page shows it; empty when current.
    pub words: String,
    pub source: Option<String>,
    pub map_source: Option<String>,
    pub scale: f64,
    /// The scale the drawing shows the panel at on paper (`1:5`): its map view's scale times `scale`; none when
    /// the map gives no view scale.
    pub drawing_scale: Option<String>,
    pub crop: bool,
    /// The fingerprint the map was built from, when it has one.
    pub built_from: Option<String>,
    pub devices: Vec<MapDeviceInfo>,
    /// Shapes the DXF holds that are not drawn, in words (`412 hatches`).
    pub skipped: String,
    /// What differs between the 3D and the panel now, one line each (`-K01 moved from rail 1 to rail 2`).
    pub changes: Vec<String>,
}
impl Reply for UnderlayinfoReply {}

/// `underlayinfo`: a drawing from 3D's status.
pub enum Underlayinfo {}
impl Request for Underlayinfo {
    const ID: &'static str = "underlayinfo";
    type Params = UnderlayinfoParams;
    type Reply = UnderlayinfoReply;
}

/// What is on disk for `u` now (`None` for an underlay placed from data). Each file is read only up to its cap;
/// a file over it counts as changed.
pub fn on_disk(p: &Project, u: &Underlay) -> Option<rules::OnDisk> {
    let path = u.source.as_ref()?;
    let at = resolve(p, path.as_str());
    let Ok(len) = ecad_store::disk::len(&at) else { return Some(rules::OnDisk { map_there: true, ..Default::default() }) };
    let kept = p.ledger.kept_asset(&u.dxf).map(|a| a.bytes.len() as u64);
    // A DXF the ledger did not keep (brought back from the file's history) is compared by its bytes only.
    let dxf_changed = kept.is_some_and(|k| k != len)
        || ecad_store::disk::read_all(&at, Caps::UNDERLAY.max_bytes as u64)
            .ok()
            .is_none_or(|b| AssetHash(ecad_file::schema::asset_hash(&b)) != u.dxf);
    let map_at = u.map_source.as_ref().map(|m| resolve(p, m.as_str()));
    let map_there = map_at.as_ref().is_none_or(|m| ecad_store::disk::is_file(m));
    let (mut map_changed, mut locations) = (false, Default::default());
    if let Some(m) = map_at.filter(|_| map_there) {
        let now = ecad_store::disk::read_all(&m, drawing_map::MAX_BYTES as u64).ok().and_then(|b| drawing_map::read(&b).ok());
        map_changed = now.as_ref().map(|f| &f.map) != u.map.as_ref();
        // The kept map has no locations; the same map's file gives them.
        locations = now.filter(|_| !map_changed).map(|f| f.locations).unwrap_or_default();
    }
    Some(rules::OnDisk { dxf_there: true, map_there, changed: dxf_changed || map_changed, locations })
}

/// The status of underlay `u` now: its files on disk and the project.
pub fn status_of(p: &Project, u: &Underlay) -> rules::Status {
    rules::status(p.ledger.document(), u, on_disk(p, u))
}

/// The status of underlay `u` now and what changed since its map was built, from one export.
pub fn status_and_changes_of(p: &Project, u: &Underlay) -> (rules::Status, Vec<rules::Change>) {
    rules::status_and_changes(p.ledger.document(), u, on_disk(p, u))
}

impl Command for Underlayinfo {
    fn run(params: UnderlayinfoParams, s: &mut Session) -> Result<UnderlayinfoReply, CmdError> {
        in_any_page(s, |p, _| {
            let doc = p.ledger.document();
            let (id, u) = rules::named(doc, params.underlay, params.page)?;
            let (status, changes) = status_and_changes_of(p, &u);
            // A file's status comes first and says nothing of the panel, so what changed is worked out on its own then.
            let by_file = matches!(status, rules::Status::Changed | rules::Status::Missing | rules::Status::MapMissing);
            let changes = if by_file { rules::changes(doc, &u) } else { changes };
            let devices = u
                .map
                .iter()
                .flat_map(|m| {
                    let mut seen = std::collections::BTreeSet::new();
                    m.views
                        .iter()
                        .flat_map(|v| v.devices.iter().map(move |d| (v, d)))
                        .filter(|(_, d)| seen.insert(d.id))
                        .map(|(v, d)| MapDeviceInfo {
                            device: d.id,
                            tag: doc.devices().get(&d.id).and_then(|x| x.tag.text().map(ToString::to_string)),
                            view: v.name.to_string(),
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            let skipped = match super::cache::get(&u.dxf) {
                Some(Ok(r)) => r.skipped_words(),
                Some(Err(e)) => e.to_string(),
                None => String::new(),
            };
            Ok(UnderlayinfoReply {
                underlay: id,
                page: u.page,
                status: status.word().to_string(),
                words: status.words(u.map.as_ref().and_then(|m| m.made_by.as_ref())),
                source: u.source.as_ref().map(ToString::to_string),
                map_source: u.map_source.as_ref().map(ToString::to_string),
                scale: u.scale,
                drawing_scale: rules::drawing_scale(&u).map(rules::scale_words),
                crop: u.crop,
                built_from: u.map.as_ref().map(|m| m.built_from.hex()),
                devices,
                skipped,
                changes: changes.iter().map(|c| c.said.english()).collect(),
            })
        })
    }
}
