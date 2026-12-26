//! Library ▸ Images: the pictures the project keeps, as one table, and the picked one larger at the right.
//!
//! **Update map:** the rows are read again when the project's change count moves. A picture's bytes are read once,
//! when its row is first shown, and made into its previews on the background pool; a picture that cannot be read is
//! said in its row and in Checks.

use std::collections::BTreeMap;

use ecad_canvas::pictures::{self, Pixels};
use ecad_electrical::checks::images::Lost;
use ecad_electrical::images::commands::{Removeimage, RemoveimageParams, Renameimage, RenameimageParams};
use ecad_engine::background::{At, Jobs};
use ecad_engine::images::commands::{Addimage, AddimageParams, Cleanupimages, CleanupimagesParams, Replaceimage, ReplaceimageParams, size_words};
use ecad_model::objects::image::{AssetHash, ImageMedia};
use ecad_model::{DeviceId, Document, ImageId, PageId, ProjectId, Pt, StyleRef};
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Picture, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, vec2};

use crate::shell::app::App;
use crate::shell::pick::PickFor;
use crate::shell::ribbon::Greyed;
use crate::workspace::panels::Stack;

const PICTURE: ColumnId = ColumnId(0);
const NAME: ColumnId = ColumnId(1);
const PIXELS: ColumnId = ColumnId(2);
const SIZE: ColumnId = ColumnId(3);
const USED: ColumnId = ColumnId(4);
const STATE: ColumnId = ColumnId(5);

/// The longest side of a picture beside its row and in Properties, in pixels: twice the points they are drawn at.
const SMALL_PX: u32 = 64;
const LARGE_PX: u32 = 640;
/// The most height a picture takes in Properties.
const LARGE_H: f32 = 240.0;

/// The path entry shown where paths are typed.
pub const PATH: &str = "ecad.library.images.path";
/// The Keep original box, and the line saying what was done.
pub const KEEP: &str = "ecad.library.images.keep";
pub const RESULT: &str = "ecad.library.images.result";

/// Where an image is used.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Use {
    Page {
        page: PageId,
        number: String,
        at: Pt,
    },
    Device {
        device: DeviceId,
        tag: String,
    },
    /// The project's logo.
    Logo,
    /// A logo in this title block.
    TitleBlock {
        frame: StyleRef,
        name: String,
    },
}

impl Use {
    fn words(&self) -> String {
        match self {
            Use::Page { number, .. } => tr!("publish.page_number", number = number.clone()).to_string(),
            Use::Device { tag, .. } => tag.clone(),
            Use::Logo => tr!("library.images.project_logo").to_string(),
            Use::TitleBlock { name, .. } => tr!("library.images.title_block_name", name = name.clone()).to_string(),
        }
    }
}

/// One image.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    id: ImageId,
    pub(crate) name: String,
    hash: AssetHash,
    media: ImageMedia,
    px: [u32; 2],
    bytes: u64,
    before: Option<ecad_model::objects::image::Before>,
    pub(crate) used: Vec<Use>,
}

fn used_words(used: &[Use]) -> String {
    used.iter().map(Use::words).collect::<Vec<_>>().join(", ")
}

fn px_words(px: [u32; 2]) -> String {
    format!("{} \u{d7} {}", px[0], px[1])
}

fn media_words(media: ImageMedia) -> &'static str {
    match media {
        ImageMedia::Png => "PNG",
        ImageMedia::Jpeg => "JPEG",
    }
}

/// A picture's previews, or why it has none.
#[derive(Clone)]
enum Preview {
    Making,
    Shown { small: egui::TextureHandle, large: egui::TextureHandle },
    Lost(Lost),
}

/// An image shown in a panel.
pub(crate) struct ImagePreview {
    pub(crate) image: ImageId,
    pub(crate) name: String,
    /// `None` while it is read, and when it is lost.
    pub(crate) picture: Option<Picture>,
    pub(crate) lost: Option<&'static str>,
}

/// The rows, and the previews made so far.
#[derive(Default)]
pub(crate) struct Images {
    cols: Vec<Column>,
    keys: Vec<ImageId>,
    pub(crate) rows: BTreeMap<ImageId, Row>,
    previews: BTreeMap<AssetHash, Preview>,
}

impl Images {
    fn picture(&self, hash: &AssetHash, large: bool) -> Option<Picture> {
        match self.previews.get(hash)? {
            Preview::Shown { small, large: big } => {
                let t = if large { big } else { small };
                Some(Picture { texture: t.id(), size: t.size() })
            }
            Preview::Making | Preview::Lost(_) => None,
        }
    }

    fn lost(&self, hash: &AssetHash) -> Option<&'static str> {
        match self.previews.get(hash)? {
            Preview::Lost(Lost::Missing) => Some(tr!("library.images.missing")),
            Preview::Lost(Lost::Damaged) => Some(tr!("library.images.damaged")),
            Preview::Making | Preview::Shown { .. } => None,
        }
    }
}

impl TableSource for Images {
    type Key = ImageId;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[ImageId] {
        &self.keys
    }
    fn cell(&self, k: ImageId, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&k) else { return Cell::Empty };
        match col {
            PICTURE => self.picture(&r.hash, false).map_or(Cell::Empty, Cell::Picture),
            NAME => Cell::Input(r.name.clone()),
            PIXELS => Cell::Quantity { value: f64::from(r.px[0]) * f64::from(r.px[1]), text: px_words(r.px) },
            SIZE => Cell::Quantity { value: r.bytes as f64, text: size_words(r.bytes) },
            USED if r.used.is_empty() => Cell::Badge(tr!("library.images.not_used").into(), Tone::Neutral),
            USED => Cell::go(used_words(&r.used)),
            STATE => self.lost(&r.hash).map_or(Cell::Empty, |w| Cell::Badge(w.into(), Tone::Warning)),
            _ => Cell::Empty,
        }
    }
}

type Made = (AssetHash, Option<(Pixels, Pixels)>);

/// The line under the list: what the last command did, or why it did nothing.
struct Said {
    went: bool,
    words: String,
}

impl Said {
    fn of<E: std::fmt::Display>(done: Result<String, E>) -> Self {
        match done {
            Ok(words) => Said { went: true, words },
            Err(e) => Said { went: false, words: e.to_string() },
        }
    }
}

/// Library ▸ Images' state.
pub struct ImagesView {
    pub(crate) source: Images,
    pub table: Table<ImageId>,
    stack: Stack,
    /// The project and the change its rows were read at.
    seen: Option<(ProjectId, u64)>,
    jobs: Jobs<Made>,
    /// The path typed where no picker is shown.
    path: String,
    /// Keep the next picture as its file is.
    keep: bool,
    /// What the last command did, or why it did nothing.
    said: Option<Said>,
}

impl std::fmt::Debug for ImagesView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImagesView").field("rows", &self.source.rows).finish_non_exhaustive()
    }
}

fn columns() -> Vec<Column> {
    vec![
        Column::read(PICTURE.0, tr!("library.images.picture"), Width::Initial(70.0)).unsorted(),
        Column::set(NAME.0, tr!("library.images.name"), Width::Initial(300.0)),
        Column::read(PIXELS.0, tr!("library.images.pixels"), Width::Initial(130.0)),
        Column::read(SIZE.0, tr!("library.images.in_the_file"), Width::Initial(110.0)),
        Column::read(STATE.0, tr!("library.images.state"), Width::Initial(110.0)),
        Column::read(USED.0, tr!("settings.style_catalogues.used_by"), Width::Remainder),
    ]
}

impl Default for ImagesView {
    fn default() -> Self {
        let mut table = Table::new("ecad.library.images", "images");
        table.toolbar = false;
        table.empty = tr!("library.images.none_yet");
        Self {
            source: Images { cols: columns(), ..Images::default() },
            table,
            stack: Stack::new(1),
            seen: None,
            jobs: Jobs::default(),
            path: String::new(),
            keep: false,
            said: None,
        }
    }
}

impl ImagesView {
    fn picked(&self) -> Option<&Row> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.source.rows.get(&k)
    }

    /// Whether the previews of every image are made (tests wait for it).
    pub fn is_ready(&self) -> bool {
        self.source.rows.values().all(|r| self.source.previews.get(&r.hash).is_some_and(|p| !matches!(p, Preview::Making)))
    }

    fn read(&mut self, doc: &Document) {
        let mut rows: Vec<Row> = doc
            .images()
            .iter()
            .map(|(id, i)| {
                let pages = ecad_electrical::images::placed(doc, *id).into_iter().filter_map(|p| doc.placed_images().get(&p));
                let mut used: Vec<Use> = Vec::new();
                for p in pages {
                    if !used.iter().any(|u| matches!(u, Use::Page { page, .. } if *page == p.page)) {
                        used.push(Use::Page { page: p.page, number: ecad_model::document::book::page_number(doc, p.page).to_string(), at: p.at });
                    }
                }
                let devices = ecad_electrical::images::devices_with(doc, *id);
                used.extend(devices.into_iter().map(|d| Use::Device { device: d, tag: ecad_electrical::devices::tags::tag_words(doc, d) }));
                if doc.settings().logo == Some(*id) {
                    used.push(Use::Logo);
                }
                let blocks = ecad_electrical::images::title_blocks_with(doc, *id);
                used.extend(blocks.into_iter().map(|(frame, name)| Use::TitleBlock { frame, name }));
                Row { id: *id, name: i.name.to_string(), hash: i.hash, media: i.media, px: i.px, bytes: i.bytes, before: i.before, used }
            })
            .collect();
        rows.sort_by(|a, b| ecad_widgets::table::natural_cmp(&a.name, &b.name));
        self.source.cols = columns();
        self.source.keys = rows.iter().map(|r| r.id).collect();
        self.source.previews.retain(|h, p| rows.iter().any(|r| r.hash == *h) && !matches!(p, Preview::Lost(_)));
        self.source.rows = rows.into_iter().map(|r| (r.id, r)).collect();
    }

    /// `3 images, 1 not used, 1.2 MB`: the rows in a few words; a picture two images share counts once.
    fn summary(&self) -> String {
        let rows = &self.source.rows;
        let sizes: BTreeMap<AssetHash, u64> = rows.values().map(|r| (r.hash, r.bytes)).collect();
        let unused = rows.values().filter(|r| r.used.is_empty()).count();
        let mut parts = vec![tr!("library.images.n_images", n = rows.len() as u64).to_string()];
        if unused > 0 {
            parts.push(format!("{unused} {}", tr!("library.images.not_used")));
        }
        if !sizes.is_empty() {
            parts.push(size_words(sizes.values().sum()));
        }
        parts.join(" \u{b7} ")
    }
}

/// `picture` in `rect`, whole, its shape kept, on the sheet's colour so that a see-through one is seen as printed.
pub(crate) fn large_picture(ui: &mut egui::Ui, picture: &Picture, name: &str, most: f32) {
    let w = ui.available_width();
    let [pw, ph] = picture.size.map(|v| v.max(1) as f32);
    let k = (w / pw).min(most / ph).min(1.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, ph * k), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
    ecad_widgets::table::paint_picture(ui, rect, picture);
}

impl App {
    /// Read the rows again when the project changed, and get on with the previews.
    ///
    /// `wanted`: the pictures to preview; every image's without it.
    fn images_sync(&mut self, ctx: &egui::Context, wanted: Option<&[AssetHash]>) {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            self.shell.lib_images.seen = None;
            self.shell.lib_images.source.rows.clear();
            self.shell.lib_images.source.keys.clear();
            return;
        };
        let Ok((project, count)) = p.read(&mut self.cad.session, |p, _| (p.at().project, p.change_count())) else { return };
        let v = &mut self.shell.lib_images;
        if v.seen != Some((project, count)) {
            if v.seen.is_none_or(|(was, _)| was != project) {
                (v.source.previews, v.said, v.keep) = (BTreeMap::new(), None, false);
            }
            let _ = p.read(&mut self.cad.session, |p, _| v.read(p.ledger.document()));
            v.table.update(&v.source, Changed::All);
            v.seen = Some((project, count));
        }
        // A preview is of the bytes its hash names, so no later change makes it stale.
        let at = At { project, head: 0 };
        for (hash, made) in v.jobs.take(at).into_iter().flatten() {
            let shown = match made {
                Some((small, large)) => {
                    let texture = |p: Pixels, size: &str| {
                        let image = egui::ColorImage::from_rgba_unmultiplied(p.px.map(|v| v as usize), &p.rgba);
                        ctx.load_texture(format!("library.images.{size}.{}", hash.hex()), image, egui::TextureOptions::LINEAR)
                    };
                    Preview::Shown { small: texture(small, "small"), large: texture(large, "large") }
                }
                None => Preview::Lost(Lost::Damaged),
            };
            v.source.previews.insert(hash, shown);
        }
        // One picture's bytes a frame, so a long list never holds the window up.
        let all = || v.source.keys.iter().filter_map(|k| v.source.rows.get(k)).map(|r| r.hash);
        let next = wanted.map_or_else(|| all().collect::<Vec<_>>(), <[_]>::to_vec).into_iter().find(|h| !v.source.previews.contains_key(h));
        if let Some(hash) = next
            && let Ok(read) = p.picture(&mut self.cad.session, &hash)
        {
            let state = match read {
                Ok(bytes) => {
                    v.jobs.spawn(at, move || (hash, pictures::read(&bytes, LARGE_PX).map(|large| (large.at_most(SMALL_PX), large))));
                    Preview::Making
                }
                Err(lost) => Preview::Lost(lost),
            };
            v.source.previews.insert(hash, state);
        }
        let waits = match wanted {
            Some(w) => w.iter().any(|h| !matches!(v.source.previews.get(h), Some(Preview::Shown { .. } | Preview::Lost(_)))),
            None => !v.is_ready(),
        };
        if waits {
            ctx.request_repaint();
        }
    }

    /// Image `image` at the pointer on a page: the next click puts it down.
    pub(crate) fn place_image(&mut self, image: ImageId) {
        use crate::shell::Workspace;
        if self.page_type() == crate::commands::ribbon::PageType::Report {
            self.go_to_a_drawing_page();
        }
        self.set_workspace(Workspace::Draw);
        let started = self.start_command("placeimage");
        if started.is_ok()
            && let Err(e) = self.cad.session.input(ecad_canvas::Input::Text(image.hex()))
        {
            self.cad.session.cancel();
            self.cad.session.echo(e.to_string());
        }
        self.after_logic();
    }

    /// Library \u{25b8} Images with `image` picked.
    pub(crate) fn show_in_library(&mut self, image: ImageId) {
        self.set_workspace(crate::shell::Workspace::Library);
        self.shell.state.set_tab(crate::shell::Tab::Images);
        self.shell.lib_images.table.selection.set([image]);
        self.open_inspector(crate::shell::RightTab::Device);
    }

    /// The pictures of images `of`, each with its image, name and, when it is lost, why; read when they are first shown.
    pub(crate) fn image_previews(&mut self, ctx: &egui::Context, of: &[ImageId]) -> Vec<ImagePreview> {
        let found = self.read_doc(|d| of.iter().filter_map(|i| d.images().get(i).map(|x| (*i, x.name.to_string(), x.hash))).collect::<Vec<_>>());
        let found = found.unwrap_or_default();
        self.images_sync(ctx, Some(&found.iter().map(|(_, _, h)| *h).collect::<Vec<_>>()));
        let source = &self.shell.lib_images.source;
        found.into_iter().map(|(image, name, h)| ImagePreview { image, name, picture: source.picture(&h, true), lost: source.lost(&h) }).collect()
    }

    /// Library ▸ Images: what is added and how, and the table.
    pub(crate) fn library_images_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        let s = ecad_widgets::SHELL;
        crate::shell::fill(ui, main, s.backdrop);
        self.images_sync(ui.ctx(), None);
        let writable = self.project_open() && self.writable();
        let typed = crate::shell::pick::typed(ui.ctx());
        let mut events = Vec::new();
        crate::shell::in_rect(ui, main, "ecad.library.images.view", |ui| {
            let v = &mut self.shell.lib_images;
            let inside = Stack::inside(ui);
            let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
            Stack::frame().show(ui, |ui| {
                ui.set_width(inside);
                ui.set_min_height(room);
                let summary = v.summary();
                if !v.stack.head(ui, 0, tr!("library.images.images_in_this_project"), "", &summary) {
                    return;
                }
                let line = |ui: &mut egui::Ui, words: &str, ink| {
                    let font = crate::shell::bar::font(ui, ui_type::SMALL);
                    ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(ecad_widgets::color(ink))).wrap())
                };
                ui.add_enabled_ui(writable, |ui| {
                    if typed {
                        ecad_widgets::control::TextEntry::new(&mut v.path, tr!("library.images.picture_file"))
                            .author_id(PATH)
                            .placeholder(tr!("library.images.picture_file"))
                            .width(inside)
                            .show(ui);
                        ui.add_space(space::S);
                    }
                    let r = ecad_widgets::prim::Checkbox::new(&mut v.keep, tr!("library.images.keep_original")).show(ui);
                    ecad_widgets::prim::author_id(&r, KEEP);
                });
                line(ui, if v.keep { tr!("library.images.kept_as_it_is") } else { tr!("library.images.made_smaller") }, s.text_2);
                if let Some(said) = &v.said {
                    let (words, ink) = (said.words.as_str(), if said.went { s.ok } else { s.error });
                    ecad_widgets::live::announce_new(ui.ctx(), RESULT, words);
                    let r = line(ui, words, ink);
                    ecad_widgets::prim::author_id(&r, RESULT);
                }
                ui.add_space(space::M);
                let h = ui.available_height().max(4.0 * ecad_widgets::tokens::size::ROW_TABLE);
                ui.allocate_ui(vec2(inside, h), |ui| {
                    ui.set_min_height(h);
                    events = v.table.show(ui, &v.source);
                });
            });
        });
        for e in events {
            match e {
                TableEvent::Commit { key, col: NAME, value } => self.image_rename(key, value),
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => self.image_go(key, 0),
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Selected(_) if self.device_card_on() => self.open_inspector(crate::shell::RightTab::Device),
                TableEvent::Selected(_) | TableEvent::Commit { .. } | TableEvent::Button { .. } => {}
            }
        }
    }

    fn image_rename(&mut self, image: ImageId, name: String) {
        if let Err(e) = self.call::<Renameimage>(RenameimageParams { image, name }) {
            self.shell.lib_images.table.refuse(image, NAME, e.to_string());
        }
    }

    /// Show place `n` of the image: its page, or the device's symbol.
    fn image_go(&mut self, image: ImageId, n: usize) {
        let Some(to) = self.shell.lib_images.source.rows.get(&image).and_then(|r| r.used.get(n)).cloned() else { return };
        match &to {
            Use::Logo => return self.open_settings(crate::settings::Section::Project),
            Use::TitleBlock { frame, .. } => {
                self.open_title_blocks(None);
                self.tb_refresh();
                return self.tb_open(&frame.text());
            }
            Use::Page { .. } | Use::Device { .. } => self.set_workspace(crate::shell::Workspace::Draw),
        }
        let went = match to {
            Use::Logo | Use::TitleBlock { .. } => return,
            Use::Page { page, at, .. } => self.show_page(page).map(|()| self.goto_place(page, at)),
            Use::Device { device, .. } => {
                // Its main symbol; a device drawn on a panel only, there.
                let symbol = self.read_doc(|d| {
                    let drawn = || d.representations_of(ecad_model::Subject::Device(device)).next().map(|(id, _)| id);
                    ecad_electrical::symbols::reps::goto(d, device, None).or_else(drawn)
                });
                self.goto_symbols(symbol.flatten().as_slice())
            }
        };
        if let Err(e) = went {
            self.cad.session.echo(e.to_string());
        }
    }

    /// The picture file a person chose: added, or put in place of image `replace`.
    pub(crate) fn image_file(&mut self, replace: Option<ImageId>, path: String) {
        let keep_original = self.shell.lib_images.keep.then_some(true);
        let made = match replace {
            None => self.call::<Addimage>(AddimageParams { path: Some(path), keep_original, ..AddimageParams::default() }).map(|r| {
                let size = size_words(r.kept.bytes);
                let words = match r.before {
                    Some(b) if b.bytes > r.kept.bytes => {
                        tr!("library.images.added_smaller", name = r.name.clone(), size = size, before = size_words(b.bytes)).to_string()
                    }
                    _ => tr!("library.images.added", name = r.name.clone(), size = size).to_string(),
                };
                (r.image, words)
            }),
            Some(image) => self.call::<Replaceimage>(ReplaceimageParams { image, path: Some(path), data: None, keep_original }).map(|r| {
                let words = if r.changed {
                    tr!("library.images.replaced", name = r.name.clone(), size = size_words(r.kept.bytes)).to_string()
                } else {
                    tr!("library.images.same_picture", name = r.name.clone()).to_string()
                };
                (r.image, words)
            }),
        };
        let v = &mut self.shell.lib_images;
        // The choice is for one picture: the next is made smaller again.
        v.keep = false;
        v.said = Some(Said::of(made.map(|(image, words)| {
            v.path.clear();
            v.table.selection.set([image]);
            words
        })));
    }

    /// Whether an Images ribbon button can run now, and why not.
    pub(crate) fn images_run_enabled(&mut self, run: crate::commands::ribbon::ImagesRun) -> Result<(), Greyed> {
        use crate::commands::ribbon::ImagesRun;
        let picked = self.shell.lib_images.picked();
        match run {
            _ if !self.project_open() => Err(Greyed::from(tr!("shell.ribbon.open_a_project").to_string())),
            ImagesRun::GoTo if picked.is_some_and(|r| r.used.is_empty()) => Err(Greyed::from(tr!("library.images.used_nowhere").to_string())),
            ImagesRun::Place | ImagesRun::GoTo | ImagesRun::Replace | ImagesRun::Remove if picked.is_none() => {
                Err(Greyed::from(tr!("library.images.pick_an_image_first").to_string()))
            }
            ImagesRun::GoTo => Ok(()),
            _ if !self.writable() => Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string())),
            ImagesRun::Add | ImagesRun::Replace if self.typed_paths() && self.shell.lib_images.path.trim().is_empty() => {
                Err(Greyed::from(tr!("library.images.type_the_file_first").to_string()))
            }
            ImagesRun::Add | ImagesRun::Place | ImagesRun::Replace | ImagesRun::Remove | ImagesRun::CleanUp => Ok(()),
        }
    }

    /// Run an Images ribbon button.
    pub(crate) fn images_run(&mut self, run: crate::commands::ribbon::ImagesRun) {
        use crate::commands::ribbon::ImagesRun;
        let picked = self.shell.lib_images.picked().cloned();
        match run {
            ImagesRun::Add | ImagesRun::Replace => {
                let replace = picked.filter(|_| run == ImagesRun::Replace).map(|r| r.id);
                if self.typed_paths() {
                    let path = self.shell.lib_images.path.trim().to_string();
                    self.image_file(replace, path);
                } else {
                    self.choose_file(PickFor::Image(replace));
                }
            }
            ImagesRun::Place => {
                if let Some(r) = picked {
                    self.place_image(r.id);
                }
            }
            ImagesRun::GoTo => {
                if let Some(r) = picked {
                    self.image_go(r.id, 0);
                }
            }
            ImagesRun::Remove => {
                let Some(r) = picked else { return };
                let done = self.call::<Removeimage>(RemoveimageParams { image: r.id }).map(|_| {
                    if r.used.is_empty() {
                        tr!("library.images.removed", name = r.name.clone()).to_string()
                    } else {
                        tr!("library.images.removed_from", name = r.name.clone(), used = used_words(&r.used)).to_string()
                    }
                });
                self.shell.lib_images.said = Some(Said::of(done));
            }
            ImagesRun::CleanUp => {
                let done = self.call::<Cleanupimages>(CleanupimagesParams {}).map(|r| {
                    if r.removed == 0 {
                        tr!("library.images.nothing_to_clean_up").to_string()
                    } else {
                        tr!("library.images.cleaned_up", n = r.removed.to_string(), size = size_words(r.freed)).to_string()
                    }
                });
                self.shell.lib_images.said = Some(Said::of(done));
            }
        }
    }

    /// Library ▸ Images' Properties: the picked image larger, what is kept of it, and where it is used.
    pub(crate) fn library_images_right(&mut self, ui: &mut egui::Ui) {
        use crate::workspace::detail::{kind_line, prop_row, read, section_head};
        let s = ecad_widgets::SHELL;
        let Some(r) = self.shell.lib_images.picked().cloned() else {
            ui.add_space(space::L);
            ui.label(egui::RichText::new(crate::text::label(crate::workspace::detail::NOTHING)).small().color(ecad_widgets::color(s.text_3)));
            return;
        };
        ui.label(egui::RichText::new(&r.name).font(crate::shell::bar::font(ui, ui_type::TITLE)).color(ecad_widgets::color(s.text)));
        ui.label(
            egui::RichText::new(kind_line(tr!("library.images.image"), &[media_words(r.media), &px_words(r.px)]))
                .font(crate::shell::bar::font(ui, ui_type::SMALL))
                .color(ecad_widgets::color(s.text_2)),
        );
        ui.add_space(space::M);
        let source = &self.shell.lib_images.source;
        if let Some(p) = source.picture(&r.hash, true) {
            large_picture(ui, &p, &r.name, LARGE_H);
        } else if let Some(lost) = source.lost(&r.hash) {
            ui.label(egui::RichText::new(lost).color(ecad_widgets::color(s.warning)));
        }
        ui.add_space(space::M);
        if section_head(ui, egui::Id::unique("library.images.kept"), tr!("library.images.in_the_file"), "") {
            prop_row(ui, &read(tr!("library.images.size"), size_words(r.bytes)));
            prop_row(ui, &read(tr!("library.images.pixels"), px_words(r.px)));
            if let Some(b) = r.before {
                let was = format!("{} \u{b7} {} \u{b7} {}", media_words(b.media), px_words(b.px), size_words(b.bytes));
                prop_row(ui, &read(tr!("library.images.original"), was));
            }
        }
        ui.add_space(space::S);
        let count = r.used.len().to_string();
        let mut go = None;
        if section_head(ui, egui::Id::unique("library.images.used"), tr!("settings.style_catalogues.used_by"), &count) {
            for (n, u) in r.used.iter().enumerate() {
                if ecad_widgets::prim::read_value(ui, &u.words()).clicked() {
                    go = Some(n);
                }
            }
            if r.used.is_empty() {
                ui.label(egui::RichText::new(tr!("library.images.used_nowhere")).color(ecad_widgets::color(s.text_2)));
            }
        }
        if let Some(n) = go {
            self.image_go(r.id, n);
        }
    }
}
