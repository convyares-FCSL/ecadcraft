//! The Checks tab: This page or Project; each check as a card with its fix
//! button and a go-to arrow; on This page, the checks on other pages follow under "Elsewhere in
//! the project". The rows are the Checks copy ([`crate::checks::panel::ChecksPanel`]), kept from
//! each change; the bottom bar's counter opens this tab. The full table is Project ▸ Check list.

use ecad_electrical::checks::Severity;
use ecad_model::PageId;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, Sense, pos2, vec2};

use crate::checks::panel::{ChecksPanel, Row};
use crate::inspector::widgets as w;
use crate::pages::project_panel::Action;

/// The column with a check's mark, left of its text.
const MARK_COLUMN: f32 = 26.0;
/// A row for checks on other pages.
const ELSEWHERE_ROW_H: f32 = 26.0;
/// The filter box's width.
const FILTER_WIDTH: f32 = 168.0;

/// Stable ids (author ids): the scope switch's segments, and the Elsewhere heading.
pub const SCOPE: &str = "ecad.inspector.checks.scope";
pub const ELSEWHERE: &str = "ecad.inspector.checks.elsewhere";
/// The go-to button's words (its accessible name).
pub(crate) const GO_TO: &str = "Go to the check";
/// At most this many cards, and lines under "Elsewhere in the project" (the rest are in Project
/// ▸ Check list).
const MAX_CARDS: usize = 100;
const MAX_ELSEWHERE: usize = 50;
/// The footer's words.
pub(crate) const FOOTER: &str =
    "Checks run as you draw. Selecting a check marks it on the page; the counter in the bottom bar opens this tab from anywhere.";

/// `1 error`, `2 warnings`, `4 notes`: how many checks of severity `s` there are.
fn severity_count(s: Severity, n: usize) -> String {
    let n = n as u64;
    match s {
        Severity::Error => tr!("checks.count.errors", n = n),
        Severity::Warning => tr!("checks.count.warnings", n = n),
        Severity::Info => tr!("checks.count.notes", n = n),
    }
}

/// `1 error · 1 warning`.
pub(crate) fn count_words(errors: usize, warnings: usize) -> String {
    format!("{} \u{b7} {}", severity_count(Severity::Error, errors), severity_count(Severity::Warning, warnings))
}

/// `1 error · 1 warning`, `4 notes`: the kinds there are, or `No problems`.
fn counts_of(rows: &[&Row]) -> String {
    let n = |s: Severity| rows.iter().filter(|r| r.check.severity() == s).count();
    let parts: Vec<String> =
        [Severity::Error, Severity::Warning, Severity::Info].into_iter().filter(|s| n(*s) > 0).map(|s| severity_count(s, n(s))).collect();
    if parts.is_empty() { tr!("inspector.checks_tab.no_problems").to_string() } else { parts.join(" \u{b7} ") }
}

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
        out.push(Action::GotoCheck(Box::new(r.check.clone())));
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
            out.push(Action::GotoCheck(Box::new(r.check.clone())));
        }
    });
    ui.add_space(space::S);
}

/// A line under "Elsewhere in the project": a dot, the words, and where at the right.
fn elsewhere_line(ui: &mut egui::Ui, r: &Row) -> bool {
    let s = ecad_widgets::SHELL;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ELSEWHERE_ROW_H), Sense::click());
    let label = crate::checks::panel::row_label(r);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, ecad_widgets::style::corner(ecad_widgets::tokens::radius::ROW), ecad_widgets::color(s.hover));
    }
    let colour = match r.check.severity() {
        Severity::Error => s.error,
        Severity::Warning => s.warning,
        Severity::Info => s.text_3,
    };
    p.circle_filled(pos2(rect.left() + 6.0, rect.center().y), 4.0, ecad_widgets::color(colour));
    let mut words = crate::checks::what(&r.check);
    if !r.check.which.is_empty() && !words.contains(&r.check.which) {
        words = format!("{} \u{b7} {words}", r.check.which);
    }
    let loc = p.layout_no_wrap(r.locator.clone(), w::font(ui, ui_type::BODY), w::text_2());
    let room = ((rect.width() - 26.0 - loc.size().x - space::M) / 7.0).max(8.0) as usize;
    p.text(pos2(rect.left() + 18.0, rect.center().y), egui::Align2::LEFT_CENTER, w::ellipsis(&words, room), w::font(ui, ui_type::BODY), w::text());
    p.galley(pos2(rect.right() - loc.size().x, rect.center().y - loc.size().y / 2.0), loc, w::text_2());
    resp.on_hover_text(tr!("inspector.checks_tab.go_to_it")).clicked()
}

/// The tab: the scope switch and counts, the cards, Elsewhere, and the footer.
pub(crate) fn show(
    ui: &mut egui::Ui, panel: &mut ChecksPanel, project_scope: &mut bool, page: Option<PageId>, writable: bool, body: Rect,
) -> Vec<Action> {
    let mut out = Vec::new();
    if panel.building {
        ui.add_space(space::M);
        ecad_widgets::prim::note(ui, crate::text::label(crate::checks::panel::RUNNING), ecad_widgets::prim::Tone::Neutral);
        return out;
    }
    let full = egui::Rangef::new(body.left() - space::L, body.right() + space::M);
    let footer_h = 88.0;
    let list = Rect::from_min_max(body.min, pos2(body.right(), body.bottom() - footer_h));
    let rows = panel.rows();
    // A check about the whole project (no page) belongs on every page.
    let on_page = |r: &&Row| r.check.page.is_none() || r.check.page == page;
    let here: Vec<&Row> = rows.iter().filter(|r| *project_scope || on_page(r)).collect();
    let counts = counts_of(&here);
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.add_space(space::M);
        // The counts go on a line of their own: beside the switch, a longer language ran them over it.
        ui.allocate_ui(vec2(FILTER_WIDTH, w::FIELD_H), |ui| {
            let sel = Some(usize::from(*project_scope));
            if let Some(i) = w::segmented(ui, &[tr!("history.panel.this_page"), tr!("inspector.checks_tab.project")], sel, true, SCOPE, "") {
                *project_scope = i == 1;
            }
        });
        ui.add_space(space::XS);
        ui.label(w::rich(ui, &counts, ui_type::SMALL, w::text_3()));
        ui.add_space(space::M);
        w::rule(ui, full);
        egui::ScrollArea::vertical().id_salt("ecad.inspector.checks.scroll").auto_shrink([false, false]).show(ui, |ui| {
            if here.is_empty() {
                ui.add_space(space::M);
                let words = if *project_scope {
                    crate::text::label(crate::checks::panel::NO_PROBLEMS)
                } else {
                    tr!("inspector.checks_tab.no_problems_on_this_page")
                };
                ui.label(w::rich(ui, words, ui_type::BODY, w::text_2()));
                ui.add_space(space::M);
            }
            for r in here.iter().take(MAX_CARDS) {
                card(ui, r, writable && !panel.read_only, &mut out);
                w::rule(ui, full);
            }
            if here.len() > MAX_CARDS {
                ui.label(w::rich(
                    ui,
                    tr!("inspector.checks_tab.here_more_in_project_check_list", here = (here.len() - MAX_CARDS).to_string()),
                    ui_type::SMALL,
                    w::text_3(),
                ));
            }
            if !*project_scope {
                let elsewhere: Vec<&Row> = rows.iter().filter(|r| !on_page(r)).collect();
                if !elsewhere.is_empty() {
                    ui.add_space(space::L);
                    let head = ui.label(w::rich(ui, tr!("inspector.checks_tab.elsewhere_in_the_project"), ui_type::SMALL, w::text_3()));
                    ecad_widgets::prim::author_id(&head, ELSEWHERE);
                    ui.add_space(space::XS);
                    for r in elsewhere.iter().take(MAX_ELSEWHERE) {
                        if elsewhere_line(ui, r) {
                            out.push(Action::GotoCheck(Box::new(r.check.clone())));
                        }
                    }
                    if elsewhere.len() > MAX_ELSEWHERE {
                        ui.label(w::rich(
                            ui,
                            tr!("inspector.checks_tab.elsewhere_more", elsewhere = (elsewhere.len() - MAX_ELSEWHERE).to_string()),
                            ui_type::SMALL,
                            w::text_3(),
                        ));
                    }
                }
            }
        });
    });
    // The footer: what checks do, and which kinds are shown.
    let foot = Rect::from_min_max(pos2(body.left(), body.bottom() - footer_h), body.max);
    ui.painter().hline(full, foot.top() + 0.5, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, w::line()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(foot.shrink2(vec2(0.0, space::S))), |ui| {
        ui.add(egui::Label::new(w::rich(ui, crate::text::label(FOOTER), ui_type::SMALL, w::text_3())).wrap());
        ui.horizontal(|ui| {
            let label = if panel.hidden.is_empty() { tr!("checks.panel.all_kinds") } else { tr!("checks.panel.some_kinds") };
            ui.label(w::rich(ui, tr!("checks.panel.show"), ui_type::SMALL, w::text_3()));
            ui.menu_button(w::rich(ui, format!("{label} \u{25be}"), ui_type::SMALL, w::text_2()), |ui| {
                for k in ecad_electrical::checks::Kind::ALL {
                    let mut on = !panel.hidden.contains(&k);
                    if ui.checkbox(&mut on, crate::checks::kind_words(k)).changed() {
                        if on {
                            panel.hidden.remove(&k);
                        } else {
                            panel.hidden.insert(k);
                        }
                    }
                }
            });
        });
    });
    out
}
