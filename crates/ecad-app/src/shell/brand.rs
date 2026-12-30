//! The app's icon (`assets/icon`): the window's, the mark in the title bar, and the large one in About.
//!
//! The small sizes are drawn on their own pixels, so each is a file of its own and none is scaled up.

use eframe::egui::{self, Rect, TextureHandle};

macro_rules! icon {
    ($file:literal) => {
        include_bytes!(concat!("../../../../assets/icon/", $file))
    };
}

/// The icon by its size in pixels, smallest first.
const ICONS: &[(u32, &[u8])] = &[
    (16, icon!("icon-16.png")),
    (20, icon!("icon-20.png")),
    (24, icon!("icon-24.png")),
    (32, icon!("icon-32.png")),
    (48, icon!("icon-48.png")),
    (64, icon!("icon-64.png")),
    (128, icon!("icon-128.png")),
    (256, icon!("icon-256.png")),
];

/// The large one, with a piece of schematic behind the letters.
const LARGE: &[u8] = icon!("hero-1024.png");

/// The window's icon: its RGBA pixels and its size.
pub fn window_icon() -> Option<(Vec<u8>, [u32; 2])> {
    let (_, bytes) = ICONS.last()?;
    ecad_canvas::pictures::read(bytes, u32::MAX).map(|p| (p.rgba, p.px))
}

/// The file for a mark `side` pixels wide: that size, else the next one up, else the largest.
fn sized(side: f32) -> Option<&'static (u32, &'static [u8])> {
    ICONS.iter().find(|(px, _)| *px as f32 >= side.round()).or(ICONS.last())
}

/// `bytes` as a texture, read once in a window and kept under `name`.
fn texture(ctx: &egui::Context, name: String, bytes: &[u8]) -> Option<TextureHandle> {
    let id = egui::Id::unique(("ecad.brand", &name));
    if let Some(kept) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(kept);
    }
    let p = ecad_canvas::pictures::read(bytes, u32::MAX)?;
    let image = egui::ColorImage::from_rgba_unmultiplied(p.px.map(|v| v as usize), &p.rgba);
    let options = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    let read = ctx.load_texture(name, image, options);
    ctx.data_mut(|d| d.insert_temp(id, read.clone()));
    Some(read)
}

/// Paint the icon in the square `rect`.
pub fn mark(ui: &egui::Ui, rect: Rect) {
    let Some((px, bytes)) = sized(rect.width() * ui.pixels_per_point()) else { return };
    if let Some(t) = texture(ui.ctx(), format!("ecad.icon.{px}"), bytes) {
        egui::Image::new((t.id(), rect.size())).paint_at(ui, rect);
    }
}

/// Paint the large icon in the square `rect`, at `strength` from 0 to 1.
pub fn large(ui: &mut egui::Ui, rect: Rect, strength: f32) {
    if let Some(t) = texture(ui.ctx(), "ecad.icon.large".into(), LARGE) {
        ui.scope(|ui| {
            ui.set_opacity(strength);
            egui::Image::new((t.id(), rect.size())).paint_at(ui, rect);
        });
    }
}
