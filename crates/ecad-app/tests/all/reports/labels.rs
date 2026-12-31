//! Release ▸ Labels on the demo project: one label for each end of a wire and core, one for each terminal, strip and device,
//! in the order they are used in, and a file for each kind ticked (docs/user/labels.md).

use std::collections::{BTreeMap, BTreeSet};

use ecad_app::reports::labels as dialog;
use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::reports::labels::LabelKind;
use ecad_model::Word as _;
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::common::{get_by_key, has_key, run_undrawn as run, save_both};
use crate::pages::project_panel::head;
use crate::shell::on_the_demo::{H, demo, ribbon};

fn rows(v: &Value) -> Vec<Value> {
    v["rows"].as_array().cloned().unwrap_or_else(|| panic!("{v}"))
}

fn labels(h: &mut H, kind: &str) -> Vec<Value> {
    rows(&run(h, "labels", json!({"kind": kind, "limit": 5000})))
}

fn text<'a>(r: &'a Value, key: &str) -> &'a str {
    r[key].as_str().unwrap_or_else(|| panic!("{key}: {r}"))
}

/// The unnamed of `kind`.
fn unnamed(h: &mut H, kind: &str) -> usize {
    let v = run(h, "labels", json!({}));
    assert!(rows(&v).is_empty(), "counts alone: {v}");
    let c = v["counts"].as_array().unwrap().iter().find(|c| c["kind"] == kind).unwrap().clone();
    usize::try_from(c["unnamed"].as_u64().unwrap()).unwrap()
}

/// Every wire of the wire list that is cut and has a number has a label at each end on a device, none twice and none missing.
#[test]
fn a_wire_and_a_core_have_a_label_at_each_end() {
    let (_tmp, mut h, _) = demo("labels-wires");
    // One more wire, which gets no number.
    run(&mut h, "setdefault", json!({"level": "project", "key": "wiring.number_auto", "value": "no"}));
    run(&mut h, "newpage", json!({}));
    for y in [250, 80] {
        run(&mut h, "place", json!({"symbol": "coil", "at": [100, y]}));
    }
    run(&mut h, "wire", json!({"points": [[100, 245], [100, 85]]}));
    let wires = rows(&run(&mut h, "wirelist", json!({"limit": 5000})));
    let cut = |w: &&Value| text(w, "core").is_empty() && !text(w, "cable").starts_with("Busbar");
    let mut due: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    let mut without = 0;
    for w in wires.iter().filter(cut) {
        match w["wire_number"].as_str() {
            Some(n) if !n.is_empty() => {
                let ends = ["from", "to"].map(|k| (n.to_string(), text(w, k).to_string()));
                due.insert(text(w, "wire").to_string(), ends.into_iter().collect());
            }
            _ => without += 1,
        }
    }
    assert!(!due.is_empty() && without > 0, "{} with a number, {without} without", due.len());
    let got = labels(&mut h, "wires");
    assert_eq!(got.len(), 2 * due.len(), "two for each wire");
    let mut had: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    for r in &got {
        had.entry(text(r, "wire").to_string()).or_default().insert((text(r, "label").to_string(), text(r, "this_end").to_string()));
    }
    assert_eq!(had, due);
    assert_eq!(unnamed(&mut h, "wires"), without, "those with no number are counted");

    // A core has its two ends too, and says its cable.
    let cores = labels(&mut h, "cable_cores");
    let used: BTreeSet<&str> = cores.iter().map(|r| text(r, "wire")).collect();
    assert_eq!(cores.len(), 2 * used.len());
    let in_a_cable = wires.iter().filter(|w| !text(w, "core").is_empty()).count();
    assert_eq!(used.len() + unnamed(&mut h, "cable_cores"), in_a_cable);
    assert!(!cores.is_empty() && cores.iter().all(|r| !text(r, "cable").is_empty()));

    // The project numbers no cores: the wire list leaves their number empty, and the label names the cable and the core.
    for r in &cores {
        assert_eq!(text(r, "label"), format!("{}:{}", text(r, "cable"), text(r, "core")));
    }

    // Each device's ends are together, and each location's.
    for key in ["location", "device"] {
        let mut runs: Vec<&str> = got.iter().map(|r| text(r, key)).collect();
        runs.dedup();
        assert_eq!(runs.len(), runs.iter().collect::<BTreeSet<_>>().len(), "{key}: {runs:?}");
    }
    // With its target the label says where this end goes.
    for r in rows(&run(&mut h, "labels", json!({"kind": "wires", "wire_label": "number_and_target"}))) {
        assert!(text(&r, "label").ends_with(&format!(" {}", text(&r, "this_end"))), "{r}");
    }
}

/// The labels of each location add up to the project's, and a location has those of the locations inside it.
#[test]
fn a_location_has_its_own_labels() {
    let (_tmp, mut h, _) = demo("labels-location");
    let all = labels(&mut h, "devices");
    let at: BTreeSet<String> = all.iter().map(|r| text(r, "location").to_string()).filter(|l| !l.is_empty()).collect();
    assert!(!at.is_empty());
    for l in at {
        let here = rows(&run(&mut h, "labels", json!({"kind": "devices", "location": l})));
        let inside = all.iter().filter(|r| text(r, "location") == l || text(r, "location").starts_with(&format!("{l}+"))).count();
        assert_eq!(here.len(), inside, "{l}");
    }
}

/// A terminal is labelled as the terminal plan names it, in the plan's order; a device's tag shows its location only as
/// the project's tags do.
#[test]
fn terminals_and_tags_read_as_the_project_shows_them() {
    let (_tmp, mut h, _) = demo("labels-tags");
    let got: Vec<(String, String)> =
        labels(&mut h, "terminals").iter().map(|r| (text(r, "strip").to_string(), text(r, "label").to_string())).collect();
    let p = h.state().project().unwrap().clone();
    let plan: Vec<(String, String)> = p
        .read(&mut h.state_mut().cad.session, |p, _| {
            p.reports().sorted_strips().iter().flat_map(|s| s.rows.iter().map(|r| (s.tag.clone(), r.shown.clone()))).collect()
        })
        .unwrap();
    assert!(!plan.is_empty());
    assert_eq!(got, plan);

    let strips = labels(&mut h, "terminal_strips");
    let devices = labels(&mut h, "devices");
    let ids = |v: &[Value]| v.iter().map(|r| text(r, "device").to_string()).collect::<BTreeSet<_>>();
    assert!(!strips.is_empty() && ids(&strips).is_disjoint(&ids(&devices)), "a strip is not a device's label too");

    let full = devices.iter().find(|r| !text(r, "location").is_empty()).unwrap().clone();
    assert!(text(&full, "label").contains(text(&full, "location")), "{full}");
    // The label goes on the device, where no page says its place: what the drawing's tags print does not change it.
    run(&mut h, "setdefault", json!({"level": "project", "key": "text.tag.form", "value": "full"}));
    assert_eq!(labels(&mut h, "devices"), devices);
}

/// Release ▸ Labels writes a file for each kind ticked with a line for each label, and changes nothing in the project.
#[test]
fn a_file_is_written_for_each_kind_ticked() {
    let deltas = Deltas::default();
    let (tmp, mut h) = super::orders::demo_drawn(&deltas);
    let before = head(&mut h);
    // The button of PLC's cards leads to it.
    h.state_mut().set_workspace(Workspace::Plc);
    h.state_mut().shell.state.set_tab(Tab::Cards);
    h.run_steps(4);
    ribbon(&mut h, "Labels");
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Release, Tab::Labels));
    h.run_steps(6);
    save_both(&mut h, &deltas, "labels");
    let tick = |k: LabelKind| format!("{}.{}", dialog::TICK, k.word());
    for k in [LabelKind::Cables, LabelKind::Terminals, LabelKind::TerminalStrips, LabelKind::CableCores] {
        get_by_key(&h, &tick(k)).click();
        h.run_steps(3);
    }
    let out = tmp.path().join("for the printer");
    let d = h.state_mut().shell.labels.as_mut().unwrap();
    d.folder = out.to_string_lossy().into_owned();
    d.qty = "2".into();
    h.run_steps(3);
    get_by_key(&h, dialog::EXPORT).click();
    h.run_steps(4);
    let note = h.state().shell.labels.as_ref().unwrap().note.clone();
    assert!(matches!(&note, Some(dialog::Note::Wrote(_))), "{note:?}");
    let read = |end: &str| {
        let f = std::fs::read_dir(&out).unwrap().map(|f| f.unwrap().path()).find(|f| f.to_string_lossy().ends_with(end)).unwrap();
        std::fs::read_to_string(f).unwrap()
    };
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 2, "wires and devices");
    let (wires, devices) = (read(" wire labels.csv"), read(" device labels.csv"));
    assert!(wires.starts_with('\u{feff}'));
    let n = labels(&mut h, "wires").len();
    let lines: Vec<&str> = wires.lines().skip(1).collect();
    assert_eq!(lines.len(), n, "a line for each label");
    assert!(lines.iter().all(|l| l.ends_with(",2")), "two of each");
    let tags: Vec<String> = labels(&mut h, "devices").iter().map(|r| text(r, "label").to_string()).collect();
    assert!(tags.iter().any(|t| t.starts_with(['-', '+', '='])));
    for (line, tag) in devices.lines().skip(1).zip(&tags) {
        assert!(line.starts_with(&format!("{tag},")), "the tag as it prints: {line}");
    }

    // What is chosen stays while the project is open, and the ribbon's Export writes the same.
    std::fs::remove_dir_all(&out).unwrap();
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(3);
    assert!(!has_key(&h, dialog::EXPORT));
    h.state_mut().set_workspace(Workspace::Release);
    h.state_mut().shell.state.set_tab(Tab::Labels);
    h.run_steps(4);
    ribbon(&mut h, "Export");
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 2);
    assert_eq!(head(&mut h), before, "nothing is recorded");
}

/// Labels are made in one place: no list has a button of its own for them.
#[test]
fn no_list_has_a_labels_button() {
    use ecad_app::commands::ribbon::{PageType, groups};
    for w in Workspace::ALL {
        // PLC's is the way to Release ▸ Labels.
        for tab in w.tabs().iter().filter(|_| w != Workspace::Plc) {
            let has = groups(w, *tab, PageType::default()).iter().flat_map(|g| g.buttons.iter()).any(|b| b.label == "Labels");
            assert!(!has, "{w:?} {tab:?}");
        }
    }
    assert!(Workspace::Release.tabs().contains(&Tab::Labels));
}
