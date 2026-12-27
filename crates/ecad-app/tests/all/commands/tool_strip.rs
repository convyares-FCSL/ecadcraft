//! The tool strip's flyouts (Location and Terminal block), placing
//! a symbol with the picker folded and open, the connector builder and the
//! radial wheel. These check the layout and write the screenshots.

use crate::common::ById;
use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::shell::app::App;
use ecad_app::shell::state::RightTab;
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

fn pointer(h: &mut H, at: Pos2, button: PointerButton, pressed: bool) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

fn hover(h: &mut H, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(3);
}

/// The whole window at 1920 × 1080 as the app's root `Ui`, with a renderer for screenshots.
fn window(deltas: Option<crate::canvas::mouse::Deltas>) -> H {
    let b = Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(vec2(1920.0, 1080.0));
    let app = |ui: &mut egui::Ui, t: &mut App| {
        let r = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        });
    };
    let mut h = match deltas {
        Some(d) => b.renderer(crate::canvas::mouse::Collect(d)).build_ui_state(app, new_app()),
        None => b.build_ui_state(app, new_app()),
    };
    h.run_steps(5);
    h
}

/// The demo project open on its second page, fitted, with the inspector open on Device.
fn demo(h: &mut H, dir: &std::path::Path) {
    let path = crate::checks::ui::demo_file(dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(h).page_order().to_vec();
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.state_mut().open_inspector(RightTab::Device);
    h.run_steps(6);
    h.state_mut().fit_sheet();
    h.run_steps(4);
}

/// A folder of its own for one test's demo project, removed when it is dropped.
fn temp(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(&format!("ecad-uiv3c-{name}-")).tempdir().unwrap()
}

/// The running command, if any.
fn running(h: &H) -> Option<String> {
    h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase())
}

/// Where -H01 (the demo's running lamp) is drawn: the middle of its symbol, found by going to it (its page is
/// shown) and reading the selection's extent; the selection is cleared again.
fn lamp(h: &mut H) -> Pos2 {
    let d = doc(h);
    let (id, _) = d.devices().iter().find(|(_, dev)| format!("{:?}", dev.tag).contains("H01")).expect("-H01");
    let reps: Vec<_> = d
        .representations()
        .iter()
        .filter(|(_, r)| r.subject == ecad_model::Subject::Device(*id) && r.form == ecad_model::Form::Symbol)
        .map(|(k, _)| *k)
        .collect();
    h.state_mut().goto_symbols(&reps).expect("-H01's symbols are selected");
    h.run_steps(2);
    let xf = h.state().cad.canvas.xf.expect("the canvas was laid out");
    let cad = h.state().cad.session.doc().expect("a drawing");
    let centre = h
        .state()
        .cad
        .session
        .selection()
        .iter()
        .filter_map(|s| cad.entity(*s).map(|e| ecad_canvas::doc::extent_bounds(cad, e)))
        .map(|b| egui::Rect::from_two_pos(xf.to_screen(b.min), xf.to_screen(b.max)))
        .reduce(|a, b| a.union(b))
        .expect("-H01 is drawn")
        .center();
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);
    centre
}

#[test]
fn every_group_has_a_flyout_with_its_items_and_none_is_greyed() {
    use ecad_app::commands::actions::{Enabled, ToolGroup};
    let labels = |g: ToolGroup| g.tools().iter().map(|a| a.label).collect::<Vec<_>>();
    assert_eq!(
        labels(ToolGroup::TerminalBlock),
        ["Terminal", "Terminals across wires", "Draw a jumper bar", "Swap top and bottom", "Reorder the strip…", "Renumber…"]
    );
    assert_eq!(ToolGroup::TerminalBlock.link().map(|a| a.label), Some("Terminal manager"));
    assert_eq!(labels(ToolGroup::Plc), ["PLC slot", "PLC nodes and slots", "Detail page…", "Slot…", "Channel…"]);
    assert_eq!(labels(ToolGroup::Location), ["Function and location box", "Device or PLC outline"]);
    assert_eq!(labels(ToolGroup::Wire), ["Wire", "Multi-wire", "Bridge", "Add reference", "Potential", "Turn"]);
    let cx = ecad_app::commands::actions::Context { target: None, writable: true };
    let greyed: Vec<&str> =
        ToolGroup::ALL.iter().flat_map(|g| g.tools()).filter(|a| matches!((a.enabled)(&cx), Enabled::Greyed { .. })).map(|a| a.id).collect();
    assert!(greyed.is_empty(), "{greyed:?}");

    let dir = temp("flyouts");
    let mut h = window(None);
    demo(&mut h, dir.path());
    // Every ribbon group of a schematic page that holds tool groups lists their items under its caption.
    use ecad_app::commands::ribbon::{self, PageType};
    use ecad_app::shell::{Tab, Workspace};
    for g in ribbon::groups(Workspace::Draw, Tab::Page, PageType::Schematic).iter().filter(|g| !g.tools.is_empty()) {
        h.get_by_label(&ecad_app::shell::ribbon::group_name(g)).click();
        h.run_steps(3);
        // A tool that is a button of its own is on the ribbon; the others are in the list.
        for a in g.tools.iter().flat_map(|tg| tg.tools()).filter(|a| !g.buttons.iter().any(|b| b.run == ribbon::Run::Action(a.id))) {
            assert!(h.query_all_by_label(a.label).count() >= 1, "{} lists {}", g.caption, a.label);
        }
        h.key_press(eframe::egui::Key::Escape);
        h.run_steps(2);
    }
    // The outline's tool starts from its group; the Terminal manager link opens Terminals.
    let group = |caption: &str| {
        let g = ribbon::groups(Workspace::Draw, Tab::Page, PageType::Schematic).iter().find(|g| g.caption == caption).unwrap();
        ecad_app::shell::ribbon::group_name(g)
    };
    h.get_by_label(&group("Annotate")).click();
    h.run_steps(3);
    h.get_by_label("Device or PLC outline").click();
    h.run_steps(2);
    assert_eq!(running(&h).as_deref(), Some("deviceoutline"));
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(2);
    h.get_by_label(&group("Place")).click();
    h.run_steps(3);
    h.get_by_label("Terminal manager").click();
    h.run_steps(3);
    assert_eq!(h.state().shell.state.workspace, ecad_app::shell::state::Workspace::Terminals);
}

#[test]
fn placing_opens_the_picker_then_folds_it_to_a_chip_that_p_reopens() {
    use ecad_app::shell::placing::{self, Shown};
    let dir = temp("picker");
    let mut h = window(None);
    demo(&mut h, dir.path());
    // Device ▸ Symbol asks for a symbol: the picker is open, on Symbol.
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Open);
    assert!(h.query_by_label(placing::PICKER).is_some());
    // A tile chooses the symbol: the picker folds to its chip, which names the next tag.
    {
        use egui_kittest::kittest::NodeT;
        h.get_all_by_label("Contactor / relay coil")
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
            .expect("its tile in the picker")
    }
    .click();
    h.run_steps(3);
    assert_eq!(running(&h).as_deref(), Some("place"));
    assert_eq!(h.state().picker_shown(), Shown::Chip);
    let chip = h.state().shell.tools.chip_text.clone();
    assert!(chip.starts_with("Contactor / relay coil as -K"), "{chip}");
    // Choosing restarted the tool: the page view's cancel line of the first start is not shown.
    assert!(!h.state().intent_text().contains("Cancel"), "{}", h.state().intent_text());
    // The intent line sits at the top of the canvas the ribbon leaves clear, and names the symbol.
    let line = h.get_by_label(ecad_app::shell::intent::LINE).rect();
    let clear = h.state().shell.slots.unwrap().clear();
    assert!(line.top() >= clear.top() && line.top() < clear.top() + 30.0, "at the top of the clear canvas: {line:?}");
    // P opens the picker again; Change does too.
    hover(&mut h, Pos2::new(1100.0, 400.0));
    h.key_press(eframe::egui::Key::P);
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Open);
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Nothing);
}

/// The picker as Device ▸ Symbol opens it (asking for the symbol, its default's choices shown):
/// a real click on "New device" places nothing on the page behind it.
#[test]
fn a_click_on_new_device_as_the_picker_opens_places_nothing_behind() {
    let dir = temp("picker-first");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
    let devices = doc(&mut h).devices().len();
    let at = h.get_by_label_contains("New device (").rect().center();
    assert!(h.state().shell.page_rect.unwrap().contains(at), "the page lies behind the choice");
    pointer(&mut h, at, PointerButton::Primary, true);
    pointer(&mut h, at, PointerButton::Primary, false);
    h.run_steps(3);
    assert_eq!(doc(&mut h).devices().len(), devices, "the click on the choice placed nothing");
}

/// The picker opened again while Place Symbol waits for a point: a real click on "New device"
/// folds it to its chip and never reaches the page behind it as that point.
#[test]
fn a_click_on_the_pickers_new_device_never_places_on_the_page_behind() {
    use ecad_app::shell::placing::Shown;
    let dir = temp("picker-through");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
    {
        use egui_kittest::kittest::NodeT;
        h.get_all_by_label("Contactor / relay coil")
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
            .expect("its tile in the picker")
    }
    .click();
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Chip);
    hover(&mut h, Pos2::new(1100.0, 400.0));
    h.key_press(eframe::egui::Key::P);
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Open);
    let devices = doc(&mut h).devices().len();
    let at = h.get_by_label_contains("New device (").rect().center();
    let canvas = h.state().shell.page_rect.unwrap();
    assert!(canvas.contains(at), "the page lies behind the picker's choice");
    pointer(&mut h, at, PointerButton::Primary, true);
    pointer(&mut h, at, PointerButton::Primary, false);
    h.run_steps(3);
    assert_eq!(doc(&mut h).devices().len(), devices, "the click on the choice placed nothing");
    assert_eq!(h.state().picker_shown(), Shown::Chip, "the picker folds once placing goes on");
}

/// Device ▸ Symbol opens the picker with the keyboard in its search: what is typed finds
/// symbols and never reaches the command line.
#[test]
fn the_picker_takes_the_keyboard_when_it_opens() {
    let dir = temp("picker-focus");
    let mut h = window(None);
    demo(&mut h, dir.path());
    hover(&mut h, Pos2::new(1100.0, 400.0));
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
    h.event(Event::Text("cont".into()));
    h.run_steps(3);
    assert_eq!(h.state().shell.tools.placing.query, "cont");
    assert_eq!(h.state().cad.cmd.buffer.trim(), "", "nothing typed at the command line");
}

/// Every text drawn in the last frame, with where it lies.
fn drawn_texts(h: &H) -> Vec<(String, eframe::egui::Rect, usize)> {
    fn walk(s: &eframe::egui::Shape, out: &mut Vec<(String, eframe::egui::Rect, usize)>) {
        match s {
            eframe::egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            eframe::egui::Shape::Text(t) => out.push((t.galley.job.text.clone(), t.visual_bounding_rect(), t.galley.rows.len())),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// A picker tile's long name stays on one line, above its "IEC built-in" caption, never running
/// into it.
#[test]
fn a_pickers_long_symbol_name_keeps_clear_of_its_caption() {
    let dir = temp("picker-tile");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.state_mut().shell.tools.placing.query = "power".into();
    h.run_steps(3);
    let texts = drawn_texts(&h);
    let (_, name, rows) = texts.iter().find(|(t, ..)| t == "Power contacts, 3-pole").cloned().expect("its tile");
    assert_eq!(rows, 1, "one line");
    let caption = texts
        .iter()
        .filter(|(t, r, _)| t == "IEC built-in" && r.x_range().contains(name.center().x))
        .map(|(_, r, _)| *r)
        .min_by(|a, b| (a.top() - name.bottom()).abs().total_cmp(&(b.top() - name.bottom()).abs()))
        .expect("its caption");
    assert!(caption.top() >= name.bottom(), "the caption sits under the name: {name:?} {caption:?}");
}

#[test]
fn the_connector_builder_lays_out_its_questions_and_its_chips_answer_them() {
    use ecad_app::shell::connector;
    let dir = temp("builder");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.connector").unwrap());
    h.run_steps(3);
    assert!(h.query_by_label(connector::BUILDER).is_some());
    for (title, _) in connector::SECTIONS {
        assert!(h.query_by_label(title).is_some(), "section {title}");
    }
    // New connector, then Plug and socket: the form moves on to its Type question.
    h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("New".into())).unwrap();
    h.run_steps(3);
    h.get_by_label("Plug and socket").click();
    h.run_steps(3);
    let p = h.state().cad.session.current_prompt().unwrap();
    assert_eq!(p.message.trim(), "Type");
    assert_eq!(h.state().shell.tools.builder.answers.get("Halves").map(String::as_str), Some("Both"));
    // A type the prompt does not name is a chip too: its pin counts and its usual names follow.
    h.get_by_label("IEC 60309").click();
    h.run_steps(3);
    type_answer(&mut h, "5");
    h.get_by_label("L1, L2, L3, N, PE").click();
    h.run_steps(3);
    // Each pin has a box for what it carries, and each half its pieces to tick.
    h.get_by_label("Description of pin L2").focus();
    h.run_steps(1);
    h.get_by_label("Description of pin L2").type_text("Phase 2");
    h.run_steps(3);
    h.get_all_by_label("Hood").last().unwrap().click();
    h.run_steps(3);
    // The first placement takes both.
    h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Row".into())).unwrap();
    h.state_mut().cad.session.input(ecad_canvas::Input::Point(ecad_canvas::geom::Vec2::new(60.0, 60.0))).unwrap();
    h.run_steps(3);
    let made = doc(&mut h)
        .devices()
        .values()
        .find_map(|d| match &d.device_type {
            ecad_model::DeviceType::Connector(x) if x.pin_description("L2") == Some("Phase 2") => Some(d.clone()),
            _ => None,
        })
        .expect("the connector built, with its description");
    assert_eq!(made.accessories.iter().map(|a| a.half).collect::<Vec<_>>(), [Some(ecad_model::objects::parts::Half::Plug)]);
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
}

/// Save as type in the builder keeps the connector as built; the next one starts from it with one chip, and takes a copy.
#[test]
fn a_connector_built_is_saved_as_a_type_and_picked_again() {
    use ecad_electrical::connectors::saved;
    let dir = temp("builder-save");
    let mut h = window(None);
    demo(&mut h, dir.path());
    let start = |h: &mut H| {
        h.state_mut().start_tool(ecad_app::commands::actions::find("place.connector").unwrap());
        h.run_steps(3);
        for k in ["New", "Both"] {
            h.state_mut().cad.session.input(ecad_canvas::Input::Keyword(k.into())).unwrap();
            h.run_steps(3);
        }
    };
    let save_as = |h: &mut H, name: &str, button: &str| {
        h.get_by_id("ecad.connector.save_as_type").click();
        h.run_steps(3);
        h.get_by_id("ecad.connector.type_name").type_text(name);
        h.run_steps(3);
        assert_eq!(h.get_by_id("ecad.connector.type_name").value().as_deref(), Some(name));
        assert!(h.query_by_label(button).is_some(), "the button says {button}");
        h.get_by_id("ecad.connector.save_type").click();
        h.run_steps(4);
        assert!(h.query_by_label(&format!("Saved as {name}.")).is_some(), "it says so: {:?}", h.state().shell.tools.builder);
    };
    start(&mut h);
    assert!(h.query_by_label("This project").is_none(), "no saved types, no group");
    for k in ["m12_a", "4", "Numbers"] {
        type_answer(&mut h, k);
    }
    h.get_by_label("Description of pin 4").focus();
    h.run_steps(1);
    h.get_by_label("Description of pin 4").type_text("Level signal");
    h.run_steps(2);
    h.get_all_by_label("Hood").last().unwrap().click();
    h.run_steps(2);
    save_as(&mut h, "Level sensor", "Save");
    let d = doc(&mut h);
    let (own, name) = saved::list(&d).pop().expect("saved");
    assert_eq!(name, "Level sensor");
    assert_eq!(saved::get(&d, &own).unwrap().connector.pin_description("4"), Some("Level signal"));
    assert_eq!(h.state().cad.session.current_prompt().unwrap().message.trim(), "Draw", "the builder goes on asking");
    h.state_mut().cad.session.cancel();
    h.run_steps(3);

    // One chip answers type, pins, descriptions and pieces.
    start(&mut h);
    assert!(h.query_by_label("This project").is_some());
    h.get_by_label("Level sensor").click();
    h.run_steps(4);
    assert_eq!(h.state().cad.session.current_prompt().unwrap().message.trim(), "Draw");
    assert!(h.query_by_label("Description of pin 4").is_some());
    h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Row".into())).unwrap();
    h.state_mut().cad.session.input(ecad_canvas::Input::Point(ecad_canvas::geom::Vec2::new(60.0, 60.0))).unwrap();
    h.run_steps(3);
    let made = |d: &ecad_model::Document| {
        let of = |d: &ecad_model::Device| d.device_type.as_connector().is_some_and(|x| x.pin_description("4") == Some("Level signal"));
        d.devices().values().filter(|d| of(d) && d.accessories.len() == 1).cloned().collect::<Vec<_>>()
    };
    let before = made(&doc(&mut h));
    assert_eq!(before.len(), 1, "drawn with its description and its hood");
    h.state_mut().cad.session.cancel();
    h.run_steps(3);

    // The same name again says what Replace does, and does it.
    start(&mut h);
    for k in ["m8", "3", "Numbers"] {
        type_answer(&mut h, k);
    }
    save_as(&mut h, "Level sensor", "Replace");
    let d = doc(&mut h);
    assert_eq!(saved::get(&d, &own).unwrap().pins().len(), 3);
    assert_eq!(made(&d), before, "the one drawn stays as it was");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
}

#[test]
fn the_wheel_is_about_190_px_with_icon_slots_that_name_themselves() {
    let across = 2.0 * ecad_widgets::tokens::wheel::OUTER_RADIUS;
    assert!((180.0..=200.0).contains(&across), "{across}");
    let dir = temp("wheel");
    let mut h = window(None);
    demo(&mut h, dir.path());
    let lamp = lamp(&mut h);
    pointer(&mut h, lamp, PointerButton::Secondary, true);
    pointer(&mut h, lamp, PointerButton::Secondary, false);
    let t = h.state().wheel_target().cloned().expect("the device wheel");
    assert_eq!(t.kind, ecad_electrical::devices::kinds::ObjectKind::Device);
    // Fixed slots: go-to at the right, its row at the bottom right, Properties at the bottom, delete at the bottom left.
    let slot = |h: &H, i: usize| h.state().shell.tools.wheel.as_ref().and_then(|w| w.slots[i]).map(|a| a.id);
    assert_eq!(slot(&h, 2), Some("device.goto"));
    assert_eq!(slot(&h, 3), Some("device.row"));
    assert_eq!(slot(&h, 4), Some("object.properties"));
    assert_eq!(slot(&h, 5), Some("device.delete"));
    // The slot under the cursor names itself in a tooltip; the slots carry no text of their own.
    let top = ecad_widgets::wheel::slot_center(lamp, 0);
    hover(&mut h, top);
    let label = h.state().shell.tools.wheel.as_ref().and_then(|w| w.specs[0].clone()).map(|s| s.label).unwrap();
    assert_eq!(h.get_all_by_label(&label).count(), 1, "named once: by its tooltip, which is not painted text on the ring");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(2);
}

#[test]
fn the_ortho_popout_sets_90_degrees_45_degree_steps_or_free() {
    use ecad_app::shell::toggles::{self, Ortho};
    let mut h = window(None);
    h.get_by_label("View").click();
    h.run_steps(3);
    // View ▸ Ortho (the bottom bar has one too, lower down).
    let at = h.query_all_by_label("Ortho").map(|n| n.rect().center()).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    hover(&mut h, at);
    hover(&mut h, at);
    assert!(h.query_by_label(toggles::ORTHO).is_some(), "hovering Ortho opens its popout");
    h.get_by_label("45° steps").click();
    h.run_steps(2);
    assert_eq!(toggles::ortho(&h.state().cad.session.drafting_settings()), Ortho::Steps45);
    hover(&mut h, at);
    h.get_by_label("90° only").click();
    h.run_steps(2);
    assert_eq!(toggles::ortho(&h.state().cad.session.drafting_settings()), Ortho::Right);
    // A click on the toggle frees the angle again.
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(2);
    assert_eq!(toggles::ortho(&h.state().cad.session.drafting_settings()), Ortho::Free);
}

/// Boards 1.09 to 1.14 at 1920 × 1080 for the side-by-side (written only when
/// `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; nothing is asserted about the
/// pictures).
#[test]
fn screenshots_of_the_flyouts_the_picker_the_connector_builder_and_the_wheel() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let dir = temp("shots");
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = window(Some(deltas.clone()));
    demo(&mut h, dir.path());
    let shot = |h: &H, name: &str| {
        let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
    };

    // 1.09 and 1.10: the lists of the ribbon groups holding Location and Terminal.
    for (caption, name) in [("Annotate", "uiv3-C-1.09-ours.png"), ("Place", "uiv3-C-1.10-ours.png")] {
        let g = ecad_app::commands::ribbon::groups(ecad_app::shell::Workspace::Draw, ecad_app::shell::Tab::Page, Default::default())
            .iter()
            .find(|g| g.caption == caption)
            .unwrap();
        h.get_by_label(&ecad_app::shell::ribbon::group_name(g)).click();
        h.run_steps(3);
        shot(&h, name);
        h.key_press(eframe::egui::Key::Escape);
        h.run_steps(2);
    }

    // 1.11 and 1.12: placing a contactor coil, the picker folded and then open.
    h.state_mut().start_pick(ecad_app::library::search::Pick::Symbol(ecad_electrical::symbols::StarterKey::Coil)).unwrap();
    h.run_steps(3);
    hover(&mut h, Pos2::new(1200.0, 380.0));
    shot(&h, "uiv3-C-1.11-ours.png");
    h.state_mut().open_picker();
    h.run_steps(3);
    hover(&mut h, Pos2::new(1200.0, 380.0));
    shot(&h, "uiv3-C-1.12-ours.png");
    h.state_mut().cad.session.cancel();
    h.run_steps(3);

    // 1.13: the connector builder, at its Type question.
    let on = serde_json::json!({"key": "connector.pin.descriptions", "level": "project", "value": "yes"});
    crate::plc::counts_on_the_demo::run(&mut h, "setdefault", on).unwrap();
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.connector").unwrap());
    h.run_steps(3);
    for k in ["New", "Both"] {
        let _ = h.state_mut().cad.session.input(ecad_canvas::Input::Keyword(k.into()));
        h.run_steps(3);
    }
    hover(&mut h, Pos2::new(700.0, 560.0));
    shot(&h, "uiv3-C-1.13-ours.png");
    // Its pins with what they carry and its pieces to buy, then the connector drawn with its descriptions shown.
    for k in ["iec_60309", "5", "Usual"] {
        type_answer(&mut h, k);
    }
    for (pin, text) in [("L1", "Phase 1"), ("N", "Neutral"), ("PE", "Protective earth")] {
        h.get_by_label(&format!("Description of pin {pin}")).focus();
        h.run_steps(1);
        h.get_by_label(&format!("Description of pin {pin}")).type_text(text);
        h.run_steps(2);
    }
    for piece in ["Hood", "Crimp contact"] {
        h.get_all_by_label(piece).last().unwrap().click();
        h.run_steps(2);
    }
    shot(&h, "connector-builder-pins.png");
    h.get_by_id("ecad.connector.save_as_type").click();
    h.run_steps(3);
    h.get_by_id("ecad.connector.type_name").type_text("Hopper supply");
    h.run_steps(3);
    shot(&h, "connector-save-as-type.png");
    h.get_by_label("Save").click();
    h.run_steps(3);
    let _ = h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Row".into()));
    let _ = h.state_mut().cad.session.input(ecad_canvas::Input::Point(ecad_canvas::geom::Vec2::new(200.0, 60.0)));
    h.run_steps(3);
    h.state_mut().cad.session.cancel();
    h.state_mut().cad.run("zoom", serde_json::json!({"mode": "window", "p1": [185, 40], "p2": [245, 85]})).unwrap();
    h.run_steps(6);
    shot(&h, "connector-drawn.png");
    // Its Properties: the descriptions to type, and Save as type under them.
    let connector = {
        let d = doc(&mut h);
        let (c, _) = d.devices().iter().find(|(_, d)| d.device_type.as_connector().is_some_and(|x| x.pin_description("N").is_some())).unwrap();
        d.representations_of(ecad_model::Subject::Device(*c)).next().unwrap().0
    };
    h.state_mut().goto_symbols(&[connector]).unwrap();
    h.state_mut().open_inspector(ecad_app::shell::RightTab::Device);
    h.run_steps(5);
    crate::inspector::tabs::only(&mut h, ecad_app::shell::cards::Card::Device);
    let notes = ecad_app::inspector::section_name("notes");
    if h.query_by_id("ecad.props.connector.save_as_type").is_none() {
        h.get_by_id(&notes).scroll_to_me();
        h.run_steps(5);
        h.get_by_id(&notes).click();
        h.run_steps(5);
    }
    h.get_by_id("ecad.props.connector.save_as_type").scroll_to_me();
    h.run_steps(5);
    shot(&h, "connector-properties.png");
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.connector").unwrap());
    h.run_steps(3);
    for (k, name) in [("New", None), ("Both", Some("connector-types-own-first.png")), ("Hopper supply", Some("connector-from-own-type.png"))] {
        let _ = h.state_mut().cad.session.input(ecad_canvas::Input::Keyword(k.into()));
        h.run_steps(3);
        name.into_iter().for_each(|name| shot(&h, name));
    }
    h.state_mut().cad.session.cancel();
    // The saved types' card and the list the default is picked from.
    h.state_mut().open_settings(ecad_app::settings::Section::Terminals);
    h.run_steps(4);
    let pick = format!("{}.connector.builder.family", ecad_app::settings::topic::VALUE);
    h.get_by_id(&format!("{}.0", ecad_app::settings::connector_types::RENAME)).scroll_to_me();
    h.run_steps(4);
    shot(&h, "settings-connector-types.png");
    h.get_by_id(&pick).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(&pick).click();
    h.run_steps(4);
    shot(&h, "settings-default-type.png");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    h.state_mut().close_settings();
    h.run_steps(3);
    h.state_mut().cad.session.cancel();
    h.run_steps(3);

    // 1.14: the wheel over a device, its top slot under the cursor.
    let lamp = lamp(&mut h);
    pointer(&mut h, lamp, PointerButton::Secondary, true);
    pointer(&mut h, lamp, PointerButton::Secondary, false);
    hover(&mut h, ecad_widgets::wheel::slot_center(lamp, 0));
    shot(&h, "uiv3-C-1.14-ours.png");
    // And the Ortho popout.
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(2);
    let at = h.get_by_label("Ortho").rect().center();
    hover(&mut h, at);
    hover(&mut h, at);
    shot(&h, "uiv3-C-popout-ortho.png");
}

/// Type `text` at the command line and press Enter, as the command line does: the text
/// sits in the buffer for a frame, then goes to the prompt.
fn type_answer(h: &mut H, text: &str) {
    h.state_mut().cad.cmd.buffer = text.to_string();
    h.run_steps(1);
    h.state_mut().cad.session.input(ecad_canvas::Input::Text(text.to_string())).unwrap();
    h.state_mut().cad.cmd.buffer.clear();
    h.run_steps(2);
}

/// P while a prompt takes text (a tag such as -P02) is that text, not the picker.
#[test]
fn the_p_key_does_not_open_the_picker_while_a_tag_is_being_typed() {
    use ecad_app::shell::placing::Shown;
    let dir = temp("ptag");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_pick(ecad_app::library::search::Pick::Symbol(ecad_electrical::symbols::StarterKey::Lamp)).unwrap();
    h.run_steps(3);
    h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Tag".into())).unwrap();
    h.run_steps(2);
    assert!(h.state().cad.session.current_prompt().unwrap().message.starts_with("Enter tag"));
    hover(&mut h, Pos2::new(1100.0, 400.0));
    h.key_press(eframe::egui::Key::P);
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Chip, "P is part of the tag");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
}

/// A symbol typed at the command line is the one the chip names.
#[test]
fn the_chip_names_a_symbol_typed_at_the_command_line() {
    let dir = temp("typedsym");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
    type_answer(&mut h, "lamp");
    assert_eq!(h.state().shell.tools.placing.symbol, Some(ecad_electrical::symbols::StarterKey::Lamp));
    let chip = h.state().shell.tools.chip_text.clone();
    assert!(chip.starts_with("Indicator lamp as -"), "{chip}");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
}

/// The builder's folded sections say what the form took, typed answers included, and never a default that was not
/// taken.
#[test]
fn the_maker_records_answers_typed_at_the_command_line() {
    let dir = temp("buildertyped");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.connector").unwrap());
    h.run_steps(3);
    h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("New".into())).unwrap();
    h.run_steps(2);
    type_answer(&mut h, "Socket");
    type_answer(&mut h, "m12");
    let answers = h.state().shell.tools.builder.answers.clone();
    assert_eq!(answers.get("Halves").map(String::as_str), Some("Socket"));
    assert_eq!(answers.get("Type").map(String::as_str), Some("M12"), "{answers:?}");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
}

/// Draw a jumper bar runs `jumperbar` (a part on the strip) and lights Terminal; Bridge runs `bridge` (a
/// wire) and lights Wire.
#[test]
fn draw_a_jumper_bar_runs_jumper_and_bridge_runs_bridge() {
    use ecad_app::commands::actions::ToolGroup;
    let gi = |g: ToolGroup| ecad_app::shell::tool_strip::GROUPS.iter().position(|x| x.group == g);
    let dir = temp("lit");
    let mut h = window(None);
    demo(&mut h, dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("terminal_block.jumper_bar").unwrap());
    h.run_steps(2);
    assert_eq!(running(&h).as_deref(), Some("jumperbar"));
    assert_eq!(h.state().lit_group(), gi(ToolGroup::TerminalBlock));
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    // Chosen from the ribbon, Bridge becomes Wire's last-used tool: Wire lights.
    h.get_by_label("Bridge (B)").click();
    h.run_steps(2);
    assert_eq!(running(&h).as_deref(), Some("bridge"));
    assert_eq!(h.state().lit_group(), gi(ToolGroup::Wire));
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
}
