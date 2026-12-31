//! Add to project: the one dialog that adds a generated page (PLC nodes, I/O list, terminal plan,
//! terminal strips, cable schedule, BOM by location, cover, contents, revision history) from the
//! Project tab. ECAD never adds these pages by itself.
//!
//! The person picks the kind (the open Project area's kind first), where it goes (no folder, a
//! folder of the Book, or a new folder whose start number is filled in with the next free hundred), for a
//! terminal plan or terminal strips page which strip it shows (all of them, or one),
//! and sees the page number it will get, which they may change. Add runs one registered command,
//! `newpage {generated, strip, folder | new_folder {name, start}, number}`: a new folder and its page are one
//! transaction, so one undo removes both.
//!
//! Update map: none. The folders, the numbers and the suggested start are read when the dialog
//! opens and when the kind or the place changes; commits while it is open do not reach it.

use ecad_electrical::reports::bom::Setup;
use ecad_model::objects::report::{CABLE_LIST, CONNECTOR_PLAN, DEVICE_LIST, IO_LIST, Lists, PARTS_LIST, PURCHASE_LIST, TERMINAL_LIST, WIRE_LIST};
use ecad_model::{DeviceId, FolderId, GenKind, ReportId};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui;

/// The dialog's window id and stable id (its author id).
pub const DIALOG_ID: &str = "ecad.addpage.dialog";
/// Stable ids (author ids) of its fields and buttons.
pub const KIND: &str = "ecad.addpage.kind";
pub const STRIP: &str = "ecad.addpage.strip";
pub const PLACE: &str = "ecad.addpage.place";
pub const FOLDER_NAME: &str = "ecad.addpage.folder.name";
pub const FOLDER_START: &str = "ecad.addpage.folder.start";
pub const NUMBER: &str = "ecad.addpage.number";
pub const ADD: &str = "ecad.addpage.add";
pub const CANCEL: &str = "ecad.addpage.cancel";

const FIELD_WIDTH: f32 = 220.0;

/// One kind the dialog offers: its kind and, for the graphic terminal strip pages, its style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub kind: GenKind,
    pub graphic: bool,
    /// The report a report page shows, and its name.
    pub report: Option<(ReportId, String)>,
}

impl Offer {
    /// Its name in the list.
    pub fn label(&self) -> &str {
        match &self.report {
            Some((_, name)) => name,
            None if self.graphic => ecad_electrical::terminal_strips::pages::TITLE,
            None => self.kind.title(),
        }
    }
}

/// Every page there is to add, in the order the list shows them, with a page for each of `reports` among the lists.
pub fn offers(reports: &[(ReportId, String)]) -> Vec<Offer> {
    let page = |kind| Offer { kind, graphic: false, report: None };
    let mut out: Vec<Offer> = [GenKind::PlcNodes, GenKind::IoTest, GenKind::Network, GenKind::TerminalBlocks].map(page).into();
    out.push(Offer { graphic: true, ..page(GenKind::TerminalBlocks) });
    out.extend(reports.iter().map(|r| Offer { report: Some(r.clone()), ..page(GenKind::Report) }));
    out.extend([GenKind::Cover, GenKind::Contents, GenKind::Revisions].map(page));
    out
}

/// Where the page goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// At the top level, last.
    NoFolder,
    /// Last in this folder of the Book.
    Folder(FolderId),
    /// In a new folder, named and started as the dialog says.
    NewFolder,
}

/// What the app reads for the dialog: the Book's folders (by path), the suggested start and the terminal strips.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Book {
    pub folders: Vec<(FolderId, String)>,
    /// The next free hundred above every page number and folder start (`800`).
    pub next_start: String,
    /// The reports to choose from ([`ecad_electrical::reports::kept::ReportModels::offered`]).
    pub reports: Vec<(ReportId, String)>,
    /// The terminal strips, by tag.
    pub strips: Vec<(DeviceId, String)>,
    /// How the project's BOM is made.
    pub bom: Setup,
    /// Which of the reports list parts.
    pub parts: Vec<ReportId>,
}

/// The dialog's state.
#[derive(Debug, Clone, PartialEq)]
pub struct AddPage {
    /// What it offers ([`offers`]), and the one chosen.
    pub offers: Vec<Offer>,
    pub offer: usize,
    pub book: Book,
    /// How the BOM is made, when the page is one.
    pub bom: Setup,
    /// The strip a terminal plan or terminal strips page shows: 0 every strip; 1..=n: that one of the Book's.
    pub strip: usize,
    /// 0: no folder; 1..=n: the folders; n + 1: a new folder.
    pub place: usize,
    pub folder_name: String,
    pub folder_start: String,
    /// The page number it will get, as shown and editable.
    pub number: String,
    /// The number last worked out: an edit of the person's is kept while they do not change the
    /// place.
    pub suggested: String,
    pub error: Option<String>,
    pub read_only: bool,
    /// The page is shown once it is made.
    pub then_go: bool,
}

/// What the dialog asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// The kind or the place changed: work the number out again.
    Renumber,
    /// Add the page.
    Add,
    Cancel,
}

impl AddPage {
    /// The dialog opened on the first page of kind `on`, or on that of report `report`, with the Book read.
    pub fn new((on, report): (GenKind, Option<ReportId>), book: Book, read_only: bool) -> Self {
        let offers = offers(&book.reports);
        let offer = offers.iter().position(|o| o.kind == on && (report.is_none() || o.report.as_ref().map(|(id, _)| *id) == report)).unwrap_or(0);
        let folder_start = book.next_start.clone();
        AddPage {
            offers,
            offer,
            bom: book.bom,
            book,
            strip: 0,
            place: 0,
            folder_name: String::new(),
            folder_start,
            number: String::new(),
            suggested: String::new(),
            error: None,
            read_only,
            then_go: false,
        }
    }

    /// The kind chosen.
    pub fn chosen(&self) -> Offer {
        self.offers.get(self.offer).cloned().unwrap_or(Offer { kind: GenKind::PlcNodes, graphic: false, report: None })
    }

    /// Whether the page chosen lists parts, so is made as the BOM is.
    fn lists_parts(&self) -> bool {
        self.chosen().report.is_some_and(|(id, _)| self.book.parts.contains(&id))
    }

    /// The one strip the page shows; `None` for every strip, and for a page of another kind.
    pub fn one_strip(&self) -> Option<DeviceId> {
        let i = (self.chosen().kind == GenKind::TerminalBlocks).then_some(self.strip)?.checked_sub(1)?;
        self.book.strips.get(i).map(|(c, _)| *c)
    }

    /// Where the page goes.
    pub fn where_to(&self) -> Place {
        match self.place {
            0 => Place::NoFolder,
            i => match self.book.folders.get(i - 1) {
                Some((f, _)) => Place::Folder(*f),
                None => Place::NewFolder,
            },
        }
    }

    /// The number worked out for the place: shown unless the person typed their own.
    pub fn suggest(&mut self, number: String) {
        if self.number.trim().is_empty() || self.number == self.suggested {
            self.number = number.clone();
        }
        self.suggested = number;
    }

    /// The dialog, each frame.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let blocked = if self.read_only {
            Some(tr!("inspector.checks_tab.the_project_is_read_only"))
        } else if self.where_to() == Place::NewFolder && self.folder_name.trim().is_empty() {
            Some(tr!("pages.add_page.name_the_new_folder_first"))
        } else {
            None
        };
        let shown = Dialog::new(egui::Id::unique(DIALOG_ID), tr!("pages.add_page.add_to_project"), DIALOG_ID).small().show(
            ctx,
            |ui| self.body(ui),
            |ui| {
                let add = action(ui, tr!("pages.add_page.add_page"), Kind::Primary, ADD, blocked).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (add, cancel)
            },
        );
        let (add, cancel) = shown.footer;
        if add {
            return Some(Out::Add);
        }
        if cancel || shown.closed {
            return Some(Out::Cancel);
        }
        shown.body.then_some(Out::Renumber)
    }

    /// The fields. Returns whether the kind or the place changed.
    fn body(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let kinds: Vec<&str> = self.offers.iter().map(|o| o.label()).collect();
        prim::property_row(ui, tr!("cables.detail.page"), |ui| {
            changed |= Select::new(&mut self.offer, &kinds, tr!("cables.detail.page")).author_id(KIND).width(FIELD_WIDTH).show(ui).changed();
        });
        if self.chosen().kind == GenKind::TerminalBlocks {
            let strips: Vec<&str> =
                std::iter::once(tr!("pages.add_page.all_strips")).chain(self.book.strips.iter().map(|(_, tag)| tag.as_str())).collect();
            prim::property_row(ui, tr!("terminal_strips.detail.strip"), |ui| {
                Select::new(&mut self.strip, &strips, tr!("terminal_strips.detail.strip")).author_id(STRIP).width(FIELD_WIDTH).show(ui);
            });
        }
        if self.lists_parts() {
            crate::reports::bom_setup::fields(ui, &mut self.bom);
        }
        let mut places: Vec<String> = vec![tr!("pages.add_page.no_folder").to_string()];
        places.extend(self.book.folders.iter().map(|(_, p)| p.clone()));
        places.push(tr!("pages.add_page.new_folder").to_string());
        let places: Vec<&str> = places.iter().map(String::as_str).collect();
        prim::property_row(ui, tr!("devices.renumber_dialog.folder"), |ui| {
            changed |=
                Select::new(&mut self.place, &places, tr!("devices.renumber_dialog.folder")).author_id(PLACE).width(FIELD_WIDTH).show(ui).changed();
        });
        if self.where_to() == Place::NewFolder {
            prim::property_row(ui, tr!("pages.project_panel.folder_name"), |ui| {
                TextEntry::new(&mut self.folder_name, tr!("pages.project_panel.folder_name"))
                    .author_id(FOLDER_NAME)
                    .placeholder(tr!("shell.reports"))
                    .width(FIELD_WIDTH)
                    .show(ui);
            });
            prim::property_row(ui, tr!("pages.add_page.start_number"), |ui| {
                changed |= TextEntry::new(&mut self.folder_start, tr!("pages.add_page.start_number"))
                    .author_id(FOLDER_START)
                    .width(FIELD_WIDTH)
                    .show(ui)
                    .changed();
            });
        }
        prim::property_row(ui, tr!("pages.project_panel.page_number"), |ui| {
            TextEntry::new(&mut self.number, tr!("pages.project_panel.page_number")).author_id(NUMBER).width(FIELD_WIDTH).show(ui);
        });
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
        changed
    }
}

/// The reports of `doc` that list parts.
fn of_parts(doc: &ecad_model::Document) -> Vec<ReportId> {
    let all = ecad_electrical::reports::commands::report::in_order(doc).into_iter();
    all.filter(|(_, r)| matches!(r.lists, Lists::Parts(_))).map(|(id, _)| id).collect()
}

/// The terminal strips of `doc`, by tag in natural order.
pub(super) fn strips_of(doc: &ecad_model::Document) -> Vec<(DeviceId, String)> {
    let mut strips: Vec<(DeviceId, String)> = doc
        .devices()
        .keys()
        .filter(|c| ecad_electrical::terminal_strips::strip_of(doc, **c).is_some())
        .map(|c| (*c, ecad_electrical::devices::tags::tag_words(doc, *c)))
        .collect();
    strips.sort_by_cached_key(|(c, tag)| (ecad_electrical::locations::natural_key(tag), *c));
    strips
}

/// The kind of page a Project area starts the dialog on, and which report.
pub fn kind_for(tab: crate::shell::ListsView) -> (GenKind, Option<ReportId>) {
    use crate::shell::ListsView;
    let kind = match tab {
        ListsView::Plc => GenKind::PlcNodes,
        ListsView::TerminalBlocks => GenKind::TerminalBlocks,
        ListsView::Devices => return (GenKind::Report, Some(DEVICE_LIST)),
        ListsView::Reports => return (GenKind::Report, Some(PARTS_LIST)),
        ListsView::PurchaseList => return (GenKind::Report, Some(PURCHASE_LIST)),
        ListsView::Wires => return (GenKind::Report, Some(WIRE_LIST)),
        ListsView::Cables => return (GenKind::Report, Some(CABLE_LIST)),
        ListsView::Connectors => return (GenKind::Report, Some(CONNECTOR_PLAN)),
        ListsView::TerminalList => return (GenKind::Report, Some(TERMINAL_LIST)),
        ListsView::IoList => return (GenKind::Report, Some(IO_LIST)),
        ListsView::Power | ListsView::Checks => GenKind::Contents,
    };
    (kind, None)
}

impl crate::shell::app::App {
    /// Open Add to project on the kind of Project area `tab`.
    pub fn open_add_page(&mut self, tab: crate::shell::ListsView) {
        self.open_add_page_of(kind_for(tab));
    }

    /// Open Add to project on the page and report `first`.
    pub(crate) fn open_add_page_of(&mut self, first: (GenKind, Option<ReportId>)) {
        let Some(p) = self.project.clone() else { return };
        let book = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            Book {
                folders: ecad_electrical::pages::page_types::folder_paths(doc),
                next_start: ecad_electrical::pages::page_types::next_start(doc),
                reports: p.derived().reports(doc).offered(doc),
                strips: strips_of(doc),
                bom: Setup::of(doc),
                parts: of_parts(doc),
            }
        });
        let Ok(book) = book else { return };
        self.dialogs.add_page = Some(AddPage::new(first, book, !self.project_writable()));
        self.add_page_number();
    }

    /// Work out the number the page gets where the dialog puts it.
    fn add_page_number(&mut self) {
        let (Some(p), Some(d)) = (self.project.clone(), self.dialogs.add_page.as_ref()) else { return };
        let place = d.where_to();
        let start = d.folder_start.trim().to_string();
        let number = match place {
            Place::NewFolder => Ok(start),
            Place::NoFolder => p.read(&mut self.cad.session, |p, _| super::new_page::next_number(p, None, None)),
            Place::Folder(f) => p.read(&mut self.cad.session, |p, _| super::new_page::next_number(p, Some(f), None)),
        };
        if let (Ok(n), Some(d)) = (number, self.dialogs.add_page.as_mut()) {
            d.suggest(n);
        }
    }

    /// The dialog each frame, and what its buttons do.
    pub(crate) fn add_page_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.dialogs.add_page.as_mut() else { return };
        match d.show(ctx) {
            Some(Out::Renumber) => self.add_page_number(),
            Some(Out::Cancel) => self.dialogs.add_page = None,
            Some(Out::Add) => match self.add_page_run() {
                Ok((line, made)) => {
                    let then_go = self.dialogs.add_page.take().is_some_and(|d| d.then_go);
                    self.cad.session.echo(line);
                    self.refresh_panel();
                    if let Some(page) = made.filter(|_| then_go) {
                        self.go_to_plc(page, None);
                    }
                }
                Err(e) => {
                    if let Some(d) = self.dialogs.add_page.as_mut() {
                        d.error = Some(e.to_string());
                    }
                }
            },
            None => {}
        }
    }

    /// Run the dialog's commands: a new folder and its start when asked for, then the page.
    /// Returns the line that says what was added, and the page.
    fn add_page_run(&mut self) -> Result<(String, Option<ecad_model::PageId>), crate::AppError> {
        let Some(d) = self.dialogs.add_page.clone() else { return Ok((String::new(), None)) };
        let offer = d.chosen();
        // How the BOM is made is the project's: its own step, before the page.
        if d.lists_parts()
            && d.bom != d.book.bom
            && let Some(why) = crate::reports::bom_setup::line(d.bom, false).and_then(|line| self.run_line(&line))
        {
            return Err(crate::AppError::from(ecad_electrical::CmdError::refused(why)));
        }
        let mut v = match &offer.report {
            Some((report, _)) => serde_json::json!({"report": report.hex()}),
            None => serde_json::json!({"generated": ecad_model::Word::word(offer.kind)}),
        };
        if offer.graphic {
            v["style"] = serde_json::json!(ecad_electrical::defaults::strip_pages::GRAPHIC);
        }
        if let Some(strip) = d.one_strip() {
            v["strip"] = serde_json::json!(strip.hex());
        }
        match d.where_to() {
            Place::NoFolder => {}
            Place::Folder(f) => v["folder"] = serde_json::json!(f.hex()),
            // The folder and its page in one transaction: one undo removes both.
            Place::NewFolder => {
                let start = d.folder_start.trim();
                v["new_folder"] = if start.is_empty() {
                    serde_json::json!({"name": d.folder_name.trim()})
                } else {
                    serde_json::json!({"name": d.folder_name.trim(), "start": start})
                };
            }
        }
        let number = d.number.trim();
        if !number.is_empty() {
            v["number"] = serde_json::json!(number);
        }
        let res = self.run_value("newpage", v)?;
        let made = ecad_engine::commands::reply::new_page(&res);
        let page = made.as_ref().map(|r| r.page);
        let shown = made.map(|r| r.number).unwrap_or_default();
        Ok((tr!("shell.new_page.added_page_number_name", number = shown, name = offer.label().to_string()), page))
    }
}
