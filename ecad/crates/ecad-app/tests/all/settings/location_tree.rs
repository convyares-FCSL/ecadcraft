//! Devices ▸ Structure as a tree: entries fold with their counts, and are added, moved, merged and removed by the keyboard,
//! the row menu and by dragging, each as one undo step; the list a location is picked from anywhere follows the same tree.

use ecad_app::shell::app::App;
use ecad_electrical::locations::designations::{self, Aspect};
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Collect, Deltas, shot};
use crate::common::ById;
use crate::pages::project_panel::{doc, rev3_app};

type H = Harness<'static, App>;

fn window(deltas: Deltas) -> H {
    let app = |ui: &mut eframe::egui::Ui, t: &mut App| {
        let r = ui.ctx().content_rect();
        ui.scope_builder(eframe::egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        });
    };
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .renderer(Collect(deltas))
        .build_ui_state(app, rev3_app());
    h.run_steps(5);
    h
}

fn ok(h: &mut H, line: &str) {
    let e = h.state_mut().submit_command(line);
    assert!(e.is_none(), "{line}: {e:?}");
    h.run_steps(2);
}

/// A project with these locations, Devices ▸ Structure shown.
fn with(codes: &[&str]) -> H {
    let mut h = window(Deltas::default());
    add(&mut h, codes);
    h.state_mut().open_structure(None);
    h.run_steps(4);
    h
}

fn add(h: &mut H, codes: &[&str]) {
    for code in codes {
        ok(h, &format!(r#"designationadd {{"aspect": "location", "code": "{code}"}}"#));
    }
}

/// The locations of the project, in the list's order.
fn listed(h: &mut H) -> Vec<String> {
    designations::entries(&doc(h), Aspect::Location).into_iter().map(|e| e.designation).collect()
}

/// What each row shown says, and where it is.
fn rows(h: &H) -> Vec<(String, eframe::egui::Rect)> {
    h.query_all_by_role(Role::Row).filter_map(|n| Some((n.accesskit_node().label()?, n.rect()))).collect()
}

/// The locations shown, by their full designations.
fn shown(h: &H) -> Vec<String> {
    let first = |l: &str| l.split(", ").next().unwrap_or_default().to_string();
    rows(h).iter().map(|(l, _)| first(l)).filter(|l| l.starts_with('+')).collect()
}

fn row(h: &H, name: &str) -> (String, eframe::egui::Rect) {
    let all = rows(h);
    all.iter().find(|(l, _)| l.split(", ").next() == Some(name)).cloned().unwrap_or_else(|| panic!("no row {name}: {all:?}"))
}

/// Click the row's Devices cell: the row is picked and the table has the keyboard.
fn pick(h: &mut H, name: &str) {
    let r = row(h, name).1;
    let head = h.query_all_by_label("Devices").map(|n| n.rect()).find(|x| r.x_range().contains(x.center().x) && x.bottom() <= r.top() + 1.0);
    let x = head.map_or(r.center().x, |x| x.center().x);
    click(h, Pos2::new(x, r.center().y));
}

fn click(h: &mut H, at: Pos2) {
    press(h, at, true);
    press(h, at, false);
    h.run_steps(3);
}

fn press(h: &mut H, pos: Pos2, pressed: bool) {
    h.hover_at(pos);
    h.event(eframe::egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run_steps(1);
}

fn drag(h: &mut H, from: Pos2, to: Pos2) {
    press(h, from, true);
    for t in [0.3, 0.7, 1.0] {
        h.hover_at(from + (to - from) * t);
        h.run_steps(1);
    }
    press(h, to, false);
    h.run_steps(4);
}

fn key(h: &mut H, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(4);
}

/// Pick `item` in the menu of row `name`, opened by a right-click.
fn menu(h: &mut H, name: &str, item: &str) {
    let r = row(h, name).1;
    let at = Pos2::new(r.left() + 30.0, r.center().y);
    h.hover_at(at);
    for pressed in [true, false] {
        h.event(eframe::egui::Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
    h.get_by_label(item).click();
    h.run_steps(4);
}

/// Put a coil at `code`, in this order down the page.
fn device_at(h: &mut H, n: i32, code: &str) {
    let before: Vec<_> = doc(h).devices().keys().copied().collect();
    ok(h, &format!(r#"place {{"symbol": "coil", "at": [{}, 150]}}"#, 40 + 30 * n));
    let c = *doc(h).devices().keys().find(|k| !before.contains(k)).expect("the device placed");
    ok(h, &format!(r#"setlocation {{"device": "{}", "value": "{code}"}}"#, c.hex()));
}

/// An entry folds away what is under it, and its count then tells what is at it from what is under it.
#[test]
fn a_folded_entry_counts_what_is_under_it_apart() {
    let mut h = with(&["+SITE+ROOM+CP1", "+SITE+YARD"]);
    device_at(&mut h, 0, "+SITE");
    device_at(&mut h, 1, "+SITE+ROOM+CP1");
    device_at(&mut h, 2, "+SITE+ROOM+CP1");
    h.run_steps(4);
    assert_eq!(shown(&h), ["+SITE", "+SITE+ROOM", "+SITE+ROOM+CP1", "+SITE+YARD"]);
    let open = row(&h, "+SITE").0;
    assert!(open.contains(", 1, "), "one device at the entry itself: {open}");
    pick(&mut h, "+SITE");
    key(&mut h, Modifiers::NONE, Key::ArrowLeft);
    assert_eq!(shown(&h), ["+SITE"], "folded by the keyboard");
    let folded = row(&h, "+SITE").0;
    assert!(folded.contains("1 + 2") && folded.contains("Here and under it"), "one here and two under it: {folded}");
    // A search finds what is folded away.
    h.get_by_label("Filter locations").focus();
    h.run_steps(1);
    h.get_by_label("Filter locations").type_text("cp1");
    h.run_steps(3);
    assert_eq!(shown(&h), ["+SITE", "+SITE+ROOM", "+SITE+ROOM+CP1"], "found with the entries it is in");
}

/// Alt+Right puts the picked entry under the one above it and Alt+Left moves it up again, each one undo step that takes what
/// is under it along; the entry stays picked. In the list they move the entry and never go back a page.
#[test]
fn alt_left_and_right_move_the_picked_entry() {
    let mut h = with(&["+A", "+B+X", "+C"]);
    pick(&mut h, "+B");
    key(&mut h, Modifiers::ALT, Key::ArrowRight);
    assert_eq!(listed(&mut h), ["+A", "+A+B", "+A+B+X", "+C"]);
    assert!(h.state().structure_shown());
    assert_eq!(ecad_widgets::live::last(&h.ctx).as_deref(), Some("Now +A+B"));
    // Nothing above it to go under: said, and nothing moves.
    key(&mut h, Modifiers::ALT, Key::ArrowRight);
    assert_eq!(h.state().shell.structure.refusal(), Some("No entry beside it stands above it."));
    key(&mut h, Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(listed(&mut h), ["+A", "+B", "+B+X", "+C"]);
    key(&mut h, Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(h.state().shell.structure.refusal(), Some("Already at the top level"));
    assert!(h.state().structure_shown(), "the key is the list's, also when it can do nothing");
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(listed(&mut h), ["+A", "+A+B", "+A+B+X", "+C"], "one step back");
}

/// A row dropped on another goes under it, and dropped on the titles goes to the top level; dropped on an entry of its own
/// branch nothing happens.
#[test]
fn a_row_is_dropped_on_another_or_at_the_top() {
    let mut h = with(&["+A", "+B+X"]);
    let at = |h: &H, name: &str| Pos2::new(row(h, name).1.left() + 60.0, row(h, name).1.center().y);
    let (from, to) = (at(&h, "+B"), at(&h, "+A"));
    drag(&mut h, from, to);
    assert_eq!(listed(&mut h), ["+A", "+A+B", "+A+B+X"]);
    let (from, to) = (at(&h, "+A"), at(&h, "+A+B+X"));
    drag(&mut h, from, to);
    assert_eq!(listed(&mut h), ["+A", "+A+B", "+A+B+X"], "not into itself");
    let from = at(&h, "+A+B+X");
    let titles = Pos2::new(from.x, row(&h, "+A").1.top() - 8.0);
    drag(&mut h, from, titles);
    assert_eq!(listed(&mut h), ["+A", "+A+B", "+X"]);
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(listed(&mut h), ["+A", "+A+B", "+A+B+X"]);
}

/// The Menu key opens the row's menu and the arrows and Enter pick from it: a new entry goes under the picked one, and
/// Alt+Insert adds one beside it.
#[test]
fn entries_are_added_under_and_beside_by_the_keyboard() {
    let mut h = with(&["+A+X"]);
    pick(&mut h, "+A+X");
    key(&mut h, Modifiers::SHIFT, Key::F10);
    assert!(h.get_by_label("Add under this").is_focused(), "the menu has the keyboard");
    assert!(h.query_by_label("Move up a level").is_some() && h.query_by_label("Move under the one above").is_some());
    key(&mut h, Modifiers::NONE, Key::ArrowDown);
    assert!(h.get_by_label("Add beside this").is_focused());
    key(&mut h, Modifiers::NONE, Key::ArrowUp);
    key(&mut h, Modifiers::NONE, Key::Enter);
    h.get_by_id("ecad.structure.entry").type_text("+U");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(listed(&mut h), ["+A", "+A+X", "+A+X+U"]);
    // The new entry is picked and the list has the keyboard.
    key(&mut h, Modifiers::ALT, Key::Insert);
    h.get_by_id("ecad.structure.entry").type_text("+V");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(listed(&mut h), ["+A", "+A+X", "+A+X+U", "+A+X+V"]);
}

/// Move to… and Merge into… pick the entry from the same searched tree, where part of any level finds it and each row reads
/// in full.
#[test]
fn an_entry_is_moved_and_merged_by_picking_from_the_tree() {
    let mut h = with(&["+EAST+CP1", "+WEST+CP1", "+T"]);
    menu(&mut h, "+T", "Move to…");
    let place = "ecad.structure.place.find";
    assert!(h.get_by_id(place).is_focused());
    h.get_by_id(place).type_text("cp1");
    h.run_steps(3);
    let options: Vec<String> = h.query_all_by_role(Role::ListBoxOption).filter_map(|n| n.accesskit_node().label()).collect();
    assert_eq!(options, ["+EAST", "+EAST+CP1", "+WEST", "+WEST+CP1"], "both, each with the room it is in");
    // The keys start on the first found; two down is the other +CP1.
    key(&mut h, Modifiers::NONE, Key::ArrowDown);
    key(&mut h, Modifiers::NONE, Key::ArrowDown);
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(listed(&mut h), ["+EAST", "+EAST+CP1", "+WEST", "+WEST+CP1", "+WEST+CP1+T"]);
    menu(&mut h, "+WEST", "Merge into…");
    h.get_by_id(place).type_text("east");
    h.run_steps(3);
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(listed(&mut h), ["+EAST", "+EAST+CP1", "+EAST+CP1+T"]);
    assert!(h.query_by_label("Merged with it: +WEST+CP1 → +EAST+CP1").is_some(), "the pair under them is said");
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(listed(&mut h).len(), 5, "one step");
}

/// Delete on an entry with others under it asks once, naming how many go; an entry used anywhere under it stays, with where
/// it is used.
#[test]
fn removing_a_branch_asks_once_and_a_used_one_stays() {
    let mut h = with(&["+A+X", "+A+Y", "+B"]);
    pick(&mut h, "+A");
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert!(h.query_by_label("Remove +A and the 2 entries under it? No device or page uses them.").is_some());
    assert_eq!(listed(&mut h).len(), 4, "nothing is gone yet");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(listed(&mut h), ["+B"]);
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(listed(&mut h).len(), 4, "one step");
    // One with nothing under it goes at once.
    pick(&mut h, "+B");
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(listed(&mut h), ["+A", "+A+X", "+A+Y"]);
    ok(&mut h, r#"designationadd {"aspect": "location", "code": "+B"}"#);
    device_at(&mut h, 0, "+A+X");
    pick(&mut h, "+A");
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(listed(&mut h).len(), 4);
    let why = ecad_widgets::live::last(&h.ctx).expect("why it stays");
    assert!(why.contains("Here and under it") && why.contains("1 device"), "{why}");
}

/// A code typed in the tree changes that level only.
#[test]
fn a_code_typed_in_its_cell_changes_that_level() {
    let mut h = with(&["+A+X+Q", "+B"]);
    pick(&mut h, "+A+X");
    let r = row(&h, "+A+X").1;
    click(&mut h, Pos2::new(r.left() + 70.0, r.center().y));
    key(&mut h, Modifiers::NONE, Key::F2);
    key(&mut h, Modifiers::COMMAND, Key::A);
    h.event(eframe::egui::Event::Text("+W".into()));
    h.run_steps(1);
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(listed(&mut h), ["+A", "+A+W", "+A+W+Q", "+B"]);
}

/// A thousand entries: only the rows in view are drawn, and nothing is built or laid out again while nothing changes.
#[test]
fn a_thousand_entries_are_laid_out_once() {
    let mut h = window(Deltas::default());
    let path = |r: usize, c: usize| format!("+R{r}+CP{c}");
    ok(&mut h, r#"designationadd {"aspect": "location", "code": "+R1"}"#);
    for r in 1..=40 {
        for c in 1..=24 {
            let e = h.state_mut().submit_command(&format!(r#"designationadd {{"aspect": "location", "code": "{}"}}"#, path(r, c)));
            assert!(e.is_none(), "{e:?}");
        }
    }
    h.state_mut().open_structure(None);
    h.run_steps(5);
    let work = |h: &H| {
        let t = h.state().shell.structure.table(Aspect::Location);
        (t.view.builds, t.view.layouts)
    };
    assert_eq!(h.state().shell.structure.entries(Aspect::Location).len(), 1000);
    assert!(h.state().shell.structure.table(Aspect::Location).rows_drawn < 100, "only the rows in view");
    let before = work(&h);
    for n in 0..30 {
        h.hover_at(Pos2::new(300.0, 300.0 + 10.0 * n as f32));
        h.run_steps(1);
    }
    assert_eq!(work(&h), before, "moving the pointer lays nothing out again");
}

/// The Location box's list on a device tells two cabinets of one code apart by their rooms, and a path that is not there yet
/// is offered and adds its levels.
#[test]
fn a_device_picks_its_location_from_the_same_tree() {
    let mut h = window(Deltas::default());
    add(&mut h, &["+EAST+CP1", "+WEST+CP1"]);
    device_at(&mut h, 0, "+EAST+CP1");
    let device = *doc(&mut h).devices().keys().next().unwrap();
    let is = |h: &mut H| ecad_electrical::locations::resolve(&doc(h), device).value;
    let list = |h: &mut H, typed: &str| {
        open_location_list(h, device);
        h.get_by_id("ecad.props.device.location.find").type_text(typed);
        h.run_steps(3);
    };
    list(&mut h, "cp1");
    h.get_by_label("+WEST+CP1").click();
    h.run_steps(5);
    assert_eq!(is(&mut h).as_deref(), Some("+WEST+CP1"));
    list(&mut h, "+WEST+CP9");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(is(&mut h).as_deref(), Some("+WEST+CP9"));
}

fn open_location_list(h: &mut H, device: ecad_model::DeviceId) {
    let rep = doc(h).representations().iter().find(|(_, r)| r.subject == ecad_model::Subject::Device(device)).map(|(id, _)| *id);
    h.state_mut().goto_symbols(&[rep.expect("its symbol")]).unwrap();
    h.state_mut().open_inspector(ecad_app::shell::RightTab::Device);
    h.run_steps(6);
    let field = h.get_by_id("ecad.props.device.location").rect();
    let off = |n: &egui_kittest::Node<'_>| (n.rect().center().y - field.center().y).abs();
    h.query_all_by_label("Choose").min_by(|a, b| off(a).total_cmp(&off(b))).expect("the Location chevron").click();
    h.run_steps(4);
}

/// A cable's end is planned from the same tree: a path that is not there yet adds its levels, and the first row plans none.
#[test]
fn a_cables_end_is_planned_from_the_same_tree() {
    use ecad_electrical::cables::{Side, planned};
    let (_tmp, mut h) = crate::wires::volt_drop::demo(Deltas::default());
    let k = crate::cables::custom::at_w01(&mut h);
    let end = "ecad.project.detail.cable.end.to.location";
    let open = |h: &mut H| {
        h.get_by_id(end).scroll_to_me();
        h.run_steps(4);
        h.get_by_id(end).click();
        h.run_steps(6);
    };
    open(&mut h);
    h.get_by_id(&format!("{end}.find")).type_text("+YARD+PIT");
    h.run_steps(3);
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(planned(&doc(&mut h), k, Side::To, Aspect::Location).as_deref(), Some("+YARD+PIT"));
    open(&mut h);
    let none = h.query_all_by_role(Role::ListBoxOption).next().expect("the first row");
    none.click();
    h.run_steps(5);
    assert_eq!(planned(&doc(&mut h), k, Side::To, Aspect::Location), None);
}

/// The pictures, when a folder is named for them; nothing is asserted about them.
#[test]
fn look_check_the_location_tree() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas = Deltas::default();
    let mut h = window(deltas.clone());
    add(&mut h, &["+SITE+PLANT+CP1", "+SITE+PLANT+CP2", "+SITE+PLANT+CP10", "+SITE+YARD+CP1", "+SITE+YARD+JB1", "+SITE+OFFICE"]);
    ok(&mut h, r#"designationedit {"aspect": "location", "code": "+SITE", "description": "Filling station"}"#);
    ok(&mut h, r#"designationedit {"aspect": "location", "code": "+PLANT", "description": "Plant room"}"#);
    ok(&mut h, r#"designationedit {"aspect": "location", "code": "+YARD", "description": "Outside"}"#);
    ok(&mut h, r#"designationedit {"aspect": "location", "code": "+SITE+PLANT+CP1", "description": "Main cabinet"}"#);
    ok(&mut h, r#"designationedit {"aspect": "location", "code": "+SITE+YARD+CP1", "description": "Pump cabinet"}"#);
    ok(&mut h, r#"designationadd {"aspect": "function", "code": "=FILL=PUMP"}"#);
    for (n, code) in ["+SITE+PLANT+CP1", "+SITE+PLANT+CP1", "+SITE+PLANT+CP2", "+SITE+YARD+CP1", "+SITE+YARD+JB1", "+SITE+YARD"].iter().enumerate() {
        device_at(&mut h, n as i32, code);
    }
    h.state_mut().open_structure(None);
    h.run_steps(5);
    pick(&mut h, "+SITE+YARD");
    key(&mut h, Modifiers::NONE, Key::ArrowLeft);
    h.run_steps(30);
    let _ = shot(&h, &deltas, &out.join("tree-1-folded.png"));
    pick(&mut h, "+SITE+PLANT+CP2");
    key(&mut h, Modifiers::SHIFT, Key::F10);
    h.run_steps(30);
    let _ = shot(&h, &deltas, &out.join("tree-2-menu.png"));
    key(&mut h, Modifiers::NONE, Key::Escape);
    menu(&mut h, "+SITE+PLANT+CP2", "Move to…");
    h.run_steps(30);
    let _ = shot(&h, &deltas, &out.join("tree-3-move-to.png"));
    key(&mut h, Modifiers::NONE, Key::Escape);
    let (from, to) = (row(&h, "+SITE+PLANT+CP2").1, row(&h, "+SITE+YARD").1);
    press(&mut h, Pos2::new(from.left() + 60.0, from.center().y), true);
    for x in [70.0, 90.0, 100.0] {
        h.hover_at(Pos2::new(to.left() + x, to.center().y));
        h.run_steps(1);
    }
    h.run_steps(30);
    let _ = shot(&h, &deltas, &out.join("tree-4-drag.png"));
    key(&mut h, Modifiers::NONE, Key::Escape);
    press(&mut h, to.center(), false);
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.run_steps(4);
    let device = *doc(&mut h).devices().keys().next().unwrap();
    open_location_list(&mut h, device);
    h.get_by_id("ecad.props.device.location.find").type_text("cp1");
    h.run_steps(4);
    h.run_steps(30);
    let _ = shot(&h, &deltas, &out.join("tree-5-chooser.png"));
    let deltas = Deltas::default();
    let mut h = window(deltas.clone());
    add(&mut h, &["+CP1", "+CP2", "+FIELD"]);
    device_at(&mut h, 0, "+CP1");
    device_at(&mut h, 1, "+CP2");
    h.state_mut().open_structure(None);
    h.run_steps(5);
    pick(&mut h, "+CP1");
    h.run_steps(30);
    let _ = shot(&h, &deltas, &out.join("tree-6-flat.png"));
}
