//! A location box keeps its own location style
//! as its aid's field. It draws in it, counts as the style's user, moves with a deleted style's
//! replacement, and `setlocation` on a box names it as a box.

use ecad_electrical::styles;
use ecad_model::{AidId, StyleCatalogue, StyleRef};
use serde_json::json;

use crate::common::{H, hex, id};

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
    assert!(e.contains("A location box has a `function`, a `location`, a `shows`, a `panel_temperature` and a `style`, not `colour`."), "{e}");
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

/// The Location Box tool's default (the drawing mode last chosen) is
/// each project's own: a box drawn in one project does not change it in another project in the same
/// process (a window beside an agent session).
#[test]
fn the_box_tools_default_is_each_projects_own() {
    use ecad_canvas::Input;
    let prompt = |h: &H| h.s.current_prompt().map(|p| p.display()).unwrap_or_default();
    let (mut a, mut b) = (H::new(0x72f_c210), H::new(0x72f_c211));
    let boxes = a.doc().aids().len();
    a.s.start("locationbox").unwrap();
    for typed in ["+CP9", "p", "60,60", "140,60", "140,140", "c"] {
        a.s.cmdline(typed).unwrap();
    }
    assert_eq!(a.doc().aids().len(), boxes + 1, "the box is drawn");
    // The same project offers it next time, and never a location it was given before.
    a.s.start("locationbox").unwrap();
    assert!(!prompt(&a).contains("+CP9"), "{}", prompt(&a));
    assert!(prompt(&a).contains("<Polyline>"), "{}", prompt(&a));
    a.s.input(Input::Cancel).unwrap();
    // The other project keeps its own.
    b.s.start("locationbox").unwrap();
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
        let period: f64 = lt.map_or(0.0, |l| l.pattern.iter().map(|e| e.abs()).sum());
        (name, period)
    });
    assert!(period > 0.0, "the box's linetype {name} is loaded and broken");
    assert!(period * 3.0 <= 10.0, "three dash-dots in 10 mm: {name} repeats every {period} mm");
    h.run("setstyle", json!({"catalogue": "location", "id": "box", "fields": {"line_type": "dashed"}})).unwrap();
    let d = h.doc();
    let b = d.aids().keys().next().copied().expect("the box");
    assert_eq!(ecad_drawing_style::catalogues::location::box_draw(&d, b).linetype, ecad_model::palette::line::DASHED);
}

/// The tool draws a box from its two corners with no question first and leaves it selected; Properties then says it is a
/// location, a function or both. What is typed before the first corner says it at once.
#[test]
fn a_box_is_drawn_from_two_corners_and_said_in_properties() {
    let mut h = H::new(0x72f_c220);
    let before: std::collections::BTreeSet<_> = h.doc().aids().keys().copied().collect();
    let new =
        |h: &mut H, seen: &std::collections::BTreeSet<ecad_model::AidId>| h.doc().aids().keys().copied().find(|a| !seen.contains(a)).expect("a box");
    h.s.start("locationbox").unwrap();
    for corner in ["20,40", "120,140"] {
        h.s.cmdline(corner).unwrap();
    }
    assert!(!h.s.prompting(), "two corners are all it asks");
    let b = new(&mut h, &before);
    assert_eq!(h.doc().aids()[&b], ecad_model::Aid::Box(ecad_model::LocationBox::default()), "it says neither yet");
    assert_eq!(h.s.selection().len(), 1, "the box is selected for Properties");
    let page = h.first_page();
    let label = |h: &mut H| ecad_electrical::locations::labels_on_page(&h.doc(), page).into_iter().map(|l| l.text).collect::<Vec<_>>();
    assert_eq!(label(&mut h), ["?"]);
    // Its devices are proposed what it says, as for a box drawn with it.
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP7", "description": "Main room"})).unwrap();
    h.run("setprop", json!({"aids": [b.hex()], "key": "location", "value": "+CP7"})).unwrap();
    assert_eq!(label(&mut h), ["+CP7 - Main room"]);
    h.run("setprop", json!({"aids": [b.hex()], "key": "function", "value": "=PUMP"})).unwrap();
    h.run("setprop", json!({"aids": [b.hex()], "key": "location", "value": null})).unwrap();
    assert_eq!(label(&mut h), ["=PUMP"], "a function alone");
    h.run("setprop", json!({"aids": [b.hex()], "key": "function", "value": null})).unwrap();
    assert_eq!(label(&mut h), ["?"], "clearing both leaves an empty box");
    h.check();

    let seen: std::collections::BTreeSet<_> = h.doc().aids().keys().copied().collect();
    h.s.start("locationbox").unwrap();
    assert!(h.s.cmdline("CP1").is_err() || h.s.prompting(), "a word with no sign says neither");
    for typed in ["=PUMP+CP1", "150,40", "200,90"] {
        h.s.cmdline(typed).unwrap();
    }
    let both = new(&mut h, &seen);
    let doc = h.doc();
    let x = doc.aids()[&both].as_box().expect("a box");
    assert!(x.location.is_some() && x.function.is_some(), "{x:?}");
    h.check();
}

/// Moving a box moves its outline alone; what is inside stays where it is unless it is picked too.
#[test]
fn moving_a_box_leaves_what_is_inside() {
    let mut h = H::new(0x72f_c221);
    let k = hex(&h.run("place", json!({"symbol": "coil", "at": [75, 95]})).unwrap(), "device");
    let v = h.run("locationbox", json!({"location": "+CP1", "corners": [[50, 60], [110, 130]]})).unwrap();
    let item = ecad_model::ItemId::parse(v["item"].as_str().unwrap()).unwrap();
    let at = |h: &mut H| {
        let doc = h.doc();
        let device = ecad_model::DeviceId::parse(&k).unwrap();
        let of = doc.representations_of(ecad_model::Subject::Device(device)).next().and_then(|(_, r)| ecad_electrical::locations::anchor(&doc, r));
        of.expect("the coil is drawn")
    };
    let was = at(&mut h);
    let page = h.first_page();
    let handle = h.handle_of(page, item);
    h.run("move", json!({"handles": [handle.hex()], "from": [0, 0], "to": [20, 0]})).unwrap();
    assert_eq!(at(&mut h), was);
    let doc = h.doc();
    let b = ecad_electrical::locations::boxes_on(&doc, page).pop().expect("the box");
    assert_eq!((b.lo.x, b.hi.x), (70.0, 130.0));
    h.check();
}

/// A box shows its tag, its description or both: as the project's default says, or as the box itself does. With no
/// description it shows the tag.
#[test]
fn a_box_shows_its_tag_its_description_or_both() {
    let mut h = H::new(0x72f_c222);
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP1", "description": "Main room"})).unwrap();
    let b = boxed(&mut h);
    h.run("locationbox", json!({"location": "+CP2", "corners": [[160, 60], [200, 140]]})).unwrap();
    let page = h.first_page();
    let labels = |h: &mut H| {
        let mut all: Vec<String> = ecad_electrical::locations::labels_on_page(&h.doc(), page).into_iter().map(|l| l.text).collect();
        all.sort();
        all
    };
    assert_eq!(labels(&mut h), ["+CP1 - Main room", "+CP2"], "both, built in");
    for (word, says) in [("description", ["+CP2", "Main room"]), ("tag", ["+CP1", "+CP2"])] {
        h.run("setdefault", json!({"key": "tags.box_shows", "value": word})).unwrap();
        assert_eq!(labels(&mut h), says, "{word}");
    }
    h.run("setprop", json!({"aids": [b.hex()], "key": "shows", "value": "description"})).unwrap();
    assert_eq!(labels(&mut h), ["+CP2", "Main room"], "the box's own choice");
    let e = h.run("setprop", json!({"aids": [b.hex()], "key": "shows", "value": "all"})).unwrap_err().to_string();
    assert!(e.contains("A box shows its `tag`, its `description` or `both`."), "{e}");
    h.run("setprop", json!({"aids": [b.hex()], "key": "shows", "value": null})).unwrap();
    assert_eq!(h.doc().aids()[&b].as_box().and_then(|x| x.shows), None, "the project's again");
    h.check();
}
