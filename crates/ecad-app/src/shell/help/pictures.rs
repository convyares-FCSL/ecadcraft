//! The pictures of the guides, `docs/images/guides`, which are in the program. `cargo xtask guide-pictures` takes them.
//! A picture with a part of the window on it has a second one, `<name>-dark.png`, for the dark theme.

use std::collections::HashMap;

use ecad_widgets::tokens::{line, space, ui_type};
use eframe::egui::{self, TextureHandle};

use crate::shell::bar;

/// Every picture by its name, without `.png`.
const KEPT: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/guide_pictures.rs"));

/// The name of the picture a guide links to at `path`.
fn name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".png").unwrap_or(file)
}

fn kept(name: &str) -> Option<&'static [u8]> {
    KEPT.iter().find(|(n, _)| *n == name).map(|(_, bytes)| *bytes)
}

/// Whether the program holds the picture at `path`.
#[cfg(test)]
pub(super) fn is_kept(path: &str) -> bool {
    kept(name(path)).is_some()
}

/// The pictures of the guide shown, once they are read; `None` for one that cannot be.
#[derive(Default)]
pub(super) struct Pictures {
    guide: usize,
    read: HashMap<String, Option<TextureHandle>>,
}

impl Pictures {
    /// Guide `guide` is shown: the pictures of another go.
    pub(super) fn of(&mut self, guide: usize) {
        if self.guide != guide {
            *self = Pictures { guide, read: HashMap::new() };
        }
    }

    /// How large the picture at `path` is drawn, at most `most` wide; nothing for one the program does not hold.
    pub(super) fn size(path: &str, most: f32) -> egui::Vec2 {
        // A PNG file has its width and its height there.
        let side = |b: &[u8]| b.try_into().ok().map(u32::from_be_bytes);
        let read = |b: &'static [u8]| Some(egui::vec2(side(b.get(16..20)?)? as f32, side(b.get(20..24)?)? as f32));
        let full = kept(name(path)).and_then(read).filter(|s| s.x > 0.0).unwrap_or_default();
        full * (most / full.x.max(1.0)).min(1.0)
    }

    /// Draw the picture at `path`, at most `most` wide, with `words` under it.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, path: &str, words: &str, most: f32) {
        let light = name(path);
        let dark = format!("{light}-dark");
        let shown = if ecad_widgets::SHELL.dark && kept(&dark).is_some() { dark.as_str() } else { light };
        let read = self.read.entry(shown.to_string()).or_insert_with(|| {
            let p = ecad_canvas::pictures::read(kept(shown)?, u32::MAX)?;
            let image = egui::ColorImage::from_rgba_unmultiplied(p.px.map(|v| v as usize), &p.rgba);
            Some(ui.ctx().load_texture(format!("ecad.help.{shown}"), image, egui::TextureOptions::LINEAR))
        });
        let s = ecad_widgets::SHELL;
        if let Some(texture) = read {
            let full = texture.size_vec2();
            let size = full * (most / full.x).min(1.0);
            let r = ui.add(egui::Image::new((texture.id(), size)).alt_text(words));
            let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line));
            ui.painter().rect_stroke(r.rect, 0.0, edge, egui::StrokeKind::Outside);
            ui.add_space(space::XS);
        }
        // Painted only: a screen reader has the words from the picture.
        let ink = ecad_widgets::color(s.text_3);
        let under = ui.painter().layout(words.to_string(), bar::font(ui, ui_type::SMALL), ink, most);
        let (rect, _) = ui.allocate_exact_size(under.size(), egui::Sense::hover());
        ui.painter().galley(rect.min, under, ink);
    }
}
