//! The left cards (they float over the drawing and stay open until closed), Book's
//! thumbnails, ticks and footer, Devices' grouping with "Not on a page yet" first, History's
//! sections, the page well's hover preview, and the screenshots.

use crate::common::{self, Opts};
use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::pages::project_panel;
use ecad_app::shell::app::App;
use ecad_app::shell::state::{LeftTab, ShellState};
use ecad_app::shell::{layout, left};
use eframe::egui::{self, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn at(state: &ShellState) -> layout::Slots {
    layout::layout(Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0)), state)
}

#[test]
fn every_left_card_floats_over_the_drawing_which_never_moves_for_it() {
    let closed = at(&ShellState::default());
    for tab in LeftTab::ALL {
        let mut s = ShellState::default();
        let places = s.cards.clone();
        s.card_open.open(ecad_app::shell::cards::Card::of_left(tab), &places);
        let open = at(&s);
        let card = open.bodies[ecad_app::shell::cards::Card::of_left(tab).index()].unwrap_or_else(|| panic!("{tab:?} is open"));
        assert!(open.panel_floats, "{tab:?} floats");
        assert!(open.main.contains_rect(card), "{tab:?} lies over the drawing");
        assert_eq!(open.main, closed.main, "{tab:?}: the drawing does not move");
        assert!(card.center().x < open.main.center().x, "{tab:?} at the left");
    }
}

fn harness() -> Harness<'static, App> {
    common::harness(Opts::new().size(1920.0, 1080.0).chrome(false).app(new_app()))
}

fn press(h: &mut Harness<'static, App>, at: egui::Pos2) {
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
}

#[test]
fn a_left_card_stays_open_while_drawing_and_closes_from_its_menu() {
    let mut h = harness();
    h.state_mut().toggle_panel(LeftTab::Devices);
    h.run_steps(3);
    assert!(h.state().shell.slots.is_some_and(|s| s.panel_floats), "Devices opens floating");
    // Just beside the card (in its shadow) is the page: a click there reaches it.
    let card = h.state().shell.slots.and_then(|s| s.bodies[ecad_app::shell::cards::Card::Devices.index()]).unwrap();
    let beside = pos2(card.right() + 4.0, card.center().y);
    assert!(h.state().over_shown_page(&h.ctx, beside), "the page starts at the card's edge");
    // A press on the drawing leaves it open.
    let main = h.state().shell.slots.map(|s| s.main).unwrap();
    press(&mut h, main.center() + vec2(200.0, 0.0));
    assert!(h.state().card_is_open(ecad_app::shell::cards::Card::Devices), "open until closed");
    // The card's "…" menu closes it.
    crate::pages::project_panel::close_left_card(&mut h);
    assert!(!h.state().card_is_open(ecad_app::shell::cards::Card::Devices));
}

/// Nine pages in three groups.
fn book(h: &mut Harness<'static, App>) -> Vec<ecad_model::PageId> {
    let run = |h: &mut Harness<'static, App>, cmd: &str, params: serde_json::Value| {
        let v = h.state_mut().cad.session.execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
        h.run_steps(2);
        v
    };
    let titles = [
        "Supply",
        "Motor control",
        "Field devices",
        "PLC inputs",
        "PLC outputs",
        "Terminal plan -X01",
        "Terminal plan -X02",
        "Cable list",
        "Parts list",
    ];
    while doc(h).page_order().len() < titles.len() {
        let n = doc(h).page_order().len();
        run(h, "newpage", serde_json::json!({"title": titles.get(n).copied().unwrap_or("Page")}));
    }
    let order = doc(h).page_order().to_vec();
    for (p, title) in order.iter().zip(titles) {
        run(h, "renamepage", serde_json::json!({"page": p.hex(), "title": title}));
    }
    let mut at = 0;
    for (name, count) in [("Power and control", 3), ("PLC", 2), ("Reports", 4)] {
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

#[test]
fn book_ticks_pages_apart_from_the_open_one_and_moves_them_to_a_group() {
    let mut h = harness();
    let order = book(&mut h);
    h.state_mut().show_page(order[1]).unwrap();
    h.state_mut().toggle_panel(LeftTab::Pages);
    h.run_steps(4);
    assert!(h.state().panel.thumbnails, "thumbnails by default");
    assert!(h.query_by_label(&project_panel::add_in_label("PLC")).is_some(), "each group has its +");
    // Ticking two pages leaves the open page as it was and shows the footer.
    h.get_by_label(&project_panel::pick_label("4")).click();
    h.run_steps(2);
    h.get_by_label(&project_panel::pick_label("5")).click();
    h.run_steps(3);
    assert_eq!(h.state().panel.picked.len(), 2);
    assert_eq!(h.state().panel.active, Some(order[1]), "ticking does not open a page");
    assert!(h.query_by_label_contains("2 pages selected").is_some() || h.query_by_label(project_panel::MOVE_TO_GROUP).is_some());
    assert!(h.query_by_label(project_panel::MOVE_TO_GROUP).is_some());
    // Move to group ▸ Reports moves both.
    h.get_by_label(project_panel::MOVE_TO_GROUP).click();
    h.run_steps(3);
    h.get_by_label("Reports").click();
    h.run_steps(4);
    let rows = h.state().panel.rows().to_vec();
    let folder_of = |p| rows.iter().find(|r| r.id == p).and_then(|r| r.folder);
    let reports = folder_of(order[8]);
    assert!(reports.is_some());
    for p in [order[3], order[4]] {
        assert_eq!(folder_of(p), reports, "moved into Reports");
    }
    // Clear empties the ticks; the list view switch works.
    let n = h.query_all_by_label(project_panel::CLEAR_PICKED).count();
    h.get_by_label(project_panel::CLEAR_PICKED).click();
    h.run_steps(2);
    assert!(h.state().panel.picked.is_empty(), "{n} {:?}", h.get_by_label(project_panel::CLEAR_PICKED).rect());
    h.get_by_label(left::BOOK_LIST).click();
    h.run_steps(2);
    assert!(!h.state().panel.thumbnails);
}

#[test]
fn devices_groups_by_location_with_not_on_a_page_yet_first() {
    let mut h = harness();
    crate::pages::project_panel::ok(&mut h, r#"place {"symbol":"coil","at":[50,50],"tag":"-K1"}"#);
    h.state_mut().toggle_panel(LeftTab::Devices);
    h.run_steps(4);
    for g in ecad_app::devices::panel::Grouping::ALL {
        assert!(h.query_by_label(&format!("Group by {}", g.label())).is_some(), "{g:?}");
    }
    assert_eq!(h.state().panel.devices.grouping, ecad_app::devices::panel::Grouping::Location);
    assert!(h.query_all_by_label_contains("Device -K").count() > 0, "the device is listed");
    h.get_by_label("Group by Type").click();
    h.run_steps(3);
    assert_eq!(h.state().panel.devices.grouping, ecad_app::devices::panel::Grouping::Type);
    assert!(h.query_by_label_contains("Group -K").is_some(), "grouped by its tag's letter");
}

/// Location groups by the location stored on the device. A
/// page's location proposes it at placement (taken by a new device), and a device placed with
/// `location: keep` stays under No location until it is given one.
#[test]
fn devices_group_by_their_stored_location_not_their_page() {
    let mut h = harness();
    crate::pages::project_panel::ok(&mut h, r#"pageprops {"location":"+CAB1"}"#);
    crate::pages::project_panel::ok(&mut h, r#"place {"symbol":"coil","at":[50,50],"tag":"-K1","location":"keep"}"#);
    h.state_mut().toggle_panel(LeftTab::Devices);
    h.run_steps(4);
    assert!(h.query_by_label_contains("Group No location").is_some(), "unset: the page only proposes");
    let d = crate::pages::project_panel::doc(&mut h);
    let k = d.components_tagged("-K1")[0];
    crate::pages::project_panel::ok(&mut h, &format!(r#"setlocation {{"device":"{}","value":"+CAB1"}}"#, k.hex()));
    h.run_steps(4);
    assert!(h.query_by_label_contains("Group +CAB1").is_some(), "grouped under its stored location");
    assert!(h.query_by_label_contains("Group No location").is_none());
    // A device placed on the page takes its proposal.
    crate::pages::project_panel::ok(&mut h, r#"place {"symbol":"coil","at":[90,50],"tag":"-K2"}"#);
    h.run_steps(4);
    assert!(h.query_by_label_contains("Group No location").is_none(), "the new device took +CAB1");
}

/// A location group is its entry, not its code's text: renaming the location keeps the group,
/// folded as it was, under the new code.
#[test]
fn a_renamed_location_keeps_its_group_and_fold() {
    let mut h = harness();
    crate::pages::project_panel::ok(&mut h, r#"pageprops {"location":"+CAB1"}"#);
    crate::pages::project_panel::ok(&mut h, r#"place {"symbol":"coil","at":[50,50],"tag":"-K1"}"#);
    h.state_mut().toggle_panel(LeftTab::Devices);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Device -K01").count() > 0, "listed under +CAB1");
    h.get_by_label_contains("Group +CAB1").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains("Device -K01").count(), 0, "folded");
    crate::pages::project_panel::ok(&mut h, r#"designationedit {"aspect":"location","code":"+CAB1","to":"+CAB9"}"#);
    h.run_steps(4);
    assert!(h.query_by_label_contains("Group +CAB9").is_some(), "the group shows the new code");
    assert_eq!(h.query_all_by_label_contains("Device -K01").count(), 0, "and stays folded");
}

/// "Not on a page yet" offers no drag while placing from the list has no
/// command; the line under it says so.
#[test]
fn not_on_a_page_yet_says_placing_is_not_available_yet() {
    assert!(!ecad_app::devices::panel::PLACE_LATER.to_lowercase().contains("drag"));
    assert!(ecad_app::devices::panel::PLACE_LATER.contains("not available yet"));
}

/// Changes shows the first few, then "Show n earlier changes", so Versions stays
/// in view.
#[test]
fn history_shows_a_few_changes_then_the_rest_on_request() {
    let mut h = harness();
    for i in 0..12 {
        let y = 150 + 10 * i;
        crate::pages::project_panel::ok(&mut h, &format!(r#"wire {{"points":[[0,{y}],[30,{y}]]}}"#));
    }
    h.state_mut().toggle_panel(LeftTab::History);
    h.run_steps(4);
    assert_eq!(h.query_all_by_label_contains("Step ").count(), ecad_app::history::panel::FIRST_CHANGES);
    h.get_by_label(ecad_app::history::panel::EARLIER).click();
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("Step ").count() > ecad_app::history::panel::FIRST_CHANGES);
}

#[test]
fn history_shows_the_revision_branches_changes_and_versions() {
    let mut h = harness();
    crate::pages::project_panel::ok(&mut h, r#"wire {"points":[[0,150],[30,150]]}"#);
    h.state_mut().toggle_panel(LeftTab::History);
    h.run_steps(4);
    for s in ["Section Branches", "Section Changes", "Section Revisions and checkpoints"] {
        assert!(h.query_by_label(s).is_some(), "{s}");
    }
    assert!(h.query_by_label("Branch main").is_some());
    assert!(h.query_all_by_label_contains("Step ").count() > 0, "the changes are listed");
    // Mark a checkpoint is in the History card's "…" menu.
    h.get_by_label("History card menu").click();
    h.run_steps(3);
    assert!(h.query_by_label(ecad_app::history::panel::NAME_THIS).is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    // Folding a section hides its rows.
    h.get_by_label("Section Changes").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains("Step ").count(), 0);
}

#[test]
fn hovering_a_page_in_the_well_shows_its_preview() {
    let mut h = harness();
    let order = book(&mut h);
    h.state_mut().show_page(order[1]).unwrap();
    h.run_steps(4);
    let at = h.get_by_label("Page 3").rect().center();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(3);
    let ctx = h.ctx.clone();
    let shown = ctx.memory(|m| m.areas().is_visible(&egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ecad.well.preview"))));
    assert!(shown, "the preview shows above the bar");
}

/// Boards 1.02, 1.03, 1.04 and 1.08 at 1920 × 1080 (written only when `ECAD_TESTER_SHOTS` names a
/// folder and a wgpu adapter exists; nothing is asserted about the pictures).
#[test]
fn screenshots_of_the_left_cards_and_the_well_preview() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let dir = std::env::temp_dir().join(format!("ecad-uiv3a-shots-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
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
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = book(&mut h);
    h.state_mut().show_page(order[1]).unwrap();
    h.run_steps(6);
    let shot = |h: &mut Harness<'static, App>, name: &str| {
        h.state_mut().fit_sheet();
        h.run_steps(4);
        let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
    };
    // Book, two pages ticked.
    h.state_mut().set_left_tab(LeftTab::Pages);
    h.state_mut().panel.picked.extend([order[3], order[4]]);
    h.run_steps(3);
    shot(&mut h, "uiv3-A-1.02-ours.png");
    h.state_mut().panel.picked.clear();
    // Devices.
    h.state_mut().set_left_tab(LeftTab::Devices);
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-A-1.03-ours.png"));
    // History.
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(4);
    shot(&mut h, "uiv3-A-1.04-ours.png");
    // The well's hover preview, another group opened, Book closed.
    h.state_mut().close_card(ecad_app::shell::cards::Card::History);
    h.run_steps(3);
    if h.query_by_label("Group PLC").is_some() {
        h.get_by_label("Group PLC").click();
        h.run_steps(3);
    }
    h.state_mut().fit_sheet();
    h.run_steps(3);
    let at = h.get_by_label("Page 5").rect().center();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-A-1.08-ours.png"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Auto-collapse goes by where a card sits, not which card it is: opening one folds the other unpinned cards in
/// its column; a card moved to the other column folds with its new neighbours; a pinned card stays open; a free
/// card folds nothing. Pins and the setting are in each card's header and "…" menu.
#[test]
fn opening_a_card_folds_its_unpinned_neighbours_in_the_column_it_is_in() {
    use ecad_app::shell::cards::{Card, Column, Drop};
    let mut h = harness();
    h.state_mut().open_card(Card::Browser);
    h.state_mut().open_card(Card::Devices);
    h.run_steps(3);
    assert!(h.state().card_is_open(Card::Devices) && !h.state().card_is_open(Card::Browser), "Devices folds Browser");
    assert!(h.state().shell.slots.is_some_and(|s| s.bodies[Card::Devices.index()].is_some()));
    // Browser pinned by its header's pin: opening History leaves it open and folds Devices.
    h.state_mut().open_card(Card::Browser);
    h.run_steps(3);
    h.get_by_label("Pin Browser").click();
    h.run_steps(2);
    h.state_mut().open_card(Card::History);
    h.run_steps(3);
    assert!(h.state().card_is_open(Card::Browser) && h.state().card_is_open(Card::History) && !h.state().card_is_open(Card::Devices));
    // Properties opened in its own column folds nothing on the left.
    h.state_mut().open_card(Card::Properties);
    assert!(h.state().card_is_open(Card::History), "another column");
    // Moved to the left column, Properties folds the unpinned cards there, whichever they are.
    let origin = eframe::egui::pos2(0.0, 0.0);
    h.state_mut().close_card(Card::Properties);
    h.state_mut().shell.state.cards.place(Card::Properties, Drop::Column(Column::Left, 0), origin);
    h.state_mut().open_card(Card::Properties);
    h.run_steps(3);
    assert!(!h.state().card_is_open(Card::History), "its new neighbour folds");
    assert!(h.state().card_is_open(Card::Browser), "pinned: stays open");
    // History moved free folds nothing when it opens.
    h.state_mut().shell.state.cards.place(Card::History, Drop::Free(eframe::egui::pos2(700.0, 300.0)), origin);
    h.state_mut().open_card(Card::History);
    assert!(h.state().card_is_open(Card::Properties), "a free card has no neighbours");
    // Typed: `ui.pin` pins a card, `ui.autocollapse off` stops the folding; a word that is neither is refused.
    h.state_mut().pin_command("ui.pin devices on");
    assert!(h.state().shell_state().card_open.is_pinned(Card::Devices));
    h.state_mut().auto_collapse_command("ui.autocollapse maybe");
    assert!(h.state().shell_state().card_open.auto_collapse, "refused: unchanged");
    h.state_mut().auto_collapse_command("ui.autocollapse off");
    h.state_mut().open_card(Card::Devices);
    h.state_mut().open_card(Card::Browser);
    assert!(h.state().card_is_open(Card::Properties) && h.state().card_is_open(Card::Devices), "nothing folds by itself");
}
