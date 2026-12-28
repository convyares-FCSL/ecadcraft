//! The empty state of Panels ▸ Layout: no layout page to show, centred on the backdrop.

use ecad_text_macros::tr;
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::bar;

/// The card's height.
const NO_PAGE_H: f32 = 112.0;

/// Panels ▸ Layout with no panel layout page to show: what it is for and how to make one.
pub(crate) fn no_panel_page(ui: &mut egui::Ui, rect: Rect) {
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
    let title = tr!("shell.empty.no_panel_page");
    let how = tr!("shell.empty.no_panel_page_how");
    for (text, style, ink) in [(title, ui_type::TITLE, s.text), (how, ui_type::BODY, s.text_2)] {
        let galley = ui.painter().layout(text.to_string(), bar::font(ui, style), ecad_widgets::color(ink), wrap);
        let h = galley.size().y;
        ui.painter().galley(pos2(x, y), galley, ecad_widgets::color(ink));
        y += h + space::S;
    }
    let r = ui.interact(card, egui::Id::unique("ecad.empty.no_panel_page"), egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{title}. {how}")));
}
