//! `print`: the project's pages on paper. What is printed is Print Book's PDF ([`super::printbook`]), its sheets laid on the
//! paper asked for; the printer's system is handed that file ([`super::printer`]).
//!
//! # Semantics
//! - [`plan`] says what a print would be: how many sheets, on which paper, how large, and which are larger than their paper.
//!   Nothing is drawn.
//! - [`prepare`] takes what the print needs from the project, so that [`Job::run`] reads no project and runs on the
//!   background pool; [`Progress`] is how far it is, and stops it.
//! - The command tells what it would send, and sends only with `send`. It records nothing.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ecad_canvas::doc::PictureFiles;
use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::Said;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::defaults::print::{PrintColour, mono_of};
use ecad_electrical::pages::frames::AsOf;
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::{CableId, Document};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::printbook::{self, Files, OnPaper, Options, Paper, Resolved, Scale, Scope};
use super::printer::{self, Part, Printers, Sending, Sent, Way};
use crate::ProjectError;
use crate::commands::in_any_page;
use crate::commands::input::Command;
use crate::project::Project;
use crate::reports::commands::{ScopeParam, scope_of};

/// Most copies of one print.
pub const MAX_COPIES: u16 = 99;
/// The largest scale, in per cent.
pub const MAX_PERCENT: u16 = 400;

pub(crate) fn spec() -> CommandSpec {
    CommandSpec::new(Print::ID, "Print", crate::commands::input::typed::<Print>).noundo()
}

/// A scale by its word.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ScaleWord {
    /// A millimetre of the sheet is a millimetre on paper.
    True,
    /// As large as the paper takes.
    Fit,
}

/// How large the sheets are on paper.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(untagged)]
pub enum ScaleParam {
    /// "true" or "fit".
    Word(ScaleWord),
    /// Per cent of true size, 1 to 400.
    Percent(u16),
}

impl From<Scale> for ScaleParam {
    fn from(s: Scale) -> Self {
        match s {
            Scale::True => ScaleParam::Word(ScaleWord::True),
            Scale::Fit => ScaleParam::Word(ScaleWord::Fit),
            Scale::Percent(p) => ScaleParam::Percent(p),
        }
    }
}

/// The project's pages on paper. Without `send` it only tells what it would send and where: how many sheets, on which
/// paper, how large, and which are larger than their paper. The pages print as `printbook` makes them.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PrintParams {
    /// "all" (default), {folder: id} or {pages: "100, 105-110"} (a report's sheet by its own number: "401").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScopeParam>,
    /// An output set, by its id or name: its pages and settings, but for what is given here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    /// The printer, by the name the system gives it; default the system's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printer: Option<String>,
    /// One paper for every sheet; default each sheet's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<Paper>,
    /// How large: "true", "fit" (as large as the paper takes) or a number, per cent of true size. Default true size, or fit
    /// when `paper` is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<ScaleParam>,
    /// Colour, or mono for greys only: lines and text black, fills and pictures in their grey. Default the project's
    /// `print.colour`, or the set's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Said<PrintColour>>,
    /// Print lineweights (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineweights: Option<bool>,
    /// Sheet text semi-bold as on screen (the default), or in its family's regular face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_weight: Option<crate::styles::draw::TextWeight>,
    /// How many copies, 1 to 99 (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<u16>,
    /// On both sides of the paper (default no).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both_sides: Option<bool>,
    /// Send it to the printer. Without it nothing is printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send: Option<bool>,
}

/// So many sheets of one size on one paper.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PaperUse {
    /// The sheets' own size: `A3`, or `500 x 300 mm`.
    pub size: String,
    /// The paper they print on.
    pub paper: String,
    /// How large, true size being 100.
    pub percent: u32,
    /// How many sheets.
    pub sheets: usize,
}

/// What a print would be.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub sheets: usize,
    /// The papers, in the order they are first used.
    pub papers: Vec<PaperUse>,
    /// The numbers of the sheets that are larger than their paper: what lies outside it is not printed.
    pub cut: Vec<String>,
    /// The page numbers asked for that match no page.
    pub unknown: Vec<String>,
}

/// What `print` answers: what it would send or sent, and where.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PrintReply {
    /// Whether it was sent.
    pub sent: bool,
    /// The printer (null: this computer lists none).
    pub printer: Option<String>,
    /// The printers this computer has, its default first.
    pub printers: Vec<String>,
    /// How many sheets one copy has.
    pub sheets: usize,
    /// Which paper they print on, and how large.
    pub papers: Vec<PaperUse>,
    /// The numbers of the sheets that are larger than their paper: what lies outside it is not printed.
    pub cut: Vec<String>,
    /// The page numbers asked for that match no page.
    pub unknown: Vec<String>,
    /// The same, in words.
    pub message: String,
}

impl Reply for PrintReply {}

/// How far a print is, read by the window that started it.
#[derive(Debug, Default)]
pub struct Progress {
    /// Set it to stop.
    pub stop: AtomicBool,
    /// Sheets drawn so far.
    pub drawn: AtomicUsize,
    /// The PDF is made and on its way.
    pub sending: AtomicBool,
}

/// A print with all it needs, off the project.
#[derive(Debug)]
pub struct Job {
    doc: Arc<Document>,
    pages: Resolved,
    images: PictureFiles,
    fan: BTreeSet<CableId>,
    tolerance: f64,
    reports: Option<ReportModels>,
    options: Options,
    sending: Sending,
}

/// The pages and Print Book's options `params` ask for.
fn asked(p: &Project, params: &PrintParams) -> Result<(Scope, Options), CmdError> {
    let doc = p.ledger.document();
    let set = params.set.as_deref().map(|s| ecad_electrical::releases::output_sets::find(doc, s)).transpose()?;
    let base = set.map_or_else(|| Options { mono: mono_of(doc, None), ..Options::default() }, |(_, s)| Options::of_set(&s.settings));
    let scale = match params.scale {
        None if params.paper.is_some() => Scale::Fit,
        None | Some(ScaleParam::Word(ScaleWord::True)) => Scale::True,
        Some(ScaleParam::Word(ScaleWord::Fit)) => Scale::Fit,
        Some(ScaleParam::Percent(p)) if (1..=MAX_PERCENT).contains(&p) => Scale::Percent(p),
        Some(ScaleParam::Percent(_)) => return Err(CmdError::input(format!("`scale` is 1 to {MAX_PERCENT} per cent"))),
    };
    let colour = params.colour.as_ref().map(|c| c.0);
    let options = Options {
        mono: colour.map_or(base.mono, |_| mono_of(doc, colour)),
        lineweights: params.lineweights.unwrap_or(base.lineweights),
        text_weight: params.text_weight.unwrap_or(base.text_weight),
        on: Some(OnPaper { paper: params.paper, scale }),
        grey_pictures: true,
        ..base
    };
    let scope = match &params.scope {
        Some(s) => scope_of(Some(s.clone()))?,
        None => set.map_or(Scope::All, |(id, _)| Scope::Set(id)),
    };
    Ok((scope, options))
}

/// What the print `params` ask for would be.
///
/// # Errors
/// A scope or a set that is not there.
pub fn plan(p: &Project, params: &PrintParams) -> Result<Plan, CmdError> {
    let (scope, options) = asked(p, params)?;
    let doc = p.ledger.document();
    let reports = p.derived().page_reports(doc);
    let resolved = printbook::resolve_with(doc, &scope, reports).map_err(CmdError::from)?;
    let sheets = printbook::sheets_on(doc, &resolved, reports, options.on.unwrap_or_default());
    let mut out = Plan { sheets: sheets.len(), unknown: resolved.unknown, ..Plan::default() };
    for s in &sheets {
        let (size, percent) = (s.own_size(), s.percent().round().max(0.0) as u32);
        match out.papers.iter_mut().find(|u| u.paper == s.paper && u.percent == percent && u.size == size) {
            Some(u) => u.sheets += 1,
            None => out.papers.push(PaperUse { size, paper: s.paper.to_string(), percent, sheets: 1 }),
        }
        if s.is_cut() {
            out.cut.push(s.number.clone());
        }
    }
    Ok(out)
}

/// Take what the print `params` ask for needs from `p`.
///
/// # Errors
/// A scope or a set that is not there, no page, or a number of copies out of range.
pub fn prepare(p: &mut Project, params: &PrintParams) -> Result<Job, CmdError> {
    let copies = params.copies.unwrap_or(1);
    if !(1..=MAX_COPIES).contains(&copies) {
        return Err(CmdError::input(format!("`copies` is 1 to {MAX_COPIES}")));
    }
    let (scope, o) = asked(p, params)?;
    // The pages show the pending marker as the screen does.
    p.refresh_pending();
    let options = Options { when: AsOf { marks: o.when.marks, ..p.frame.as_of }, wire_order: p.display.extras.wire_order, ..o };
    let doc = p.ledger.shared();
    let reports = p.derived().page_reports(&doc).cloned();
    let pages = printbook::resolve_with(&doc, &scope, reports.as_ref()).map_err(CmdError::from)?;
    if pages.pages.is_empty() {
        return Err(CmdError::refused("No page matches."));
    }
    let sending = Sending { title: super::output_stem(p), copies, both_sides: params.both_sides.unwrap_or(false), grey: options.mono };
    let images = p.images_for(&doc, &pages.pages);
    Ok(Job { images, fan: p.display.views.clone(), tolerance: p.tolerance, doc, pages, reports, options, sending })
}

impl Job {
    /// Make the PDF and send it `way`: where it went.
    ///
    /// # Errors
    /// A page that cannot be drawn, what the printer's system says, or that it was stopped.
    pub fn run(self, way: &Way, progress: &Progress) -> Result<Sent, ProjectError> {
        let files = match way {
            Way::Printer(_) if self.sending.both_sides => Files::ByPaperAndWay,
            Way::Printer(_) => Files::ByPaper,
            Way::PdfProgram | Way::File => Files::One,
        };
        let options = Options { files, ..self.options };
        let mut step = |drawn, _| {
            progress.drawn.store(drawn, Ordering::Relaxed);
            !progress.stop.load(Ordering::Relaxed)
        };
        let made = printbook::print(
            &self.doc,
            &self.pages.pages,
            &self.pages.only,
            &self.images,
            &self.fan,
            self.tolerance,
            self.reports.as_ref(),
            options,
            None,
            &mut step,
        );
        if progress.stop.load(Ordering::Relaxed) {
            return Err(ProjectError::refused(printer::NOTHING_SENT));
        }
        let made = made?;
        let part = |((_, sheets, _, pdf), (paper, landscape)): ((_, usize, _, Option<Vec<u8>>), (&'static str, bool))| Part {
            pdf: pdf.unwrap_or_default(),
            sheets,
            paper,
            landscape,
        };
        let parts: Vec<Part> = made.files.into_iter().zip(made.papers).map(part).collect();
        progress.sending.store(true, Ordering::Relaxed);
        printer::send(way, &parts, &self.sending, &progress.stop)
    }
}

/// `n sheets`.
fn sheets_words(n: usize) -> String {
    if n == 1 { "1 sheet".into() } else { format!("{n} sheets") }
}

/// `20 A3 on A4 at 71 %; 4 A4 at true size`.
fn papers_words(papers: &[PaperUse]) -> String {
    let one = |u: &PaperUse| {
        let on = if u.size == u.paper { String::new() } else { format!(" on {}", u.paper) };
        let scale = if u.percent == 100 { "true size".to_string() } else { format!("{} %", u.percent) };
        format!("{} {}{on} at {scale}", u.sheets, u.size)
    };
    papers.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// `print`: the project's pages on paper.
pub enum Print {}
impl Request for Print {
    const ID: &'static str = "print";
    type Params = PrintParams;
    type Reply = PrintReply;
}

impl Command for Print {
    fn run(params: PrintParams, s: &mut Session) -> Result<PrintReply, CmdError> {
        let send = params.send == Some(true);
        let (plan, job) = in_any_page(s, |p, _| Ok((plan(p, &params)?, prepare(p, &params)?)))?;
        let copies = usize::from(job.sending.copies);
        let printers = Printers::find();
        let way = printers.way(params.printer.as_deref());
        let to = match &way {
            Way::Printer(name) => name.clone(),
            Way::PdfProgram => "the program this computer prints PDFs with".to_string(),
            Way::File => {
                let none = "No printer is set up on this computer.";
                let none = printers.said.as_ref().map_or_else(|| none.to_string(), |said| format!("{none} {said}"));
                if send {
                    return Err(CmdError::refused(none));
                }
                none
            }
        };
        if send {
            match job.run(&way, &Progress::default()).map_err(CmdError::from)? {
                Sent::File(_) => return Err(CmdError::refused("This computer has no program that prints PDFs. Nothing was printed.")),
                Sent::Printer(_) | Sent::PdfProgram => {}
            }
        }
        let sheets = sheets_words(plan.sheets * copies);
        let mut message = match (&way, send) {
            (Way::File, _) => format!("{sheets} to print. {to}"),
            (_, true) => format!("{sheets} sent to {to}."),
            (_, false) => format!("{sheets} would be sent to {to}. Nothing was sent: give send."),
        };
        message.push_str(&format!(" {}.", papers_words(&plan.papers)));
        if !plan.cut.is_empty() {
            message.push_str(&format!(" Larger than their paper, so cut at its edge: {}.", plan.cut.join(", ")));
        }
        s.echo(message.clone());
        Ok(PrintReply {
            sent: send,
            printer: match way {
                Way::Printer(name) => Some(name),
                Way::PdfProgram | Way::File => None,
            },
            printers: printers.names,
            sheets: plan.sheets,
            papers: plan.papers,
            cut: plan.cut,
            unknown: plan.unknown,
            message,
        })
    }
}
