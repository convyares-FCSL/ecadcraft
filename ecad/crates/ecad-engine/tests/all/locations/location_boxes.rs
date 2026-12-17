//! A location box keeps its own location style
//! as its aid's field. It draws in it, counts as the style's user, moves with a deleted style's
//! replacement, and `setlocation` on a box names it as a box.

use ecad_electrical::styles;
use ecad_model::{AidId, StyleCatalogue, StyleRef};
use serde_json::json;

use crate::common::{H, id};

fn boxed(h: &mut H) -> AidId {
    id(&h.run("locationbox", json!({"location": "+CP1", "corners": [[60, 60], [140, 140]]})).unwrap(), "aid")
}

#[test]
fn a_box_draws_in_its_own_style_and_is_its_user() {
    let mut h = H::new(0x72f_c201);
    let b = boxed(&mut h);
    let v = h
        .run("setstyle", json!({"catalogue": "location", "new": true, "name": "Field", "copy_of": "box", "fields": {"line_type": "continuous"}}))
        .unwrap();
    let field = StyleRef::parse(v["id"].as_str().unwrap()).unwrap();
    assert_eq!(
        ecad_drawing_style::catalogues::location::box_draw(&h.doc(), b).linetype,
        ecad_drawing_style::catalogues::location::linetype("dashdot"),
        "the project's until set"
    );
    h.run("setprop", json!({"aids": [b.hex()], "key": "style", "value": "Field"})).unwrap();
    let d = h.doc();
    assert_eq!(d.aids()[&b].as_box().and_then(|x| x.style.clone()), Some(field.clone()), "stored by ID");
    assert_eq!(
        ecad_drawing_style::catalogues::location::box_draw(&d, b).linetype,
        ecad_drawing_style::catalogues::location::linetype("continuous"),
        "drawn in its own"
    );
    assert_eq!(styles::box_users(&d, StyleCatalogue::Location, &field), vec![b]);
    let c = styles::users(&d, &ecad_drawing_style::catalogues::location::CATALOGUE, &field);
    assert_eq!((c.explicit, c.implicit), (1, 0));
    let builtin = styles::users(&d, &ecad_drawing_style::catalogues::location::CATALOGUE, &StyleRef::Builtin("box".into()));
    assert_eq!(builtin.implicit, 0, "a box with its own style is not the project style's");

    // Deleting a style a box uses asks for a replacement, then moves the box to it.
    let e = h.run("deletestyle", json!({"catalogue": "location", "id": field.text()})).unwrap_err().to_string();
    assert!(e.contains("1 location box uses Field"), "{e}");
    h.run("deletestyle", json!({"catalogue": "location", "id": field.text(), "replace_with": "box"})).unwrap();
    assert_eq!(h.doc().aids()[&b].as_box().and_then(|x| x.style.clone()), StyleRef::builtin("box"), "moved to the replacement");

    // Null clears it; a key a box does not have names `style` among its keys.
    h.run("setprop", json!({"aids": [b.hex()], "key": "style", "value": null})).unwrap();
    assert_eq!(h.doc().aids()[&b].as_box().and_then(|x| x.style.clone()), None);
    let e = h.run("setprop", json!({"aids": [b.hex()], "key": "colour", "value": "red"})).unwrap_err().to_string();
    assert!(e.contains("A location box has a `function`, a `location`, a `panel_temperature` and a `style`, not `colour`."), "{e}");
    h.check();
}

#[test]
fn setlocation_on_a_box_names_it_as_a_box() {
    let mut h = H::new(0x72f_c202);
    let b = boxed(&mut h);
    let head = h.head();
    for cmd in ["setlocation", "setfunction"] {
        let e = h.run(cmd, json!({"device": b.hex(), "value": "+CP2"})).unwrap_err().to_string();
        assert!(e.contains(&format!("{} is a location box; edit it with setprop {{aids}}", b.hex())), "{cmd}: {e}");
    }
    assert_eq!(h.head(), head, "nothing written");
}

/// The Location Box tool's defaults (the location last given, the drawing mode last chosen) are
/// each project's own: a box drawn in one project changes neither in another project in the same
/// process (a window beside an agent session).
#[test]
fn the_box_tools_defaults_are_each_projects_own() {
    use cadcraft_engine::Input;
    let prompt = |h: &H| h.s.current_prompt().map(|p| p.display()).unwrap_or_default();
    let (mut a, mut b) = (H::new(0x72f_c210), H::new(0x72f_c211));
    let boxes = a.doc().aids().len();
    a.s.start("locationbox").unwrap();
    for typed in ["+CP9", "p", "60,60", "140,60", "140,140", "c"] {
        a.s.cmdline(typed).unwrap();
    }
    assert_eq!(a.doc().aids().len(), boxes + 1, "the box is drawn");
    // The same project offers them next time.
    a.s.start("locationbox").unwrap();
    assert!(prompt(&a).contains("<+CP9>"), "{}", prompt(&a));
    a.s.input(Input::Enter).unwrap();
    assert!(prompt(&a).contains("<Polyline>"), "{}", prompt(&a));
    a.s.input(Input::Cancel).unwrap();
    // The other project keeps its own.
    b.s.start("locationbox").unwrap();
    assert!(!prompt(&b).contains("+CP9"), "{}", prompt(&b));
    b.s.input(Input::Enter).unwrap();
    assert!(prompt(&b).contains("<Rectangle>"), "{}", prompt(&b));
    b.s.input(Input::Cancel).unwrap();
}

/// A box in the built-in style draws its outline in a dash-dot fine enough that a 10 mm side of a small assembly box
/// shows at least three dashes and dots on the printed page; the `dashed` line type still draws dashed.
#[test]
fn a_default_box_reads_as_dash_dot_on_a_short_side() {
    let mut h = H::new(0x72f_c202);
    boxed(&mut h);
    let page = h.first_page();
    let (name, period) = h.pv(|p, pg| {
        let d = pg.drawing_of(p, page).expect("the page is drawn");
        let ents = pg.entities_of(p, page);
        let name = ents.iter().find(|e| e.common.layer == ecad_electrical::locations::LAYER).map(|e| e.common.linetype.clone()).unwrap_or_default();
        let lt = d.linetype(&name).cloned();
        let period: f64 = lt.map_or(0.0, |l| l.pattern.iter().map(|e| e.length.abs()).sum());
        (name, period)
    });
    assert!(period > 0.0, "the box's linetype {name} is loaded and broken");
    assert!(period * 3.0 <= 10.0, "three dash-dots in 10 mm: {name} repeats every {period} mm");
    h.run("setstyle", json!({"catalogue": "location", "id": "box", "fields": {"line_type": "dashed"}})).unwrap();
    let d = h.doc();
    let b = d.aids().keys().next().copied().expect("the box");
    assert_eq!(ecad_drawing_style::catalogues::location::box_draw(&d, b).linetype, ecad_electrical::locations::LINETYPE);
}
