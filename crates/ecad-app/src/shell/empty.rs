//! The one empty-state pattern for a workspace tab whose view is not built yet: what the view is for,
//! "Not in this release" and why, centred on the backdrop.

use ecad_text_macros::tr;
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::{Tab, Workspace, bar};

/// What a tab that is not built is for, and why it is not built.
pub(crate) fn words(w: Workspace, tab: Tab) -> (&'static str, &'static str) {
    match (w, tab) {
        (Workspace::Panels, Tab::PanelsManager) => (tr!("shell.empty.panels_for"), crate::text::label(crate::commands::ribbon::WHY_PANELS)),
        (Workspace::Devices, Tab::Structure) => (tr!("shell.empty.structure_for"), crate::text::label(crate::commands::ribbon::WHY_STRUCTURE)),
        (Workspace::Plc, Tab::Network) => (tr!("shell.empty.network_for"), crate::text::label(crate::commands::ribbon::WHY_NETWORK)),
        (Workspace::Wiring, Tab::Potentials) => (tr!("shell.empty.potentials_for"), tr!("shell.empty.potentials_why")),
        (Workspace::Library, Tab::Parts) => (tr!("shell.empty.parts_for"), tr!("shell.empty.parts_why")),
        _ => (w.purpose(), crate::text::label(crate::commands::ribbon::WHY_LIST)),
    }
}

/// The empty states' card heights: a tab not built yet, and Panels ▸ Layout with no layout page.
const NOT_BUILT_H: f32 = 132.0;
const NO_PAGE_H: f32 = 112.0;

/// Draw the empty state of `tab` in `w` over `rect`.
pub(crate) fn not_built(ui: &mut egui::Ui, rect: Rect, w: Workspace, tab: Tab) {
    let s = ecad_widgets::SHELL;
    crate::shell::fill(ui, rect, s.backdrop);
    let (what, why) = words(w, tab);
    let card = Rect::from_center_size(rect.center(), vec2(size::DIALOG_S.min(rect.width() - 2.0 * space::XL).max(0.0), NOT_BUILT_H));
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
    let title = format!("{} ▸ {}", w.label(), tab.label());
    for (text, style, ink) in [
        (title.as_str(), ui_type::TITLE, s.text),
        (what, ui_type::BODY, s.text_2),
        (crate::text::label(crate::shell::title_bar::NOT_IN_RELEASE), ui_type::BODY_EMPHASIS, s.text),
        (why, ui_type::BODY, s.text_2),
    ] {
        let galley = ui.painter().layout(text.to_string(), bar::font(ui, style), ecad_widgets::color(ink), wrap);
        let h = galley.size().y;
        ui.painter().galley(pos2(x, y), galley, ecad_widgets::color(ink));
        y += h + space::S;
    }
    let r = ui.interact(card, egui::Id::unique(("ecad.empty", title.as_str())), egui::Sense::hover());
    r.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            format!("{title}. {what} {}: {why}", crate::text::label(crate::shell::title_bar::NOT_IN_RELEASE)),
        )
    });
}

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
