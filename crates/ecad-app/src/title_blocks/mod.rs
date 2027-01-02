//! Library ▸ Title blocks: the title block and frame editor.
//!
//! - **Left** ([`list`]): every title block with its picture, the project's own apart from the built-in ones.
//! - **Ribbon**: Select, Line, Text, Field, Logo and the page's other tools, Sample, Snap and Frame….
//! - **Main view** ([`canvas`]): the block on paper with 20 mm of the frame around it; over it its name, what can be done
//!   with it and the zoom ([`head`]), under it the fields to drag onto it ([`fields`]).
//! - **Right panel**: the selection's Value, Style and Box; with nothing selected, the block.
//!
//! The editor works on a **draft** ([`draft`]): nothing is written while editing; **Save** writes
//! one transaction (`titleblock {id, …, body}`) after the consequence line. Programmatic calls
//! never open it.
//!
//! # Update map
//! The list (and the open draft's base) is read again only when the project's head or page count
//! moved; the sample values when the draft's bindings or the page shown change. Editing the draft
//! reads nothing from the project.

pub(crate) mod canvas;
pub mod draft;
pub mod fields;
pub(crate) mod frame_popover;
pub mod head;
pub mod inspector;
pub mod list;
pub mod new;
pub mod on_sheet;
pub(crate) mod picture;
pub mod rulers;
pub mod tracks;

use ecad_text_macros::tr;
use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_drawing_style::title_blocks::commands::{NewParams, Titleblock, TitleblockParams, TitleblockReply};
use ecad_drawing_style::title_blocks::commands::{layout_of, pages_using};
use ecad_electrical::commands::input::{Said, TextOrNumber};
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::styles::commands::defaults::{Setdefault, SetdefaultParams};
use ecad_electrical::styles::commands::styles::{Deletestyle, DeletestyleParams, FieldParam, Promote, PromoteParams};
use ecad_engine::images::commands::{Addimage, AddimageParams};
use ecad_engine::pages::frame::{FrameInput, FrameText};
use ecad_engine::title_blocks::commands::{Titleblockimport, TitleblockimportParams, TitleblockimportReply};
use ecad_model::StyleCatalogue;
use ecad_model::document::book::Book;
use ecad_model::document::sheet;
use ecad_model::objects::title_block::{Axis, Binding, BlockItem, TitleBlockLayout};
use ecad_model::registry::styles::Layer;
use ecad_model::{ImageId, PageId, StyleRef};
use eframe::egui::{self, Rect};

pub use canvas::View;
pub use draft::{Draft, Drafts, State};
pub use ecad_model::objects::title_block::Rect as BlockRect;
use on_sheet::OnSheet;

use crate::error::AppError;
use crate::shell::app::App;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub(crate) const LIST: &str = "library.tb.list";
pub const CANVAS: &str = "library.tb.canvas";
/// The Logo prompt's Cancel.
pub const LOGO_CANCEL: &str = "library.tb.logo.cancel";
pub(crate) const USED_BY: &str = "library.tb.usedby";
pub(crate) const RELOAD: &str = "library.tb.banner.reload";
pub(crate) const KEEP: &str = "library.tb.banner.keep";
/// Words.
pub(crate) const FOOTER: &str = "Changes reach every page that uses this block. Fields fill themselves; nothing is typed on a page.";
pub const CAPTION: &str = "Zones and frame come from Frame…";
pub const EMPTY_HINT: &str = "Drag fields onto it, or draw lines";
pub(crate) const DROP_ON_BLOCK: &str = "Drop it on the block.";
pub(crate) const BUILTIN_NOTE: &str = "Built in, so it stays as it is. Copy to edit makes one of your own.";
pub const WRITES_OFF: &str = "Writes are off for this project.";

pub use crate::sketch::Tool;

/// The keys of the tools the editor's ribbon shows keys for.
pub const TOOL_KEYS: [(Tool, egui::Key); 5] =
    [(Tool::Select, egui::Key::V), (Tool::Line, egui::Key::L), (Tool::Text, egui::Key::T), (Tool::Field, egui::Key::D), (Tool::Logo, egui::Key::G)];

/// One row of the list.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub layer: Layer,
    /// `A3 landscape · zones · used by 10 pages`.
    pub line: String,
    pub pages: usize,
    pub layout: Arc<TitleBlockLayout>,
    pub state: State,
}

/// What the sample page shows (Sample).
#[derive(Debug, Clone)]
pub struct Sample {
    pub input: FrameInput,
    pub props: BTreeMap<String, String>,
    pub newest: BTreeMap<String, String>,
    /// The page, and `on page 2`.
    pub id: PageId,
    pub page: String,
    /// The language of the drawings, which a field's own caption is in.
    pub language: Language,
    /// The title block's **Revision rows** in Settings.
    pub revision_rows: u8,
}

impl Sample {
    /// The value binding `b` shows on the sample page.
    pub fn value(&self, b: &Binding) -> String {
        use ecad_model::document::project::RevField;
        use ecad_model::objects::title_block::RevisionColumn;
        match b {
            Binding::Project(k) => self.props.get(k.as_str()).cloned().unwrap_or_default(),
            Binding::Revision(RevisionColumn::Field(RevField::Rev)) => ecad_electrical::title_blocks::bind::value(&self.input, b),
            Binding::Revision(c) => self.newest.get(c.word()).cloned().unwrap_or_default(),
            Binding::Page(_) | Binding::Print(_) => ecad_electrical::title_blocks::bind::value(&self.input, b),
        }
    }
}

/// An open DXF prompt (Import DXF, or the Logo tool's box).
#[derive(Debug, Clone, Default)]
pub struct DxfAsk {
    pub path: String,
    pub sheet: String,
    /// The Logo tool's box (block mm), else a whole-block import.
    pub logo_at: Option<ecad_model::objects::title_block::Rect>,
    pub error: Option<String>,
}

/// The images the draft's logos show.
#[derive(Debug, Default)]
pub(crate) struct Logos {
    /// Each with its name, and its picture once it is read.
    images: BTreeMap<ImageId, (String, Option<ecad_widgets::table::Picture>)>,
    project: Option<ImageId>,
}

impl Logos {
    /// What a logo naming `image`, with its own drawing `prims`, shows of the project's images.
    pub(crate) fn of(&self, image: Option<ImageId>, prims: &[ecad_model::Primitive]) -> Option<&(String, Option<ecad_widgets::table::Picture>)> {
        self.images.get(&image.or(self.project.filter(|_| prims.is_empty()))?)
    }
}

/// What a logo is made from.
enum LogoFrom {
    Image(ImageId),
    Drawing(Vec<ecad_model::Primitive>),
}

/// The editor's state.
#[derive(Debug)]
pub struct Editor {
    /// The frame shown.
    pub open: Option<String>,
    pub draft: Option<Draft>,
    pub drafts: Drafts,
    stored: String,
    pub tool: Tool,
    pub sample: bool,
    pub snap: bool,
    pub rows: Vec<Row>,
    /// The head and page count the rows were read at.
    rows_head: Option<(u64, usize)>,
    pub sample_data: Option<Sample>,
    /// The sheet the open block is laid out on, and the picture of it.
    pub lay: on_sheet::Lay,
    pub picture: Option<on_sheet::Pictured>,
    pub(crate) logos: Logos,
    pub frame: Option<frame_popover::FrameEdit>,
    pub canvas: canvas::CanvasState,
    /// A word for the person (a refusal).
    pub notice: Option<String>,
    pub ask_discard: bool,
    /// Another writer saved the open frame.
    pub meanwhile: bool,
    pub new_block: Option<new::NewBlock>,
    pub dxf: Option<DxfAsk>,
    /// The unit the project shows lengths in.
    pub(crate) unit: ecad_model::LengthUnit,
    /// The heights the project's libraries offer for a text, mm.
    pub(crate) text_sizes: Vec<f64>,
    /// What the list is searched for.
    pub query: String,
    /// The new name being typed for the open block.
    pub(crate) renaming: Option<String>,
    /// Project field…: the key being typed.
    pub project_key: Option<String>,
    /// A Checks row's item to select once its frame opens.
    pub pending_select: Option<usize>,
}

impl Default for Editor {
    fn default() -> Self {
        Editor {
            open: None,
            draft: None,
            drafts: Drafts::default(),
            stored: String::new(),
            tool: Tool::Select,
            sample: true,
            snap: true,
            rows: Vec::new(),
            rows_head: None,
            sample_data: None,
            lay: on_sheet::Lay::default(),
            picture: None,
            logos: Logos::default(),
            frame: None,
            canvas: canvas::CanvasState::default(),
            notice: None,
            ask_discard: false,
            meanwhile: false,
            new_block: None,
            dxf: None,
            unit: ecad_model::LengthUnit::default(),
            text_sizes: Vec::new(),
            query: String::new(),
            renaming: None,
            project_key: None,
            pending_select: None,
        }
    }
}

impl Editor {
    /// The canvas session the title block is drawn in, which the bottom bar, Fit and the line of what a tool asks then act on: none, as it
    /// is drawn by the editor itself.
    pub fn canvas(&self) -> Option<&ecad_canvas::view::CadApp> {
        None
    }

    /// [`Self::canvas`], to change it.
    pub fn canvas_mut(&mut self) -> Option<&mut ecad_canvas::view::CadApp> {
        None
    }

    /// Take the stored drafts.
    pub fn load(&mut self, stored: Option<&str>) {
        self.drafts = Drafts::from_stored(stored);
        self.stored = self.drafts.to_stored();
    }

    /// The drafts to store when they changed since the last call.
    pub fn to_save(&mut self) -> Option<String> {
        let s = self.drafts.to_stored();
        (s != self.stored).then(|| {
            self.stored = s.clone();
            s
        })
    }

    /// Lay the draft out on its sheet, as it is there; none with no draft. Going over to the other arrangement lets go of what is selected.
    pub(crate) fn settle(&mut self) -> Option<TitleBlockLayout> {
        let d = self.draft.as_mut()?;
        self.lay.settle(&d.now);
        let fitted = self.lay.fitted(&d.now.layout);
        if d.narrow != fitted.narrow {
            d.narrow = fitted.narrow;
            d.selected.clear();
            self.canvas.track = None;
        }
        // One thing is picked at a time, and one that is there.
        let here = |(axis, i): &(Axis, usize)| d.selected.is_empty() && *i < d.block().tracks(*axis).len();
        self.canvas.track = self.canvas.track.filter(here);
        Some(fitted.layout)
    }

    /// The row of the open frame.
    pub fn open_row(&self) -> Option<&Row> {
        let id = self.open.as_deref()?;
        self.rows.iter().find(|r| r.id == id)
    }
}

/// `A3 landscape · zones · used by 10 pages`.
fn row_line(sheet_text: &str, pages: usize) -> String {
    let used = match pages {
        0 => tr!("title_blocks.not_used_yet").to_string(),
        1 => tr!("title_blocks.used_by_1_page").to_string(),
        n => tr!("title_blocks.used_by_n_pages", n = n.to_string()),
    };
    tr!("title_blocks.sheet_text_zones_used", sheet_text = sheet_text.to_string(), used = used.to_string())
}

/// The frame's fields as the draft keeps them (every catalogue field, resolved).
fn fields_of(doc: &ecad_model::Document, id: &StyleRef) -> BTreeMap<String, String> {
    let cat = &ecad_drawing_style::catalogues::frame::CATALOGUE;
    cat.fields.iter().map(|f| (f.key.to_string(), ecad_model::registry::styles::field(doc, cat, id, f, None).text())).collect()
}

/// What a block is laid out with in `doc`.
fn sizes_of(doc: &ecad_model::Document) -> ecad_drawing_style::title_blocks::Sizes {
    ecad_drawing_style::title_blocks::Sizes::of(doc, *FrameText::of(doc))
}

/// Read the list from `doc`.
pub fn read_rows(doc: &ecad_model::Document) -> Vec<Row> {
    let text = FrameText::of(doc);
    crate::settings::frames::rows(doc, None)
        .into_iter()
        .map(|r| {
            let spec = sheet::frame_spec(doc, &r.id);
            let shown = spec.unwrap_or(doc.sheet());
            let layout = layout_of(doc, &r.id, &shown, &text);
            let pages = pages_using(doc, &r.id).len();
            let sheet_text = match spec {
                Some(s) => crate::settings::pages::sheet_words(&s),
                None => tr!("title_blocks.any_sheet").to_string(),
            };
            let state = State { name: r.name.clone(), fields: fields_of(doc, &r.id), layout: sheet::frame_block(doc, &r.id).0.clone() };
            Row { id: r.id.text(), name: r.name, layer: r.layer, line: row_line(&sheet_text, pages), pages, layout: Arc::new(layout), state }
        })
        .collect()
}

/// The sample page: the page open in Draw, else the first page, with `layout` for its block or its own.
fn sample_of(p: &ecad_engine::project::Project, active: Option<PageId>, layout: Option<&TitleBlockLayout>) -> Option<Sample> {
    let doc = p.ledger.document();
    let page = active.filter(|p| doc.pages().contains_key(p)).or_else(|| doc.page_order().first().copied())?;
    let book = Book::of(doc);
    let mut input = ecad_engine::pages::generated::input_of(doc, page, p.last_reports()).0;
    if let Some(l) = layout {
        input.block.layout = Arc::new(l.clone());
    }
    let mut props = doc.display().clone();
    props.extend(<ecad_model::InfoField as ecad_model::Word>::ALL.iter().filter_map(|f| {
        let v = doc.project().info.get(*f)?;
        Some((ecad_model::Word::word(*f).to_string(), v.to_string()))
    }));
    let issued = ecad_electrical::releases::revisions::issued(doc).into_iter().next();
    let newest = ecad_electrical::releases::revisions::FIELDS
        .iter()
        .map(|f| f.to_string())
        .chain(ecad_electrical::releases::revisions::columns(doc).into_iter().map(|c| c.field))
        .map(|f| {
            let v = issued.as_ref().map(|r| r.printed(doc, &f)).unwrap_or_default();
            (f, v)
        })
        .collect();
    let rows = ecad_model::registry::resolve(doc, &ecad_electrical::defaults::pages::TITLE_REVISION_ROWS, ecad_model::registry::Scope::project());
    let (language, revision_rows) = (Language::of(doc), rows.number().round() as u8);
    Some(Sample {
        id: page,
        page: tr!("title_blocks.on_page_page", page = book.number(doc, page).to_string()),
        props,
        newest,
        input,
        language,
        revision_rows,
    })
}

impl App {
    /// Open Library ▸ Title blocks; `at`: a Checks row's page and item, selected in its frame.
    pub fn open_title_blocks(&mut self, at: Option<(PageId, u16)>) {
        self.library.browser.tab = crate::library::browser::LibraryTab::TitleBlocks;
        self.set_workspace(crate::shell::Workspace::Library);
        self.shell.state.set_tab(crate::shell::Tab::TitleBlocks);
        if let Some((page, item)) = at {
            let id =
                self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| sheet::frame_style(p.ledger.document(), page).text()).ok());
            if let Some(id) = id {
                self.tb_refresh();
                self.tb_open(&id);
                self.library.tb.pending_select = Some(usize::from(item));
            }
        }
    }

    /// Read the list again when the head moved; keep the open draft's base current.
    pub fn tb_refresh(&mut self) {
        self.library.tb.unit = self.length_unit();
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            if self.library.tb.rows.is_empty() {
                let none = ecad_engine::project::no_project();
                self.library.tb.rows = read_rows(none);
                self.library.tb.text_sizes = ecad_electrical::title_blocks::text_sizes(none);
                self.library.tb.lay.sizes = Some(sizes_of(none));
            }
            return;
        };
        let active = self.panel.active;
        let head = p.read(&mut self.cad.session, |p, _| (p.ledger.head(), p.ledger.document().page_order().len())).ok();
        if head.is_none() || head == self.library.tb.rows_head {
            return;
        }
        let layout = self.library.tb.draft.as_ref().map(|d| d.now.layout.clone());
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let sample = layout.as_ref().and_then(|l| sample_of(p, active, Some(l)));
            (read_rows(doc), sample, ecad_electrical::title_blocks::text_sizes(doc), sizes_of(doc), doc.sheet())
        });
        let Ok((rows, sample, text_sizes, sizes, page)) = read else { return };
        let ed = &mut self.library.tb;
        ed.rows = rows;
        ed.text_sizes = text_sizes;
        (ed.lay.sizes, ed.lay.page) = (Some(sizes), sample.as_ref().map_or(page, |s| s.input.sheet));
        ed.rows_head = head;
        if sample.is_some() {
            ed.sample_data = sample;
        }
        // Changed meanwhile: the project's record moved under the draft.
        if let (Some(d), Some(id)) = (ed.draft.as_mut(), ed.open.clone()) {
            match ed.rows.iter().find(|r| r.id == id) {
                Some(r) if r.state != d.base => {
                    if d.changed() {
                        ed.meanwhile = true;
                    } else {
                        let (sel, narrow) = (std::mem::take(&mut d.selected), d.narrow);
                        *d = Draft::new(&id, r.layer == Layer::Builtin, r.state.clone());
                        d.narrow = narrow;
                        let items = d.block().items.len();
                        d.selected = sel.into_iter().filter(|i| *i < items).collect();
                    }
                }
                Some(_) => {}
                None => {
                    ed.draft = None;
                    ed.open = None;
                }
            }
        }
    }

    /// The sample values again (the draft's bindings changed, or the page shown did).
    pub(crate) fn tb_sample(&mut self) {
        let Some(layout) = self.library.tb.draft.as_ref().map(|d| d.now.layout.clone()) else { return };
        let active = self.panel.active;
        if let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) {
            let sample = p.read(&mut self.cad.session, |p, _| sample_of(p, active, Some(&layout))).ok().flatten();
            let ed = &mut self.library.tb;
            if let Some(s) = &sample {
                ed.lay.page = s.input.sheet;
            }
            ed.sample_data = sample;
        }
    }

    /// Open frame `id` in the editor: its kept draft, else as the project has it. The draft being
    /// left is kept (the list marks it with a dot).
    pub fn tb_open(&mut self, id: &str) {
        self.tb_keep();
        let key = self.drafts_key().unwrap_or_default();
        let ed = &mut self.library.tb;
        let Some(row) = ed.rows.iter().find(|r| r.id == id).cloned() else { return };
        let builtin = row.layer == Layer::Builtin;
        let mut d = match ed.drafts.get(&key, id) {
            Some(kept) if kept.base == row.state => kept.clone(),
            _ => Draft::new(id, builtin, row.state.clone()),
        };
        d.selected.clear();
        ed.draft = Some(d);
        ed.open = Some(id.to_string());
        ed.canvas.fit();
        ed.lay.show_on = None;
        ed.renaming = None;
        ed.meanwhile = false;
        ed.ask_discard = false;
        ed.frame = None;
        ed.notice = None;
        if builtin {
            ed.tool = Tool::Select;
        }
        self.tb_sample();
    }

    /// Keep the open draft in storage (only when it changed).
    pub(crate) fn tb_keep(&mut self) {
        let Some(key) = self.drafts_key() else { return };
        if let Some(d) = self.library.tb.draft.clone() {
            self.library.tb.drafts.keep(&key, &d);
        }
    }

    /// Save: one transaction with the draft's name, changed fields and block.
    pub(crate) fn tb_save(&mut self) {
        let Some(d) = self.library.tb.draft.clone() else { return };
        if d.builtin {
            self.library.tb.notice = Some(crate::text::label(BUILTIN_NOTE).into());
            return;
        }
        let body = match serde_json::to_value(&d.now.layout) {
            Ok(b) => b,
            Err(e) => {
                self.library.tb.notice = Some(e.to_string());
                return;
            }
        };
        let fields: BTreeMap<String, Option<FieldParam>> = d
            .now
            .fields
            .iter()
            .filter(|(k, v)| d.base.fields.get(*k) != Some(*v))
            .map(|(k, v)| (k.clone(), (!v.trim().is_empty()).then(|| FieldParam::Text(v.clone()))))
            .collect();
        let params = TitleblockParams {
            id: Some(d.id.clone()),
            name: (d.now.name != d.base.name).then(|| d.now.name.clone()),
            fields: (!fields.is_empty()).then_some(fields),
            body: Some(body),
            ..TitleblockParams::default()
        };
        match self.call::<Titleblock>(params).map_err(|e| e.to_string()) {
            Ok(_) => {
                let key = self.drafts_key().unwrap_or_default();
                self.library.tb.drafts.forget(&key, &d.id);
                if let Some(x) = self.library.tb.draft.as_mut() {
                    x.base = x.now.clone();
                }
                self.library.tb.meanwhile = false;
                self.library.tb.notice = None;
                self.tb_refresh();
            }
            Err(e) => self.library.tb.notice = Some(e),
        }
    }

    /// Discard the draft: back to the project's frame.
    pub(crate) fn tb_discard(&mut self) {
        let key = self.drafts_key().unwrap_or_default();
        let ed = &mut self.library.tb;
        ed.ask_discard = false;
        ed.meanwhile = false;
        let Some(id) = ed.open.clone() else { return };
        ed.drafts.forget(&key, &id);
        if let Some(r) = ed.rows.iter().find(|r| r.id == id).cloned() {
            ed.draft = Some(Draft::new(&id, r.layer == Layer::Builtin, r.state));
        }
        self.tb_sample();
    }

    /// Run a writing command from the list (new, import, duplicate, promote, delete, use); a new
    /// frame it makes opens.
    pub(crate) fn tb_run(&mut self, w: TbWrite) {
        let made = match w {
            TbWrite::New { from, sheet, name } => {
                let new = NewParams { from: Some(from), sheet, name, ..NewParams::default() };
                self.call::<Titleblock>(TitleblockParams { new: Some(new), ..TitleblockParams::default() }).map(|r| match r {
                    TitleblockReply::New { id, .. } => Some(id),
                    TitleblockReply::Frame(_) => None,
                })
            }
            TbWrite::Import { path, sheet } => self
                .call::<Titleblockimport>(TitleblockimportParams { path: Some(path), sheet: Some(sheet), ..TitleblockimportParams::default() })
                .map(|r| match r {
                    TitleblockimportReply::Frame { id, .. } => Some(id),
                    TitleblockimportReply::Logo { .. } => None,
                }),
            TbWrite::Promote(id) => {
                self.call::<Promote>(PromoteParams { key: None, catalogue: Some(StyleCatalogue::Frame), id: Some(id), name: None }).map(|_| None)
            }
            TbWrite::Use(id) => self
                .call::<Setdefault>(SetdefaultParams {
                    key: FRAME_STYLE_KEY.into(),
                    level: Some(Said(ecad_model::registry::Level::Project)),
                    value: Some(TextOrNumber::Text(id)),
                    ..SetdefaultParams::default()
                })
                .map(|_| None),
            TbWrite::Delete(id) => self
                .call::<Deletestyle>(DeletestyleParams {
                    catalogue: StyleCatalogue::Frame,
                    id: Some(id),
                    name: None,
                    replace_with: Some(BUILTIN_FRAME.into()),
                })
                .map(|_| None),
        };
        match made {
            Ok(opened) => {
                self.library.tb.notice = None;
                self.tb_refresh();
                if let Some(id) = opened {
                    self.tb_open(&id);
                }
            }
            Err(e) => self.library.tb.notice = Some(e.to_string()),
        }
    }

    /// A copy of title block `id` for the same paper, opened.
    pub(crate) fn tb_copy(&mut self, id: &str) {
        let project = self.read_doc(|doc| doc.sheet()).unwrap_or_default();
        let rows = &self.library.tb.rows;
        let Some(row) = rows.iter().find(|r| r.id == id) else { return };
        let taken: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        let own = row.state.fields.get(sheet::FRAME_SHEET_FIELD).and_then(|s| sheet::parse_frame_sheet(s));
        let name = match row.layer {
            // A ready-made one is named by its paper, which is no name for one of a person's own.
            Layer::Builtin => crate::settings::frames::new_name(&own.unwrap_or(project), &taken),
            _ => copy_name(crate::text::label(&row.name), &taken),
        };
        let sheet = row.state.fields.get(sheet::FRAME_SHEET_FIELD).filter(|s| s.as_str() != ecad_drawing_style::catalogues::frame::PAGE_SHEET);
        self.tb_run(TbWrite::New { from: id.to_string(), sheet: sheet.cloned(), name: Some(name) });
    }

    /// Give own title block `id` a new name, in one step of its own; what is not saved of the open draft stays.
    fn tb_rename(&mut self, id: String, name: String) {
        let was = self.library.tb.rows.iter().find(|r| r.id == id).map(|r| r.name.clone());
        if was.as_ref() == Some(&name) {
            return;
        }
        let params = TitleblockParams { id: Some(id.clone()), name: Some(name.clone()), ..TitleblockParams::default() };
        match self.call::<Titleblock>(params) {
            Ok(_) => {
                self.library.tb.notice = None;
                if let Some(d) = self.library.tb.draft.as_mut().filter(|d| d.id == id) {
                    d.now.name.clone_from(&name);
                    d.base.name = name;
                }
                self.tb_refresh();
            }
            Err(e) => self.library.tb.notice = Some(e.to_string()),
        }
    }

    /// Delete own title block `id`. One that pages or page types use, or that new pages would get, asks first.
    fn tb_delete(&mut self, id: String) {
        if self.read_doc(|doc| StyleRef::parse(&id).is_some_and(|id| !uses(doc, &id).is_empty())).unwrap_or_default() {
            self.ask_sure(crate::shell::sure::Act::DeleteTitleBlock(id));
        } else {
            self.tb_run(TbWrite::Delete(id));
        }
    }

    /// The title blocks' main view.
    pub(crate) fn title_blocks_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        self.tb_refresh();
        if self.library.tb.open.is_none()
            && let Some(id) = self.library.tb.rows.first().map(|r| r.id.clone())
        {
            self.tb_open(&id);
        }
        if let Some(i) = self.library.tb.pending_select.take()
            && let Some(d) = self.library.tb.draft.as_mut()
            && i < d.block().items.len()
        {
            d.selected = [i].into();
        }
        let writable = self.project_open() && self.writable();
        let sheet = ecad_widgets::SHELL.page;
        let animate = self.cad.shows_animations();
        let key = self.drafts_key().unwrap_or_default();
        let acts = crate::shell::in_rect(ui, main, CANVAS, |ui| {
            crate::shell::fill(ui, main, ecad_widgets::SHELL.bg);
            // Frame… opens under the ribbon, at the view's top right.
            self.library.tb.canvas.frame_button = Some(Rect::from_min_size(egui::pos2(main.right() - 8.0, main.top()), egui::vec2(0.0, 0.0)));
            self.tb_logos(ui.ctx());
            self.tb_picture(sheet);
            let (left, body) = main.split_left_right_at_x(main.left() + list::LIST_W);
            let mut acts = list::show(ui, left, &mut self.library.tb, &key, writable);
            acts.extend(canvas::show(ui, body, &mut self.library.tb, sheet, writable, animate));
            frame_popover::show(ui.ctx(), &mut self.library.tb);
            acts
        });
        self.tb_acts(acts);
        self.new_title_block(ui.ctx());
        self.tb_keep();
    }

    /// The title blocks' right panel.
    pub(crate) fn title_blocks_right(&mut self, ui: &mut egui::Ui) {
        let writable = self.project_open() && self.writable();
        let acts = inspector::show(ui, &mut self.library.tb, writable);
        self.tb_acts(acts);
    }

    fn tb_acts(&mut self, acts: Vec<Act>) {
        for a in acts {
            match a {
                Act::Open(id) => self.tb_open(&id),
                Act::Save => self.tb_save(),
                Act::Discard => self.tb_discard(),
                Act::Resample => self.tb_sample(),
                Act::Setting(key) => self.open_setting(key),
                Act::Run(w) => self.tb_run(w),
                Act::Copy(id) => self.tb_copy(&id),
                Act::Delete(id) => self.tb_delete(id),
                Act::Rename(id) => {
                    if self.library.tb.open.as_deref() != Some(id.as_str()) {
                        self.tb_open(&id);
                    }
                    self.library.tb.renaming = self.library.tb.open_row().map(|r| r.name.clone());
                }
                Act::Named(id, name) => self.tb_rename(id, name),
                Act::Logo { at, path } => self.tb_logo(at, &path),
            }
        }
    }

    /// The images the logos of the draft and of the listed blocks show, read when they are first shown.
    fn tb_logos(&mut self, ctx: &egui::Context) {
        let ed = &self.library.tb;
        let draft = ed.draft.as_ref().map(|d| Arc::new(d.now.layout.clone()));
        let layouts: Vec<Arc<TitleBlockLayout>> = ed.rows.iter().map(|r| r.layout.clone()).chain(draft).collect();
        self.library.tb.logos = self.logos_of(ctx, layouts.iter().map(Arc::as_ref));
    }

    /// The images the logos of `layouts` show.
    fn logos_of<'a>(&mut self, ctx: &egui::Context, layouts: impl Iterator<Item = &'a TitleBlockLayout>) -> Logos {
        let empty = |i: &BlockItem| matches!(i, BlockItem::Logo { image: None, prims, .. } if prims.is_empty());
        let mut shows_project = false;
        let mut wanted = std::collections::BTreeSet::<ImageId>::new();
        for l in layouts {
            shows_project |= l.items.iter().any(empty);
            wanted.extend(l.logos());
        }
        let project = self.read_doc(ecad_electrical::images::logo).flatten().map(|l| l.image).filter(|_| shows_project);
        wanted.extend(project);
        let images = if wanted.is_empty() {
            BTreeMap::new()
        } else {
            self.image_previews(ctx, &wanted.into_iter().collect::<Vec<_>>()).into_iter().map(|p| (p.image, (p.name, p.picture))).collect()
        };
        Logos { images, project }
    }

    /// The file of a logo: a PNG or JPEG is added to the project's images, a DXF is read as a drawing.
    fn tb_logo_from(&mut self, path: &str) -> Result<(String, LogoFrom), AppError> {
        let end = std::path::Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if crate::shell::pick::PICTURE_TYPES.contains(&end.as_str()) {
            let added = self.call::<Addimage>(AddimageParams { path: Some(path.to_string()), ..AddimageParams::default() });
            return Ok(added.map(|r| (r.name, LogoFrom::Image(r.image)))?);
        }
        let file = self.resolve(path).map_err(|e| AppError::refused(e.to_string()))?;
        let read = ecad_engine::title_blocks::dxf::logo_from_file(&file).map_err(|e| AppError::refused(e.to_string()))?;
        Ok((read.0, LogoFrom::Drawing(read.1)))
    }

    /// The Logo tool: a file into the selected logo, or a new logo at `at`; the draft only (Save writes it).
    fn tb_logo(&mut self, at: Option<ecad_model::objects::title_block::Rect>, path: &str) {
        let read = self.tb_logo_from(path);
        let ed = &mut self.library.tb;
        let (new_name, from) = match read {
            Ok(r) => r,
            Err(e) => {
                if let Some(x) = ed.dxf.as_mut() {
                    x.error = Some(e.to_string());
                }
                return;
            }
        };
        let (new_image, new_prims) = match from {
            LogoFrom::Image(id) => (Some(id), Vec::new()),
            LogoFrom::Drawing(prims) => (None, prims),
        };
        let Some(d) = ed.draft.as_mut() else { return };
        let replace = d.selected.iter().next().copied().filter(|i| matches!(d.block().items.get(*i), Some(BlockItem::Logo { .. })));
        match (replace, at) {
            (Some(i), _) => {
                d.step();
                if let Some(BlockItem::Logo { name, prims, image, .. }) = d.block_mut().items.get_mut(i) {
                    (*name, *prims, *image) = (new_name, new_prims, new_image);
                }
            }
            (None, Some(at)) => {
                OnSheet::new(d, &ed.lay).add(BlockItem::Logo { at, name: new_name, prims: new_prims, image: new_image });
            }
            (None, None) => {}
        }
        ed.dxf = None;
        ed.tool = Tool::Select;
    }
}

/// Where title block `id` is used, a sentence each: the page types and the pages that name it, the project and the standard.
pub(crate) fn uses(doc: &ecad_model::Document, id: &StyleRef) -> Vec<String> {
    /// How many are named before the rest is counted.
    const NAMED: usize = 5;
    let list = |mut names: Vec<String>| {
        let more = names.len().saturating_sub(NAMED);
        names.truncate(NAMED);
        let named = names.join(", ");
        if more == 0 { named } else { tr!("sure.and_more", names = named, n = more as u64) }
    };
    let types = ecad_electrical::styles::page::types_with_frame(doc, id).into_iter().map(|r| crate::text::label(&r.name).to_string());
    let types: Vec<String> = types.collect();
    let pages: Vec<String> = pages_using(doc, id).into_iter().map(|p| crate::checks::panel::page_name(doc, p)).collect();
    let mut out = Vec::new();
    if !types.is_empty() {
        out.push(tr!("title_blocks.delete.page_types", n = types.len() as u64, names = list(types)));
    }
    if !pages.is_empty() {
        out.push(tr!("title_blocks.delete.pages", n = pages.len() as u64, names = list(pages)));
    }
    let [project, standard] = ecad_electrical::styles::page::frame_choosers(doc, id);
    out.extend(project.then(|| tr!("title_blocks.uses.project").to_string()));
    out.extend(standard.then(|| tr!("title_blocks.uses.standard").to_string()));
    out
}

/// What deleting title block `id` does, a sentence each: where it is used, and what is there instead.
pub(crate) fn delete_words(doc: &ecad_model::Document, id: &StyleRef) -> Vec<String> {
    let name_of = |id: &StyleRef| crate::settings::frames::name_of(doc, id);
    let mut out = vec![tr!("title_blocks.delete.what", name = name_of(id))];
    out.extend(uses(doc, id));
    out.push(tr!("title_blocks.delete.instead", name = name_of(&StyleRef::Builtin(BUILTIN_FRAME.to_string()))));
    out
}

/// A name for a copy of the block called `name` that is not among `taken`: `House`, `House 2`, `House 3`.
pub(crate) fn copy_name(name: &str, taken: &[&str]) -> String {
    let base = name.rsplit_once(' ').filter(|(_, n)| n.parse::<u32>().is_ok()).map_or(name, |(base, _)| base);
    // Room for the number.
    let base: String = base.chars().take(ecad_model::objects::styles::MAX_NAME_CHARS - 5).collect();
    let is_taken = |n: &String| taken.iter().any(|t| t.eq_ignore_ascii_case(n) || crate::text::label(t).eq_ignore_ascii_case(n));
    (2..10_000).map(|n| format!("{base} {n}")).find(|n| !is_taken(n)).unwrap_or(base)
}

/// What the editor's parts ask of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(String),
    Save,
    Discard,
    /// The draft's bindings changed: read the sample values again.
    Resample,
    /// The value with this key, where it is set in Settings.
    Setting(&'static str),
    /// A writing command.
    Run(TbWrite),
    /// A copy of this title block, opened.
    Copy(String),
    /// This title block deleted, after the question when something uses it.
    Delete(String),
    /// Type a new name for this title block.
    Rename(String),
    /// The name typed for it.
    Named(String, String),
    /// A logo's file into the selected logo, or a new one at `at`.
    Logo {
        at: Option<ecad_model::objects::title_block::Rect>,
        path: String,
    },
}

/// A writing command from the title blocks' list or inspector.
#[derive(Debug, Clone, PartialEq)]
pub enum TbWrite {
    /// `titleblock {new}`: a new frame from `from` (a frame, `sheet` or `blank`), drawn for `sheet`
    /// (default the project's), called `name` (default from the sheet's size).
    New { from: String, sheet: Option<String>, name: Option<String> },
    /// `titleblockimport`: a new frame from the DXF file at `path`, drawn for `sheet`.
    Import { path: String, sheet: String },
    /// `promote`: the frame into the standard.
    Promote(String),
    /// `setdefault print.frame.style`: the frame the project's pages use.
    Use(String),
    /// `deletestyle`: the frame; its pages go back to the built-in.
    Delete(String),
}

/// The default that names the frame the project's pages use.
const FRAME_STYLE_KEY: &str = "print.frame.style";
/// The built-in frame a deleted frame's pages go back to.
const BUILTIN_FRAME: &str = "sheet";

/// Whether `id` is a built-in frame.
pub fn is_builtin(id: &str) -> bool {
    StyleRef::parse(id).is_some_and(|r| r.is_builtin())
}
