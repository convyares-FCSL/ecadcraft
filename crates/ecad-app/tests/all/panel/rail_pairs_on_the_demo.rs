//! Panel pages as a printed panel pack lays them out, on the demo project's +CP1: one page of two rails with
//! everything mounted in their band of the plate, a terminal strip's front numbered in strip order, and a tag too wide
//! for its footprint written in full beside it. (See `docs/user/panel-layout.md`, "Views".) The tests check what is
//! drawn and where it lies relative to the items, never the layout's numbers.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_canvas::doc::EntityKind;
use ecad_engine::panel::draw::{PanelObject, PanelPart};
use ecad_model::look::TextKind;
use ecad_model::{PageId, PanelItemId};
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

fn opened(tag: &str) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-panel-pairs-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h)
}

fn page_of(v: &Value) -> PageId {
    v["page"].as_str().and_then(PageId::parse).unwrap()
}

fn item_of(v: &Value) -> PanelItemId {
    serde_json::from_value(v["item"].clone()).unwrap()
}

fn parts(h: &mut H, page: PageId) -> Vec<PanelPart> {
    let d = doc(h);
    let kept = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    ecad_engine::panel::draw::parts_on_page(
        &d,
        page,
        &ecad_engine::styles::draw::DrawStyles::new(&d, &ecad_model::palette::sheet::PAPER),
        &Default::default(),
        Some(&kept),
    )
}

fn texts(parts: &[PanelPart]) -> Vec<String> {
    parts
        .iter()
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

fn drawn(parts: &[PanelPart], of: PanelObject) -> bool {
    parts.iter().any(|p| p.of == of)
}

/// +CP1's existing rail (with the demo's devices), a second rail below it past the demo's trunking, and a third
/// further down.
fn three_rails(h: &mut H) -> (PageId, [PanelItemId; 3], PanelItemId) {
    let overview = page_of(&run(h, "newpage", json!({"location": "+CP1"})));
    let d = doc(h);
    let first = d.panel_items().iter().find(|(_, it)| it.is_rail()).map(|(id, _)| *id).expect("the demo's rail");
    let trunking = d.panel_items().iter().find(|(_, it)| !it.is_rail()).map(|(id, _)| *id).expect("the demo's trunking");
    let second = item_of(&run(h, "rail", json!({"location": "+CP1", "from": [50, 450], "length": 450})));
    let third = item_of(&run(h, "rail", json!({"location": "+CP1", "from": [50, 150], "length": 450})));
    (overview, [first, second, third], trunking)
}

/// One page of two rails shows both, with the trunking between them, and not the rail below, and follows a rail that
/// moves; the overview names that
/// page for each of the two; asking again opens it.
#[test]
fn a_page_of_two_rails_shows_their_band_of_the_plate() {
    let (_tmp, mut h) = opened("band");
    let (overview, [first, second, third], trunking) = three_rails(&mut h);
    let made = run(&mut h, "newpage", json!({"location": "+CP1", "rails": [first.hex(), second.hex()]}));
    let page = page_of(&made);
    assert_ne!(page, overview);
    let cut = parts(&mut h, page);
    assert!(drawn(&cut, PanelObject::Item(first)) && drawn(&cut, PanelObject::Item(second)), "both rails are on the page");
    assert!(drawn(&cut, PanelObject::Item(trunking)), "the trunking between them prints too");
    assert!(!drawn(&cut, PanelObject::Item(third)), "the rail below is another page's");
    let words = format!("detail: page {}", made["number"].as_str().unwrap());
    assert_eq!(texts(&parts(&mut h, overview)).iter().filter(|t| t.contains(&words)).count(), 2, "the overview names it for both rails");
    let again = run(&mut h, "newpage", json!({"location": "+CP1", "rails": [first.hex(), second.hex()]}));
    assert_eq!(page_of(&again), page, "the same rails open the same page");
    // The page follows its rails: moving the lower one down past where the band ended keeps it on the page, and the
    // band grows down with it.
    let bottom = |h: &mut H| {
        let d = doc(h);
        let enc = d.enclosures().values().next().unwrap().clone();
        ecad_electrical::panel::layout::layout(&d, page, &enc).and_then(|l| l.window).map(|w| w.lo.y.0).unwrap()
    };
    let before = bottom(&mut h);
    run(&mut h, "rail", json!({"item": second.hex(), "from": [50, 250]}));
    assert!(bottom(&mut h) < before, "the band reaches down to the moved rail");
    assert!(drawn(&parts(&mut h, page), PanelObject::Item(second)), "the moved rail is still on its page");
    assert!(!drawn(&parts(&mut h, page), PanelObject::Item(third)), "the rail below is still another page's");
    // A rectangle of the plate: the lowest rail alone, by its area.
    let low = page_of(&run(&mut h, "newpage", json!({"location": "+CP1", "area": {"lo": {"x": 0, "y": 100}, "hi": {"x": 500, "y": 200}}})));
    let cut = parts(&mut h, low);
    assert!(drawn(&cut, PanelObject::Item(third)) && !drawn(&cut, PanelObject::Item(first)), "the area shows what lies in it");
    let e = h.state_mut().cad.run("newpage", json!({"location": "+CP1", "area": {"lo": {"x": 0, "y": 0}, "hi": {"x": 99999, "y": 50}}}));
    assert!(e.is_err_and(|m| m.to_string().contains("runs off")), "an area off the plate is refused");
}

/// A terminal strip's front numbers its screws in strip order, however the schematics draw its terminals: position 1
/// relabelled 9 is drawn first on the schematic but numbered last on the front.
#[test]
fn a_strip_front_numbers_its_screws_in_strip_order() {
    let (_tmp, mut h) = opened("strip");
    let (_, [first, ..], _) = three_rails(&mut h);
    let x01 = doc(&mut h).components_tagged("-X01")[0];
    let positions = ecad_electrical::terminal_strips::accessories::positions(&doc(&mut h), x01);
    assert!(positions.len() >= 2, "{positions:?}");
    run(&mut h, "terminalblocklabel", json!({"strip": x01.hex(), "at": positions[0], "position": "99"}));
    let order = ecad_electrical::terminal_strips::accessories::positions(&doc(&mut h), x01);
    assert_eq!(order.last().map(String::as_str), Some("99"), "the relabelled position is last in strip order");
    let page = page_of(&run(&mut h, "newpage", json!({"location": "+CP1", "rail": first.hex()})));
    let rep = ecad_electrical::panel::footprint_of(&doc(&mut h), x01).unwrap().rep;
    let cut = parts(&mut h, page);
    // The bottom row of screw numbers, left to right.
    let mut labels: Vec<(f64, f64, String)> = cut
        .iter()
        .filter(|p| p.of == PanelObject::Footprint(rep) && p.text == Some(TextKind::PointLabel))
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) => Some((t.insert.y, t.insert.x, t.value.clone())),
            _ => None,
        })
        .collect();
    let low = labels.iter().map(|l| l.0).fold(f64::INFINITY, f64::min);
    labels.retain(|l| (l.0 - low).abs() < 1e-6);
    labels.sort_by(|a, b| a.1.total_cmp(&b.1));
    let row: Vec<String> = labels.into_iter().map(|l| l.2).collect();
    assert_eq!(row, order, "the front reads the strip's positions in strip order");
}

/// A footprint too narrow for its tag has the tag in full beside it, with a leader line; a tag that fits stays inside.
#[test]
fn a_tag_too_wide_for_its_footprint_is_written_beside_it() {
    let (_tmp, mut h) = opened("tags");
    let overview = page_of(&run(&mut h, "newpage", json!({"location": "+CP1"})));
    run(&mut h, "pageprops", json!({"page": overview.hex(), "scale": "1:10"}));
    let d = doc(&mut h);
    let cut = parts(&mut h, overview);
    use ecad_model::objects::panel_labels::{LabelKey, LabelShows, Labelled};
    let tag_of = |rep| PanelObject::Label(LabelKey { of: Labelled::Footprint(rep), shows: LabelShows::Tag });
    let mut outside = 0;
    for f in ecad_electrical::panel::footprints(&d, d.enclosures().keys().copied().next().unwrap()) {
        let tag = ecad_electrical::devices::tags::tag_words(&d, f.device);
        let tags: Vec<&ecad_canvas::doc::Text> = cut
            .iter()
            .filter(|p| p.of == tag_of(f.rep) && p.text == Some(TextKind::PanelTag))
            .filter_map(|p| match &p.kind {
                EntityKind::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        assert_eq!(tags.len(), 1, "{tag}: one tag");
        let t = tags[0];
        assert_eq!(t.value, tag, "{tag} is written in full");
        // Its outline is the only closed shape drawn for it here.
        let outline: Vec<(f64, f64)> = cut
            .iter()
            .filter(|p| p.of == PanelObject::Footprint(f.rep))
            .flat_map(|p| match &p.kind {
                EntityKind::LwPolyline(l) if l.closed => l.vertices.iter().map(|v| (v.p.x, v.p.y)).collect(),
                _ => Vec::new(),
            })
            .collect();
        let within = |v: Vec<f64>, x: f64| v.iter().any(|a| *a <= x) && v.iter().any(|a| *a >= x);
        let at = t.align_pt.unwrap_or(t.insert);
        if !(within(outline.iter().map(|p| p.0).collect(), at.x) && within(outline.iter().map(|p| p.1).collect(), at.y)) {
            outside += 1;
            let led = cut.iter().any(|p| p.of == tag_of(f.rep) && matches!(p.kind, EntityKind::Line(_)));
            assert!(led, "{tag}: a leader line goes to its footprint");
        }
    }
    assert!(outside > 0, "at 1:10 some footprint is too narrow for its tag");
}

/// A rail carries what is mounted on it: moving the demo's rail with `rail {item, from}` moves every device on it by
/// the same distance, in one transaction, and one undo puts the rail and its devices back.
#[test]
fn a_moved_rail_carries_its_devices() {
    let (_tmp, mut h) = opened("carry");
    let (_, [rail, ..], _) = three_rails(&mut h);
    let on_rail = |h: &mut H| {
        let d = doc(h);
        let mut v: Vec<(ecad_model::DeviceId, f64, f64)> = d
            .representations()
            .values()
            .filter_map(|r| match (&r.form, r.subject) {
                (ecad_model::Form::Footprint(p), ecad_model::Subject::Device(dev)) if p.rail == Some(rail) => Some((dev, p.at.x.0, p.at.y.0)),
                _ => None,
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v
    };
    let rail_y = |h: &mut H| match &doc(h).panel_items()[&rail].kind {
        ecad_model::PanelItemKind::Rail { from, .. } => from.y.0,
        _ => panic!("a rail"),
    };
    let before = on_rail(&mut h);
    assert!(before.len() >= 2, "the demo's rail holds its devices: {before:?}");
    let y0 = rail_y(&mut h);
    let n = doc(&mut h).panel_items().len();
    let r = run(&mut h, "rail", json!({"item": rail.hex(), "from": [50, 600]}));
    assert!(r["message"].as_str().unwrap().contains("device"), "the answer says the devices went with it: {r}");
    let dy = rail_y(&mut h) - y0;
    assert!(dy.abs() > 1.0, "the rail moved");
    let after = on_rail(&mut h);
    assert_eq!(after.len(), before.len(), "every device stays on the rail");
    for ((d, x0, y0), (_, x1, y1)) in before.iter().zip(&after) {
        assert!((x1 - x0).abs() < 1e-6 && (y1 - y0 - dy).abs() < 1e-6, "{d:?} moved with its rail");
    }
    assert_eq!(doc(&mut h).panel_items().len(), n, "nothing added or lost");
    run(&mut h, "undo", json!({}));
    assert_eq!(on_rail(&mut h), before, "one undo puts every device back");
    assert!((rail_y(&mut h) - y0).abs() < 1e-6, "and the rail");
}
