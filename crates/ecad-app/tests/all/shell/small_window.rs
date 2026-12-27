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
        Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(vec2(w, h)).build_ui_state(app, new_app());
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

/// Every tab, its side panels open and closed and the bottom bar at either end: no part of the frame lies on another, and
/// none leaves the window. On a page the drawing runs under all of them on purpose, so it is not counted there.
#[test]
fn no_part_of_the_frame_lies_on_another() {
    use ecad_app::shell::ShellState;
    use ecad_app::shell::cards::{BarPlace, Card};
    let mut wrong = Vec::new();
    for (w, h) in [(1920.0, 1080.0), (1920.0, 1032.0), (1366.0, 768.0)] {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        for (workspace, tab) in Workspace::ALL.iter().flat_map(|w| w.tabs().iter().map(move |t| (*w, *t))) {
            for (open, bar) in [(true, BarPlace::Bottom), (false, BarPlace::Bottom), (true, BarPlace::Top), (false, BarPlace::Top)] {
                let mut state = ShellState { bar_place: bar, ..ShellState::default() };
                state.set_workspace(workspace);
                state.set_tab(tab);
                state.card_open.open = [open; Card::N];
                let s = ecad_app::shell::layout::layout(window, &state);
                let mut parts = vec![("title bar".to_string(), s.title_bar), ("ribbon".into(), s.ribbon), ("bottom bar".into(), s.status)];
                parts.extend(Card::ALL.iter().map(|c| (format!("{c:?}'s header"), s.card_heads[c.index()])));
                parts.extend(Card::ALL.iter().filter_map(|c| Some((format!("{c:?}"), s.bodies[c.index()]?))));
                parts.extend(
                    [("tool strip", s.tool_strip), ("drawer", s.drawer), ("second view", s.companion)]
                        .into_iter()
                        .filter_map(|(n, r)| Some((n.to_string(), r?))),
                );
                if !workspace.shows_page(tab) {
                    parts.push(("main view".into(), s.main));
                }
                if s.bodies[Card::Device.index()].is_none() {
                    parts.push(("right column".into(), s.right));
                }
                parts.retain(|(_, r)| r.is_positive());
                for (i, (a, ra)) in parts.iter().enumerate() {
                    if !window.expand(0.5).contains_rect(*ra) {
                        wrong.push(format!("{workspace:?} {tab:?} at {w} x {h}: {a} leaves the window"));
                    }
                    for (b, rb) in &parts[i + 1..] {
                        if ra.shrink(0.5).intersects(rb.shrink(0.5)) {
                            wrong.push(format!("{workspace:?} {tab:?} at {w} x {h}: {a} on {b}"));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// With every side panel open a card has little height: its page bar and the buttons under it stay clear of each other.
#[test]
fn a_short_card_keeps_its_page_bar_and_its_buttons_apart() {
    use ecad_app::shell::cards::Card;
    let two: [bool; Card::N] = std::array::from_fn(|i| i == Card::Browser.index() || i == Card::Devices.index());
    for (w, h, open) in [(1920.0, 1080.0, [true; Card::N]), (1366.0, 768.0, [true; Card::N]), (1366.0, 768.0, two)] {
        let tmp = tempfile::tempdir().unwrap();
        let path = crate::checks::ui::demo_file(tmp.path());
        let mut t = App::with_file(None, &path).unwrap();
        t.shell.load(None, None);
        let mut h = crate::common::harness(crate::common::Opts::new().size(w, h).app(t));
        h.state_mut().shell.state.card_open.open = open;
        h.run_steps(4);
        let body = h.state().shell.slots.unwrap().bodies[Card::Browser.index()].expect("the Browser is open");
        let seen: Vec<(String, Rect)> = h
            .query_all_by_role(egui::accesskit::Role::Button)
            .filter_map(|n| Some((n.accesskit_node().label()?, n.rect().intersect(body))))
            // The grip at the card's foot is over whatever the card shows, on purpose.
            .filter(|(l, r)| r.is_positive() && l != "Card height")
            .collect();
        assert!(seen.iter().any(|(l, _)| l.starts_with("Page 1")), "a page of the book shows: {seen:?}");
        if open == two {
            assert!(seen.iter().any(|(l, _)| l == "Next page"), "the book does not fit, so it has a page bar: {seen:?}");
        }
        for (i, (a, ra)) in seen.iter().enumerate() {
            for (b, rb) in &seen[i + 1..] {
                let nested = ra.contains_rect(*rb) || rb.contains_rect(*ra);
                assert!(nested || !ra.shrink(1.0).intersects(rb.shrink(1.0)), "at {w}: {a} lies on {b}: {ra:?} {rb:?}");
            }
        }
    }
}
