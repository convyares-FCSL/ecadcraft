//! **New page**: one small box, the same from every way in. It asks the number, the description, the type and the folder of the
//! page, all filled in when it opens, and what the type needs besides: the location of a panel layout page, the strip of a terminal
//! plan. Enter or **Create** runs one `newpage`; Esc or **Cancel** makes nothing.
//!
//! The number is the next one of the folder chosen, and follows it until a number is typed; the description follows the type in the
//! same way. A field left blank takes what it was filled in with. A location that has its layout page shows that page, which opens.
//!
//! An enclosure can have pages of a part of it too: **Shows** has a tick for each of its rails and one for an area of its mounting
//! plate. With no tick the page is of the whole enclosure. A part that has its page opens it.
//!
//! Update map: none. The types, folders, locations and strips are read when the box opens; the number and the description when a
//! choice in it changes.

use std::collections::BTreeSet;

use ecad_electrical::commands::input::Bounded;
use ecad_electrical::defaults::strip_pages::StripPageForm;
use ecad_electrical::language::Prints;
use ecad_electrical::pages::commands::sheets as rules;
use ecad_electrical::panel::checks::RunName;
use ecad_electrical::styles::page as ptype;
use ecad_engine::pages::commands::pages::{Newpage, NewpageParams, PlateArea};
use ecad_model::document::book::{self, Book};
use ecad_model::objects::panel::{Face, FacePt};
use ecad_model::{DeviceId, Document, EnclosureId, FolderId, GenKind, IdAllocator, LengthUnit, PageId, PanelItemId, ReportId, StyleRef};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::paging;
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::size;
use eframe::egui;

use crate::settings::standards_list::{millimetres_text, typed_millimetres};
use crate::shell::Workspace;
use crate::shell::app::App;

/// The box's window id and stable id (its author id).
pub const DIALOG_ID: &str = "ecad.newpage.dialog";
/// Stable ids (author ids) of its fields and buttons.
pub const NUMBER: &str = "ecad.newpage.number";
pub const DESCRIPTION: &str = "ecad.newpage.description";
pub const TYPE: &str = "ecad.newpage.type";
pub const LOCATION: &str = "ecad.newpage.location";
/// A rail's tick, followed by `.<item id>`; the tick of an area, and its corners (`.x0`, `.y0`, `.x1`, `.y1`).
pub const RAIL: &str = "ecad.newpage.rail";
pub const AREA: &str = "ecad.newpage.area";
pub const NEW_LOCATION: &str = "ecad.newpage.location.new";
pub const STRIP: &str = "ecad.newpage.strip";
pub const FOLDER: &str = "ecad.newpage.folder";
pub const CREATE: &str = "ecad.newpage.create";
pub const CANCEL: &str = "ecad.newpage.cancel";

/// The most rails listed at a time.
const RAILS_SHOWN: usize = 8;
/// A corner's box.
const CORNER_W: f32 = size::LABEL_COLUMN * 0.75;

/// Where the box starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Last in this folder, or among the pages in none.
    Folder(Option<FolderId>),
    /// Right after this page, while its folder is kept.
    After(PageId),
}

/// What a line of the type list makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Makes {
    /// A page to draw on.
    Drawn,
    /// A location's panel layout page.
    PanelLayout,
    /// A page ECAD draws; `drawn_strips`: a terminal plan drawn as strips.
    Generated { kind: GenKind, drawn_strips: bool },
    /// A page of this report.
    Report(ReportId),
}

/// A line of the type list.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeLine {
    /// `Schematic`, or `Report: Wire list` for one of the pages a type holds.
    pub label: String,
    pub page_type: StyleRef,
    pub makes: Makes,
    /// The report's own name.
    report: Option<String>,
}

/// The layout page a location has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub number: String,
    title: String,
    folder: Option<FolderId>,
}

/// A rail of an enclosure, to tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rail {
    pub id: PanelItemId,
    face: Face,
    /// `Rail 1`, with the side it is on where that is not the plate.
    label: String,
}

/// The corners of an area of the plate as typed: across and up of the first, then of the second.
type Corners = [String; 4];

/// The part of an enclosure ticked, when there is one.
#[derive(Debug, Clone)]
enum Part {
    Rails(Vec<PanelItemId>),
    Area(PlateArea),
    /// A corner is no length.
    Unread,
}

/// What the page of the part ticked would be.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PartPage {
    New,
    /// It has its page.
    Opens(Made),
    Refused(String),
}

/// A location a panel layout page can be made for.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub tag: String,
    /// The tag with its description.
    label: String,
    pub made: Option<Made>,
    /// The rails of its enclosure, as they are numbered.
    pub rails: Vec<Rail>,
    /// The width and height of its mounting plate, mm.
    plate: Option<(f64, f64)>,
}

/// A field to give the keyboard, its text picked to be typed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Number,
    Description,
}

/// The box while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPage {
    /// The page number, and whether it was typed.
    pub number: String,
    number_typed: bool,
    /// The next number where the page goes.
    next: String,
    /// Why the number cannot be used.
    pub taken: Option<String>,
    /// The page's title, and whether it was typed.
    pub description: String,
    description_typed: bool,
    /// The title it gets when none is typed.
    named: String,
    pub types: Vec<TypeLine>,
    pub chosen: usize,
    pub locations: Vec<Location>,
    pub location: usize,
    /// The rails ticked of the location chosen.
    pub ticked: BTreeSet<PanelItemId>,
    /// The area of the plate, while it is ticked.
    area: Option<Corners>,
    part_page: PartPage,
    unit: LengthUnit,
    strips: Vec<(DeviceId, String)>,
    /// 0: every strip; from 1, one of `strips`.
    strip: usize,
    folders: Vec<(FolderId, String)>,
    /// 0: no folder; from 1, one of `folders`.
    pub folder: usize,
    /// The page it goes after while `folder` is the one the box opened with.
    after: Option<(PageId, usize)>,
    error: Option<String>,
    focus: Option<Field>,
    read_only: bool,
}

/// What the box asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    /// A choice or a field changed: read what follows from it again.
    Changed,
    Create,
    Cancel,
    /// To the list of locations, to add one.
    NewLocation,
}

/// The type list: the types to draw on, panel layout, then each page the other types hold. `reports` come after the terminal strips.
fn type_lines(doc: &Document, reports: &[(ReportId, String)]) -> Vec<TypeLine> {
    let (mut drawn, mut panel, mut made) = (Vec::new(), Vec::new(), Vec::new());
    for row in ptype::ordered(doc) {
        let name = crate::text::label(&row.name).to_string();
        let line = |label: String, makes| TypeLine { label, page_type: row.id.clone(), makes, report: None };
        if row.id == StyleRef::Builtin(ptype::PANEL.into()) {
            panel.push(line(name, Makes::PanelLayout));
            continue;
        }
        let kinds = ptype::kinds(ptype::draw_of(doc, &row.id).holds);
        if kinds.is_empty() {
            drawn.push(line(name, Makes::Drawn));
            continue;
        }
        let of_type = |kind: &str| tr!("pages.new_page.page_of_type", page_type = name.clone(), page = crate::text::label(kind).to_string());
        for &kind in kinds {
            made.push(line(of_type(kind.title()), Makes::Generated { kind, drawn_strips: false }));
            if kind == GenKind::TerminalBlocks {
                made.push(line(of_type(ecad_electrical::terminal_strips::pages::TITLE), Makes::Generated { kind, drawn_strips: true }));
                made.extend(reports.iter().map(|(id, n)| TypeLine { report: Some(n.clone()), ..line(of_type(n), Makes::Report(*id)) }));
            }
        }
    }
    drawn.into_iter().chain(panel).chain(made).collect()
}

/// The locations by full designation, each with the layout page it has.
fn locations(doc: &Document, book: &Book) -> Vec<Location> {
    use ecad_electrical::locations::designations::{Aspect, entries};
    let of = |l: ecad_electrical::locations::designations::Entry| {
        let id = ecad_model::hex_id(&l.key).map(ecad_model::LocationId);
        let enclosure = id.and_then(|id| ecad_electrical::panel::enclosure_at(doc, id));
        let made = enclosure.and_then(|e| ecad_electrical::panel::page_of(doc, e)).and_then(|p| made_page(doc, book, p));
        let rails = enclosure.map(|e| rails_of(doc, e)).unwrap_or_default();
        let plate = enclosure.and_then(|e| doc.enclosures().get(&e)?.face(Face::Plate)).map(|s| (s.width.0, s.height.0));
        let label = l.description.map_or_else(|| l.designation.clone(), |d| format!("{} \u{b7} {d}", l.designation));
        Location { tag: l.designation, label, made, rails, plate }
    };
    entries(doc, Aspect::Location).into_iter().map(of).collect()
}

/// Page `p` as the box shows one there is.
fn made_page(doc: &Document, book: &Book, p: PageId) -> Option<Made> {
    let title = doc.pages().get(&p)?.title.to_string();
    Some(Made { number: book.number(doc, p), title, folder: book::folder_of(doc, p) })
}

/// The rails of enclosure `e`, in the order of their numbers.
fn rails_of(doc: &Document, e: EnclosureId) -> Vec<Rail> {
    let named = ecad_electrical::panel::checks::run_names(doc, e).into_iter().filter(|(_, n)| matches!(n, RunName::Rail(_)));
    let rail = |(id, n): (PanelItemId, RunName)| {
        let face = doc.panel_items().get(&id)?.face;
        let name = crate::text::said(&n.sentence());
        let label = if face == Face::Plate { name } else { format!("{name} \u{b7} {}", crate::panels::views::face_word(face)) };
        Some(Rail { id, face, label })
    };
    named.filter_map(rail).collect()
}

impl NewPage {
    fn line(&self) -> Option<&TypeLine> {
        self.types.get(self.chosen)
    }

    /// The location chosen, for a panel layout page.
    fn location(&self) -> Option<&Location> {
        self.line().filter(|l| l.makes == Makes::PanelLayout)?;
        self.locations.get(self.location)
    }

    /// The layout page the location chosen has: the box opens it.
    fn made(&self) -> Option<&Made> {
        match (self.part(), &self.part_page) {
            (None, _) => self.location()?.made.as_ref(),
            (Some(_), PartPage::Opens(made)) => Some(made),
            (Some(_), PartPage::New | PartPage::Refused(_)) => None,
        }
    }

    /// The part of the enclosure ticked. A corner left blank is that of the plate.
    fn part(&self) -> Option<Part> {
        let l = self.location()?;
        if let (Some(typed), Some((w, h))) = (&self.area, l.plate) {
            let [x0, y0, x1, y1] = [(0, 0.0), (1, 0.0), (2, w), (3, h)].map(|(i, of_plate)| match typed.get(i).map(|t| t.trim()) {
                None | Some("") => Some(of_plate),
                Some(t) => typed_millimetres(t, self.unit).0,
            });
            let (Some(x0), Some(y0), Some(x1), Some(y1)) = (x0, y0, x1, y1) else { return Some(Part::Unread) };
            return Some(Part::Area(PlateArea { lo: FacePt::new(x0, y0), hi: FacePt::new(x1, y1) }));
        }
        let rails: Vec<PanelItemId> = l.rails.iter().map(|r| r.id).filter(|r| self.ticked.contains(r)).collect();
        (!rails.is_empty()).then_some(Part::Rails(rails))
    }

    /// The page of the part ticked, and the title it gets when it is new.
    fn part_page(&self, doc: &Document, book: &Book) -> (PartPage, Option<String>) {
        use ecad_electrical::panel::commands::{DetailOf, PanelPage, plan_panel_page};
        let detail = match self.part() {
            None => return (PartPage::New, None),
            Some(Part::Unread) => return (PartPage::Refused(tr!("pages.new_page.area_no_size").into()), None),
            Some(Part::Rails(rails)) => DetailOf::Rails(rails),
            Some(Part::Area(a)) => DetailOf::Area { lo: a.lo, hi: a.hi },
        };
        let Some(l) = self.location() else { return (PartPage::New, None) };
        // A part is of an enclosure there is: nothing is given an ID.
        match plan_panel_page(doc, &mut IdAllocator::seeded(0), &l.tag, None, Some(detail)) {
            Ok(PanelPage::New { title, .. }) => (PartPage::New, Some(title)),
            Ok(PanelPage::Open(p)) => (made_page(doc, book, p).map_or(PartPage::New, PartPage::Opens), None),
            Err(e) => (PartPage::Refused(e.to_string()), None),
        }
    }

    fn folder_id(&self) -> Option<FolderId> {
        self.folder.checked_sub(1).and_then(|i| self.folders.get(i)).map(|(f, _)| *f)
    }

    fn folder_words(&self, folder: Option<FolderId>) -> &str {
        let of = self.folders.iter().find(|(f, _)| Some(*f) == folder);
        of.map_or(tr!("pages.add_page.no_folder"), |(_, path)| path)
    }

    /// The page it goes right after: none once another folder is chosen.
    fn goes_after(&self) -> Option<PageId> {
        self.after.filter(|(_, folder)| *folder == self.folder).map(|(page, _)| page)
    }

    /// The one strip a terminal plan shows.
    fn one_strip(&self) -> Option<DeviceId> {
        self.line().filter(|l| matches!(l.makes, Makes::Generated { kind: GenKind::TerminalBlocks, .. }))?;
        self.strip.checked_sub(1).and_then(|i| self.strips.get(i)).map(|(d, _)| *d)
    }

    /// `newpage`'s parameters, but for the number and the title.
    fn params(&self) -> NewpageParams {
        let mut p = match self.goes_after() {
            Some(after) => NewpageParams { after: Some(after), ..Default::default() },
            None => NewpageParams { folder: self.folder_id(), ..Default::default() },
        };
        let Some(line) = self.line() else { return p };
        p.ty = Some(line.page_type.text());
        match line.makes {
            Makes::Drawn => {}
            Makes::PanelLayout => {
                p.location = self.location().map(|l| l.tag.clone());
                match self.part() {
                    Some(Part::Rails(rails)) => p.rails = Some(Bounded(rails)),
                    Some(Part::Area(area)) => p.area = Some(area),
                    Some(Part::Unread) | None => {}
                }
            }
            Makes::Generated { kind, drawn_strips } => {
                p.generated = Some(kind);
                p.style = drawn_strips.then_some(StripPageForm::Graphic);
                p.strip = self.one_strip();
            }
            Makes::Report(id) => p.report = Some(id.hex()),
        }
        p
    }

    /// The title the page gets when none is typed.
    fn title_in(&self, doc: &Document) -> String {
        if let Some(l) = self.location() {
            return ecad_electrical::panel::commands::overview_title(doc, &l.tag);
        }
        let (Some(line), p) = (self.line(), self.params()) else { return String::new() };
        let report = match line.makes {
            Makes::Report(id) => Some(id),
            _ => None,
        };
        let named = line.report.as_ref().map(|n| ecad_electrical::language::Language::of(doc).say(n).to_string());
        rules::new_page_kind(p.generated, p.style, p.strip, report)
            .and_then(|kind| {
                let (_, of_type) = rules::new_page_type(doc, &kind, None, p.ty.as_deref())?;
                Ok(rules::new_page_title(doc, &kind, of_type, named))
            })
            .unwrap_or_default()
    }

    /// Why **Create** cannot be pressed.
    fn blocked(&self) -> Option<&str> {
        let panel = self.line().is_some_and(|l| l.makes == Makes::PanelLayout);
        if self.made().is_some() {
            None
        } else if self.read_only {
            Some(tr!("inspector.checks_tab.the_project_is_read_only"))
        } else if panel && self.location().is_none() {
            Some(tr!("pages.new_page.add_a_location_first"))
        } else if let (Some(_), PartPage::Refused(why)) = (self.part(), &self.part_page) {
            Some(why)
        } else {
            self.taken.as_deref()
        }
    }

    /// The box, each frame.
    fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        // Enter with the keyboard in no field and no list open is the box's.
        let mut enter = ctx.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ctx) && ctx.input(|i| i.key_pressed(egui::Key::Enter));
        let blocked = self.blocked().map(str::to_string);
        let create = if self.made().is_some() { tr!("pages.new_page.open_page") } else { tr!("shell.home.create") };
        let shown = Dialog::new(egui::Id::unique(DIALOG_ID), tr!("commands.actions.new_page"), DIALOG_ID).small().show(
            ctx,
            |ui| self.body(ui, &mut enter),
            |ui| {
                let create = action(ui, create, Kind::Primary, CREATE, blocked.as_deref()).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (create, cancel)
            },
        );
        let (create, cancel) = shown.footer;
        if shown.closed || cancel {
            return Some(Out::Cancel);
        }
        if enter && blocked.is_some() {
            self.focus = Some(if self.taken.is_some() { Field::Number } else { Field::Description });
            return None;
        }
        if enter || create {
            return Some(Out::Create);
        }
        shown.body
    }

    fn body(&mut self, ui: &mut egui::Ui, enter: &mut bool) -> Option<Out> {
        let mut out = None;
        // The page there is already is shown, not asked for.
        let made = self.made().cloned();
        prim::property_row(ui, tr!("wires.detail.number"), |ui| {
            let mut shown = made.as_ref().map(|m| m.number.clone());
            let next = self.next.clone();
            let field = TextEntry::new(shown.as_mut().unwrap_or(&mut self.number), tr!("pages.project_panel.page_number")).placeholder(&next);
            if entry(ui, field.author_id(NUMBER).invalid(self.taken.as_ref().map(|_| "")), NUMBER, made.is_some(), &mut self.focus, enter) {
                self.number_typed = !self.number.trim().is_empty();
                out = Some(Out::Changed);
            }
        });
        if let Some(why) = self.taken.as_ref().filter(|_| made.is_none()) {
            prim::note(ui, why, Tone::Error);
        }
        prim::property_row(ui, tr!("cables.editor.description"), |ui| {
            let mut shown = made.as_ref().map(|m| m.title.clone());
            let named = self.named.clone();
            let field = TextEntry::new(shown.as_mut().unwrap_or(&mut self.description), tr!("cables.editor.description")).placeholder(&named);
            let field = field.char_limit(rules::MAX_PAGE_TITLE).author_id(DESCRIPTION);
            if entry(ui, field, DESCRIPTION, made.is_some(), &mut self.focus, enter) {
                self.description_typed = !self.description.trim().is_empty();
                out = Some(Out::Changed);
            }
        });
        let mut choose = |ui: &mut egui::Ui, label: &str, id: &str, at: &mut usize, options: &[&str]| {
            let changed = prim::property_row(ui, label, |ui| {
                let width = ui.available_width();
                Select::new(at, options, label).author_id(id).width(width).show(ui).changed()
            });
            if changed {
                out = Some(Out::Changed);
            }
        };
        let types: Vec<&str> = self.types.iter().map(|t| t.label.as_str()).collect();
        choose(ui, tr!("cables.editor.type"), TYPE, &mut self.chosen, &types);
        let makes = self.types.get(self.chosen).map(|t| t.makes);
        let (mut new_location, mut parts) = (false, false);
        if makes == Some(Makes::PanelLayout) {
            let places: Vec<&str> = self.locations.iter().map(|l| l.label.as_str()).collect();
            let was = self.location;
            if !places.is_empty() {
                choose(ui, tr!("cables.editor.location"), LOCATION, &mut self.location, &places);
            }
            if self.location != was {
                self.ticked.clear();
                self.area = None;
            }
            let (label, words) = match places.is_empty() {
                true => (tr!("cables.editor.location"), tr!("shell.new_page.no_locations_yet_add_one")),
                false => ("", tr!("shell.new_page.new_location")),
            };
            prim::property_row(ui, label, |ui| {
                let button = ui.add(prim::Button::new(words).kind(Kind::Quiet).small());
                prim::author_id(&button, NEW_LOCATION);
                new_location = button.clicked();
            });
            if let Some(l) = self.locations.get(self.location).filter(|l| l.plate.is_some()) {
                parts = shows(ui, l, &mut self.ticked, &mut self.area, self.unit);
            }
        }
        if matches!(makes, Some(Makes::Generated { kind: GenKind::TerminalBlocks, .. })) {
            let strips: Vec<&str> =
                std::iter::once(tr!("pages.add_page.all_strips")).chain(self.strips.iter().map(|(_, tag)| tag.as_str())).collect();
            choose(ui, tr!("terminal_strips.detail.strip"), STRIP, &mut self.strip, &strips);
        }
        match &made {
            Some(m) => prim::property_row(ui, tr!("devices.renumber_dialog.folder"), |ui| {
                let mut path = self.folder_words(m.folder).to_string();
                TextEntry::new(&mut path, tr!("devices.renumber_dialog.folder")).read_only(true).author_id(FOLDER).show(ui);
            }),
            None => {
                let folders: Vec<&str> =
                    std::iter::once(tr!("pages.add_page.no_folder")).chain(self.folders.iter().map(|(_, path)| path.as_str())).collect();
                choose(ui, tr!("devices.renumber_dialog.folder"), FOLDER, &mut self.folder, &folders);
            }
        }
        if let (Some(m), Some(l)) = (&made, self.location()) {
            let words = match self.part() {
                Some(_) => tr!("pages.new_page.part_has_its_page", number = m.number.clone()),
                None => tr!("pages.new_page.has_its_page", location = l.tag.clone(), number = m.number.clone()),
            };
            prim::note(ui, &words, Tone::Neutral);
        }
        if let (Some(_), PartPage::Refused(why)) = (self.part(), &self.part_page) {
            prim::note(ui, why, Tone::Error);
        }
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
        // A list picked from gives the keyboard back, so that Enter makes the page.
        if out.is_some() && ui.memory(|m| m.focused().is_none()) {
            self.focus = Some(Field::Description);
        }
        if new_location { Some(Out::NewLocation) } else { out.or(parts.then_some(Out::Changed)) }
    }
}

/// **Shows**: a tick for each rail of the enclosure at `l`, and one for an area of its plate, one or the other. Whether it changed.
fn shows(ui: &mut egui::Ui, l: &Location, ticked: &mut BTreeSet<PanelItemId>, area: &mut Option<Corners>, unit: LengthUnit) -> bool {
    let mut changed = false;
    // A page shows one side: the first rail ticked says which.
    let side = l.rails.iter().find(|r| ticked.contains(&r.id)).map(|r| r.face);
    prim::property_row(ui, tr!("pages.new_page.shows"), |ui| prim::note(ui, tr!("pages.new_page.whole_unless"), Tone::Neutral));
    let mut rail = |ui: &mut egui::Ui, r: &Rail| {
        prim::property_row(ui, "", |ui| {
            let mut on = ticked.contains(&r.id);
            let here = side.is_none_or(|s| s == r.face);
            let hint = if here { tr!("pages.new_page.rails_hint") } else { tr!("pages.new_page.one_side") };
            let tick = ui.add_enabled_ui(here, |ui| prim::Checkbox::new(&mut on, &r.label).show(ui)).inner;
            prim::author_id(&tick, &format!("{RAIL}.{}", r.id.hex()));
            if tick.on_hover_text(hint).on_disabled_hover_text(hint).changed() {
                if on {
                    ticked.insert(r.id)
                } else {
                    ticked.remove(&r.id)
                };
                *area = None;
                changed = true;
            }
        });
    };
    if l.rails.len() > RAILS_SHOWN {
        let room = egui::vec2(ui.available_width(), (RAILS_SHOWN + 1) as f32 * size::ROW_TABLE);
        ui.allocate_ui(room, |ui| {
            ui.set_min_size(room);
            paging::list(ui, egui::Id::unique(RAIL), l.rails.len(), size::ROW_TABLE, None, |ui, i| {
                if let Some(r) = l.rails.get(i) {
                    rail(ui, r);
                }
            });
        });
    } else {
        l.rails.iter().for_each(|r| rail(ui, r));
    }
    let mut on = area.is_some();
    prim::property_row(ui, "", |ui| {
        let tick = prim::Checkbox::new(&mut on, tr!("pages.new_page.area")).show(ui);
        prim::author_id(&tick, AREA);
        if tick.changed() {
            *area = on.then(Corners::default);
            ticked.clear();
            changed = true;
        }
    });
    if let (Some(corners), Some((w, h))) = (area, l.plate) {
        let [x0, y0, x1, y1] = corners;
        let ends =
            [(tr!("pages.new_page.area_from"), [(x0, 0.0, "x0"), (y0, 0.0, "y0")]), (tr!("pages.new_page.area_to"), [(x1, w, "x1"), (y1, h, "y1")])];
        for (label, fields) in ends {
            prim::property_row(ui, label, |ui| {
                for (typed, blank, id) in fields {
                    let (blank, id) = (millimetres_text(blank, unit), format!("{AREA}.{id}"));
                    changed |= TextEntry::new(typed, label).placeholder(&blank).author_id(&id).width(CORNER_W).show(ui).changed();
                }
            });
        }
    }
    changed
}

/// The text field `id`, as wide as its row: whether it was typed in. `focus` naming it gives it the keyboard with its text picked;
/// Enter in it sets `enter`.
fn entry(ui: &mut egui::Ui, field: TextEntry<'_>, id: &str, read_only: bool, focus: &mut Option<Field>, enter: &mut bool) -> bool {
    let of = egui::Id::unique(id);
    let mine = matches!((*focus, id), (Some(Field::Number), NUMBER) | (Some(Field::Description), DESCRIPTION));
    let width = ui.available_width();
    let r = field.id(of).width(width).read_only(read_only).show(ui);
    if read_only {
        return false;
    }
    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        *enter = true;
    }
    if mine {
        r.request_focus();
        if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), of) {
            let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(usize::MAX));
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), of);
            *focus = None;
        }
    }
    r.changed()
}

impl App {
    /// The page the page well's + adds after: the open page, or the page it added there last while that one waits in the other
    /// workspace, so pages added one after another stand in the order they were added.
    pub(crate) fn new_page_goes_after(&self) -> Option<PageId> {
        let open = self.panel.active?;
        let last = self.shell.waits_behind.filter(|(front, last)| *front == open && self.panel.rows().iter().any(|r| r.id == *last));
        Some(last.map_or(open, |(_, last)| last))
    }

    /// Open the box for a page `at`.
    pub fn open_new_page(&mut self, at: At) {
        let Some(p) = self.project.clone() else { return };
        let read_only = !self.project_writable();
        let unit = self.length_unit();
        // In Panels a page of the panel shown is what is wanted.
        let on_panel = self.panel.active.filter(|_| self.shell.state.workspace == Workspace::Panels);
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let book = Book::of(doc);
            let after = match at {
                At::After(page) if doc.pages().contains_key(&page) => Some(page),
                _ => None,
            };
            let folder = match (at, after) {
                (_, Some(page)) => book::folder_of(doc, page),
                (At::Folder(f), None) => f,
                (At::After(_), None) => None,
            };
            let folders = ecad_electrical::pages::page_types::folder_paths(doc);
            let folder = folders.iter().position(|(f, _)| Some(*f) == folder).map_or(0, |i| i + 1);
            let types = type_lines(doc, &p.derived().reports(doc).offered(doc));
            // The type of the page before it, when that is one to draw on; a schematic otherwise.
            let in_folder = |page: &PageId| book::folder_of(doc, *page) == folder.checked_sub(1).and_then(|i| folders.get(i)).map(|(f, _)| *f);
            let like = after.or_else(|| book.order.iter().rev().find(|page| in_folder(page)).copied()).map(|page| ptype::type_of(doc, page));
            let drawn = |id: &StyleRef| types.iter().position(|t| t.makes == Makes::Drawn && t.page_type == *id);
            let chosen = like.and_then(|t| drawn(&t)).or_else(|| drawn(&StyleRef::Builtin(ptype::SCHEMATIC.into()))).unwrap_or(0);
            let locations = locations(doc, book);
            let shown = on_panel.and_then(|p| match doc.pages().get(&p)?.kind {
                ecad_model::PageKind::PanelLayout { enclosure, .. } => {
                    let tag = doc.project().location_designation(doc.enclosures().get(&enclosure)?.location)?;
                    let type_line = types.iter().position(|t| t.makes == Makes::PanelLayout)?;
                    Some((type_line, locations.iter().position(|l| l.tag == tag)?))
                }
                _ => None,
            });
            let chosen = shown.map_or(chosen, |(t, _)| t);
            NewPage {
                number: String::new(),
                number_typed: false,
                next: String::new(),
                taken: None,
                description: String::new(),
                description_typed: false,
                named: String::new(),
                types,
                chosen,
                location: shown.map(|(_, l)| l).or_else(|| locations.iter().position(|l| l.made.is_none())).unwrap_or(0),
                ticked: BTreeSet::new(),
                area: None,
                part_page: PartPage::New,
                unit,
                locations,
                strips: super::add_page::strips_of(doc),
                strip: 0,
                folders,
                folder,
                after: after.map(|page| (page, folder)),
                error: None,
                focus: Some(Field::Description),
                read_only,
            }
        });
        let Ok(new) = read else { return };
        self.dialogs.new_page = Some(new);
        self.new_page_follows();
    }

    /// The number and the title that go with what is chosen, and whether the number typed is free.
    fn new_page_follows(&mut self) {
        let (Some(p), Some(new)) = (self.project.clone(), self.dialogs.new_page.clone()) else { return };
        let typed = new.number_typed.then(|| new.number.trim());
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let next = next_number(p, new.folder_id(), new.goes_after());
            let taken = typed.and_then(|n| rules::check_number(doc, Book::of(doc), None, n, p.derived().page_reports(doc)).err());
            let (part_page, title) = new.part_page(doc, Book::of(doc));
            (next, taken.map(|e| e.to_string()), title.unwrap_or_else(|| new.title_in(doc)), part_page)
        });
        let (Ok((next, taken, named, part_page)), Some(new)) = (read, self.dialogs.new_page.as_mut()) else { return };
        if !new.number_typed {
            new.number.clone_from(&next);
        }
        if !new.description_typed {
            new.description.clone_from(&named);
        }
        (new.next, new.taken, new.named, new.part_page, new.error) = (next, taken, named, part_page, None);
    }

    /// The box each frame, and what its buttons do.
    pub(crate) fn new_page_window(&mut self, ctx: &egui::Context) {
        let Some(new) = self.dialogs.new_page.as_mut() else { return };
        let Some(out) = new.show(ctx) else { return };
        if out == Out::Changed {
            self.new_page_follows();
            return;
        }
        // The key that closed the box is the box's: the page must not take it too.
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        crate::shell::keys::take_escape(ctx);
        match out {
            Out::Create => self.create_new_page(),
            Out::NewLocation => {
                self.dialogs.new_page = None;
                self.open_structure(Some(ecad_electrical::locations::designations::Aspect::Location));
            }
            Out::Cancel | Out::Changed => self.dialogs.new_page = None,
        }
    }

    /// Make the page the box describes and show it, in one step of undo. A refusal keeps the box open and says why.
    fn create_new_page(&mut self) {
        let Some(new) = self.dialogs.new_page.clone() else { return };
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        let or = |typed: &str, filled: &str| Some(if typed.trim().is_empty() { filled } else { typed.trim() }.to_string());
        let title = or(&new.description, &new.named);
        let params = NewpageParams { number: or(&new.number, &new.next), title: title.clone(), ..new.params() };
        let had: Vec<PageId> = self.panel.rows().iter().map(|r| r.id).collect();
        let after = new.goes_after();
        let after_number = after.and_then(|a| self.panel.rows().iter().find(|r| r.id == a).map(|r| r.number.clone()));
        let open = self.panel.active;
        let made = match self.call::<Newpage>(params) {
            Ok(made) => made,
            Err(e) => {
                if let Some(new) = self.dialogs.new_page.as_mut() {
                    new.error = Some(e.to_string());
                    new.focus = Some(Field::Description);
                }
                return;
            }
        };
        self.dialogs.new_page = None;
        self.refresh_panel();
        if after.is_some() {
            self.shell.waits_behind = open.filter(|_| !had.contains(&made.page)).map(|open| (open, made.page));
        }
        self.panel.point_at(made.page);
        // A panel layout page is said by its command.
        if new.location().is_none() {
            let name = title.unwrap_or_default();
            self.cad.session.echo(match after_number {
                Some(n) => tr!("shell.new_page.added_page_number_name_after_n", number = made.number, name = name, n = n),
                None => tr!("shell.new_page.added_page_number_name", number = made.number, name = name),
            });
        }
    }
}

/// The number a new page of `p` gets right after `after`, else last in `folder`.
pub(super) fn next_number(p: &ecad_engine::Project, folder: Option<FolderId>, after: Option<PageId>) -> String {
    let doc = p.ledger.document();
    let book = Book::of(doc);
    rules::new_page_at(doc, book, folder, after)
        .map(|(folder, _, place)| rules::next_number(doc, book, folder, place, p.derived().page_reports(doc)))
        .unwrap_or_default()
}
