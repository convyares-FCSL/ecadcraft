//! Acceptance checks for wire types, from outside.
//!
//! The checks drive `style {catalogue: "wire"}`, `wiretype`, `wire {wire_type}`, `potential`,
//! `wiresettings`, `setprop`, `bom`, `wirelist`, `checks` and read the document, the page drawing
//! (`ecad_engine::wires::draw::labels_on_page`, `draw::coloured_routes`, the route's entity) and
//! the prints, and use `styles::wire::wire_draw`.

use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{EntityKind, Lineweight};
use ecad_model::palette::sheet::PAPER;
use ecad_model::{Op, PageId, WireId};
use serde_json::{Value, json};
use {ecad_engine::cables::draw, ecad_engine::export::printbook};

use crate::common::{H, id, pts, tmp_dir};
use crate::styles::contracts::{
    checks_all, checks_of, code_colour, field, field_num, field_text, inject, inverses_restore, num, one_tx, op_names, own_id, records_round_trip,
    redo, refused, rows_of, s, save_and_reopen, style_row, styles, undo,
};

// ------------------------------------------------------------------------------- helpers

/// What each potential of a new project gives its wires: colour, smallest size, line colour, line weight.
const GIVEN: [(&str, &str, &str, &str, f64); 8] = [
    ("L", "BN", "2.5", "ink", 0.35),
    ("L1", "BN", "2.5", "ink", 0.35),
    ("L2", "BK", "2.5", "ink", 0.35),
    ("L3", "GY", "2.5", "ink", 0.35),
    ("N", "BU", "2.5", "ink", 0.35),
    ("PE", "GN/YE", "2.5", "wire", 0.25),
    ("24V", "BU", "0.5", "wire", 0.25),
    ("0V", "BU", "0.5", "wire", 0.25),
];

/// A new wire type of the project, by its id in text.
fn new_type(h: &mut H, name: &str, fields: Value) -> String {
    own_id(&h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": name, "fields": fields})).unwrap())
}

/// A size of wire type `of` in blue, bought by part number `part`.
fn blue(h: &mut H, of: &str, size: &str, part: &str) {
    let colours = json!([{"colour": "BU", "manufacturer_part_no": part}]);
    h.run("wiresize", json!({"wire_type": of, "size": size, "colours": colours})).unwrap();
}

/// A horizontal wire at height `y` on the active page, with an optional potential.
fn wire_at(h: &mut H, y: f64, potential: Option<&str>) -> WireId {
    h.points_at(&[(0.0, y), (60.0, y)]);
    let mut p = json!({"points": pts(&[(0.0, y), (60.0, y)])});
    if let Some(v) = potential {
        p["potential"] = json!(v);
    }
    id(&h.run("wire", p.clone()).unwrap_or_else(|e| panic!("wire {p}: {e}")), "wire")
}

fn label(h: &mut H, page: PageId, c: WireId) -> Option<String> {
    ecad_engine::wires::draw::labels_on_page(&h.doc(), page).into_iter().find(|l| l.conductor == c).map(|l| l.text)
}

/// The colour `c`'s route is drawn in on screen (`None`: ink).
fn route_colour(h: &mut H, page: PageId, c: WireId) -> Option<Color> {
    let doc = h.doc();
    let routes = h.p(|p| {
        draw::coloured_routes(
            &doc,
            &ecad_electrical::wires::routes::LineWires::new(&doc),
            page,
            p.pages.get(&page).map(|v| &v.map),
            &PAPER,
            &ecad_electrical::styles::wire::WireDraws::new(&doc),
        )
    });
    routes.iter().find(|r| r.conductor == c).map(|r| Color::True(crate::styles::contracts::rgb(r.colours.solid)))
}

fn route_entity(h: &mut H, page: PageId, c: WireId) -> std::sync::Arc<ecad_canvas::doc::Entity> {
    let route = h.route_handle(page, c);
    h.pv(|p, pg| pg.entities_of(p, page)).into_iter().find(|e| e.handle == route).expect("the route is drawn")
}

fn net_potential(h: &mut H, c: WireId) -> String {
    s(&h.run("net", json!({"wire": c.hex()})).unwrap()["potential"])
}

fn wirelist(h: &mut H) -> Vec<Value> {
    h.run("wirelist", json!({"limit": 5000})).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

/// The wire report row of `c` (rows are in the order of `o.wires()`; the row carries no ID, so it
/// is found by its wire number).
fn wire_row(h: &mut H, c: WireId) -> Value {
    let number = s(&h.run("net", json!({"wire": c.hex()})).unwrap()["number"]);
    wirelist(h).into_iter().find(|r| s(&r["wire_number"]) == number).unwrap_or_else(|| panic!("no wire row {number}"))
}

fn bom(h: &mut H) -> Vec<Value> {
    h.run("bom", json!({"limit": 5000})).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

fn draw_wire_type(h: &mut H, c: WireId) -> Option<String> {
    ecad_electrical::styles::wire::wire_draw(&h.doc(), c).wire_type.map(|r| r.to_string())
}

// ------------------------------------------------------------------ the built-ins

/// One built-in type, a panel wire with no figures. Each potential of a new project gives its wires that type, a colour, a
/// size and a look; a 24V wire is labelled `24V-01 0.5 BU`, drawn blue, and its row in the wire report shows the type.
#[test]
fn one_built_in_wire_type_and_each_potential_gives_its_wires_theirs() {
    let mut h = H::numbered(0x50b_1101);
    let rows = styles(&mut h, "wire");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let r = rows[0].clone();
    assert_eq!((s(&r["id"]), s(&r["name"]), s(&r["layer"])), ("panel".into(), "Panel wire".into(), "builtin".into()));
    for (key, want) in [("line_colour", "wire"), ("line_type", "continuous"), ("label_rule", "project"), ("manufacturer", ""), ("amps_are", "")] {
        assert_eq!(field_text(&r, key), want, "{key}");
    }
    assert!((field_num(&r, "line_weight") - 0.25).abs() < 1e-9);
    assert_eq!(num(&field(&r, "allowance").0), Some(0.0));
    let page = h.first_page();
    for (i, (name, colour, size, line, weight)) in GIVEN.into_iter().enumerate() {
        let w = wire_at(&mut h, 100.0 + 10.0 * i as f64, Some(name));
        let d = ecad_electrical::styles::wire::wire_draw(&h.doc(), w);
        assert_eq!(d.wire_type.map(|t| t.text()).as_deref(), Some("panel"), "{name}");
        assert_eq!((d.colour.unwrap().0.to_string().as_str(), d.cross_section.unwrap().0.to_string().as_str()), (colour, size), "{name}");
        assert_eq!((d.line_colour.word(), d.line_weight), (line, weight), "{name}");
    }
    let e = ecad_drawing_style::REGISTRY.find("wire.type").expect("the choice entry");
    use ecad_model::registry::Level;
    assert!(e.allows(Level::Object) && ![Level::Standard, Level::Project, Level::Page].iter().any(|l| e.allows(*l)), "on a wire only");

    let w = wire_at(&mut h, 50.0, Some("24V"));
    assert_eq!(label(&mut h, page, w).as_deref(), Some("24V-02  0.5  BU"));
    assert_eq!(route_colour(&mut h, page, w), Some(code_colour("BU")), "drawn blue (line_colour wire)");
    let row = wire_row(&mut h, w);
    assert_eq!(s(&row["wire_type"]), "Panel wire", "{row}");
    let n = h.run("nets", json!({})).unwrap().to_string();
    assert!(n.contains("Panel wire") || n.contains("\"panel\""), "nets carries the wire type: {n:.400}");
    // No potential: no type, colour or size, the plain look (ink, 0.25, continuous).
    let plain = wire_at(&mut h, 80.0, None);
    let d = ecad_electrical::styles::wire::wire_draw(&h.doc(), plain);
    assert_eq!((d.wire_type, d.colour, d.cross_section), (None, None, None));
    assert_eq!(route_colour(&mut h, page, plain), None, "ink");
    assert!(thin(route_entity(&mut h, page, plain).common.lineweight), "today's 0.25");
}

/// The plain wire weight: 0.25 mm, drawn ByLayer (the wire layer's weight) when nothing changes it.
fn thin(w: Lineweight) -> bool {
    matches!(w, Lineweight::ByLayer | Lineweight::Mm100(25))
}

/// Mains wires draw in ink at 0.35 mm; PE keeps its GNYE look.
#[test]
fn power_is_ink_at_0_35_and_pe_is_green_yellow() {
    let mut h = H::new(0x50b_1102);
    let page = h.first_page();
    let l1 = wire_at(&mut h, 20.0, Some("L1"));
    let pe = wire_at(&mut h, 40.0, Some("PE"));
    assert_eq!(route_colour(&mut h, page, l1), None, "power L1 in ink");
    assert_eq!(route_entity(&mut h, page, l1).common.lineweight, Lineweight::Mm100(35));
    assert_eq!(label(&mut h, page, l1).map(|t| t.ends_with("2.5  BN")), Some(true), "the label keeps the insulation colour");
    assert_eq!(route_colour(&mut h, page, pe), Some(code_colour("GNYE")));
    assert!(thin(route_entity(&mut h, page, pe).common.lineweight), "PE at 0.25");
}

// ------------------------------------------------- a wire type change, overrides

/// Changing 24V's colour turns every 24V wire's label and line red, except a wire with a colour of its own; Reset
/// (clearing it) makes it follow the potential again.
#[test]
fn a_potentials_colour_reaches_every_wire_but_one_with_its_own() {
    let mut h = H::numbered(0x50b_1201);
    let page = h.first_page();
    let a = wire_at(&mut h, 20.0, Some("24V"));
    let b = wire_at(&mut h, 40.0, Some("24V"));
    let own = wire_at(&mut h, 60.0, Some("24V"));
    h.run("setprop", json!({"wire": own.hex(), "key": "colours", "value": "VT"})).unwrap();
    let head = h.head();
    h.change_potential("24V", &json!({"colour": "RD"})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert_eq!(op_names(&crate::styles::contracts::last_tx(&mut h)), ["SetProjectSettings"], "the potentials table");
    for w in [a, b] {
        assert!(label(&mut h, page, w).is_some_and(|t| t.ends_with(" RD")), "{:?}", label(&mut h, page, w));
        assert_eq!(route_colour(&mut h, page, w), Some(code_colour("RD")));
    }
    assert!(label(&mut h, page, own).is_some_and(|t| t.ends_with(" VT")), "own colour kept");
    assert_eq!(route_colour(&mut h, page, own), Some(code_colour("VT")));
    let row = wire_row(&mut h, own);
    assert!(row.to_string().contains("VT"), "{row}");
    // Reset: the wire follows its potential.
    h.run("setprop", json!({"wire": own.hex(), "key": "colours", "value": null})).unwrap();
    assert!(label(&mut h, page, own).is_some_and(|t| t.ends_with(" RD")));
    undo(&mut h);
    undo(&mut h);
    assert!(label(&mut h, page, a).is_some_and(|t| t.ends_with(" BU")), "undo is one step");
}

/// The wire report shows the resolved colour and cross-section, the wire type name, and a
/// marker on an overridden cell; the "No colour…" wording names the wire type.
#[test]
fn the_wire_report_shows_wire_type_and_resolved_values() {
    let mut h = H::numbered(0x50b_1202);
    let w = wire_at(&mut h, 20.0, Some("24V"));
    let r = wire_row(&mut h, w);
    assert_eq!((s(&r["colour"]), s(&r["cross_section"]), s(&r["wire_type"])), ("BU".into(), "0.5".into(), "Panel wire".into()), "{r}");
    h.run("setprop", json!({"wire": w.hex(), "key": "size", "value": "1.5"})).unwrap();
    let r = wire_row(&mut h, w);
    assert!(s(&r["cross_section"]).contains("1.5"), "{r}");
    let plain = wire_at(&mut h, 60.0, None);
    let r = wire_row(&mut h, plain);
    assert_eq!(s(&r["wire_type"]), "", "no wire type: empty");
}

// ------------------------------------------ wire types, potentials and conductors

/// A wire type on one wire of a 24V net changes only it. It never sets a potential, nor changes one.
#[test]
fn a_wire_type_by_hand_is_that_wires_and_leaves_its_potential() {
    let mut h = H::numbered(0x50b_1301);
    let (signal, analogue) = (new_type(&mut h, "Signal", json!({})), new_type(&mut h, "Analogue", json!({})));
    let a = wire_at(&mut h, 20.0, Some("24V"));
    h.points_at(&[(30.0, 60.0)]);
    let b: WireId = id(&h.run("wire", json!({"points": pts(&[(30.0, 20.0), (30.0, 60.0)])})).unwrap(), "wire"); // a tee: its own conductor
    assert_ne!(a, b, "two conductors");
    assert_eq!(net_potential(&mut h, b), "24V", "joined into the 24V net");
    let (_, tx) = one_tx(&mut h, "wiretype", json!({"wire": a.hex(), "value": "signal"}));
    assert!(
        matches!(tx.ops.as_slice(), [Op::ModifyWire { id, after, .. }] if *id == a && after.wire_type.as_ref().map(ecad_model::StyleRef::text).as_ref() == Some(&signal)),
        "{:?}",
        tx.ops
    );
    assert_eq!(draw_wire_type(&mut h, a), Some(signal.clone()));
    assert_eq!(draw_wire_type(&mut h, b).as_deref(), Some("panel"), "only that conductor");
    assert_eq!(net_potential(&mut h, a), "24V", "the net keeps 24V");
    // Its colour and size are still the potential's: each is set on its own.
    let d = ecad_electrical::styles::wire::wire_draw(&h.doc(), a);
    assert_eq!((d.colour_text().as_deref(), d.size_text().as_deref()), (Some("BU"), Some("0.5")));
    // No potential: the type is all it gets.
    let c = wire_at(&mut h, 80.0, None);
    let (_, tx) = one_tx(&mut h, "wiretype", json!({"wire": c.hex(), "value": "Panel wire"}));
    assert_eq!(op_names(&tx), ["ModifyWire"]);
    assert_eq!(net_potential(&mut h, c), "");
    let d = ecad_electrical::styles::wire::wire_draw(&h.doc(), c);
    assert_eq!((d.wire_type.map(|t| t.text()).as_deref(), d.colour, d.cross_section), (Some("panel"), None, None));
    // `net` form: every conductor of the net; `conductors` form; null clears.
    one_tx(&mut h, "wiretype", json!({"net": a.hex(), "value": "analogue"}));
    assert_eq!((draw_wire_type(&mut h, a), draw_wire_type(&mut h, b)), (Some(analogue.clone()), Some(analogue)));
    one_tx(&mut h, "wiretype", json!({"wires": [a.hex(), b.hex()], "value": null}));
    assert_eq!(
        (draw_wire_type(&mut h, a).as_deref(), draw_wire_type(&mut h, b).as_deref()),
        (Some("panel"), Some("panel")),
        "cleared: from potential"
    );
}

/// A potential change on a net moves its wires to the new potential's wire type, and leaves those with their own alone.
#[test]
fn a_potential_change_moves_only_unassigned_conductors() {
    let mut h = H::numbered(0x50b_1302);
    let (signal, minus) = (new_type(&mut h, "Signal", json!({})), new_type(&mut h, "Minus", json!({})));
    h.change_potential("0V", &json!({"wire_type": "Minus"})).unwrap();
    let page = h.first_page();
    let a = wire_at(&mut h, 20.0, Some("24V"));
    h.points_at(&[(30.0, 60.0)]);
    let b: WireId = id(&h.run("wire", json!({"points": pts(&[(30.0, 20.0), (30.0, 60.0)])})).unwrap(), "wire"); // a tee: its own conductor
    assert_ne!(a, b, "two conductors");
    h.run("wiretype", json!({"wire": b.hex(), "value": "signal"})).unwrap();
    h.run("potential", json!({"wire": a.hex(), "value": "0V"})).unwrap();
    assert_eq!(draw_wire_type(&mut h, a), Some(minus));
    assert_eq!(draw_wire_type(&mut h, b), Some(signal), "own wire type kept");
    assert!(label(&mut h, page, a).is_some_and(|t| t.starts_with("0V-")));
}

/// `wire {wire_type}` gives the new conductor its wire type in the same transaction; the prompt
/// offers `[Potential/Wire type]`; a typed `W` asks for the wire type.
#[test]
fn wire_with_a_wire_type_and_the_prompt_keyword() {
    let mut h = H::new(0x50b_1303);
    let signal = new_type(&mut h, "signal", json!({}));
    h.points_at(&[(0.0, 20.0), (60.0, 20.0)]);
    let (v, _) = one_tx(&mut h, "wire", json!({"points": pts(&[(0.0, 20.0), (60.0, 20.0)]), "wire_type": "Panel wire"}));
    let w: WireId = id(&v, "wire");
    assert_eq!(h.doc().wires()[&w].wire_type.as_ref().map(ecad_model::StyleRef::text).as_deref(), Some("panel"));
    assert_eq!(net_potential(&mut h, w), "", "a type sets no potential");
    refused(&mut h, "wire", json!({"points": pts(&[(0.0, 40.0), (60.0, 40.0)]), "wire_type": "nope"}));
    // The typed command: the prompt names the keyword.
    h.points_at(&[(0.0, 80.0), (60.0, 80.0)]);
    h.s.cmdline("wire").unwrap();
    let prompt = h.s.current_prompt().map(|p| p.display()).unwrap_or_default();
    assert!(prompt.contains("Potential/Wire type"), "{prompt}");
    h.s.cmdline("w").unwrap();
    let prompt = h.s.current_prompt().map(|p| p.display()).unwrap_or_default();
    assert!(prompt.contains("Wire type for new wires") && prompt.contains("auto"), "{prompt}");
    h.s.cmdline("signal").unwrap();
    h.cmdline("0,80");
    h.cmdline("60,80");
    h.cmdline("");
    let d = h.doc();
    let last = d.wires().iter().find(|(_, c)| c.wire_type.as_ref().map(ecad_model::StyleRef::text).as_ref() == Some(&signal));
    assert!(last.is_some(), "the typed wire took the wire type");
}

// ------------------------------------------------------ past a contact

/// A wire past a contact has no potential of its own: it takes type, colour and size of the one that feeds it, each only
/// where none was set by hand; with a second feed it takes none.
#[test]
fn a_wire_past_a_contact_takes_the_wire_of_the_potential_that_feeds_it() {
    use ecad_electrical::styles::wire::{WireFrom, wire_draw};
    let mut h = H::new(0x50b_1401);
    let contact = |h: &mut H, x: f64, tag: &str| h.run("place", json!({"symbol": "power3", "at": [x, 100.0], "tag": tag})).unwrap();
    contact(&mut h, 50.0, "-K01");
    let join = |h: &mut H, points: &[(f64, f64)]| -> WireId {
        // A contact's own points are there already, and the far end of the wire past -K01 once it is drawn.
        let ends = [points[0], points[points.len() - 1]].into_iter().filter(|(_, y)| ![95.0, 105.0].contains(y));
        h.points_at(&ends.filter(|p| points.len() == 2 || *p != (50.0, 60.0)).collect::<Vec<_>>());
        id(&h.run("wire", json!({"points": pts(points)})).unwrap(), "wire")
    };
    let feed = join(&mut h, &[(50.0, 140.0), (50.0, 105.0)]);
    let past = join(&mut h, &[(50.0, 95.0), (50.0, 60.0)]);
    h.run("potential", json!({"wire": feed.hex(), "value": "L1"})).unwrap();
    let l1 = h.doc().settings().wiring.potential("L1").unwrap().id;
    let d = wire_draw(&h.doc(), past);
    assert_eq!((d.wire_type.map(|t| t.text()).as_deref(), d.from), (Some("panel"), Some(WireFrom::FedBy(l1))));
    assert_eq!(d.colour.map(|c| (c.0.to_string(), c.1)), Some(("BN".to_string(), WireFrom::FedBy(l1))));
    assert_eq!(d.cross_section.map(|c| (c.0.to_string(), c.1)), Some(("2.5".to_string(), WireFrom::FedBy(l1))));
    assert_eq!(d.line_weight, 0.35, "and its look");
    assert_eq!(net_potential(&mut h, past), "", "it has no potential of its own");
    // By hand is that one thing's only.
    h.run("setprop", json!({"wire": past.hex(), "key": "size", "value": "4"})).unwrap();
    let d = wire_draw(&h.doc(), past);
    assert_eq!((d.cross_section.unwrap().1, d.colour.unwrap().1), (WireFrom::Hand, WireFrom::FedBy(l1)));
    h.run("setprop", json!({"wire": past.hex(), "key": "size", "value": null})).unwrap();
    // A second feed of another potential: no guess between the two.
    contact(&mut h, 120.0, "-K02");
    let other = join(&mut h, &[(120.0, 140.0), (120.0, 105.0)]);
    h.run("potential", json!({"wire": other.hex(), "value": "L2"})).unwrap();
    join(&mut h, &[(120.0, 95.0), (120.0, 60.0), (50.0, 60.0)]);
    let d = wire_draw(&h.doc(), past);
    assert_eq!((d.wire_type, d.from, d.colour, d.cross_section, d.line_weight), (None, None, None, None, 0.25));
    h.check();
}

/// A wire type that a potential takes is not deleted from under it: the potential is given another one with it.
#[test]
fn a_wire_type_a_potential_takes_is_replaced_when_deleted() {
    let mut h = H::new(0x50b_1402);
    let id = new_type(&mut h, "Auxiliary", json!({}));
    h.change_potential("L1", &json!({"wire_type": "Auxiliary"})).unwrap();
    let e = h.run("deletestyle", json!({"catalogue": "wire", "name": id})).unwrap_err();
    assert_eq!(e, "Potential L1 takes Auxiliary; give replace_with.");
    let r = h.run("deletestyle", json!({"catalogue": "wire", "name": id, "replace_with": "Panel wire"})).unwrap();
    assert_eq!(r["moved"], json!(1), "{r}");
    let l1 = h.doc().settings().wiring.potential("L1").unwrap().clone();
    assert_eq!(l1.wire_type.map(|t| t.text()).as_deref(), Some("panel"));
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc().settings().wiring.potential("L1").unwrap().wire_type.clone().map(|t| t.text()), Some(id));
}

// ------------------------------------------------------------------------ the BOM

/// A size with a part number, of a type with an allowance, gives one `m` row, Qty = conductors × allowance
/// rounded up to 0.5, noted "estimate"; with allowance 0 the row has no Qty and the BOM check
/// fires. A conductor with its own colour joins its effective row.
#[test]
fn bom_wire_rows_and_the_allowance() {
    let mut h = H::new(0x50b_1501);
    list_wires(&mut h);
    for y in [20.0, 40.0, 60.0] {
        wire_at(&mut h, y, Some("24V"));
    }
    assert!(bom(&mut h).iter().all(|r| s(&r["unit"]) != "m"), "no part number: no wire row");
    blue(&mut h, "Panel wire", "0.5", "W-05-BU");
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"allowance": 1.4}})).unwrap();
    let rows: Vec<Value> = bom(&mut h).into_iter().filter(|r| s(&r["manufacturer_part_no"]) == "W-05-BU").collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(s(&rows[0]["unit"]), "m");
    assert_eq!(num(&rows[0]["qty"]), Some(4.5), "3 × 1.4 = 4.2, rounded up to 4.5: {}", rows[0]);
    assert!(rows[0].to_string().contains("estimate"), "{}", rows[0]);
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"allowance": 1.5}})).unwrap();
    let r = bom(&mut h).into_iter().find(|r| s(&r["manufacturer_part_no"]) == "W-05-BU").unwrap();
    assert_eq!(num(&r["qty"]), Some(4.5));
    // An own colour: a row of its own, with no part, as the type's part is of another colour.
    let red = wire_at(&mut h, 80.0, Some("24V"));
    h.run("setprop", json!({"wire": red.hex(), "key": "colours", "value": "RD"})).unwrap();
    let metres: Vec<(String, Option<f64>)> =
        bom(&mut h).iter().filter(|r| s(&r["unit"]) == "m").map(|r| (s(&r["manufacturer_part_no"]), num(&r["qty"]))).collect();
    assert_eq!(metres.len(), 2, "{metres:?}");
    assert!(metres.contains(&("W-05-BU".into(), Some(4.5))) && metres.contains(&(String::new(), Some(1.5))), "{metres:?}");
    // Allowance 0: no Qty, the count in the note, and the check.
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"allowance": 0}})).unwrap();
    let r = bom(&mut h).into_iter().find(|r| s(&r["manufacturer_part_no"]) == "W-05-BU").unwrap();
    let zero = r.clone();
    let all = checks_all(&mut h).iter().map(Value::to_string).collect::<String>();
    assert!(all.contains("Wire length not set for Panel wire"), "{all:.800}");
    // Hostile allowances are refused.
    for bad in [json!(-1), json!(101), json!("NaN"), json!(1e308)] {
        refused(&mut h, "setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"allowance": bad}}));
    }
    assert_eq!(s(&zero["qty"]), "", "allowance 0 gives an empty Qty: {zero}");
}

/// Wire is on the BOM only when the BOM is set up to list it.
fn list_wires(h: &mut H) {
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
}

/// The metres of part `W-1` the BOM lists.
fn metres(h: &mut H) -> f64 {
    bom(h).iter().filter(|r| s(&r["manufacturer_part_no"]) == "W-1").filter_map(|r| num(&r["qty"])).sum()
}

/// Two wire types bought under one part number each add their own allowance.
#[test]
fn bom_wire_metres_are_each_types_own() {
    let mut h = H::new(0x50b_1503);
    list_wires(&mut h);
    for (potential, name, allowance) in [("24V", "Plus", 1), ("0V", "Minus", 4)] {
        new_type(&mut h, name, json!({"allowance": allowance}));
        blue(&mut h, name, "0.5", "W-1");
        h.change_potential(potential, &json!({"wire_type": name})).unwrap();
    }
    wire_at(&mut h, 20.0, Some("24V"));
    wire_at(&mut h, 40.0, Some("0V"));
    assert_eq!(metres(&mut h), 5.0, "1 m of the one and 4 m of the other");
}

/// A cable's core is bought with its cable: its wire type's part adds no metres for it.
#[test]
fn a_cables_core_adds_no_wire_to_the_bom() {
    let mut h = H::new(0x50b_1504);
    list_wires(&mut h);
    blue(&mut h, "Panel wire", "0.5", "W-1");
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"allowance": 1}})).unwrap();
    let a = wire_at(&mut h, 20.0, Some("24V"));
    wire_at(&mut h, 40.0, Some("24V"));
    assert_eq!(metres(&mut h), 2.0);
    h.run("cableadd", json!({"wires": [a.hex()]})).unwrap();
    assert_eq!(metres(&mut h), 1.0, "one of the two is a core now");
}

// --------------------------------------------------------- the potentials table

/// A row of `wiresettings` has a colour only where one was given, and its size is `smallest_size`, by no other name.
#[test]
fn a_potentials_colour_is_read_back_and_a_blank_one_is_left_out() {
    let mut h = H::new(0x50b_1601);
    for (k, v, why) in [("colour", "RX", "no wire colour"), ("cross_section", "2.5", "")] {
        let mut row = json!({"name": "24V", "prefix": "24V-", "numbered": true});
        row[k] = json!(v);
        let m = refused(&mut h, "wiresettings", json!({"potentials": [row]}));
        assert!(m.contains(why), "{m}");
    }
    let r = h.run("wiresettings", json!({})).unwrap();
    let rows = r["potentials"].as_array().cloned().unwrap_or_default();
    assert!(!rows.is_empty() && rows.iter().all(|p| p.get("colour").is_some()), "{r}");
    for colour in [Some("RD"), None] {
        one_tx(&mut h, "wiresettings", json!({"potentials": [{"name": "24V", "prefix": "24V-", "numbered": true, "colour": colour}]}));
        let r = h.run("wiresettings", json!({})).unwrap();
        assert_eq!(r["potentials"][0].get("colour").and_then(Value::as_str), colour);
    }
}

/// A dashed and a dash-dot wire type print in ECAD's fine patterns, the same set as location boxes: each linetype is
/// loaded on the printed sheet, and three repeats fit in 10 mm, so a short wire still reads as dashed or dash-dot.
#[test]
fn dashed_and_dash_dot_wires_repeat_within_a_short_run() {
    let mut h = H::new(0x50b_1702);
    let page = h.first_page();
    wire_at(&mut h, 20.0, Some("24V"));
    for word in ["dashed", "dashdot"] {
        h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"line_type": word}})).unwrap();
        let (sheet, _) = printbook::build_pending(&h.doc(), &[page], &Default::default(), 0.01, None, false).unwrap();
        let name = ecad_electrical::styles::wire::linetype(word);
        assert!(sheet.model.iter().any(|e| e.common.linetype == name), "{word}: a wire is drawn in {name}");
        let period: f64 = sheet.linetype(name).map_or(0.0, |l| l.pattern.iter().map(|e| e.abs()).sum());
        assert!(period > 0.0 && period * 3.0 <= 10.0, "{word}: {name} is loaded and repeats three times in 10 mm ({period} mm)");
    }
}

// ------------------------------------------------------------- mono and colour print

/// Mono print draws every wire in ink with no dashes but keeps line type and weight; colour print
/// draws line colours, with `line_colour ink` wire types in ink.
#[test]
fn mono_prints_ink_and_colour_prints_line_colours() {
    let mut h = H::new(0x50b_1701);
    let page = h.first_page();
    let dc = wire_at(&mut h, 20.0, Some("24V"));
    let pw = wire_at(&mut h, 40.0, Some("L1"));
    let pe = wire_at(&mut h, 60.0, Some("PE"));
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"line_type": "dashed"}})).unwrap();
    let ac = new_type(&mut h, "48 V AC", json!({"line_colour": "RD"}));
    let red = wire_at(&mut h, 80.0, Some("48V"));
    h.change_potential("48V", &json!({"wire_type": "48 V AC"})).unwrap();
    assert_eq!(draw_wire_type(&mut h, red).as_deref(), Some(ac.as_str()));
    let _ = (dc, pw, pe);
    let d = h.doc();
    let fan = Default::default();
    let (mono, _) = printbook::build_pending(&d, &[page], &fan, 0.01, None, false).unwrap();
    assert!(mono.model.iter().all(|e| e.common.layer != ecad_electrical::wires::DASH_LAYER), "no dashes in mono");
    let lines = |m: &ecad_canvas::doc::Drawing| {
        m.model
            .iter()
            .filter(|e| matches!(e.kind, EntityKind::LwPolyline(_) | EntityKind::Line(_)) && e.common.layer != ecad_electrical::pages::frames::LAYER)
            .cloned()
            .collect::<Vec<_>>()
    };
    let wired = lines(&mono);
    for c in [code_colour("BU"), code_colour("RD"), code_colour("GNYE")] {
        assert!(wired.iter().all(|e| e.common.color != c), "mono: every wire in ink");
    }
    assert!(wired.iter().any(|e| e.common.lineweight == Lineweight::Mm100(35)), "mono keeps the power weight");
    assert!(wired.iter().any(|e| e.common.linetype == ecad_model::palette::line::DASHED), "mono keeps the line type");
    let (colour, _) = printbook::build_in(&d, &[page], &fan, 0.01, None, false, true).unwrap();
    let cols: Vec<Color> = lines(&colour).iter().map(|e| e.common.color).collect();
    assert!(cols.contains(&code_colour("RD")), "48 V AC's line colour RD prints");
    assert!(cols.contains(&code_colour("BU")), "24 V in its insulation colour");
}

// -------------------------------------------------------------- the file format

/// Save, reopen, replay, records and undo across `wire.type` and wire type records.
#[test]
fn wire_type_records_and_choices_round_trip() {
    let mut h = H::new(0x50b_1803);
    // The wire's two connection points, before the trail starts.
    h.points_at(&[(0.0, 20.0), (60.0, 20.0)]);
    h.trail = vec![h.doc()];
    let a: WireId = id(&h.run("wire", json!({"points": pts(&[(0.0, 20.0), (60.0, 20.0)]), "potential": "24V"})).unwrap(), "wire");
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"allowance": 2}})).unwrap();
    blue(&mut h, "Panel wire", "0.5", "W-05");
    let ac = new_type(&mut h, "48 V AC", json!({}));
    h.change_potential("0V", &json!({"wire_type": "48 V AC", "look": {"line_type": "dashed"}})).unwrap();
    h.run("wiretype", json!({"wire": a.hex(), "value": ac})).unwrap();
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"line_weight": 0.5}})).unwrap();
    let trail = h.trail.clone();
    for i in (0..trail.len() - 1).rev() {
        undo(&mut h);
        assert!(h.doc() == trail[i], "undo {i}");
    }
    for (i, want) in trail.iter().enumerate().skip(1) {
        redo(&mut h);
        assert!(h.doc() == *want, "redo {i}");
    }
    assert!(inverses_restore(&mut h) >= 4);
    records_round_trip(&mut h);
    let want = h.doc();
    let rows = styles(&mut h, "wire");
    let dir = tmp_dir("cat");
    let mut h = save_and_reopen(h, &dir, "Kategorien (1).ecadproj", 0x50b_1804);
    assert!(h.doc() == want);
    assert_eq!(styles(&mut h, "wire"), rows);
    assert_eq!(draw_wire_type(&mut h, a), Some(ac));
    let _ = std::fs::remove_dir_all(dir);
}

// ------------------------------------------------------------- labels, checks, hostile

/// `label_rule none` draws no label; number, cross-section and colour stay in reports.
#[test]
fn label_rule_none_draws_no_label() {
    let mut h = H::new(0x50b_1901);
    let page = h.first_page();
    let w = wire_at(&mut h, 20.0, Some("24V"));
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"label_rule": "none"}})).unwrap();
    assert_eq!(label(&mut h, page, w), None);
    let r = wire_row(&mut h, w);
    assert_eq!(s(&r["colour"]), "BU", "{r}");
}

/// The op giving wire `w` its own wire type `v`.
fn typed(h: &mut H, w: WireId, v: &str) -> Op {
    let before = h.doc().wires()[&w].clone();
    let mut after = before.clone();
    after.wire_type = ecad_model::StyleRef::parse(v);
    Op::ModifyWire { id: w, before, after }
}

/// A `wire.type` naming no wire type draws without one and Checks says `wire-type-unknown`
/// (Note) with a go-to the conductor.
#[test]
fn an_unknown_wire_type_draws_without_one_and_is_reported() {
    let mut h = H::new(0x50b_1902);
    let page = h.first_page();
    let w = wire_at(&mut h, 20.0, None);
    let op = typed(&mut h, w, &format!("#{}", "d".repeat(32)));
    inject(&mut h, vec![op]);
    assert_eq!(draw_wire_type(&mut h, w), None);
    assert_eq!(route_colour(&mut h, page, w), None);
    let rows = checks_of(&mut h, "wire-type-unknown");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].to_string().contains("Wire type not found") && rows[0].to_string().contains(&w.hex()), "{}", rows[0]);
}

/// Hostile input never panics: wire type values, field values and a potential of 10,000
/// characters, control characters, NaN and huge numbers; all refused or ignored.
#[test]
fn hostile_wire_type_input_never_panics() {
    let mut h = H::new(0x50b_1903);
    let w = wire_at(&mut h, 20.0, Some("24V"));
    let long = "x".repeat(10_000);
    for (cmd, params) in [
        ("wiretype", json!({"wire": w.hex(), "value": long})),
        ("wiretype", json!({"wire": w.hex(), "value": "pan\u{0}el"})),
        ("wiretype", json!({"wire": "zz", "value": "panel"})),
        ("wiretype", json!({"wires": (0..10_000).map(|_| w.hex()).collect::<Vec<_>>(), "value": "nope"})),
        ("wiretype", json!({"value": "panel"})),
        ("wiresize", json!({"wire_type": "Panel wire", "size": "1", "colours": [{"colour": long}]})),
        ("wiresize", json!({"wire_type": "Panel wire", "size": long})),
        ("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"line_weight": "NaN"}})),
        ("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"line_weight": 1e308}})),
        ("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"line_colour": "PURPLISH"}})),
        ("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"potential": "24V"}})),
        ("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"label_rule": "sometimes"}})),
        ("wire", json!({"points": pts(&[(0.0, 90.0), (10.0, 90.0)]), "wire_type": long})),
    ] {
        refused(&mut h, cmd, params);
    }
    // Hostile stored values fall through. A stored wire type is a style reference; only references
    // to no type remain.
    for v in ["box", "#eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"] {
        let op = typed(&mut h, w, v);
        inject(&mut h, vec![op]);
        assert_eq!(draw_wire_type(&mut h, w).as_deref(), Some("panel"), "{v:.20}: falls to the potential's wire type");
    }
    let _ = rows_of(h.run("styles", json!({"catalogue": "wire", "users": true})).unwrap());
}

/// `styles {users}` for a wire type counts explicit users (own `wire.type`) and implicit ones
/// (by potential).
#[test]
fn users_of_a_wire_type() {
    let mut h = H::new(0x50b_1904);
    wire_at(&mut h, 20.0, Some("24V"));
    wire_at(&mut h, 40.0, Some("24V"));
    let c = wire_at(&mut h, 60.0, None);
    h.run("wiretype", json!({"wire": c.hex(), "value": "panel"})).unwrap();
    let rows = rows_of(h.run("styles", json!({"catalogue": "wire", "users": true})).unwrap());
    let r = rows.iter().find(|r| s(&r["id"]) == "panel").unwrap();
    assert_eq!((r["users"]["explicit"].as_u64(), r["users"]["implicit"].as_u64()), (Some(1), Some(2)), "{r}");
    let _ = style_row(&mut h, "wire", "panel");
}

/// The users of a wire type and the pages a change of it draws again: the wires that name it, those whose potential gives it, and
/// those past a contact that such a potential feeds, each on its own page. A wire of another type is none of them.
#[test]
fn users_and_pages_of_a_wire_type_past_a_contact() {
    use ecad_electrical::styles::{self, wire::CATALOGUE};
    let mut h = H::new(0x50b_1905);
    let fed_page = h.first_page();
    h.run("place", json!({"symbol": "power3", "at": [50.0, 100.0], "tag": "-K01"})).unwrap();
    h.points_at(&[(50.0, 140.0), (50.0, 60.0)]);
    let feed = id::<WireId>(&h.run("wire", json!({"points": pts(&[(50.0, 140.0), (50.0, 105.0)])})).unwrap(), "wire");
    h.run("wire", json!({"points": pts(&[(50.0, 95.0), (50.0, 60.0)])})).unwrap();
    h.run("potential", json!({"wire": feed.hex(), "value": "L1"})).unwrap();
    let own_page: PageId = id(&h.run("newpage", json!({})).unwrap(), "page");
    let by_hand = wire_at(&mut h, 20.0, None);
    h.run("wiretype", json!({"wire": by_hand.hex(), "value": "panel"})).unwrap();
    let other_page: PageId = id(&h.run("newpage", json!({})).unwrap(), "page");
    let other = new_type(&mut h, "Outdoor", json!({}));
    let outdoor = wire_at(&mut h, 20.0, None);
    h.run("wiretype", json!({"wire": outdoor.hex(), "value": other})).unwrap();
    let doc = h.doc();
    let of = |id: &str| {
        let id = ecad_model::StyleRef::parse(id).unwrap();
        let users = styles::users(&doc, &CATALOGUE, &id);
        let op = Op::SetStyle { layer: ecad_model::StyleLayer::Project, catalogue: ecad_model::StyleCatalogue::Wire, id, before: None, after: None };
        let pages = styles::pages_touched(&doc, &ecad_drawing_style::REGISTRY, &op).unwrap();
        (users.explicit, users.implicit, pages)
    };
    assert_eq!(of("panel"), (1, 2, [fed_page, own_page].into()));
    assert_eq!(of(&other), (1, 0, [other_page].into()));
    assert_eq!(of(&ecad_model::StyleRef::Builtin("gone".into()).text()), (0, 0, Default::default()));
}

/// A page drawn in a project with 800 wire types: each wire is drawn in its own wire type's
/// colour and labelled, and the page agrees with the document. The page reads the wire type table
/// once for all its wires, so the table's size costs nothing per wire.
#[test]
fn a_page_draws_its_wires_in_their_wire_types_among_800() {
    const CODES: [&str; 4] = ["BU", "RD", "GN", "BN"];
    let mut h = H::new(0xB1_0800);
    let page = h.first_page();
    // Four wire types through `setstyle`, then 796 copies of them as one edit (800 commands
    // would make the test long, not the page).
    let mut ids: Vec<String> =
        CODES
            .iter()
            .enumerate()
            .map(|(i, code)| {
                let fields = json!({"line_colour": code});
                s(&h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": format!("C{i}"), "copy_of": "panel", "fields": fields}))
                    .unwrap()["id"])
            })
            .collect();
    let first: Vec<ecad_model::StyleRef> = ids.iter().map(|x| ecad_model::StyleRef::parse(x).expect("an own style")).collect();
    let ops: Vec<Op> = h.cfg(|p| {
        (CODES.len()..800)
            .map(|i| {
                let of = &first[i % CODES.len()];
                let rec =
                    ecad_model::registry::styles::record(p.ledger.document(), ecad_model::StyleLayer::Project, ecad_model::StyleCatalogue::Wire, of)
                        .expect("made above");
                let id = ecad_model::StyleRef::Own(p.ids.fresh::<u128>());
                let after = Some(ecad_model::objects::styles::StyleRecord::new(format!("C{i}"), rec.body.clone()));
                Op::SetStyle { layer: ecad_model::StyleLayer::Project, catalogue: ecad_model::StyleCatalogue::Wire, id, before: None, after }
            })
            .collect()
    });
    for op in &ops {
        if let Op::SetStyle { id, .. } = op {
            ids.push(id.text());
        }
    }
    h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "Wire types", ops)).unwrap();
    h.check();
    let wires: Vec<(WireId, &str)> = (0..40)
        .map(|k| {
            let w = wire_at(&mut h, f64::from(k) * 8.0, None);
            let i = k as usize * 20 + 3;
            h.run("wiretype", json!({"wire": w.hex(), "value": ids[i]})).unwrap();
            h.run("setprop", json!({"wire": w.hex(), "key": "size", "value": "0.5"})).unwrap();
            (w, CODES[i % CODES.len()])
        })
        .collect();
    for (w, code) in &wires {
        assert_eq!(route_entity(&mut h, page, *w).common.color, code_colour(code), "{w:?} in its wire type's colour");
        assert!(label(&mut h, page, *w).is_some(), "{w:?} is labelled");
    }
}
