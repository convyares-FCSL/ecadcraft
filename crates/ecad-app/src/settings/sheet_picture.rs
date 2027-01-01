//! A picture of a whole sheet on a page of Settings, drawn by the program's own drawing code: a frame ([`crate::settings::frames`]), the cover
//! ([`crate::settings::cover`]).

use ecad_canvas::doc::Drawing;
use ecad_engine::pages::preview::{PreviewView, rasterise};
use ecad_model::SheetSpec;
use ecad_model::palette::Color;
use eframe::egui::{self, Rect, TextureHandle, pos2, vec2};

use crate::shell::app::App;

/// The most pixels a picture is drawn with along a side.
const MOST_PX: f32 = 2048.0;

/// How a picture is made into an image: its pixels across and up, and the colour of its paper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct On {
    px: [u32; 2],
    paper: Color,
}

impl On {
    /// The image of `view` of `drawing`; none where it can't be drawn.
    pub(super) fn image(&self, drawing: &Drawing, view: PreviewView) -> Option<egui::ColorImage> {
        let (px, paper) = (self.px, self.paper);
        let made = rasterise(drawing, view, px[0], px[1], [paper.r, paper.g, paper.b], 96.0 / 25.4).ok()?;
        Some(egui::ColorImage::from_rgba_premultiplied([made.width as usize, made.height as usize], &made.rgba))
    }
}

/// A picture of a sheet, kept until what it shows, `S`, changes.
pub(super) struct SheetPicture<S> {
    shows: Option<(S, On)>,
    texture: Option<TextureHandle>,
}

impl<S> Default for SheetPicture<S> {
    fn default() -> Self {
        SheetPicture { shows: None, texture: None }
    }
}

impl<S: PartialEq> SheetPicture<S> {
    /// Paint what `shows` says, which is on `sheet`, in the middle of `room` and as large as it goes; where the sheet is. `make` draws it when
    /// it changed: none in it where it can't be drawn, and none at all while the project is busy, which is asked again in the next frame. One
    /// picture is made in a frame, while `may_draw`.
    pub(super) fn paint(
        &mut self, t: &mut App, ui: &egui::Ui, room: Rect, sheet: &SheetSpec, shows: S, may_draw: &mut bool,
        make: impl FnOnce(&mut App, &S, &On) -> Option<Option<egui::ColorImage>>,
    ) -> Rect {
        let (w, h) = (sheet.width.max(1) as f32, sheet.height.max(1) as f32);
        let at = Rect::from_center_size(room.center(), vec2(w, h) * (room.width() / w).min(room.height() / h));
        let px = |side: f32| (side * ui.ctx().pixels_per_point()).round().clamp(16.0, MOST_PX) as u32;
        let on = On { px: [px(at.width()), px(at.height())], paper: paper(t) };
        let shows = (shows, on);
        if self.shows.as_ref() != Some(&shows) {
            if std::mem::take(may_draw)
                && let Some(made) = make(t, &shows.0, &on)
            {
                match (made, &mut self.texture) {
                    (Some(image), Some(texture)) => texture.set(image, egui::TextureOptions::LINEAR),
                    (Some(image), none) => *none = Some(ui.ctx().load_texture("ecad.settings.sheet", image, egui::TextureOptions::LINEAR)),
                    (None, texture) => *texture = None,
                }
                self.shows = Some(shows);
            }
            ui.ctx().request_repaint();
        }
        match &self.texture {
            Some(texture) => {
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter().image(texture.id(), at, whole, ecad_widgets::style::NO_TINT);
            }
            None => {
                ui.painter().rect_filled(at, 0.0, ecad_widgets::color(on.paper));
            }
        }
        at
    }
}

/// The colour of the paper the project is shown on.
fn paper(t: &mut App) -> Color {
    let read = t.project.clone().and_then(|p| p.read(&mut t.cad.session, |p, _| p.display.sheet.sheet).ok());
    read.unwrap_or(ecad_model::palette::sheet::PAPER.sheet)
}
