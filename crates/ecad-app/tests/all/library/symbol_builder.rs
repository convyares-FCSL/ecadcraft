//! In the app at 1920 × 1080: the symbol builder in the Library (its tools,
//! Details and Missing list, Save as version 1), the "Before saving" review in the drawer with a
//! clash (Update selected pre-selected), Make symbol from lines on a page with its offers, the
//! wheel's Edit and Make symbol slots, Update and Compare from Properties, and
//! screenshots (written only when `ECAD_TESTER_SHOTS` names a folder).

use crate::common::{ById, run};
use ecad_app::commands::actions::{self, Slot};
use ecad_app::library::builder::{self, Tool};
use ecad_app::library::draft::Picked;
use ecad_app::library::{browser, details, review};
use ecad_app::shell::Workspace;
use ecad_app::shell::app::App;
use ecad_canvas::doc::Handle;
use ecad_electrical::devices::kinds::ObjectKind;
use ecad_electrical::symbols;
use ecad_model::{DeviceId, Pt, RepresentationId, Subject};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::pages::project_panel::{doc, head, new_app};

pub(crate) type H = Harness<'static, App>;

/// Save to project, on the ribbon.
pub(crate) fn press_save(h: &mut H) {
    h.get_by_id(details::SAVE).click();
}

pub(crate) fn shell(deltas: Option<crate::canvas::mouse::Deltas>) -> H {
    let mut b =
        Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(vec2(1920.0, 1080.0)).with_step_dt(1.0 / 60.0);
    if let Some(d) = deltas {
        b = b.renderer(crate::canvas::mouse::Collect(d));
    }
    let mut h = b.build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        new_app(),
    );
    h.run_steps(5);
    h
}

/// The screen point of builder millimetre point (x, y).
fn mm(h: &H, x: f64, y: f64) -> Pos2 {
    let main = h.state().shell.slots.expect("laid out").main;
    h.state().library.builder.as_ref().expect("the builder").to_screen(main, Pt::new(x, y))
}

pub(crate) fn click_at(h: &mut H, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

fn click_mm(h: &mut H, x: f64, y: f64) {
    let at = mm(h, x, y);
    click_at(h, at);
}

fn key(h: &mut H, k: Key) {
    h.key_press_modifiers(Modifiers::NONE, k);
    h.run_steps(2);
}

fn type_text(h: &mut H, text: &str) {
    h.event(Event::Text(text.to_string()));
    h.run_steps(1);
}

fn tool(h: &mut H, t: Tool) {
    h.state_mut().library.builder.as_mut().expect("the builder").set_tool(t);
    h.run_steps(1);
}

/// Fill a Details field by its element name.
pub(crate) fn fill(h: &mut H, name: &str, text: &str) {
    h.get_by_id(name).click();
    h.run_steps(2);
    type_text(h, text);
    h.run_steps(1);
}

/// Draw a 10 × 20 mm box with two points (BN, BU) on its ends and a tag slot, by the tools.
fn draw_float(h: &mut H) {
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    h.run_steps(1);
    tool(h, Tool::Rectangle);
    click_mm(h, -5.0, -10.0);
    click_mm(h, 5.0, 10.0);
    tool(h, Tool::Line);
    click_mm(h, 0.0, 10.0);
    click_mm(h, 0.0, 15.0);
    key(h, Key::Escape);
    tool(h, Tool::Line);
    click_mm(h, 0.0, -10.0);
    click_mm(h, 0.0, -15.0);
    key(h, Key::Escape);
    tool(h, Tool::Point);
    click_mm(h, 0.0, 15.0);
    type_text(h, "BN");
    key(h, Key::Enter);
    click_mm(h, 0.0, -15.0);
    type_text(h, "BU");
    key(h, Key::Enter);
    tool(h, Tool::Slot);
    click_mm(h, 7.5, 2.5);
}

#[test]
fn new_symbol_opens_an_empty_builder_whose_missing_list_names_what_it_needs() {
    let mut h = shell(None);
    h.state_mut().new_symbol();
    h.run_steps(4);
    assert_eq!(h.state().shell_state().workspace, Workspace::Library);
    assert!(h.query_by_label(builder::EMPTY_HINT).is_some(), "the empty state's hint");
    let slots = h.state().shell.slots.unwrap();
    for name in ["Select (V)", "Line (D)", "Move (M)", "Text (T)", "Point (C)", "Slot (S)", "Origin (O)"] {
        assert!(h.query_all_by_label(name).any(|n| slots.ribbon.contains(n.rect().center())), "{name}");
    }
    assert_eq!(slots.right.width(), 380.0, "the builder's right panel is 380 px");
    assert_eq!(slots.main.left(), slots.ribbon.left(), "its tools are on the ribbon, and no bar stands at the left");
    assert!(slots.drawer.is_none(), "the drawer is closed while drawing");
    for item in ["name", "point", "prefix", "slot"] {
        assert!(h.query_by_id(&format!("library.details.missing.{item}")).is_some(), "Missing: {item}");
    }
    assert!(h.get_by_id(details::SAVE).accesskit_node().is_disabled(), "Save waits for the Missing list");
    // A point off the 5 mm grid is refused at the cursor, in the rules' words.
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    tool(&mut h, Tool::Point);
    click_mm(&mut h, 2.5, 0.0);
    let b = h.state().library.builder.as_ref().unwrap();
    assert_eq!(b.at_cursor.as_ref().map(|(w, _)| w.as_str()), Some("A point goes on the 5 mm grid."));
    assert!(b.draft.shape.points.is_empty());
}

#[test]
fn a_drawn_symbol_saves_as_version_1_and_the_browser_selects_it() {
    let mut h = shell(None);
    h.state_mut().new_symbol();
    h.run_steps(4);
    draw_float(&mut h);
    {
        let d = &h.state().library.builder.as_ref().unwrap().draft;
        assert_eq!(d.shape.graphics.len(), 3, "a box and two leads");
        assert_eq!(
            d.shape.points.iter().map(|p| (p.key.to_string(), p.label.as_deref())).collect::<Vec<_>>(),
            [("1".to_string(), Some("BN")), ("2".to_string(), Some("BU"))]
        );
        assert_eq!(d.shape.slots.first().map(|s| s.text.clone()), Some(ecad_model::SlotText::Tag));
    }
    fill(&mut h, details::NAME, "Float switch");
    fill(&mut h, details::KEY, "float1");
    fill(&mut h, details::PREFIX, "B");
    h.run_steps(2);
    fill(&mut h, details::LETTER_WORDS, "Sensors");
    h.run_steps(2);
    let before = head(&mut h);
    press_save(&mut h);
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1, "Save is one transaction");
    let d = doc(&mut h);
    let v = symbols::project::project_by_key(&d, "float1").expect("saved");
    assert_eq!(v.seq, 1);
    assert_eq!(ecad_electrical::devices::type_letters::words(&d, "B"), Some("Sensors"), "what its letter stands for");
    assert!(h.state().library.builder.is_none(), "back to the browser");
    assert_eq!(h.state().library.browser.selected, Some(browser::Tile::Project(v.lineage)));
    assert!(h.query_by_id(&browser::Tile::Project(v.lineage).name()).is_some(), "its tile");
    assert!(h.query_by_id(browser::PLACED_NEXT).is_some(), "Placed next");
    // It places from Ctrl+Space's search too.
    let (rows, _, _) = ecad_app::library::search::rows(Some(&d), &h.state().library.libraries.shelf, "float");
    assert!(rows.iter().any(|r| r.pick == ecad_app::library::search::Pick::Project("float1".into())));
}

/// The builder's draft, read.
fn draft(h: &H) -> &ecad_app::library::draft::Draft {
    &h.state().library.builder.as_ref().expect("the builder").draft
}

/// Each edit tool changes what is clicked and is one step to undo; one that can't says why at the cursor.
#[test]
fn the_edit_tools_trim_round_line_up_and_copy_what_is_drawn() {
    let mut h = shell(None);
    h.state_mut().new_symbol();
    h.run_steps(4);
    draw_float(&mut h);
    let line = |a: (f64, f64), b: (f64, f64)| ecad_model::Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) };
    let undo = |h: &mut H| assert!(h.state_mut().library.builder.as_mut().unwrap().draft.undo());
    tool(&mut h, Tool::Line);
    for (x, y) in [(-15.0, 0.0), (15.0, 0.0)] {
        click_mm(&mut h, x, y);
    }
    key(&mut h, Key::Escape);
    assert_eq!(draft(&h).shape.graphics.last(), Some(&line((-15.0, 0.0), (15.0, 0.0)).into()));
    // Trim takes off what is right of the box.
    tool(&mut h, Tool::Trim);
    click_mm(&mut h, 12.0, 0.0);
    assert_eq!(draft(&h).shape.graphics.last(), Some(&line((-15.0, 0.0), (5.0, 0.0)).into()));
    // A second line down from its left end, and the corner rounded.
    tool(&mut h, Tool::Line);
    for (x, y) in [(-15.0, 0.0), (-15.0, -10.0)] {
        click_mm(&mut h, x, y);
    }
    key(&mut h, Key::Escape);
    let before = draft(&h).shape.clone();
    for (t, arc) in [(Tool::Fillet, true), (Tool::Chamfer, false)] {
        tool(&mut h, t);
        click_mm(&mut h, -10.0, 0.0);
        click_mm(&mut h, -15.0, -5.0);
        type_text(&mut h, "2");
        key(&mut h, Key::Enter);
        let now = &draft(&h).shape.graphics;
        assert_eq!(now.len(), before.graphics.len() + 1, "{t:?}");
        assert_eq!(matches!(now.last().map(|g| &g.shape), Some(ecad_model::Primitive::Arc { .. })), arc, "{t:?}");
        undo(&mut h);
        assert_eq!(draft(&h).shape, before, "one step");
    }
    // The leg down from the line's left end, moved, turned and mirrored.
    let last = |h: &H| draft(h).shape.graphics.last().cloned();
    tool(&mut h, Tool::Move);
    click_mm(&mut h, -15.0, -5.0);
    click_mm(&mut h, -20.0, -5.0);
    assert_eq!(last(&h), Some(line((-20.0, 0.0), (-20.0, -10.0)).into()));
    tool(&mut h, Tool::Rotate);
    click_mm(&mut h, -20.0, -7.0);
    assert_eq!(last(&h), Some(line((-25.0, -5.0), (-15.0, -5.0)).into()));
    tool(&mut h, Tool::MirrorX);
    click_mm(&mut h, -17.0, -5.0);
    assert_eq!(last(&h), Some(line((-15.0, -5.0), (-25.0, -5.0)).into()));
    // Point 2 again to the right: a row of points numbers itself on.
    tool(&mut h, Tool::Array);
    click_mm(&mut h, 0.0, -15.0);
    // It asks as on a page: the type, the rows, the columns and how far apart.
    for answer in ["R", "1", "3", "5"] {
        type_text(&mut h, answer);
        key(&mut h, Key::Enter);
    }
    let at = |h: &H| draft(h).shape.points.iter().map(|p| (p.key.to_string(), p.at.x, p.at.y)).collect::<Vec<_>>();
    assert_eq!(at(&h)[1..], [("2".to_string(), 0.0, -15.0), ("3".to_string(), 5.0, -15.0), ("4".to_string(), 10.0, -15.0)]);
    // Lined up in a column with point 1; a second point on the first is refused.
    tool(&mut h, Tool::AlignColumn);
    click_mm(&mut h, 0.0, 15.0);
    click_mm(&mut h, 10.0, -15.0);
    assert!(h.state().library.builder.as_ref().unwrap().at_cursor.is_some(), "point 2 is there");
    assert_eq!(at(&h)[3].1, 10.0, "it stayed");
    // A text takes the height of another.
    let text = |s: &str, y: f64, height: f64| ecad_model::Primitive::Text {
        at: Pt::new(20.0, y),
        height,
        rotation: Default::default(),
        value: s.into(),
        halign: Default::default(),
        valign: Default::default(),
        width: None,
    };
    h.state_mut().library.builder.as_mut().unwrap().draft.shape.graphics.extend([text("Aa", 0.0, 2.5).into(), text("Bb", 10.0, 5.0).into()]);
    h.run_steps(2);
    tool(&mut h, Tool::Match);
    click_mm(&mut h, 21.0, 1.0);
    click_mm(&mut h, 21.0, 11.0);
    assert_eq!(draft(&h).shape.graphics.last(), Some(&text("Bb", 10.0, 2.5).into()));
}

/// The builder with Modify's list open from the ribbon, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn a_picture_of_the_builders_modify_list() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = shell(Some(deltas.clone()));
    h.state_mut().new_symbol();
    h.run_steps(4);
    draw_float(&mut h);
    h.get_by_label("Modify group").click();
    h.run_steps(10);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("modify-builder.png"));
}

/// Type `n` as the wires point `key` takes, in Details.
fn point_takes(h: &mut H, key: &str, n: &str) {
    let id = format!("library.details.points.wires.{key}");
    h.get_by_id(&id).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    type_text(h, n);
    self::key(h, Key::Enter);
}

fn takes(h: &mut H, c: DeviceId, label: &str) -> usize {
    doc(h).connection_points_of(c).find(|(_, x)| x.label.as_deref() == Some(label)).unwrap().1.accepts.get()
}

/// How many wires a point takes is part of the symbol: each copy placed starts with it, a new version brings it to the
/// copies that had the old one, and a copy set by hand keeps its own.
#[test]
fn how_many_wires_a_point_takes_is_set_in_the_builder_and_goes_with_the_symbol() {
    let mut h = shell(None);
    let (reps, comps) = three_copies(&mut h);
    run(&mut h, "pointwires", json!({"device": comps[2].hex(), "point": "BU", "wires": 6}));
    let wires = doc(&mut h).wires().clone();
    h.state_mut().edit_placed(reps[1]).unwrap();
    h.run_steps(3);
    point_takes(&mut h, "2", "0");
    assert!(h.query_by_id(details::REFUSAL).is_some(), "no point takes none");
    point_takes(&mut h, "2", "4");
    assert!(h.query_by_id(details::REFUSAL).is_none());
    press_save(&mut h);
    h.run_steps(4);
    let rows = h.state().library.builder.as_ref().and_then(|b| b.review.clone()).expect("the review").rows;
    assert_eq!(rows.iter().map(|r| r.rep).collect::<Vec<_>>(), reps, "the copies are listed by page, then by tag");
    assert!(rows[0].line().contains("4 wires"), "the review says what changes: {:?}", rows[0].changes);
    assert!(rows[2].changes.is_empty(), "the copy set by hand keeps its own: {:?}", rows[2].changes);
    h.get_by_id(review::SAVE).click();
    h.run_steps(4);
    assert_eq!(comps.iter().map(|c| takes(&mut h, *c, "BU")).collect::<Vec<_>>(), [4, 4, 6]);
    assert_eq!(comps.iter().map(|c| takes(&mut h, *c, "BN")).collect::<Vec<_>>(), [2, 2, 2]);
    assert_eq!(*doc(&mut h).wires(), wires, "the wire on it stays as it was");
    let v = run(&mut h, "place", json!({"symbol": "float1", "at": [250.0, 100.0]}));
    let placed = DeviceId::from(u128::from_str_radix(v["device"].as_str().unwrap(), 16).unwrap());
    assert_eq!(takes(&mut h, placed, "BU"), 4);
    // Edited again for something else, it keeps the count.
    h.state_mut().edit_placed(reps[1]).unwrap();
    h.run_steps(3);
    assert_eq!(h.get_by_id("library.details.points.wires.2").accesskit_node().value().as_deref(), Some("4"));
}

/// Three float switches, the first wired on point 2.
fn three_copies(h: &mut H) -> (Vec<RepresentationId>, Vec<DeviceId>) {
    run(
        h,
        "symbolnew",
        json!({
            "name": "Float switch", "key": "float1",
            "graphics": [{"kind": "polyline", "vertices": [[-2.5, -7.5], [2.5, -7.5], [2.5, 7.5], [-2.5, 7.5]], "closed": true}],
            "points": [{"key": "1", "label": "BN", "at": [0, 10]}, {"key": "2", "label": "BU", "at": [0, -10]}],
            "slots": [{"text": "tag", "at": [5, 0]}],
            "defaults": {"prefix": "B", "description": "Float switch", "join": "device"},
        }),
    );
    let mut comps = Vec::new();
    for x in [100.0, 150.0, 200.0] {
        let v = run(h, "place", json!({"symbol": "float1", "at": [x, 100.0]}));
        comps.push(DeviceId::from(u128::from_str_radix(v["device"].as_str().unwrap(), 16).unwrap()));
    }
    // From point 2 of the first copy to point 1 of the second (a wire runs between two points).
    run(h, "wire", json!({"points": [[100.0, 90.0], [100.0, 70.0], [150.0, 70.0], [150.0, 110.0]]}));
    let d = doc(h);
    let reps = comps.iter().map(|c| d.representations_of(Subject::Device(*c)).next().unwrap().0).collect();
    (reps, comps)
}

#[test]
fn edit_symbol_reviews_every_copy_with_update_selected_when_one_clashes() {
    let mut h = shell(None);
    let (reps, _) = three_copies(&mut h);
    h.state_mut().edit_placed(reps[1]).unwrap();
    h.run_steps(3);
    assert!(h.query_by_id(builder::BACK).is_some(), "Back to the page");
    // Delete point 2 (wired on the first copy).
    h.state_mut().library.builder.as_mut().unwrap().draft.delete(Picked::Point(1));
    h.run_steps(2);
    press_save(&mut h);
    h.run_steps(4);
    let r = h.state().library.builder.as_ref().and_then(|b| b.review.clone()).expect("the review");
    assert_eq!(r.choice, review::Choice::Selected, "a clash pre-selects Update selected");
    assert!(r.header().ends_with("3 placed copies on 1 page · 1 would clash"), "{}", r.header());
    assert!(h.state().shell.slots.unwrap().drawer.is_some(), "the review opens the drawer");
    assert!(h.query_by_id(review::HEADER).is_some());
    let clash = format!("{}.row.{}.check", review::BODY, reps[0].hex());
    assert!(h.get_by_id(&clash).accesskit_node().is_disabled(), "a clashing row cannot be ticked");
    let before = head(&mut h);
    h.get_by_id(review::SAVE).click();
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    assert!(ecad_electrical::symbols::graphics::update_available(&d, reps[0]).is_some(), "the clashing copy keeps v1");
    assert!(ecad_electrical::symbols::graphics::update_available(&d, reps[1]).is_none(), "updated");
    assert!(h.state().library.builder.is_none());
}

#[test]
fn the_device_wheel_offers_edit_symbol_and_a_drawn_device_make_symbol() {
    let w = actions::wheel(ObjectKind::Device);
    assert_eq!(w[Slot::TopLeft.index()].map(|a| a.id), Some("symbol.edit"));
    assert_eq!(actions::wheel(ObjectKind::Mixed)[Slot::Right.index()].map(|a| a.id), Some("symbol.make"));
    let beside = |id: &str| actions::ALSO.iter().find(|(of, _)| *of == id).map(|(_, ids)| *ids).unwrap_or_default();
    assert!(beside("edit.rotate").contains(&"edit.mirror"), "Mirror is beside Rotate");
    let mut t = ecad_engine::pointer::kind::Target::new(ObjectKind::Device, [0.0, 0.0], "-A01");
    t.drawn = true;
    assert_eq!(actions::wheel_for(&t)[Slot::TopLeft.index()].map(|a| a.id), Some("symbol.make"));
}

fn lines(h: &mut H) -> Vec<Handle> {
    let mut out = Vec::new();
    for (a, b) in
        [((0.0, -10.0), (0.0, -5.0)), ((-5.0, -5.0), (5.0, -5.0)), ((5.0, -5.0), (5.0, 5.0)), ((5.0, 5.0), (-5.0, 5.0)), ((-5.0, 5.0), (-5.0, -5.0))]
    {
        let v = run(h, "line", json!({"points": [[a.0 + 300.0, a.1 + 100.0], [b.0 + 300.0, b.1 + 100.0]]}));
        out.push(Handle::parse_hex(v["handles"][0].as_str().unwrap_or_else(|| panic!("a handle: {v}"))).unwrap());
    }
    out
}

#[test]
fn make_symbol_from_lines_offers_points_and_replaces_the_drawing_on_save() {
    let mut h = shell(None);
    let hs = lines(&mut h);
    h.state_mut().cad.session.set_selection(hs.clone());
    h.state_mut().make_symbol(None).unwrap();
    h.run_steps(3);
    {
        let d = &h.state().library.builder.as_ref().unwrap().draft;
        assert_eq!(d.shape.graphics.len(), 5);
        assert_eq!(d.shape.offers.len(), 1, "the lead's free end is offered: {:?}", d.shape.offers);
        assert!(d.shape.points.is_empty(), "nothing applied until accepted");
    }
    assert!(h.query_by_id(details::REPLACE).is_some(), "the replace choice");
    h.get_by_id(details::ACCEPT_ALL).click();
    h.run_steps(2);
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    tool(&mut h, Tool::Slot);
    click_mm(&mut h, 7.5, 0.0);
    fill(&mut h, details::NAME, "Box");
    fill(&mut h, details::KEY, "box1");
    fill(&mut h, details::PREFIX, "A");
    h.run_steps(2);
    press_save(&mut h);
    h.run_steps(4);
    let d = doc(&mut h);
    let v = symbols::project::project_by_key(&d, "box1").expect("made");
    assert_eq!(d.items_using(v.id).len(), 1, "a device of it where the lines were");
    assert!(h.state().library.builder.is_none());
}

#[test]
fn make_symbol_on_a_drawn_device_promotes_it_keeping_its_ids_and_wires() {
    let mut h = shell(None);
    let mut hs = Vec::new();
    for (a, b) in [((0.0, 0.0), (10.0, 0.0)), ((10.0, 0.0), (10.0, 10.0))] {
        let v = run(&mut h, "line", json!({"points": [[a.0 + 100.0, a.1 + 100.0], [b.0 + 100.0, b.1 + 100.0]]}));
        hs.push(v["handles"][0].as_str().unwrap().to_string());
    }
    let v = run(&mut h, "convertcomponent", json!({"handles": hs}));
    let c = DeviceId::from(u128::from_str_radix(v["device"].as_str().unwrap(), 16).unwrap());
    for (at, label) in [([100, 100], "A1"), ([110, 110], "A2")] {
        run(&mut h, "addconnectionpoint", json!({"handle": hs[0], "at": at, "label": label}));
    }
    let w = crate::common::wire_pp(h.state_mut(), &[(100.0, 100.0), (100.0, 80.0)]);
    h.run_steps(2);
    let mut t = ecad_engine::pointer::kind::Target::new(ObjectKind::Device, [100.0, 100.0], "device");
    t.component = Some(c);
    t.drawn = true;
    h.state_mut().make_symbol(Some(&t)).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().library.builder.as_ref().unwrap().draft.shape.points.len(), 2, "its points come with it");
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    tool(&mut h, Tool::Slot);
    click_mm(&mut h, -10.0, 5.0);
    fill(&mut h, details::NAME, "Mine");
    fill(&mut h, details::KEY, "mine");
    fill(&mut h, details::PREFIX, "A");
    h.run_steps(2);
    press_save(&mut h);
    h.run_steps(4);
    assert!(h.state().library.builder.is_none(), "saved: {:?}", h.state().library.builder.as_ref().and_then(|b| b.refusal.clone()));
    let d = doc(&mut h);
    let (_, rep) = d.representations_of(Subject::Device(c)).next().expect("the same device");
    assert_eq!(rep.form, ecad_model::Form::Symbol);
    let w = ecad_model::WireId::from(u128::from_str_radix(w["wire"].as_str().unwrap(), 16).unwrap());
    assert!(d.connection_points_of(c).any(|(term, _)| d.ends_at(term).iter().any(|(x, _)| *x == w)), "the wire stays attached");
    let v = symbols::project::project_by_key(&d, "mine").unwrap();
    let slot = v.def.texts.first().expect("the tag slot");
    assert!(slot.at.x.abs() < 50.0 && slot.at.y.abs() < 50.0, "the slot is in the symbol's frame: {:?}", slot.at);
}

#[test]
fn editing_a_built_in_from_the_browser_saves_a_copy_that_remembers_it() {
    let mut h = shell(None);
    h.state_mut().edit_starter(ecad_electrical::symbols::StarterKey::Coil).unwrap();
    h.run_steps(3);
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    tool(&mut h, Tool::Slot);
    click_mm(&mut h, 10.0, 0.0);
    fill(&mut h, details::KEY, "coil2");
    h.run_steps(2);
    press_save(&mut h);
    h.run_steps(4);
    let d = doc(&mut h);
    let v = symbols::project::project_by_key(&d, "coil2").expect("saved");
    let from = v.def.derived_from.clone().expect("derived_from");
    assert_eq!(from.definition, symbols::catalogue::by_key("coil").unwrap().id);
}

/// docs/user/references.md, "The arrow's symbol": a copy of a built-in arrow has slots for an arrow's three texts and asks for
/// nothing of a device's; saved, an arrow is drawn with it.
#[test]
fn a_built_in_arrow_is_edited_as_a_copy_with_its_three_texts() {
    use ecad_electrical::symbols::StarterKey;
    use ecad_model::SlotText;
    let mut h = shell(None);
    h.state_mut().edit_starter(StarterKey::ContinuationHexagon).unwrap();
    h.run_steps(3);
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    let texts = |h: &H| draft(h).shape.slots.iter().map(|s| s.text.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&h), SlotText::ARROW);
    tool(&mut h, Tool::Slot);
    assert!(h.query_by_id("library.builder.slot.wire_number").is_some(), "an arrow's texts are offered");
    assert!(h.query_by_id("library.builder.slot.tag").is_none(), "and no device's");
    assert!(h.query_by_id(details::PREFIX).is_none(), "it takes no tag");
    // The description stands further out in this one.
    let b = h.state_mut().library.builder.as_mut().unwrap();
    let slot = b.draft.shape.slots.iter_mut().find(|s| s.text == SlotText::Description).unwrap();
    slot.at = Pt::new(slot.at.x, slot.at.y - 5.0);
    let moved = slot.at;
    fill(&mut h, details::KEY, "flag2");
    h.run_steps(2);
    assert!(!h.get_by_id(details::SAVE).accesskit_node().is_disabled(), "nothing is missing");
    press_save(&mut h);
    h.run_steps(4);
    let v = run(&mut h, "addreference", json!({"direction": "to", "at": [100, 100], "description": "TO PSU"}));
    run(&mut h, "setprop", json!({"aids": [v["arrow"]], "key": "symbol", "value": "flag2"}));
    let d = doc(&mut h);
    let saved = symbols::project::project_by_key(&d, "flag2").expect("saved");
    assert_eq!(saved.def.texts.iter().find(|s| s.text == SlotText::Description).unwrap().at, moved);
    assert!(d.items().values().any(|i| matches!(&i.kind, ecad_model::ItemKind::Symbol(s) if s.definition == saved.id)), "the arrow is drawn with it");
}

/// The builder's Line takes two clicks for one line, as Title blocks' Line does: the second click ends it,
/// and the third starts a new line (it does not chain on from the last end; Polyline chains).
#[test]
fn the_builder_line_takes_two_clicks_per_line() {
    let mut h = shell(None);
    h.state_mut().new_symbol();
    h.run_steps(4);
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    h.run_steps(1);
    tool(&mut h, Tool::Line);
    click_mm(&mut h, 0.0, 0.0);
    click_mm(&mut h, 10.0, 0.0);
    let b = h.state().library.builder.as_ref().unwrap();
    assert_eq!(b.draft.shape.graphics.len(), 1, "two clicks: one line");
    assert!(!b.board.is_busy(), "the line is ended: nothing waits for a next end");
    click_mm(&mut h, 0.0, 5.0);
    click_mm(&mut h, 10.0, 5.0);
    let b = h.state().library.builder.as_ref().unwrap();
    assert_eq!(b.draft.shape.graphics.len(), 2, "the next two clicks: a second line");
    let starts_new = b.draft.shape.graphics.iter().any(|g| matches!(&g.shape, ecad_model::Primitive::Line { a, .. } if (a.y - 5.0).abs() < 1e-6));
    assert!(starts_new, "the second line starts at the third click, not at the first line's end");
}

/// Ctrl+Z and Ctrl+Y in the builder step the draft only, never the project.
#[test]
fn ctrl_z_in_the_builder_undoes_the_draft_step_not_the_project() {
    let mut h = shell(None);
    h.state_mut().new_symbol();
    h.run_steps(4);
    let main = h.state().shell.slots.unwrap().main;
    h.event(Event::PointerMoved(main.center()));
    h.run_steps(1);
    tool(&mut h, Tool::Line);
    click_mm(&mut h, 0.0, 0.0);
    click_mm(&mut h, 10.0, 0.0);
    key(&mut h, Key::Escape);
    assert_eq!(h.state().library.builder.as_ref().unwrap().draft.shape.graphics.len(), 1);
    let before = head(&mut h);
    h.event(Event::PointerMoved(main.center()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert!(h.state().library.builder.as_ref().unwrap().draft.shape.graphics.is_empty(), "Ctrl+Z undid the line");
    assert_eq!(head(&mut h), before, "the project is not undone");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    h.run_steps(3);
    assert_eq!(h.state().library.builder.as_ref().unwrap().draft.shape.graphics.len(), 1, "Ctrl+Y redid it");
    assert_eq!(head(&mut h), before);
}

/// Make symbol on a selection holding a wire refuses naming the wire, as
/// `makesymbol` does, and opens no builder.
#[test]
fn make_symbol_on_a_wire_refuses_naming_it() {
    let mut h = shell(None);
    let mut hs = lines(&mut h);
    let w = crate::common::wire_pp(h.state_mut(), &[(400.0, 100.0), (450.0, 100.0)]);
    h.run_steps(2);
    run(&mut h, "wirenumber", json!({"wire": w["wire"], "value": "24V-05"}));
    let d = doc(&mut h);
    let c = ecad_model::WireId::from(u128::from_str_radix(w["wire"].as_str().unwrap(), 16).unwrap());
    let page = d.page_order()[0];
    let route = ecad_model::connectivity::derive::route_on_page(&d, c, page).unwrap().0;
    let handle = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.pages.get(&page).and_then(|v| v.map.item(route))).unwrap().expect("its handle")
    };
    hs.push(handle);
    h.state_mut().cad.session.set_selection(hs);
    let e = h.state_mut().make_symbol(None).unwrap_err();
    assert_eq!(e.to_string(), "Wire 24V-05 is not plain geometry; Make symbol takes lines, arcs and text.");
    assert!(h.state().library.builder.is_none());
}

#[test]
fn update_from_properties_and_compare_show_the_copy_in_the_drawer() {
    let mut h = shell(None);
    let (reps, _) = three_copies(&mut h);
    // A v2 that moves nothing wired: copy 3 keeps v1.
    let d = doc(&mut h);
    let v1 = symbols::project::project_by_key(&d, "float1").unwrap().id;
    run(
        &mut h,
        "symboledit",
        json!({
            "definition": v1.hex(), "name": "Float switch", "key": "float1",
            "graphics": [{"kind": "polyline", "vertices": [[-5, -7.5], [5, -7.5], [5, 7.5], [-5, 7.5]], "closed": true}],
            "points": [{"key": "1", "label": "BN", "at": [0, 10]}, {"key": "2", "label": "BU", "at": [0, -10]}],
            "slots": [{"text": "tag", "at": [7.5, 0]}],
            "defaults": {"prefix": "B", "description": "Float switch", "join": "device"},
            "update": "selected", "copies": [reps[0].hex()],
        }),
    );
    h.state_mut().compare_symbol(reps[2]);
    h.run_steps(3);
    let c = h.state().library.compare.clone().expect("Compare");
    assert_eq!(c.rows.len(), 1);
    assert!(h.query_by_id(review::HEADER).is_some(), "Compare in the drawer");
    h.get_by_id(review::UPDATE).click();
    h.run_steps(3);
    assert!(ecad_electrical::symbols::graphics::update_available(&doc(&mut h), reps[2]).is_none(), "updated from Compare");
    assert!(h.state().library.compare.is_none());
}

/// The builder (empty and with a symbol), the review with one clash, Make symbol's offers and the
/// browser at 1920 × 1080, for a person to compare with the mock-up's screens. Nothing is asserted about the
/// pictures.
#[test]
fn screenshots_for_the_owner() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = shell(Some(deltas.clone()));
    let shot = |h: &H, name: &str| {
        let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
    };
    h.state_mut().new_symbol();
    h.run_steps(4);
    shot(&h, "048-builder-empty.png");
    draw_float(&mut h);
    fill(&mut h, details::NAME, "Float switch");
    tool(&mut h, Tool::Line);
    click_mm(&mut h, -5.0, 5.0);
    let at = mm(&h, 2.5, 7.5);
    h.event(Event::PointerMoved(at));
    h.run_steps(3);
    shot(&h, "048-builder-drawing.png");
    key(&mut h, Key::Escape);
    fill(&mut h, details::KEY, "float1");
    fill(&mut h, details::PREFIX, "B");
    h.run_steps(3);
    shot(&h, "048-builder-ready.png");
    press_save(&mut h);
    h.run_steps(4);
    shot(&h, "048-browser.png");
    // Three copies, one wired on point 2; edit and delete point 2: the review.
    for x in [100.0, 150.0, 200.0] {
        run(&mut h, "place", json!({"symbol": "float1", "at": [x, 100.0]}));
    }
    run(&mut h, "wire", json!({"points": [[100.0, 85.0], [100.0, 60.0]]}));
    let d = doc(&mut h);
    let v = symbols::project::project_by_key(&d, "float1").unwrap();
    let rep = d.items_using(v.id).first().and_then(|i| d.representation_of_item(*i)).map(|(r, _)| r).unwrap();
    h.state_mut().edit_placed(rep).unwrap();
    h.run_steps(3);
    h.state_mut().library.builder.as_mut().unwrap().draft.delete(Picked::Point(1));
    h.run_steps(2);
    press_save(&mut h);
    h.run_steps(4);
    shot(&h, "048-review.png");
    h.get_by_id(review::BACK).click();
    h.state_mut().close_builder(true);
    h.run_steps(3);
    // Make symbol: the lines arrive on the grid with their offers.
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(2);
    let mut hs = lines(&mut h);
    if let Ok(v) = h.state_mut().cad.run("text", json!({"at": [307.5, 97.5], "text": "-LS1", "height": 2.5})) {
        hs.extend(v["handles"].as_array().into_iter().flatten().chain(v.get("handle")).filter_map(|x| x.as_str()).filter_map(Handle::parse_hex));
    }
    h.state_mut().cad.session.set_selection(hs);
    h.state_mut().make_symbol(None).unwrap();
    h.run_steps(4);
    shot(&h, "048-make.png");
}

/// Which point is + and whether it has a polarity are part of the symbol: a new version brings both to the copies.
#[test]
fn a_points_polarity_is_set_in_the_builder_and_goes_with_the_symbol() {
    use ecad_model::Polarity;
    let mut h = shell(None);
    let (reps, comps) = three_copies(&mut h);
    h.state_mut().edit_placed(reps[1]).unwrap();
    h.run_steps(3);
    h.get_by_id("library.details.points.polarity.2").click();
    h.run_steps(3);
    h.get_by_label("-").click();
    h.run_steps(3);
    h.get_by_id(details::HAS_POLARITY).click();
    h.run_steps(3);
    press_save(&mut h);
    h.run_steps(4);
    let rows = h.state().library.builder.as_ref().and_then(|b| b.review.clone()).expect("the review").rows;
    assert!(rows[0].line().contains("2 is a - point"), "the review says what changes: {:?}", rows[0].changes);
    assert!(rows[0].line().contains("has a polarity"), "{:?}", rows[0].changes);
    h.get_by_id(review::SAVE).click();
    h.run_steps(4);
    let d = doc(&mut h);
    let polarity = |c: &DeviceId| d.connection_points_of(*c).find(|(_, x)| x.label.as_deref() == Some("BU")).unwrap().1.polarity;
    assert_eq!(comps.iter().map(polarity).collect::<Vec<_>>(), [Some(Polarity::Minus); 3]);
    assert!(comps.iter().all(|c| ecad_electrical::devices::polarity::has_polarity(&d, *c)));
    // Opened again, the draft holds both.
    h.state_mut().edit_placed(reps[0]).unwrap();
    h.run_steps(3);
    let b = h.state().library.builder.as_ref().unwrap();
    assert!(b.draft.has_polarity && b.draft.shape.points.iter().any(|p| p.polarity == Some(Polarity::Minus)));
}

/// The side of a point is part of the symbol: a new version brings it to the copies, except one whose side was set by
/// hand, and a copy placed later starts with it.
#[test]
fn a_points_side_is_set_in_the_builder_and_every_copy_starts_with_it() {
    use ecad_model::PointRole;
    let mut h = shell(None);
    let (reps, comps) = three_copies(&mut h);
    run(&mut h, "pointrole", json!({"device": comps[2].hex(), "point": "BU", "role": "supply"}));
    h.state_mut().edit_placed(reps[1]).unwrap();
    h.run_steps(3);
    h.get_by_id("library.details.points.side.2").click();
    h.run_steps(3);
    h.get_by_label("Output").click();
    h.run_steps(3);
    press_save(&mut h);
    h.run_steps(4);
    let rows = h.state().library.builder.as_ref().and_then(|b| b.review.clone()).expect("the review").rows;
    assert!(rows[0].line().contains("2 is an output"), "the review says what changes: {:?}", rows[0].changes);
    h.get_by_id(review::SAVE).click();
    h.run_steps(4);
    let v = run(&mut h, "place", json!({"symbol": "float1", "at": [250.0, 100.0]}));
    let later = DeviceId::from(u128::from_str_radix(v["device"].as_str().unwrap(), 16).unwrap());
    let d = doc(&mut h);
    let side = |c: &DeviceId| d.connection_points_of(*c).find(|(_, x)| x.label.as_deref() == Some("BU")).unwrap().1.role;
    assert_eq!(comps.iter().map(side).collect::<Vec<_>>(), [Some(PointRole::Output), Some(PointRole::Output), Some(PointRole::Supply)]);
    assert_eq!(side(&later), Some(PointRole::Output));
}

/// Whether a point is protective earth is part of the symbol: a new version brings it to the copies.
#[test]
fn a_point_is_made_earth_in_the_builder_and_every_copy_has_it() {
    let mut h = shell(None);
    let (reps, comps) = three_copies(&mut h);
    h.state_mut().edit_placed(reps[1]).unwrap();
    h.run_steps(3);
    h.get_by_id("library.details.points.earth.2").click();
    h.run_steps(3);
    press_save(&mut h);
    h.run_steps(4);
    let rows = h.state().library.builder.as_ref().and_then(|b| b.review.clone()).expect("the review").rows;
    assert!(rows[0].line().contains("2 is earth"), "the review says what changes: {:?}", rows[0].changes);
    h.get_by_id(review::SAVE).click();
    h.run_steps(4);
    let d = doc(&mut h);
    let earth = |c: &DeviceId| d.connection_points_of(*c).find(|(_, x)| x.label.as_deref() == Some("BU")).unwrap().1.protective_earth;
    assert!(comps.iter().all(earth));
}

/// The builder asks which points of a protective device's symbol are its poles, with the usual pairs to choose from; an answer
/// goes to the copies placed and to one placed later.
#[test]
fn the_builder_asks_for_the_poles_of_a_breaker_and_every_copy_has_them() {
    use ecad_model::PointRole::{Output, Supply};
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = shell(Some(deltas.clone()));
    let mcb = ecad_electrical::symbols::catalogue::by_key("mcb1").unwrap().id;
    let v = run(
        &mut h,
        "symbolnew",
        json!({
            "name": "Own breaker", "key": "ownmcb", "from": mcb.hex(),
            "graphics": [{"kind": "line", "a": [0, 10], "b": [0, -10]}],
            "points": [{"key": "A", "label": "A", "at": [0, 10]}, {"key": "B", "label": "B", "at": [0, -10]}],
            "slots": [{"text": "tag", "at": [-8, 0]}],
            "defaults": {"prefix": "Q"},
        }),
    );
    assert!(v["definition"].is_string(), "{v}");
    let id = |v: &Value| DeviceId::from(u128::from_str_radix(v["device"].as_str().unwrap(), 16).unwrap());
    let first = id(&run(&mut h, "place", json!({"symbol": "ownmcb", "at": [150.0, 100.0]})));
    let rep = doc(&mut h).representations_of(ecad_model::Subject::Device(first)).next().unwrap().0;
    h.state_mut().edit_placed(rep).unwrap();
    h.run_steps(3);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("builder-poles.png"));
    }
    h.get_by_label("Fed at B, with A to the load");
    h.get_by_label("Fed at A, with B to the load").click();
    h.run_steps(3);
    assert!(h.query_by_id("library.details.poles.0").is_none(), "answered");
    press_save(&mut h);
    h.run_steps(4);
    h.get_by_id(review::SAVE).click();
    h.run_steps(4);
    let later = id(&run(&mut h, "place", json!({"symbol": "ownmcb", "at": [250.0, 100.0]})));
    let d = doc(&mut h);
    for c in [first, later] {
        let side = |l: &str| d.connection_points_of(c).find(|(_, x)| x.label.as_deref() == Some(l)).unwrap().1.role;
        assert_eq!((side("A"), side("B")), (Some(Supply), Some(Output)));
    }
}

/// Where the middle of the text `value` is on the builder's sheet.
fn text_at(h: &H, value: &str) -> Pos2 {
    let main = h.state().shell.slots.unwrap().main;
    let shapes = &h.output().shapes;
    let found = shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == value => Some(s.shape.visual_bounding_rect().center()).filter(|c| main.contains(*c)),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{value} is not drawn"))
}

/// docs/user/library.md, "Draw a new symbol": a point's label stands in the builder where a page writes it, inside the box
/// for a point on a lead and outside it for a point on the box's own edge.
#[test]
fn a_points_label_stands_in_the_builder_where_the_page_writes_it() {
    let points = [("1", "BN", [0, 15]), ("2", "BU", [0, -15]), ("3", "BK", [5, 0]), ("4", "WH", [-5, 5])];
    let lines = json!([
        {"kind": "polyline", "vertices": [[-5, -10], [5, -10], [5, 10], [-5, 10]], "closed": true},
        {"kind": "line", "a": [0, 10], "b": [0, 15]},
        {"kind": "line", "a": [0, -10], "b": [0, -15]},
    ]);
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = shell(Some(deltas.clone()));
    let made: Vec<Value> = points.iter().map(|(k, l, at)| json!({"key": k, "label": l, "at": at})).collect();
    let defaults = json!({"prefix": "B", "description": "Float switch", "join": "device"});
    let slots = json!([{"text": "tag", "at": [10, 0]}]);
    run(&mut h, "symbolnew", json!({"name": "Float", "key": "float1", "graphics": lines, "points": made, "slots": slots, "defaults": defaults}));
    let placed = run(&mut h, "place", json!({"symbol": "float1", "at": [100, 100]}));
    let d = doc(&mut h);
    let c = DeviceId::from(u128::from_str_radix(placed["device"].as_str().unwrap(), 16).unwrap());
    let (rep, r) = d.representations_of(Subject::Device(c)).next().unwrap();
    let page = ecad_engine::devices::draw::all_texts_on_page(&d, r.page);
    let boxes = ecad_electrical::pages::printed_texts::on_page(&d, r.page, &ecad_engine::styles::draw::LOOK);
    h.state_mut().edit_placed(rep).unwrap();
    h.run_steps(4);
    let _ = crate::pages::project_panel::take(&h, &deltas, "point-labels-builder.png");
    for (_, label, _) in points {
        assert!(page.iter().any(|t| t.shown && t.text.value == label), "{label} is on the page");
        let (lo, hi) = boxes.iter().find(|t| t.text == *label).unwrap().bx;
        let on_page = mm(&h, (lo.x + hi.x) / 2.0 - 100.0, (lo.y + hi.y) / 2.0 - 100.0);
        let (got, mm) = (text_at(&h, label), h.state().library.builder.as_ref().unwrap().scale);
        assert!((got - on_page).length() < 0.6 * mm, "{label}: at {got:?} in the builder, {on_page:?} as on the page, {mm} px a millimetre");
    }
}
