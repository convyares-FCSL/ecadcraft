//! `exportdxf`: the project's pages as DXF files ([`super::dxf`]), one per page, into a folder or
//! returned as data. It reads the project and records nothing.

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed};
use crate::export::dxf::{self, DxfVersion, Options};
use crate::export::printbook::{self, Scope};
use crate::project::Project;
use crate::reports::commands::{ScopeParam, scope_of};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Exportdxf>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Exportdxf::ID, "Export DXF", crate::commands::input::typed::<Exportdxf>).noundo()]
}

/// The project's pages as DXF files, one per page (one per sheet of a generated page that runs
/// onto several), named `<project> <sheet number> <page title>.dxf` with the numbers zero-padded
/// to one width (`demo 01 Supply.dxf`) and only letters, digits, spaces, `-`, `_` and `.` kept. A
/// file of the same name in the folder is replaced. Without `folder` the files come back as data.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ExportdxfParams {
    /// "all" (default), {folder: id} or {pages: "100, 105-110"} (a report's sheet by its own number: "401").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScopeParam>,
    /// The folder to write the files into, made if missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Mono (everything in ink) or colour (wire colours and text-style colours; also `color` or
    /// `screen`); default the project's `print.colour`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<ecad_electrical::commands::input::Said<ecad_electrical::defaults::print::PrintColour>>,
    /// The DXF version; default 2018. Before 2007 text is in one code page, and other characters
    /// are written as `\U+` escapes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<DxfVersion>,
    /// Sheet text semi-bold as on screen (the default), or in its family's regular face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_weight: Option<crate::styles::draw::TextWeight>,
}

/// One DXF file `exportdxf` wrote, or made in memory.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ExportedFile {
    /// Its file name.
    pub name: String,
    /// The file written (null: made in memory only).
    pub path: Option<String>,
    /// The sheet's number (a continuation sheet's own: `401`).
    pub page: String,
    /// Which sheet of the page (1 unless a generated page runs onto several).
    pub sheet: usize,
    /// Its size.
    pub bytes: usize,
    /// The DXF itself, base64, when it was not written to a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

/// What `exportdxf` answers: the files, the page numbers that matched nothing, the notes and what
/// was exported in words.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ExportdxfReply {
    /// The files made, in book order.
    pub files: Vec<ExportedFile>,
    /// The DXF version written.
    pub version: DxfVersion,
    /// The page numbers asked for that match no page.
    pub unknown: Vec<String>,
    /// What the export noted, in words.
    pub notes: Vec<String>,
    /// What was exported, in words.
    pub message: String,
}

impl Reply for ExportdxfReply {}

/// Export `scope` of `p` as DXF into `folder` (or in memory).
///
/// # Errors
/// No page matches, a projection or writer failure, or a file that cannot be written (then
/// nothing is written).
pub(crate) fn export_project(
    p: &mut Project, scope: &Scope, colour: bool, version: DxfVersion, text_weight: crate::styles::draw::TextWeight, folder: Option<&str>,
    progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<ExportdxfReply, CmdError> {
    // The title blocks show the pending marker as the screen does.
    p.refresh_pending();
    let o = Options { colour, version, when: p.frame.as_of, text_weight, wire_order: p.display.extras.wire_order };
    let project = super::output_stem(p);
    let doc = p.ledger.document();
    let resolved = printbook::resolve_with(doc, scope, p.derived().page_reports(doc)).map_err(CmdError::from)?;
    let files = p.images_for(doc, &resolved.pages);
    let mut done = dxf::export(doc, &project, &resolved.pages, &files, &p.display.views, p.tolerance, p.derived().page_reports(doc), o, progress)
        .map_err(CmdError::from)?;
    // A range that names some sheets of a report exports just those.
    done.retain(|f| resolved.prints(f.page, f.sheet.saturating_sub(1)));
    let mut notes = resolved.notes;
    let left_out = |f: &dxf::DxfFile| f.sheet == 1 && ecad_electrical::images::on_page(doc, f.page).next().is_some();
    let without: Vec<&str> = done.iter().filter(|f| left_out(f)).map(|f| f.number.as_str()).collect();
    if !without.is_empty() {
        notes.push(format!("A DXF holds no images: those on page {} are left out.", without.join(", ")));
    }
    let paths: Vec<Option<String>> = match folder {
        Some(f) => dxf::write_all(f, &done).map_err(CmdError::from)?.into_iter().map(Some).collect(),
        None => vec![None; done.len()],
    };
    let total: usize = done.iter().map(|f| f.bytes.len()).sum();
    let files: Vec<ExportedFile> = done
        .iter()
        .zip(paths)
        .map(|(f, path)| ExportedFile {
            name: f.name.clone(),
            data: path.is_none().then(|| printbook::base64(&f.bytes)),
            path,
            page: f.number.clone(),
            sheet: f.sheet,
            bytes: f.bytes.len(),
        })
        .collect();
    let pages = resolved.pages.len();
    let pages_words = if pages == 1 { "1 page".to_string() } else { format!("{pages} pages") };
    let files_words = if files.len() == 1 { "1 file".to_string() } else { format!("{} files", files.len()) };
    let message = match folder {
        Some(f) => format!("Exported {pages_words} as DXF {} to {f} ({files_words}, {} KB).", version.words(), total.div_ceil(1024)),
        None => format!("Exported {pages_words} as DXF {} ({files_words}, {} KB).", version.words(), total.div_ceil(1024)),
    };
    Ok(ExportdxfReply { files, version, unknown: resolved.unknown, notes, message })
}

/// `exportdxf`: the project's pages as DXF files.
pub enum Exportdxf {}
impl Request for Exportdxf {
    const ID: &'static str = "exportdxf";
    type Params = ExportdxfParams;
    type Reply = ExportdxfReply;
}

impl Command for Exportdxf {
    fn run(params: ExportdxfParams, s: &mut Session) -> Result<ExportdxfReply, CmdError> {
        let scope = scope_of(params.scope)?;
        let version = params.version.unwrap_or_default();
        let folder = params.folder;
        let text_weight = params.text_weight.unwrap_or_default();
        // No `colour` given exports as the project's `print.colour` says (mono by default).
        let colour = params.colour.map(|c| c.0);
        let v = in_any_page(s, |p, _| {
            let mono = ecad_electrical::defaults::print::mono_of(p.ledger.document(), colour);
            export_project(p, &scope, !mono, version, text_weight, folder.as_deref(), &mut |_, _| true)
        })?;
        s.echo(v.message.clone());
        for n in &v.notes {
            s.echo(n.clone());
        }
        Ok(v)
    }
}
