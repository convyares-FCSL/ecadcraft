//! Properties of a wire: **Wire order**, the devices of its net in the order they are wired. A device is dragged up or
//! down by its grip, or moved with the arrow keys while the grip has the focus; **Automatic** puts back the order the
//! lines give. A net of two points has one wire and no list.
//!
//! The list is a copy made with the inspector's rows; each change runs `wireorder`.

use std::collections::BTreeSet;

use ecad_electrical::wires::commands::order::{WireRun, Wireorder, WireorderParams};
use ecad_model::{ConnectionPointId, Document, ObjectRef, WireId};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::inspector::{InspectorAction, widgets as w};

/// The width of a row's grip, and of its number.
const GRIP_W: f32 = 14.0;
const NUMBER_W: f32 = 22.0;

/// The order the net of the selected wire is wired in, and the device held by its grip.
#[derive(Debug, Clone, PartialEq)]
pub struct WireOrder {
    pub run: WireRun,
    /// The row held and where the pointer is.
    held: Option<(usize, f32)>,
}

/// The order of the net of `wire`, with what it reads added to `deps`; none for a net of one wire.
pub(crate) fn build(doc: &Document, wire: WireId, deps: &mut BTreeSet<ObjectRef>) -> Option<WireOrder> {
    let net = doc.wires().get(&wire)?.net;
    deps.extend(doc.wires_of_net(net).map(ObjectRef::Wire));
    let run = WireRun::of(doc, net);
    if run.points.len() < 3 {
        return None;
    }
    for p in &run.points {
        deps.extend(doc.connection_points().get(&p.connection_point).and_then(|t| t.device()).map(ObjectRef::Device));
    }
    Some(WireOrder { run, held: None })
}

fn line(p: &WireorderParams) -> InspectorAction {
    InspectorAction::RunLine(ecad_engine::commands::line::<Wireorder>(p).map_err(crate::AppError::from))
}

impl WireOrder {
    /// The change that puts row `from` at place `to` of the list without it; none when it is there already.
    pub(crate) fn put(&self, from: usize, to: usize) -> Option<InspectorAction> {
        let point = self.run.points.get(from)?.connection_point;
        let rest: Vec<ConnectionPointId> = self.run.points.iter().map(|p| p.connection_point).filter(|p| *p != point).collect();
        if from == to || to > rest.len() {
            return None;
        }
        let after = to.checked_sub(1).and_then(|i| rest.get(i)).copied();
        Some(line(&WireorderParams { connection_point: Some(point), after: Some(after), ..Default::default() }))
    }

    /// The list, and **Automatic** under it.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, wire: WireId, writable: bool, out: &mut Vec<InspectorAction>) {
        let mut rects = Vec::new();
        for i in 0..self.run.points.len() {
            let row = ui.horizontal(|ui| self.row(ui, i, writable, out));
            rects.push(row.response.rect);
        }
        if let Some((held, y)) = self.held {
            let others: Vec<&egui::Rect> = rects.iter().enumerate().filter(|(i, _)| *i != held).map(|(_, r)| r).collect();
            let to = others.iter().filter(|r| r.center().y < y).count();
            if crate::shell::keys::escape_pressed(ui.ctx()) {
                self.held = None;
            } else if ui.input(|i| i.pointer.primary_down()) {
                let at = others.get(to).map(|r| r.top()).or(others.last().map(|r| r.bottom())).unwrap_or(y);
                let stroke = egui::Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(ecad_widgets::SHELL.accent));
                ui.painter().hline(ui.max_rect().x_range(), at, stroke);
                ui.ctx().request_repaint();
            } else {
                self.held = None;
                out.extend(self.put(held, to));
            }
        }
        ui.add_space(space::XS);
        let why = if !writable {
            Some(tr!("inspector.wire_order.read_only"))
        } else if self.run.chosen {
            None
        } else {
            Some(tr!("inspector.wire_order.already_automatic"))
        };
        if w::button(ui, tr!("inspector.wire_order.automatic"), false, why).clicked() {
            out.push(line(&WireorderParams { wire: Some(wire), automatic: Some(true), ..Default::default() }));
        }
    }

    /// Row `i`: its grip, its number, the connection point and, on a branch, the one it is wired from.
    fn row(&mut self, ui: &mut egui::Ui, i: usize, writable: bool, out: &mut Vec<InspectorAction>) {
        let Some(p) = self.run.points.get(i) else { return };
        ui.set_min_height(ecad_widgets::tokens::size::CONTROL);
        ui.spacing_mut().item_spacing.x = space::XS;
        let s = ecad_widgets::SHELL;
        let sense = if writable { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
        let (_, rect) = ui.allocate_space(egui::vec2(GRIP_W, ecad_widgets::tokens::size::CONTROL));
        let id = egui::Id::unique(("ecad.inspector.wire_order", p.connection_point.0));
        let r = ui.interact(rect, id, sense);
        let label = tr!("inspector.wire_order.move_point", point = p.label.clone());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, writable, &label));
        let r = r.on_hover_text(tr!("inspector.wire_order.move_how"));
        if writable {
            let lit = r.hovered() || r.dragged() || r.has_focus();
            for (dx, dy) in [(-1.75, -3.5), (-1.75, 0.0), (-1.75, 3.5), (1.75, -3.5), (1.75, 0.0), (1.75, 3.5)] {
                let ink = ecad_widgets::color(if lit { s.text } else { s.line_strong });
                ui.painter().circle_filled(rect.center() + egui::vec2(dx, dy), 0.8, ink);
            }
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(if r.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
            if r.clicked() {
                r.request_focus();
            }
            if r.has_focus() {
                let arrows = egui::EventFilter { vertical_arrows: true, ..Default::default() };
                ui.memory_mut(|m| m.set_focus_lock_filter(id, arrows));
                let pressed = |k| ui.input_mut(|x| x.consume_key(egui::Modifiers::NONE, k));
                if pressed(egui::Key::ArrowUp) {
                    out.extend(i.checked_sub(1).and_then(|to| self.put(i, to)));
                } else if pressed(egui::Key::ArrowDown) {
                    out.extend(self.put(i, i + 1));
                }
            }
            if r.dragged()
                && let Some(at) = r.interact_pointer_pos()
            {
                self.held = Some((i, at.y));
            }
        }
        let number = egui::Label::new(w::rich(ui, (i + 1).to_string(), ui_type::BODY, w::text_3()));
        ui.add_sized(egui::vec2(NUMBER_W, ecad_widgets::tokens::size::CONTROL), number);
        ui.add(egui::Label::new(w::rich(ui, p.label.clone(), ui_type::BODY, w::text())).truncate());
        let before = i.checked_sub(1).and_then(|k| self.run.points.get(k)).map(|b| b.connection_point);
        if let Some(from) = p.from.filter(|f| Some(*f) != before).and_then(|f| self.run.points.iter().find(|x| x.connection_point == f)) {
            let words = tr!("inspector.wire_order.from_point", point = from.label.clone());
            ui.add(egui::Label::new(w::rich(ui, words, ui_type::SMALL, w::text_3())).truncate());
        }
    }
}
