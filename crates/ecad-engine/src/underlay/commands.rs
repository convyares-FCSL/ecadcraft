//! The underlay's session commands: `underlay` (place), `modifyunderlay`, `deleteunderlay` and `underlayinfo`.
//!
//! # Semantics
//! - A person names a file (`path`); an agent passes the DXF's text (`dxf`), and its underlay has no path. A relative path is
//!   read from the project's folder, and a file under that folder is kept relative to it.
//! - Placing reads the DXF, keeps its bytes in the project and puts it on a page of any kind that has none, in one
//!   transaction, fitted inside the frame above the title block. The file is not read again after that.
//! - Its place is where the bottom-left corner of what the DXF holds sits, wherever the DXF has its origin.
//! - The DXF's bytes and the step go into the file before the command answers.
//! - Every refusal is in words and records nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::Point;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::panel::underlay as rules;
use ecad_model::geometry::geom::extents;
use ecad_model::objects::underlay::{Asset, AssetHash, DXF_MEDIA, SourcePath};
use ecad_model::{Op, PageId, Underlay, UnderlayId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Command;
use crate::commands::{in_any_page, in_project};
use crate::import::dxf::{Caps, Read, read};
use crate::project::Project;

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

/// `path` read from the home folder when it starts with `~`, and from the project's folder when relative.
pub(crate) fn resolve(p: &Project, path: &str) -> PathBuf {
    let home = crate::file::home();
    let given = ecad_file::binding::expand_home(path.trim(), home.as_deref()).unwrap_or_else(|_| PathBuf::from(path.trim()));
    match p.path.as_deref().map(Path::new).and_then(Path::parent) {
        Some(folder) if given.is_relative() => folder.join(given),
        _ => given,
    }
}

/// `path` as kept: relative to the project's folder (with `/`) when it lies under it, else as given.
fn source(p: &Project, path: &str) -> Result<SourcePath, CmdError> {
    let given = Path::new(path.trim());
    let folder = p.path.as_deref().map(Path::new).and_then(Path::parent);
    let kept = match folder.and_then(|f| given.strip_prefix(f).ok()) {
        Some(rel) if given.is_absolute() && !rel.as_os_str().is_empty() => {
            rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
        }
        _ => path.trim().to_string(),
    };
    kept.parse().map_err(|_| CmdError::input("The path is longer than 1,024 characters or holds a hidden character."))
}

/// The DXF a command gives, from a file (with the path to keep) or as text.
fn input(p: &Project, path: Option<&str>, dxf: Option<String>) -> Result<(Dxf, Option<SourcePath>), CmdError> {
    match (path, dxf) {
        (Some(path), None) => {
            let (at, cap) = (resolve(p, path), Caps::UNDERLAY.max_bytes);
            if ecad_store::disk::len(&at).unwrap_or(0) > cap as u64 {
                return Err(CmdError::refused(format!("{} is larger than {} MB.", path.trim(), cap / (1024 * 1024))));
            }
            let bytes = ecad_store::disk::read_all(&at, cap as u64).map_err(|e| CmdError::refused(format!("Cannot read {}: {e}.", path.trim())))?;
            Ok((dxf_of(bytes)?, Some(source(p, path)?)))
        }
        (None, Some(text)) => Ok((dxf_of(text.into_bytes())?, None)),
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

/// Puts a DXF on a page as its background, under everything else there (`{path | dxf, page?, at?, scale?}`).
///
/// A person gives `path`; an agent gives the DXF's text as `dxf`. The page may be of any kind and holds at most one.
/// It is fitted inside the frame above the title block unless `scale` or `at` says otherwise. The project keeps its
/// own copy, so the file is not needed again. It means nothing electrical, and names no device. Refused: a file that is
/// not a DXF, over 16 MB, 200,000 shapes, 4,000,000 points or 2,000,000 entities once its blocks are exploded.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct UnderlayParams {
    /// The DXF file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The DXF's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dxf: Option<String>,
    /// The page (default: the one shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Its bottom-left corner on the page, paper mm (default: centred).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Paper mm per mm of the DXF, 0.01 to 100 (default: the largest that fits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
}

/// What `underlay` placed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnderlayReply {
    pub underlay: UnderlayId,
    pub page: PageId,
    /// The page's number.
    pub number: String,
    pub scale: f64,
    /// What the DXF holds that is not drawn, in words (`412 hatches`); empty when nothing.
    pub skipped: String,
    pub message: String,
}
impl Reply for UnderlayReply {}

/// `underlay`: a DXF as a page's background.
pub enum Place {}
impl Request for Place {
    const ID: &'static str = "underlay";
    type Params = UnderlayParams;
    type Reply = UnderlayReply;
}

impl Command for Place {
    fn run(params: UnderlayParams, s: &mut Session) -> Result<UnderlayReply, CmdError> {
        in_project(s, |p, pg, shown| {
            let page = params.page.unwrap_or(shown);
            rules::check_page(p.ledger.document(), page)?;
            let (dxf, source) = input(p, params.path.as_deref(), params.dxf)?;
            let doc = p.ledger.document();
            let size = extents(&dxf.read.prims).map_or([1.0, 1.0], |(lo, hi)| [hi.x - lo.x, hi.y - lo.y]);
            let (fitted, scale) = match params.scale {
                Some(sc) => (rules::centred(doc, page, size, sc), sc),
                None => rules::fit(doc, page, size),
            };
            let u = Underlay { page, source, dxf: dxf.hash, at: params.at.map_or(fitted, |a| a.0), scale };
            if let Some(why) = u.problem() {
                return Err(CmdError::refused(format!("The drawing cannot be placed: {why}.")));
            }
            let skipped = dxf.read.skipped_words();
            let id: UnderlayId = p.ids.fresh();
            keep(p, dxf);
            p.apply_edit(pg, Place::ID, "Place background drawing", vec![Op::CreateUnderlay { id, underlay: Box::new(u) }])?;
            p.write_bytes_now(pg);
            let number = ecad_model::document::book::page_number(p.ledger.document(), page);
            let message = format!("Placed the background drawing on page {number} ({}).", rules::scale_words(scale));
            pg.echo(message.clone());
            Ok(UnderlayReply { underlay: id, page, number, scale, skipped, message })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// modifyunderlay

/// Changes a background drawing's place or scale (`{underlay | page, at?, scale?}`), in one transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ModifyunderlayParams {
    /// The background drawing, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<UnderlayId>,
    /// The page it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Its bottom-left corner on the page, paper mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Paper mm per mm of the DXF, 0.01 to 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
}

/// What `modifyunderlay` or `deleteunderlay` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnderlayDone {
    pub message: String,
}
impl Reply for UnderlayDone {}

/// `modifyunderlay`: change a background drawing.
pub enum Modifyunderlay {}
impl Request for Modifyunderlay {
    const ID: &'static str = "modifyunderlay";
    type Params = ModifyunderlayParams;
    type Reply = UnderlayDone;
}

impl Command for Modifyunderlay {
    fn run(params: ModifyunderlayParams, s: &mut Session) -> Result<UnderlayDone, CmdError> {
        in_project(s, |p, pg, _| {
            let (id, u) = rules::named(p.ledger.document(), params.underlay, params.page)?;
            let after = Underlay { at: params.at.map_or(u.at, |a| a.0), scale: params.scale.unwrap_or(u.scale), ..u.clone() };
            if after == u {
                return Ok(UnderlayDone { message: "Nothing to change.".into() });
            }
            if let Some(why) = after.problem() {
                return Err(CmdError::refused(format!("The drawing cannot be changed: {why}.")));
            }
            p.apply_edit(
                pg,
                Modifyunderlay::ID,
                "Change background drawing",
                vec![Op::ModifyUnderlay { id, before: Box::new(u), after: Box::new(after) }],
            )?;
            Ok(UnderlayDone { message: "Changed the background drawing.".into() })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// deleteunderlay

/// Takes a background drawing off its page (`{underlay | page}`); the page stays. Its kept copy stays in history.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct DeleteunderlayParams {
    /// The background drawing, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<UnderlayId>,
    /// The page it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `deleteunderlay`: take a background drawing off its page.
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
            p.apply_edit(pg, Deleteunderlay::ID, "Delete background drawing", vec![Op::DeleteUnderlay { id, underlay: Box::new(u) }])?;
            let message = format!("Deleted the background drawing on page {number}. Press u to bring it back.");
            pg.echo(message.clone());
            Ok(UnderlayDone { message })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// underlayinfo

/// What a page's background drawing is (`{underlay | page}`): the file it came from, its place, its scale and what of the
/// DXF is not drawn. Records nothing.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct UnderlayinfoParams {
    /// The background drawing, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay: Option<UnderlayId>,
    /// The page it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// What `underlayinfo` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnderlayinfoReply {
    pub underlay: UnderlayId,
    pub page: PageId,
    /// The file it was placed from; null when it was placed from data.
    pub source: Option<String>,
    /// Its bottom-left corner on the page, paper mm.
    pub at: Point,
    pub scale: f64,
    /// What the DXF holds that is not drawn, in words (`412 hatches`), or why its kept copy cannot be read.
    pub skipped: String,
}
impl Reply for UnderlayinfoReply {}

/// `underlayinfo`: what a page's background drawing is.
pub enum Underlayinfo {}
impl Request for Underlayinfo {
    const ID: &'static str = "underlayinfo";
    type Params = UnderlayinfoParams;
    type Reply = UnderlayinfoReply;
}

/// What of the kept DXF `dxf` is not drawn, in words, or why it cannot be read; empty when all of it is drawn.
pub fn skipped_words(p: &Project, page: PageId, dxf: &AssetHash) -> String {
    super::cache::warm(&p.ledger, page);
    match super::cache::get(dxf) {
        Some(Ok(r)) => r.skipped_words(),
        Some(Err(e)) => e.to_string(),
        None => String::new(),
    }
}

impl Command for Underlayinfo {
    fn run(params: UnderlayinfoParams, s: &mut Session) -> Result<UnderlayinfoReply, CmdError> {
        in_any_page(s, |p, _| {
            let (id, u) = rules::named(p.ledger.document(), params.underlay, params.page)?;
            let skipped = skipped_words(p, u.page, &u.dxf);
            Ok(UnderlayinfoReply {
                underlay: id,
                page: u.page,
                source: u.source.as_ref().map(ToString::to_string),
                at: Point(u.at),
                scale: u.scale,
                skipped,
            })
        })
    }
}
