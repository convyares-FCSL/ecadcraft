//! The labels of a panel layout page (docs/user/panel-layout.md, "Labels"), on the demo project: what the page shows, a
//! label changed by itself, and what keeps and what follows when the project changes.

use crate::shell::on_the_demo::{H, demo};
use ecad_canvas::doc::{EntityKind, Handle};
use ecad_engine::panel::draw::{PanelObject, PanelPart};
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, OwnLabel, PanelLabels};
use ecad_model::{DeviceId, Document, PageId, PageKind};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::pages::project_panel::{doc, head};

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    h.run_steps(2);
    v
}

/// The demo with its panel layout page shown.
fn panel(tag: &str) -> (tempfile::TempDir, H, String, PageId) {
    let (tmp, mut h, path) = demo(tag);
    let d = doc(&mut h);
    let page = *d.page_order().iter().find(|p| matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.state_mut().fit_sheet();
    h.run_steps(4);
    (tmp, h, path, page)
}

fn labels(h: &mut H, page: PageId) -> PanelLabels {
    doc(h).pages()[&page].panel_labels.clone()
}

fn device(d: &Document, tag: &str) -> DeviceId {
    d.components_tagged(tag)[0]
}

fn key(d: &Document, tag: &str, shows: LabelShows) -> LabelKey {
    LabelKey { of: Labelled::Footprint(ecad_electrical::panel::footprint_of(d, device(d, tag)).expect("on the panel").rep), shows }
}

fn parts(d: &Document, page: PageId) -> Vec<PanelPart> {
    let styles = ecad_engine::styles::draw::DrawStyles::new(d, &ecad_model::palette::sheet::PAPER);
    ecad_engine::panel::draw::parts_on_page(d, page, &styles, &Default::default(), None)
}

/// What label `k` says and where its text stands, when it is drawn.
fn said(d: &Document, page: PageId, k: LabelKey) -> Option<(String, f64, f64)> {
    parts(d, page).iter().filter(|p| p.of == PanelObject::Label(k)).find_map(|p| match &p.kind {
        EntityKind::Text(t) => t.align_pt.map(|a| (t.value.clone(), a.x, a.y)),
        _ => None,
    })
}

/// The handles of what label `k` draws on the page shown, its text first.
fn handles(h: &mut H, page: PageId, k: LabelKey) -> Vec<Handle> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let all = p.read(&mut t.cad.session, |p, _| p.pages[&page].map.panel_handles(PanelObject::Label(k))).unwrap();
    let d = t.cad.session.doc().unwrap();
    let is_text = |x: &Handle| d.model.iter().any(|e| e.handle == *x && matches!(e.kind, EntityKind::Text(_)));
    let (mut texts, rest): (Vec<Handle>, Vec<Handle>) = all.into_iter().partition(is_text);
    texts.extend(rest);
    texts
}

#[test]
fn a_page_shows_tags_or_bom_refs_and_a_new_device_is_labelled_too() {
    let (_tmp, mut h, _, page) = panel("labels-rule");
    assert!(labels(&mut h, page).is_default(), "a page starts with its tags");
    let k01 = key(&doc(&mut h), "-K01", LabelShows::Tag);
    let bom = LabelKey { shows: LabelShows::BomRef, ..k01 };
    assert_eq!(said(&doc(&mut h), page, k01).unwrap().0, "-K01");
    assert_eq!(said(&doc(&mut h), page, bom), None);

    run(&mut h, "panelautoplace", json!({"page": page, "labels": "bom-refs"}));
    assert_eq!(said(&doc(&mut h), page, k01), None, "only the BOM refs");
    assert!(said(&doc(&mut h), page, bom).is_some());
    // Each is one step, and saying the same again is none.
    let at = head(&mut h);
    let again = run(&mut h, "panelautoplace", json!({"page": page, "labels": "bom-refs"}));
    assert_eq!((again["changed"].as_bool(), head(&mut h)), (Some(false), at));
    run(&mut h, "undo", json!({}));
    assert!(labels(&mut h, page).is_default());
    run(&mut h, "redo", json!({}));

    // A device placed later is labelled as the page is; with no part it is on no row of the BOM.
    run(&mut h, "removefootprint", json!({"device": "-K01"}));
    run(&mut h, "placefootprint", json!({"device": "-K01", "at": [265, 60], "page": page}));
    let again = key(&doc(&mut h), "-K01", LabelShows::BomRef);
    assert!(said(&doc(&mut h), page, again).is_some());
    let h01 = key(&doc(&mut h), "-H01", LabelShows::BomRef);
    assert_eq!(said(&doc(&mut h), page, h01).unwrap().0, "?");
    // One taken off the BOM on purpose misses nothing.
    run(&mut h, "partset", json!({"device": "-H01", "on_bom": "left_out"}));
    assert_eq!(said(&doc(&mut h), page, h01), None);

    // A wrong word is refused with the words there are.
    let e = h.state_mut().cad.run("panellabel", json!({"page": page, "shows": "bom-ref", "look": "bubble"})).unwrap_err().to_string();
    assert!(["inline", "leader", "balloon", "none"].iter().all(|w| e.contains(w)), "{e}");
}

#[test]
fn a_dragged_label_stays_where_it_was_put() {
    let (_tmp, mut h, path, page) = panel("labels-drag");
    run(&mut h, "panelautoplace", json!({"page": page, "labels": "both"}));
    let k = key(&doc(&mut h), "-K01", LabelShows::BomRef);
    let (_, x, y) = said(&doc(&mut h), page, k).unwrap();

    // Its whole group is moved, as a drag by its grip or MOVE moves it.
    let hs: Vec<String> = handles(&mut h, page, k).iter().map(|x| x.hex()).collect();
    assert!(hs.len() >= 3, "a balloon is a number, a circle and a line");
    run(&mut h, "move", json!({"handles": hs, "delta": [25.0, 12.0]}));
    let placed = |h: &mut H| match labels(h, page).own.get(&k) {
        Some(OwnLabel::Shown { look: LabelLook::Balloon, place: LabelPlace::ByHand(o) }) => (o.x.0, o.y.0),
        other => panic!("placed by hand: {other:?}"),
    };
    let offset = placed(&mut h);
    let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 0.05;
    let stands = |h: &mut H| said(&doc(h), page, k).map(|(_, x, y)| (x, y)).unwrap();
    assert!(near(stands(&mut h), (x + 25.0, y + 12.0)));
    run(&mut h, "undo", json!({}));
    assert!(labels(&mut h, page).own.is_empty(), "a drag is one step");
    run(&mut h, "redo", json!({}));

    // Auto place leaves it, and spreads the others clear of it.
    run(&mut h, "panelautoplace", json!({"page": page, "labels": "bom-refs"}));
    assert_eq!(placed(&mut h), offset);
    assert!(near(stands(&mut h), (x + 25.0, y + 12.0)));
    // It moves with its device.
    let was = stands(&mut h);
    run(&mut h, "panelmove", json!({"device": "-K01", "by": [0, -40]}));
    assert!(stands(&mut h).1 < was.1 - 1.0, "it went down with its device");
    assert_eq!(placed(&mut h), offset);
    // Written, closed and opened again.
    h.state_mut().write_rest().unwrap();
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    assert_eq!(placed(&mut h), offset);

    // Back to automatic: nothing of it is kept.
    run(&mut h, "panellabel", json!({"page": page, "devices": ["-K01"], "shows": "bom-ref", "place": "auto"}));
    assert!(labels(&mut h, page).own.is_empty());
    run(&mut h, "undo", json!({}));
    assert_eq!(placed(&mut h), offset);
}

#[test]
fn a_label_is_deleted_by_itself_and_goes_with_its_footprint() {
    let (_tmp, mut h, _, page) = panel("labels-delete");
    let k = key(&doc(&mut h), "-K01", LabelShows::Tag);
    let text = handles(&mut h, page, k)[0].hex();
    run(&mut h, "erase", json!({"handles": [text]}));
    assert_eq!(labels(&mut h, page).own.get(&k), Some(&OwnLabel::Removed));
    run(&mut h, "undo", json!({}));
    assert!(labels(&mut h, page).own.is_empty(), "one step");
    run(&mut h, "redo", json!({}));
    let d = doc(&mut h);
    assert!(ecad_electrical::panel::footprint_of(&d, device(&d, "-K01")).is_some(), "the device stays");
    assert_eq!(said(&d, page, k), None);
    // Auto place does not bring it back; asking for it does.
    run(&mut h, "panelautoplace", json!({"page": page, "labels": "both"}));
    assert_eq!(said(&doc(&mut h), page, k), None);
    run(&mut h, "panellabel", json!({"page": page, "devices": ["-K01"], "shows": "tag", "look": "leader"}));
    assert!(said(&doc(&mut h), page, k).is_some());

    // Taken off the panel, its label goes too, in the same step.
    run(&mut h, "removefootprint", json!({"device": "-K01"}));
    assert!(labels(&mut h, page).own.is_empty());
    run(&mut h, "undo", json!({}));
    assert!(labels(&mut h, page).own.contains_key(&k));
}

/// Group the parts list by `field`; `none` takes its headings off.
fn grouped(h: &mut H, field: &str) {
    let by =
        if field == "none" { json!({"report": "Parts list", "no_group": true}) } else { json!({"report": "Parts list", "group": {"field": field}}) };
    run(h, "report", by);
}

/// The Item number the BOM page prints on the row that lists `tag`.
fn printed(h: &mut H, tag: &str) -> String {
    use ecad_electrical::pages::generated::Laid;
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let d = p.ledger.document();
        let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
        let l = Laid::of(d, page, ecad_model::GenKind::Report, Some(p.reports()));
        let at = |a: &str, b: &str| l.cols.iter().position(|(n, _)| n == a || n == b).unwrap();
        let (item, tags) = (at("Item", "Item"), at("Tags", "Tag"));
        l.rows.iter().find(|r| r.cells.get(tags).is_some_and(|c| c.split(", ").any(|x| x == tag))).map(|r| r.cells[item].clone()).unwrap()
    })
    .unwrap()
}

#[test]
fn a_bom_ref_is_the_item_the_bom_page_prints() {
    let (_tmp, mut h, _, page) = panel("labels-bom");
    run(&mut h, "panelautoplace", json!({"page": page, "labels": "bom-refs"}));
    let k = key(&doc(&mut h), "-K01", LabelShows::BomRef);
    // What the open page draws, not what it would draw afresh.
    let shown = |h: &mut H| {
        let text = handles(h, page, k)[0];
        let d = h.state_mut().cad.session.doc().unwrap();
        let e = d.model.iter().find(|e| e.handle == text).unwrap();
        let EntityKind::Text(t) = &e.kind else { panic!("a label has its text") };
        t.value.clone()
    };
    let first = printed(&mut h, "-K01");
    assert_eq!(shown(&mut h), first);
    // A part on a device the BOM lists before it moves its row down.
    run(&mut h, "partset", json!({"device": "-F11", "manufacturer": "Generic", "manufacturer_part_no": "OL-2.5A"}));
    let next = printed(&mut h, "-K01");
    assert_ne!(first, next);
    assert_eq!(shown(&mut h), next);
    run(&mut h, "undo", json!({}));
    assert_eq!(shown(&mut h), first);
    // So does grouping the BOM page another way.
    run(&mut h, "report", json!({"report": "Parts list", "form": "ruled"}));
    let mut seen = std::collections::BTreeSet::new();
    for group in ["device_type", "none", "location"] {
        grouped(&mut h, group);
        let item = printed(&mut h, "-K01");
        assert_eq!(shown(&mut h), item, "{group}");
        // The BOM table and its CSV give the same number.
        let rows = run(&mut h, "bom", json!({}));
        let row = rows["rows"].as_array().unwrap().iter().find(|r| r["tags"].as_str().is_some_and(|t| t.contains("-K01"))).unwrap().clone();
        assert_eq!(row["item"].as_str(), Some(item.as_str()), "{group}: {row}");
        seen.insert(item);
    }
    assert!(seen.len() > 1, "the grouping changes the number: {seen:?}");
}

#[test]
fn the_ribbon_and_the_device_card_change_labels_by_keyboard_and_name() {
    let (_tmp, mut h, _, page) = panel("labels-ui");
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Layout);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    let press = |h: &mut H, name: &str| {
        // The Device card's choices have the same names; the ribbon's are buttons.
        let button = |n: &egui_kittest::Node<'_>| n.accesskit_node().role() == Role::Button && n.rect().top() < 260.0;
        let node = h.query_all_by_label(name).find(button).unwrap_or_else(|| panic!("a button named {name}"));
        node.focus();
        h.run_steps(2);
        h.key_press(eframe::egui::Key::Enter);
        h.run_steps(4);
    };
    // Nothing picked: the whole page.
    press(&mut h, "BOM ref");
    press(&mut h, "Balloon");
    assert_eq!(labels(&mut h, page).bom_ref, Some(LabelLook::Balloon));
    press(&mut h, "Auto place");
    press(&mut h, "Tags");
    assert!(labels(&mut h, page).is_default());

    // A device picked: its own.
    let k = key(&doc(&mut h), "-K01", LabelShows::Tag);
    let hs = handles(&mut h, page, k);
    h.state_mut().cad.session.set_selection(hs);
    h.run_steps(6);
    press(&mut h, "Tag");
    press(&mut h, "Leader");
    let own = labels(&mut h, page).own;
    assert_eq!(own.get(&k), Some(&OwnLabel::Shown { look: LabelLook::Leader, place: LabelPlace::Auto }), "{own:?}");
    assert_eq!(own.len(), 1);
    use crate::common::ById;
    assert!(h.query_by_id("ecad.panel.labels.tag").is_some(), "the Device card lists its labels");
    // Its list there, then Place automatically once it was dragged.
    h.get_by_id("ecad.panel.labels.tag").click();
    h.run_steps(3);
    h.query_all_by_label("Balloon").last().expect("the looks").click();
    h.run_steps(4);
    let shown = |h: &mut H| labels(h, page).own.get(&k).cloned();
    assert_eq!(shown(&mut h), Some(OwnLabel::Shown { look: LabelLook::Balloon, place: LabelPlace::Auto }));
    assert!(h.query_by_id("ecad.panel.labels.tag.auto").is_none(), "it stands automatically");
    run(&mut h, "panellabel", json!({"page": page, "devices": ["-K01"], "shows": "tag", "place": {"by_hand": {"x": 15.0, "y": 25.0}}}));
    h.run_steps(4);
    h.get_by_id("ecad.panel.labels.tag.auto").click();
    h.run_steps(4);
    assert_eq!(shown(&mut h), Some(OwnLabel::Shown { look: LabelLook::Balloon, place: LabelPlace::Auto }));
}
