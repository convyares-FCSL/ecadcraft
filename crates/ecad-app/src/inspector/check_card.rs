//! A check as a card, as the Checks card lists the checks about what is selected: its mark, what was found
//! and where (a click goes to it), its fix buttons (the first primary) and a go-to arrow. The project's checks are
//! the Checks screen (Release ▸ Checks).

use ecad_electrical::checks::Severity;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Sense, pos2, vec2};

use crate::checks::panel::{ChecksPanel, Row};
use crate::inspector::widgets as w;
use crate::pages::project_panel::Action;

/// The column with a check's mark, left of its text.
const MARK_COLUMN: f32 = 26.0;

/// The go-to button's words (its accessible name).
pub(crate) const GO_TO: &str = "Go to the check";

/// The card's sentence: what, which and where.
fn sentence(r: &Row) -> String {
    let what = crate::checks::what(&r.check);
    // A sentence of its own (`what` or `which`) loses its full stop, so the card ends with one.
    let mut s = what.trim_end_matches('.').to_string();
    let which = crate::checks::which(&r.check);
    let which = which.trim_end_matches('.');
    if !which.is_empty() && !what.contains(which) {
        s.push_str(": ");
        s.push_str(which);
    }
    if !r.locator.is_empty() {
        s.push_str(", ");
        s.push_str(&r.locator);
    }
    s.push('.');
    s
}

/// One check as a card: its mark, its sentence (a click goes to it), its fix buttons (the first
/// primary) and a go-to arrow.
pub(crate) fn card(ui: &mut egui::Ui, r: &Row, writable: bool, out: &mut Vec<Action>) {
    let width = ui.available_width();
    ui.add_space(space::M);
    let top = ui.cursor().top();
    w::severity_mark(ui.painter(), pos2(ui.cursor().left() + 8.0, top + 9.0), r.check.severity());
    let text_w = width - MARK_COLUMN;
    let resp = ui
        .horizontal(|ui| {
            ui.add_space(MARK_COLUMN);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.add(egui::Label::new(w::rich(ui, sentence(r), ui_type::BODY, w::text())).wrap().sense(Sense::click()))
            })
            .inner
        })
        .inner;
    let label = crate::checks::panel::row_label(r);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    if resp.on_hover_text(tr!("inspector.checks_tab.show_it_on_the_page")).clicked() {
        out.push(Action::OpenCheck(Box::new(r.check.clone())));
    }
    ui.add_space(space::S);
    // Wrapped, so long fix names go to a next line instead of past the panel's edge.
    ui.horizontal_wrapped(|ui| {
        ui.add_space(MARK_COLUMN);
        if let Some(f) = r.check.fix {
            for (k, name) in crate::checks::list::fix_names(f).into_iter().enumerate() {
                let why = (!writable).then_some(tr!("inspector.checks_tab.the_project_is_read_only"));
                if w::button(ui, &name, k == 0, why).clicked()
                    && let Some(a) = ChecksPanel::fix(r, f, k)
                {
                    out.push(a);
                }
            }
        }
        // The go-to arrow.
        let (rect, go) =
            ui.allocate_exact_size(vec2(ecad_widgets::tokens::size::ICON_BUTTON, ecad_widgets::tokens::size::CONTROL_SMALL), Sense::click());
        go.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(GO_TO)));
        if go.hovered() {
            ui.painter().rect_filled(
                rect,
                ecad_widgets::style::corner(ecad_widgets::tokens::radius::ROW),
                ecad_widgets::color(ecad_widgets::SHELL.hover),
            );
        }
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "\u{2192}", w::font(ui, ui_type::TITLE), w::text_2());
        if go.on_hover_text(tr!("inspector.checks_tab.go_to_it")).clicked() {
            out.push(Action::OpenCheck(Box::new(r.check.clone())));
        }
    });
    ui.add_space(space::S);
}

/// `1 error`, `2 warnings`, `4 notes`: how many checks of severity `s` there are.
fn severity_count(s: Severity, n: usize) -> String {
    let n = n as u64;
    match s {
        Severity::Error => tr!("checks.count.errors", n = n),
        Severity::Warning => tr!("checks.count.warnings", n = n),
        Severity::Note => tr!("checks.count.notes", n = n),
    }
}

/// `1 error · 1 warning`.
pub(crate) fn count_words(errors: usize, warnings: usize) -> String {
    format!("{} \u{b7} {}", severity_count(Severity::Error, errors), severity_count(Severity::Warning, warnings))
}

/// The Checks card: the checks about what is selected, grouped Page (the open page's own), Device (the selected
/// device's, or one of its connection points not on the selected symbol) and Symbol (a connection point drawn on the
/// selected symbol), each finding once. The project's checks are the Checks screen (Release ▸ Checks).
pub(crate) fn selection(ui: &mut egui::Ui, cx: &mut crate::inspector::Cx<'_>, page: Option<ecad_model::PageId>) {
    use crate::inspector::{LEVEL_DEVICE, LEVEL_PAGE, LEVEL_SYMBOL, device};
    use ecad_electrical::checks::Object;
    let checks = cx.checks;
    // A rail, a trunking run or the enclosure of a layout page has no level of its own here: what is found on one is the page's.
    let of_page = |o| matches!(o, Object::None | Object::PanelItem(_) | Object::Enclosure(_));
    let on_page: Vec<&Row> = checks.iter().filter(|r| r.check.page.is_some() && r.check.page == page && of_page(r.check.object)).collect();
    let symbol = crate::inspector::symbol::own_checks(cx);
    // A finding listed at the symbol is not listed again at the device.
    let on_device: Vec<&Row> = device::own_checks(cx).into_iter().filter(|r| !symbol.iter().any(|s| std::ptr::eq(*s, *r))).collect();
    device::checks_list(ui, cx, LEVEL_PAGE, &on_page, tr!("inspector.levels.checks_on_this_page"), tr!("inspector.levels.no_checks_on_this_page"));
    let Some(tag) = cx.insp.device.as_ref().map(|d| d.tag.clone()) else { return };
    device::checks_list(
        ui,
        cx,
        LEVEL_DEVICE,
        &on_device,
        &tr!("inspector.device.checks_on_tag", tag = tag.clone()),
        &tr!("inspector.device.no_checks_on_tag", tag = tag),
    );
    device::checks_list(
        ui,
        cx,
        LEVEL_SYMBOL,
        &symbol,
        tr!("inspector.levels.checks_on_this_symbol"),
        tr!("inspector.levels.no_checks_on_this_symbol"),
    );
}
