//! Update from 3D by clicks: one press takes what 3D sent; what needs a decision is asked in one dialog, with its preset chosen;
//! Cancel changes nothing; a project changed or a drawing sent meanwhile makes the list again; Detach and Follow 3D again; one way for
//! each enclosure. `ECAD_TESTER_SHOTS` takes the pictures of each state on the demo.

use std::path::PathBuf;
use std::time::Duration;

use ecad_app::languages::Language;
use ecad_app::panels::questions_from_3d::{ANSWER, CANCEL, DIALOG, UPDATE as TAKE};
use ecad_app::panels::three_d::{FOLLOW, STATE, UPDATE};
use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::panel::exchange_names::subfolder_name;
use ecad_engine::underlay::exchange_folder::Folder;
use ecad_model::DeviceId;
use ecad_model::objects::panel::DeviceDetail;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{click, doc, head, take};
use crate::pages::project_workspace::{H, harness};
use design::{design, move_to, of, written};

#[path = "../../../../ecad-engine/tests/all/from_3d/design.rs"]
mod design;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(2);
    v
}

/// A window with `+CP1`: `-K01` and `-K02` of 45 × 90 × 75 on a rail; and this machine's exchange folder.
struct Panel {
    h: H,
    dir: tempfile::TempDir,
    k: [DeviceId; 2],
}

impl Panel {
    fn new() -> Panel {
        let dir = tempfile::Builder::new().prefix("ecad from 3d ").tempdir().unwrap();
        let mut h = harness(Deltas::default());
        let k = [0.0, 60.0].map(|x| {
            let v = run(&mut h, "place", json!({"symbol": "coil", "at": [100.0 + x, 100.0]}));
            let d: DeviceId = serde_json::from_value(v["device"].clone()).unwrap();
            for (key, value) in [("location", "+CP1"), ("size", "45x90x75"), ("mounting", "rail")] {
                run(&mut h, "setprop", json!({"device": d, "key": key, "value": value}));
            }
            d
        });
        let page = run(&mut h, "newpage", json!({"location": "+CP1"}))["page"].clone();
        run(&mut h, "rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}));
        for (d, x) in k.iter().zip([100, 200]) {
            run(&mut h, "placefootprint", json!({"device": d, "page": page, "at": [x, 600]}));
        }
        h.state_mut().set_exchange_folder(Some(Folder::at(dir.path().join("3D link"))));
        let mut p = Panel { h, dir, k };
        p.three_d();
        p
    }

    /// Panels ▸ 3D, with what the folder holds read.
    fn three_d(&mut self) {
        self.h.state_mut().choose_workspace(Workspace::Panels);
        self.h.state_mut().shell.state.set_tab(Tab::ThreeD);
        self.settle();
    }

    /// Frames until nothing runs for the link, the folder looked into again.
    fn settle(&mut self) {
        settle(&mut self.h);
    }

    fn file(&mut self) -> PathBuf {
        let t = self.h.state_mut();
        let p = t.project().unwrap().clone();
        let (id, name) = p.read(&mut t.cad.session, |p, _| (p.id, p.name.clone())).unwrap();
        let sub = self.dir.path().join("3D link").join(subfolder_name(id, &name));
        std::fs::create_dir_all(&sub).unwrap();
        sub.join("+CP1.panel-drawing.json")
    }

    /// The panel as a design made from ECAD's export has it.
    fn design(&mut self) -> Value {
        design(&run(&mut self.h, "panelexport", json!({"location": "+CP1"}))["exchange"])
    }

    fn send(&mut self, design: &Value) {
        let file = self.file();
        std::fs::write(file, written(design)).unwrap();
        self.settle();
    }

    /// Press the card's Update from 3D, and let what it found be taken.
    fn press(&mut self) {
        self.three_d();
        self.h.get_by_id(UPDATE).click();
        self.settle();
    }

    /// The first drawing, with nothing changed in it, taken; the design that sent it.
    fn linked() -> (Panel, Value) {
        let mut p = Panel::new();
        let first = p.design();
        p.send(&first);
        p.press();
        assert!(!p.asks(), "nothing to ask: {:?}", p.error());
        let design = p.design();
        (p, design)
    }

    fn asks(&self) -> bool {
        self.h.query_by_id(DIALOG).is_some()
    }

    fn state(&self) -> String {
        self.h.get_by_id(STATE).accesskit_node().value().unwrap_or_default()
    }

    fn says(&self, words: &str) -> bool {
        self.h.query_all_by_label_contains(words).next().is_some()
            || self.h.query_all_by(|n| n.value().is_some_and(|v| v.contains(words))).next().is_some()
    }

    fn error(&self) -> Option<String> {
        self.h.state().settings.underlay_tab.error.clone()
    }

    fn x(&mut self, n: usize) -> f64 {
        let d = self.k[n];
        ecad_electrical::panel::footprint_of(&doc(&mut self.h), d).unwrap().place.at.x.0
    }

    fn width(&mut self, n: usize) -> f64 {
        let d = self.k[n];
        doc(&mut self.h).devices()[&d].datasheet.size.unwrap().width.0
    }

    fn answer(&mut self, n: usize, words: &str) {
        self.h.get_by_id(&format!("{ANSWER}.{n}.{words}")).click();
        self.h.run_steps(2);
    }

    /// With no other button of that name shown.
    fn ribbon_button_is_greyed(&self, label: &str) -> bool {
        self.h.get_by_label(label).accesskit_node().is_disabled()
    }

    fn press_in_dialog(&mut self, id: &str) {
        self.h.get_by_id(id).click();
        self.settle();
    }
}

fn settle(h: &mut H) {
    // Past the time between two looks at the folder.
    h.run_steps(130);
    for _ in 0..4 {
        assert!(h.state_mut().wait_from_3d(Duration::from_secs(20)), "the look at the folder ends");
        h.run_steps(3);
    }
}

/// `design` with `-K01`'s size changed: it is asked.
fn wider(design: &Value, k: DeviceId, width: f64) -> Value {
    let mut d = design.clone();
    of(&mut d, k)["size"][0] = json!(width);
    d
}

#[test]
fn one_press_takes_what_needs_no_question_in_one_step_that_undo_takes_back() {
    let (mut p, mut d) = Panel::linked();
    p.three_d();
    assert_eq!(p.state(), "Up to date with 3D");
    let k = p.k[0];
    move_to(&mut d, k, 140.0);
    d["left_out"] = json!([{"name": "Earth bar", "why": "no_device", "device": null}]);
    p.send(&d);
    assert!(p.state().starts_with("A drawing from 3D is waiting, sent at "), "{}", p.state());
    let before = head(&mut p.h);
    p.press();
    assert!(!p.asks());
    assert_eq!((head(&mut p.h), p.x(0)), (before + 1, 140.0));
    let said = p.h.state().intent_text();
    assert!(said.contains("+CP1 updated from 3D: -K01 moved") && said.contains("1 in 3D not placed"), "{said}");
    assert_eq!(p.h.state_mut().page_type(), ecad_app::commands::ribbon::PageType::Panel, "the layout page is shown");
    assert!(p.says("Earth bar (no device assigned)"), "Properties names what was left out");
    p.three_d();
    assert!(p.says("Earth bar (no device assigned)"), "and so does the card");
    run(&mut p.h, "u", json!({}));
    p.h.run_steps(2);
    assert_eq!(p.x(0), 100.0);
}

#[test]
fn a_question_is_answered_in_the_dialog_and_cancel_changes_nothing() {
    let (mut p, d) = Panel::linked();
    let k = p.k[0];
    p.send(&wider(&d, k, 54.0));
    let before = head(&mut p.h);
    p.press();
    assert!(p.asks());
    assert!(p.says("45 \u{d7} 90 \u{2192} 54 \u{d7} 90"), "both values");
    assert!(p.says("1 new picture"), "-K01's, whatever is answered");
    p.press_in_dialog(CANCEL);
    assert!(!p.asks());
    assert_eq!((head(&mut p.h), p.width(0)), (before, 45.0), "nothing changed");

    p.press();
    p.answer(0, "as in ecad");
    p.press_in_dialog(TAKE);
    assert!(!p.asks(), "{:?}", p.error());
    assert_eq!(p.width(0), 45.0, "ECAD's was kept");

    p.send(&wider(&d, k, 63.0));
    p.press();
    p.answer(0, "as in 3d");
    p.press_in_dialog(TAKE);
    assert_eq!(p.width(0), 63.0, "3D's was taken");
}

#[test]
fn a_project_changed_or_a_drawing_sent_meanwhile_makes_the_list_again() {
    let (mut p, d) = Panel::linked();
    let k = p.k;
    // Two sizes that make two questions; both are answered against their preset.
    let first = wider(&wider(&d, k[0], 54.0), k[1], 55.0);
    p.send(&first);
    p.press();
    p.answer(0, "as in ecad");
    p.answer(1, "as in ecad");
    // One of them is given another size here.
    run(&mut p.h, "setprop", json!({"device": k[0], "key": "size", "value": "50x90x75"}));
    p.settle();
    assert!(p.asks() && p.says("The project changed: the list was made again."));
    assert!(p.says("50 \u{d7} 90 \u{2192} 54 \u{d7} 90"), "with the value it has now");

    p.send(&wider(&first, k[0], 72.0));
    assert!(p.says("A newer drawing came from 3D: the list was made again."));
    assert!(p.says("50 \u{d7} 90 \u{2192} 72 \u{d7} 90"));
    p.answer(0, "as in 3d");
    let before = head(&mut p.h);
    p.press_in_dialog(TAKE);
    assert!(!p.asks());
    assert_eq!((head(&mut p.h), p.width(0), p.width(1)), (before + 1, 72.0, 45.0), "the answer to the question that asks the same was kept");
}

/// Update pressed before the window noticed that 3D sent again: the new list is shown, and nothing is recorded.
#[test]
fn update_looks_once_more_before_it_records() {
    let (mut p, d) = Panel::linked();
    let k = p.k[0];
    p.send(&wider(&d, k, 54.0));
    p.press();
    let (before, file) = (head(&mut p.h), p.file());
    std::fs::write(file, written(&wider(&d, k, 72.0))).unwrap();
    p.h.get_by_id(TAKE).click();
    p.h.run_steps(2);
    assert!(p.h.state_mut().wait_from_3d(Duration::from_secs(20)));
    p.h.run_steps(3);
    assert!(p.asks());
    assert_eq!((head(&mut p.h), p.width(0)), (before, 45.0));
    p.press_in_dialog(TAKE);
    assert_eq!(p.width(0), 72.0);
}

#[test]
fn a_detached_panel_says_so_where_the_button_stands_and_follows_again() {
    let (mut p, mut d) = Panel::linked();
    let k = p.k[0];
    move_to(&mut d, k, 140.0);
    p.send(&d);
    p.three_d();
    click(&mut p.h, "Detach from 3D");
    p.settle();
    assert_eq!(p.state(), "Detached from 3D");
    assert!(p.h.query_by_id(UPDATE).is_none(), "no update to press");
    assert!(p.ribbon_button_is_greyed("Update from 3D"), "nor in the ribbon");
    p.h.get_by_id(FOLLOW).click();
    p.settle();
    assert!(p.state().starts_with("A drawing from 3D is waiting"), "{}", p.state());
    p.press();
    if p.asks() {
        p.press_in_dialog(TAKE);
    }
    assert_eq!(p.x(0), 140.0);
}

#[test]
fn nothing_sent_an_unusable_file_and_no_folder_are_said_in_words() {
    let mut p = Panel::new();
    assert_eq!(p.state(), "Nothing sent from 3D yet");
    p.press();
    assert!(p.error().is_some_and(|e| e.contains("No drawing of +CP1 came from 3D yet")), "{:?}", p.error());
    let d = p.design();
    let file = p.file();
    std::fs::write(file, &written(&d)[..500]).unwrap();
    p.settle();
    assert_eq!(p.state(), "The drawing from 3D cannot be used");
    p.h.state_mut().set_exchange_folder(None);
    p.settle();
    assert!(p.h.query_by_id(UPDATE).is_none());
    click(&mut p.h, "Update from 3D");
    p.settle();
    assert_eq!(p.error().as_deref(), Some("ECAD cannot find your home folder, so there is no folder for the 3D link."));
}

/// An enclosure with a drawing placed on a page of its own keeps that page's buttons and is not updated onto its layout page; one that
/// took an update has no drawing placed.
#[test]
fn an_enclosure_shows_one_way_from_3d_only() {
    let line = "0\nLINE\n8\n0\n10\n10\n20\n10\n11\n200\n21\n10\n";
    let dxf = format!("0\nSECTION\n2\nENTITIES\n{line}0\nENDSEC\n0\nEOF\n");
    let mut p = Panel::new();
    assert!(p.h.query_by_label("Update drawing").is_none() && p.h.query_by_label("Place drawing").is_none());
    let x = run(&mut p.h, "panelexport", json!({"location": "+CP1"}));
    let map = json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": {"bytes": dxf.len()}, "built_from": x["fingerprint"],
        "enclosure": x["exchange"]["enclosure"]["id"], "sheet": {"name": "Panel +CP1", "size": [420, 297]},
        "views": [{"name": "Front", "looks_at": "plate", "devices": []}]
    });
    run(&mut p.h, "underlay", json!({"location": "+CP1", "dxf": dxf, "map": map.to_string()}));
    p.three_d();
    assert!(p.h.query_by_label("Update drawing").is_some() && p.h.query_by_label("Update from 3D").is_none());
    let layout = doc(&mut p.h).pages().iter().find(|(_, x)| x.kind.enclosure().is_some()).map(|(id, _)| *id).unwrap();
    p.h.state_mut().show_page(layout).unwrap();
    p.settle();
    let d = p.design();
    p.send(&d);
    assert!(p.h.query_by_label("Update from 3D").is_none(), "nor on its layout page, though a drawing waits");

    let (mut p, _) = Panel::linked();
    p.three_d();
    assert!(p.h.query_by_label("A drawing from another program").is_none());
}

/// Checks' button on the row runs the update, and the page's Device detail is chosen in Properties.
#[test]
fn the_check_row_goes_to_the_update_and_properties_set_the_device_detail() {
    let (mut p, d) = Panel::linked();
    run(&mut p.h, "setprop", json!({"device": p.k[1], "key": "size", "value": "40x90x75"}));
    let t = p.h.state_mut();
    let project = t.project().unwrap().clone();
    let rows = project
        .configure(&mut t.cad.session, |p| {
            p.checks().rows().filter(|c| c.kind == ecad_electrical::checks::Kind::DiffersFrom3d).cloned().collect::<Vec<_>>()
        })
        .unwrap();
    let e = *doc(&mut p.h).enclosures().keys().next().unwrap();
    assert_eq!(rows.iter().map(|r| r.fix).collect::<Vec<_>>(), [Some(ecad_electrical::checks::Fix::UpdateFrom3d(e))]);
    let k = p.k[0];
    p.send(&wider(&d, k, 54.0));
    p.h.state_mut().panel_action(ecad_app::pages::project_panel::Action::UpdateFrom3d(e));
    p.settle();
    assert!(p.asks(), "the size differs");
    p.press_in_dialog(CANCEL);

    let layout = doc(&mut p.h).pages().iter().find(|(_, x)| x.kind.enclosure().is_some()).map(|(id, _)| *id).unwrap();
    p.h.state_mut().show_page(layout).unwrap();
    p.settle();
    let label = p.h.get_all_by_label("Device detail").next().is_some();
    assert!(label, "Properties has the field");
    run(&mut p.h, "pageprops", json!({"page": layout, "device_detail": "off"}));
    let ecad_model::PageKind::PanelLayout { view, .. } = doc(&mut p.h).pages()[&layout].kind else { panic!("a panel page") };
    assert_eq!(view.device_detail, DeviceDetail::Off);
}

/// Every state on the demo's `+CP1`, for a person to look at.
#[test]
fn the_states_on_the_demo() {
    let dir = tempfile::Builder::new().prefix("ecad from 3d demo ").tempdir().unwrap();
    let deltas = Deltas::default();
    let mut h = harness(deltas.clone());
    let path = crate::checks::ui::demo_file(dir.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().set_exchange_folder(Some(Folder::at(dir.path().join("3D link"))));
    run(&mut h, "newpage", json!({"location": "+CP1"}));
    let mut p = Panel { h, dir, k: [DeviceId(0), DeviceId(0)] };
    let shot = |p: &Panel, name: &str| drop(take(&p.h, &deltas, name));
    p.three_d();
    shot(&p, "1-nothing-sent.png");
    let first = p.design();
    p.send(&first);
    p.three_d();
    shot(&p, "2-waiting.png");
    p.press();
    if p.asks() {
        shot(&p, "3-first-questions.png");
        p.press_in_dialog(TAKE);
    }
    shot(&p, "4-updated.png");
    let mut d = p.design();
    let placed = |v: &Value| !v["placement"].is_null() && v["size"].is_array();
    let ids: Vec<usize> = (0..d["devices"].as_array().unwrap().len()).filter(|i| placed(&d["devices"][*i])).collect();
    assert!(ids.len() > 6, "the demo's panel holds devices");
    let id_of = |d: &Value, i: usize| -> DeviceId { serde_json::from_value(json!(d["devices"][i]["id"].as_str().unwrap()[4..])).unwrap() };
    // Moved in 3D alone, a new size, moved on both sides, gone from 3D, and a part with no device.
    let x = d["devices"][ids[0]]["placement"]["at"][0].as_f64().unwrap();
    d["devices"][ids[0]]["placement"]["at"][0] = json!(x + 3.0);
    let w = d["devices"][ids[1]]["size"][0].as_f64().unwrap();
    d["devices"][ids[1]]["size"][0] = json!(w + 4.5);
    let both = id_of(&d, ids[2]);
    let x = d["devices"][ids[2]]["placement"]["at"][0].as_f64().unwrap();
    d["devices"][ids[2]]["placement"]["at"][0] = json!(x + 7.0);
    run(&mut p.h, "panelmove", json!({"device": both, "by": [2, 0]}));
    d["devices"].as_array_mut().unwrap().remove(ids[3]);
    d["left_out"] = json!([{"name": "Earth bar", "why": "no_device", "device": null}, {"name": "Lifting eye", "why": "off_face", "device": null}]);
    p.send(&d);
    p.press();
    assert!(p.asks(), "{:?}", p.error());
    shot(&p, "5-questions.png");
    p.press_in_dialog(TAKE);
    assert!(!p.asks());
    shot(&p, "6-updated-with-answers.png");
    p.three_d();
    shot(&p, "7-up-to-date.png");
    click(&mut p.h, "Detach from 3D");
    p.settle();
    shot(&p, "8-detached.png");
    p.h.get_by_id(FOLLOW).click();
    p.settle();

    // The form of the layout page, and the dialog and the card in the other languages, which need more room.
    d["devices"][ids[1]]["size"][0] = json!(w + 9.0);
    let mut parts = 0;
    for i in &ids[4..] {
        if let Some(x) = d["devices"].get_mut(*i).filter(|x| x["size"].is_array()) {
            x["size"][1] = json!(x["size"][1].as_f64().unwrap() + 6.0);
            parts += 1;
        }
    }
    assert!(parts > 2);
    p.send(&d);
    p.h.state_mut().shell.state.set_tab(Tab::Layout);
    p.settle();
    p.h.get_by_label("Device detail").scroll_to_me();
    p.h.run_steps(20);
    shot(&p, "9-properties.png");
    p.h.get_by_label("Detach from 3D").scroll_to_me();
    p.h.run_steps(20);
    shot(&p, "9-properties-link.png");
    for (language, code) in [(Language::German, "de"), (Language::French, "fr")] {
        p.h.state_mut().shell.state.language = language;
        p.three_d();
        shot(&p, &format!("10-card-{code}.png"));
        p.press();
        assert!(p.asks());
        shot(&p, &format!("11-questions-{code}.png"));
        p.press_in_dialog(CANCEL);
    }
    p.h.state_mut().shell.state.language = Language::English;
    let file = p.file();
    std::fs::write(file, &written(&d)[..500]).unwrap();
    p.three_d();
    shot(&p, "12-unusable.png");
}
