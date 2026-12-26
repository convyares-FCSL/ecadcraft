//! A drawing from 3D by clicks: Panels ▸ 3D's card makes and shows the exchange folder, its ribbon's **Export for 3D** writes
//! `+CP1` into it, and the card's **Place this drawing** places a drawing chosen by hand on a page
//! of its own (before the drawing is made it names the file and the steps that make it). There Properties' **Drawing from 3D** section shows its status as a pill and turns the crop off in
//! one transaction. Each action says what it did.

use crate::common::ById;
use crate::pages::project_panel::{click, doc, head, new_app};
use ecad_app::inspector::section_name;
use ecad_app::inspector::underlay_page::{CROP, RESULT, STATUS, UNDERLAY};
use ecad_app::panels::three_d::{DRAWING_PATH, FOLDER_PATH};
use ecad_app::shell::app::App;
use ecad_engine::underlay::exchange_folder::{Folder, INDEX};
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

type H = Harness<'static, App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// Replace the text of the field named `label`.
fn type_into(h: &mut H, label: &str, text: &str) {
    crate::common::get_by_key(h, label).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    crate::common::get_by_key(h, label).type_text(text);
    h.run_steps(2);
}

fn line(layer: &str, a: (f64, f64), b: (f64, f64)) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1)
}

/// A window with `-K01` in `+CP1`, its layout page shown, and `exchange` as the exchange folder; the device's id.
fn window(exchange: Option<Folder>) -> (H, String) {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.state_mut().files.exchange = exchange;
    h.run_steps(5);
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    let device = k["device"].as_str().unwrap().to_string();
    run(&mut h, "setprop", json!({"device": device, "key": "location", "value": "+CP1"}));
    run(&mut h, "newpage", json!({"location": "+CP1"}));
    h.run_steps(3);
    (h, device)
}

#[test]
fn the_panel_is_exported_and_its_drawing_placed_and_cropped_by_clicks() {
    let tmp = tempfile::Builder::new().prefix("ecad underlay ui ").tempdir().unwrap();
    let root = tmp.path().join("3D link");
    let (mut h, device) = window(Some(Folder::at(&root)));
    run(&mut h, "projectprops", json!({"title": "Motor starter"}));
    assert!(!root.exists(), "nothing is made before the card is shown");
    // The layout page shows in Panels ▸ Layout; its ribbon goes to the 3D tab, whose card shows the folder.
    click(&mut h, "Drawing from 3D");
    h.run_steps(3);
    assert!(h.query_by_id(FOLDER_PATH).is_some() && h.query_by_id(DRAWING_PATH).is_none(), "a folder, and no file to name");
    let list = || -> Value { serde_json::from_slice(&std::fs::read(root.join(INDEX)).expect("the list")).unwrap() };
    assert_eq!(list()["panels"], json!([]), "the folder is made, with an empty list");
    h.get_by_label("Copy").click();
    let path = root.display().to_string();
    let copied = (0..4).any(|_| {
        h.run_steps(1);
        h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if *t == path))
    });
    assert!(copied, "Copy puts the folder's path on the clipboard");

    let before = head(&mut h);
    click(&mut h, "Export for 3D");
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "exporting records nothing");
    assert!(h.state().settings.underlay_tab.result.is_some(), "the export says what it wrote");
    let waiting = list()["panels"][0].clone();
    assert_eq!((waiting["project"]["title"].clone(), waiting["designation"].clone()), (json!("Motor starter"), json!("+CP1")), "it is in the list");
    let exchange = root.join(waiting["file"].as_str().unwrap());
    let x: Value = serde_json::from_slice(&std::fs::read(&exchange).expect("the file is written")).unwrap();

    let dxf = exchange.with_file_name("+CP1.dxf");
    // Before the 3D program has made the drawing, placing it names the file and the steps that make it.
    click(&mut h, "A drawing from another program");
    h.run_steps(20);
    type_into(&mut h, DRAWING_PATH, dxf.to_str().unwrap());
    click(&mut h, "Place this drawing");
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "nothing is placed");
    let said = h.state().settings.underlay_tab.error.clone().expect("placing says why");
    assert!(said.contains(dxf.to_str().unwrap()) && said.contains("Export for 3D"), "{said}");
    assert!(h.query_all_by_label(&said).next().is_some(), "on the card");
    let drawing = format!(
        "0\nSECTION\n2\nENTITIES\n{}{}0\nENDSEC\n0\nEOF\n",
        line("VISIBLE", (10.0, 10.0), (200.0, 10.0)),
        line("HIDDEN", (20.0, 20.0), (60.0, 20.0))
    );
    std::fs::write(&dxf, &drawing).unwrap();
    let map = json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": {"bytes": drawing.len()},
        "built_from": x["fingerprint"], "enclosure": x["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [420, 297], "drawing_area": [[5, 5], [150, 200]]},
        "views": [{"name": "Front", "looks_at": "plate", "devices": [
            {"id": format!("cmp-{device}"), "enclosure": x["enclosure"]["id"], "location": x["enclosure"]["location"], "tag": "-K01", "outline": [[20, 20], [60, 20], [60, 80], [20, 80]]}]}]
    });
    std::fs::write(exchange.with_file_name("+CP1.map.json"), map.to_string()).unwrap();
    click(&mut h, "Place this drawing");
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1, "placing is one transaction");
    let d = doc(&mut h);
    let u = d.underlays().values().next().expect("an underlay").clone();
    assert_eq!(h.state().panel.active, Some(u.page), "its page is opened");
    assert!(u.crop);

    h.run_steps(3);
    assert!(h.query_by_id(&section_name(UNDERLAY)).is_some(), "the Drawing from 3D section");
    assert_eq!(h.get_by_id(STATUS).accesskit_node().description(), Some("ok".to_string()), "its status is a pill, ok when current");
    assert!(h.query_by_id(RESULT).is_some(), "placing's message shows on the new page");
    click(&mut h, "Update drawing");
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 1, "an unchanged reload records nothing");
    assert!(h.query_by_id(RESULT).is_some(), "and says so");
    // Only the Page card open, so its rows have the column's room.
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Page;
    }
    h.run_steps(3);
    click(&mut h, CROP);
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 2, "the crop is one transaction");
    assert!(!doc(&mut h).underlays().values().next().unwrap().crop);
}

/// A drawing of another program is chosen by hand, in a part of the card that starts closed.
#[test]
fn a_drawing_of_another_program_is_chosen_by_hand() {
    let tmp = tempfile::Builder::new().prefix("ecad underlay by hand ").tempdir().unwrap();
    let (mut h, _) = window(Some(Folder::at(tmp.path().join("3D link"))));
    click(&mut h, "Drawing from 3D");
    h.run_steps(3);
    click(&mut h, "A drawing from another program");
    h.run_steps(20);
    let dxf = tmp.path().join("cabinet.dxf");
    std::fs::write(&dxf, format!("0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", line("0", (10.0, 10.0), (200.0, 10.0)))).unwrap();
    type_into(&mut h, DRAWING_PATH, dxf.to_str().unwrap());
    click(&mut h, "Place this drawing");
    h.run_steps(4);
    let d = doc(&mut h);
    let u = d.underlays().values().next().unwrap_or_else(|| panic!("placed: {:?}", h.state().settings.underlay_tab.error));
    assert_eq!(u.source.as_ref().map(ToString::to_string).as_deref(), dxf.to_str(), "kept as chosen");
}

/// Without an exchange folder (no home folder is known) the card and both buttons say so, and nothing is written.
#[test]
fn without_a_home_folder_the_card_and_the_buttons_say_so() {
    let (mut h, _) = window(None);
    click(&mut h, "Drawing from 3D");
    h.run_steps(3);
    let words = "ECAD cannot find your home folder, so there is no folder for the 3D link.";
    assert!(h.query_by_id(FOLDER_PATH).is_none() && h.query_by_label(words).is_some());
    for button in ["Export for 3D", "Update from 3D"] {
        h.state_mut().settings.underlay_tab.error = None;
        click(&mut h, button);
        assert!(h.state_mut().wait_from_3d(std::time::Duration::from_secs(20)));
        h.run_steps(3);
        assert_eq!(h.state().settings.underlay_tab.error.as_deref(), Some(words), "{button}");
    }
}

/// The section's **Changes** lists each device that was moved, resized or given another part, a line each, on the demo
/// (`ECAD_TESTER_SHOTS` takes its picture).
#[test]
fn the_section_lists_what_was_moved_resized_and_given_another_part_on_the_demo() {
    let tmp = tempfile::Builder::new().prefix("ecad-3d-changes-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = crate::pages::project_workspace::harness(deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    // Three of the demo's devices on one rail, and a second rail under it.
    let taken = run(&mut h, "panelexport", json!({"location": "+CP1"}));
    let on_rail = |d: &&Value| d["placement"]["rail"].is_string() && d["size"].is_array();
    let first = taken["exchange"]["devices"].as_array().unwrap().iter().find(on_rail).expect("a device on a rail")["placement"].clone();
    let devices = taken["exchange"]["devices"].as_array().unwrap().iter().filter(on_rail).filter(|d| d["placement"]["rail"] == first["rail"]);
    let ids: Vec<String> = devices.take(3).map(|d| d["id"].as_str().unwrap()[4..].to_string()).collect();
    assert_eq!(ids.len(), 3, "three devices on the first rail");
    let y = first["at"][1].as_f64().unwrap();
    run(&mut h, "rail", json!({"location": "+CP1", "from": [20, 20], "length": 400}));
    for d in &ids {
        run(&mut h, "setprop", json!({"device": d, "key": "size", "value": "18x90x70"}));
        run(&mut h, "setprop", json!({"device": d, "key": "manufacturer_part_no", "value": "PSU-5A"}));
    }
    // The drawing as the 3D program gives it back, nothing changed there.
    let x = run(&mut h, "panelexport", json!({"location": "+CP1"}));
    let mut dxf = String::from("0\nSECTION\n2\nENTITIES\n");
    let (mut outlines, mut built) = (Vec::new(), Vec::new());
    for (i, d) in x["exchange"]["devices"].as_array().unwrap().iter().filter(|d| !d["placement"].is_null()).enumerate() {
        let (x0, y0) = (15.0 + 30.0 * (i % 6) as f64, 15.0 + 60.0 * (i / 6) as f64);
        let (x1, y1) = (x0 + 20.0, y0 + 45.0);
        for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
            dxf += &line("VISIBLE", a, b);
        }
        outlines.push(json!({"id": d["id"], "enclosure": d["enclosure"], "location": d["location"], "tag": d["tag"], "outline": [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]}));
        let p = &d["placement"];
        built.push(json!({"id": d["id"], "enclosure": d["enclosure"], "location": d["location"], "exported": {
            "placement": {"face": p["face"], "at": p["at"], "rail": p["rail"]}, "size": d["size"], "manufacturer_part_no": d["part"]["manufacturer_part_no"]}}));
    }
    dxf += "0\nENDSEC\n0\nEOF\n";
    let map = json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": {"bytes": dxf.len()},
        "built_from": x["fingerprint"], "enclosure": x["exchange"]["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [210, 200]},
        "views": [{"name": "Plate", "looks_at": "plate", "scale": 0.2, "devices": outlines}], "devices": built
    });
    let drawn = run(&mut h, "underlay", json!({"location": "+CP1", "dxf": dxf, "map": map.to_string()}))["page"].clone();
    run(&mut h, "panelmove", json!({"device": ids[0], "by": [0, 20.0 - y]}));
    run(&mut h, "setprop", json!({"device": ids[1], "key": "size", "value": "36x90x70"}));
    run(&mut h, "setprop", json!({"device": ids[2], "key": "manufacturer_part_no", "value": "PSU-10A"}));

    h.state_mut().show_page(serde_json::from_value(drawn).unwrap()).unwrap();
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Panels);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::ThreeD);
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Page;
    }
    h.run_steps(8);
    let _ = crate::pages::project_panel::take(&h, &deltas, "devices-pan1.png");
    let said = h.state().settings.underlay_tab.view.as_ref().expect("the section").changes.clone();
    assert_eq!(said.len(), 3, "{said:?}");
    let has = |a: &str, b: &str| said.iter().any(|c| c.contains(a) && c.contains(b));
    assert!(has("moved from rail", "to rail") && has("18 × 90", "36 × 90") && has("PSU-5A", "PSU-10A"), "{said:?}");
    for c in &said {
        assert!(h.query_all_by_label_contains(c.as_str()).next().is_some(), "{c} is on the page");
    }
}

/// Nothing on the 3D card is laid out past its edges, at a full and at a small window, before and after a step has said
/// what it wrote, with the part for another program's drawing closed and open, its path chosen in the system's file dialog and
/// typed: what is past the edges is cut off.
#[test]
fn everything_on_the_3d_card_is_inside_its_edges() {
    let title = "Drawing from 3D \u{b7} +CP1";
    let tmp = tempfile::Builder::new().prefix("ecad-3d-card-").tempdir().unwrap();
    for (width, chosen, by_hand) in [(1920.0, true, false), (1920.0, true, true), (1920.0, false, true), (1000.0, true, true)] {
        let mut h = Harness::builder()
            .with_context_setup(ecad_app::shell::runtime::install_headless)
            .with_size(vec2(width, 1080.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                |ui, t: &mut App| {
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                },
                new_app(),
            );
        if chosen {
            h.state_mut().files.picker = std::sync::Arc::new(craft_host::ScriptedFiles::answering(Vec::new()));
        }
        h.state_mut().files.exchange = Some(Folder::at(tmp.path().join("a person's folder with a long name").join("ECADCraft").join("3D link")));
        h.run_steps(5);
        let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
        run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
        run(&mut h, "newpage", json!({"location": "+CP1"}));
        h.run_steps(3);
        h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::ThreeD);
        h.run_steps(4);
        if by_hand {
            click(&mut h, "A drawing from another program");
            h.run_steps(20);
        }
        for said in [None, Some("Wrote +CP1 for 3D: ")] {
            if let Some(words) = said {
                let folder = "a project folder with a long name/".repeat(4);
                let words =
                    format!("{words}12 devices, 3 rails, 4 trunking runs (2 without a size, 12 not in panel yet), C:/{folder}+CP1.panel.json.");
                let page = h.state().panel.active.expect("a page is shown");
                h.state_mut().settings.underlay_tab.result = Some((page, words));
                h.run_steps(3);
            }
            // The card clips what it holds to itself, so its shapes are those clipped as its title is.
            let shapes = &h.output().shapes;
            let holds_title = |s: &egui::Shape| matches!(s, egui::Shape::Text(t) if t.galley.text() == title);
            let card = shapes.iter().find(|s| holds_title(&s.shape)).expect("the card's title").clip_rect;
            let inside = shapes.iter().filter(|s| s.clip_rect == card).map(|s| s.shape.visual_bounding_rect()).filter(|r| r.is_positive());
            let mut count = 0;
            for r in inside {
                count += 1;
                assert!(card.expand(0.5).contains_rect(r), "at {width}, path chosen: {chosen}, by hand: {by_hand}: {r:?} is past the card {card:?}");
            }
            assert!(count > 6, "the card's lines, fields and buttons");
        }
    }
}

/// A project given on the program's command line is open before the program has worked out its folder for the 3D link.
#[test]
fn a_project_open_before_the_exchange_folder_is_known_gets_it_too() {
    let tmp = tempfile::Builder::new().prefix("ecad folder later ").tempdir().unwrap();
    let (mut h, _) = window(None);
    for (folder, said) in [(None, "A person sets it"), (Some(Folder::at(tmp.path())), "No drawing of +CP1 came from 3D yet")] {
        h.state_mut().set_exchange_folder(folder);
        let e = h.state_mut().cad.run("panelfrom3dinfo", json!({"location": "+CP1"})).unwrap_err().to_string();
        assert!(e.contains(said), "{e}");
    }
}
