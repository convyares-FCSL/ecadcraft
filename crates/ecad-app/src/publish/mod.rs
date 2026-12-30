//! Release ▸ Publish (pick, order, print settings). Publish has no
//! history; released revisions live in Draw's History panel.
//!
//! - **Left: output sets** ([`sets`]). **Full booklet**, the whole book as the project prints, then the project's own
//!   sets, each with its pages and settings.
//! - **Centre: every page** at a readable size, under its folder, its page type or no heading ([`GroupBy`]); a heading folds.
//!   Folding hides pages from view only. Tick to include: the ticked pages become Print Book's page list (all ticked:
//!   every page). Pages always print in book order today, so dragging to reorder is not offered;
//!   its place is said on hover.
//! - **Right: the output settings.** **PDF** (the file, colour or black, line weights; the paper is
//!   each sheet's own) or **DXF** (colour or black, the DXF version, the folder; one file per
//!   sheet), and **Print** ([`to_printer`]); the pages keep their
//!   numbers in the book. The watermark, its words and the print date are set here alone (Settings does not show
//!   them), for the project or for the set shown. The selected page as it will print. Export PDF runs `printbook` and Export DXF
//!   runs `exportdxf` through the command path (one call each, no transaction).
//!
//! Thumbnails are the page as it is published ([`ecad_engine::pages::preview::published_drawing`]: no check
//! highlights, and every entity in ink with Colour = Black), at most
//! [`THUMBS_PER_FRAME`] a frame, kept until a change touches their page.

pub mod revisions;
pub mod sets;
pub mod to_printer;

use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::defaults::print;
use ecad_electrical::language::{Language, Prints as _};
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_engine::pages::preview::{PreviewView, published_drawing, rasterise};
use ecad_model::objects::output_set::{DxfVersion, PrintLayer};
use ecad_model::{FolderId, PageId, StyleRef, Word as _};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Align2, Rect, Sense, Stroke, pos2, vec2};

use crate::reports::panel::ScopeKind;
use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::ribbon::Greyed;

/// A column's header, an output set's row, and the pill with the page count.
const HEAD_H: f32 = 44.0;
const SET_ROW_H: f32 = 50.0;
const PAGES_PILL: egui::Vec2 = egui::vec2(84.0, 26.0);
/// The tick on a chosen thumbnail: its points from the badge's centre, and its stroke, px.
const TICK: [egui::Vec2; 3] = [egui::vec2(-4.0, 0.0), egui::vec2(-1.0, 3.0), egui::vec2(4.5, -3.5)];
const TICK_PX: f32 = 1.8;

/// Stable ids (author ids) of Publish's controls; the Full booklet row's comes first.
pub const SET_FULL: &str = "publish.set.full_booklet";
/// The "All n pages" tick on a report's first tile: its size.
const ALL_LINK: egui::Vec2 = egui::vec2(64.0, 16.0);
/// A page tile's stable id: `publish.page.<hex>`; its tick's `publish.page.<hex>.include`.
pub const PAGE: &str = "publish.page";
/// The choice of what the pages are grouped by, its segments ending with their words.
pub const GROUP: &str = "publish.group";
/// A group's heading: its key follows ([`GroupKey::id`]).
pub const GROUP_HEAD: &str = "publish.group_head";
/// A heading's room above its pages.
const GROUP_HEAD_H: f32 = 34.0;
pub const EXPORT: &str = "publish.export";
/// The height the result line adds to the footer (two lines of small text).
const RESULT_H: f32 = 32.0;
pub const PRINT: &str = "publish.print";
pub const PATH: &str = "ecad.printbook.path";
/// The PDF file's name field.
pub const FILE_NAME: &str = "ecad.printbook.name";
pub const COLOUR: &str = "publish.colour";
/// The output format choice, and its two segments: PDF or DXF.
pub const FORMAT: &str = "publish.format";
pub const FORMAT_PDF: &str = "publish.format.pdf";
pub const FORMAT_DXF: &str = "publish.format.dxf";
/// DXF's folder and version.
pub const DXF_FOLDER: &str = "ecad.exportdxf.folder";
/// What DXF's folder holds.
pub const DXF_FOLDER_SPEC: crate::shell::pick::PathSpec = crate::shell::pick::PathSpec::folder(crate::shell::pick::OUTPUTS);
/// The watermark's words.
pub const WATERMARK_TEXT: &str = "publish.watermark.text";
/// The switch for symbols without blocks.
pub const DXF_EXPLODE: &str = "publish.dxf.explode";
pub const DXF_VERSION: &str = "publish.dxf.version";
pub(crate) const LINEWEIGHTS: &str = "publish.lineweights";
pub(crate) const PREVIEW: &str = "publish.preview";
/// An output set's row (`publish.set.<hex>`), the shown set's name, and its switches.
pub const SET: &str = "publish.set";
pub const SET_NAME: &str = "publish.set.name";
pub const SET_RELEASE: &str = "publish.set.release";
/// What a set's pages can be drawn without, each with its switch's stable id.
pub const LAYERS: [(PrintLayer, &str); 4] = [
    (PrintLayer::WireLabels, "publish.layer.wire_labels"),
    (PrintLayer::LocationBoxes, "publish.layer.location_boxes"),
    (PrintLayer::LinkLines, "publish.layer.link_lines"),
    (PrintLayer::PanelLabels, "publish.layer.panel_labels"),
];
/// The width of the shown set's name.
const SET_NAME_W: f32 = 180.0;
/// The left column's width.
pub(crate) const SETS_W: f32 = 260.0;
/// A page tile's thumbnail.
pub(crate) const THUMB_W: f32 = 212.0;
pub(crate) const THUMB_H: f32 = 150.0;
/// Thumbnails drawn in one frame at most.
pub(crate) const THUMBS_PER_FRAME: usize = 3;

/// One page's thumbnail.
struct Thumb {
    texture: egui::TextureHandle,
}

impl std::fmt::Debug for Thumb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(tr!("publish.thumb"))
    }
}

/// A page of the book: a page, and which of its sheets (0-based; a report's sheets are each a page of the book).
pub type Leaf = (PageId, usize);

/// What Publish groups the pages by. They print in book order all the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GroupBy {
    None,
    #[default]
    Folder,
    /// The page type (Settings ▸ Sheets ▸ Page types).
    Type,
}

impl GroupBy {
    const ALL: [GroupBy; 3] = [GroupBy::None, GroupBy::Folder, GroupBy::Type];
}

/// What the pages of a group share.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupKey {
    /// Every page, under no heading.
    All,
    /// The folder they are in; `None` for the pages in none.
    Folder(Option<FolderId>),
    Type(StyleRef),
}

impl GroupKey {
    /// The stable id of its heading.
    pub fn id(&self) -> String {
        match self {
            GroupKey::All => GROUP_HEAD.to_string(),
            GroupKey::Folder(f) => format!("{GROUP_HEAD}.{}", f.map_or_else(|| "none".to_string(), |f| f.hex())),
            GroupKey::Type(t) => format!("{GROUP_HEAD}.{}", t.text()),
        }
    }
}

/// Publish's state between frames.
#[derive(Debug, Default)]
pub struct Publish {
    /// Pages of the book unticked (left out of the output).
    pub excluded: BTreeSet<Leaf>,
    /// The page of the book shown "as it will print".
    pub preview: Option<Leaf>,
    thumbs: BTreeMap<Leaf, Thumb>,
    /// The project serial and change count the thumbnails are good for.
    thumbs_at: Option<(u64, u64)>,
    /// The thumbnails are drawn in ink (Colour = Black).
    thumbs_black: bool,
    /// The shown set's marks and the layers it leaves out, when the thumbnails were drawn.
    thumbs_set: Option<(print::Marks, BTreeSet<PrintLayer>)>,
    /// The watermark's words while they are typed: what they were, and the text.
    words: (String, String),
    /// Whether the project was as released, and the day, when the thumbnails were drawn: every page shows both.
    thumbs_as_of: ecad_electrical::pages::frames::AsOf,
    /// The scope and change count the sheet count was taken at.
    counted: Option<((u64, u64), u64, u64)>,
    /// What the last Export said.
    pub note: Option<String>,
    /// DXF is chosen instead of PDF.
    pub dxf: bool,
    /// The folder DXF files are written into.
    pub dxf_folder: String,
    /// The DXF version written.
    pub dxf_version: DxfVersion,
    /// Symbols are written to the DXF as plain shapes, not blocks.
    pub dxf_explode: bool,
    /// The output sets, and the one shown.
    pub sets: sets::Sets,
    /// Thumbnails drawn so far (tests: only when a change touched the page).
    pub drawn: u64,
    /// Pages whose thumbnail could not be drawn, kept until a change touches them (so they are
    /// not projected again every frame).
    failed: BTreeSet<Leaf>,
    /// The groups folded: their pages are out of view, and print as they are ticked.
    pub folded: BTreeSet<GroupKey>,
    /// Bumped whenever `excluded` changes.
    excluded_rev: u64,
    /// The book as Publish lays it out, kept until the Pages rows or the ticks change.
    book: Book,
    /// How many times the book was worked out (tests: not every frame).
    pub books: u64,
    /// The page range typed to tick only those pages (`400-449`).
    pub range: String,
}

/// The pages in book order, their groups, their places in the output and Print Book's page list,
/// worked out from the Pages rows and the ticks only when either changed.
#[derive(Debug, Default)]
struct Book {
    /// (the Pages rows' rebuild count, `excluded_rev`, what they are grouped by, and by type the project's change count: a type can be given
    /// another name) they were worked out at.
    at: Option<(u64, u64, GroupBy, u64)>,
    groups: Vec<Group>,
    order: Vec<Leaf>,
    position: BTreeMap<Leaf, usize>,
    /// Print Book's page list (`None`: every page).
    pages: Option<String>,
}

impl Publish {
    /// Tick or untick a page of the book.
    pub fn toggle(&mut self, leaf: Leaf) {
        if !self.excluded.remove(&leaf) {
            self.excluded.insert(leaf);
        }
        self.excluded_rev += 1;
    }

    /// Tick (`on`) or untick every page of report `page`, its `sheets` sheets.
    pub fn tick_report(&mut self, page: PageId, sheets: usize, on: bool) {
        for k in 0..sheets.max(1) {
            if on {
                self.excluded.remove(&(page, k));
            } else {
                self.excluded.insert((page, k));
            }
        }
        self.excluded_rev += 1;
    }

    /// Tick every page.
    pub fn select_all(&mut self) {
        self.excluded.clear();
        self.excluded_rev += 1;
    }
}

/// One group of pages, in book order.
#[derive(Debug)]
struct Group {
    key: GroupKey,
    name: String,
    /// Each page of the book in the group: (page and sheet, number, title).
    pages: Vec<(Leaf, String, String)>,
}

fn c32(c: ecad_model::palette::Color) -> egui::Color32 {
    ecad_widgets::color(c)
}

impl App {
    /// The pages of the book in order, and their groups in the order of their first page.
    fn publish_groups(&mut self, by: GroupBy) -> (Vec<(Leaf, String)>, Vec<Group>) {
        let names: BTreeMap<GroupKey, String> = match by {
            GroupBy::None => BTreeMap::new(),
            GroupBy::Folder => {
                let folders = self.panel.tree().iter().filter_map(|r| match r {
                    ecad_engine::TreeRow::Folder { id, name, .. } => Some((GroupKey::Folder(Some(*id)), name.clone())),
                    ecad_engine::TreeRow::Page(_) => None,
                });
                folders.collect()
            }
            GroupBy::Type => {
                let types: BTreeSet<StyleRef> = self.panel.rows().iter().map(|r| r.page_type.clone()).collect();
                let named = self.read_doc(|doc| {
                    let name = |t: &StyleRef| ecad_model::registry::styles::name(doc, &ecad_electrical::styles::page::CATALOGUE, t);
                    types.iter().map(|t| (GroupKey::Type(t.clone()), crate::text::label(&name(t)).to_string())).collect()
                });
                named.unwrap_or_default()
            }
        };
        let mut book = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        let mut at: BTreeMap<GroupKey, usize> = BTreeMap::new();
        for r in self.panel.rows() {
            // A report's every sheet is a page of the book, by its own number.
            let leaves: Vec<(Leaf, String, String)> = match self.panel.report_sheets(r.id) {
                Some(numbers) => numbers.iter().enumerate().map(|(k, n)| ((r.id, k), n.clone(), r.title.clone())).collect(),
                None => vec![((r.id, 0), r.number.clone(), r.title.clone())],
            };
            book.extend(leaves.iter().map(|l| (l.0, l.1.clone())));
            let key = match by {
                GroupBy::None => GroupKey::All,
                GroupBy::Folder => GroupKey::Folder(r.folder),
                GroupBy::Type => GroupKey::Type(r.page_type.clone()),
            };
            let i = *at.entry(key.clone()).or_insert(groups.len());
            match groups.get_mut(i) {
                Some(g) => g.pages.extend(leaves),
                None => {
                    let name = names.get(&key).cloned().unwrap_or_else(|| tr!("developer.debugger.pages").into());
                    groups.push(Group { key, name, pages: leaves });
                }
            }
        }
        (book, groups)
    }

    /// Keep the book (groups, order, places) and Print Book's scope in step with the Pages rows
    /// and the ticks, and the sheet count with the project: each worked out again only when what
    /// it reads changed.
    fn publish_sync(&mut self) {
        let by = self.shell.state.publish_group;
        let names = if by == GroupBy::Type { self.change_count() } else { 0 };
        if self.publish.book.at != Some((self.panel.rebuilds, self.publish.excluded_rev, by, names)) {
            let (book, groups) = self.publish_groups(by);
            let order: Vec<Leaf> = book.iter().map(|p| p.0).collect();
            let present: BTreeSet<Leaf> = order.iter().copied().collect();
            let before = self.publish.excluded.len();
            self.publish.excluded.retain(|p| present.contains(p));
            if self.publish.excluded.len() != before {
                self.publish.excluded_rev += 1;
            }
            let excluded = &self.publish.excluded;
            let mut position = BTreeMap::new();
            for p in order.iter().filter(|p| !excluded.contains(p)) {
                let n = position.len() + 1;
                position.insert(*p, n);
            }
            let pages =
                (!excluded.is_empty()).then(|| book.iter().filter(|p| !excluded.contains(&p.0)).map(|p| p.1.as_str()).collect::<Vec<_>>().join(", "));
            self.publish.books += 1;
            self.publish.book = Book { at: Some((self.panel.rebuilds, self.publish.excluded_rev, by, names)), groups, order, position, pages };
        }
        let Some(d) = &mut self.dialogs.print_book else { return };
        d.hidden = true;
        // Print Book is opened again after an export: give it the ticks back.
        match &self.publish.book.pages {
            None => d.scope = ScopeKind::All,
            Some(list) => {
                d.scope = ScopeKind::Pages;
                if d.pages != *list {
                    d.pages.clone_from(list);
                }
            }
        }
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else { return };
        let Ok(count) = p.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        let counted = ((self.panel.rebuilds, self.publish.excluded_rev), self.seen.project_serial, count);
        if self.publish.counted.as_ref() == Some(&counted) {
            return;
        }
        let scope = match &self.publish.book.pages {
            Some(list) => ecad_engine::export::printbook::Scope::Pages(list.clone()),
            None => ecad_engine::export::printbook::Scope::All,
        };
        if let Ok(((sheets, unknown, flagged), notes)) = p.configure(&mut self.cad.session, |p| {
            (ecad_engine::export::printbook::count(p, &scope), ecad_engine::export::printbook::notes(p, &scope))
        }) && let Some(d) = &mut self.dialogs.print_book
        {
            d.sheets = sheets;
            d.unknown = unknown;
            d.flagged = flagged;
            d.notes = notes;
        }
        self.publish.counted = Some(counted);
    }

    /// Draw up to [`THUMBS_PER_FRAME`] missing thumbnails of `want`; drop the ones a change
    /// touched.
    fn publish_thumbs(&mut self, ctx: &egui::Context, want: &[Leaf]) {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            self.publish.thumbs.clear();
            self.publish.thumbs_at = None;
            return;
        };
        // Colour = Black draws every thumbnail in ink: a switch draws them again.
        let black = self.dialogs.print_book.as_ref().is_some_and(|d| d.mono);
        if self.publish.thumbs_black != black {
            self.publish.thumbs_black = black;
            self.publish.thumbs_at = None;
        }
        let set = self.publish_settings();
        let marks = set.as_ref().map(|s| (print::Marks::of_set(s), s.without.clone()));
        if self.publish.thumbs_set != marks {
            self.publish.thumbs_set = marks;
            self.publish.thumbs_at = None;
        }
        let serial = self.seen.project_serial;
        let since = self.publish.thumbs_at.filter(|a| a.0 == serial).map(|a| a.1);
        let read = p.read(&mut self.cad.session, |p, _| (p.change_count(), since.map(|n| p.shown_changes_since(n)), p.as_of()));
        let Ok((count, touched, as_of)) = read else { return };
        let same = std::mem::replace(&mut self.publish.thumbs_as_of, as_of) == as_of;
        match touched.filter(|_| same) {
            None | Some(None) => {
                self.publish.thumbs.clear();
                self.publish.failed.clear();
            }
            Some(Some(pages)) => {
                self.publish.thumbs.retain(|k, _| !pages.contains(&k.0));
                self.publish.failed.retain(|k| !pages.contains(&k.0));
            }
        }
        self.publish.thumbs_at = Some((serial, count));
        let sheet = ecad_model::palette::sheet::PAPER.sheet;
        let bg = [sheet.r, sheet.g, sheet.b];
        let (w, h) = (THUMB_W as u32 * 2, THUMB_H as u32 * 2);
        let mut drawn = 0;
        for leaf in want {
            let (page, sheet) = leaf;
            if drawn >= THUMBS_PER_FRAME {
                ctx.request_repaint();
                break;
            }
            if self.publish.thumbs.contains_key(leaf) || self.publish.failed.contains(leaf) {
                continue;
            }
            drawn += 1;
            // The page's drawing, and for a report of several sheets the window of this sheet in it.
            let read = p.read(&mut self.cad.session, |p, _| {
                let windows =
                    ecad_electrical::pages::generated::sheet_windows_of(p.ledger.document(), *page, p.derived().page_reports(p.ledger.document()));
                (published_drawing(p, *page, black, set.as_ref()), (windows.len() > 1).then(|| windows.get(*sheet).copied()).flatten())
            });
            let (d, window) = match read {
                Ok((Ok(d), w)) => (d, w),
                // The page cannot be drawn: remember it until a change touches it.
                Ok((Err(_), _)) => {
                    self.publish.failed.insert(*leaf);
                    continue;
                }
                // The project is busy: try again next frame.
                Err(_) => {
                    ctx.request_repaint();
                    break;
                }
            };
            let view = match window {
                // The sheet's own window, at the thumbnail's aspect, with the same room as a whole page.
                Some((lo, hi)) => {
                    let aspect = f64::from(w.max(1)) / f64::from(h.max(1));
                    let height = (hi.y - lo.y).max((hi.x - lo.x) / aspect).max(1e-6) * 1.05;
                    PreviewView { center: ecad_model::Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0), height }
                }
                None => PreviewView::extents(&d, w, h),
            };
            match rasterise(&d, view, w, h, bg, 0.0) {
                Ok(img) => {
                    let image = ecad_widgets::rgba_image([img.width as usize, img.height as usize], &img.rgba);
                    let texture = ctx.load_texture(format!("publish.thumb.{}.{sheet}", page.hex()), image, egui::TextureOptions::LINEAR);
                    self.publish.thumbs.insert(*leaf, Thumb { texture });
                    self.publish.drawn += 1;
                }
                Err(_) => {
                    self.publish.failed.insert(*leaf);
                }
            }
        }
    }

    /// Publish's main view: the output sets at the left, the pages in the centre.
    pub(crate) fn publish_main(&mut self, ui: &mut egui::Ui, main: Rect) {
        let s = ecad_widgets::SHELL;
        let line = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line));
        ui.painter().rect_filled(main, 0.0, c32(s.bg));
        let open = self.project_open();
        if open {
            self.publish_sync();
            self.publish_sets_sync();
            self.publish_sync();
        }
        let total = self.publish.book.order.len();
        let included = total.saturating_sub(self.publish.excluded.len());

        // Left: the output sets.
        let sets = Rect::from_min_max(main.min, pos2(main.left() + SETS_W, main.bottom()));
        ui.painter().rect_filled(sets, 0.0, c32(s.panel));
        ui.painter().vline(sets.right() - 0.5, sets.y_range(), line);
        let head = Rect::from_min_size(sets.min, vec2(sets.width(), HEAD_H));
        bar::text_at(ui, head.left() + space::L, head.center().y, tr!("publish.output_sets"), ui_type::BODY_EMPHASIS, c32(s.text));
        let plus = Rect::from_center_size(
            pos2(head.right() - space::L - ecad_widgets::tokens::space::M, head.center().y),
            egui::Vec2::splat(ecad_widgets::tokens::size::CONTROL_SMALL),
        );
        let can_edit = open && self.writable();
        let new = bar::icon_button(ui, plus, ecad_widgets::tokens::Icon::Plus, tr!("publish.new_output_set"), 14.0, false);
        if new.on_hover_text(tr!("publish.new_output_set")).clicked() && can_edit {
            self.publish_new_set(false);
        }
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, line);
        let shown = self.publish.sets.shown;
        let mut rows = vec![(None, SET_FULL.to_string(), tr!("publish.full_booklet").to_string(), if shown.is_none() { included } else { total })];
        rows.extend(self.publish.sets.list.iter().map(|(id, name, pages)| (Some(*id), format!("{SET}.{}", id.hex()), name.clone(), *pages)));
        let mut pick = None;
        crate::shell::in_rect(ui, Rect::from_min_max(pos2(sets.left(), head.bottom() + space::S), sets.max), "publish.sets", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // A set just made is turned to.
            let to = self.publish.sets.rename.then(|| rows.iter().position(|r| r.0 == shown)).flatten();
            ecad_widgets::paging::list(ui, egui::Id::unique("publish.sets.list"), rows.len(), SET_ROW_H + space::XS, to, |ui, i| {
                let Some((id, author, name, pages)) = rows.get(i) else { return };
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SET_ROW_H + space::XS), Sense::click());
                let r = Rect::from_min_size(row.min, vec2(row.width(), SET_ROW_H)).shrink2(vec2(space::S, 0.0));
                let on = *id == shown;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
                ecad_widgets::prim::author_id(&resp, author);
                if on {
                    ecad_widgets::prim::picked(ui.painter(), r, ecad_widgets::tokens::radius::BUTTON);
                }
                let ink = c32(if on { s.text } else { s.text_2 });
                bar::text_at(ui, r.left() + space::M + 2.0, r.top() + 16.0, name, ui_type::BODY_EMPHASIS, ink);
                let sub = tr!("publish.included_of_total_pages", included = pages.to_string(), total = total.to_string());
                bar::text_at(ui, r.left() + space::M + 2.0, r.top() + 35.0, &sub, ui_type::SMALL, c32(s.text_3));
                if resp.clicked() && !on {
                    pick = Some(*id);
                }
            });
        });
        if let Some(id) = pick {
            self.publish_show_set(id);
            ui.ctx().request_repaint();
        }
        // Centre: the pages.
        let centre = Rect::from_min_max(pos2(sets.right(), main.top()), main.max);
        let (mut range_tick, mut named) = (false, false);
        let mut group_by = self.shell.state.publish_group;
        let chead = Rect::from_min_size(centre.min, vec2(centre.width(), HEAD_H));
        ui.painter().rect_filled(chead, 0.0, c32(s.panel));
        ui.painter().hline(chead.x_range(), chead.bottom() - 0.5, line);
        crate::shell::in_rect(ui, chead.shrink2(vec2(space::L, space::S)), "publish.head", |ui| {
            ui.horizontal_centered(|ui| {
                if shown.is_some() && self.publish.sets.loaded.is_some() {
                    let name = &mut self.publish.sets.name;
                    let e = TextEntry::new(name, tr!("publish.set_name")).author_id(SET_NAME).read_only(!can_edit).width(SET_NAME_W).show(ui);
                    if std::mem::take(&mut self.publish.sets.rename) {
                        e.request_focus();
                    }
                    named = e.lost_focus();
                } else {
                    ui.label(egui::RichText::new(tr!("publish.full_booklet")).strong().color(c32(s.text)));
                }
                ui.add_space(space::L);
                ui.label(egui::RichText::new(tr!("reports.panel.group")).color(c32(s.text_2)));
                let mut at = GroupBy::ALL.iter().position(|g| *g == group_by).unwrap_or(0);
                let words = [tr!("cables.editor.none"), tr!("devices.renumber_dialog.folder"), tr!("cables.editor.type")];
                ecad_widgets::prim::Segmented::new(&mut at, &words).name(GROUP).show(ui);
                group_by = GroupBy::ALL.get(at).copied().unwrap_or_default();
                let count = tr!("publish.included_pages_in_book_order_untick", included = included.to_string());
                // A page range ticks exactly those pages (a 50-sheet BOM at once). The count has the room it leaves.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if open {
                        let tick = ui.add(ecad_widgets::prim::Button::new(tr!("publish.tick_only_these")).small());
                        tick.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr!("publish.tick_range")));
                        let e = TextEntry::new(&mut self.publish.range, tr!("publish.page_range")).placeholder("400-449").width(140.0).show(ui);
                        // A field ends at its text, so what stands on its left begins past the field's own padding.
                        ui.add_space(space::M);
                        ui.label(egui::RichText::new(tr!("developer.debugger.pages")).color(c32(s.text_2)));
                        if tick.clicked() || (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                            range_tick = true;
                        }
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&count).color(c32(s.text_2))).truncate());
                    });
                });
            });
        });
        if self.shell.state.publish_group != group_by {
            self.shell.state.publish_group = group_by;
            self.publish_sync();
        }
        if range_tick {
            self.publish_tick_range();
        }
        if named {
            self.publish_name_set();
        }
        let body = Rect::from_min_max(pos2(centre.left(), chead.bottom()), centre.max);
        if !open {
            crate::shell::in_rect(ui, body.shrink(space::XL), "publish.empty", |ui| {
                ecad_widgets::prim::read_value(ui, tr!("publish.no_project_is_open"));
            });
            return;
        }
        let book = &self.publish.book;
        let in_book = |p: &Leaf| book.position.contains_key(p) || self.publish.excluded.contains(p);
        if self.publish.preview.is_none_or(|p| !in_book(&p)) {
            let shown = self.panel.active.map(|a| (a, if self.panel.sheets().page == Some(a) { self.panel.sheets().shown } else { 0 }));
            self.publish.preview = shown.filter(in_book).or(book.order.first().copied());
        }
        let mut toggles = Vec::new();
        // "All n" on a report's first tile: (report, its sheets, tick them).
        let mut whole: Option<(PageId, usize, bool)> = None;
        let reports: BTreeMap<PageId, usize> = book.order.iter().filter(|l| l.1 > 0).fold(BTreeMap::new(), |mut m, l| {
            m.insert(l.0, l.1 + 1);
            m
        });
        let mut chosen = None;
        let mut visible = Vec::new();
        let sheet = &ecad_model::palette::sheet::PAPER;
        let thumbs = &self.publish.thumbs;
        let preview = self.publish.preview;
        let excluded = &self.publish.excluded;
        let tile = vec2(THUMB_W + 8.0, THUMB_H + 34.0);
        let gap = vec2(space::XL, space::L);
        let folded = &self.publish.folded;
        let mut fold = None;
        let head_h = |g: &Group| if g.key == GroupKey::All { 0.0 } else { GROUP_HEAD_H };
        // A folded group is its heading alone.
        let rows_of = |g: &Group, per_row: usize| if folded.contains(&g.key) { 0 } else { g.pages.len().div_ceil(per_row) };
        crate::shell::in_rect(ui, body.shrink2(vec2(space::XL, space::L)), "publish.pages", |ui| {
            let per_row = (((ui.available_width() + gap.x) / (tile.x + gap.x)).floor() as usize).max(1);
            // Each group's top, in the content's own coordinates.
            let mut tops = Vec::with_capacity(book.groups.len());
            let mut y = 0.0;
            for g in &book.groups {
                tops.push(y);
                let rows = rows_of(g, per_row);
                y += head_h(g) + rows as f32 * (tile.y + gap.y) + space::M;
            }
            let height = y;
            egui::ScrollArea::vertical().id_salt("publish.pages.scroll").auto_shrink([false, false]).show_viewport(ui, |ui, view| {
                ui.set_height(height);
                let origin = ui.max_rect().min;
                for (g, top) in book.groups.iter().zip(&tops) {
                    let rows = rows_of(g, per_row);
                    let group_head = head_h(g);
                    let bottom = top + group_head + rows as f32 * (tile.y + gap.y);
                    if bottom < view.top() || *top > view.bottom() {
                        continue;
                    }
                    if g.key != GroupKey::All {
                        let at = Rect::from_min_size(origin + vec2(0.0, *top), vec2(ui.available_width(), ecad_widgets::tokens::size::CONTROL));
                        let open = !folded.contains(&g.key);
                        let ticked = g.pages.iter().filter(|p| !excluded.contains(&p.0)).count();
                        let of = tr!("publish.included_of_total_pages", included = ticked.to_string(), total = g.pages.len().to_string());
                        let build = egui::UiBuilder::new().max_rect(at).id_salt(g.key.id());
                        let head = ui.scope_builder(build, |ui| ecad_widgets::panel::section_header(ui, open, &g.name, &of)).inner;
                        head.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &g.name));
                        ecad_widgets::prim::author_id(&head, &g.key.id());
                        if head.clicked() {
                            fold = Some(g.key.clone());
                        }
                    }
                    // Only the rows in view are laid out.
                    let first = (((view.top() - top - group_head) / (tile.y + gap.y)).floor().max(0.0)) as usize;
                    let last = (((view.bottom() - top - group_head) / (tile.y + gap.y)).ceil().max(0.0) as usize).min(rows);
                    for row in first..last {
                        for col in 0..per_row {
                            let Some((id, number, title)) = g.pages.get(row * per_row + col) else { break };
                            let at = origin + vec2(col as f32 * (tile.x + gap.x), top + group_head + row as f32 * (tile.y + gap.y));
                            let r = Rect::from_min_size(at, tile);
                            let resp = ui.interact(r, egui::Id::unique(("publish.page", *id)), Sense::click());
                            // A report's later sheets are named by their sheet too (`publish.page.<hex>.2`).
                            let name = if id.1 == 0 { format!("{PAGE}.{}", id.0.hex()) } else { format!("{PAGE}.{}.{}", id.0.hex(), id.1 + 1) };
                            let on = !excluded.contains(id);
                            let words = format!("{number:0>2} {title}");
                            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, preview == Some(*id), &words));
                            ecad_widgets::prim::author_id(&resp, &name);
                            visible.push(*id);
                            let pic = Rect::from_min_size(r.min + egui::Vec2::splat(ecad_widgets::tokens::space::XS), vec2(THUMB_W, THUMB_H));
                            let p = ui.painter();
                            if preview == Some(*id) {
                                p.rect_filled(r, ecad_widgets::style::corner(6.0), c32(s.accent_soft));
                                p.rect_stroke(
                                    r,
                                    ecad_widgets::style::corner(6.0),
                                    Stroke::new(ecad_widgets::tokens::line::SELECTED_PX, c32(s.accent)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            match thumbs.get(id) {
                                Some(t) => {
                                    p.image(t.texture.id(), pic, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ecad_widgets::style::NO_TINT);
                                }
                                None => {
                                    p.rect_filled(pic, 0.0, c32(sheet.sheet));
                                }
                            }
                            p.rect_stroke(
                                pic,
                                0.0,
                                Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line_strong)),
                                egui::StrokeKind::Inside,
                            );
                            if !on {
                                p.rect_filled(pic, 0.0, c32(ecad_widgets::dialog::SCRIM));
                            }
                            // Tick (include) at the top left.
                            let tick = Rect::from_min_size(
                                pic.min + egui::Vec2::splat(ecad_widgets::tokens::space::S),
                                egui::Vec2::splat(ecad_widgets::tokens::size::ICON),
                            );
                            let tr = ui.interact(tick.expand(3.0), egui::Id::unique(("publish.tick", *id)), Sense::click());
                            let include = tr!("publish.include_page_number", number = format!("{number:0>2}"));
                            tr.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &include));
                            ecad_widgets::prim::author_id(&tr, &format!("{name}.include"));
                            let p = ui.painter();
                            p.rect_filled(tick, ecad_widgets::style::corner(3.0), c32(if on { s.accent } else { s.raised }));
                            p.rect_stroke(
                                tick,
                                ecad_widgets::style::corner(3.0),
                                Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(if on { s.accent } else { s.line_strong })),
                                egui::StrokeKind::Inside,
                            );
                            if on {
                                let c = tick.center();
                                p.line_segment([c + TICK[0], c + TICK[1]], Stroke::new(TICK_PX, c32(s.on_accent)));
                                p.line_segment([c + TICK[1], c + TICK[2]], Stroke::new(TICK_PX, c32(s.on_accent)));
                            }
                            if tr.clicked() {
                                toggles.push(*id);
                            }
                            let label_y = pic.bottom() + 14.0;
                            let ink = c32(if on { s.text } else { s.text_3 });
                            let x = bar::text_at(ui, pic.left() + 2.0, label_y, &format!("{number:0>2}"), ui_type::SMALL, c32(s.text_3));
                            let end = bar::text_at(ui, x + space::S, label_y, title, ui_type::BODY, ink);
                            // A report's first tile ticks or unticks all its pages at once.
                            if id.1 == 0
                                && let Some(n) = reports.get(&id.0).copied()
                            {
                                let all_on = (0..n).all(|k| !excluded.contains(&(id.0, k)));
                                let words = tr!("publish.all_n_pages", n = n as u64);
                                let link = Rect::from_min_size(pos2(r.right() - ALL_LINK.x, label_y - ALL_LINK.y / 2.0), ALL_LINK);
                                let lr = ui.interact(link, egui::Id::unique(("publish.whole", id.0)), Sense::click());
                                lr.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, all_on, words.clone()));
                                ecad_widgets::prim::author_id(&lr, &format!("{name}.all"));
                                ui.painter().text(
                                    pos2(link.right(), label_y),
                                    Align2::RIGHT_CENTER,
                                    words,
                                    bar::font(ui, ui_type::SMALL),
                                    c32(s.accent_text),
                                );
                                if lr.on_hover_text(tr!("publish.tick_or_untick_every_page_of_this_report")).clicked() {
                                    whole = Some((id.0, n, !all_on));
                                }
                            }
                            if !on {
                                ui.painter().hline(
                                    (pic.left() + 2.0)..=end,
                                    label_y,
                                    Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.text_3)),
                                );
                            }
                            if resp.clicked() {
                                chosen = Some(*id);
                            }
                            resp.on_hover_text(tr!("publish.click_to_preview_it"));
                        }
                    }
                }
            });
        });
        if let Some(key) = fold
            && !self.publish.folded.remove(&key)
        {
            self.publish.folded.insert(key);
        }
        for id in toggles {
            self.publish.toggle(id);
        }
        if let Some((page, n, on)) = whole {
            self.publish.tick_report(page, n, on);
        }
        if let Some(p) = chosen {
            self.publish.preview = Some(p);
        }
        if let Some(p) = self.publish.preview
            && !visible.contains(&p)
        {
            visible.insert(0, p);
        }
        self.publish_sets_sync();
        let ctx = ui.ctx().clone();
        self.publish_thumbs(&ctx, &visible);
    }

    /// Tick exactly the pages of the book the typed range names, read as Print Book reads a range (`400-449`, a report's
    /// sheets by their own numbers); the others are unticked. Nothing changes for an empty range or one naming no page.
    pub fn publish_tick_range(&mut self) {
        let text = self.publish.range.trim().to_string();
        if text.is_empty() {
            return;
        }
        let Some(p) = self.project.clone() else { return };
        let scope = ecad_engine::export::printbook::Scope::Pages(text);
        let Ok(Ok(r)) = p.read(&mut self.cad.session, |p, _| {
            ecad_engine::export::printbook::resolve_with(p.ledger.document(), &scope, p.derived().page_reports(p.ledger.document()))
        }) else {
            return;
        };
        if r.pages.is_empty() {
            return;
        }
        let keep = |l: &Leaf| r.pages.contains(&l.0) && r.prints(l.0, l.1);
        self.publish.excluded = self.publish.book.order.iter().copied().filter(|l| !keep(l)).collect();
        self.publish.excluded_rev += 1;
    }

    /// Tick only the pages changed since the last issued revision, every sheet of each; with none changed the ticks stay.
    pub(crate) fn publish_tick_changed(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let said = match p.read(&mut self.cad.session, |p, _| p.pages_changed_since_issue()) {
            Err(e) => e.to_string(),
            Ok(Err(e)) => e.to_string(),
            Ok(Ok(None)) => tr!("shell.compare.nothing_issued").to_string(),
            Ok(Ok(Some((rev, changed)))) => {
                self.publish_sync();
                let order = &self.publish.book.order;
                let n = order.iter().filter(|l| changed.contains(&l.0)).count();
                if n == 0 {
                    tr!("publish.no_page_changed_since", rev = rev)
                } else {
                    self.publish.excluded = order.iter().copied().filter(|l| !changed.contains(&l.0)).collect();
                    self.publish.excluded_rev += 1;
                    tr!("publish.n_pages_changed_since", n = n as u64, rev = rev)
                }
            }
        };
        self.ribbon.said = Some(said);
    }

    /// Export the ticked pages as DXF into the folder typed in Publish, through the command path
    /// (`exportdxf`), with Print Book's pages and colour.
    ///
    /// # Errors
    /// No project, a folder that cannot be resolved, or the command's refusal.
    pub fn export_dxf_from_publish(&mut self) -> Result<ecad_engine::export::commands::ExportdxfReply, crate::AppError> {
        let Some(d) = self.dialogs.print_book.clone() else { return Err(crate::AppError::refused(tr!("publish.no_project_is_open"))) };
        let p = d.params();
        let folder = self.report_path(&self.publish.dxf_folder)?;
        let params = match self.publish.sets.shown {
            Some(id) => ecad_engine::export::commands::ExportdxfParams { set: Some(id.hex()), folder: Some(folder), ..Default::default() },
            None => ecad_engine::export::commands::ExportdxfParams {
                scope: p.scope,
                set: None,
                folder: Some(folder),
                colour: p.colour,
                version: Some(self.publish.dxf_version),
                explode: Some(self.publish.dxf_explode),
                text_weight: p.text_weight,
            },
        };
        self.call::<ecad_engine::export::commands::Exportdxf>(params).map_err(|e| crate::AppError::refused(e.to_string()))
    }

    /// Whether Export can run now for PDF (`dxf` false) or DXF, and if not, why: it needs a page
    /// ticked and somewhere to write.
    pub(crate) fn publish_can_export(&self, dxf: bool) -> Result<(), Greyed> {
        let Some(d) = &self.dialogs.print_book else { return Err(Greyed::from(tr!("publish.no_project_is_open").to_string())) };
        if d.sheets == 0 {
            return Err(Greyed::from(tr!("publish.no_page_matches").to_string()));
        }
        let nowhere = if dxf { self.publish.dxf_folder.trim().is_empty() } else { d.path.trim().is_empty() };
        if nowhere { Err(Greyed::from(tr!("publish.type_where_to_write").to_string())) } else { Ok(()) }
    }

    /// Export the ticked pages as PDF, or as DXF: the right side's Export button and the ribbon's
    /// PDF and DXF. The right side shows that format and the result.
    pub(crate) fn publish_export(&mut self, dxf: bool) {
        if self.publish.dxf != dxf {
            self.publish.dxf = dxf;
            if let Some(d) = &mut self.dialogs.print_book {
                d.error = None;
            }
        }
        // The shown set is written as it is ticked and switched now.
        self.publish_sets_sync();
        let export = true;
        if export && dxf {
            match self.export_dxf_from_publish() {
                Ok(v) => {
                    // The reply's own words, as the command line and agents see them.
                    let mut note = v.message;
                    if !v.unknown.is_empty() {
                        note.push(' ');
                        note.push_str(&tr!("publish.no_page_is_numbered_numbers", numbers = v.unknown.join(", ")));
                    }
                    for n in &v.notes {
                        note.push(' ');
                        note.push_str(n);
                    }
                    self.publish.note = Some(note);
                    if let Some(d) = &mut self.dialogs.print_book {
                        d.error = None;
                    }
                }
                Err(e) => {
                    self.publish.note = None;
                    if let Some(d) = &mut self.dialogs.print_book {
                        d.error = Some(e.to_string());
                    }
                }
            }
        } else if export {
            self.publish.note = match self.print_from_dialog() {
                Ok(v) => Some(tr!(
                    "publish.wrote_path",
                    path = (v.files.iter().find_map(|f| f.path.as_deref()).unwrap_or(tr!("publish.the_pdf"))).to_string()
                )),
                Err(_) => None,
            };
            self.publish.counted = None;
        }
    }

    /// Publish's right column: PDF or DXF, the paper or the DXF settings, what goes on
    /// every page, the selected page as it will print, and Export PDF or Export DXF.
    pub(crate) fn publish_right(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let s = ecad_widgets::SHELL;
        let line = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line));
        ui.painter().rect_filled(rect, 0.0, c32(s.panel));
        ui.painter().vline(rect.left() + 0.5, rect.y_range(), line);
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), HEAD_H));
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, line);
        let mut dxf = self.publish.dxf;
        // PDF and DXF as tabs: the one shown is underlined in the accent.
        let mut x = head.left() + space::L;
        for (i, words) in ["PDF", "DXF"].into_iter().enumerate() {
            let w = bar::text_width(ui, words, ui_type::BODY_EMPHASIS) + 2.0 * space::M;
            let r = Rect::from_min_max(pos2(x, head.top()), pos2(x + w, head.bottom()));
            x = r.right() + space::XS;
            let on = (i == 1) == dxf;
            let resp = ui.interact(r, egui::Id::unique(("publish.format", i)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, words));
            ecad_widgets::prim::author_id(&resp, &format!("{FORMAT}.{}", words.to_lowercase()));
            let ink = if on { s.text } else { s.text_2 };
            bar::text_at(ui, r.left() + space::M, r.center().y, words, if on { ui_type::BODY_EMPHASIS } else { ui_type::BODY }, c32(ink));
            if on {
                ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, c32(s.accent)));
            }
            if resp.clicked() {
                dxf = i == 1;
            }
        }
        let pending = self
            .project
            .clone()
            .and_then(|p| p.read(&mut self.cad.session, |p, _| ecad_electrical::releases::revisions::pending_rev(p.ledger.document())).ok());
        let preview = self.publish.preview;
        let preview_words = preview
            .and_then(|p| self.publish.book.groups.iter().flat_map(|g| g.pages.iter()).find(|x| x.0 == p))
            .map(|x| tr!("publish.page_number", number = format!("{:0>2}", x.1)));
        // The result line has rows of its own under the count, so a long folder never hides it.
        let status = self.publish.note.is_some() || self.dialogs.print_book.as_ref().is_some_and(|d| d.error.is_some() || d.sheets == 0);
        let foot_h = if status { 84.0 + RESULT_H } else { 84.0 };
        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), pos2(rect.right(), rect.bottom() - foot_h));
        let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - foot_h), rect.max);
        let thumb = preview.and_then(|p| self.publish.thumbs.get(&p)).map(|t| t.texture.id());
        if dxf != self.publish.dxf {
            self.publish.dxf = dxf;
            self.publish.note = None;
            // The other format's error does not belong to this one.
            if let Some(d) = &mut self.dialogs.print_book {
                d.error = None;
            }
        }
        // The Text weight chosen last frame is remembered with the shell.
        if let Some(d) = self.dialogs.print_book.as_ref().filter(|_| self.publish.sets.shown.is_none()) {
            self.shell.state.print_regular_text = d.regular_text;
        }
        let mut folder = std::mem::take(&mut self.publish.dxf_folder);
        let versions = DxfVersion::ALL;
        let version_words: Vec<&str> = versions.iter().map(|v| v.word()).collect();
        let mut version = versions.iter().position(|v| *v == self.publish.dxf_version).unwrap_or(versions.len() - 1);
        let mut explode = self.publish.dxf_explode;
        let can_pick = !self.typed_paths();
        let typed = self.typed_paths();
        let mut choose: Option<crate::shell::pick::PickFor> = None;
        // What every page carries, as the project has it.
        let mut marks = [(&print::CURRENT_CLOUDS, false), (&print::DRAFT, false), (&print::PRINT_DATE, false)];
        let read = self.project.clone().and_then(|p| {
            let flag = |doc: &ecad_model::Document, e| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).flag();
            let of = |doc: &ecad_model::Document| (marks.map(|(e, _)| flag(doc, e)), Language::of(doc).own(doc, &print::DRAFT_TEXT));
            p.read(&mut self.cad.session, |p, _| of(p.ledger.document())).ok()
        });
        let read_only = read.is_none();
        let (flags, words) = read.unwrap_or_default();
        if self.publish.words.0 != words {
            self.publish.words = (words.clone(), words);
        }
        let mut typed_words = std::mem::take(&mut self.publish.words);
        for ((_, now), is) in marks.iter_mut().zip(flags) {
            *now = is;
        }
        // A set shown has a watermark and a print date of its own.
        let set = self.publish.sets.loaded.is_some();
        let mut own = self.publish.sets.marks;
        for (e, now) in marks.iter_mut().filter(|_| set) {
            if let Some(m) = mark_of(&mut own, e) {
                *now = *m;
            }
        }
        let can_edit_set = self.writable();
        let (mut without, mut release) = (self.publish.sets.without.clone(), self.publish.sets.release);
        let mut worded = false;
        let mut switched: Option<(&'static ecad_model::registry::Entry, bool)> = None;
        let Some(d) = &mut self.dialogs.print_book else {
            self.publish.dxf_folder = folder;
            self.publish.words = typed_words;
            crate::shell::in_rect(ui, body.shrink(space::L), "publish.right.empty", |ui| {
                ecad_widgets::prim::read_value(ui, tr!("publish.no_project_is_open"))
            });
            return;
        };
        let kv = |ui: &mut egui::Ui, k: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(PAGES_PILL, Sense::hover());
                ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, k, bar::font(ui, ui_type::SMALL), c32(s.text_2));
                add(ui);
            });
        };
        crate::shell::in_rect(ui, body.shrink2(vec2(space::L, space::M)), "publish.right.body", |ui| {
            egui::ScrollArea::vertical().id_salt("publish.right.scroll").auto_shrink([false, false]).show(ui, |ui| {
                if dxf {
                    egui::CollapsingHeader::new(egui::RichText::new("DXF").strong().color(c32(s.text))).default_open(true).show(ui, |ui| {
                        kv(ui, tr!("cables.list.colour"), &mut |ui| {
                            // As the print: wire and style colours, or everything in ink.
                            let mut i = usize::from(d.mono);
                            let r = ecad_widgets::prim::segmented(ui, &mut i, &[tr!("cables.list.colour"), tr!("publish.black")]);
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("cables.list.colour")));
                            ecad_widgets::prim::author_id(&r, COLOUR);
                            d.mono = i == 1;
                        });
                        kv(ui, tr!("publish.text_weight"), &mut |ui| {
                            // Sheet text as on screen (semi-bold), or the font's regular face: the output only.
                            let mut i = usize::from(d.regular_text);
                            let r = ecad_widgets::prim::segmented(ui, &mut i, &[tr!("publish.semibold"), tr!("publish.regular")]);
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("publish.text_weight")));
                            d.regular_text = i == 1;
                        });
                        kv(ui, tr!("publish.version"), &mut |ui| {
                            ecad_widgets::control::Select::new(&mut version, &version_words, tr!("publish.version")).author_id(DXF_VERSION).show(ui);
                        });
                        let r = ecad_widgets::control::switch_row(ui, &mut explode, tr!("publish.explode_symbols"), true);
                        ecad_widgets::prim::author_id(&r, DXF_EXPLODE);
                        kv(ui, tr!("devices.renumber_dialog.folder"), &mut |ui| {
                            crate::shell::pick::path_field(ui, &mut folder, DXF_FOLDER, DXF_FOLDER_SPEC, None);
                        });
                        kv(ui, "", &mut |ui| {
                            ecad_widgets::prim::read_value(ui, tr!("publish.one_file_per_sheet_named_by"));
                        });
                    });
                } else {
                    egui::CollapsingHeader::new(egui::RichText::new(tr!("publish.paper")).strong().color(c32(s.text))).default_open(true).show(
                        ui,
                        |ui| {
                            kv(ui, tr!("cables.list.size"), &mut |ui| {
                                ui.label(egui::RichText::new(tr!("inspector.layout_tab.as_drawn")).color(c32(s.text_2)));
                            });
                            kv(ui, tr!("publish.scale"), &mut |ui| {
                                ui.label(egui::RichText::new("1 : 1").color(c32(s.text_2)));
                            });
                            kv(ui, tr!("cables.list.colour"), &mut |ui| {
                                // Print Book's two: as on screen, or black on white.
                                let mut i = usize::from(d.mono);
                                let r = ecad_widgets::prim::segmented(ui, &mut i, &[tr!("cables.list.colour"), tr!("publish.black")]);
                                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("cables.list.colour")));
                                ecad_widgets::prim::author_id(&r, COLOUR);
                                d.mono = i == 1;
                            });
                            kv(ui, tr!("publish.line_weights"), &mut |ui| {
                                ecad_widgets::control::Toggle::new(&mut d.lineweights, tr!("publish.line_weights")).author_id(LINEWEIGHTS).show(ui);
                            });
                            kv(ui, tr!("publish.text_weight"), &mut |ui| {
                                // Sheet text as on screen (semi-bold), or the font's regular face: the output only.
                                let mut i = usize::from(d.regular_text);
                                let r = ecad_widgets::prim::segmented(ui, &mut i, &[tr!("publish.semibold"), tr!("publish.regular")]);
                                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("publish.text_weight")));
                                d.regular_text = i == 1;
                            });
                        },
                    );
                }
                ui.add_space(space::S);
                egui::CollapsingHeader::new(egui::RichText::new(tr!("publish.on_every_page")).strong().color(c32(s.text))).default_open(true).show(
                    ui,
                    |ui| {
                        kv(ui, tr!("publish.revision"), &mut |ui| {
                            let words = pending
                                .as_ref()
                                .map_or_else(|| tr!("publish.none_pending").to_string(), |r| tr!("publish.r_pending", r = r.to_string()));
                            ui.label(egui::RichText::new(words).color(c32(s.text_2)));
                        });
                        let words = [tr!("publish.current_clouds"), tr!("publish.watermark"), tr!("publish.print_date")];
                        for ((entry, now), words) in marks.iter_mut().zip(words) {
                            let r = ecad_widgets::control::switch_row(ui, now, words, !read_only);
                            ecad_widgets::prim::author_id(&r, &format!("publish.{}", entry.key));
                            if r.changed() {
                                match mark_of(&mut own, entry).filter(|_| set) {
                                    Some(m) => *m = *now,
                                    None => switched = Some((entry, *now)),
                                }
                            }
                            if entry.key == print::DRAFT.key && *now {
                                let words = &mut typed_words.1;
                                let field = TextEntry::new(words, tr!("settings.defaults.draft_text")).author_id(WATERMARK_TEXT).read_only(read_only);
                                worded = field.show(ui).lost_focus();
                            }
                        }
                        kv(ui, tr!("commands.tools.numbering"), &mut |ui| {
                            ui.label(egui::RichText::new(tr!("publish.book")).color(c32(s.text_2)));
                        });
                    },
                );
                if set {
                    ui.add_space(space::S);
                    egui::CollapsingHeader::new(egui::RichText::new(tr!("publish.this_set")).strong().color(c32(s.text))).default_open(true).show(
                        ui,
                        |ui| {
                            let r = ecad_widgets::control::switch_row(ui, &mut release, tr!("publish.in_a_release"), can_edit_set);
                            ecad_widgets::prim::author_id(&r, SET_RELEASE);
                            let words = [
                                tr!("registry.label.wire_labels"),
                                tr!("devices.structure.location_boxes"),
                                tr!("publish.link_lines"),
                                tr!("publish.panel_labels"),
                            ];
                            for ((layer, id), words) in LAYERS.into_iter().zip(words) {
                                let mut drawn = !without.contains(&layer);
                                let r = ecad_widgets::control::switch_row(ui, &mut drawn, words, can_edit_set);
                                ecad_widgets::prim::author_id(&r, id);
                                if drawn {
                                    without.remove(&layer);
                                } else {
                                    without.insert(layer);
                                }
                            }
                        },
                    );
                }
                if !dxf {
                    ui.add_space(space::S);
                    egui::CollapsingHeader::new(egui::RichText::new(tr!("developer.debugger.file")).strong().color(c32(s.text)))
                        .default_open(true)
                        .show(ui, |ui| {
                            // The one path, shown as its folder and its name; either typed puts it together again.
                            let at = d.path.rfind(['/', '\\']).map_or(0, |i| i + 1);
                            let (mut dir, mut name) =
                                (d.path.get(..at).unwrap_or_default().to_string(), d.path.get(at..).unwrap_or_default().to_string());
                            kv(ui, tr!("devices.renumber_dialog.folder"), &mut |ui| {
                                TextEntry::new(&mut dir, tr!("devices.renumber_dialog.folder")).author_id(PATH).read_only(!typed).show(ui);
                            });
                            kv(ui, "", &mut |ui| {
                                if crate::shell::pick::choose_button(ui, can_pick) {
                                    choose = Some(crate::shell::pick::PickFor::PdfFile);
                                }
                            });
                            kv(ui, tr!("history.panel.name"), &mut |ui| {
                                TextEntry::new(&mut name, tr!("history.panel.name")).author_id(FILE_NAME).read_only(!typed).show(ui);
                            });
                            if !dir.is_empty() && !dir.ends_with(['/', '\\']) {
                                dir.push(std::path::MAIN_SEPARATOR);
                            }
                            let joined = format!("{dir}{name}");
                            if joined != d.path {
                                d.path = joined;
                            }
                        });
                }
                ui.add_space(space::S);
                let title =
                    tr!("publish.as_it_will_print_w", w = (preview_words.as_ref().map_or_else(String::new, |w| format!(" · {w}"))).to_string());
                egui::CollapsingHeader::new(egui::RichText::new(&title).strong().color(c32(s.text)))
                    .id_salt("publish.as_printed")
                    .default_open(true)
                    .show(ui, |ui| {
                        let w = ui.available_width();
                        let (r, resp) = ui.allocate_exact_size(vec2(w, w * THUMB_H / THUMB_W), Sense::hover());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &title));
                        ecad_widgets::prim::author_id(&resp, PREVIEW);
                        match thumb {
                            Some(t) => {
                                ui.painter().image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ecad_widgets::style::NO_TINT);
                            }
                            None => {
                                ui.painter().rect_filled(r, 0.0, c32(ecad_model::palette::sheet::PAPER.sheet));
                            }
                        }
                        ui.label(egui::RichText::new(tr!("publish.click_any_page_in_the_grid")).small().color(c32(s.text_3)));
                    });
                for n in &d.notes {
                    let l = ui.label(egui::RichText::new(n).small().color(c32(s.warning)));
                    ecad_widgets::prim::author_id(&l, "ecad.printbook.note");
                }
                if d.flagged > 0 {
                    let n = if d.flagged == 1 {
                        tr!("publish.n1_value").to_string()
                    } else {
                        tr!("publish.flagged_values", flagged = d.flagged.to_string())
                    };
                    ui.label(egui::RichText::new(tr!("publish.n_marked_on_generated_pages", n = n.to_string())).small().color(c32(s.text_3)));
                }
            });
        });
        let (mut export, mut print) = (false, false);
        let note = self.publish.note.clone();
        crate::shell::in_rect(ui, foot.shrink2(vec2(space::L, space::M)), "publish.right.foot", |ui| {
            let n = d.sheets;
            let count = if dxf { tr!("publish.n_file", n = n as u64) } else { tr!("publish.n_sheet", n = n as u64) };
            ui.label(egui::RichText::new(count).small().color(c32(s.text_2)));
            // The result, the error or the warning: its own rows, wrapped, never beside the count.
            let result = if let Some(e) = &d.error {
                Some((e.clone(), s.error))
            } else if n == 0 {
                Some((tr!("publish.no_page_matches").to_string(), s.warning))
            } else {
                note.clone().map(|t| (t, s.ok))
            };
            if let Some((text, colour)) = result {
                ui.add(egui::Label::new(egui::RichText::new(text).small().color(c32(colour))).wrap());
            }
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                let can = d.sheets > 0 && !if dxf { folder.trim().is_empty() } else { d.path.trim().is_empty() };
                let pr = ui.add_enabled(d.sheets > 0, ecad_widgets::prim::Button::new(tr!("publish.print")));
                ecad_widgets::prim::author_id(&pr, PRINT);
                print = pr.clicked();
                let w = ui.available_width();
                let label = if dxf { tr!("publish.export_dxf") } else { tr!("publish.export_pdf") };
                let b = ui.add_enabled(can, ecad_widgets::prim::Button::new(label).kind(ecad_widgets::prim::Kind::Primary));
                let _ = w;
                ecad_widgets::prim::author_id(&b, EXPORT);
                export = b.clicked();
            });
        });
        self.publish.dxf_folder = folder;
        self.publish.dxf_explode = explode;
        if let Some(v) = versions.get(version) {
            self.publish.dxf_version = *v;
        }
        (self.publish.sets.without, self.publish.sets.release) = (without, release);
        self.publish.sets.marks = own;
        self.publish_sets_sync();
        let text = typed_words.1.trim().to_string();
        let changed = worded && text != typed_words.0;
        // Typed words that change nothing, or are refused, give way to the project's.
        self.publish.words = if worded { <(String, String)>::default() } else { typed_words };
        if let Some(w) = choose {
            self.choose_file(w);
        }
        // Emptied, the watermark has ECAD's own word again.
        let set_to = match switched {
            Some((entry, on)) => Some((entry, Some(ecad_model::naming::words::flag_word(on)))),
            None => changed.then_some((&print::DRAFT_TEXT, Some(text.as_str()).filter(|t| !t.is_empty()))),
        };
        if let Some((entry, value)) = set_to {
            let call = default_cmds::call(entry.key, ecad_model::registry::Level::Project, Target::Project, value);
            if let Err(e) = self.call::<default_cmds::Setdefault>(call)
                && let Some(d) = &mut self.dialogs.print_book
            {
                d.error = Some(e.to_string());
            }
        }
        if export {
            self.publish_export(dxf);
        }
        if print {
            self.open_print(to_printer::What::Ticked);
        }
    }
}

/// The mark of `marks` that `entry` is for a project, if it is one an output set has too.
fn mark_of<'a>(marks: &'a mut print::Marks, entry: &ecad_model::registry::Entry) -> Option<&'a mut bool> {
    match entry.key {
        k if k == print::DRAFT.key => Some(&mut marks.watermark),
        k if k == print::PRINT_DATE.key => Some(&mut marks.print_date),
        _ => None,
    }
}
