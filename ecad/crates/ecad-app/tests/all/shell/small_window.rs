//! The shell in a small window: nothing is drawn over anything else, and what does not fit folds or
//! can be scrolled to. The ribbon's tabs, search and buttons keep clear of each other; its groups
//! fold into their captions; Settings scrolls to its foot.

use crate::pages::project_panel::rev3_app as new_app;
use ecad_app::shell::app::App;
use ecad_app::shell::{Workspace, ribbon};
use eframe::egui::{self, Event, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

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
        Harness::builder().with_context_setup(ecad_canvas::view::framework::install_headless).with_size(vec2(w, h)).build_ui_state(app, new_app());
    h.run_steps(5);
    h
}

fn rect(h: &H, label: &str) -> Rect {
    crate::common::get_by_key(h, label).rect()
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

/// At a quarter of a 1920 × 1080 screen the ribbon's tabs, search and buttons keep clear of each other
/// and of the title bar's buttons, and stay inside the window.
#[test]
fn a_quarter_size_window_draws_nothing_over_anything_else() {
    let h = window(960.0, 540.0);
    let screen = h.ctx.content_rect();
    let slots = h.state().shell.slots.expect("laid out");
    let top = slots.title_bar.union(slots.ribbon);
    let mut parts: Vec<(String, Rect)> = h
        .query_all_by_role(egui::accesskit::Role::Button)
        .chain(h.query_all_by_role(egui::accesskit::Role::Tab))
        .filter(|n| top.contains(n.rect().center()))
        .map(|n| (format!("{:?}", n.accesskit_node().label()), n.rect()))
        .collect();
    if let Some(search) = h.query_by_label(ribbon::SEARCH).map(|n| n.rect()) {
        parts.push(("search".into(), search));
    }
    for (name, r) in &parts {
        assert!(screen.contains_rect(*r), "{name} is in the window: {r:?}");
    }
    for (i, (a, ra)) in parts.iter().enumerate() {
        for (b, rb) in parts.iter().skip(i + 1) {
            // The title bar's free area under its buttons is not a part of its own.
            assert!(
                !ra.shrink(0.5).intersects(rb.shrink(0.5)) || ra.contains_rect(*rb) || rb.contains_rect(*ra),
                "{a} is drawn over {b}: {ra:?} {rb:?}"
            );
        }
    }
}

/// In a narrow window the ribbon's groups fold into their caption button, Modify first, and nothing
/// is cut: a folded group's list still holds its buttons.
#[test]
fn the_ribbon_folds_its_groups_in_a_narrow_window() {
    let wide = window(1920.0, 1080.0);
    assert!(wide.query_by_label("Move (M)").is_some(), "every group unfolded at 1920 px");
    let mut h = window(960.0, 540.0);
    let modify = ecad_app::commands::ribbon::groups(Workspace::Draw, ecad_app::shell::Tab::Page, Default::default())
        .iter()
        .find(|g| g.caption == "Modify")
        .unwrap();
    assert!(h.query_by_label("Move (M)").is_none(), "Modify is folded");
    let name = ribbon::group_name(modify);
    let folded = h.get_by_label(&name);
    assert!(h.ctx.content_rect().contains_rect(folded.rect()), "its caption button is in the window");
    // (The cards' grips are named "Move …" too: the list brings one more.)
    let before = h.query_all_by_label_contains("Move").count();
    folded.click();
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("Move").count() > before, "the folded group's list holds its buttons");
}

/// Settings in a short window: a section taller than the window (Text styles) keeps its foot, where its OK
/// button is, inside Settings' panel; its fields scroll above it.
#[test]
fn settings_scrolls_to_its_foot_in_a_short_window() {
    let mut h = window(1280.0, 420.0);
    h.state_mut().shell.settings_open = true;
    h.state_mut().settings.section = ecad_app::settings::Section::TextStyles;
    h.run_steps(5);
    let panel = rect(&h, ecad_app::settings::TITLE);
    let ok = rect(&h, "ecad.projectprops.ok");
    assert!(panel.contains_rect(ok), "its foot is in the panel: {ok:?} in {panel:?}");
    let body = Pos2::new(panel.center().x, panel.center().y);
    wheel(&mut h, body, -40);
    let ok = rect(&h, "ecad.projectprops.ok");
    assert!(panel.contains_rect(ok), "and stays there while the fields scroll: {ok:?}");
}
