// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Between the page's points and the screen's.

use egui::{Pos2, Rect, pos2};

use crate::own::geom::{Bounds2, Mat3, Vec2};

/// Where the page is on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    /// The drawing area.
    pub rect: Rect,
    /// The page's point in the middle of it.
    pub center: Vec2,
    /// Screen points per drawing unit.
    pub scale: f64,
}

impl Xf {
    pub fn to_screen(&self, p: Vec2) -> Pos2 {
        let c = self.rect.center();
        let q = p - self.center;
        pos2(c.x + (q.x * self.scale) as f32, c.y - (q.y * self.scale) as f32)
    }

    pub fn to_world(&self, p: Pos2) -> Vec2 {
        self.center + self.screen_delta_to_world(p - self.rect.center())
    }

    /// The offset on the page that a screen offset (y down) covers: a pan moves the view by it.
    pub fn screen_delta_to_world(&self, d: egui::Vec2) -> Vec2 {
        Vec2::new(f64::from(d.x) / self.scale, -f64::from(d.y) / self.scale)
    }

    /// The part of the page on screen.
    pub fn world_bounds(&self) -> Bounds2 {
        Bounds2::from_points([self.to_world(self.rect.left_bottom()), self.to_world(self.rect.right_top())])
    }

    /// How the graphics card draws points held relative to `origin` and moved by `m`: the shader takes
    /// `L·p + e + (origin − center)` to the screen, which must be `m(origin + p) − center`, so `L = m` and
    /// `e = (m(origin) − center) − (origin − center)`.
    pub(super) fn gpu_xform(&self, origin: Vec2, m: Mat3) -> [f32; 6] {
        let e = (m.apply(origin) - self.center) - (origin - self.center);
        [m.a as f32, m.b as f32, m.c as f32, m.d as f32, e.x as f32, e.y as f32]
    }
}
