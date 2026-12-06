//! The shell in a small window: nothing is drawn over anything else, and what does not fit can be
//! scrolled to. The top bar's search keeps clear of the workspace switch and the icons; the tool
//! strip's Snap, Grid and Ortho keep clear of the tool groups and scroll into view; Settings
//! scrolls to its foot.

use crate::pages::project_panel::rev3_app as new_app;
use ecad_app::shell::app::App;
use ecad_app::shell::tool_strip::{GROUPS, TOGGLES};
use ecad_app::shell::{Workspace, top_bar};
use eframe::egui::{self, Event, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

/// The whole window at `w` × `h` as the app's root `Ui`.
fn window(w: f32, h: f32) -> H {
    let app = |ui: &mut egui::Ui, t: &mut App| {
        let r = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        });
    };
    let mut h =
        Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(w, h)).build_ui_state(app, new_app());
    h.run_steps(5);
    h
}

fn rect(h: &H, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

/// The mouse wheel turned `notches` times (down: negative) at `at`.
fn wheel(h: &mut H, at: Pos2, notches: i32) {
    h.event(Event::PointerMoved(at));
    for _ in 0..notches.unsigned_abs() {
        let y = if notches < 0 { -50.0 } else { 50.0 };
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, y),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    h.run_steps(4);
}

/// At a quarter of a 1920 × 1080 screen the search box keeps clear of the workspace switch and of
/// the icons at the right, and Snap, Grid and Ortho keep clear of every tool group.
#[test]
fn a_quarter_size_window_draws_nothing_over_anything_else() {
    let h = window(960.0, 540.0);
    if let Some(search) = h.query_by_label(top_bar::SEARCH).map(|n| n.rect()) {
        for w in Workspace::ALL {
            assert!(!search.intersects(rect(&h, w.label())), "the search box covers {}: {search:?}", w.label());
        }
        // The agent icon, named by its state's words.
        let agent = h.get_by_label(&h.state().agent.state().words()).rect();
        assert!(search.right() <= agent.left(), "{search:?}");
    }
    for (toggle, ..) in TOGGLES {
        let t = rect(&h, toggle);
        // The groups this page shows (the panel layout page's own groups are not drawn on a schematic).
        for g in GROUPS {
            let Some(b) = h.query_by_label(g.label).map(|n| n.rect()) else { continue };
            assert!(!t.intersects(b), "{toggle} is drawn over {}: {t:?} {b:?}", g.label);
        }
    }
}

/// In a short window the tool strip scrolls: the wheel over it brings Ortho, the last toggle, into
/// the window.
#[test]
fn the_tool_strip_scrolls_in_a_short_window() {
    let mut h = window(960.0, 540.0);
    let ortho = rect(&h, "Ortho");
    let screen = h.ctx.content_rect();
    assert!(ortho.bottom() > screen.bottom(), "too short for the whole strip: {ortho:?}");
    let on_strip = rect(&h, GROUPS[0].label).center();
    wheel(&mut h, on_strip, -20);
    let ortho = rect(&h, "Ortho");
    assert!(ortho.bottom() <= screen.bottom(), "scrolled into view: {ortho:?}");
}

/// Settings in a short window: a section taller than the window (Text styles) scrolls to its
/// foot, where its OK button is.
#[test]
fn settings_scrolls_to_its_foot_in_a_short_window() {
    let mut h = window(1280.0, 420.0);
    h.state_mut().shell.settings_open = true;
    h.state_mut().settings.section = ecad_app::settings::Section::TextStyles;
    h.run_steps(5);
    let screen = h.ctx.content_rect();
    let ok = rect(&h, "ecad.projectprops.ok");
    assert!(ok.bottom() > screen.bottom(), "the section is taller than the window: {ok:?}");
    let body = Pos2::new(screen.center().x, screen.center().y);
    wheel(&mut h, body, -40);
    let ok = rect(&h, "ecad.projectprops.ok");
    assert!(ok.bottom() <= screen.bottom(), "its foot is reachable: {ok:?}");
}
