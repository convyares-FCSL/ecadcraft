//! The mark on the part of the window that has the keys ([`crate::shell::keys::Part`]): one look for a list, a panel at a
//! side and the drawing. A page has no edge of its own to mark, so the ribbon, which holds its tools, has the mark for it. It is
//! painted over what is there and takes no room. Without a second part there is nothing to tell
//! apart, and behind a dialog, Home or Settings no part has the keys: neither shows it.

use ecad_widgets::tokens::radius;
use eframe::egui::{self, LayerId, Order, Painter, Rect, pos2};

use crate::shell::app::App;
use crate::shell::keys::{self, Part};
use crate::shell::{left, ribbon};

/// How high the line is, px.
const LINE: f32 = 2.0;

/// What the mark looks like on the part at `rect`.
fn paint(painter: &Painter, rect: Rect) {
    // The line goes round both top corners and ends where the sides become straight.
    let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + radius::TILE));
    let line = egui::Stroke::new(LINE, ecad_widgets::color(ecad_widgets::SHELL.accent));
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(top));
    painter.rect_stroke(rect, ecad_widgets::style::corner(radius::TILE), line, egui::StrokeKind::Inside);
}

impl App {
    /// The mark of `part` is on the ribbon: the part is a page.
    fn marks_ribbon(&self, part: Part) -> bool {
        part == Part::Main && self.page_in_main()
    }

    /// The part that is marked, and where it is.
    fn marked_part(&self, ctx: &egui::Context) -> Option<(Part, Rect)> {
        let slots = self.shell.slots.as_ref()?;
        if self.shell.home.open || self.shell.settings_open || keys::dialog_in_front(ctx) || Part::shown(slots).nth(1).is_none() {
            return None;
        }
        let part = self.shell.active.part;
        let rect = if self.marks_ribbon(part) { ribbon::card_in(slots.ribbon) } else { part.rect(slots)? };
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
            _ if self.marks_ribbon(part) => ui.ctx().layer_painter(LayerId::new(Order::Middle, ribbon::area_id())),
            Part::Card(card) => ui.ctx().layer_painter(LayerId::new(Order::Middle, left::card_area(card))),
            Part::Main | Part::Companion | Part::Drawer => ui.painter().clone(),
        };
        paint(&painter, rect);
    }
}
