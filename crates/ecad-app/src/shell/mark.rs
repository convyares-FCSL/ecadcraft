//! The mark on the part of the window that has the keys ([`crate::shell::keys::Part`]): one look for a list, a panel at a
//! side and the page. It is painted over what is there and takes no room. Without a second part there is nothing to tell
//! apart, and behind a dialog, Home or Settings no part has the keys: neither shows it.

use ecad_widgets::tokens::{radius, size};
use eframe::egui::{self, LayerId, Order, Painter, Rect, pos2};

use crate::shell::app::App;
use crate::shell::keys::{self, Part};
use crate::shell::left;

/// How high the line is, px.
const LINE: f32 = 2.0;

/// What the mark looks like on the part at `rect`.
fn paint(painter: &Painter, rect: Rect) {
    // Clear of round corners.
    let top = Rect::from_min_max(pos2(rect.left() + radius::TILE, rect.top()), pos2(rect.right() - radius::TILE, rect.top() + LINE));
    painter.rect_filled(top, 0.0, ecad_widgets::color(ecad_widgets::SHELL.accent));
}

impl App {
    /// The part that is marked, and where it is.
    fn marked_part(&self, ctx: &egui::Context) -> Option<(Part, Rect)> {
        let slots = self.shell.slots.as_ref()?;
        if self.shell.home.open || self.shell.settings_open || keys::dialog_in_front(ctx) || Part::shown(slots).nth(1).is_none() {
            return None;
        }
        let part = self.shell.active.part;
        // A page lies under the ribbon, the bar and the panels: what they leave of it is marked.
        let rect = if part == Part::Main && self.page_in_main() {
            let clear = slots.clear();
            Rect::from_min_max(pos2(clear.left(), clear.top() + size::FLOAT_INSET), clear.max)
        } else {
            part.rect(slots)?
        };
        Some((part, rect))
    }

    /// Where the mark is, if any part has it.
    pub fn marked(&self, ctx: &egui::Context) -> Option<Rect> {
        self.marked_part(ctx).map(|(_, rect)| rect)
    }

    /// Paint the mark, over the parts as they are drawn.
    pub(crate) fn show_mark(&self, ui: &egui::Ui) {
        let Some((part, rect)) = self.marked_part(ui.ctx()) else { return };
        let painter = match part {
            Part::Card(card) => ui.ctx().layer_painter(LayerId::new(Order::Middle, left::card_area(card))),
            Part::Main | Part::Companion | Part::Drawer => ui.painter().clone(),
        };
        paint(&painter, rect);
    }
}
