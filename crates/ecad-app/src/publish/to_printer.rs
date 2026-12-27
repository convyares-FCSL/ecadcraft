//! The **Print** window (File ▸ Print, Ctrl+P, Release ▸ Publish ▸ Print): which pages, on which printer and paper, and how
//! large. What a print would be is said as it is chosen; the pages themselves are on the screen, so there is no preview.
//!
//! # Semantics
//! - The printers are asked for on the background pool, and the PDF is made and sent there too
//!   ([`ecad_engine::export::print::Job`]); the window says how far it is, and Cancel stops it.
//! - The printer, paper, scale, colour and both sides last printed with are the shell's, per computer. The pages and the
//!   copies start fresh each time, so nobody prints five books by habit.
//! - A chosen paper starts fitted and each page's own size at true size; both are shown, and can be changed.
//! - Where nothing on this computer prints, the PDF is made and opened, and the window says so.
//!
//! Update map: what a print would be is worked out when the project or a choice changes, never on other frames.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use ecad_electrical::commands::input::Said;
use ecad_electrical::defaults::print::PrintColour;
use ecad_engine::ProjectError;
use ecad_engine::background::Jobs;
use ecad_engine::export::print::{self, MAX_COPIES, MAX_PERCENT, PaperUse, Plan, PrintParams, Progress};
use ecad_engine::export::printbook::{Paper, Scale};
use ecad_engine::export::printer::{Printers, Sent, Way};
use ecad_engine::reports::commands::ScopeParam;
use ecad_engine::styles::draw::TextWeight;
use ecad_model::{OutputSetId, PageId};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Checkbox, Kind, Segmented, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::shell::app::App;
use crate::shell::{Workspace, status_bar};

/// The window's stable id, and those of its parts (author ids).
pub const DIALOG: &str = "ecad.print";
pub const PAGES: &str = "ecad.print.pages";
pub const PRINTER: &str = "ecad.print.printer";
pub const PAPER: &str = "ecad.print.paper";
pub const SCALE: &str = "ecad.print.scale";
pub const PERCENT: &str = "ecad.print.percent";
pub const COLOUR: &str = "ecad.print.colour";
pub const COPIES: &str = "ecad.print.copies";
pub const BOTH_SIDES: &str = "ecad.print.both_sides";
pub const PRINT: &str = "ecad.print.print";
pub const CANCEL: &str = "ecad.print.cancel";

/// A choice's width, and a number's.
const FIELD_W: f32 = 300.0;
const NUMBER_W: f32 = 72.0;
/// Most page numbers and paper sizes named; the rest are counted.
const NAMED: usize = 8;
const SIZES: usize = 4;
/// How often the window looks at what runs on the pool.
const LOOK: Duration = Duration::from_millis(50);

/// Which pages to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A page, or one sheet of a report (0-based).
    Page(PageId, Option<usize>),
    /// Those ticked in Publish.
    Ticked,
    /// Every page.
    Book,
    /// What an output set has, with its settings.
    Set(OutputSetId),
}

/// What is kept from the last print, on this computer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// Its name; empty: the system's default.
    pub printer: String,
    /// One paper for all; none: each page's own size.
    pub paper: Option<Paper>,
    pub scale: Scale,
    /// In colour, else in greys; none: as the project prints.
    pub colour: Option<bool>,
    pub both_sides: bool,
}

/// The window's state.
#[derive(Debug)]
pub struct PrintDialog {
    pub what: What,
    pub choice: Choice,
    /// How many copies, and the per cent, as typed.
    pub copies: String,
    pub percent: String,
    /// What can be printed, each with its words.
    offers: Vec<(What, String)>,
    /// This computer's printers; none until they are found.
    pub printers: Option<Printers>,
    finding: Jobs<Printers>,
    /// What the print would be, and the choices and the project it was worked out for.
    pub plan: Plan,
    planned: Option<(String, u64)>,
    /// A print under way.
    running: Option<Arc<Progress>>,
    printing: Jobs<Result<Sent, ProjectError>>,
    /// Why the last one failed, or what became of it.
    pub note: Option<(String, Tone)>,
}

/// What the window asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    Print,
    Close,
}

/// A print still being made when its window goes (the project is closed) is stopped.
impl Drop for PrintDialog {
    fn drop(&mut self) {
        if let Some(p) = &self.running {
            p.stop.store(true, Ordering::Relaxed);
        }
    }
}

/// `20 sheets A3 on A4: 71 %`.
fn use_words(u: &PaperUse) -> String {
    let sheets = tr!("publish.n_sheet", n = u.sheets as u64);
    let paper =
        if u.size == u.paper { u.size.clone() } else { tr!("publish.to_printer.size_on_paper", size = u.size.clone(), paper = u.paper.clone()) };
    format!("{sheets} {paper}: {} %", u.percent)
}

impl PrintDialog {
    fn copies(&self) -> Option<u16> {
        self.copies.trim().parse().ok().filter(|n| (1..=MAX_COPIES).contains(n))
    }

    /// The per cent typed, when it is one.
    fn typed_percent(&self) -> Option<u16> {
        self.percent.trim().trim_end_matches('%').trim().parse().ok().filter(|n| (1..=MAX_PERCENT).contains(n))
    }

    /// Where Print sends it, once the printers are found.
    fn way(&self) -> Option<Way> {
        let printers = self.printers.as_ref()?;
        Some(printers.way(printers.names.iter().find(|n| **n == self.choice.printer).map(String::as_str)))
    }

    /// Why nothing can be printed now.
    fn greyed(&self) -> Option<&'static str> {
        if self.copies().is_none() {
            return Some(tr!("publish.to_printer.copies_are"));
        }
        if matches!(self.choice.scale, Scale::Percent(_)) && self.typed_percent().is_none() {
            return Some(tr!("publish.to_printer.percent_is"));
        }
        if self.plan.sheets == 0 {
            return Some(tr!("publish.no_page_matches"));
        }
        self.printers.is_none().then(|| tr!("publish.to_printer.looking"))
    }

    fn printer_row(&mut self, ui: &mut egui::Ui) {
        let label = tr!("publish.printer");
        prim::property_row(ui, label, |ui| {
            let Some(printers) = &self.printers else {
                prim::body(ui, tr!("publish.to_printer.looking"), true);
                return;
            };
            match self.way() {
                Some(Way::Printer(to)) => {
                    let names: Vec<&str> = printers.names.iter().map(String::as_str).collect();
                    let mut at = names.iter().position(|n| *n == to).unwrap_or(0);
                    if Select::new(&mut at, &names, label).author_id(PRINTER).width(FIELD_W).show(ui).changed()
                        && let Some(n) = names.get(at)
                    {
                        self.choice.printer = (*n).to_string();
                    }
                }
                Some(Way::PdfProgram) => {
                    prim::body(ui, tr!("publish.to_printer.pdf_program"), true);
                }
                Some(Way::File) | None => {
                    prim::body(ui, tr!("publish.to_printer.no_printer"), true);
                }
            }
        });
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        let label = tr!("developer.debugger.pages");
        prim::property_row(ui, label, |ui| {
            let words: Vec<&str> = self.offers.iter().map(|o| o.1.as_str()).collect();
            let mut at = self.offers.iter().position(|o| o.0 == self.what).unwrap_or(0);
            if Select::new(&mut at, &words, label).author_id(PAGES).width(FIELD_W).show(ui).changed()
                && let Some(o) = self.offers.get(at)
            {
                self.what = o.0;
            }
        });
        self.printer_row(ui);
        let label = tr!("publish.paper");
        prim::property_row(ui, label, |ui| {
            let words: Vec<&str> = std::iter::once(tr!("publish.to_printer.own_size")).chain(Paper::ALL.iter().map(|p| p.name())).collect();
            let mut at = self.choice.paper.and_then(|c| Paper::ALL.iter().position(|p| *p == c)).map_or(0, |i| i + 1);
            if Select::new(&mut at, &words, label).author_id(PAPER).width(FIELD_W).show(ui).changed() {
                self.choice.paper = at.checked_sub(1).and_then(|i| Paper::ALL.get(i)).copied();
                self.choice.scale = match (self.choice.scale, self.choice.paper) {
                    (Scale::Percent(p), _) => Scale::Percent(p),
                    (_, Some(_)) => Scale::Fit,
                    (_, None) => Scale::True,
                };
            }
        });
        let label = tr!("publish.scale");
        prim::property_row(ui, label, |ui| {
            let words = [tr!("publish.to_printer.true_size"), tr!("publish.to_printer.fit"), tr!("publish.to_printer.percentage")];
            let was = match self.choice.scale {
                Scale::True => 0,
                Scale::Fit => 1,
                Scale::Percent(_) => 2,
            };
            let mut at = was;
            Select::new(&mut at, &words, label).author_id(SCALE).width(FIELD_W - NUMBER_W - space::S).show(ui);
            if at == 2 {
                let bad = self.typed_percent().is_none().then(|| tr!("publish.to_printer.percent_is"));
                let name = tr!("publish.to_printer.percentage");
                TextEntry::new(&mut self.percent, name).author_id(PERCENT).number("%").invalid(bad).width(NUMBER_W).show(ui);
            }
            self.choice.scale = match at {
                0 => Scale::True,
                1 => Scale::Fit,
                _ => Scale::Percent(self.typed_percent().unwrap_or(100)),
            };
        });
        let label = tr!("cables.list.colour");
        prim::property_row(ui, label, |ui| {
            let mut at = usize::from(self.choice.colour == Some(false));
            Segmented::new(&mut at, &[label, tr!("publish.to_printer.grey")]).name(COLOUR).show(ui);
            self.choice.colour = Some(at == 0);
        });
        let label = tr!("publish.to_printer.copies");
        prim::property_row(ui, label, |ui| {
            let bad = self.copies().is_none().then(|| tr!("publish.to_printer.copies_are"));
            TextEntry::new(&mut self.copies, label).author_id(COPIES).number("").invalid(bad).width(NUMBER_W).show(ui);
        });
        // Only a printer's system is told to turn the paper; the program Windows prints PDFs with has a choice of its own.
        if matches!(self.way(), Some(Way::Printer(_)) | None) {
            prim::property_row(ui, "", |ui| {
                let r = Checkbox::new(&mut self.choice.both_sides, tr!("publish.to_printer.both_sides")).show(ui);
                prim::author_id(&r, BOTH_SIDES);
            });
        }
        ui.add_space(space::S);
        self.said(ui);
    }

    /// What the print would be, what does not fit, and what the last one said.
    fn said(&self, ui: &mut egui::Ui) {
        for u in self.plan.papers.iter().take(SIZES) {
            prim::note(ui, &use_words(u), Tone::Neutral);
        }
        let more = self.plan.papers.len().saturating_sub(SIZES);
        if more > 0 {
            prim::note(ui, &tr!("publish.to_printer.more_sizes", n = more.to_string()), Tone::Neutral);
        }
        if !self.plan.cut.is_empty() {
            let mut pages = self.plan.cut.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
            let more = self.plan.cut.len().saturating_sub(NAMED);
            if more > 0 {
                pages = tr!("publish.to_printer.and_more", pages = pages, n = more.to_string());
            }
            prim::note(ui, &tr!("publish.to_printer.does_not_fit", pages = pages), Tone::Warning);
        }
        match self.way() {
            Some(Way::File) => {
                prim::note(ui, tr!("publish.to_printer.no_printer_means"), Tone::Neutral);
                if let Some(said) = self.printers.as_ref().and_then(|p| p.said.as_ref()) {
                    prim::note(ui, said, Tone::Neutral);
                }
            }
            Some(Way::PdfProgram) => {
                prim::note(ui, tr!("publish.to_printer.pdf_program_means"), Tone::Neutral);
            }
            Some(Way::Printer(_)) | None => {}
        }
        if let Some((words, tone)) = &self.note {
            prim::note(ui, words, *tone);
        }
    }

    /// How far the print under way is.
    fn progress_words(&self, p: &Progress) -> String {
        if p.stop.load(Ordering::Relaxed) {
            return tr!("publish.to_printer.stopping").to_string();
        }
        if p.sending.load(Ordering::Relaxed) {
            return match self.way() {
                Some(Way::Printer(to)) => tr!("publish.to_printer.sending", printer = to),
                _ => tr!("publish.to_printer.handing_over").to_string(),
            };
        }
        tr!("publish.to_printer.drawing", n = p.drawn.load(Ordering::Relaxed).to_string(), all = self.plan.sheets.to_string())
    }

    /// The window, each frame.
    fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let greyed = self.greyed();
        let running = self.running.clone();
        let opens = matches!(self.way(), Some(Way::File));
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("title_blocks.inspector.print"), DIALOG).medium().show(
            ctx,
            |ui| match &running {
                Some(p) => {
                    prim::body(ui, &self.progress_words(p), true);
                }
                None => self.body(ui),
            },
            |ui| {
                let words = if opens { tr!("publish.to_printer.open_pdf") } else { tr!("title_blocks.inspector.print") };
                let print = running.is_none() && action(ui, words, Kind::Primary, PRINT, greyed).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (print, cancel)
            },
        );
        let (print, cancel) = shown.footer;
        if print {
            return Some(Out::Print);
        }
        (cancel || shown.closed).then_some(Out::Close)
    }
}

impl App {
    /// Open the Print window on what is in front: the page shown, else in Release the pages ticked there, else the book.
    pub fn open_print_here(&mut self) {
        let page = self.page_in_front();
        let what = match self.shell.state.workspace {
            Workspace::Release => What::Ticked,
            w if w.shows_page(self.shell.state.tab()) => page.map_or(What::Book, |(p, sheet)| What::Page(p, sheet)),
            _ => What::Book,
        };
        self.open_print(what);
    }

    /// The page shown, and its sheet when it is a report of several: in Release the one previewed there.
    fn page_in_front(&self) -> Option<(PageId, Option<usize>)> {
        let several = |p: PageId| self.panel.report_sheets(p).is_some_and(|s| s.len() > 1);
        if self.shell.state.workspace == Workspace::Release
            && let Some((p, sheet)) = self.publish.preview
        {
            return Some((p, several(p).then_some(sheet)));
        }
        let p = self.panel.active?;
        let sheets = self.panel.sheets();
        Some((p, (several(p) && sheets.page == Some(p)).then_some(sheets.shown)))
    }

    /// Open the Print window on `what`.
    pub fn open_print(&mut self, what: What) {
        let Some(p) = self.project.clone() else { return };
        self.set_home(false);
        self.publish_sync();
        let mut offers = Vec::new();
        if let Some((page, sheet)) = self.page_in_front()
            && let Some(row) = self.panel.rows().iter().find(|r| r.id == page)
        {
            let number = sheet.and_then(|s| self.panel.report_sheets(page)?.get(s).cloned()).unwrap_or_else(|| row.number.clone());
            offers.push((What::Page(page, sheet), tr!("publish.to_printer.this_page", page = format!("{number} {}", row.title))));
        }
        offers.push((What::Ticked, tr!("publish.to_printer.ticked").to_string()));
        offers.push((What::Book, tr!("publish.to_printer.whole_book").to_string()));
        let read = p.read(&mut self.cad.session, |p, _| {
            let sets = ecad_electrical::releases::output_sets::in_order(p.ledger.document());
            let mono = ecad_electrical::defaults::print::mono_of(p.ledger.document(), None);
            (p.at(), mono, sets.into_iter().map(|(id, s)| (id, s.settings.name.to_string())).collect::<Vec<_>>())
        });
        let Ok((at, mono, sets)) = read else { return };
        for (id, name) in sets {
            offers.push((What::Set(id), tr!("publish.to_printer.output_set", name = name)));
        }
        let mut finding = Jobs::default();
        finding.spawn(at, Printers::find);
        let mut choice = self.shell.state.print.clone();
        let publish = self.dialogs.print_book.as_ref().filter(|_| what == What::Ticked);
        choice.colour = choice.colour.or(Some(!publish.map_or(mono, |d| d.mono)));
        let percent = if let Scale::Percent(p) = choice.scale { p } else { 100 };
        self.dialogs.print = Some(PrintDialog {
            what,
            choice,
            copies: "1".into(),
            percent: percent.to_string(),
            offers,
            printers: None,
            finding,
            plan: Plan::default(),
            planned: None,
            running: None,
            printing: Jobs::default(),
            note: None,
        });
    }

    /// What the window's choices ask `print` for.
    fn print_params(&self, d: &PrintDialog) -> PrintParams {
        // Publish's own settings are those of the pages ticked there; every other page prints as the project does.
        let publish = self.dialogs.print_book.as_ref().filter(|_| self.publish.sets.shown.is_none());
        let regular = publish.map_or(self.shell.state.print_regular_text, |d| d.regular_text);
        let project = PrintParams {
            lineweights: publish.map(|d| d.lineweights),
            text_weight: Some(if regular { TextWeight::Regular } else { TextWeight::Semibold }),
            ..Default::default()
        };
        let set = |id: OutputSetId| PrintParams { set: Some(id.hex()), ..Default::default() };
        let base = match (d.what, self.publish.sets.shown) {
            (What::Page(page, sheet), _) => PrintParams { scope: Some(ScopeParam::page(page, sheet)), ..project },
            (What::Set(id), _) | (What::Ticked, Some(id)) => set(id),
            (What::Ticked, None) => {
                let scope = self.publish.book.pages.as_ref().map(|list| ScopeParam::pages(list.clone()));
                PrintParams { scope, ..project }
            }
            (What::Book, _) => project,
        };
        PrintParams {
            printer: Some(d.choice.printer.clone()).filter(|p| !p.is_empty()),
            paper: d.choice.paper,
            scale: Some(d.choice.scale.into()),
            colour: d.choice.colour.map(|c| Said(if c { PrintColour::Colour } else { PrintColour::Mono })),
            copies: d.copies(),
            both_sides: Some(d.choice.both_sides),
            ..base
        }
    }

    /// Work out what the print would be again when the project or a choice changed.
    fn plan_print(&mut self) {
        let (Some(d), Some(p)) = (self.dialogs.print.as_ref(), self.project.clone()) else { return };
        let params = self.print_params(d);
        let count = self.change_count();
        let key = Some((serde_json::to_string(&params).unwrap_or_default(), count));
        if self.dialogs.print.as_ref().is_some_and(|d| d.planned == key) {
            return;
        }
        let plan = p.read(&mut self.cad.session, |p, _| print::plan(p, &params));
        let Some(d) = &mut self.dialogs.print else { return };
        d.planned = key;
        d.note = None;
        match plan.map_err(AppError::from).and_then(|p| p.map_err(AppError::from)) {
            Ok(plan) => d.plan = plan,
            Err(e) => {
                d.plan = Plan::default();
                d.note = Some((e.to_string(), Tone::Error));
            }
        }
    }

    /// Start the print the window asks for, on the background pool.
    fn start_print(&mut self) {
        let (Some(d), Some(p)) = (self.dialogs.print.as_ref(), self.project.clone()) else { return };
        let Some(way) = d.way() else { return };
        let params = self.print_params(d);
        self.shell.state.print = d.choice.clone();
        let job = p.configure(&mut self.cad.session, |p| print::prepare(p, &params).map(|j| (p.at(), j)));
        let Some(d) = &mut self.dialogs.print else { return };
        match job.map_err(AppError::from).and_then(|j| j.map_err(AppError::from)) {
            Ok((at, job)) => {
                let progress = Arc::new(Progress::default());
                d.running = Some(Arc::clone(&progress));
                d.note = None;
                d.printing.spawn(at, move || job.run(&way, &progress));
            }
            Err(e) => d.note = Some((e.to_string(), Tone::Error)),
        }
    }

    /// Take what the pool has finished: the printers, or the print. One that went to a printer closes the window.
    fn take_print(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.dialogs.print else { return };
        if let Some((_, r)) = d.finding.take_any().pop() {
            d.printers = Some(r.unwrap_or_else(|e| Printers { said: Some(e.to_string()), ..Printers::default() }));
        }
        let Some((_, r)) = d.printing.take_any().pop() else { return };
        d.running = None;
        let sheets = tr!("publish.n_sheet", n = (d.plan.sheets * usize::from(d.copies().unwrap_or(1))) as u64);
        let said = match r.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string())) {
            Ok(Sent::Printer(printer)) => tr!("publish.to_printer.sent", sheets = sheets, printer = printer),
            Ok(Sent::PdfProgram) => tr!("publish.to_printer.handed_over", sheets = sheets),
            Ok(Sent::File(file)) => {
                let path = file.to_string_lossy().into_owned();
                let note = match (self.files.open_file)(&file) {
                    Ok(()) => (tr!("publish.to_printer.opened", path = path), Tone::Neutral),
                    Err(e) => (tr!("publish.to_printer.does_not_open", path = path, why = e.to_string()), Tone::Warning),
                };
                self.cad.session.echo(note.0.clone());
                d.note = Some(note);
                return;
            }
            Err(why) => {
                d.note = Some((why, Tone::Error));
                return;
            }
        };
        self.cad.session.echo(said.clone());
        status_bar::say(ctx, &said);
        self.dialogs.print = None;
    }

    /// Wait for the printers and a print under way, at most `timeout` (tests; the app never waits). Whether all is done.
    pub fn wait_print(&mut self, timeout: Duration) -> bool {
        self.dialogs.print.as_mut().is_none_or(|d| d.finding.wait(timeout) && d.printing.wait(timeout))
    }

    /// The Print window per frame.
    pub(crate) fn print_to_paper_window(&mut self, ctx: &egui::Context) {
        if self.dialogs.print.is_none() {
            return;
        }
        self.take_print(ctx);
        self.plan_print();
        let Some(d) = &mut self.dialogs.print else { return };
        if d.running.is_some() || d.printers.is_none() {
            ctx.request_repaint_after(LOOK);
        }
        match (d.show(ctx), &d.running) {
            (Some(Out::Close), Some(p)) => p.stop.store(true, Ordering::Relaxed),
            (Some(Out::Close), None) => self.dialogs.print = None,
            (Some(Out::Print), _) => self.start_print(),
            (None, _) => {}
        }
    }
}
