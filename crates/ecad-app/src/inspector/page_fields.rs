//! The Page card's fields on every page, before what its kind adds: **This page** (number, description, location, function, sheet,
//! type and folder), its user fields, and the defaults that apply to it, in short groups that start folded.
//!
//! The type's list holds the types the page can be ([`ecad_electrical::styles::page::takes`]); a type that takes what is drawn on
//! the page out of the checks and the numbering asks first. A folder picked is the Browser's move: `movepage {pages, folder}`.
//!
//! # Update map
//! The types and folders ([`PagePlace`]) are read again only when the project's change count moves, or another page or language is
//! shown.

use ecad_electrical::commands::input::Bounded;
use ecad_electrical::pages::commands::page_edits::{Movepage, MovepageParams};
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_electrical::styles::page as ptype;
use ecad_model::document::sheet::PAGE_TYPE_KEY;
use ecad_model::registry::Level;
use ecad_model::{Document, FolderId, GenKind, PageId, StyleRef};
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::prim;
use ecad_widgets::tokens::ui_type;
use eframe::egui;

use crate::inspector::{Cx, InspectorAction, Row, fields, widgets as w};
use crate::shell::app::App;
use crate::shell::sure::Act;

/// Stable ids (author ids) of the type's and the folder's lists, and of the frame's way to the page types.
pub const TYPE: &str = "ecad.props.page.type";
pub const FOLDER: &str = "ecad.props.page.folder";
pub const TITLE_BLOCK: &str = "ecad.props.page.title_block";
pub const PAGE_TYPES: &str = "ecad.props.page.page_types";
/// The key of the folder's refusal.
const FOLDER_KEY: &str = "page.folder";

/// The type and folder of the page shown, and what each can be changed to.
#[derive(Debug, Clone, PartialEq)]
pub struct PagePlace {
    page: PageId,
    /// The change count and the language it was read at.
    at: (u64, &'static str),
    pub page_type: StyleRef,
    type_name: String,
    /// The types it can be, with their words.
    pub types: Vec<(StyleRef, String)>,
    /// Its folder: 0 for none, from 1 one of `folders`.
    folder: usize,
    pub folders: Vec<(FolderId, String)>,
    /// What a generated page shows; `None` on a page that is drawn.
    kind: Option<GenKind>,
    /// A generated page's title block, in words.
    title_block: String,
}

impl PagePlace {
    fn read(doc: &Document, page: PageId, at: (u64, &'static str)) -> Option<PagePlace> {
        let kind = doc.pages().get(&page)?.kind;
        let shows = match kind.report() {
            Some(id) => ecad_model::objects::report::report(doc, id).map(|r| r.name.to_string()),
            None => kind.generated_kind().map(|k| crate::text::label(k.title()).to_string()),
        };
        // A page ECAD draws is named with what it shows, as New page's list names it.
        let words = |name: &str| {
            let name = crate::text::label(name).to_string();
            match &shows {
                Some(shows) => tr!("pages.new_page.page_of_type", page_type = name, page = shows.clone()),
                None => name,
            }
        };
        let page_type = ptype::type_of(doc, page);
        let folders = ecad_electrical::pages::page_types::folder_paths(doc);
        let folder = ecad_model::document::book::folder_of(doc, page);
        let sheet = ecad_model::document::sheet::sheet_of(doc, page);
        Some(PagePlace {
            page,
            at,
            type_name: words(&ecad_model::registry::styles::name(doc, &ptype::CATALOGUE, &page_type)),
            types: ptype::takes(doc, page).into_iter().map(|(id, name)| (id, words(&name))).collect(),
            page_type,
            folder: folders.iter().position(|(f, _)| Some(*f) == folder).map_or(0, |i| i + 1),
            folders,
            kind: kind.generated_kind(),
            title_block: crate::settings::pages::title_block_words(&sheet),
        })
    }

    /// The type: a list where the page can be another, else read.
    pub(super) fn type_row(&self, ui: &mut egui::Ui, writable: bool, refused: Option<&str>) -> Option<InspectorAction> {
        let label = tr!("cables.editor.type");
        let mut at = self.types.iter().position(|(id, _)| *id == self.page_type).unwrap_or(usize::MAX);
        let mut pick = None;
        if writable && self.types.iter().any(|(id, _)| *id != self.page_type) {
            let names: Vec<&str> = self.types.iter().map(|(_, n)| n.as_str()).collect();
            let list = Select::new(&mut at, &names, label).author_id(TYPE).placeholder(&self.type_name);
            if w::row(ui, label, |ui| list.show(ui)).changed() {
                pick = self.types.get(at).map(|(id, _)| InspectorAction::PageType(self.page, id.clone()));
            }
        } else {
            w::read(ui, label, &self.type_name, TYPE);
        }
        if let Some(e) = refused {
            fields::refusal(ui, e);
        }
        pick
    }

    /// The folder, by its path.
    pub(super) fn folder_row(&self, ui: &mut egui::Ui, writable: bool, refused: Option<&str>) -> Option<InspectorAction> {
        let label = tr!("devices.renumber_dialog.folder");
        let paths: Vec<&str> = std::iter::once(tr!("pages.add_page.no_folder")).chain(self.folders.iter().map(|(_, p)| p.as_str())).collect();
        let mut at = self.folder;
        let mut pick = None;
        if writable && !self.folders.is_empty() {
            if w::row(ui, label, |ui| Select::new(&mut at, &paths, label).author_id(FOLDER).show(ui)).changed() {
                let folder = at.checked_sub(1).and_then(|i| self.folders.get(i)).map(|(f, _)| *f);
                pick = Some(InspectorAction::PageFolder(self.page, folder));
            }
        } else {
            w::read(ui, label, paths.get(at).copied().unwrap_or_default(), FOLDER);
        }
        if let Some(e) = refused {
            fields::refusal(ui, e);
        }
        pick
    }
}

/// A group of the page's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Wires,
    Tables,
    /// What a terminal plan shows: on a terminal plan only.
    Plan,
    Frame,
}

/// The group of the default `key`; `None` for one shown elsewhere: the type in This page, a kind of text in Texts shown.
fn group_of(key: &str, texts: &[ecad_electrical::properties::Row]) -> Option<Group> {
    use ecad_electrical::defaults::strip_pages as plan;
    if key == PAGE_TYPE_KEY || texts.iter().any(|r| r.key == key) {
        return None;
    }
    Some(match key {
        "print.frame.style" => Group::Frame,
        "text.table_header.show" | "text.channel_number.show" => Group::Tables,
        _ if plan::ENTRIES.iter().any(|e| e.key == key) => Group::Plan,
        _ => Group::Wires,
    })
}

/// The defaults that apply to the page, with where each comes from: the frame's on every page, a terminal plan's on one, and those
/// of what is drawn on a page to draw on.
pub(super) fn groups(ui: &mut egui::Ui, cx: &mut Cx<'_>, to_draw_on: bool, out: &mut Vec<InspectorAction>) {
    if cx.insp.device.is_some() || cx.insp.rows.is_empty() {
        return;
    }
    let place = cx.insp.page_place.clone();
    let kind = place.as_ref().and_then(|p| p.kind);
    let texts = cx.sh.page_view.sections.first().map(|s| s.rows.clone()).unwrap_or_default();
    let shown = [
        (Group::Wires, "page-wires", tr!("inspector.page.wires_and_references"), to_draw_on),
        (Group::Tables, "page-tables", tr!("inspector.page.contact_tables_and_plc"), to_draw_on),
        (Group::Plan, "page-plan", tr!("inspector.page.terminal_plan"), kind == Some(GenKind::TerminalBlocks)),
        (Group::Frame, "page-frame", tr!("settings.pages.frame"), true),
    ];
    let mut folded = std::mem::take(&mut cx.insp.folded);
    let insp = &mut *cx.insp;
    for (group, id, title, here) in shown {
        let of = |r: &Row| group_of(r.key, &texts) == Some(group);
        let n = insp.rows.iter().filter(|r| of(r)).count();
        if !here || n == 0 {
            continue;
        }
        w::section(ui, &mut folded, cx.full, id, title, &n.to_string(), true, |ui| {
            insp.show_rows(ui, cx.writable, out, of);
            if let Some(p) = place.as_ref().filter(|p| group == Group::Frame && p.kind.is_some()) {
                w::row(ui, tr!("inspector.page.title_block"), |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let edit = ui.add(prim::Button::new(tr!("inspector.page.edit")).small());
                        let edit = edit.on_hover_text(tr!("commands.actions.settings_page_types"));
                        prim::author_id(&edit, PAGE_TYPES);
                        if edit.clicked() {
                            out.push(InspectorAction::PageTypes(p.page_type.clone()));
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let l = ui.add(egui::Label::new(w::rich(ui, &p.title_block, ui_type::BODY, w::text_2())).truncate());
                            prim::author_id(&l, TITLE_BLOCK);
                        });
                    });
                });
            }
        });
    }
    cx.insp.folded = folded;
}

impl App {
    /// Bring the copy of the page's type and folder up to date.
    pub(super) fn sync_page_place(&mut self) {
        let language = crate::text::current();
        let kept = self.settings.inspector.page_place.take();
        let (Some(p), Some(page)) = (self.project.clone(), self.panel.active) else { return };
        let read = p.read(&mut self.cad.session, |p, _| {
            let at = (p.change_count(), language);
            match kept.filter(|k| k.page == page && k.at == at) {
                Some(k) => Some(k),
                None => PagePlace::read(p.ledger.document(), page, at),
            }
        });
        self.settings.inspector.page_place = read.ok().flatten();
    }

    /// Change `page` to type `to`; one that leaves out what is drawn on it asks first.
    pub(super) fn ask_page_type(&mut self, page: PageId, to: StyleRef) {
        if self.read_doc(|doc| ptype::leaves_out(doc, page, &to)).unwrap_or(false) {
            self.ask_sure(Act::PageType(page, to));
        } else {
            self.set_page_type(page, &to);
        }
    }

    pub(crate) fn set_page_type(&mut self, page: PageId, to: &StyleRef) {
        let Some(value) = self.read_doc(|doc| ptype::stored_as(doc, page, to)) else { return };
        let call = default_cmds::call(PAGE_TYPE_KEY, Level::Page, Target::Page(page), value.as_deref());
        let refused = self.run_typed::<default_cmds::Setdefault>(&call);
        self.page_said(PAGE_TYPE_KEY, refused);
    }

    /// Put `page` last in `folder`, as a drag in the Browser does.
    pub(super) fn set_page_folder(&mut self, page: PageId, folder: Option<FolderId>) {
        let call = MovepageParams { pages: Some(Bounded(vec![page])), folder: Some(folder), ..Default::default() };
        let refused = self.run_typed::<Movepage>(&call);
        self.page_said(FOLDER_KEY, refused);
    }

    /// Keep a refusal under its field until the next change there.
    fn page_said(&mut self, key: &'static str, refused: Option<String>) {
        let errors = &mut self.settings.inspector.errors;
        match refused {
            Some(e) => errors.insert(key, e),
            None => errors.remove(key),
        };
    }
}

/// The rows of This page that are no text to type: its type and its folder. Whether `key` is one of them.
pub(super) fn choice(ui: &mut egui::Ui, insp: &super::Inspector, key: &str, writable: bool, out: &mut Vec<InspectorAction>) -> bool {
    use ecad_electrical::properties::{FOLDER_ROW, PAGE_TYPE_ROW};
    let Some(place) = &insp.page_place else { return false };
    let refused = |key: &str| insp.errors.get(key).map(String::as_str);
    match key {
        PAGE_TYPE_ROW => out.extend(place.type_row(ui, writable, refused(PAGE_TYPE_KEY))),
        FOLDER_ROW => out.extend(place.folder_row(ui, writable, refused(FOLDER_KEY))),
        _ => return false,
    }
    true
}
