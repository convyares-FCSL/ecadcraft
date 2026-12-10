//! A workspace's panels stacked one over another, each with the same head: a grip at its left
//! (drag it up or down to put the panel above or below another), its name with a fold arrow and a
//! summary, and **…** at its right (Move up, Move down, Fold). Wiring ▸ Cables uses it; PLC and
//! Terminals draw the same head with their own code.

use ecad_text_macros::tr;
use ecad_widgets::tokens::{line, radius, size, space, ui_type};
use eframe::egui::{self, Rect};

/// The grip's width.
const GRIP_W: f32 = 14.0;

/// The panels' order and which are folded, with where each was drawn last frame.
#[derive(Debug, Clone)]
pub(crate) struct Stack {
    /// The panels, top to bottom.
    pub(crate) order: Vec<usize>,
    pub(crate) folded: Vec<bool>,
    rects: Vec<Rect>,
    /// Each panel's height last frame.
    pub(crate) heights: Vec<f32>,
    /// The panel being dragged by its grip, and the pointer's height.
    drag: Option<(usize, f32)>,
}

impl Stack {
    /// Take a stored `order` and `folded` (ignored unless the order names each panel once).
    pub(crate) fn arrange(&mut self, order: &[usize], folded: &[bool]) {
        let n = self.order.len();
        if order.len() == n && (0..n).all(|p| order.iter().filter(|o| **o == p).count() == 1) && folded.len() == n {
            self.order = order.to_vec();
            self.folded = folded.to_vec();
        }
    }

    /// `n` panels in their own order, none folded.
    pub(crate) fn new(n: usize) -> Self {
        Self { order: (0..n).collect(), folded: vec![false; n], rects: vec![Rect::NOTHING; n], heights: vec![0.0; n], drag: None }
    }

    /// The frame every panel is drawn in.
    pub(crate) fn frame() -> egui::Frame {
        let s = ecad_widgets::SHELL;
        egui::Frame::new()
            .fill(ecad_widgets::color(s.panel))
            .stroke(egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
            .corner_radius(ecad_widgets::style::corner(radius::TILE))
            .inner_margin(space::M)
    }

    /// A panel's inside width in the room `ui` has: less its margins and its edge.
    pub(crate) fn inside(ui: &egui::Ui) -> f32 {
        (ui.available_width() - 2.0 * (space::M + line::HAIRLINE_PX)).max(0.0)
    }

    /// Note where `panel` was drawn.
    pub(crate) fn drawn(&mut self, panel: usize, rect: Rect) {
        if let (Some(r), Some(h)) = (self.rects.get_mut(panel), self.heights.get_mut(panel)) {
            *r = rect;
            *h = rect.height();
        }
    }

    /// The heights, with a gap each, of the panels under `panel`.
    pub(crate) fn below(&self, panel: usize) -> f32 {
        let at = self.order.iter().position(|p| *p == panel).unwrap_or(0);
        self.order.iter().skip(at + 1).map(|p| self.heights.get(*p).copied().unwrap_or(0.0) + space::M).sum()
    }

    fn move_to(&mut self, panel: usize, to: usize) {
        self.order.retain(|p| *p != panel);
        self.order.insert(to.min(self.order.len()), panel);
    }

    /// The grip at the head's left.
    fn grip(&mut self, ui: &mut egui::Ui, panel: usize) {
        let s = ecad_widgets::SHELL;
        let (rect, r) = ui.allocate_exact_size(egui::vec2(GRIP_W, size::CONTROL), egui::Sense::click_and_drag());
        let label = tr!("plc.list.move_panel");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let r = r.on_hover_text(tr!("plc.list.move_panel_how"));
        let held = r.hovered() || r.dragged();
        let c = rect.center();
        for (dx, dy) in [(-1.75, -3.5), (-1.75, 0.0), (-1.75, 3.5), (1.75, -3.5), (1.75, 0.0), (1.75, 3.5)] {
            ui.painter().circle_filled(egui::pos2(c.x + dx, c.y + dy), 0.8, ecad_widgets::color(if held { s.text } else { s.line_strong }));
        }
        if held {
            ui.ctx().set_cursor_icon(if r.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        if r.dragged()
            && let Some(p) = r.interact_pointer_pos()
        {
            self.drag = Some((panel, p.y));
            ui.ctx().request_repaint();
        }
        if r.drag_stopped()
            && let Some((panel, y)) = self.drag.take()
        {
            let to = self.order.iter().filter(|p| **p != panel && self.rects.get(**p).is_some_and(|r| r.center().y < y)).count();
            self.move_to(panel, to);
        }
    }

    /// `panel`'s head: the grip, its fold arrow, `title` and `summary`, `centre` in its middle, and
    /// the **…** menu. Returns whether the panel is open.
    pub(crate) fn head(&mut self, ui: &mut egui::Ui, panel: usize, title: &str, centre: &str, summary: &str) -> bool {
        self.head_with(ui, panel, title, centre, summary, 0.0, |_| {}, |_| {})
    }

    /// [`Stack::head`] with `tools_w` of the row, before the **…** menu, for the panel's own tools (a
    /// filter): `tools` draws them there while the panel is open. `menu` draws the panel's own entries
    /// at the top of the **…** menu.
    pub(crate) fn head_with(
        &mut self, ui: &mut egui::Ui, panel: usize, title: &str, centre: &str, summary: &str, tools_w: f32, tools: impl FnOnce(&mut egui::Ui),
        menu: impl FnOnce(&mut egui::Ui),
    ) -> bool {
        let s = ecad_widgets::SHELL;
        ui.horizontal(|ui| {
            self.grip(ui, panel);
            let open = !self.folded.get(panel).copied().unwrap_or(false);
            let w = (ui.available_width() - size::ICON_BUTTON - space::M - tools_w).max(0.0);
            let head = ui.allocate_ui(egui::vec2(w, size::CONTROL), |ui| ecad_widgets::panel::section_header(ui, open, title, summary)).inner;
            head.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, title));
            // The summary (`3 locations`) is the head's description, so a screen reader says it too.
            if !summary.is_empty() {
                let said = summary.to_string();
                ui.ctx().accesskit_node_builder(head.id, |node| node.set_description(said));
            }
            if !centre.is_empty() {
                let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
                let g = ui.painter().layout_no_wrap(centre.to_string(), font, ecad_widgets::color(s.text));
                ui.painter().galley(head.rect.center() - g.size() / 2.0, g, ecad_widgets::color(s.text));
            }
            let mut fold = head.clicked();
            if tools_w > 0.0 {
                ui.allocate_ui_with_layout(egui::vec2(tools_w, size::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if open {
                        tools(ui);
                    }
                });
            }
            let at = self.order.iter().position(|p| *p == panel).unwrap_or(0);
            let last = self.order.len().saturating_sub(1);
            let mut to = None;
            ui.push_id(("ecad.panels.menu", panel), |ui| {
                let menu = ui.menu_button("\u{2026}", |ui| {
                    menu(ui);
                    if ui.add_enabled(at > 0, egui::Button::new(tr!("shell.ribbon.move_up"))).clicked() {
                        to = Some(at - 1);
                        ui.close();
                    }
                    if ui.add_enabled(at < last, egui::Button::new(tr!("shell.ribbon.move_down"))).clicked() {
                        to = Some(at + 1);
                        ui.close();
                    }
                    if ui.button(if open { tr!("plc.list.fold") } else { tr!("plc.list.unfold") }).clicked() {
                        fold = true;
                        ui.close();
                    }
                });
                menu.response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr!("plc.list.panel_options", panel = title.to_string())));
            });
            if let Some(to) = to {
                self.move_to(panel, to);
            }
            if fold && let Some(f) = self.folded.get_mut(panel) {
                *f = open;
            }
            open
        })
        .inner
    }

    /// While a panel is dragged: the line where it would land. Esc cancels the drag.
    pub(crate) fn drag_line(&mut self, ui: &egui::Ui) {
        let Some((panel, y)) = self.drag else { return };
        if crate::shell::keys::escape_pressed(ui.ctx()) {
            self.drag = None;
            return;
        }
        let rect = |p: &usize| self.rects.get(*p).copied().unwrap_or(Rect::NOTHING);
        let others: Vec<usize> = self.order.iter().copied().filter(|p| *p != panel).collect();
        let to = others.iter().filter(|p| rect(p).center().y < y).count();
        let line_y = match others.get(to) {
            Some(p) => rect(p).top() - space::M / 2.0,
            None => others.last().map_or(y, |p| rect(p).bottom() + space::M / 2.0),
        };
        ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("ecad.panels.to"))).hline(
            rect(&panel).x_range(),
            line_y,
            egui::Stroke::new(line::EMPHASIS_PX, ecad_widgets::color(ecad_widgets::SHELL.accent)),
        );
    }
}
