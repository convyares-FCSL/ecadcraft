//! Wire label forms and the tags' function and location on the demo (docs/user/wires.md, "Wire labels"; docs/user/devices.md, "Tags"):
//! `above` (one run, the default) or `inline` (the number in a gap of the wire or, when the project says so, in a box, size and colour beside it); a
//! symbol's tag prefixed with its function and location where its box says otherwise, or bare.

use ecad_electrical::wires::labels::{INLINE_LENGTH, LabelShape, WireLabel, label_box};
use ecad_model::{Document, PageId, Pt};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// Page `n` (1-based) of the demo.
fn page(d: &Document, n: usize) -> PageId {
    d.page_order()[n - 1]
}

fn labels(d: &Document, p: PageId) -> Vec<WireLabel> {
    ecad_engine::wires::draw::labels_on_page(d, p)
}

/// Whether box `b` holds point `p`.
fn holds(b: (Pt, Pt), p: Pt) -> bool {
    p.x >= b.0.x - 1e-6 && p.x <= b.1.x + 1e-6 && p.y >= b.0.y - 1e-6 && p.y <= b.1.y + 1e-6
}

/// Whether two boxes overlap.
fn meet(a: (Pt, Pt), b: (Pt, Pt)) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

#[test]
fn inline_labels_sit_on_their_wires_clear_of_each_other() {
    let (tmp, mut h, _) = demo("label-inline");
    let dir = tmp.path().to_path_buf();
    let d = doc(&mut h);
    let p2 = page(&d, 2);
    assert!(labels(&d, p2).iter().all(|l| l.shape == LabelShape::Above), "above is the default");
    run(&mut h, "setdefault", json!({"key": "wiring.label_form", "value": "inline"}));
    let d = doc(&mut h);
    let ls = labels(&d, p2);
    assert!(!ls.is_empty());
    for l in &ls {
        let LabelShape::Inline(i) = &l.shape else { panic!("inline: {l:?}") };
        // The box is on its own wire: its centre lies on the route it labels.
        let route = d.representations().get(&l.rep).and_then(|r| match r.subject {
            ecad_model::Subject::Route(x) => d.routes().get(&x),
            _ => None,
        });
        let on_wire = route.is_some_and(|r| {
            r.points
                .windows(2)
                .any(|s| holds((Pt::new(s[0].x.min(s[1].x), s[0].y.min(s[1].y)), Pt::new(s[0].x.max(s[1].x), s[0].y.max(s[1].y))), l.at))
        });
        assert!(on_wire, "{} sits on its wire", i.number);
        // The number alone in the box; size and colour beside it, smaller.
        assert!(i.size.as_deref().is_none_or(|s| !i.number.contains(s)), "{i:?}");
        assert!(i.side_height < l.height && i.across >= l.height && i.length > i.across, "{i:?}");
        assert!(!i.boxed && i.length < INLINE_LENGTH, "a gap as long as its number: {i:?}");
        assert!(i.size.is_some() || i.colour.is_some() || !l.text.contains(' '), "{l:?}");
    }
    for (k, a) in ls.iter().enumerate() {
        for b in ls.iter().skip(k + 1) {
            assert!(!meet(label_box(a), label_box(b)), "{} and {} touch", a.text, b.text);
        }
    }
    // Printed: a wipeout hides the wire under each number.
    let out = dir.join("dxf");
    let _ = std::fs::remove_dir_all(&out);
    run(&mut h, "exportdxf", json!({"folder": out.to_string_lossy(), "scope": {"pages": "2"}}));
    let dxf: String = std::fs::read_dir(&out).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap_or_default()).collect();
    assert!(dxf.lines().any(|l| l.trim() == "WIPEOUT"), "the gaps print");
    // AutoCAD reads such an area only from a file that declares its class.
    let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
    assert!(lines.windows(3).any(|l| l == ["CLASS", "1", "WIPEOUT"]), "the file declares them");
}

/// The wipeouts on the page shown: whether each has its line drawn.
fn outlined(h: &H) -> Vec<bool> {
    let d = h.state().cad.session.doc().unwrap();
    d.model.iter().filter_map(|e| if let ecad_canvas::doc::EntityKind::Wipeout(w) = &e.kind { Some(w.line) } else { None }).collect()
}

/// The box round an inline number is the project's choice and off until then; the wire is one wire either way, and with it off
/// the project holds nothing of it.
#[test]
fn a_box_round_an_inline_number_is_a_choice() {
    let (_tmp, mut h, _) = demo("label-box");
    let p2 = page(&doc(&mut h), 2);
    h.state_mut().show_page(p2).unwrap();
    h.run_steps(3);
    let checks = |h: &mut H| run(h, "checks", json!({}))["total"].clone();
    let before = (doc(&mut h), checks(&mut h));
    run(&mut h, "setdefault", json!({"key": "wiring.label_form", "value": "inline"}));
    let gaps = outlined(&h);
    assert!(!gaps.is_empty() && gaps.iter().all(|line| !line), "gaps: {gaps:?}");
    run(&mut h, "setdefault", json!({"key": "wiring.label_box", "value": "yes"}));
    assert!(outlined(&h).iter().all(|line| *line));
    let d = doc(&mut h);
    let boxed = |l: &WireLabel| matches!(&l.shape, LabelShape::Inline(i) if i.boxed && i.length >= INLINE_LENGTH && i.across > l.height);
    assert!(labels(&d, p2).iter().all(boxed));
    assert_eq!((d.routes(), d.wires()), (before.0.routes(), before.0.wires()));
    run(&mut h, "setdefault", json!({"key": "wiring.label_box", "value": "no"}));
    assert_eq!(doc(&mut h).display().get("wiring.label_box"), None, "left out when off");
    assert_eq!(checks(&mut h), before.1, "a gap is no open end");
}

/// The pictures, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_inline_numbers_with_and_without_a_box() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.run_steps(3);
    let p2 = page(&doc(&mut h), 2);
    h.state_mut().show_page(p2).unwrap();
    run(&mut h, "setdefault", json!({"key": "wiring.label_form", "value": "inline"}));
    let at = labels(&doc(&mut h), p2).into_iter().find(|l| l.text.starts_with("L2-02")).unwrap().at;
    for (name, value) in [("gap", "no"), ("box", "yes")] {
        run(&mut h, "setdefault", json!({"key": "wiring.label_box", "value": value}));
        run(&mut h, "zoom", json!({"mode": "extents"}));
        drop(crate::canvas::mouse::shot(&h, &deltas, &out.join(format!("{name}-page.png"))));
        run(&mut h, "zoom", json!({"mode": "window", "p1": [at.x - 60.0, at.y - 35.0], "p2": [at.x + 60.0, at.y + 35.0]}));
        drop(crate::canvas::mouse::shot(&h, &deltas, &out.join(format!("{name}-near.png"))));
    }
}

#[test]
fn tags_that_show_neither_leave_the_function_and_location_to_the_boxes() {
    let (_tmp, mut h, _) = demo("tags-bare");
    let tags = |h: &mut H| -> Vec<String> {
        let d = doc(h);
        d.page_order()
            .iter()
            .flat_map(|p| ecad_engine::devices::draw::texts_on_page(&d, *p))
            .filter(|t| t.of == ecad_electrical::devices::texts::TextOf::Tag)
            .map(|t| t.value)
            .collect()
    };
    let before = tags(&mut h);
    assert!(before.iter().any(|t| t.starts_with('=') || t.starts_with('+')), "shown by default: {before:?}");
    run(&mut h, "setdefault", json!({"key": "tags.location", "value": "none"}));
    run(&mut h, "setdefault", json!({"key": "tags.function", "value": "none"}));
    let after = tags(&mut h);
    assert!(after.iter().all(|t| !t.starts_with('=') && !t.starts_with('+')), "{after:?}");
    assert!(after.iter().any(|t| t == "-K01"), "{after:?}");
}

#[test]
fn a_wire_type_draws_its_labels_its_own_way() {
    let (_tmp, mut h, _) = demo("label-type");
    // L1's wire type draws inline; the project keeps above.
    let made = |h: &mut H, form: &str| {
        let fields = json!({"label_form": form});
        run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": form, "fields": fields}));
        super::protected_incoming::potential(h, "L1", &json!({"wire_type": form})).unwrap();
    };
    made(&mut h, "inline");
    let d = doc(&mut h);
    let ls = labels(&d, page(&d, 2));
    let inline = |l: &WireLabel| matches!(l.shape, LabelShape::Inline(_));
    assert!(ls.iter().filter(|l| l.text.starts_with("L1-")).all(inline), "L1's labels are inline");
    assert!(ls.iter().filter(|l| l.text.starts_with("L2-")).all(|l| !inline(l)), "L2's stay above");
    assert!(ls.iter().any(|l| l.text.starts_with("L1-")) && ls.iter().any(|l| l.text.starts_with("L2-")));
    // The type wins over the project's form.
    made(&mut h, "above");
    run(&mut h, "setdefault", json!({"key": "wiring.label_form", "value": "inline"}));
    let d = doc(&mut h);
    let ls = labels(&d, page(&d, 2));
    assert!(ls.iter().filter(|l| l.text.starts_with("L1-")).all(|l| !inline(l)), "the type's above wins");
    assert!(ls.iter().filter(|l| l.text.starts_with("L2-")).all(inline), "the others follow the project");
    // And the potential's own over its type's.
    super::protected_incoming::potential(&mut h, "L1", &json!({"look": {"label_form": "inline"}})).unwrap();
    let d = doc(&mut h);
    assert!(labels(&d, page(&d, 2)).iter().filter(|l| l.text.starts_with("L1-")).all(inline), "the potential's inline wins");
}
