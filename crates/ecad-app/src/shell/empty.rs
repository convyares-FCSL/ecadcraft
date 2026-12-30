//! The empty screen of Draw and of Panels ▸ 2D Layout: no page of its own is open, centred on the backdrop.

use ecad_text_macros::tr;
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::app::App;
use crate::shell::{Workspace, bar};

/// The card's height.
const NO_PAGE_H: f32 = 112.0;

/// The empty screen's stable id.
const NO_PAGE: &str = "ecad.empty.no_page";

impl App {
    /// Draw or Panels with no page of its own open: how to open one, or to make the first.
    pub(crate) fn empty_screen(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let some = self.own_pages().is_some_and(|own| !own.is_empty());
        let (title, how) = match (self.shell.state.workspace, some) {
            (Workspace::Panels, false) => (tr!("shell.empty.no_panel_page"), tr!("shell.empty.no_panel_page_how")),
            (Workspace::Panels, true) => (tr!("shell.empty.no_panel_page_open"), tr!("shell.empty.open_one")),
            (_, false) => (tr!("shell.empty.no_drawn_page"), tr!("shell.empty.add_one")),
            (_, true) => (tr!("shell.empty.no_drawn_page_open"), tr!("shell.empty.open_one")),
        };
        card(ui, rect, title, how);
    }
}

fn card(ui: &mut egui::Ui, rect: Rect, title: &str, how: &str) {
    let s = ecad_widgets::SHELL;
    crate::shell::fill(ui, rect, s.backdrop);
    let card = Rect::from_center_size(rect.center(), vec2(size::DIALOG_S.min(rect.width() - 2.0 * space::XL).max(0.0), NO_PAGE_H));
    ui.painter().rect(
        card,
        ecad_widgets::style::corner(ecad_widgets::tokens::radius::CARD),
        ecad_widgets::color(s.panel),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        egui::StrokeKind::Inside,
    );
    let x = card.left() + space::XL;
    let wrap = card.width() - 2.0 * space::XL;
    let mut y = card.top() + space::XL;
    for (text, style, ink) in [(title, ui_type::TITLE, s.text), (how, ui_type::BODY, s.text_2)] {
        let galley = ui.painter().layout(text.to_string(), bar::font(ui, style), ecad_widgets::color(ink), wrap);
        let h = galley.size().y;
        ui.painter().galley(pos2(x, y), galley, ecad_widgets::color(ink));
        y += h + space::S;
    }
    let r = ui.interact(card, egui::Id::unique(NO_PAGE), egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{title}. {how}")));
}
