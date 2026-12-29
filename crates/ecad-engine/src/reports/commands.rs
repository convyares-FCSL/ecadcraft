//! The commands that need the session: `printbook` (the PDF of the project's pages, through the
//! Print Book) and `reports` (opens the Reports window). The report lists (`bom`, `wirelist`, `wiretypes`,
//! `cablelist`) and the box (`locationbox`) are generic commands in
//! [`ecad_electrical::reports::commands`].

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::pages::frames::AsOf;
use ecad_model::{FolderId, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectError;
use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed};
use crate::export::printbook::{self, Options, Scope};
use crate::project::Project;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Printbook>(), Typed::of::<Reports>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Printbook::ID, "Print Book", crate::commands::input::typed::<Printbook>).noundo(),
        CommandSpec::new(Reports::ID, "Reports", crate::commands::input::typed::<Reports>).noundo(),
    ]
}

/// What `printbook` prints: "all", a folder or pages.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum ScopeParam {
    /// "all".
    Word(String),
    /// {folder: id}, {pages: "100, 105-110"} or {page: id, sheet: 0}.
    Pick {
        /// A folder's pages.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folder: Option<FolderId>,
        /// Page numbers and ranges.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pages: Option<String>,
        /// One page, whatever its number.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<PageId>,
        /// With `page`: only this sheet of it, from 0.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sheet: Option<usize>,
    },
}

impl ScopeParam {
    /// The pages `text` lists.
    #[must_use]
    pub fn pages(text: impl Into<String>) -> ScopeParam {
        ScopeParam::Pick { folder: None, pages: Some(text.into()), page: None, sheet: None }
    }

    /// `page`, or one sheet of it.
    #[must_use]
    pub fn page(page: PageId, sheet: Option<usize>) -> ScopeParam {
        ScopeParam::Pick { folder: None, pages: None, page: Some(page), sheet }
    }
}

/// The scope `printbook` prints.
pub(crate) fn scope_of(v: Option<ScopeParam>) -> Result<Scope, CmdError> {
    const WORDS: &str = "`scope` is \"all\", {folder: id}, {pages: \"100, 105-110\"} or {page: id, sheet: 0}";
    match v {
        None => Ok(Scope::All),
        Some(ScopeParam::Word(t)) if t.trim() == "all" => Ok(Scope::All),
        Some(ScopeParam::Pick { folder: Some(f), pages: None, page: None, sheet: None }) => Ok(Scope::Folder(f)),
        Some(ScopeParam::Pick { folder: None, pages: Some(t), page: None, sheet: None }) => Ok(Scope::Pages(t)),
        Some(ScopeParam::Pick { folder: None, pages: None, page: Some(p), sheet }) => Ok(Scope::Page(p, sheet)),
        Some(_) => Err(CmdError::refused(WORDS)),
    }
}

/// A file the Print Book wrote, or made in memory.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PrintedFile {
    /// The file written (null: made in memory only).
    pub path: Option<String>,
    /// How many sheets it holds.
    pub sheets: usize,
    /// Its size.
    pub bytes: usize,
    /// The PDF itself, base64, when it was not written to a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

/// What `printbook` answers: the files, how many sheets (and generated ones), the flagged cells, the page
/// numbers that matched nothing, and the notes.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PrintbookReply {
    /// The files made.
    pub files: Vec<PrintedFile>,
    /// How many sheets were printed.
    pub sheets: usize,
    /// How many of them are generated pages.
    pub generated: usize,
    /// How many report cells are flagged `?`.
    pub flagged: usize,
    /// The page numbers asked for that match no page.
    pub unknown: Vec<String>,
    /// What the book noted (a page left out, a sheet cut), in words.
    pub notes: Vec<String>,
    /// What was printed, in words.
    pub message: String,
}

impl Reply for PrintbookReply {}

/// What was printed, in words: `sheets` in all, `generated` of them, and each file written with its size.
fn printed_words(sheets: usize, generated: usize, files: &[PrintedFile]) -> String {
    let sheets = if sheets == 1 { "1 sheet".to_string() } else { format!("{sheets} sheets") };
    let written: Vec<(&str, usize)> = files.iter().filter_map(|f| Some((f.path.as_deref()?, f.bytes))).collect();
    match written.as_slice() {
        [] => format!("Printed {sheets} ({generated} generated)."),
        [(path, bytes)] => format!("Printed {sheets} ({generated} generated) to {path} ({} KB).", bytes.div_ceil(1024)),
        many => format!(
            "Printed {sheets} ({generated} generated) to {} files: {}.",
            many.len(),
            many.iter().map(|(p, _)| *p).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// Refused: `path` is there already, and the command does not say that it may be written over.
fn in_the_way(path: &str) -> ProjectError {
    ProjectError::of(
        ecad_electrical::ErrorKind::InUse { by: path.into() },
        format!("{path} is there already. Nothing was written. Give another `path`, or `replace: true` to write over it."),
    )
}

impl PrintbookReply {
    /// Write the PDFs this reply holds as data to `path` (the second and later files beside it, as [`Printbook`] names them), and say so
    /// in place of the data. Every file is checked before the first is written.
    ///
    /// # Errors
    /// A file is outside the folders in force ([`ecad_canvas::file_access`]), is there already and `replace` is false, or cannot be written.
    pub fn write_to(&mut self, path: &str, replace: bool) -> Result<(), ProjectError> {
        let mut made = Vec::new();
        for (i, f) in self.files.iter().enumerate() {
            let path = printbook::volume_path(path, i);
            ecad_canvas::file_access::check_write(&path).map_err(|e| ProjectError::refused(format!("{e}. Nothing was written.")))?;
            if !replace && ecad_store::disk::exists(std::path::Path::new(&path)) {
                return Err(in_the_way(&path));
            }
            let bytes = f.data.as_deref().and_then(crate::images::data::bytes_of);
            made.push((
                path,
                bytes.ok_or_else(|| ProjectError::of(ecad_electrical::ErrorKind::Failed, "The PDF did not come back whole. Nothing was written."))?,
            ));
        }
        for (f, (path, bytes)) in self.files.iter_mut().zip(made) {
            printbook::write_file(&path, &bytes)?;
            (f.path, f.data) = (Some(path), None);
        }
        self.message = printed_words(self.sheets, self.generated, &self.files);
        Ok(())
    }
}

/// Print `scope` of `p`: what was printed.
///
/// # Errors
/// No page matches, or a projection, plot or write failure (nothing written).
pub(crate) fn print_project(
    p: &mut Project, scope: &Scope, o: Options, path: Option<&str>, progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<PrintbookReply, CmdError> {
    // The book shows the pending marker as the screen does.
    p.refresh_pending();
    let when = AsOf { date: o.when.date.or(p.frame.as_of.date), marks: o.when.marks, ..p.frame.as_of };
    let o = Options { when, wire_order: p.display.extras.wire_order, ..o };
    let doc = p.ledger.document();
    let resolved = printbook::resolve_with(doc, scope, p.derived().page_reports(doc)).map_err(CmdError::from)?;
    let images = p.images_for(doc, &resolved.pages);
    let done = printbook::print(
        doc,
        &resolved.pages,
        &resolved.only,
        &images,
        &p.display.views,
        p.tolerance,
        p.derived().page_reports(doc),
        o,
        path,
        progress,
    )
    .map_err(CmdError::from)?;
    let files: Vec<PrintedFile> = done
        .files
        .iter()
        .map(|(path, sheets, bytes, data)| PrintedFile {
            path: path.clone(),
            sheets: *sheets,
            bytes: *bytes,
            data: data.as_ref().map(|d| printbook::base64(d)),
        })
        .collect();
    let message = printed_words(done.sheets, done.generated, &files);
    Ok(PrintbookReply {
        files,
        sheets: done.sheets,
        generated: done.generated,
        flagged: done.flagged,
        unknown: resolved.unknown,
        notes: resolved.notes.iter().chain(done.notes.iter()).cloned().collect(),
        message,
    })
}

/// The project's pages as a PDF.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PrintbookParams {
    /// "all" (default), {folder: id} or {pages: "100, 105-110"} (a report's sheet by its own number: "401").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScopeParam>,
    /// An output set, by its id or name: its pages and settings, but for what is given here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    /// The PDF file to write; without it the reply holds the PDF as base64 data. An agent's or a script's lies in the folder it may
    /// write to, ends in `.pdf`, and needs writes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// With `path`: true writes over a file that is there, false refuses to. Left out, a person's file is written over and an agent's or
    /// a script's is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace: Option<bool>,
    /// Mono (black, the colour code in the wire label) or colour (wire colours; also `color` or
    /// `screen`); default the project's `print.colour`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<ecad_electrical::commands::input::Said<ecad_electrical::defaults::print::PrintColour>>,
    /// Print lineweights (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineweights: Option<bool>,
    /// Sheet text semi-bold as on screen (the default), or in its family's regular face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_weight: Option<crate::styles::draw::TextWeight>,
    /// The day the pages say they were printed, `YYYY-MM-DD` (default today), for a project or an output set
    /// whose pages say it (Print date in Publish, `print.date`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

/// `printbook`: the project's pages as a PDF.
pub enum Printbook {}
impl Request for Printbook {
    const ID: &'static str = "printbook";
    type Params = PrintbookParams;
    type Reply = PrintbookReply;
}

impl Command for Printbook {
    fn run(params: PrintbookParams, s: &mut Session) -> Result<PrintbookReply, CmdError> {
        let scope = params.scope.map(|s| scope_of(Some(s))).transpose()?;
        let path = params.path;
        let keep = params.replace == Some(false);
        let day = params.date.map(|d| ecad_model::document::project::parse_date(&d).map_err(|e| CmdError::input(e.to_string()))).transpose()?;
        // No `colour` given prints as the project's `print.colour` says (mono by
        // default).
        let colour = params.colour.map(|c| c.0);
        let v = in_any_page(s, |p, _| {
            let doc = p.ledger.document();
            let set = params.set.as_deref().map(|s| ecad_electrical::releases::output_sets::find(doc, s)).transpose()?;
            let base = set.map_or_else(
                || Options { mono: ecad_electrical::defaults::print::mono_of(doc, None), ..Options::default() },
                |(_, s)| Options::of_set(&s.settings),
            );
            let o = Options {
                mono: colour.map_or(base.mono, |_| ecad_electrical::defaults::print::mono_of(doc, colour)),
                lineweights: params.lineweights.unwrap_or(base.lineweights),
                text_weight: params.text_weight.unwrap_or(base.text_weight),
                when: AsOf { date: day, ..base.when },
                ..base
            };
            let scope = scope.unwrap_or_else(|| set.map_or(Scope::All, |(id, _)| Scope::Set(id)));
            // A file that is there is kept: made in memory first, as how many files there are is known only then.
            let mut done = print_project(p, &scope, o, path.as_deref().filter(|_| !keep), &mut |_, _| true)?;
            if let Some(path) = path.as_deref().filter(|_| keep) {
                done.write_to(path, false).map_err(CmdError::from)?;
            }
            Ok(done)
        })?;
        s.echo(v.message.clone());
        for n in &v.notes {
            s.echo(n.clone());
        }
        Ok(v)
    }
}

/// Opens the Reports window.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct ReportsParams {}

/// A window a command opens.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Window {
    /// The Reports window.
    Reports,
}

/// What `reports` answers: the window it opened.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ReportsReply {
    /// The Reports window.
    pub open: Window,
}

impl Reply for ReportsReply {}

/// `reports`: opens the Reports window.
pub enum Reports {}
impl Request for Reports {
    const ID: &'static str = "reports";
    type Params = ReportsParams;
    type Reply = ReportsReply;
}

impl Command for Reports {
    fn run(_params: ReportsParams, s: &mut Session) -> Result<ReportsReply, CmdError> {
        in_any_page(s, |p, _| {
            p.asks.open_reports = true;
            Ok(ReportsReply { open: Window::Reports })
        })
    }
}
