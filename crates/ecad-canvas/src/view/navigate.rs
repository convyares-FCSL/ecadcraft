// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What the mouse asks of a view: the wheel zooms at the pointer, a trackpad moves the view and pinches, and the middle
//! button drags it; pressed twice it shows all. The page has these, and so has any other drawing the window shows.

use egui::{Pos2, Vec2};

use super::animation;

/// One thing asked of a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// Move what is shown by this much, on the screen.
    Pan(Vec2),
    /// Show it `by` times as large, with what is at `at` staying there.
    Zoom { by: f64, at: Pos2 },
    /// Show all of it.
    All,
}

/// What is kept from one frame to the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mouse {
    /// Where the pointer was while the middle button drags.
    last: Option<Pos2>,
    /// The last scroll came from a trackpad: scrolling moves the view and pinching zooms. A mouse wheel zooms.
    scroll_pans: bool,
}

impl Mouse {
    /// What this frame's mouse asks of a view `height` points high. `inside`: the pointer is on it, with nothing over it.
    /// `animate`: the window shows animations.
    pub fn asks(&mut self, ctx: &egui::Context, height: f32, inside: bool, animate: bool) -> Vec<Ask> {
        let opts = ctx.options(|o| o.input_options);
        let mut asks = Vec::new();
        ctx.input(|i| {
            for event in &i.raw.events {
                if let egui::Event::MouseWheel { unit, .. } = event {
                    self.scroll_pans = cfg!(target_os = "macos") && *unit == egui::MouseWheelUnit::Point;
                }
            }
            let pointer = i.pointer.hover_pos();
            if let Some(at) = pointer.filter(|_| inside) {
                let wheel = animation::wheel_zoom(&i.raw.events, &opts, height);
                if self.scroll_pans {
                    asks.push(Ask::Pan(i.smooth_scroll_delta));
                } else if wheel != 0.0 {
                    asks.push(Ask::Zoom { by: wheel_factor(f64::from(wheel)), at });
                }
                let pinch = animation::zoom_delta(i, &opts, animate);
                if (pinch - 1.0).abs() > 1e-4 {
                    asks.push(Ask::Zoom { by: f64::from(pinch), at });
                }
            }
            let pressed = i.pointer.button_pressed(egui::PointerButton::Middle);
            let drags = i.pointer.middle_down() && i.focused && (self.last.is_some() || (pressed && inside));
            let last = std::mem::replace(&mut self.last, pointer.filter(|_| drags));
            if let (Some(last), Some(at)) = (last, self.last) {
                asks.push(Ask::Pan(at - last));
            }
            if inside && i.pointer.button_double_clicked(egui::PointerButton::Middle) {
                asks.push(Ask::All);
            }
        });
        asks.retain(|a| *a != Ask::Pan(Vec2::ZERO));
        asks
    }
}

/// How much nearer the view comes for `points` of the wheel.
fn wheel_factor(points: f64) -> f64 {
    let factor = (points / 300.0).clamp(-40.0, 40.0).exp();
    if factor.is_finite() { factor } else { 1.0 }
}
