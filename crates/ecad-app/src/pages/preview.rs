//! The read-only **preview** window: another page of the project,
//! drawn from the model, floating over the drawing area, for checking the other end of a cable
//! reference without leaving the active page.
//!
//! It is drawn when it opens and again only on a resize, a zoom or pan inside it, or a change that
//! could touch its page (the project's change log, [`ecad_engine::Project::changes_since`]); it
//! is never redrawn per frame. A page drawn from the reports shows them as they were last worked out and is drawn again
//! when the next are there ([`crate::shell::app::App::follow_lists`]): no frame works them out for it, except the first
//! time. The project is held only while the page is projected; the display
//! list is built and rasterised with the project released. A page drawn again under the same view keeps its last picture
//! while the next is made off the thread; a zoom, a pan, a resize and an agent's screenshot make it at once. It records
//! nothing and never touches the active page's selection, view or history.
//!
//! Excluded: terminal and wire-end marks, selection, grips and any editing.

use ecad_text_macros::tr;
use std::sync::Arc;

use ecad_canvas::doc::Drawing;
use ecad_engine::background::{At, Jobs};
use ecad_engine::pages::preview::{PREVIEW_SPAN_MM, PreviewImage, PreviewView, rasterise, window_drawing};
use ecad_engine::{ProjectError, ProjectHandle};
use ecad_model::{PageId, Pt};
use eframe::egui::{self, Rect, RichText, Sense, Stroke, pos2, vec2};

/// The smallest the preview window can be made.
const MIN_SIZE: egui::Vec2 = egui::vec2(240.0, 160.0);

/// The preview window's egui id (and element name).
pub(crate) const WINDOW_ID: &str = "ecad.preview";
/// Accessible label of Open page.
pub const OPEN_PAGE: &str = "Open page";
/// Accessible label of the close button.
pub const CLOSE: &str = "Close preview";
/// Default size of the image.
pub const DEFAULT_SIZE: [f32; 2] = [480.0, 320.0];
/// Ring diameter in pixels (`ecad.preview-ring`).
pub const RING_PX: f32 = 20.0;

/// What the preview asked for this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Make the previewed page active with the preview's view.
    Open(PageId, PreviewView),
    Close,
}

/// What a picture shows: which projection, at what image size and view.
type Shown = (u64, [u32; 2], PreviewView);

/// The preview of one page.
pub struct Preview {
    pub page: PageId,
    /// `page 2: Field`, kept up to date with renames and moves.
    pub title: String,
    /// Where it looks.
    pub view: PreviewView,
    /// The other end of the reference it was opened on.
    pub ring: Option<Pt>,
    /// The projected page, kept so a zoom or pan does not project it again.
    drawing: Option<Arc<Drawing>>,
    /// The project change count the projection was made at.
    projected_at: Option<u64>,
    /// The reports it was projected from ([`ecad_engine::Project::shown_as_of`]).
    projected_from: (Option<u64>, u64),
    /// The sheet the project is shown on, as the projection was made for it: the image's
    /// background and colours.
    sheet: &'static ecad_model::palette::Sheet,
    /// What the texture shows.
    drawn: Option<Shown>,
    /// The pictures being made off the thread, and what the last one asked for shows.
    pub pictures: Jobs<(Shown, Result<PreviewImage, ProjectError>)>,
    asked: Option<Shown>,
    /// Make the next picture at once: the project's lists are built inline too, or an agent takes a screenshot.
    pub at_once: bool,
    /// Make the first picture off the thread too, the sheet's colour standing in for it (a hover never holds a frame up).
    pub patient: bool,
    texture: Option<egui::TextureHandle>,
    /// Image size wanted now (the window's image area, in pixels).
    size: [u32; 2],
    /// Where the image was shown on the last frame.
    pub image_rect: Option<Rect>,
    /// Counters for tests: projections and rasterisations so far.
    pub projections: u64,
    pub draws: u64,
    /// The last error (shown in the window), for example a failed projection.
    pub error: Option<String>,
    /// Position the window opens at (the top-right of the drawing area).
    open_at: Option<egui::Pos2>,
    /// A page of an issued revision opened read-only, and its name (`Rev A`): drawn
    /// once from that frozen copy, never from the live project.
    pub revision: Option<(Arc<ecad_model::Document>, String)>,
    /// What Compare marks on it.
    pub marks: crate::shell::compare::Marks,
}

impl Preview {
    /// A preview of `page`, looking at `view` (`None`: the page's extents), with a ring on `ring`.
    pub fn new(page: PageId, view: Option<PreviewView>, ring: Option<Pt>) -> Self {
        Preview {
            page,
            title: String::new(),
            view: view.unwrap_or(PreviewView { center: Pt::new(0.0, 0.0), height: 0.0 }),
            ring,
            drawing: None,
            projected_at: None,
            projected_from: (None, 0),
            sheet: &ecad_model::palette::sheet::PAPER,
            drawn: None,
            pictures: Jobs::default(),
            asked: None,
            at_once: false,
            patient: false,
            texture: None,
            size: [DEFAULT_SIZE[0] as u32, DEFAULT_SIZE[1] as u32],
            image_rect: None,
            projections: 0,
            draws: 0,
            error: None,
            open_at: None,
            revision: None,
            marks: Vec::new(),
        }
    }

    /// A preview centred on the other end of a reference, `ecad.preview-span` across.
    pub fn at_reference(page: PageId, at: Pt) -> Self {
        let [w, h] = DEFAULT_SIZE;
        let view = PreviewView::around(at, PREVIEW_SPAN_MM, w as u32, h as u32);
        Preview::new(page, Some(view), Some(at))
    }

    /// Where to open the window: the top-right corner of `area`, 12 px in.
    pub fn place(&mut self, area: Rect) {
        self.open_at = Some(pos2(area.right() - 12.0 - DEFAULT_SIZE[0] - 8.0, area.top() + 12.0));
    }

    /// Bring the projection up to date (only when a change could have touched the page). Returns
    /// `false` when the page no longer exists.
    pub fn update(&mut self, project: &ProjectHandle, s: &mut ecad_canvas::Session) -> bool {
        let page = self.page;
        if let Some((doc, name)) = self.revision.clone() {
            // A frozen copy: projected once.
            if self.drawing.is_none() && self.error.is_none() {
                let (tol, sheet) = project.read(s, |p, _| (p.tolerance, p.display.sheet)).unwrap_or((1e-6, &ecad_model::palette::sheet::PAPER));
                self.sheet = sheet;
                self.title = tr!(
                    "pages.preview.name_page_page_title",
                    name = name.to_string(),
                    page = (ecad_electrical::references::cables::page_number(&doc, page)).to_string(),
                    title = (doc.pages().get(&page).map(|x| x.title.as_str()).unwrap_or_default()).to_string()
                );
                let images = project.read(s, |p, _| p.images_for(&doc, &[page])).unwrap_or_default();
                match ecad_engine::pages::preview::preview_drawing_of(&doc, page, images, tol, sheet) {
                    Ok(d) => {
                        if self.view.height <= 0.0 {
                            self.view = PreviewView::extents(&d, self.size[0], self.size[1]);
                        }
                        self.drawing = Some(Arc::new(d));
                        self.projections += 1;
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            return true;
        }
        let (since, from, shown_on) = (self.projected_at, self.projected_from, self.sheet);
        // One short read: the change count, whether anything since touches this page or the sheet
        // changed, and (only then) the projection, its sheet and the title.
        let read = project.read(s, |p, _| {
            let count = p.change_count();
            let doc = p.ledger.document();
            if !doc.pages().contains_key(&page) {
                return None;
            }
            let title = tr!(
                "pages.preview.page_page_title",
                page = (ecad_electrical::references::cables::page_number(doc, page)).to_string(),
                title = (doc.pages().get(&page).map(|x| x.title.as_str()).unwrap_or_default()).to_string()
            );
            let stale = *p.display.sheet != *shown_on
                || match since {
                    None => true,
                    Some(n) => p.shown_as_of(page) != from || p.changes_since(n).is_none_or(|t| t.contains(&page)),
                };
            let drawing = stale.then(|| window_drawing(p, page));
            // Read after the drawing: the first one may have worked the reports out.
            Some((count, p.shown_as_of(page), title, drawing, p.display.sheet, p.warm.inline))
        });
        let Ok(read) = read else { return true }; // busy: try again next frame
        let Some((count, from, title, drawing, sheet, inline)) = read else { return false };
        self.at_once |= inline;
        self.projected_from = from;
        self.title = title;
        self.sheet = sheet;
        match drawing {
            Some(Ok(d)) => {
                if self.view.height <= 0.0 {
                    self.view = PreviewView::extents(&d, self.size[0], self.size[1]);
                }
                self.drawing = Some(Arc::new(d));
                self.projections += 1;
                self.error = None;
            }
            Some(Err(e)) => self.error = Some(e.to_string()),
            None => {}
        }
        self.projected_at = Some(count);
        true
    }

    /// Rasterise again if the size or view changed or the page was projected again: off the thread when only
    /// the projection is new, as the picture there is can stay until then.
    fn redraw(&mut self, ctx: &egui::Context) {
        let now = (self.projections, self.size, self.view);
        for (_, made) in self.pictures.take_any() {
            match made {
                Ok((shown, picture)) if shown == now => self.show_picture(ctx, shown, picture),
                // Asked for before the page or the view changed again.
                Ok(_) => {}
                Err(e) => self.error = Some(e.to_string()),
            }
        }
        let at_once = std::mem::take(&mut self.at_once);
        let Some(d) = &self.drawing else { return };
        if self.drawn == Some(now) && self.texture.is_some() {
            return;
        }
        let paper = self.sheet.sheet;
        let bg = [paper.r, paper.g, paper.b];
        let make = move |d: &Drawing| rasterise(d, now.2, now.1[0], now.1[1], bg, 96.0 / 25.4);
        let same_view = self.drawn.is_some_and(|(_, size, view)| (size, view) == (now.1, now.2)) && self.texture.is_some();
        if at_once || !(same_view || self.patient) {
            let picture = make(d);
            self.show_picture(ctx, now, picture);
            return;
        }
        if self.asked != Some(now) {
            self.asked = Some(now);
            let d = d.clone();
            // A picture is told apart by what it shows, not by the project's state.
            self.pictures.spawn(At { project: ecad_model::ProjectId(0), head: now.0 }, move || (now, make(&d)));
        }
        if self.pictures.running() > 0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    fn show_picture(&mut self, ctx: &egui::Context, shown: Shown, picture: Result<PreviewImage, ProjectError>) {
        match picture {
            Ok(img) => {
                let image = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.rgba);
                match &mut self.texture {
                    Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        self.texture = Some(ctx.load_texture(WINDOW_ID, image, egui::TextureOptions::LINEAR));
                    }
                }
                self.draws += 1;
                self.drawn = Some(shown);
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Paint the page fitted in `rect` (Home's picture of the last page): no window, no pan or zoom.
    pub(crate) fn paint_in(&mut self, ui: &egui::Ui, rect: Rect) {
        let ppp = ui.ctx().pixels_per_point();
        let size = [((rect.width() * ppp).round() as u32).clamp(16, 4096), ((rect.height() * ppp).round() as u32).clamp(16, 4096)];
        if size != self.size {
            self.size = size;
            if let Some(d) = &self.drawing {
                self.view = PreviewView::extents(d, size[0], size[1]);
            }
        }
        self.redraw(ui.ctx());
        match &self.texture {
            Some(tex) => {
                ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ecad_widgets::style::NO_TINT);
            }
            None => {
                ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(self.sheet.sheet));
            }
        }
    }

    /// Paint what is around the place it looks at in `rect`, with the ring on it (a reference's hover): no pan or zoom.
    pub(crate) fn paint_around(&mut self, ui: &egui::Ui, rect: Rect) {
        let ppp = ui.ctx().pixels_per_point();
        self.size = [((rect.width() * ppp).round() as u32).clamp(16, 4096), ((rect.height() * ppp).round() as u32).clamp(16, 4096)];
        self.redraw(ui.ctx());
        ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(self.sheet.sheet));
        if let Some(tex) = &self.texture {
            ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ecad_widgets::style::NO_TINT);
        }
        if let Some(at) = self.ring {
            let ring = Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(self.sheet.selection));
            ui.painter().circle_stroke(self.to_screen(rect, at), RING_PX / 2.0, ring);
        }
    }

    /// Screen position of drawing point `at` in the image at `rect`.
    pub fn to_screen(&self, rect: Rect, at: Pt) -> egui::Pos2 {
        let k = (rect.height() as f64 / self.view.height.max(1e-9)) as f32;
        let dx = (at.x - self.view.center.x) as f32 * k;
        let dy = (at.y - self.view.center.y) as f32 * k;
        pos2(rect.center().x + dx, rect.center().y - dy)
    }

    /// Show the window. Returns what the user asked for.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Action> {
        let s = ecad_widgets::SHELL;
        let col = ecad_widgets::color;
        let sheet = self.sheet;
        let mut action = None;
        let mut window = egui::Window::new(tr!("commands.actions.preview"))
            .id(egui::Id::unique(WINDOW_ID))
            .title_bar(false)
            .resizable(true)
            .collapsible(false)
            .default_size(vec2(DEFAULT_SIZE[0], DEFAULT_SIZE[1] + 22.0))
            .min_size(MIN_SIZE)
            .frame(egui::Frame::NONE.fill(col(s.panel)).stroke(Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, col(s.line))).corner_radius(0.0));
        if let Some(at) = self.open_at.take() {
            window = window.current_pos(at);
        }
        let max = ctx.content_rect().size() * 0.8;
        window = window.max_size(max);
        window.show(ctx, |ui| {
            // Title bar: lock, PREVIEW, the page, read-only, Open page, close.
            ui.horizontal(|ui| {
                ui.set_height(22.0);
                let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(ecad_widgets::tokens::size::ICON), Sense::hover());
                ecad_widgets::icons::paint(ui.painter(), r, ecad_widgets::tokens::Icon::Lock, col(s.text_3));
                ui.label(RichText::new(tr!("pages.preview.preview_caption")).small().strong().color(col(s.text_3)));
                ui.label(RichText::new(&self.title).small().color(col(s.text)));
                ui.label(RichText::new("read-only").small().color(col(s.text_3)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close = ui.small_button("×").on_hover_text(crate::text::label(CLOSE));
                    close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(CLOSE)));
                    if close.clicked() {
                        action = Some(Action::Close);
                    }
                    // A revision's page is read-only: it cannot become the active page.
                    if self.revision.is_none() {
                        let open = ui.small_button(crate::text::label(OPEN_PAGE)).on_hover_text(tr!("pages.preview.make_this_page_the_active_page"));
                        if open.clicked() {
                            action = Some(Action::Open(self.page, self.view));
                        }
                    }
                });
            });
            // The image fills the rest.
            let avail = ui.available_size().max(egui::Vec2::splat(ecad_widgets::tokens::size::ICON));
            let ppp = ctx.pixels_per_point();
            self.size = [((avail.x * ppp).round() as u32).clamp(16, 4096), ((avail.y * ppp).round() as u32).clamp(16, 4096)];
            let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
            self.redraw(ctx);
            if let Some(tex) = &self.texture {
                ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ecad_widgets::style::NO_TINT);
            } else {
                ui.painter().rect_filled(rect, 0.0, col(sheet.sheet));
            }
            if let Some(e) = &self.error {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    e,
                    ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::CAPTION.size),
                    col(s.warning),
                );
            }
            crate::shell::compare::paint(&ui.painter_at(rect), |at| self.to_screen(rect, at), sheet, &self.marks);
            if let Some(at) = self.ring {
                let c = self.to_screen(rect, at);
                if rect.contains(c) {
                    ui.painter().circle_stroke(c, RING_PX / 2.0, Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, col(sheet.selection)));
                }
            }
            self.image_rect = Some(rect);
            let resp = resp.on_hover_cursor(egui::CursorIcon::Default);
            // Pan by dragging, zoom about the pointer with the wheel; Esc over it closes it.
            let k = self.view.height / f64::from(rect.height().max(1.0));
            if resp.dragged() {
                let d = resp.drag_delta();
                self.view.center = Pt::new(self.view.center.x - f64::from(d.x) * k, self.view.center.y + f64::from(d.y) * k);
            }
            if resp.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0
                    && let Some(p) = resp.hover_pos()
                {
                    let factor = f64::from((scroll / 200.0).exp());
                    let about =
                        Pt::new(self.view.center.x + f64::from(p.x - rect.center().x) * k, self.view.center.y - f64::from(p.y - rect.center().y) * k);
                    let h = (self.view.height / factor).clamp(1e-3, 1e9);
                    let s = h / self.view.height;
                    self.view = PreviewView {
                        center: Pt::new(about.x + (self.view.center.x - about.x) * s, about.y + (self.view.center.y - about.y) * s),
                        height: h,
                    };
                }
                if crate::shell::keys::escape_pressed(ui.ctx()) {
                    action = Some(Action::Close);
                }
            }
            if resp.double_clicked() {
                action = Some(Action::Open(self.page, self.view));
            }
        });
        action
    }
}
