//! Photos and logos on the screen.
//!
//! # Semantics
//! - A picture is read on another thread, at the size it is shown at ([`crate::own::pictures`]); the window never waits.
//!   Until it is there its outline shows, or it as it was read before for a smaller size.
//! - Its pixels go to the graphics card once. Another frame of the same page reads and sends nothing.
//! - A picture no frame has drawn for a while leaves the card.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Pos2, Shape, Stroke, TextureHandle, TextureOptions};

use super::wake::Wakes;
use super::xf::Xf;
use crate::own::doc::Source;
use crate::own::geom::{Bounds2, Mat3, Vec2};
use crate::own::pictures::{fetch, kept_at};
use crate::own::render::DisplayList;

/// A picture not drawn for this many frames leaves the graphics card.
const IDLE_FRAMES: u64 = 120;
/// When to ask again for a picture that could not be begun, as others are being read.
const AGAIN: std::time::Duration = std::time::Duration::from_millis(50);

/// The pictures on the graphics card.
#[derive(Default)]
pub(super) struct Pictures {
    held: HashMap<[u8; 32], Held>,
    frame: u64,
    wakes: Wakes,
}

/// A picture on the graphics card.
struct Held {
    /// The size it was read at.
    level: u32,
    /// `None`: it cannot be read.
    texture: Option<TextureHandle>,
    /// The frame that last drew it.
    drawn: u64,
}

/// A picture to draw: its corners from its own upper left one clockwise, and how opaque it is.
pub(super) struct Seen {
    source: Source,
    corners: [Vec2; 4],
    alpha: u8,
}

/// The pictures of `list`.
pub(super) fn of(list: &DisplayList) -> Vec<Seen> {
    let seen = |p: &crate::own::render::Placed| Seen {
        source: p.picture.source.clone(),
        corners: p.picture.corners(),
        alpha: list.marks.get(p.mark as usize).map_or(u8::MAX, |m| m.alpha()),
    };
    list.pictures.iter().map(seen).collect()
}

impl Pictures {
    /// A new frame.
    pub(super) fn begin(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.held.retain(|_, h| h.drawn + IDLE_FRAMES >= frame);
    }

    /// The picture on the card, for `pixels` along its longest side; asks for it where that is not there yet.
    fn texture(&mut self, ctx: &egui::Context, source: &Source, pixels: f64) -> Option<&TextureHandle> {
        let most = u32::try_from(ctx.input(|i| i.max_texture_side)).unwrap_or(u32::MAX);
        let level = source.level(pixels).min(most);
        let there = self.held.get(&source.key).is_some_and(|h| h.level >= level || h.texture.is_none());
        if !there {
            match kept_at(source, level) {
                Some(read) => {
                    let texture = read.map(|p| {
                        let size = p.px.map(|v| v as usize);
                        let image = egui::ColorImage::from_rgba_premultiplied(size, &p.rgba);
                        ctx.load_texture("picture", egui::ImageData::Color(Arc::new(image)), TextureOptions::LINEAR)
                    });
                    self.held.insert(source.key, Held { level, texture, drawn: self.frame });
                }
                None => {
                    if !fetch(source, level, self.wakes.wake(ctx)) {
                        ctx.request_repaint_after(AGAIN);
                    }
                }
            }
        }
        let held = self.held.get_mut(&source.key)?;
        held.drawn = self.frame;
        held.texture.as_ref()
    }
}

/// Draws the pictures in view, moved by `m`.
pub(super) fn draw(held: &mut Pictures, p: &egui::Painter, xf: &Xf, pictures: &[Seen], m: &Mat3) {
    let in_view = xf.world_bounds();
    for one in pictures {
        let on_page = one.corners.map(|c| m.apply(c));
        if !Bounds2::from_points(on_page).intersects(&in_view) {
            continue;
        }
        let corners = on_page.map(|c| xf.to_screen(c));
        let [a, b, _, d] = corners;
        let pixels = f64::from(a.distance(b).max(a.distance(d)) * p.ctx().pixels_per_point());
        match held.texture(p.ctx(), &one.source, pixels) {
            Some(texture) => {
                let mut mesh = egui::Mesh::with_texture(texture.id());
                let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| Pos2::new(x, y));
                let color = super::theme::untinted(one.alpha);
                mesh.vertices.extend(corners.into_iter().zip(uv).map(|(pos, uv)| egui::epaint::Vertex { pos, uv, color }));
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                p.add(Shape::mesh(mesh));
            }
            None => {
                p.add(Shape::closed_line(corners.to_vec(), Stroke::new(1.0, super::theme::Colours::get().text_3)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::Page;
    use super::*;
    use crate::own::doc::{Common, EntityKind, Picture};
    use crate::own::pictures::reads;

    /// A blue picture of 800 by 600 pixels.
    fn blue() -> Source {
        use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
        let image = Image::from_u8(800, 600, ChannelLayout::Rgb, [20, 40, 200].repeat(800 * 600)).expect("pixels");
        let bytes = encode(&image, Format::Png, &EncodeOptions::default()).expect("a PNG");
        Source { key: [7; 32], px: [800, 600], bytes: Some(bytes.into()) }
    }

    #[test]
    fn a_page_at_rest_reads_no_picture_again() {
        let mut page = Page::new();
        let picture = Picture { center: Vec2::ZERO, size: Vec2::new(80.0, 60.0), rotation: 0.0, name: "Blue".into(), source: blue() };
        page.app.session.doc_mut().unwrap().add(Common::default(), EntityKind::Picture(picture));
        let on_card = |page: &Page| page.app.canvas.pictures.held.values().filter(|h| h.texture.is_some()).count();
        for _ in 0..500 {
            page.wait(0.02);
            if on_card(&page) == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(on_card(&page), 1, "read in the background and then shown");
        let read = reads(&blue().key);
        assert!(read >= 1);
        for i in 0..40 {
            page.move_to(Pos2::new(300.0 + i as f32, 200.0));
        }
        assert_eq!(reads(&blue().key), read, "the pointer moving reads nothing");
        assert_eq!(on_card(&page), 1);
    }
}
