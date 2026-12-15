//! The frame. Region sizes at 1920 × 1080, the default
//! state, the strip's order and keys, the inspector rail, the bottom bar's groups, the sheet
//! fitted with a 24 px margin, and the screenshots.

use crate::common::{self, Opts};
use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::commands::actions::ToolGroup;
use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_app::shell::state::{LeftTab, RightTab, ShellState, Workspace};
use ecad_app::shell::{layout, ribbon, status_bar, title_bar, tool_strip};
use eframe::egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn at(state: &ShellState, w: f32, h: f32) -> layout::Slots {
    layout::layout(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)), state)
}

/// The regions stack and fill the window: the title bar over the ribbon over the canvas, the bottom bar
/// along the bottom edge and the inspector's rail along the right one; nothing overlaps and the canvas
/// takes the rest. (The sizes themselves are tokens, checked against `tokens.md`.)
#[test]
fn the_regions_stack_and_the_canvas_takes_the_rest() {
    // Every card closed (the selection cards start open).
    let mut s = ShellState::default();
    s.card_open.open = [false; Card::N];
    let win = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0));
    let d = at(&s, win.width(), win.height());
    assert_eq!((d.title_bar.top(), d.title_bar.width()), (win.top(), win.width()), "the title bar spans the top");
    assert_eq!(d.ribbon.top(), d.title_bar.bottom(), "the ribbon is under the title bar");
    assert_eq!(d.ribbon.width(), win.width());
    assert!(win.contains_rect(d.status) && d.status.bottom() < win.bottom(), "one bottom bar floating along the bottom edge");
    assert!(d.status.left() > win.left() && d.status.right() < win.right());
    assert!(d.tool_strip.is_none(), "the tools are on the ribbon");
    assert!(d.bodies.iter().all(Option::is_none) && d.right_rail && d.right.width() == 0.0, "both sides closed");
    assert!(d.rail.right() < win.right() && d.rail.top() > d.ribbon.bottom(), "the inspector's tabs float at the top right");
    assert_eq!(d.main, Rect::from_min_max(pos2(win.left(), d.title_bar.bottom()), win.max), "on a page the canvas runs under every bar");
    let clear = d.clear();
    assert!(clear.top() >= d.ribbon.bottom() && clear.bottom() <= d.status.top(), "the part no bar covers");
    // A left card opens at the left, over the canvas, which does not move for it.
    for tab in [LeftTab::Pages, LeftTab::Devices, LeftTab::History] {
        let mut o = s.clone();
        let places = o.cards.clone();
        o.card_open.open(Card::of_left(tab), &places);
        let x = at(&o, win.width(), win.height());
        let p = x.bodies[Card::of_left(tab).index()].expect("the card is open");
        assert!(p.left() >= win.left() && p.center().x < win.center().x, "{tab:?} at the left");
        assert!(p.top() >= d.ribbon.bottom(), "{tab:?} under the ribbon");
        assert_eq!(x.main, d.main, "{tab:?}: the canvas does not move");
    }
    // The inspector opens beside its rail and the canvas gives way; a table workspace has no panel slot
    // and a wider inspector.
    let mut open = s.clone();
    open.card_open.open[Card::Device.index()] = true;
    let o = at(&open, win.width(), win.height());
    assert!(
        o.right.top() > o.rail.top() && (o.right.left(), o.right.right()) == (o.rail.left(), o.rail.right()),
        "in the right column, under a head"
    );
    assert!(o.main.right() == win.right() && o.clear().right() < o.right.left(), "floating over the canvas, which Fit keeps clear");
    let mut project = ShellState { workspace: Workspace::Devices, ..open };
    project.card_open.open[Card::Browser.index()] = true;
    let p = at(&project, win.width(), win.height());
    assert!(p.bodies[Card::Browser.index()].is_none() && p.tool_strip.is_none() && p.main.left() >= win.left());
    assert!(p.main.top() >= p.ribbon.bottom(), "a table starts under the ribbon");
    assert!(p.main.bottom() < p.status.top() && p.main.right() < p.rail.left(), "and keeps clear of the bar and the inspector");
    assert!(p.right.width() > o.right.width(), "the table workspaces' inspector is wider");
}

#[test]
fn the_ribbon_takes_one_row_in_a_short_window_or_when_asked() {
    let s = ShellState::default();
    let short = at(&s, 1536.0, 864.0);
    let tall = at(&s, 1920.0, 1080.0);
    assert!(short.one_row && !tall.one_row);
    assert!(short.ribbon.height() < tall.ribbon.height(), "one row is lower");
    let asked = at(&ShellState { ribbon_one_row: true, ..s }, 1920.0, 1080.0);
    assert!(asked.one_row && asked.clear().height() > tall.clear().height(), "the clear canvas gains what the ribbon gives up");
}

#[test]
fn the_left_starts_closed_the_right_open_and_the_nine_workspaces_are_named() {
    let s = ShellState::default();
    let open = Card::ALL.map(|c| s.card_open.is_open(c));
    assert_eq!(open, Card::ALL.map(|c| !c.is_navigation()), "Browser, Devices and History closed; Page, Device, Symbol and Checks open");
    assert!(s.card_open.auto_collapse, "Auto-collapse on");
    assert_eq!(s.right_tab, RightTab::Device);
    let labels: Vec<&str> = Workspace::ALL.iter().map(|w| w.label()).collect();
    assert_eq!(labels, ["Draw", "Devices", "Terminals", "PLC", "Wiring", "Panels", "Calculations", "Library", "Release"]);
    // A window too narrow for the canvas folds the inspector and closes the left card (both float over
    // the canvas, so a wider one keeps them).
    let mut o = s.clone();
    o.card_open.open[Card::Browser.index()] = true;
    o.card_open.open[Card::Device.index()] = true;
    let wide = at(&o, 900.0, 700.0);
    assert!(!wide.right_rail && wide.bodies[Card::Browser.index()].is_some());
    let n = at(&o, 700.0, 700.0);
    assert!(n.right_rail && n.bodies[Card::Browser.index()].is_none(), "{:?}", n.bodies);
}

#[test]
fn the_strip_is_in_the_specs_order_with_five_keys() {
    let names: Vec<&str> = tool_strip::GROUPS.iter().filter(|g| g.group.on_strip(false)).map(|g| g.group.name()).collect();
    assert_eq!(names, ["Select", "Draw", "Text", "Device", "Terminal", "PLC", "Wire", "Cable", "Location"]);
    let dividers: Vec<&str> = ToolGroup::ALL.iter().filter(|g| g.divider_after()).map(|g| g.name()).collect();
    assert_eq!(dividers, ["Text", "PLC", "Cable", "Trunking"]);
    let keys: String = tool_strip::GROUPS.iter().filter(|g| g.group.on_strip(false)).filter_map(|g| g.letter()).collect();
    assert_eq!(keys, "VDTWC", "P and B are dropped");
    let panels: Vec<&str> = tool_strip::PANELS.iter().map(|(t, _)| t.label()).collect();
    assert_eq!(panels, ["Browser", "Devices", "History"]);
    let toggles: Vec<&str> = tool_strip::TOGGLES.iter().map(|t| t.0).collect();
    assert_eq!(toggles, ["Snap", "Grid", "Ortho"]);
    assert_eq!((ecad_widgets::tokens::size::TOOL_BUTTON_W, ecad_widgets::tokens::size::TOOL_BUTTON), (54.0, 44.0));
    assert_eq!((ecad_widgets::tokens::size::TOOL_ICON, ecad_widgets::tokens::size::TOOL_LABEL), (18.0, 10.0));
}

fn harness() -> Harness<'static, App> {
    common::harness(Opts::new().size(1920.0, 1080.0).chrome(false).app(new_app()))
}

#[test]
fn the_frame_shows_its_buttons_and_they_open_what_they_name() {
    let mut h = harness();
    for label in [title_bar::FILE_MENU, ribbon::SEARCH, "Agent access off", title_bar::HELP, status_bar::SAVE_STATE, status_bar::PAGE_WELL] {
        assert!(h.query_by_label_contains(label).is_some(), "{label}");
    }
    // A schematic page's tools are on the ribbon with their keys; a panel layout's are not.
    for label in ["Device (A)", "Wire (W)", "Cable (C)", "Text (T)", "Location (L)"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert!(h.query_by_label("Rail (I)").is_none(), "a panel layout's tools are in Panels");
    // No revision pill in the title bar; Checks is in the bottom bar.
    assert!(h.query_by_label_contains(title_bar::CHECKS_PILL).is_some());
    // View ▸ Panels ▸ Browser opens the Book; pressed again it closes.
    {
        use egui_kittest::kittest::NodeT;
        let heads: Vec<_> = h.query_all_by_label("Browser").map(|n| n.accesskit_node().id()).collect();
        h.get_by_label("View").click();
        h.run_steps(3);
        let button = |h: &Harness<'static, App>| {
            h.query_all_by_label("Browser").find(|n| !heads.contains(&n.accesskit_node().id())).expect("View ▸ Panels ▸ Browser").rect().center()
        };
        let at = button(&h);
        crate::common::click(&mut h, at);
        assert!(h.state().card_is_open(Card::Browser) && h.state().shell.slots.and_then(|s| s.bodies[Card::Browser.index()]).is_some());
        let at = button(&h);
        crate::common::click(&mut h, at);
    }
    assert!(!h.state().card_is_open(Card::Browser));
    // The Device card starts open; its header closes it, pressed again it opens.
    let head =
        |h: &Harness<'static, App>| h.state().shell.slots.map(|s| s.card_heads[Card::Device.index()].center()).expect("the Device card's header");
    assert!(h.state().card_is_open(Card::Device) && h.state().shell_state().right_tab == RightTab::Device);
    let at = head(&h);
    crate::common::click(&mut h, at);
    h.run_steps(3);
    assert!(!h.state().card_is_open(Card::Device), "pressed: closed");
    let at = head(&h);
    crate::common::click(&mut h, at);
    h.run_steps(3);
    assert!(h.state().card_is_open(Card::Device), "pressed again: open");
    // The bottom bar's checks counter opens the Checks screen.
    h.get_by_label_contains(title_bar::CHECKS_PILL).click();
    h.run_steps(3);
    assert!(h.state().checks_shown() && h.state().shell_state().workspace == Workspace::Release);
}

#[test]
fn a_page_first_opens_with_the_sheet_fitted_24_px_inside_the_canvas() {
    let mut h = harness();
    let pages = doc(&mut h).page_order().to_vec();
    let Some(&first) = pages.first() else { return };
    h.state_mut().show_page(first).unwrap();
    h.run_steps(6);
    let main = h.state().shell.slots.map(|s| s.clear()).unwrap();
    let xf = h.state().cad.canvas.xf.unwrap();
    let d = h.state().cad.session.doc().unwrap();
    let mut b = cadcraft_engine::geom::Bounds2::default();
    for e in d.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::frames::LAYER) {
        b = b.union(&cadcraft_engine::doc::entity_bounds(d, e, 0));
    }
    assert!(!b.is_empty(), "the page has a frame");
    let r = Rect::from_two_pos(xf.to_screen(b.min), xf.to_screen(b.max));
    let margins = [r.left() - main.left(), main.right() - r.right(), r.top() - main.top(), main.bottom() - r.bottom()];
    assert!(margins.iter().all(|m| *m >= 23.0), "{margins:?}");
    assert!(margins.iter().any(|m| (*m - 24.0).abs() < 1.5), "it fits one way: {margins:?}");
}

/// Give the open project nine pages in three folders, as the board's book: Power (3 pages),
/// Control (2) and Terminals (4). Returns the pages in book order.
fn book_in_folders(h: &mut Harness<'static, App>) -> Vec<ecad_model::PageId> {
    let run = |h: &mut Harness<'static, App>, cmd: &str, params: serde_json::Value| {
        let v = h.state_mut().cad.session.execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
        h.run_steps(2);
        v
    };
    while doc(h).page_order().len() < 9 {
        let n = doc(h).page_order().len() + 1;
        run(h, "newpage", serde_json::json!({"title": format!("Terminals {n}")}));
    }
    let order = doc(h).page_order().to_vec();
    let mut at = 0;
    for (name, count) in [("Power", 3), ("Control", 2), ("Terminals", 4)] {
        let f = run(h, "newfolder", serde_json::json!({"name": name}));
        let folder = f["folder"].as_str().unwrap().to_string();
        for p in order.iter().skip(at).take(count) {
            run(h, "movepage", serde_json::json!({"page": p.hex(), "folder": folder}));
        }
        at += count;
    }
    h.run_steps(4);
    order
}

/// The well's two sides follow the page shown: the pages before it on the left of ‹, the pages
/// after it on the right of ›, and the page shown itself only at the centre.
#[test]
fn the_page_well_puts_earlier_pages_left_and_later_pages_right() {
    let mut h = harness();
    let order = book_in_folders(&mut h);
    let side = |h: &mut Harness<'static, App>, n: &str| {
        let prev = h.get_by_label(status_bar::PREV_PAGE).rect().left();
        let next = h.get_by_label(status_bar::NEXT_GROUP).rect().right();
        h.query_by_label(&format!("Page {n}")).map(|b| {
            if b.rect().right() <= prev {
                "left"
            } else if b.rect().left() >= next {
                "right"
            } else {
                "centre"
            }
        })
    };
    h.state_mut().show_page(order[1]).unwrap();
    h.run_steps(4);
    assert_eq!((side(&mut h, "1"), side(&mut h, "2"), side(&mut h, "3")), (Some("left"), None, Some("right")));
    // Moving on one page moves page 2 to the left and leaves page 3 only at the centre.
    h.get_by_label(status_bar::NEXT_PAGE).click();
    h.run_steps(4);
    assert_eq!(h.state().panel.active, Some(order[2]));
    assert_eq!((side(&mut h, "1"), side(&mut h, "2"), side(&mut h, "3")), (Some("left"), Some("left"), None));
}

#[test]
fn the_page_well_opens_the_shown_pages_group_and_folds_the_others() {
    let mut h = harness();
    let order = book_in_folders(&mut h);
    h.state_mut().show_page(order[1]).unwrap();
    h.run_steps(4);
    let groups: Vec<(String, usize)> = h.state().shell.well.groups.iter().map(|g| (g.name.clone(), g.pages.len())).collect();
    assert_eq!(groups, [("Power".to_string(), 3), ("Control".to_string(), 2), ("Terminals".to_string(), 4)]);
    // The shown page's group lists its other pages; the others fold to a chip with their count.
    assert!(h.query_by_label("Page 1").is_some() && h.query_by_label("Page 3").is_some());
    assert!(h.query_by_label("Group Control").is_some() && h.query_by_label("Group Terminals").is_some());
    assert!(h.query_by_label("Group Power").is_none(), "the open group is not folded");
    // › on a folded group opens it as well; » goes to the next group's first page.
    h.get_by_label("Group Control").click();
    h.run_steps(3);
    assert!(h.query_by_label("Group Control").is_none());
    h.get_by_label(status_bar::NEXT_GROUP).click();
    h.run_steps(4);
    assert_eq!(h.state().panel.active, Some(order[3]));
    // The page shown sits at the well's centre.
    let well = h.get_by_label(status_bar::PAGE_WELL).rect();
    let prev = h.get_by_label(status_bar::PREV_PAGE).rect();
    let next = h.get_by_label(status_bar::NEXT_PAGE).rect();
    assert!(((prev.right() + next.left()) / 2.0 - well.center().x).abs() < 1.0, "centred between ‹ and ›");
    // A page button's right-click opens the page wheel, as a page row in Book does.
    let at = h.get_by_label("Page 5").rect().center();
    for pressed in [true, false] {
        h.event(eframe::egui::Event::PointerMoved(at));
        h.event(eframe::egui::Event::PointerButton {
            pos: at,
            button: eframe::egui::PointerButton::Secondary,
            pressed,
            modifiers: eframe::egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    let t = h.state().wheel_target().cloned().expect("the page wheel");
    assert_eq!(t.kind, ecad_electrical::devices::kinds::ObjectKind::PageRow);
    assert_eq!(t.page, Some(order[4]));
}

/// The main window at 1920 × 1080 (written only when `ECAD_TESTER_SHOTS` names a
/// folder and a wgpu adapter exists; nothing is asserted about the pictures): the start, then the
/// demo project with a page open in the well.
#[test]
fn screenshots_of_the_window_on_start_and_with_the_inspector() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let dir = std::env::temp_dir().join(format!("ecad-uiv3-shots-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    // The whole window, as the app's root `Ui` (the harness keeps an 8 px margin round its own).
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .renderer(crate::canvas::mouse::Collect(deltas.clone()))
        .build_ui_state(
            |ui, t: &mut App| {
                let r = ui.ctx().content_rect();
                ui.scope_builder(eframe::egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.set_clip_rect(r);
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                });
            },
            new_app(),
        );
    h.run_steps(6);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-1.01-start.png"));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = book_in_folders(&mut h);
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.run_steps(8);
    h.state_mut().fit_sheet();
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-1.01-ours.png"));
    // The inspector open beside its rail, on Device.
    h.state_mut().open_inspector(RightTab::Device);
    h.run_steps(4);
    h.state_mut().fit_sheet();
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-1.01-r2-right.png"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Opening a saved project from inside the running app, by clicks, from Project: the project
/// menu's Open, then the file in the Open dialog's list. The project opens on Draw.
#[test]
fn opening_a_project_by_clicks_from_project_lands_on_draw() {
    use crate::pages::project_panel::{click, project_menu};
    let dir = std::env::temp_dir().join(format!("ecad-app-click-open-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("clicked.ecad");
    let mut h = harness();
    h.state_mut().files.list_projects = |folder| {
        let mut v: Vec<String> = std::fs::read_dir(folder)
            .map(|r| r.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".ecad")).collect())
            .unwrap_or_default();
        v.sort();
        v
    };
    h.state_mut().save_as(&path.to_string_lossy()).unwrap();
    h.run_steps(3);
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(3);
    assert_eq!(h.state().shell_state().workspace, Workspace::Devices);
    project_menu(&mut h, title_bar::OPEN);
    h.run_steps(3);
    h.state_mut().set_dialog_path(&format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR));
    h.run_steps(3);
    click(&mut h, "ecad.file.pick.clicked.ecad");
    h.run_steps(5);
    assert!(h.state().dialog().is_none() && h.state().project_open());
    assert_eq!(h.state().shell_state().workspace, Workspace::Draw);
    let _ = std::fs::remove_dir_all(&dir);
}
