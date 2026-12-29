//! The potential chosen for a line with a free end: the line keeps it while it carries no wire; the wire it
//! becomes (drawn on to a connection point, or a symbol placed on its free end) takes it in the same transaction,
//! and the line keeps it no longer; two lines carrying different potentials are not joined. Driven through the
//! commands' JSON forms.

use ecad_model::RouteId;
use serde_json::json;

use crate::common::{H, id, pts};

const SEED: u64 = 0x26_b2;

/// A line through `points`, with the Wire tool's `potential` when given.
fn line(h: &mut H, points: &[(f64, f64)], potential: Option<&str>) -> RouteId {
    let mut params = json!({"points": pts(points)});
    if let Some(p) = potential {
        params["potential"] = json!(p);
    }
    id(&h.run("wire", params).unwrap(), "route")
}

/// The potential stored on line `r`, by its row's name.
fn kept(h: &mut H, r: RouteId) -> Option<String> {
    let d = h.doc();
    d.routes().get(&r).and_then(|x| x.potential).map(|p| d.settings().wiring.potential_name(p))
}

/// The potentials the project's wires carry.
fn wire_potentials(h: &mut H) -> Vec<Option<String>> {
    let d = h.doc();
    d.wires().values().map(|w| w.potential.map(|p| d.settings().wiring.potential_name(p))).collect()
}

#[test]
fn a_free_line_keeps_its_potential_until_drawn_on_to_a_connection_point() {
    let mut h = H::new(SEED);
    h.points_at(&[(0.0, 0.0), (60.0, 0.0)]);
    let r = line(&mut h, &[(0.0, 0.0), (30.0, 20.0)], Some("L1"));
    assert_eq!(kept(&mut h, r), Some("L1".into()), "the line keeps the potential chosen for it");
    assert!(h.doc().wires().is_empty(), "a line with a free end carries no wire");
    // Drawn on from its free end with no potential chosen: the wire forms and takes L1, in one step.
    let head = h.head();
    line(&mut h, &[(30.0, 20.0), (60.0, 0.0)], None);
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(wire_potentials(&mut h), vec![Some("L1".to_string())]);
    assert!(h.doc().routes().values().all(|x| x.potential.is_none()), "no line keeps it once the wire has it");
    // Undo gives the line its potential back, with no wire.
    h.cmdline("u");
    assert!(h.doc().wires().is_empty());
    assert_eq!(kept(&mut h, r), Some("L1".into()));
}

#[test]
fn a_symbol_placed_on_a_free_end_makes_the_wire_take_the_lines_potential() {
    let mut h = H::new(SEED);
    h.points_at(&[(0.0, 0.0)]);
    let r = line(&mut h, &[(0.0, 0.0), (30.0, 20.0)], Some("24V"));
    h.run("place", json!({"symbol": "terminal_block", "at": [30, 20], "tag": "X09"})).unwrap();
    assert_eq!(wire_potentials(&mut h), vec![Some("24V".to_string())]);
    assert_eq!(kept(&mut h, r), None);
}

#[test]
fn two_free_lines_with_different_potentials_are_not_joined() {
    let mut h = H::new(SEED);
    line(&mut h, &[(0.0, 0.0), (20.0, 0.0)], Some("L1"));
    line(&mut h, &[(40.0, 0.0), (60.0, 0.0)], Some("N"));
    let head = h.head();
    let e = h.run("wire", json!({"points": pts(&[(20.0, 0.0), (40.0, 0.0)])})).unwrap_err();
    assert!(e.contains("L1") && e.contains("N") && e.contains("short"), "{e}");
    assert_eq!(h.head(), head, "nothing recorded");
    // A line of another potential drawn on from a free end is refused the same way.
    let e = h.run("wire", json!({"points": pts(&[(20.0, 0.0), (20.0, 30.0)]), "potential": "N"})).unwrap_err();
    assert!(e.contains("L1") && e.contains("N"), "{e}");
}

/// A potential merged into one that has no wire type takes its own there, and a line with a free end reads the potential
/// that stays, as its wires do.
#[test]
fn a_merged_potential_takes_its_wire_type_and_its_free_lines_along() {
    let mut h = H::new(SEED + 5);
    h.first_page();
    let free = line(&mut h, &[(0.0, 0.0), (60.0, 0.0)], Some("Aux"));
    h.wire_pp(&[(0.0, 50.0), (60.0, 50.0)]).unwrap();
    let wire = *h.doc().wires().keys().next().unwrap();
    h.run("potential", json!({"wire": wire.hex(), "value": "Aux"})).unwrap();
    let auxiliary = h.run("setstyle", json!({"catalogue": "wire", "name": "Auxiliary", "new": true})).unwrap()["id"].clone();
    h.change_potential("Aux", &json!({"wire_type": "Auxiliary", "colour": "OG"})).unwrap();
    let rows = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
    let without: Vec<_> = rows.as_array().unwrap().iter().filter(|r| r["name"] != "Aux").cloned().collect();
    // With no wire on it the line alone holds the row in the table.
    h.run("potential", json!({"wire": wire.hex(), "value": "Spare"})).unwrap();
    let e = h.run("wiresettings", json!({"potentials": without})).unwrap_err();
    assert!(e.contains("1 line"), "{e}");
    h.run("potential", json!({"wire": wire.hex(), "value": "Aux"})).unwrap();

    let r = h.run("renamepotential", json!({"from": "Aux", "to": "spare", "merge": true})).unwrap();
    assert_eq!(r["merged"], json!(true), "{r}");
    let rows = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
    let spare = rows.as_array().unwrap().iter().find(|r| r["name"] == "Spare").unwrap();
    assert_eq!((&spare["wire_type"], &spare["colour"]), (&auxiliary, &json!("OG")), "{spare}");
    assert_eq!(kept(&mut h, free), Some("Spare".into()));
    assert_eq!(wire_potentials(&mut h), [Some("Spare".to_string())]);
}

/// Automatic numbers made from a potential's name follow it to its new one; a typed number and a prefix that is not the
/// name stay, and a number that is taken is not given twice.
#[test]
fn automatic_wire_numbers_follow_a_renamed_potential() {
    let mut h = H::numbered(SEED + 6);
    h.first_page();
    let mut wires = Vec::new();
    for (i, potential) in ["24V", "24V", "24V", "L1", "0V"].into_iter().enumerate() {
        let y = 20.0 * i as f64;
        h.points_at(&[(0.0, y), (60.0, y)]);
        h.run("wire", json!({"points": [[0.0, y], [60.0, y]], "potential": potential})).unwrap();
        let doc = h.doc();
        wires.push(*doc.wires().keys().find(|w| !wires.contains(*w)).unwrap());
    }
    h.run("wirenumber", json!({"wire": wires[2].hex(), "value": "24V-50"})).unwrap();
    h.run("wirenumber", json!({"wire": wires[4].hex(), "value": "24VDC-01"})).unwrap();
    let labels = |h: &mut H| -> Vec<String> {
        let doc = h.doc();
        wires.iter().map(|w| ecad_model::connectivity::wiring::label(&doc, *w).unwrap().text).collect()
    };
    assert_eq!(labels(&mut h)[..2], ["24V-01", "24V-02"]);
    let l1 = labels(&mut h)[3].clone();

    let r = h.run("renamepotential", json!({"from": "24V", "to": "24VDC"})).unwrap();
    assert_eq!(r["numbers"], json!(2), "{r}");
    assert_eq!(labels(&mut h), ["24VDC-03", "24VDC-02", "24V-50 24VDC", &l1, "24VDC-01 0V"]);
    // The next one drawn goes on in the same sequence.
    h.points_at(&[(0.0, 200.0), (60.0, 200.0)]);
    let v = h.run("wire", json!({"points": [[0.0, 200.0], [60.0, 200.0]], "potential": "24VDC"})).unwrap();
    assert!(v.to_string().contains("24VDC-04"), "{v}");

    // A prefix a person chose is not the name.
    let mut rows = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
    rows.as_array_mut().unwrap().iter_mut().find(|r| r["name"] == "24VDC").unwrap()["prefix"] = json!("P");
    h.run("wiresettings", json!({"potentials": rows})).unwrap();
    h.run("renumberwires", json!({"scope": "all"})).unwrap();
    let was = labels(&mut h);
    h.run("renamepotential", json!({"from": "24VDC", "to": "Control"})).unwrap();
    assert_eq!(labels(&mut h)[..2], was[..2], "neither the number nor a name beside it");
}

/// The potentials' names drawn at open ends on `page`: the text, where, and the side it runs to.
fn end_names(h: &mut H, page: ecad_model::PageId) -> Vec<(String, f64, f64, ecad_canvas::doc::HAlign)> {
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let map = h.p(|p| p.pages[&page].map.clone());
    let mut out: Vec<_> = ents
        .iter()
        .filter(|e| matches!(map.get(e.handle), Some(ecad_engine::project::Mapped::EndName(_))))
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some((t.value.clone(), t.insert.x, t.insert.y, t.halign)),
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

/// A potential whose row asks for it has its name past each open end of its lines, not at an end that lands on a
/// connection point; it reads the row, so a rename and the tick show at once.
#[test]
fn a_potentials_name_is_drawn_at_the_open_ends_of_its_lines() {
    use ecad_canvas::doc::HAlign;
    let mut h = H::new(SEED + 7);
    let page = h.first_page();
    h.points_at(&[(0.0, 0.0)]);
    line(&mut h, &[(0.0, 0.0), (60.0, 0.0)], Some("24V"));
    line(&mut h, &[(20.0, 40.0), (80.0, 40.0)], Some("24V"));
    line(&mut h, &[(0.0, 80.0), (60.0, 80.0)], Some("L1"));
    assert!(end_names(&mut h, page).is_empty(), "nothing until it is asked for");
    let set = |h: &mut H, on: bool| {
        let mut rows = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
        for r in rows.as_array_mut().unwrap() {
            r["prefix"] = json!(r["prefix"].as_str().unwrap_or_default());
            r["name_at_ends"] = json!(on && r["name"] == "24V");
        }
        h.run("wiresettings", json!({"potentials": rows})).unwrap();
    };
    set(&mut h, true);
    let said = end_names(&mut h, page);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said.iter().all(|s| s.0 == "24V"), "{said:?}");
    // Each is outside its line: left of the first line's start, right of the ends.
    assert!(said[0].1 < 20.0 && said[0].3 == HAlign::Right, "{said:?}");
    assert!(said[1].1 > 60.0 && said[2].1 > 80.0 && said[1].3 == HAlign::Left, "{said:?}");
    h.check();
    h.run("renamepotential", json!({"from": "24V", "to": "24VDC"})).unwrap();
    assert!(end_names(&mut h, page).iter().all(|s| s.0 == "24VDC"));
    // It is worked out: erasing one alone is refused.
    let map = h.p(|p| p.pages[&page].map.clone());
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let one = ents.iter().find(|e| matches!(map.get(e.handle), Some(ecad_engine::project::Mapped::EndName(_)))).unwrap().handle;
    let e = h.run("erase", json!({"handles": [one.hex()]})).unwrap_err();
    assert!(e.contains("Name at open ends"), "{e}");
    h.cmdline("u");
    h.cmdline("u");
    assert!(end_names(&mut h, page).is_empty(), "undone with the tick");
    h.check();
}

/// A potential typed on a wire that the table has no row for is made with the kind and the DC voltage its name says, and a
/// supply of 0 V makes a row a return.
#[test]
fn a_potential_made_by_a_wire_is_what_its_name_says() {
    use ecad_model::connectivity::wiring::PotentialKind;
    let mut h = H::new(SEED + 7);
    h.first_page();
    h.wire_pp(&[(0.0, 50.0), (60.0, 50.0)]).unwrap();
    let wire = *h.doc().wires().keys().next().unwrap();
    let mut row = |name: &str| {
        h.run("potential", json!({"wire": wire.hex(), "value": name})).unwrap();
        let doc = h.doc();
        let p = doc.settings().wiring.potential(name).unwrap();
        (p.kind, p.supply.map(|s| s.to_string()))
    };
    assert_eq!(row("-10V"), (Some(PotentialKind::DcMinus), Some("-10 V DC".into())));
    assert_eq!(row("0V-2"), (Some(PotentialKind::Dc0V), None));
    assert_eq!(row("Aux"), (None, None));
    let mut table = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
    for r in table.as_array_mut().unwrap().iter_mut().filter(|r| r["name"] == json!("Aux")) {
        r["supply"] = json!("0 V DC");
    }
    h.run("wiresettings", json!({"potentials": table})).unwrap();
    let doc = h.doc();
    let aux = doc.settings().wiring.potential("Aux").unwrap();
    assert_eq!((aux.kind, aux.supply), (Some(PotentialKind::Dc0V), None));
}
