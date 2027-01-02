//! In-process checks of connectors: the registry, the guard and the versioned starters. The acceptance
//! tests are separate.
//!
//! Acceptance checks for connectors, from outside. The checks drive JSON commands (`connector`, `pinlabel`,
//! `place`, `setprop`, `setdefault`, `bom`, `wirelist`, `references`, `refgoto`, `checks`, `stripplan`)
//! and read the document, so they depend on as little of the new code's Rust API as possible.
//!
//! Fixture C, simplified: page 100 with three vertical wires (the sensor's 24 V, 0 V
//! and signal) at x 100/110/120 from y 250 to y 150; page 101 with a location box `+FIELD`;
//! page 102 with a location box `+CP1`. The supply and the sensor `-B01` are left out: the checks
//! look only at the wires, the pins and the nets.
//!
//! Each test name starts with its row (`r01`…`r14`) or the focus item it checks.

use crate::common::pts;
use crate::common::{H, id};
use crate::common::{reopen, tmp_dir};
use ecad_electrical::connectors;
use ecad_electrical::symbols::{self, Side};
use ecad_engine::Persistence;
use ecad_model::Author;
use ecad_model::DefinitionId;
use ecad_model::Op;
use ecad_model::Pt;
use ecad_model::RepresentationId;
use ecad_model::Subject;
use ecad_model::{ConnectionPointId, DeviceId, Document, PageId, WireId};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use {ecad_electrical::reports::Group, ecad_electrical::reports::kept::ReportModels};

/// The connector's terminals by (side key, pin name).
fn pins(d: &Document, c: DeviceId) -> Vec<(String, String, ConnectionPointId)> {
    let mut v: Vec<(String, String, ConnectionPointId)> = d
        .connection_points_of(c)
        .map(|(t, x)| (x.key.as_ref().map(ToString::to_string).unwrap_or_default(), x.label.as_ref().map(ToString::to_string).unwrap_or_default(), t))
        .collect();
    v.sort();
    v
}

fn pin(d: &Document, c: DeviceId, key: &str, name: &str) -> ConnectionPointId {
    pins(d, c).into_iter().find(|(k, n, _)| k == key && n == name).map(|(_, _, t)| t).unwrap_or_else(|| panic!("no {key} {name}"))
}

fn net(d: &Document, t: ConnectionPointId) -> Option<ecad_model::NetKey> {
    d.connectivity().net_of_connection_point(t)
}

/// A connector row of four pins on the active page at (50, 50).
fn row(h: &mut H, extra: Value) -> Value {
    let mut p = json!({"halves": "both", "family": "plain", "pins": 4, "layout": "row", "at": [50, 50]});
    if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    h.run("connector", p).unwrap()
}

/// Both halves of connector `c` given a part number, so the BOM lists them (a half with no part has no row).
fn bought(h: &mut H, c: DeviceId) {
    for half in ["s", "p"] {
        h.run(
            "setprop",
            json!({"device": c.hex(), "key": format!("half.{half}.manufacturer_part_no"), "value": format!("PN-{}", half.to_uppercase())}),
        )
        .unwrap();
    }
}

/// Three vertical wires at x 100, 120, 140 from y 250 to y 150.
fn three_wires(h: &mut H) -> Vec<WireId> {
    [100.0, 120.0, 140.0].iter().map(|x| id(&h.wire_pp(&[(*x, 250.0), (*x, 150.0)]).unwrap(), "wire")).collect()
}

#[test]
fn row_both_makes_one_connector_with_two_halves_in_one_transaction() {
    let mut h = H::new(4401);
    let before = h.head();
    let v = row(&mut h, json!({}));
    assert_eq!(h.head(), before + 1, "one transaction");
    let c: DeviceId = id(&v, "device");
    let d = h.doc();
    let keys: Vec<(String, String)> = pins(&d, c).into_iter().map(|(k, n, _)| (k, n)).collect();
    let want: Vec<(String, String)> = [".p", ".s"].iter().flat_map(|k| (1..=4).map(move |n| (k.to_string(), n.to_string()))).collect();
    assert_eq!(keys, want);
    assert!(connectors::connector_of(&d, c).is_some_and(|x| x.mating));
    let tag = v["tag"].as_str().unwrap().to_string();
    assert_eq!(connectors::half_tag(&d, c, Side::Socket), format!("{tag}.S"));
    assert_eq!(connectors::pin_name(&d, pin(&d, c, ".p", "3")), Some(format!("{tag}.P:3")));
    // One EmbedDefinition per half definition, version 2.
    let tx = h.p(|p| p.ledger.log().last().cloned()).unwrap();
    let embeds: Vec<u64> = tx
        .ops
        .iter()
        .filter_map(|o| match o {
            ecad_model::Op::EmbedDefinition { definition, .. } => definition.origin.as_ref().map(|o| o.library_seq),
            _ => None,
        })
        .collect();
    assert_eq!(embeds, vec![2, 2]);
    // `u` removes it all.
    h.cmdline("u");
    assert!(!h.doc().devices().contains_key(&c));
}

#[test]
fn mated_pins_are_one_net_and_nothing_else_joins() {
    let mut h = H::new(4402);
    let c: DeviceId = id(&row(&mut h, json!({})), "device");
    let d = h.doc();
    let (s3, p3, s4) = (pin(&d, c, ".s", "3"), pin(&d, c, ".p", "3"), pin(&d, c, ".s", "4"));
    assert!(net(&d, s3).is_some());
    assert_eq!(net(&d, s3), net(&d, p3), "pin 3 of both halves is one net");
    assert_ne!(net(&d, s3), net(&d, s4), "pins 3 and 4 are two nets");
    assert_ne!(net(&d, pin(&d, c, ".p", "4")), net(&d, p3));
}

#[test]
fn halves_on_two_pages_still_mate() {
    let mut h = H::new(4403);
    let c: DeviceId = id(&row(&mut h, json!({"halves": "socket"})), "device");
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    let v = row(&mut h, json!({"halves": "plug", "device": c.hex(), "family": null, "pins": null}));
    assert_eq!(id::<DeviceId>(&v, "device"), c);
    let d = h.doc();
    assert_eq!(net(&d, pin(&d, c, ".s", "2")), net(&d, pin(&d, c, ".p", "2")));
    // A second socket half is refused, with a way forward.
    let e = h.run("connector", json!({"halves": "socket", "device": c.hex(), "layout": "row", "at": [10, 10]})).unwrap_err();
    assert!(e.contains("already has a socket half") && e.contains("Place a plug half"), "{e}");
}

#[test]
fn pin_pairs_across_wires_split_them_and_keep_one_net() {
    let mut h = H::new(4404);
    let w = three_wires(&mut h);
    let before = h.head();
    let v = h
        .run(
            "connector",
            json!({"halves": "both", "family": "m12", "pins": 4, "names": "numbers", "layout": "pins", "line": [[90, 200], [150, 200]]}),
        )
        .unwrap();
    assert_eq!(h.head(), before + 1);
    let c: DeviceId = id(&v, "device");
    let d = h.doc();
    assert_eq!(d.devices()[&c].value("pins").as_deref(), Some("4"));
    assert_eq!(v["split"].as_array().map(Vec::len), Some(3));
    for (i, n) in ["1", "2", "3"].iter().enumerate() {
        let (s, p) = (pin(&d, c, ".s", n), pin(&d, c, ".p", n));
        assert_eq!(net(&d, s), net(&d, p), "pin {n} mates");
        // Both parts of the wire are on that net.
        // The two parts of the line, each carrying its own wire in place of `w[i]`.
        let part = |key: &str| ecad_electrical::wires::routes::wire_of_route(&d, id(&v["split"][i], key));
        let (kept, new) = (part("route"), part("new"));
        assert!(kept.is_some() && new.is_some() && !d.wires().contains_key(&w[i]), "{v}");
        let net_of = |x: Option<WireId>| x.and_then(|x| d.connectivity().net_of_conductor(x));
        assert_eq!(net_of(kept), net_of(new));
        assert_eq!(net_of(kept), net(&d, s));
    }
    assert_ne!(net(&d, pin(&d, c, ".s", "1")), net(&d, pin(&d, c, ".s", "2")));
    // A plug pin placed alone takes the next pin drawn on neither side… here 4 (1–3 are pairs).
    let v = h.run("place", json!({"symbol": "pinp", "device": c.hex(), "at": [200, 50]})).unwrap();
    assert_eq!(v["connection_points"][0]["pin"], "4");
    // A socket pin named 2 is drawn already: refused.
    let e = h.run("place", json!({"symbol": "pins", "device": c.hex(), "pin": "2", "at": [220, 50]})).unwrap_err();
    assert!(e.contains(".S:2 is drawn on"), "{e}");
}

#[test]
fn pins_fill_mates_first() {
    let mut h = H::new(4405);
    let v = h.run("place", json!({"symbol": "pins", "at": [10, 10]})).unwrap();
    let c: DeviceId = id(&v, "device");
    h.run("setprop", json!({"device": c.hex(), "key": "pins", "value": "3"})).unwrap();
    for x in [20, 30] {
        h.run("place", json!({"symbol": "pins", "device": c.hex(), "at": [x, 10]})).unwrap();
    }
    // Plug pins pair up 1–3 with the socket pins.
    let names: Vec<String> = (0..3)
        .map(|i| {
            h.run("place", json!({"symbol": "pinp", "device": c.hex(), "at": [10 + 10 * i, 40]})).unwrap()["connection_points"][0]["pin"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(names, ["1", "2", "3"]);
    // A fourth socket pin is a new pin past `pins`, with a Checks row.
    let v = h.run("place", json!({"symbol": "pins", "device": c.hex(), "at": [60, 10]})).unwrap();
    assert_eq!(v["connection_points"][0]["pin"], "4");
    let rows = ecad_engine::checks::all(&h.doc(), 1e-6);
    assert!(rows.iter().any(|r| r.kind.name() == "connector-over"));
    assert!(rows.iter().any(|r| r.kind.name() == "connector-lone-pin"));
}

#[test]
fn mismatched_halves_and_refusals() {
    let mut h = H::new(4406);
    let c: DeviceId = id(&row(&mut h, json!({"halves": "socket", "family": "dsub", "pins": 9})), "device");
    // A plug half of another family and size is placed, with two warnings.
    h.run("place", json!({"symbol": "m12p5", "device": c.hex(), "at": [50, 150]})).unwrap();
    let rows = ecad_engine::checks::all(&h.doc(), 1e-6);
    let family = rows.iter().find(|r| r.kind.name() == "connector-family").expect("family row");
    assert!(family.which().contains("D-sub socket") && family.which().contains("M12 plug"), "{}", family.which());
    assert!(rows.iter().any(|r| r.kind.name() == "connector-size"));
    // A half joined to a device that is not a connector.
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [200, 200]})).unwrap(), "device");
    let e = h.run("place", json!({"symbol": "plug4", "device": k.hex(), "at": [0, 0]})).unwrap_err();
    assert!(e.contains("is not a connector") && e.contains("Enter for a new one"), "{e}");
    // A type that is not on the list.
    let e = h.run("connector", json!({"family": "dsub9", "pins": 9, "layout": "row", "at": [0, 0]})).unwrap_err();
    assert!(e.contains("No connector type") && e.contains("custom:"), "{e}");
    // Names: count and characters.
    let e = h.run("connector", json!({"pins": 4, "names": ["L", "N", "PE"], "layout": "row", "at": [0, 0]})).unwrap_err();
    assert_eq!(e, "Give 4 pin names; got 3.");
    let e = h.run("connector", json!({"pins": 3, "names": "L,P E,PE", "layout": "row", "at": [0, 0]})).unwrap_err();
    assert!(e.contains("cannot contain spaces"), "{e}");
}

#[test]
fn half_tags_follow_the_registry_at_project_and_connector_level() {
    let mut h = H::new(4407);
    let v = row(&mut h, json!({}));
    let c: DeviceId = id(&v, "device");
    let tag = v["tag"].as_str().unwrap().to_string();
    bought(&mut h, c);
    h.run("setdefault", json!({"key": "connector.side.socket", "value": "F"})).unwrap();
    h.run("setdefault", json!({"key": "connector.side.plug", "value": "M"})).unwrap();
    let d = h.doc();
    assert_eq!(connectors::half_tag(&d, c, Side::Socket), format!("{tag}.F"));
    assert_eq!(connectors::half_tag(&d, c, Side::Plug), format!("{tag}.M"));
    let bom = h.run("bom", json!({"limit": 500})).unwrap();
    let tags: Vec<String> = bom["rows"].as_array().unwrap().iter().filter_map(|r| r["tags"].as_str().map(str::to_string)).collect();
    assert!(tags.iter().any(|t| t.contains(&format!("{tag}.F"))) && tags.iter().any(|t| t.contains(&format!("{tag}.M"))), "{tags:?}");
    // A connector's own separator wins over the project's.
    h.run("setprop", json!({"device": c.hex(), "key": "connector.half.separator", "value": "-"})).unwrap();
    assert_eq!(connectors::half_tag(&h.doc(), c, Side::Socket), format!("{tag}-F"));
    // Two equal side names fall back to the built-ins.
    h.run("setdefault", json!({"key": "connector.side.plug", "value": "F"})).unwrap();
    assert_eq!(connectors::half_tag(&h.doc(), c, Side::Plug), format!("{tag}-P"));
}

#[test]
fn typed_names_resolve_and_ambiguous_ones_are_refused() {
    let mut h = H::new(4408);
    let v = row(&mut h, json!({}));
    let c: DeviceId = id(&v, "device");
    let tag = v["tag"].as_str().unwrap().to_string();
    let d = h.doc();
    let p3 = pin(&d, c, ".p", "3");
    assert_eq!(connectors::resolve(&d, &format!("{tag}.P:3")), Some(Ok((c, Some(Side::Plug), Some(p3)))));
    assert_eq!(connectors::resolve(&d, &format!("{tag}.s")), Some(Ok((c, Some(Side::Socket), None))));
    let e = connectors::resolve(&d, &format!("{tag}:3")).unwrap().unwrap_err();
    assert_eq!(e.to_string(), format!("{tag} has pin 3 on both halves. Type {tag}.S:3 or {tag}.P:3."));
    assert_eq!(connectors::resolve(&d, "-K99"), None);
    // Another device cannot take a half's tag.
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [200, 200]})).unwrap(), "device");
    let e = h.run("setprop", json!({"device": k.hex(), "key": "tag", "value": format!("{tag}.S")})).unwrap_err();
    assert!(e.contains(&format!("is the socket half of {tag}")), "{e}");
}

#[test]
fn bom_has_one_row_per_drawn_half() {
    let mut h = H::new(4409);
    let c: DeviceId = id(&row(&mut h, json!({})), "device");
    bought(&mut h, c);
    h.run("setprop", json!({"device": c.hex(), "key": "half.s.manufacturer_part_no", "value": "SKT-4"})).unwrap();
    h.run("setprop", json!({"device": c.hex(), "key": "half.s.location", "value": "+FIELD"})).unwrap();
    let rows = h.run("bom", json!({"limit": 500})).unwrap()["rows"].as_array().cloned().unwrap();
    let mine: Vec<&Value> = rows.iter().filter(|r| r["devices"].as_array().is_some_and(|a| a.contains(&json!(c.hex())))).collect();
    assert_eq!(mine.len(), 2, "{mine:?}");
    let s = mine.iter().find(|r| r["manufacturer_part_no"] == "SKT-4").expect("socket row");
    assert_eq!(s["location"], "+FIELD");
    assert_eq!(s["description"], "Socket, 4-pin");
    // An unknown side letter is refused; a lone half gives one row, and its mate one more once it has a part.
    let e = h.run("setprop", json!({"device": c.hex(), "key": "half.x.manufacturer", "value": "ACME"})).unwrap_err();
    assert!(e.contains("has no half \"x\""), "{e}");
    let lone: DeviceId = id(&h.run("place", json!({"symbol": "dsub9p", "at": [200, 50]})).unwrap(), "device");
    let count = |h: &mut H| {
        let rows = h.run("bom", json!({"limit": 500})).unwrap()["rows"].as_array().cloned().unwrap();
        rows.iter().filter(|r| r["devices"].as_array().is_some_and(|a| a.contains(&json!(lone.hex())))).count()
    };
    h.run("setprop", json!({"device": lone.hex(), "key": "half.p.manufacturer_part_no", "value": "PN-P"})).unwrap();
    assert_eq!(count(&mut h), 1);
    bought(&mut h, lone);
    assert_eq!(count(&mut h), 2);
}

#[test]
fn halves_reference_each_other_across_pages() {
    let mut h = H::new(4410);
    let c: DeviceId = id(&row(&mut h, json!({"halves": "socket"})), "device");
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    row(&mut h, json!({"halves": "plug", "device": c.hex()}));
    let d = h.doc();
    let s = connectors::half_goto(&d, c, Side::Socket).unwrap();
    let p = connectors::half_goto(&d, c, Side::Plug).unwrap();
    let list = connectors::ref_classes(&d, c);
    let edges = connectors::ref_edges(&d, c, &list);
    assert!(edges.contains(&(s, p)) && edges.contains(&(p, s)));
    let parts = ecad_engine::references::draw::devices::parts_on_page(&d, p2);
    assert!(parts.iter().any(|x| x.rep == p), "the plug's reference is drawn on its page");
    assert!(connectors::hover_words(&d, c, Side::Socket).unwrap().contains("mates with"));
}

/// The place of the other half never lies over the pin numbers of its half, however it is turned, and two halves drawn
/// against each other need none.
#[test]
fn a_halfs_reference_is_clear_of_its_pin_numbers() {
    use ecad_electrical::references::devices::table::Shape;
    use ecad_engine::references::draw::devices::parts_on_page;
    let mut h = H::new(4413);
    let p1 = h.first_page();
    let both: DeviceId = id(&row(&mut h, json!({"at": [50, 200]})), "device");
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    for (n, turn) in [0, 90, 180, 270].into_iter().enumerate() {
        let at = json!([50 + 60 * n, 100]);
        h.activate(p1);
        let c: DeviceId = id(&row(&mut h, json!({"halves": "socket", "at": at, "rotation": turn})), "device");
        h.activate(p2);
        row(&mut h, json!({"halves": "plug", "device": c.hex(), "at": at, "rotation": turn}));
    }
    let d = h.doc();
    // Upright texts near enough: 0.6 of their height for each character.
    let clear = |a: Pt, wa: f64, ha: f64, b: Pt, wb: f64, hb: f64| (a.x - b.x).abs() > (wa + wb) / 2.0 || (a.y - b.y).abs() > (ha + hb) / 2.0;
    let mut seen = 0;
    for page in [p1, p2] {
        let labels: Vec<_> = ecad_engine::devices::draw::texts_on_page(&d, page)
            .into_iter()
            .filter(|t| matches!(t.of, ecad_electrical::devices::texts::TextOf::ConnectionPoint(_)))
            .collect();
        for part in parts_on_page(&d, page) {
            let Shape::Text { at, value, height, halign, valign, .. } = &part.shape else { continue };
            seen += 1;
            assert_ne!(d.representations()[&part.rep].subject, Subject::Device(both), "two halves drawn together show no reference");
            // The middle of a text of width `w` at its anchor.
            let mid = |at: Pt, w: f64, h: f64, across: String, up: String| {
                let dx = if across == "Left" {
                    w / 2.0
                } else if across == "Right" {
                    -w / 2.0
                } else {
                    0.0
                };
                let dy = if up == "Top" {
                    -h / 2.0
                } else if up == "Middle" {
                    0.0
                } else {
                    h / 2.0
                };
                Pt::new(at.x + dx, at.y + dy)
            };
            let w = 0.6 * height * value.chars().count() as f64;
            let r = mid(*at, w, *height, format!("{halign:?}"), format!("{valign:?}"));
            for l in labels.iter().filter(|l| l.rep == part.rep) {
                let lw = 0.6 * l.height * l.value.chars().count() as f64;
                assert!(
                    clear(r, w, *height, mid(l.at, lw, l.height, format!("{:?}", l.halign), format!("{:?}", l.valign)), lw, l.height),
                    "{value} lies over pin {}",
                    l.value
                );
            }
        }
    }
    assert_eq!(seen, 8, "each half on its own page shows its mate's place");
}

#[test]
fn pinlabel_renames_a_pin_on_both_halves() {
    let mut h = H::new(4411);
    let c: DeviceId = id(&row(&mut h, json!({})), "device");
    let d0 = h.doc();
    let (s3, p3) = (pin(&d0, c, ".s", "3"), pin(&d0, c, ".p", "3"));
    let before = h.head();
    h.run("pinlabel", json!({"device": c.hex(), "pin": "3", "to": "PE"})).unwrap();
    assert_eq!(h.head(), before + 1);
    let d = h.doc();
    assert_eq!(d.connection_points()[&s3].label.as_deref(), Some("PE"));
    assert_eq!(d.connection_points()[&p3].label.as_deref(), Some("PE"));
    assert_eq!(net(&d, s3), net(&d, p3), "still mated");
    let e = h.run("pinlabel", json!({"device": c.hex(), "pin": "PE", "to": "4"})).unwrap_err();
    assert!(e.contains("already has a pin 4"), "{e}");
    h.cmdline("u");
    assert_eq!(h.doc().connection_points()[&s3].label.as_deref(), Some("3"));
}

#[test]
fn hostile_input_is_refused_without_a_panic() {
    let mut h = H::new(4412);
    let long: Vec<String> = (0..10_000).map(|i| format!("P{i}")).collect();
    for p in [
        json!({"pins": 100000, "layout": "row", "at": [0, 0]}),
        json!({"names": long, "layout": "row", "at": [0, 0]}),
        json!({"names": "x".repeat(10_000), "layout": "row", "at": [0, 0]}),
        json!({"names": ["A\u{1}"], "pins": 1, "layout": "pins", "line": [[0, 0], [1, 1]]}),
        json!({"layout": "row"}),
        json!({"layout": "pins"}),
        json!({"layout": "row", "at": [1e300, 0]}),
        json!({"rotation": 45, "at": [0, 0]}),
        json!({"family": "nonsense", "at": [0, 0]}),
    ] {
        assert!(h.run("connector", p.clone()).is_err(), "{p}");
    }
    assert!(h.run("pinlabel", json!({"device": "nothing", "pin": "1", "to": "2"})).is_err());
    let c: DeviceId = id(&row(&mut h, json!({})), "device");
    for v in ["0", "65", "-1", "1e9", "x"] {
        assert!(h.run("setprop", json!({"device": c.hex(), "key": "pins", "value": v})).is_err(), "{v}");
    }
    assert!(h.run("pinlabel", json!({"device": c.hex(), "pin": "1", "to": "a b"})).is_err());
    assert!(h.run("pinlabel", json!({"device": c.hex(), "pin": "1", "to": "x".repeat(10_000)})).is_err());
}

#[test]
fn a_connector_pin_is_never_read_as_a_strip_level() {
    let mut h = H::new(4413);
    let c: DeviceId = id(&row(&mut h, json!({})), "device");
    let d = h.doc();
    let t = pin(&d, c, ".s", "2");
    let tag = ecad_electrical::devices::tags::tag_words(&d, c);
    assert_eq!(ecad_electrical::terminal_strips::terminal_blocks::shown_label(&d, t), Some(format!("{tag}.S:2")));
    assert_eq!(ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&d, t), format!("{tag}.S:2"));
}

#[test]
fn version_one_halves_stay_separate_and_new_ones_embed_version_two() {
    let mut h = H::new(4414);
    // A project holding a version-1 socket: the definition without bridges, seq 1.
    let s = symbols::catalogue::by_key("socket4").unwrap();
    let mut old = s.iso_definition().unwrap().clone();
    old.bridges.clear();
    let hash = ecad_file::definition_hash(&ecad_model::Definition { origin: None, ..old.clone() }).unwrap();
    if let Some(o) = old.origin.as_mut() {
        o.library_seq = 1;
        o.content_hash = hash;
    }
    assert!(!symbols::project::is_mating(&old));
    assert_eq!(symbols::catalogue::kind_of_definition(&old), Some(symbols::Kind::Fixed { exclusive: true }));
    // A new socket half embeds version 2 beside it and is a connector.
    h.cfg(|p| {
        let id: ecad_model::DefinitionId = p.ids.fresh();
        p.ledger.commit(ecad_model::Author::User, "old", vec![ecad_model::Op::EmbedDefinition { id, definition: old.clone() }]).unwrap();
    });
    let c: DeviceId = id(&h.run("place", json!({"symbol": "socket4", "at": [0, 0]})).unwrap(), "device");
    let d = h.doc();
    assert!(connectors::connector_of(&d, c).is_some_and(|x| x.mating));
    assert_eq!(
        d.definitions()
            .values()
            .filter(|x| symbols::catalogue::of_definition(x).is_some_and(|y| y.key == ecad_electrical::symbols::StarterKey::Socket4))
            .count(),
        2
    );
}

#[test]
fn every_starter_bridges_only_keys_a_placement_writes() {
    for s in symbols::catalogue::STARTERS.iter() {
        let d = s.iso_definition().unwrap();
        for k in d.bridges.iter().flatten() {
            assert!(symbols::project::bridge_key_ok(d, k), "{} bridges {k}", s.key);
        }
    }
    let mut d = symbols::catalogue::by_key("plug4").unwrap().iso_definition().unwrap().clone();
    d.bridges = vec![vec![".s".parse().unwrap(), ".in".parse().unwrap()]];
    assert!(!symbols::project::bridge_key_ok(&d, &".in".parse().unwrap()));
}

// ------------------------------------------------------------------------------- half locations, indexes and checks

/// A half's BOM location is its own override (`location.plug`), else the connector's; a box or a
/// page `location` on the half's own page is only its context (proposals kept off here), also when
/// that page is not the connector's first.
#[test]
fn a_half_location_is_its_override_else_the_connector_not_its_page() {
    let mut h = H::new(4420);
    let c: DeviceId = id(&row(&mut h, json!({"halves": "socket"})), "device");
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    row(&mut h, json!({"halves": "plug", "device": c.hex()}));
    bought(&mut h, c);
    let half_location = |h: &mut H, end: &str| -> Value {
        let rows = h.run("bom", json!({"limit": 500})).unwrap()["rows"].as_array().cloned().unwrap();
        rows.into_iter().find(|r| r["tags"].as_str().is_some_and(|t| t.ends_with(end))).map(|r| r["location"].clone()).unwrap_or(Value::Null)
    };
    let plug_context = |h: &mut H| {
        let d = h.doc();
        let r = ecad_electrical::symbols::reps::goto(&d, c, Some(Side::Plug)).unwrap();
        ecad_electrical::locations::rep_context(&d, &d.representations()[&r], &mut ecad_electrical::locations::BoxCache::default()).value
    };
    // `keep`, so the connector is not given the proposal (that is the outputs tests').
    h.run("pageprops", json!({"location": "+FIELD", "proposal": "keep"})).unwrap();
    assert_eq!(half_location(&mut h, ".P"), Value::Null, "a page location is not the plug's location");
    assert_eq!(plug_context(&mut h).as_deref(), Some("+FIELD"), "it proposes");
    h.run("locationbox", json!({"location": "+JB1", "corners": [[0, 0], [300, 200]], "proposal": "keep"})).unwrap();
    assert_eq!(half_location(&mut h, ".P"), Value::Null, "nor is a box around the plug");
    assert_eq!(plug_context(&mut h).as_deref(), Some("+JB1"), "the box proposes");
    // The connector's own location reaches both halves; the plug's override beats it.
    h.run("setlocation", json!({"device": c.hex(), "value": "+CP1"})).unwrap();
    assert_eq!(half_location(&mut h, ".P"), "+CP1");
    assert_eq!(half_location(&mut h, ".S"), "+CP1");
    h.run("setlocation", json!({"device": c.hex(), "type": "plug", "value": "+JB1"})).unwrap();
    assert_eq!(half_location(&mut h, ".P"), "+JB1", "the plug's override");
    assert_eq!(half_location(&mut h, ".S"), "+CP1", "the socket keeps the connector's");
}

/// The half rows' groups are kept; an unrelated edit groups nothing, and the
/// kept counts equal a rebuild.
#[test]
fn half_row_groups_are_kept_not_regrouped() {
    let mut h = H::new(4421);
    row(&mut h, json!({}));
    let count = |h: &mut H| h.cfg(|p| p.reports().bom_count(ecad_electrical::reports::Group::Location));
    let n = count(&mut h);
    let g0 = h.cfg(|p| p.reports().half_groupings.load(std::sync::atomic::Ordering::Relaxed));
    h.wire_pp(&[(300.0, 300.0), (350.0, 300.0)]).unwrap();
    assert_eq!(count(&mut h), n);
    let g1 = h.cfg(|p| p.reports().half_groupings.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(g0, g1, "an unrelated edit and the counts group no half rows");
    let rebuilt =
        h.p(|p| ecad_electrical::reports::kept::ReportModels::build(p.ledger.document()).bom_count(ecad_electrical::reports::Group::Location));
    assert_eq!(count(&mut h), rebuilt);
}

/// The connector index is built again after each commit and equals a rebuild.
#[test]
fn the_connector_index_equals_a_rebuild_after_each_commit() {
    let mut h = H::new(4422);
    let a: DeviceId = id(&row(&mut h, json!({})), "device");
    let b: DeviceId = id(&row(&mut h, json!({"at": [50, 150]})), "device");
    h.run("setprop", json!({"device": b.hex(), "key": "connector.side.socket", "value": "F"})).unwrap();
    let key = ecad_electrical::defaults::connectors::SIDE_SOCKET.key;
    let inh = h.p(|p| p.connectors().inheriting(key));
    assert!(inh.contains(&a) && !inh.contains(&b), "{inh:?}");
    h.wire_pp(&[(300.0, 300.0), (350.0, 300.0)]).unwrap();
    h.run("setprop", json!({"device": a.hex(), "key": "half.s.manufacturer", "value": "ACME"})).unwrap();
    // The project's side name: only the inheriting connector's half tag changes.
    h.run("setdefault", json!({"key": key, "value": "B"})).unwrap();
    let d = h.doc();
    assert!(connectors::half_tag(&d, a, Side::Socket).ends_with(".B"));
    assert!(connectors::half_tag(&d, b, Side::Socket).ends_with(".F"));
    let (kept, built) = h.p(|p| (p.connectors().clone(), connectors::Index::build(p.ledger.document())));
    assert!(kept == built, "the kept index equals a rebuild");
    h.cmdline("u");
    let (kept, built) = h.p(|p| (p.connectors().clone(), connectors::Index::build(p.ledger.document())));
    assert!(kept == built, "also after undo");
}

/// A typed pin list is kept, in order; its undrawn names come next; `pinlabel` keeps the list in
/// step.
#[test]
fn a_typed_pin_list_is_kept_in_order() {
    let mut h = H::new(4423);
    three_wires(&mut h);
    let v = h
        .run("connector", json!({"halves": "socket", "pins": 4, "names": ["L", "N", "PE", "SH"], "layout": "pins", "line": [[90, 200], [125, 200]]}))
        .unwrap();
    let c: DeviceId = id(&v, "device");
    assert_eq!(h.doc().devices()[&c].value("pin_names").as_deref(), Some("L,N,PE,SH"));
    let v = h.run("place", json!({"symbol": "pins", "device": c.hex(), "at": [200, 50]})).unwrap();
    assert_eq!(v["connection_points"][0]["pin"], "PE", "the next listed name, never lost");
    h.run("place", json!({"symbol": "pins", "device": c.hex(), "at": [220, 50]})).unwrap();
    let e = h.run("place", json!({"symbol": "pins", "device": c.hex(), "at": [240, 50]})).unwrap_err();
    assert!(e.contains("(L, N, PE, SH)"), "names in pin order: {e}");
    h.run("pinlabel", json!({"device": c.hex(), "pin": "SH", "to": "S"})).unwrap();
    assert_eq!(h.doc().devices()[&c].value("pin_names").as_deref(), Some("L,N,PE,S"));
}

/// Ignore and Place mates on the Checks rows; Ctrl+Space's device search finds a typed
/// half or pin name.
#[test]
fn checks_fixes_and_typed_search() {
    let mut h = H::new(4424);
    let c: DeviceId = id(&row(&mut h, json!({"halves": "socket", "family": "dsub", "pins": 9})), "device");
    h.run("place", json!({"symbol": "m12p5", "device": c.hex(), "at": [50, 150]})).unwrap();
    let rows = ecad_engine::checks::all(&h.doc(), 1e-6);
    let fam = rows.iter().find(|r| r.kind.name() == "connector-family").expect("family row");
    h.run("ignorecheck", json!({"finding": fam.finding()})).unwrap();
    assert!(ecad_engine::checks::all(&h.doc(), 1e-6).iter().all(|r| r.kind.name() != "connector-family"), "ignored, it leaves the rows");
    let lone = ecad_engine::checks::all(&h.doc(), 1e-6).into_iter().find(|r| r.kind.name() == "connector-lone-pin").expect("lone row");
    assert_eq!(lone.fix, Some(ecad_electrical::checks::Fix::PlaceMates(c, Side::Plug)));
    let d = h.doc();
    let tag = ecad_electrical::devices::tags::tag_words(&d, c);
    assert_eq!(ecad_electrical::devices::json::devices(&d, Some(&format!("{tag}.S:3"))), vec![c]);
    assert_eq!(ecad_electrical::devices::json::devices(&d, Some(&format!("{tag}.P"))), vec![c]);
}

/// `pin_names` and an ignored row survive saving and opening, and still act after it.
#[test]
fn pin_names_and_an_ignored_row_round_trip() {
    let tmp = tempfile::Builder::new().prefix("ecad-044-roundtrip-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let mut h = H::new(4425);
    let c: DeviceId = id(&row(&mut h, json!({"halves": "socket", "family": "dsub", "pins": 9})), "device");
    h.run("setprop", json!({"device": c.hex(), "key": "pin_names", "value": "A,B,C,D,E,F,G,H,J"})).unwrap();
    h.run("place", json!({"symbol": "m12p5", "device": c.hex(), "at": [50, 150]})).unwrap();
    let family = |rows: Vec<ecad_electrical::checks::Check>| rows.into_iter().find(|r| r.kind.name() == "connector-family");
    let row = family(ecad_engine::checks::all(&h.doc(), 1e-6)).expect("family row");
    h.run("ignorecheck", json!({"finding": row.finding(), "reason": "adapter fitted"})).unwrap();
    let path = dir.join("roundtrip.ecadproj").display().to_string();
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    h.s.execute("saveas", &json!({"path": path})).unwrap();
    let before = h.doc().devices()[&c].clone();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    drop(h);
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 4426).unwrap();
    let doc = project.read(&mut s, |p, _| p.ledger.document().clone()).unwrap();
    let after = &doc.devices()[&c];
    assert_eq!(after.device_type, before.device_type);
    assert_eq!(connectors::pin_names(&doc, c), Some(["A", "B", "C", "D", "E", "F", "G", "H", "J"].map(String::from).to_vec()));
    assert!(family(ecad_engine::checks::all(&doc, 1e-6)).is_none(), "still ignored");
    assert_eq!(doc.ignored().get(&row.finding()).and_then(|i| i.reason.as_ref()).map(|r| r.to_string()).as_deref(), Some("adapter fitted"));
    drop(project);
}

/// A connector's part line goes under the half `part.<n>.half`
/// names (else its first drawn half), with that half's tag and location; nested, it follows that
/// half's row.
#[test]
fn part_lines_go_under_their_half() {
    let mut h = H::new(4427);
    let c: DeviceId = id(&row(&mut h, json!({})), "device");
    bought(&mut h, c);
    h.run("setprop", json!({"device": c.hex(), "key": "half.p.location", "value": "+FIELD"})).unwrap();
    h.run("partline", json!({"device": c.hex(), "add": {"manufacturer_part_no": "CRIMP-1", "description": "Crimp contact", "qty": "4"}})).unwrap();
    h.run("setprop", json!({"device": c.hex(), "key": "part.1.half", "value": "p"})).unwrap();
    let tag = ecad_electrical::devices::tags::tag_words(&h.doc(), c);
    let rows = |h: &mut H| h.run("bom", json!({"limit": 500})).unwrap()["rows"].as_array().cloned().unwrap();
    let flat = rows(&mut h);
    let line = flat.iter().find(|r| r["manufacturer_part_no"] == "CRIMP-1").unwrap_or_else(|| panic!("{flat:?}"));
    assert_eq!(line["location"], "+FIELD", "the plug half's location: {line}");
    let e = h.run("setprop", json!({"device": c.hex(), "key": "part.1.half", "value": "x"})).unwrap_err();
    assert!(e.contains("s (the socket half) or p"), "{e}");
    h.run("setdefault", json!({"key": "bom.lines", "value": "nested"})).unwrap();
    let nested = rows(&mut h);
    let at = |pred: &dyn Fn(&Value) -> bool| nested.iter().position(pred);
    let plug = at(&|r: &Value| r["tags"].as_str().is_some_and(|t| t == format!("{tag}.P"))).unwrap_or_else(|| panic!("{nested:?}"));
    let crimp = at(&|r: &Value| r["manufacturer_part_no"] == "CRIMP-1").unwrap_or_else(|| panic!("{nested:?}"));
    assert_eq!(crimp, plug + 1, "the line follows the plug half's row: {nested:?}");
    assert_eq!(
        h.p(|p| ecad_electrical::reports::accessories::as_keys(&p.ledger.document().devices()[&c].accessories).get("part.1.half").cloned())
            .as_deref(),
        Some("p")
    );
}

// ------------------------------------------------------------------------------- helpers

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn qty(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0)
}

/// The connector a `connector` result names.
fn conn_of(v: &Value) -> DeviceId {
    for k in ["connector", "device"] {
        if v[k].is_string() {
            return id(v, k);
        }
    }
    panic!("no connector ID in {v}")
}

/// A connector's terminals by (side key, pin label).
fn pins_json(d: &Document, c: DeviceId) -> BTreeMap<(String, String), ConnectionPointId> {
    d.connection_points_of(c)
        .map(|(t, x)| {
            ((x.key.as_ref().map(ToString::to_string).unwrap_or_default(), x.label.as_ref().map(ToString::to_string).unwrap_or_default()), t)
        })
        .collect()
}

fn pin_json(d: &Document, c: DeviceId, side: &str, label: &str) -> ConnectionPointId {
    pins_json(d, c).get(&(side.to_string(), label.to_string())).copied().unwrap_or_else(|| panic!("{side}:{label} missing: {:?}", pins_json(d, c)))
}

/// The pin labels drawn on one side, in natural order.
fn side_labels(d: &Document, c: DeviceId, side: &str) -> Vec<String> {
    let mut v: Vec<String> = pins_json(d, c).keys().filter(|(k, _)| k == side).map(|(_, l)| l.clone()).collect();
    v.sort_by_key(|l| (l.parse::<u64>().unwrap_or(u64::MAX), l.clone()));
    v
}

fn tag(d: &Document, c: DeviceId) -> String {
    ecad_electrical::devices::tags::tag_words(d, c)
}

fn name(h: &mut H, t: ConnectionPointId) -> String {
    let d = h.doc();
    ecad_electrical::connectors::pin_name(&d, t).unwrap_or_else(|| ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&d, t))
}

fn net_json(h: &mut H, t: ConnectionPointId) -> Option<ecad_model::NetKey> {
    h.doc().connectivity().net_of_connection_point(t)
}

fn wire_number(h: &mut H, t: ConnectionPointId) -> String {
    s(&h.run("net", json!({"connection_point": t.hex()})).unwrap()["number"])
}

fn newpage(h: &mut H, number: &str, title: &str) -> PageId {
    let p: PageId = id(&h.run("newpage", json!({"title": title, "number": number})).unwrap(), "page");
    h.activate(p);
    p
}

/// Vertical wires at `xs`, from y 250 to y 150, on the active page, between connection points of
/// one device.
fn drops(h: &mut H, xs: &[f64]) -> Vec<WireId> {
    let ends: Vec<(f64, f64)> = xs.iter().flat_map(|x| [(*x, 250.0), (*x, 150.0)]).collect();
    h.points_at(&ends);
    xs.iter().map(|x| id(&h.run("wire", json!({"points": pts(&[(*x, 250.0), (*x, 150.0)])})).unwrap(), "wire")).collect()
}

/// Where `t` is shown on `page`, if it is.
fn shown_at(d: &Document, page: PageId, t: ConnectionPointId) -> Option<Pt> {
    ecad_model::connectivity::derive::connection_point_positions(d, page).into_iter().find(|(x, _, _)| *x == t).map(|(_, _, p)| p)
}

/// A wire from pin `t` (on `page`) 20 mm away from its half's body: up from a socket pin, down
/// from a plug pin, unless the mate on the same page says the halves are swapped.
fn wire_out(h: &mut H, page: PageId, c: DeviceId, t: ConnectionPointId) -> WireId {
    h.activate(page);
    let d = h.doc();
    let at = shown_at(&d, page, t).unwrap_or_else(|| panic!("{} not on that page", name(h, t)));
    let term = &d.connection_points()[&t];
    let side = term.key.as_ref().map(ToString::to_string).unwrap_or_default();
    let other = if side == ".s" { ".p" } else { ".s" };
    let mate = pins_json(&d, c)
        .get(&(other.to_string(), term.label.as_ref().map(ToString::to_string).unwrap_or_default()))
        .and_then(|m| shown_at(&d, page, *m));
    let dir = match mate {
        Some(m) if (at.y - m.y).abs() > 1e-6 => (at.y - m.y).signum(),
        _ if side == ".s" => 1.0,
        _ => -1.0,
    };
    let v = h.wire_pp(&[(at.x, at.y), (at.x, at.y + 20.0 * dir)]).unwrap();
    let w: WireId = id(&v, "wire");
    assert!(h.doc().wires()[&w].ends.contains(&t), "the wire lands on {}", name(h, t));
    w
}

fn last_ops(h: &mut H) -> Vec<Op> {
    h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default())
}

fn bom(h: &mut H) -> Vec<Value> {
    h.run("bom", json!({"limit": 5000})).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

/// BOM rows whose tag column names exactly `t` (a half tag, or a device tag).
fn bom_rows(h: &mut H, t: &str) -> Vec<Value> {
    bom(h).into_iter().filter(|r| s(&r["tags"]).split([',', ' ']).any(|x| x.trim() == t)).collect()
}

fn wirelist(h: &mut H) -> Vec<Value> {
    h.run("wirelist", json!({"limit": 5000})).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

fn checks_of(h: &mut H, kind: &str) -> Vec<Value> {
    h.run("checks", json!({"kinds": [kind]})).unwrap()["checks"].as_array().cloned().unwrap_or_default()
}

/// Every row of `kind` has a go-to (an object) and, where `fix` says so, a fix.
/// A Checks row's words: its kind's title (`text`) and what it names (`which`).
fn row_words(r: &Value) -> String {
    format!("{} {}", s(&r["text"]), s(&r["which"]))
}

fn rows_have(h: &mut H, kind: &str, fix: bool) {
    let rows = ecad_engine::checks::all(&h.doc(), 1e-6);
    let mine: Vec<_> = rows.iter().filter(|c| c.kind.name() == kind).collect();
    assert!(!mine.is_empty(), "no {kind} row");
    for c in mine {
        assert!(c.object != ecad_electrical::checks::Object::None, "{kind} row without a go-to: {c:?}");
        if fix {
            assert!(c.fix.is_some(), "{kind} row without its fix: {c:?}");
        }
    }
}

fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build(p.ledger.document()))
    });
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location), "kept BOM differs from a rebuild");
    assert_eq!(kept.bom_table(Group::Part), built.bom_table(Group::Part), "kept BOM by part differs from a rebuild");
    assert_eq!(kept.wire_table(), built.wire_table(), "kept wire list differs from a rebuild");
    assert!(kept.strips == built.strips, "kept strips differ from a rebuild");
    h.checks_as_built("connectors");
}

fn model_parts(d: &Document) -> impl PartialEq + std::fmt::Debug + '_ {
    (
        d.devices(),
        d.connection_points(),
        d.wires(),
        d.cables(),
        d.pages(),
        d.page_order(),
        d.representations(),
        d.items(),
        d.display(),
        d.definitions(),
    )
}

/// One write: exactly one transaction; `u` gives back the document before it and `redo` the one
/// after; the kept reports equal a rebuild after each step.
fn step(h: &mut H, cmd: &str, params: Value) -> Value {
    let before = h.doc();
    let head = h.head();
    let v = h.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
    assert_eq!(h.head(), head + 1, "{cmd} {params}: one transaction ({v})");
    let after = h.doc();
    same_as_built(h);
    h.cmdline("u");
    assert_eq!(model_parts(&h.doc()), model_parts(&before), "{cmd} {params}: undo");
    same_as_built(h);
    h.run("redo", Value::Null).unwrap();
    assert_eq!(model_parts(&h.doc()), model_parts(&after), "{cmd} {params}: redo");
    same_as_built(h);
    v
}

/// A refused write: an error whose text contains each of `words`, and nothing written.
fn refused(h: &mut H, cmd: &str, params: Value, words: &[&str]) -> String {
    let head = h.head();
    let Err(e) = h.run(cmd, params.clone()) else { panic!("{cmd} {params} must be refused") };
    assert_eq!(h.head(), head, "{cmd} {params}: a refusal writes nothing");
    for w in words {
        assert!(e.contains(w), "{cmd} {params}: {e:?} does not say {w:?}");
    }
    e
}

/// Hostile input: any outcome but a panic; a refusal writes nothing and is in words.
fn survives(h: &mut H, cmd: &str, params: Value) {
    let head = h.head();
    match h.run(cmd, params.clone()) {
        Ok(_) => assert!(h.head() <= head + 1, "{cmd}"),
        Err(e) => {
            assert_eq!(h.head(), head, "{cmd}: refused ({e}) but wrote");
            assert!(!e.trim().is_empty(), "{cmd}: a refusal in words");
        }
    }
}

/// Everything that reads connectors, once: none may panic, and the kept views equal a rebuild.
fn read_everything(h: &mut H) {
    h.run("bom", json!({"limit": 5000})).unwrap();
    h.run("bom", json!({"group": "part"})).unwrap();
    h.run("wirelist", json!({"limit": 5000})).unwrap();
    h.run("stripplan", json!({"limit": 5000})).unwrap();
    h.run("references", json!({"limit": 2000})).unwrap();
    h.run("checks", json!({})).unwrap();
    h.run("devices", json!({})).unwrap();
    h.run("renumber", json!({"kind": "terminal_blocks", "preview": true})).unwrap();
    let d = h.doc();
    let _ = d.connectivity();
    let _ = ecad_engine::checks::all(&d, 1e-6);
    for t in d.connection_points().keys() {
        let _ = ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&d, *t);
        let _ = ecad_electrical::terminal_strips::terminal_blocks::shown_label(&d, *t);
    }
    same_as_built(h);
}

/// The symbols (representations) of `c` on `page`.
fn reps_on(d: &Document, c: DeviceId, page: PageId) -> Vec<RepresentationId> {
    d.representations_of(Subject::Device(c)).filter(|(_, r)| r.page == page).map(|(rid, _)| rid).collect()
}

/// The representation showing `t`.
fn rep_of(d: &Document, t: ConnectionPointId) -> RepresentationId {
    let c = d.connection_points()[&t].device().unwrap();
    d.representations_of(Subject::Device(c)).find(|(_, r)| r.connection_points.contains_key(&t)).map(|(rid, _)| rid).expect("shown")
}

fn page_no(d: &Document, p: PageId) -> String {
    ecad_model::document::book::page_number(d, p)
}

/// Save the ledger as it is (also after raw commits) and open it as a user would.
fn reload(mut h: H, tag: &str, seed: u64) -> (H, String) {
    let dir = tmp_dir(tag);
    let path = dir.join("Stecker -X01 (S P).ecadproj").display().to_string();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.s.execute("saveas", &json!({"path": path})).unwrap();
    h.close_all();
    drop(h);
    (reopen(&path, seed), path)
}

// ------------------------------------------------------------------------------- fixture C

struct C {
    h: H,
    p100: PageId,
    p101: PageId,
    p102: PageId,
    /// The three wires on page 100 (24 V, 0 V, signal).
    w: Vec<WireId>,
}

const XS: [f64; 3] = [100.0, 110.0, 120.0];

fn fixture_c(seed: u64) -> C {
    let mut h = H::numbered(seed);
    let p100 = newpage(&mut h, "100", "Sensor");
    let w = drops(&mut h, &XS);
    let p101 = newpage(&mut h, "101", "Field");
    h.run("locationbox", json!({"location": "+FIELD", "corners": [[5, 5], [400, 280]], "page": p101.hex()})).unwrap();
    let p102 = newpage(&mut h, "102", "Cabinet");
    h.run("locationbox", json!({"location": "+CP1", "corners": [[5, 5], [400, 280]], "page": p102.hex()})).unwrap();
    h.activate(p101);
    C { h, p100, p101, p102, w }
}

/// `-X01`: a plain 4-pin pair as rows on page 101.
fn with_x01(c: &mut C) -> DeviceId {
    c.h.activate(c.p101);
    let v = c.h.run("connector", json!({"halves": "both", "family": "plain", "pins": 4, "layout": "row", "at": [100, 100], "page": c.p101.hex()}));
    conn_of(&v.unwrap_or_else(|e| panic!("connector row: {e}")))
}

/// `-X02`: M12 4-pin pin pairs across page 100's three wires.
fn with_x02(c: &mut C) -> (DeviceId, Value) {
    c.h.activate(c.p100);
    let v = c
        .h
        .run("connector", json!({"halves": "both", "family": "m12", "pins": 4, "names": "numbers", "layout": "pins", "line": [[90, 200], [130, 200]], "page": c.p100.hex()}))
        .unwrap_or_else(|e| panic!("connector pins: {e}"));
    (conn_of(&v), v)
}

// ------------------------------------------------------------------------------- pairs as rows

/// One device `-X01`, halves `-X01.S:1…4` and `-X01.P:1…4` (keys `.s`/`.p`, labels 1–4);
/// one transaction with one `EmbedDefinition` each for `socket4` and `plug4` at version 2 with
/// the bridge `[".s", ".p"]`; explicit connection points; `u` removes it all, redo puts it back.
#[test]
fn row_pair_is_one_device_with_two_halves_one_transaction() {
    let mut c = fixture_c(0x7044_0001);
    let before_defs = c.h.doc().definitions().len();
    let v =
        step(&mut c.h, "connector", json!({"halves": "both", "family": "plain", "pins": 4, "layout": "row", "at": [100, 100], "page": c.p101.hex()}));
    let x = conn_of(&v);
    let d = c.h.doc();
    assert_eq!(tag(&d, x), "-X01", "{v}");
    assert_eq!(side_labels(&d, x, ".s"), ["1", "2", "3", "4"]);
    assert_eq!(side_labels(&d, x, ".p"), ["1", "2", "3", "4"]);
    assert_eq!(d.connection_points_of(x).count(), 8, "one connection point per pin per half");
    // No other X device: one connector, not two half devices.
    let xs: Vec<DeviceId> = d.devices().keys().copied().filter(|k| tag(&d, *k).starts_with("-X")).collect();
    assert_eq!(xs, [x], "one device for both halves");
    for t in pins_json(&d, x).values() {
        let n = name(&mut c.h, *t);
        let term = &d.connection_points()[t];
        let side = if term.key.as_ref().map(ToString::to_string).as_deref() == Some(".s") { "S" } else { "P" };
        assert_eq!(n, format!("-X01.{side}:{}", term.label.as_ref().map(ToString::to_string).unwrap_or_default()), "pin name");
    }
    // The ops.
    let ops = last_ops(&mut c.h);
    let embeds: Vec<&ecad_model::Definition> =
        ops.iter().filter_map(|o| if let Op::EmbedDefinition { definition, .. } = o { Some(definition) } else { None }).collect();
    assert_eq!(embeds.len(), 2, "one EmbedDefinition per new half definition: {ops:?}");
    for (k, def) in ["socket4", "plug4"].map(|k| (k, ecad_electrical::symbols::catalogue::by_key(k).expect(k))) {
        let built = def.iso_definition().expect(k);
        let o = built.origin.as_ref().expect("starter origin");
        assert_eq!(o.library_seq, 2, "{k}: version 2");
        assert_eq!(
            built.bridges,
            vec![vec![".s".parse::<ecad_model::PointKey>().unwrap(), ".p".parse::<ecad_model::PointKey>().unwrap()]],
            "{k}: bridge"
        );
        assert!(
            embeds.iter().any(|e| e.origin.as_ref().is_some_and(|eo| eo.definition == o.definition && eo.library_seq == 2)),
            "{k} embedded at v2"
        );
    }
    assert_eq!(c.h.doc().definitions().len(), before_defs + 2);
    assert_eq!(ops.iter().filter(|o| matches!(o, Op::CreateDevice { .. })).count(), 1, "one CreateDevice");
    let adds: Vec<(Option<String>, Option<String>)> = ops
        .iter()
        .filter_map(|o| {
            if let Op::AddConnectionPoint { connection_point, .. } = o {
                Some((connection_point.key.as_ref().map(ToString::to_string), connection_point.label.as_ref().map(ToString::to_string)))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(adds.len(), 8, "{adds:?}");
    assert!(adds.iter().all(|(k, _)| matches!(k.as_deref(), Some(".s" | ".p"))), "{adds:?}");
    let links: Vec<&ecad_model::Representation> =
        ops.iter().filter_map(|o| if let Op::LinkRepresentation { rep, .. } = o { Some(rep) } else { None }).collect();
    assert_eq!(links.len(), 2, "one symbol per half");
    assert!(links.iter().all(|r| r.connection_points.len() == 4), "explicit connection points, also for the first half: {links:?}");
    // Echo.
    let echo = c.h.s.log.iter().rev().take(4).cloned().collect::<Vec<_>>().join("\n");
    assert!(echo.contains("Placed -X01") && echo.contains("-X01.S:1") && echo.contains("-X01.P:1"), "{echo}");
    c.h.check();
}

/// `swap` and `rotation`: the pair still has both halves with the same pins.
#[test]
fn row_swap_and_rotation_keep_the_halves() {
    let mut c = fixture_c(0x7044_0002);
    for (i, (rot, swap)) in [(90, false), (0, true), (270, true)].into_iter().enumerate() {
        let v = step(
            &mut c.h,
            "connector",
            json!({"halves": "both", "family": "plain", "pins": 3, "layout": "row", "at": [60 + 80 * i, 150], "rotation": rot, "swap": swap}),
        );
        let x = conn_of(&v);
        let d = c.h.doc();
        assert_eq!(side_labels(&d, x, ".s"), ["1", "2", "3"], "rot {rot} swap {swap}");
        assert_eq!(side_labels(&d, x, ".p"), ["1", "2", "3"], "rot {rot} swap {swap}");
    }
}

/// One half: `halves: socket` gives one half and no plug pins; adding the plug later
/// (`connector {device}`) joins the same device.
#[test]
fn one_half_then_the_other_on_another_page() {
    let mut c = fixture_c(0x7044_0003);
    let x = conn_of(&step(
        &mut c.h,
        "connector",
        json!({"halves": "socket", "family": "dsub", "pins": 9, "layout": "row", "at": [100, 100], "page": c.p101.hex()}),
    ));
    let d = c.h.doc();
    assert_eq!(side_labels(&d, x, ".s").len(), 9);
    assert!(side_labels(&d, x, ".p").is_empty());
    c.h.activate(c.p102);
    let v = step(&mut c.h, "connector", json!({"device": x.hex(), "halves": "plug", "layout": "row", "at": [100, 100], "page": c.p102.hex()}));
    assert_eq!(conn_of(&v), x, "joins the named connector");
    let d = c.h.doc();
    assert_eq!(side_labels(&d, x, ".p").len(), 9, "family and size taken from the connector");
    assert_eq!(reps_on(&d, x, c.p101).len(), 1);
    assert_eq!(reps_on(&d, x, c.p102).len(), 1);
}

// ------------------------------------------------------------------------------- mating

/// A wire to `-X01.S:3` and one to `-X01.P:3` are one net and one wire number; `.S:3` and
/// `.S:4` are two nets; pins of one half never join each other.
#[test]
fn mated_pins_are_one_net_and_one_wire_number() {
    let mut c = fixture_c(0x7044_0010);
    let x = with_x01(&mut c);
    let d = c.h.doc();
    let (s3, p3, s4, p4) = (pin_json(&d, x, ".s", "3"), pin_json(&d, x, ".p", "3"), pin_json(&d, x, ".s", "4"), pin_json(&d, x, ".p", "4"));
    for t in [s3, p3, s4, p4] {
        wire_out(&mut c.h, c.p101, x, t);
    }
    assert!(net_json(&mut c.h, s3).is_some());
    assert_eq!(net_json(&mut c.h, s3), net_json(&mut c.h, p3), "S:3 and P:3 mate");
    assert_eq!(net_json(&mut c.h, s4), net_json(&mut c.h, p4), "S:4 and P:4 mate");
    assert_ne!(net_json(&mut c.h, s3), net_json(&mut c.h, s4), "pins 3 and 4 are two nets");
    assert_eq!(wire_number(&mut c.h, s3), wire_number(&mut c.h, p3), "one wire number");
    assert_ne!(wire_number(&mut c.h, s3), wire_number(&mut c.h, s4));
    same_as_built(&mut c.h);
    c.h.check();
}

/// Across pages: socket on 101, plug on 102; wires on both pages are one net.
#[test]
fn mating_joins_nets_across_pages() {
    let mut c = fixture_c(0x7044_0011);
    let x = conn_of(
        &c.h.run("connector", json!({"halves": "socket", "family": "plain", "pins": 4, "layout": "row", "at": [100, 100], "page": c.p101.hex()}))
            .unwrap(),
    );
    c.h.activate(c.p102);
    c.h.run("connector", json!({"device": x.hex(), "halves": "plug", "layout": "row", "at": [100, 100], "page": c.p102.hex()})).unwrap();
    let d = c.h.doc();
    let (s2, p2, s1) = (pin_json(&d, x, ".s", "2"), pin_json(&d, x, ".p", "2"), pin_json(&d, x, ".s", "1"));
    wire_out(&mut c.h, c.p101, x, s2);
    wire_out(&mut c.h, c.p101, x, s1);
    wire_out(&mut c.h, c.p102, x, p2);
    assert_eq!(net_json(&mut c.h, s2), net_json(&mut c.h, p2), "mated across pages");
    assert_ne!(net_json(&mut c.h, s1), net_json(&mut c.h, p2));
    assert_eq!(wire_number(&mut c.h, s2), wire_number(&mut c.h, p2));
    // Deleting the plug half's symbol unmates: two nets again.
    let d = c.h.doc();
    let rep = rep_of(&d, p2);
    let item = d.representations()[&rep].items[0];
    let hnd = c.h.handle_of(c.p102, item);
    c.h.activate(c.p102);
    c.h.run("erase", json!({"handles": [hnd.hex()]})).unwrap();
    let still = c.h.doc().connection_points().contains_key(&p2);
    if still {
        assert_ne!(net_json(&mut c.h, s2), net_json(&mut c.h, p2), "an undrawn plug pin joins nothing");
    }
    same_as_built(&mut c.h);
    c.h.cmdline("u");
    assert_eq!(net_json(&mut c.h, s2), net_json(&mut c.h, p2), "undo mates them again");
    same_as_built(&mut c.h);
}

/// Two connectors never join each other, even with the same pin names.
#[test]
fn halves_of_different_connectors_never_join() {
    let mut c = fixture_c(0x7044_0012);
    let x1 = with_x01(&mut c);
    let x3 = conn_of(
        &c.h.run("connector", json!({"halves": "both", "family": "plain", "pins": 4, "layout": "row", "at": [250, 100], "page": c.p101.hex()}))
            .unwrap(),
    );
    let d = c.h.doc();
    let (a, b) = (pin_json(&d, x1, ".s", "1"), pin_json(&d, x3, ".p", "1"));
    wire_out(&mut c.h, c.p101, x1, a);
    wire_out(&mut c.h, c.p101, x3, b);
    assert_ne!(net_json(&mut c.h, a), net_json(&mut c.h, b));
}

// ------------------------------------------------------------------------------- pin pairs on wires

/// Pin pairs across three wires: `-X02` with pins 1–3 mated, `pins_json = 4`; each wire split,
/// both parts keep the wire's number and are one net; three wires, three nets; one transaction.
#[test]
fn pin_pairs_across_wires_split_and_keep_the_number() {
    let mut c = fixture_c(0x7044_0020);
    with_x01(&mut c);
    c.h.activate(c.p100);
    let before_numbers: Vec<String> = c.w.clone().iter().map(|w| s(&c.h.run("net", json!({"wire": w.hex()})).unwrap()["number"])).collect();
    let v = step(
        &mut c.h,
        "connector",
        json!({"halves": "both", "family": "m12", "pins": 4, "names": "numbers", "layout": "pins", "line": [[90, 200], [130, 200]], "page": c.p100.hex()}),
    );
    let x = conn_of(&v);
    let d = c.h.doc();
    assert_eq!(tag(&d, x), "-X02", "{v}");
    assert_eq!(side_labels(&d, x, ".s"), ["1", "2", "3"], "{v}");
    assert_eq!(side_labels(&d, x, ".p"), ["1", "2", "3"], "{v}");
    assert_eq!(d.devices()[&x].value("pins").as_deref(), Some("4"), "pins = 4");
    assert_eq!(reps_on(&d, x, c.p100).len(), 3, "one pin pair per wire");
    let mut nets = Vec::new();
    for (i, label) in ["1", "2", "3"].iter().enumerate() {
        let (sp, pp) = (pin_json(&d, x, ".s", label), pin_json(&d, x, ".p", label));
        let on_s: Vec<&WireId> = d.wires().iter().filter(|(_, k)| k.ends.contains(&sp)).map(|(w, _)| w).collect();
        let on_p: Vec<&WireId> = d.wires().iter().filter(|(_, k)| k.ends.contains(&pp)).map(|(w, _)| w).collect();
        assert_eq!((on_s.len(), on_p.len()), (1, 1), "pin {label}: the wire is split onto both points");
        let n = net_json(&mut c.h, sp);
        assert!(n.is_some() && n == net_json(&mut c.h, pp), "pin {label}: one net through the mate");
        assert_eq!(wire_number(&mut c.h, sp), before_numbers[i], "pin {label}: socket side keeps the number");
        assert_eq!(wire_number(&mut c.h, pp), before_numbers[i], "pin {label}: plug side is the same net, no new number");
        nets.push(n);
    }
    nets.dedup();
    assert_eq!(nets.len(), 3, "three wires, three nets");
    let echo = c.h.s.log.iter().rev().take(4).cloned().collect::<Vec<_>>().join("\n");
    assert!(echo.contains("-X02") && echo.contains("3 wires"), "{echo}");
    c.h.check();
}

/// Socket pins across three wires on one page and plug pins across three wires on another pair up
/// 1–3 with 1–3; pins fill like terminal block levels (mate first).
#[test]
fn pins_fill_mate_first_across_pages() {
    let mut c = fixture_c(0x7044_0021);
    let v =
        c.h.run(
            "connector",
            json!({"halves": "socket", "family": "plain", "pins": 6, "layout": "pins", "line": [[90, 200], [130, 200]], "page": c.p100.hex()}),
        )
        .unwrap();
    let x = conn_of(&v);
    assert_eq!(side_labels(&c.h.doc(), x, ".s"), ["1", "2", "3"]);
    assert!(side_labels(&c.h.doc(), x, ".p").is_empty());
    c.h.activate(c.p102);
    drops(&mut c.h, &XS);
    step(
        &mut c.h,
        "connector",
        json!({"device": x.hex(), "halves": "plug", "layout": "pins", "line": [[90, 200], [130, 200]], "page": c.p102.hex()}),
    );
    let d = c.h.doc();
    assert_eq!(side_labels(&d, x, ".p"), ["1", "2", "3"], "plug pins take the socket's drawn pins first");
    for l in ["1", "2", "3"] {
        assert_eq!(net_json(&mut c.h, pin_json(&d, x, ".s", l)), net_json(&mut c.h, pin_json(&d, x, ".p", l)), "pin {l} mated across pages");
    }
    // A plug pin by `place` now takes the next free pin (4), a pin pair the next drawn on neither.
    c.h.activate(c.p101);
    let v = step(&mut c.h, "place", json!({"symbol": "pinp", "device": x.hex(), "at": [300, 100]}));
    let d = c.h.doc();
    assert_eq!(side_labels(&d, x, ".p"), ["1", "2", "3", "4"], "next free pin: {v}");
    step(&mut c.h, "place", json!({"symbol": "pinpair", "device": x.hex(), "at": [320, 100]}));
    let d = c.h.doc();
    assert_eq!(side_labels(&d, x, ".s"), ["1", "2", "3", "5"], "pin pair takes the lowest drawn on neither side");
    assert_eq!(side_labels(&d, x, ".p"), ["1", "2", "3", "4", "5"]);
    // A named pin through `place` (the prompt's `Pin <n>`).
    step(&mut c.h, "place", json!({"symbol": "pins", "device": x.hex(), "pin": "4", "at": [340, 100]}));
    assert!(side_labels(&c.h.doc(), x, ".s").contains(&"4".to_string()));
}

/// Single wire: `wire: id` places one pin pair on that wire.
#[test]
fn pins_on_one_wire() {
    let mut c = fixture_c(0x7044_0022);
    c.h.activate(c.p100);
    let v = step(
        &mut c.h,
        "connector",
        json!({"halves": "both", "family": "plain", "pins": 2, "layout": "pins", "wire": c.w[1].hex(), "page": c.p100.hex()}),
    );
    let x = conn_of(&v);
    let d = c.h.doc();
    assert_eq!(side_labels(&d, x, ".s"), ["1"]);
    assert_eq!(side_labels(&d, x, ".p"), ["1"]);
}

/// A pin placed by `place` lies along its wire whatever rotation is asked for, down the page or across it: both its
/// points are on the wire, and a half turn puts the other half first.
#[test]
fn a_placed_pin_lies_along_its_wire_at_every_rotation() {
    let mut c = fixture_c(0x7044_0024);
    c.h.activate(c.p100);
    for (i, across) in [false, true].into_iter().enumerate() {
        let mut first = Vec::new();
        for (j, rotation) in [0, 90, 180, 270].into_iter().enumerate() {
            let k = 200.0 + (i * 60 + j * 15) as f64;
            let line = if across { [(200.0, k - 160.0), (300.0, k - 160.0)] } else { [(k, 250.0), (k, 150.0)] };
            let at = if across { [250.0, k - 160.0] } else { [k, 200.0] };
            c.h.points_at(&line);
            c.h.run("wire", json!({"points": pts(&line)})).unwrap();
            let v = step(&mut c.h, "place", json!({"symbol": "pinpair", "at": at, "rotation": rotation}));
            let x = conn_of(&v);
            let d = c.h.doc();
            let [s, p] = [".s", ".p"].map(|side| shown_at(&d, c.p100, pin_json(&d, x, side, "1")).unwrap());
            let off = |q: Pt| if across { (q.y - at[1]).abs() } else { (q.x - at[0]).abs() };
            assert!(off(s) < 0.01 && off(p) < 0.01, "across {across}, {rotation}: {s:?} {p:?}");
            first.push(if across { s.x < p.x } else { s.y > p.y });
        }
        assert_eq!(first[0], first[1]);
        assert_eq!(first[2], first[3]);
        assert_ne!(first[0], first[2], "a half turn turns it end for end");
    }
}

/// A one-side pin on a wire: both parts of the wire land on its one point, so the circuit runs on through it (a half
/// is drawing, never a break) and the two parts are one net.
#[test]
fn one_side_pin_on_a_wire_lands_both_parts_on_its_point() {
    let mut c = fixture_c(0x7044_0023);
    c.h.activate(c.p100);
    let v =
        c.h.run("connector", json!({"halves": "socket", "family": "plain", "pins": 2, "layout": "pins", "wire": c.w[0].hex(), "page": c.p100.hex()}))
            .unwrap();
    let x = conn_of(&v);
    let d = c.h.doc();
    let sp = pin_json(&d, x, ".s", "1");
    let on: Vec<ecad_model::WireId> = d.wires().iter().filter(|(_, k)| k.ends.contains(&sp)).map(|(w, _)| *w).collect();
    assert_eq!(on.len(), 2, "a wire on each side of the pin");
    let conn = d.connectivity();
    assert_eq!(conn.net_of_conductor(on[0]), conn.net_of_conductor(on[1]), "one net through the pin");
}

// ------------------------------------------------------------------------------- refusals

/// The plug half again as a row on `-X02`, a socket pin 2 that is drawn, and a half joined to a
/// non-connector: each refused in its own words; head unchanged.
#[test]
fn refusals_name_a_way_forward() {
    let mut c = fixture_c(0x7044_0030);
    let (x2, _) = with_x02(&mut c);
    let t2 = tag(&c.h.doc(), x2);
    let has_plug = format!("{t2} already has a plug half");
    c.h.activate(c.p101);
    refused(
        &mut c.h,
        "connector",
        json!({"device": x2.hex(), "halves": "plug", "layout": "row", "at": [100, 100], "page": c.p101.hex()}),
        &[has_plug.as_str(), "Enter for a new connector."],
    );
    refused(&mut c.h, "place", json!({"symbol": "plug4", "device": x2.hex(), "at": [100, 100]}), &[has_plug.as_str()]);
    refused(
        &mut c.h,
        "place",
        json!({"symbol": "pins", "device": x2.hex(), "pin": "2", "at": [150, 100]}),
        &[format!("{t2}.S:2 is drawn on").as_str(), "Pick another pin, or Enter for the next free one."],
    );
    let k: DeviceId = id(&c.h.run("place", json!({"symbol": "coil", "at": [300, 200]})).unwrap(), "device");
    let kt = tag(&c.h.doc(), k);
    for sym in ["socket4", "pinpair", "pins"] {
        refused(
            &mut c.h,
            "place",
            json!({"symbol": sym, "device": k.hex(), "at": [200, 100]}),
            &[format!("{kt} is not a connector.").as_str(), "Pick a connector, or Enter for a new one."],
        );
    }
    refused(&mut c.h, "connector", json!({"device": k.hex(), "halves": "socket", "layout": "row", "at": [200, 100]}), &["is not a connector"]);
    c.h.check();
}

/// Argument refusals: a type that is not on the list, a name list of the wrong count, a bad
/// name, letters past 26, more than 64 pins, no `at`/`line`/`wire`.
#[test]
fn argument_refusals() {
    let mut c = fixture_c(0x7044_0031);
    let at = json!([100, 100]);
    refused(&mut c.h, "connector", json!({"family": "round", "pins": 10, "layout": "row", "at": at}), &["No connector type", "custom:"]);
    refused(&mut c.h, "connector", json!({"pins": 4, "names": ["L", "N", "PE"], "layout": "row", "at": at}), &["Give 4 pin names; got 3."]);
    refused(&mut c.h, "connector", json!({"pins": 2, "names": ["P E", "N"], "layout": "row", "at": at}), &["cannot contain spaces", "\"P E\""]);
    for bad in ["A,B", "A:B", "TOOLONGNM", ""] {
        survives(&mut c.h, "connector", json!({"pins": 2, "names": [bad, "Z"], "layout": "pins", "line": [[90, 200], [130, 200]]}));
        assert!(c.h.doc().connection_points().values().all(|t| t.label.as_deref() != Some(bad)), "{bad:?} is not a pin name");
    }
    refused(&mut c.h, "connector", json!({"pins": 2, "names": ["A", "A"], "layout": "row", "at": at}), &[]);
    refused(&mut c.h, "connector", json!({"pins": 27, "names": "letters", "layout": "pins", "line": [[90, 200], [130, 200]]}), &[]);
    refused(&mut c.h, "connector", json!({"pins": 65, "layout": "pins", "line": [[90, 200], [130, 200]]}), &[]);
    refused(
        &mut c.h,
        "connector",
        json!({"family": "plain", "pins": 4, "layout": "row"}),
        &["connector needs at for a row, or line or wire for pins."],
    );
    refused(
        &mut c.h,
        "connector",
        json!({"family": "plain", "pins": 4, "layout": "pins"}),
        &["connector needs at for a row, or line or wire for pins."],
    );
}

/// Past the names of a list, a pin is refused with the way out; with numbers it is a new pin and a
/// `connector-over` row.
#[test]
fn pin_past_the_names_is_refused() {
    let mut c = fixture_c(0x7044_0032);
    let x =
        conn_of(&c.h.run("connector", json!({"halves": "socket", "pins": 3, "names": ["L", "N", "PE"], "layout": "row", "at": [100, 100]})).unwrap());
    assert_eq!(side_labels(&c.h.doc(), x, ".s").len(), 3);
    refused(
        &mut c.h,
        "place",
        json!({"symbol": "pins", "device": x.hex(), "at": [200, 100]}),
        &["-X01 has 3 named pins (L, N, PE), all drawn on the socket half.", "Add a name with pinlabel, or set pins."],
    );
}

// ------------------------------------------------------------------------------- family and size

/// A whole half of another family or size is placed (not refused) and gives
/// a `connector-family` / `connector-size` warning with a go-to.
#[test]
fn family_or_size_mismatch_is_a_warning_not_a_refusal() {
    let mut c = fixture_c(0x7044_0040);
    // -X02's pin pairs deleted, then a plain plug6 on it.
    let (x2, _) = with_x02(&mut c);
    let d = c.h.doc();
    let handles: Vec<String> = reps_on(&d, x2, c.p100).iter().map(|r| c.h.handle_of(c.p100, d.representations()[r].items[0]).hex()).collect();
    c.h.activate(c.p100);
    c.h.run("erase", json!({"handles": handles})).unwrap();
    if c.h.doc().devices().contains_key(&x2) {
        c.h.activate(c.p101);
        step(&mut c.h, "place", json!({"symbol": "plug6", "device": x2.hex(), "at": [100, 100]}));
        let rows: Vec<Value> = ["connector-family", "connector-size"].iter().flat_map(|k| checks_of(&mut c.h, k)).collect();
        assert!(!rows.is_empty() || !c.h.doc().devices()[&x2].properties.contains_key("pins"), "an M12 4-pin connector with a plain plug6: {rows:?}");
    }
    // Family: a D-sub socket with an M12 plug.
    let x3 = conn_of(
        &c.h.run("connector", json!({"halves": "socket", "family": "dsub", "pins": 9, "layout": "row", "at": [60, 200], "page": c.p101.hex()}))
            .unwrap(),
    );
    step(&mut c.h, "place", json!({"symbol": "m12p4", "device": x3.hex(), "at": [200, 200]}));
    let rows = checks_of(&mut c.h, "connector-family");
    let t3 = tag(&c.h.doc(), x3);
    let row = rows.iter().find(|r| row_words(r).contains(&format!("{t3}'s halves differ"))).unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(s(&row["severity"]).to_lowercase(), "warning", "{row}");
    assert!(s(&row["text"]).contains("D-sub socket") && s(&row["text"]).contains("M12 plug"), "{row}");
    rows_have(&mut c.h, "connector-family", false);
    // Size: a plain socket4 with a plain plug6.
    let x4 = conn_of(
        &c.h.run("connector", json!({"halves": "socket", "family": "plain", "pins": 4, "layout": "row", "at": [60, 100], "page": c.p102.hex()}))
            .unwrap(),
    );
    c.h.activate(c.p102);
    step(&mut c.h, "place", json!({"symbol": "plug6", "device": x4.hex(), "at": [200, 100]}));
    let t4 = tag(&c.h.doc(), x4);
    let rows = checks_of(&mut c.h, "connector-size");
    let row = rows.iter().find(|r| row_words(r).contains(&format!("{t4}.S has 4 pins, {t4}.P has 6"))).unwrap_or_else(|| panic!("{rows:?}"));
    assert_eq!(s(&row["severity"]).to_lowercase(), "warning", "{row}");
    rows_have(&mut c.h, "connector-size", false);
    // Pins 5 and 6 of the plug have no mate: one count row (both halves have pins).
    let lone = checks_of(&mut c.h, "connector-lone-pin");
    assert!(lone.iter().any(|r| row_words(r).contains(&format!("{t4}: 2 pins have no mate (P:5, P:6)"))), "{lone:?}");
    rows_have(&mut c.h, "connector-lone-pin", true);
}

/// `connector-over` and `connector-lone-pin`: a plug pin past `pins` (numbers) is a new pin with
/// a Note row and its fix (`Set pins_json to 5`); a lone half raises nothing.
#[test]
fn over_and_lone_pin_rows_and_quiet_lone_halves() {
    let mut c = fixture_c(0x7044_0041);
    let x = with_x01(&mut c);
    let lone_half = conn_of(&c.h.run("connector", json!({"halves": "socket", "pins": 4, "layout": "row", "at": [250, 100]})).unwrap());
    for k in ["connector-pin-twice", "connector-family", "connector-size", "connector-lone-pin", "connector-over"] {
        assert!(checks_of(&mut c.h, k).is_empty(), "{k}: a mated pair and a lone half raise nothing");
    }
    let _ = lone_half;
    step(&mut c.h, "place", json!({"symbol": "pinp", "device": x.hex(), "at": [300, 200]}));
    assert_eq!(side_labels(&c.h.doc(), x, ".p"), ["1", "2", "3", "4", "5"], "numbers: a new pin 5");
    let over = checks_of(&mut c.h, "connector-over");
    assert!(over.iter().any(|r| row_words(r).contains("-X01 has pin 5 beyond its 4 pins") && s(&r["severity"]).to_lowercase() == "note"), "{over:?}");
    rows_have(&mut c.h, "connector-over", true);
    let lone = checks_of(&mut c.h, "connector-lone-pin");
    assert!(lone.iter().any(|r| row_words(r).contains("-X01: 1 pin") && row_words(r).contains("P:5")), "{lone:?}");
    // The fix: `setprop pins_json 5` clears connector-over.
    step(&mut c.h, "setprop", json!({"device": x.hex(), "key": "pins", "value": "5"}));
    assert!(checks_of(&mut c.h, "connector-over").is_empty());
}

/// `connector-pin_json-twice` on a hand-made file: S:4 relabelled `3` by raw ops gives an Error
/// row with the go-to and the fix **Move to next free**; nothing panics.
#[test]
fn pin_twice_in_a_hand_made_file() {
    let mut c = fixture_c(0x7044_0042);
    let x = with_x01(&mut c);
    let d = c.h.doc();
    let t = pin_json(&d, x, ".s", "4");
    let before = d.connection_points()[&t].clone();
    let mut after = before.clone();
    after.label = Some("3".parse().unwrap());
    c.h.cfg(|p| {
        p.ledger.commit(
            Author::User,
            "hand-made",
            vec![Op::RemoveConnectionPoint { id: t, connection_point: before }, Op::AddConnectionPoint { id: t, connection_point: after }],
        )
    })
    .unwrap();
    let (mut h, _) = reload(c.h, "twice", 0x7044_0043);
    let rows = h.run("checks", json!({"kinds": ["connector-pin-twice"]})).unwrap()["checks"].as_array().cloned().unwrap_or_default();
    assert!(rows.iter().any(|r| row_words(r).contains("-X01.S:3 is drawn twice") && s(&r["severity"]).to_lowercase() == "error"), "{rows:?}");
    rows_have(&mut h, "connector-pin-twice", true);
    read_everything(&mut h);
}

// ------------------------------------------------------------------------------- pin names

/// Hover, the wire list and the terminal plan's targets name a pin `-X01.S:3`; a typed
/// half tag finds the connector; `-X01:3` is never a name of a pin on both halves.
#[test]
fn pin_names_in_hover_wire_list_and_targets() {
    let mut c = fixture_c(0x7044_0050);
    let x = with_x01(&mut c);
    let d = c.h.doc();
    let (s3, p3) = (pin_json(&d, x, ".s", "3"), pin_json(&d, x, ".p", "3"));
    let ws = wire_out(&mut c.h, c.p101, x, s3);
    wire_out(&mut c.h, c.p101, x, p3);
    assert_eq!(name(&mut c.h, s3), "-X01.S:3");
    assert_eq!(name(&mut c.h, p3), "-X01.P:3");
    // Hover over the pin (interact::hover_connection_point) names it.
    let at = shown_at(&c.h.doc(), c.p101, s3).unwrap();
    let uid = c.h.p(|p| p.pages[&c.p101].uid).unwrap();
    let hover = c.h.p(|p| ecad_engine::pointer::hover::hover_connection_point(p, uid, ecad_canvas::geom::Vec2::new(at.x, at.y), 1.0));
    let (ht, lines) = hover.expect("a pin under the cursor");
    assert_eq!(ht, s3);
    let mut bad: Vec<String> = Vec::new();
    if !lines.iter().any(|l| l.contains("-X01.S:3")) {
        bad.push(format!("hover: {lines:?}"));
    }
    // Wire list From/To.
    let rows = wirelist(&mut c.h);
    let text: String = rows.iter().map(Value::to_string).collect();
    if !(text.contains("-X01.S:3") && text.contains("-X01.P:3")) {
        bad.push(format!("wire list: {rows:?}"));
    }
    // A terminal strip on the socket wire: its plan's target names the half pin.
    let d = c.h.doc();
    assert!(d.wires()[&ws].ends.contains(&s3));
    let at = shown_at(&d, c.p101, s3).unwrap();
    c.h.activate(c.p101);
    let v = c.h.run("terminalblocks", json!({"strip": null, "from": [at.x - 5.0, at.y + 10.0], "to": [at.x + 5.0, at.y + 10.0]})).unwrap();
    let strip: DeviceId = id(&v, "strip");
    let plan = c.h.run("stripplan", json!({"strip": strip.hex(), "limit": 5000})).unwrap();
    if !plan.to_string().contains("-X01.S:3") {
        bad.push(format!("strip targets name the half pin: {plan}"));
    }
    // Devices: typing the half tag finds the connector.
    for typed in ["-X01.S", "-X01.P", "-X01"] {
        let v = c.h.run("devices", json!({"tag": typed})).unwrap();
        let hits: Vec<String> = v["devices"].as_array().cloned().unwrap_or_default().iter().map(|r| s(&r["device"])).collect();
        if !hits.contains(&x.hex()) {
            bad.push(format!("devices {typed}: {v}"));
        }
    }
    // Every shown name of a connector pin carries its side.
    for t in pins_json(&c.h.doc(), x).values() {
        let n = name(&mut c.h, *t);
        assert!(n.starts_with("-X01.S:") || n.starts_with("-X01.P:"), "{n}");
    }
    assert!(
        bad.is_empty(),
        "{}",
        bad.join(
            "
"
        )
    );
}

/// Typed half tags: `place {tag: "-X01.P"}` adds a plug half to `-X01`; a device cannot take a
/// half tag of a connector (`-X01.S is the socket half of -X01. Pick another tag.`).
#[test]
fn typed_half_tags_and_the_tag_guard() {
    let mut c = fixture_c(0x7044_0051);
    let x = conn_of(&c.h.run("connector", json!({"halves": "socket", "pins": 4, "layout": "row", "at": [100, 100]})).unwrap());
    let k: DeviceId = id(&c.h.run("place", json!({"symbol": "coil", "at": [300, 200]})).unwrap(), "device");
    refused(
        &mut c.h,
        "setprop",
        json!({"device": k.hex(), "key": "tag", "value": "-X01.S"}),
        &["-X01.S is the socket half of -X01. Pick another tag."],
    );
    let v = step(&mut c.h, "place", json!({"symbol": "plug4", "tag": "-X01.P", "at": [100, 60]}));
    assert_eq!(id::<DeviceId>(&v, "device"), x, "typed half tag joins the connector: {v}");
    assert_eq!(side_labels(&c.h.doc(), x, ".p").len(), 4);
}

/// A connector pin is never read as a strip level: its shown label is the pin
/// name, never a derived level label; no strip plan lists it; no level check names it; renumber
/// of terminals leaves it alone.
#[test]
fn a_connector_pin_never_shows_a_strip_level_label() {
    let mut c = fixture_c(0x7044_0052);
    let x1 = with_x01(&mut c);
    let (x2, _) = with_x02(&mut c);
    let x5 = conn_of(
        &c.h.run(
            "connector",
            json!({"halves": "both", "pins": 3, "names": ["L", "N", "PE"], "layout": "row", "at": [250, 100], "page": c.p101.hex()}),
        )
        .unwrap(),
    );
    let d = c.h.doc();
    for x in [x1, x2, x5] {
        let tg = tag(&d, x);
        for ((k, l), t) in pins_json(&d, x) {
            let side = if k == ".s" { "S" } else { "P" };
            let want = format!("{tg}.{side}:{l}");
            assert_eq!(
                ecad_electrical::terminal_strips::terminal_blocks::shown_label(&d, t).as_deref(),
                Some(want.as_str()),
                "shown_label of {want}"
            );
            assert_eq!(ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&d, t), want);
        }
        assert!(ecad_electrical::terminal_strips::strip_of(&d, x).is_none(), "{tg} is not a strip");
    }
    let plan = c.h.run("stripplan", json!({"limit": 5000})).unwrap();
    let strips = plan["strips"].as_array().cloned().unwrap_or_default();
    assert!(strips.is_empty(), "no strip plan for connectors: {plan}");
    for k in ["level-missing", "level-twice", "level-one-clamp", "position-mixed", "terminal-block-twice", "too-many-terminal-blocks"] {
        let rows = checks_of(&mut c.h, k);
        assert!(rows.is_empty(), "{k} on a connector: {rows:?}");
    }
    let before = c.h.doc();
    let pv = c.h.run("renumber", json!({"kind": "terminal_blocks", "preview": true})).unwrap();
    assert!(!pv.to_string().contains(&x1.hex()), "renumber terminals leaves connectors alone: {pv}");
    assert_eq!(model_parts(&c.h.doc()), model_parts(&before), "a preview writes nothing");
    // The page texts show pin labels and half tags, never `3.1`-style level labels.
    let texts = c.h.run("pagetexts", json!({"page": c.p101.hex()})).unwrap().to_string();
    assert!(texts.contains("-X01.S") && texts.contains("-X01.P"), "half tags on the page: {texts}");
    for bad in ["1.1", "3.2", "PE.1", "1.L"] {
        assert!(!texts.contains(&format!("\"{bad}\"")), "a level label {bad} on the page: {texts}");
    }
}

// ------------------------------------------------------------------------------- side names

/// Project side names `F`/`M` show `-X01.F`/`-X01.M` everywhere at once (names,
/// BOM, wire list, page texts); a connector-level side name beats the project's; the separator;
/// reset gives the built-in back; a side name equal to the other's resolves to the next level.
#[test]
fn side_names_and_separator_from_the_registry() {
    let mut c = fixture_c(0x7044_0060);
    let x1 = with_x01(&mut c);
    let (x2, _) = with_x02(&mut c);
    bought(&mut c.h, x1);
    bought(&mut c.h, x2);
    let d = c.h.doc();
    let (s3, p3) = (pin_json(&d, x1, ".s", "3"), pin_json(&d, x1, ".p", "3"));
    wire_out(&mut c.h, c.p101, x1, s3);
    wire_out(&mut c.h, c.p101, x1, p3);
    step(&mut c.h, "setdefault", json!({"key": "connector.side.socket", "level": "project", "value": "F"}));
    step(&mut c.h, "setdefault", json!({"key": "connector.side.plug", "level": "project", "value": "M"}));
    assert_eq!(name(&mut c.h, s3), "-X01.F:3");
    assert_eq!(name(&mut c.h, p3), "-X01.M:3");
    let d = c.h.doc();
    assert_eq!(name(&mut c.h, pin_json(&d, x2, ".s", "1")), "-X02.F:1", "every connector that inherits");
    assert_eq!(bom_rows(&mut c.h, "-X01.F").len(), 1);
    assert_eq!(bom_rows(&mut c.h, "-X01.M").len(), 1);
    assert!(bom_rows(&mut c.h, "-X01.S").is_empty());
    let wl: String = wirelist(&mut c.h).iter().map(Value::to_string).collect();
    assert!(wl.contains("-X01.F:3") && wl.contains("-X01.M:3") && !wl.contains("-X01.S:3"), "{wl}");
    let texts = c.h.run("pagetexts", json!({"page": c.p101.hex()})).unwrap().to_string();
    assert!(texts.contains("-X01.F") && !texts.contains("-X01.S"), "{texts}");
    // A connector's own side name.
    step(&mut c.h, "setdefault", json!({"key": "connector.side.socket", "level": "object", "device": x2.hex(), "value": "B"}));
    let d = c.h.doc();
    assert_eq!(name(&mut c.h, pin_json(&d, x2, ".s", "1")), "-X02.B:1");
    assert_eq!(name(&mut c.h, s3), "-X01.F:3", "the other connector keeps the project's");
    // The separator.
    step(&mut c.h, "setdefault", json!({"key": "connector.half.separator", "level": "project", "value": "-"}));
    assert_eq!(name(&mut c.h, s3), "-X01-F:3");
    // A plug name equal to the socket's does not parse: refused, or resolved to the next level.
    let head = c.h.head();
    let _ = c.h.run("setdefault", json!({"key": "connector.side.plug", "level": "project", "value": "F"}));
    assert_ne!(
        name(&mut c.h, s3).rsplit_once(':').map(|x| x.0.to_string()),
        name(&mut c.h, p3).rsplit_once(':').map(|x| x.0.to_string()),
        "halves stay apart"
    );
    if c.h.head() > head {
        c.h.cmdline("u");
    }
    // Reset to the built-in.
    for k in ["connector.side.socket", "connector.side.plug", "connector.half.separator"] {
        c.h.run("setdefault", json!({"key": k, "level": "project", "reset": true})).unwrap();
    }
    assert_eq!(name(&mut c.h, s3), "-X01.S:3");
    same_as_built(&mut c.h);
    // Bad values never panic and resolve to something usable.
    for (k, v) in [
        ("connector.half.separator", "abc"),
        ("connector.half.separator", ":"),
        ("connector.side.socket", "TOOLONG"),
        ("connector.side.socket", "S P"),
        ("connector.side.plug", ""),
    ] {
        survives(&mut c.h, "setdefault", json!({"key": k, "level": "project", "value": v}));
        let n = name(&mut c.h, s3);
        assert!(n.starts_with("-X01") && n.ends_with(":3"), "{k}={v:?}: {n}");
    }
}

/// The registry lists the `connector` area's keys; the description defaults reach the BOM
/// rows that have no own description; the builder's first answers come from the registry.
#[test]
fn registry_area_and_description_defaults() {
    let mut c = fixture_c(0x7044_0061);
    let v = c.h.run("defaults", json!({})).unwrap();
    let keys: Vec<String> = v["defaults"].as_array().map(|a| a.iter().map(|r| s(&r["key"])).collect()).unwrap_or_default();
    for k in [
        "connector.half.separator",
        "connector.side.socket",
        "connector.side.plug",
        "connector.plain.socket.description",
        "connector.dsub.plug.description",
        "connector.m12.socket.description",
        "connector.pin.descriptions",
        "connector.builder.halves",
        "connector.builder.family",
        "connector.builder.pins",
        "connector.builder.names",
        "connector.builder.layout",
        "symbol.pinpair.prefix",
    ] {
        assert!(keys.iter().any(|x| x == k), "registry lists {k}: {keys:?}");
    }
    let x = with_x01(&mut c);
    bought(&mut c.h, x);
    let rows = bom_rows(&mut c.h, "-X01.S");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(s(&rows[0]["description"]), "Socket, 4-pin");
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.P")[0]["description"]), "Plug, 4-pin");
    step(&mut c.h, "setdefault", json!({"key": "connector.plain.socket.description", "level": "project", "value": "Buchse {n}-polig"}));
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.S")[0]["description"]), "Buchse 4-polig");
    step(&mut c.h, "setprop", json!({"device": x.hex(), "key": "half.s.description", "value": "Own socket"}));
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.S")[0]["description"]), "Own socket", "own description beats the registry");
    // The builder's answers: a project default of 6 pins, plug only.
    step(&mut c.h, "setdefault", json!({"key": "connector.builder.pins", "level": "project", "value": 6}));
    step(&mut c.h, "setdefault", json!({"key": "connector.builder.halves", "level": "project", "value": "plug"}));
    let y = conn_of(&c.h.run("connector", json!({"family": "plain", "layout": "row", "at": [250, 100]})).unwrap());
    let d = c.h.doc();
    assert_eq!(side_labels(&d, y, ".p").len(), 6, "registry pins and halves");
    assert!(side_labels(&d, y, ".s").is_empty());
    let d = c.h.doc();
    assert_eq!(d.devices()[&y].get("description"), None, "a new connector stores no description");
}

// ------------------------------------------------------------------------------- BOM

/// One BOM row per drawn half with that half's description, manufacturer, part and location;
/// a lone half one row, and its mate one once it has a part; a bulkhead one row; a part of the connector's own is one row more.
#[test]
fn bom_one_row_per_drawn_half() {
    let mut c = fixture_c(0x7044_0070);
    let x1 = with_x01(&mut c);
    // The +FIELD box on page 101 only proposes; the connector stores its location.
    step(&mut c.h, "setlocation", json!({"device": x1.hex(), "value": "+FIELD"}));
    let (x2, _) = with_x02(&mut c);
    step(&mut c.h, "setprop", json!({"device": x1.hex(), "key": "half.s.manufacturer_part_no", "value": "SKT-4"}));
    step(&mut c.h, "setprop", json!({"device": x1.hex(), "key": "half.s.manufacturer", "value": "Acme"}));
    let sr = bom_rows(&mut c.h, "-X01.S");
    let pr = bom_rows(&mut c.h, "-X01.P");
    assert_eq!((sr.len(), pr.len()), (1, 0), "a half with no part has no row: {sr:?} {pr:?}");
    assert_eq!(
        (s(&sr[0]["manufacturer_part_no"]), s(&sr[0]["manufacturer"]), s(&sr[0]["location"])),
        ("SKT-4".into(), "Acme".into(), "+FIELD".into())
    );
    assert_eq!(qty(&sr[0]["qty"]), 1);
    assert!(checks_of(&mut c.h, "no-part").iter().any(|r| r.to_string().contains("-X01")), "Checks names it instead");
    step(&mut c.h, "setprop", json!({"device": x1.hex(), "key": "half.p.manufacturer_part_no", "value": "PLG-4"}));
    assert_eq!(bom_rows(&mut c.h, "-X01.P").len(), 1, "with a part, the plug half has its row");
    bought(&mut c.h, x2);
    assert!(bom_rows(&mut c.h, "-X01").is_empty(), "no whole-device row for a connector with no part of its own");
    step(&mut c.h, "partset", json!({"device": x1.hex(), "manufacturer": "Maker", "manufacturer_part_no": "WHOLE"}));
    let whole = bom_rows(&mut c.h, "-X01");
    assert_eq!(whole.iter().map(|r| s(&r["manufacturer_part_no"])).collect::<Vec<_>>(), ["WHOLE"], "its own part is a row of its own");
    assert_eq!((bom_rows(&mut c.h, "-X01.S").len(), bom_rows(&mut c.h, "-X01.P").len()), (1, 1), "and its halves keep theirs");
    assert_eq!(bom_rows(&mut c.h, "-X02.S").len(), 1);
    assert_eq!(bom_rows(&mut c.h, "-X02.P").len(), 1);
    assert_eq!(s(&bom_rows(&mut c.h, "-X02.S")[0]["description"]), "M12 socket, 4-pin", "a half drawn pin by pin is of the type chosen");
    // A lone half: one row.
    let lone = conn_of(
        &c.h.run("connector", json!({"halves": "plug", "family": "dsub", "pins": 15, "layout": "row", "at": [100, 100], "page": c.p102.hex()}))
            .unwrap(),
    );
    let lt = tag(&c.h.doc(), lone);
    step(&mut c.h, "setprop", json!({"device": lone.hex(), "key": "half.p.manufacturer_part_no", "value": "PN-P"}));
    step(&mut c.h, "setlocation", json!({"device": lone.hex(), "value": "+CP1"}));
    assert_eq!(bom_rows(&mut c.h, &format!("{lt}.P")).len(), 1);
    assert!(bom_rows(&mut c.h, &format!("{lt}.S")).is_empty());
    assert_eq!(s(&bom_rows(&mut c.h, &format!("{lt}.P"))[0]["location"]), "+CP1");
    assert_eq!(s(&bom_rows(&mut c.h, &format!("{lt}.P"))[0]["description"]), "D-sub plug, 15-way");
    // Its mate is on no page: listed all the same once a part is typed for it.
    bought(&mut c.h, lone);
    assert_eq!((bom_rows(&mut c.h, &format!("{lt}.P")).len(), bom_rows(&mut c.h, &format!("{lt}.S")).len()), (1, 1));
    // A bulkhead: one row, its own tag.
    let b = conn_of(&c.h.run("connector", json!({"family": "rj45", "at": [250, 100], "page": c.p102.hex()})).unwrap());
    let bt = tag(&c.h.doc(), b);
    c.h.run("partset", json!({"device": b.hex(), "manufacturer_part_no": "RJ45-BH"})).unwrap();
    assert_eq!(bom_rows(&mut c.h, &bt).len(), 1, "bulkhead one row");
    assert!(bom_rows(&mut c.h, &format!("{bt}.S")).is_empty());
    same_as_built(&mut c.h);
}

/// With nothing typed, both halves have no location, though the boxes around them propose
/// `+FIELD` (socket) and `+CP1` (plug); `location` on the connector reaches both halves;
/// `half.p.location` (the override `location.plug`) beats it for the plug.
#[test]
fn a_half_location_is_its_override_else_the_connector() {
    let mut c = fixture_c(0x7044_0071);
    let x = conn_of(&c.h.run("connector", json!({"halves": "socket", "pins": 4, "layout": "row", "at": [100, 100], "page": c.p101.hex()})).unwrap());
    c.h.activate(c.p102);
    c.h.run("connector", json!({"device": x.hex(), "halves": "plug", "layout": "row", "at": [100, 100], "page": c.p102.hex()})).unwrap();
    bought(&mut c.h, x);
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.S")[0]["location"]), "", "nothing typed: no location");
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.P")[0]["location"]), "");
    let d = c.h.doc();
    let proposed = |side: ecad_electrical::symbols::Side| {
        let r = ecad_electrical::symbols::reps::goto(&d, x, Some(side)).unwrap();
        ecad_electrical::locations::rep_context(&d, &d.representations()[&r], &mut ecad_electrical::locations::BoxCache::default()).value
    };
    assert_eq!(proposed(ecad_electrical::symbols::Side::Socket).as_deref(), Some("+FIELD"), "the box on 101 proposes");
    assert_eq!(proposed(ecad_electrical::symbols::Side::Plug).as_deref(), Some("+CP1"), "the box on 102 proposes");
    step(&mut c.h, "setprop", json!({"device": x.hex(), "key": "location", "value": "+JB1"}));
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.S")[0]["location"]), "+JB1");
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.P")[0]["location"]), "+JB1");
    step(&mut c.h, "setprop", json!({"device": x.hex(), "key": "half.p.location", "value": "+CP2"}));
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.P")[0]["location"]), "+CP2");
    assert_eq!(s(&bom_rows(&mut c.h, "-X01.S")[0]["location"]), "+JB1");
    // Grouped by part: the half rows group like device rows.
    let part = c.h.run("bom", json!({"group": "part"})).unwrap();
    assert!(part.to_string().contains("-X01.S") && part.to_string().contains("-X01.P"), "{part}");
}

// ------------------------------------------------------------------------------- references

/// Socket on 101, plug on 102: each half's reference names the other's page (`/102.…`,
/// `/101.…`); Go to Reference jumps to the other half; hover says which half it mates with; a pin
/// pair's mate on its own page shows nothing extra; a lone half has none.
#[test]
fn cross_references_between_the_halves() {
    let mut c = fixture_c(0x7044_0080);
    let x = conn_of(&c.h.run("connector", json!({"halves": "socket", "pins": 4, "layout": "row", "at": [100, 100], "page": c.p101.hex()})).unwrap());
    c.h.activate(c.p102);
    c.h.run("connector", json!({"device": x.hex(), "halves": "plug", "layout": "row", "at": [100, 100], "page": c.p102.hex()})).unwrap();
    let d = c.h.doc();
    let (n101, n102) = (page_no(&d, c.p101), page_no(&d, c.p102));
    let srep = reps_on(&d, x, c.p101)[0];
    let prep = reps_on(&d, x, c.p102)[0];
    let v = c.h.run("references", json!({"device": x.hex()})).unwrap();
    let references = v["references"].as_array().cloned().unwrap_or_default();
    let from_s = references.iter().find(|r| s(&r["source"]) == srep.hex()).unwrap_or_else(|| panic!("socket half reference: {v}"));
    assert_eq!(s(&from_s["target_page"]), n102, "{from_s}");
    // The project's reference style, as it writes it.
    let want = ecad_electrical::references::devices::places::Places::new(&d)
        .text(c.p102, ecad_electrical::references::devices::classify::anchor(&d, &d.representations()[&prep]));
    assert_eq!(s(&from_s["text"]), want, "025's style: {from_s}");
    let from_p = references.iter().find(|r| s(&r["source"]) == prep.hex()).unwrap_or_else(|| panic!("plug half reference: {v}"));
    assert_eq!(s(&from_p["target_page"]), n101, "{from_p}");
    // Go to Reference reaches the other half.
    let g = c.h.run("refgoto", json!({"source": srep.hex()})).unwrap();
    assert_eq!(s(&g["page"]), c.p102.hex(), "{g}");
    assert_eq!(s(&g["target"]), prep.hex(), "{g}");
    // Hover.
    let d = c.h.doc();
    let lines = ecad_engine::devices::draw::hover_lines(&d, x, srep).join("\n");
    assert!(lines.contains("-X01.S") && lines.contains("mates with -X01.P") && lines.contains(&n102), "{lines}");
    // The reference updates when the plug moves page (undo-based: delete it, place it on 100).
    let pitem = d.representations()[&prep].items[0];
    let hnd = c.h.handle_of(c.p102, pitem);
    c.h.run("erase", json!({"handles": [hnd.hex()]})).unwrap();
    // Lone socket now: no references, hover says it has no plug half.
    let v = c.h.run("references", json!({"device": x.hex()})).unwrap();
    assert!(v["references"].as_array().is_none_or(Vec::is_empty), "a lone half has no references: {v}");
    let d = c.h.doc();
    let lines = ecad_engine::devices::draw::hover_lines(&d, x, srep).join("\n");
    assert!(lines.contains("-X01.S has no plug half."), "{lines}");
    c.h.activate(c.p100);
    c.h.run("connector", json!({"device": x.hex(), "halves": "plug", "layout": "row", "at": [250, 100], "page": c.p100.hex()})).unwrap();
    let n100 = page_no(&c.h.doc(), c.p100);
    let v = c.h.run("references", json!({"device": x.hex()})).unwrap();
    let references = v["references"].as_array().cloned().unwrap_or_default();
    assert!(references.iter().any(|r| s(&r["source"]) == srep.hex() && s(&r["target_page"]) == n100), "{v}");
    // The kept index equals a rebuild (verify mode does this on every commit too).
    let (kept, built) = c.h.cfg(|p| (p.reference().clone(), ecad_electrical::references::devices::index::RefIndex::build(p.ledger.document())));
    assert!(kept == built, "kept reference index differs from a rebuild");
}

/// Pin pairs on one page show nothing extra; a pin whose mate is only on another page
/// shows that page.
#[test]
fn pin_references() {
    let mut c = fixture_c(0x7044_0081);
    let (x2, _) = with_x02(&mut c);
    let d = c.h.doc();
    let v = c.h.run("references", json!({"device": x2.hex()})).unwrap();
    let references = v["references"].as_array().cloned().unwrap_or_default();
    assert!(references.iter().all(|r| r["source_page"] != r["target_page"] || r["source"] == r["target"]), "nothing extra on one page: {v}");
    assert!(references.iter().all(|r| s(&r["target_page"]) != page_no(&d, c.p100)), "pin pairs on one page: {v}");
    // Socket pins on 100 (pin form), plug pins on 102: each pin shows its mate's page.
    let x = conn_of(
        &c.h.run("connector", json!({"halves": "socket", "pins": 3, "layout": "pins", "line": [[90, 220], [130, 220]], "page": c.p100.hex()}))
            .unwrap(),
    );
    c.h.activate(c.p102);
    drops(&mut c.h, &XS);
    c.h.run("connector", json!({"device": x.hex(), "halves": "plug", "layout": "pins", "line": [[90, 200], [130, 200]], "page": c.p102.hex()}))
        .unwrap();
    let d = c.h.doc();
    let n102 = page_no(&d, c.p102);
    let v = c.h.run("references", json!({"device": x.hex()})).unwrap();
    let references = v["references"].as_array().cloned().unwrap_or_default();
    for rep in reps_on(&d, x, c.p100) {
        assert!(
            references.iter().any(|r| s(&r["source"]) == rep.hex() && s(&r["target_page"]) == n102),
            "socket pin {rep:?} shows its mate on {n102}: {v}"
        );
    }
}

// ------------------------------------------------------------------------------- pin labels

/// `pinlabel` renames pin 3 on both halves in one transaction; IDs, keys, nets and wires
/// unchanged; `u` restores `3`; duplicates and bad names refused with the way out.
#[test]
fn pinlabel_renames_on_both_halves() {
    let mut c = fixture_c(0x7044_0090);
    let x = with_x01(&mut c);
    let d = c.h.doc();
    let (s3, p3, s4) = (pin_json(&d, x, ".s", "3"), pin_json(&d, x, ".p", "3"), pin_json(&d, x, ".s", "4"));
    let w1 = wire_out(&mut c.h, c.p101, x, s3);
    let w2 = wire_out(&mut c.h, c.p101, x, p3);
    let number = wire_number(&mut c.h, s3);
    let conductors = c.h.doc().wires().clone();
    let v = step(&mut c.h, "pinlabel", json!({"device": x.hex(), "pin": "3", "to": "PE"}));
    let d = c.h.doc();
    assert_eq!(
        (d.connection_points()[&s3].label.as_deref(), d.connection_points()[&s3].key.as_ref().map(ToString::to_string).as_deref()),
        (Some("PE"), Some(".s")),
        "{v}"
    );
    assert_eq!(
        (d.connection_points()[&p3].label.as_deref(), d.connection_points()[&p3].key.as_ref().map(ToString::to_string).as_deref()),
        (Some("PE"), Some(".p"))
    );
    assert_eq!(*d.wires(), conductors, "wires unchanged");
    assert_eq!(net_json(&mut c.h, s3), net_json(&mut c.h, p3), "still mated");
    assert_eq!(wire_number(&mut c.h, s3), number);
    assert_eq!(name(&mut c.h, s3), "-X01.S:PE");
    let _ = (w1, w2);
    let echo = c.h.s.log.iter().rev().take(3).cloned().collect::<Vec<_>>().join("\n");
    assert!(echo.contains("-X01:3 is now -X01:PE (both halves)."), "{echo}");
    // By terminal, from the plug side.
    step(&mut c.h, "pinlabel", json!({"connection_point": p3.hex(), "to": "GND"}));
    assert_eq!(c.h.doc().connection_points()[&s3].label.as_deref(), Some("GND"), "renames the socket side too");
    refused(
        &mut c.h,
        "pinlabel",
        json!({"device": x.hex(), "pin": "4", "to": "GND"}),
        &["-X01 already has a pin GND. Pick another name, or rename that pin first."],
    );
    refused(&mut c.h, "pinlabel", json!({"device": x.hex(), "pin": "4", "to": "P E"}), &["cannot contain spaces"]);
    refused(&mut c.h, "pinlabel", json!({"device": x.hex(), "pin": "99", "to": "Z"}), &[]);
    c.h.cmdline("u");
    c.h.cmdline("u");
    assert_eq!(c.h.doc().connection_points()[&s3].label.as_deref(), Some("3"), "u restores 3");
    assert_eq!(c.h.doc().connection_points()[&s4].label.as_deref(), Some("4"));
    // A lone half's pin: renamed on the one side it has.
    let y = conn_of(&c.h.run("connector", json!({"halves": "plug", "pins": 2, "layout": "row", "at": [250, 100]})).unwrap());
    step(&mut c.h, "pinlabel", json!({"device": y.hex(), "pin": "1", "to": "A"}));
    let labels: std::collections::BTreeSet<String> = side_labels(&c.h.doc(), y, ".p").into_iter().collect();
    assert_eq!(labels, ["2", "A"].iter().map(|x| x.to_string()).collect());
}

/// A list connector (`L,N,PE`) shares names on both halves and the names come back in
/// list order.
#[test]
fn pin_names_lists_and_letters() {
    let mut c = fixture_c(0x7044_0091);
    let x = conn_of(&step(&mut c.h, "connector", json!({"halves": "both", "pins": 3, "names": ["L", "N", "PE"], "layout": "row", "at": [100, 100]})));
    let d = c.h.doc();
    for l in ["L", "N", "PE"] {
        pin_json(&d, x, ".s", l);
        pin_json(&d, x, ".p", l);
    }
    let y = conn_of(&step(&mut c.h, "connector", json!({"halves": "socket", "pins": 4, "names": "letters", "layout": "row", "at": [250, 100]})));
    let labels: std::collections::BTreeSet<String> = side_labels(&c.h.doc(), y, ".s").into_iter().collect();
    assert_eq!(labels, ["A", "B", "C", "D"].iter().map(|x| x.to_string()).collect());
}

// ------------------------------------------------------------------------------- bulkheads

/// Bulkheads stay one piece: one point per pin (plain keys, no `.s`/`.p`), one BOM row,
/// no halves, no half tags; `Halves` is not asked; their pins are `-X03:3`.
#[test]
fn bulkheads_stay_one_piece() {
    let mut c = fixture_c(0x7044_00a0);
    for (i, fam) in ["rj45", "usba", "usbb"].iter().enumerate() {
        let v = step(&mut c.h, "connector", json!({"family": fam, "at": [60 + 80 * i, 100], "page": c.p101.hex()}));
        let b = conn_of(&v);
        let d = c.h.doc();
        let bt = tag(&d, b);
        assert!(d.connection_points_of(b).count() > 0, "{fam}");
        for (t, x) in d.connection_points_of(b) {
            assert!(!matches!(x.key.as_ref().map(ToString::to_string).as_deref(), Some(".s" | ".p")), "{fam}: no side keys");
            assert!(ecad_electrical::connectors::pin_name(&d, t).is_none(), "{fam}: a bulkhead pin has no half name");
            let n = ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&d, t);
            assert!(!n.contains(".S") && !n.contains(".P"), "{fam}: bulkhead pin {bt}:{n}");
        }
        c.h.run("partset", json!({"device": b.hex(), "manufacturer_part_no": format!("{fam}-BH")})).unwrap();
        assert_eq!(bom_rows(&mut c.h, &bt).len(), 1, "{fam}: one BOM row");
        // The bulkhead definition, unchanged: version 1, no bridges, still `Fixed`.
        let st = ecad_electrical::symbols::catalogue::by_key(fam).unwrap();
        let def = st.iso_definition().unwrap();
        assert!(def.bridges.is_empty(), "{fam}: no bridges");
        assert_eq!(def.origin.as_ref().map(|o| o.library_seq), Some(1), "{fam}: version unchanged");
    }
    // A bulkhead takes no second half.
    let b = conn_of(&c.h.run("connector", json!({"family": "rj45", "at": [300, 100]})).unwrap());
    refused(&mut c.h, "place", json!({"symbol": "plug4", "device": b.hex(), "at": [300, 200]}), &["is not a connector"]);
}

// ------------------------------------------------------------------------------- starters

/// The 24 mating half definitions are version 2 with the bridge; the three pin starters exist with
/// `.s`/`.p` keys, the grid and the bridges; `symbols::catalogue::embedded` matches the content
/// hash, so a project holding version 1 embeds version 2 beside it.
#[test]
fn starter_definitions_are_versioned() {
    let halves = [
        "socket2", "socket3", "socket4", "socket6", "socket8", "socket12", "plug2", "plug3", "plug4", "plug6", "plug8", "plug12", "dsub9s",
        "dsub15s", "dsub25s", "dsub9p", "dsub15p", "dsub25p", "m12s4", "m12s5", "m12s8", "m12p4", "m12p5", "m12p8",
    ];
    let mut ids = std::collections::BTreeSet::new();
    for k in halves {
        let st = ecad_electrical::symbols::catalogue::by_key(k).unwrap_or_else(|| panic!("{k}"));
        let d = st.iso_definition().unwrap();
        let o = d.origin.as_ref().unwrap();
        assert_eq!(o.library_seq, 2, "{k}");
        assert_eq!(d.bridges, vec![vec![".s".parse::<ecad_model::PointKey>().unwrap(), ".p".parse::<ecad_model::PointKey>().unwrap()]], "{k}");
        assert_eq!(o.content_hash, ecad_file::definition_hash(&ecad_model::Definition { origin: None, ..d.clone() }).unwrap(), "{k}: hash of v2");
        assert!(ids.insert(o.definition), "{k}: IDs unchanged and unique");
        // Definition keys stay 1…n (I7).
        let keys: Vec<String> = d.connection_points.iter().map(|t| t.key.to_string()).collect();
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        let n = keys.len();
        let want: Vec<String> = (1..=n).map(|i| i.to_string()).collect();
        assert_eq!(keys, want.iter().map(String::as_str).collect::<Vec<_>>(), "{k}");
    }
    for (k, keys) in [("pinpair", &[".s", ".p"][..]), ("pins", &[".s"][..]), ("pinp", &[".p"][..])] {
        let st = ecad_electrical::symbols::catalogue::by_key(k).unwrap_or_else(|| panic!("{k} starter"));
        assert_eq!(st.prefix(), "X", "{k}");
        let d = st.iso_definition().unwrap();
        let got: Vec<String> = d.connection_points.iter().map(|t| t.key.to_string()).collect();
        assert_eq!(got, keys, "{k}");
        assert_eq!(d.bridges, vec![vec![".s".parse::<ecad_model::PointKey>().unwrap(), ".p".parse::<ecad_model::PointKey>().unwrap()]], "{k}");
        for t in &d.connection_points {
            assert!((t.at.x / 5.0).fract().abs() < 1e-9 && (t.at.y / 5.0).fract().abs() < 1e-9, "{k}: point on the 5 mm grid");
        }
        assert!(ids.insert(d.origin.as_ref().unwrap().definition), "{k}: unique ID");
    }
    for alias in ["pin pair", "mated pin", "socket pin", "plug pin", "male pin", "female pin"] {
        assert!(!ecad_electrical::symbols::project::search(&ecad_model::Document::default(), alias).is_empty(), "search {alias:?}");
    }
}

/// Definition validation refuses a bridge naming a key that no placement writes (`.x`); a connector half definition bridging `.s`/`.p` is accepted.
#[test]
fn a_bridge_to_an_unknown_key_is_refused() {
    let mut h = H::new(0x7044_00b0);
    let mut bad = ecad_electrical::symbols::catalogue::by_key("socket4").unwrap().iso_definition().unwrap().clone();
    bad.origin = None;
    bad.name = "hand made".parse().unwrap();
    assert!(".x".parse::<ecad_model::PointKey>().is_err(), ".x is no key at all");
    bad.bridges = vec![vec![".in".parse::<ecad_model::PointKey>().unwrap(), "1".parse::<ecad_model::PointKey>().unwrap()]];
    let id = DefinitionId::from(0x7044_00b0_u128 << 64 | 1);
    let head = h.head();
    let r = h.cfg(|p| p.ledger.commit(Author::User, "hand-made", vec![Op::EmbedDefinition { id, definition: bad }]));
    assert!(r.is_err(), "a bridge to .in is refused");
    assert_eq!(h.head(), head);
    let mut ok = ecad_electrical::symbols::catalogue::by_key("plug4").unwrap().iso_definition().unwrap().clone();
    ok.name = "copy".parse().unwrap();
    let id2 = DefinitionId::from(0x7044_00b0_u128 << 64 | 2);
    h.cfg(|p| p.ledger.commit(Author::User, "copy", vec![Op::EmbedDefinition { id: id2, definition: ok }])).expect("a .s/.p bridge is accepted");
    // Every starter for a schematic still embeds and places.
    let page = h.first_page();
    h.activate(page);
    for (i, st) in ecad_electrical::symbols::catalogue::STARTERS.iter().filter(|s| s.goes_on_a_page()).enumerate() {
        let x = 20.0 + 30.0 * (i % 12) as f64;
        let y = 40.0 + 40.0 * (i / 12) as f64;
        let mut params = json!({"symbol": st.key, "at": [x, y]});
        if st.key.is_continuation() {
            params["name"] = json!("24V");
        }
        h.run_in_a_row("place", params).unwrap_or_else(|e| panic!("{}: {e}", st.key));
    }
    h.check();
}

// ------------------------------------------------------------------------------- hostile input

/// Hostile input never panics: 100 000 and 10 000 pins, a 10 000-name list, a 10 000-character name,
/// control characters, `half.x.*`, hostile `pins`, coordinates, IDs.
#[test]
fn hostile_input_never_panics() {
    let mut c = fixture_c(0x7044_00c0);
    let x = with_x01(&mut c);
    let line = json!([[90, 200], [130, 200]]);
    c.h.activate(c.p100);
    for pins_json in [json!(100_000), json!(10_000), json!(65), json!(0), json!(-1), json!(1e300), json!("4"), json!(null), json!(u64::MAX)] {
        survives(&mut c.h, "connector", json!({"pins": pins_json, "layout": "pins", "line": line}));
    }
    refused(&mut c.h, "connector", json!({"pins": 100_000, "layout": "pins", "line": line}), &[]);
    let many: Vec<String> = (0..10_000).map(|i| format!("P{i}")).collect();
    refused(&mut c.h, "connector", json!({"pins": 10_000, "names": many, "layout": "pins", "line": line}), &[]);
    let names_text = (0..10_000).map(|i| format!("N{i}")).collect::<Vec<_>>().join(",");
    survives(&mut c.h, "connector", json!({"pins": 4, "names": names_text, "layout": "pins", "line": line}));
    let long = "x".repeat(10_000);
    for bad in ["A\u{7}", "\u{0}", "B\r\n", "\u{202e}X", long.as_str()] {
        survives(&mut c.h, "connector", json!({"pins": 2, "names": [bad, "Z"], "layout": "pins", "line": line}));
        assert!(c.h.doc().connection_points().values().all(|t| t.label.as_deref() != Some(bad)), "{bad:?} is never a pin name");
        survives(&mut c.h, "pinlabel", json!({"device": x.hex(), "pin": "1", "to": bad}));
        survives(&mut c.h, "pinlabel", json!({"device": x.hex(), "pin": bad, "to": "Q"}));
    }
    refused(
        &mut c.h,
        "setprop",
        json!({"device": x.hex(), "key": "half.x.manufacturer", "value": "Acme"}),
        &["-X01 has no half \"x\". Use half.s.* or half.p.*."],
    );
    for k in ["half.x.manufacturer_part_no", "half.S.manufacturer", "half..manufacturer", "half.sp.location", "half.\u{0}.manufacturer"] {
        survives(&mut c.h, "setprop", json!({"device": x.hex(), "key": k, "value": "v"}));
        assert!(!c.h.doc().devices()[&x].properties.contains_key(k), "{k:?} is not written");
    }
    let nines = "9".repeat(10_000);
    for v in ["-1", "0", "65", "99999999999999999999", "NaN", "4.5", "", nines.as_str()] {
        survives(&mut c.h, "setprop", json!({"device": x.hex(), "key": "pins", "value": v}));
    }
    for (k, v) in [
        ("family", json!("hdmi")),
        ("halves", json!("three")),
        ("layout", json!("grid")),
        ("names", json!(42)),
        ("rotation", json!(45)),
        ("swap", json!("yes")),
    ] {
        let mut p = json!({"pins": 4, "layout": "row", "at": [100, 100]});
        p[k] = v;
        survives(&mut c.h, "connector", p);
    }
    for at in [json!([1e308, 1e308]), json!([-1e308, 0]), json!([0]), json!("here"), json!([[0, 0]])] {
        survives(&mut c.h, "connector", json!({"pins": 4, "layout": "row", "at": at}));
    }
    for l in [json!([[0, 0], [0, 0]]), json!([[1e308, 0], [-1e308, 0]]), json!([[0, 0]]), json!("x")] {
        survives(&mut c.h, "connector", json!({"pins": 4, "layout": "pins", "line": l}));
    }
    for dev in [json!("ffffffffffffffffffffffffffffffff"), json!("zz"), json!(""), json!(7), json!("-X99"), json!("-X01.Q")] {
        survives(&mut c.h, "connector", json!({"device": dev, "halves": "plug", "layout": "row", "at": [100, 100]}));
        survives(&mut c.h, "pinlabel", json!({"device": dev, "pin": "1", "to": "A"}));
    }
    survives(&mut c.h, "pinlabel", json!({"connection_point": "00", "to": "A"}));
    survives(&mut c.h, "pinlabel", json!({}));
    survives(&mut c.h, "connector", json!(null));
    survives(&mut c.h, "place", json!({"symbol": "pinpair", "device": x.hex(), "pin": "x".repeat(10_000), "at": [100, 100]}));
    read_everything(&mut c.h);
    c.h.check();
}

/// Hand-made files: a connector pin with a side key but no symbol, an unknown side key `.q`, a pin
/// with no label (an empty one cannot be built), and 2 000 pins on one side: every reader survives.
#[test]
fn hand_made_connectors_never_panic() {
    let mut c = fixture_c(0x7044_00c1);
    let x = with_x01(&mut c);
    let mut ops = Vec::new();
    for (i, (key, label)) in
        [(Some(".q"), Some("1")), (Some(".s"), None), (Some(".p"), Some("")), (Some("."), Some("2")), (None, Some("3"))].into_iter().enumerate()
    {
        ops.push(Op::AddConnectionPoint {
            id: ConnectionPointId::from(0x7044_00c1_u128 << 64 | i as u128),
            connection_point: ecad_model::ConnectionPoint {
                owner: x.into(),
                label: label.and_then(|l| l.parse().ok()),
                key: key.and_then(|k| k.parse().ok()),
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        });
    }
    for i in 0..2_000u128 {
        ops.push(Op::AddConnectionPoint {
            id: ConnectionPointId::from(0x7044_00c2_u128 << 64 | i),
            connection_point: ecad_model::ConnectionPoint {
                owner: x.into(),
                label: Some(format!("{}", 100 + i).parse().unwrap()),
                key: Some(".p".parse().unwrap()),
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        });
    }
    c.h.cfg(|p| p.ledger.commit(Author::User, "hand-made", ops)).unwrap();
    for (k, v) in [("pins", "99999999999999999999"), ("half.s.location", "\u{0}"), ("connector.side.socket", "P"), ("connector.half.separator", ":")]
    {
        let set = Op::SetProperty { object: ecad_model::ObjectRef::Device(x), key: k.into(), before: None, after: Some(v.into()) };
        let _ = c.h.cfg(|p| p.ledger.commit(Author::User, "hand-made", vec![set]));
    }
    let (mut h, _) = reload(c.h, "hostile", 0x7044_00c3);
    read_everything(&mut h);
    let d = h.doc();
    let _ = ecad_engine::devices::draw::hover_lines(
        &d,
        x,
        reps_on(&d, x, d.page_order()[1]).first().copied().unwrap_or_else(|| d.representations().keys().next().copied().unwrap()),
    );
    h.run("references", json!({"device": x.hex()})).unwrap();
    survives(&mut h, "pinlabel", json!({"device": x.hex(), "pin": "1", "to": "Z"}));
    survives(&mut h, "connector", json!({"device": x.hex(), "halves": "plug", "layout": "pins", "line": [[90, 200], [130, 200]]}));
}

// ------------------------------------------------------------------------------- save and reopen

/// Save, close, reopen at a path with spaces and `ä`: the model, BOM, wire list, names,
/// nets and references are unchanged; opening writes nothing.
#[test]
fn save_and_reopen_keep_everything() {
    let mut c = fixture_c(0x7044_00d0);
    let x1 = with_x01(&mut c);
    let (x2, _) = with_x02(&mut c);
    let d = c.h.doc();
    let (s3, p3) = (pin_json(&d, x1, ".s", "3"), pin_json(&d, x1, ".p", "3"));
    wire_out(&mut c.h, c.p101, x1, s3);
    wire_out(&mut c.h, c.p101, x1, p3);
    c.h.run("setprop", json!({"device": x1.hex(), "key": "half.s.manufacturer_part_no", "value": "SKT-4"})).unwrap();
    c.h.run("pinlabel", json!({"device": x2.hex(), "pin": "2", "to": "BN"})).unwrap();
    c.h.run("setdefault", json!({"key": "connector.side.plug", "level": "project", "value": "M"})).unwrap();
    let before = c.h.doc();
    let reads = |h: &mut H| (bom(h), wirelist(h), h.run("references", json!({"limit": 2000})).unwrap(), h.run("checks", json!({})).unwrap());
    let r_before = reads(&mut c.h);
    let names_before: Vec<String> =
        before.connection_points().keys().map(|t| ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&before, *t)).collect();
    let (mut h, _) = reload(c.h, "reopen", 0x7044_00d1);
    let head = h.head();
    let after = h.doc();
    assert_eq!(model_parts(&after), model_parts(&before), "model after reopen");
    assert_eq!(reads(&mut h), r_before, "reports after reopen");
    let names_after: Vec<String> =
        after.connection_points().keys().map(|t| ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&after, *t)).collect();
    assert_eq!(names_after, names_before);
    assert_eq!(h.doc().connectivity().net_of_connection_point(s3), h.doc().connectivity().net_of_connection_point(p3), "mated after reopen");
    assert_eq!(h.head(), head, "open writes nothing");
    read_everything(&mut h);
    h.check();
}

/// A file with version-1 halves keeps them as separate devices with
/// plain keys; a new half in that project embeds version 2 beside version 1; an old half cannot
/// be joined as a connector.
#[test]
fn old_version_1_halves_stay_separate() {
    let mut h = H::new(0x7044_00d2);
    let page = h.first_page();
    h.activate(page);
    // Version 1 of socket4 and plug4: no bridges, library_seq 1.
    let mut ops = Vec::new();
    let mut v1 = Vec::new();
    for (i, k) in ["socket4", "plug4"].iter().enumerate() {
        let mut d = ecad_electrical::symbols::catalogue::by_key(k).unwrap().iso_definition().unwrap().clone();
        d.bridges.clear();
        let o = d.origin.clone().unwrap();
        d.origin = None;
        let hash = ecad_file::definition_hash(&d).unwrap();
        d.origin = Some(ecad_model::Origin { library_seq: 1, content_hash: hash, ..o });
        let id = DefinitionId::from(0x7044_00d2_u128 << 64 | i as u128);
        ops.push(Op::EmbedDefinition { id, definition: d });
        v1.push(id);
    }
    h.cfg(|p| p.ledger.commit(Author::User, "034 file", ops)).unwrap();
    let (mut h, _) = reload(h, "v1", 0x7044_00d3);
    let page = h.doc().page_order()[0];
    h.activate(page);
    let old_s: DeviceId = id(&h.run("place", json!({"definition": v1[0].hex(), "at": [60, 100]})).unwrap(), "device");
    let old_p: DeviceId = id(&h.run("place", json!({"definition": v1[1].hex(), "at": [60, 60]})).unwrap(), "device");
    assert_ne!(old_s, old_p, "two devices, as 034");
    let d = h.doc();
    for c in [old_s, old_p] {
        assert!(
            d.connection_points_of(c).all(|(_, t)| !matches!(t.key.as_ref().map(ToString::to_string).as_deref(), Some(".s" | ".p"))),
            "plain keys on a version-1 half"
        );
    }
    // A new socket4 embeds version 2 beside version 1.
    let n = h.doc().definitions().len();
    let x: DeviceId = id(&h.run("place", json!({"symbol": "socket4", "at": [200, 100]})).unwrap(), "device");
    let d = h.doc();
    assert_eq!(d.definitions().len(), n + 1, "version 2 embedded beside version 1");
    let sid = ecad_electrical::symbols::catalogue::by_key("socket4").unwrap().iso_definition().unwrap().origin.as_ref().unwrap().definition;
    let seqs: std::collections::BTreeSet<u64> =
        d.definitions().values().filter_map(|x| x.origin.as_ref()).filter(|o| o.definition == sid).map(|o| o.library_seq).collect();
    assert_eq!(seqs, [1, 2].into_iter().collect(), "both versions");
    assert!(d.connection_points_of(x).all(|(_, t)| t.key.as_ref().map(ToString::to_string).as_deref() == Some(".s")), "the new half has side keys");
    assert_eq!(
        ecad_electrical::symbols::catalogue::embedded(&d, ecad_electrical::symbols::catalogue::by_key("socket4").unwrap()).map(|i| d.definitions()
            [&i]
            .origin
            .as_ref()
            .unwrap()
            .library_seq),
        Some(2)
    );
    // An old half is not a connector to join.
    refused(&mut h, "place", json!({"symbol": "plug4", "device": old_s.hex(), "at": [200, 60]}), &["is not a connector"]);
    let d2 = h.doc();
    assert!(
        d2.connection_points_of(old_s).all(|(_, t)| !matches!(t.key.as_ref().map(ToString::to_string).as_deref(), Some(".s" | ".p"))),
        "old halves unconverted"
    );
    read_everything(&mut h);
}

// ------------------------------------------------------------------------------- Place group

/// Writes off is in the MCP contract tests; programmatic calls never open a dialog: the JSON
/// form with only `at` uses the registry's answers.
#[test]
fn json_form_takes_the_registry_defaults() {
    let mut c = fixture_c(0x7044_00e0);
    let v = step(&mut c.h, "connector", json!({"at": [100, 100]}));
    let x = conn_of(&v);
    let d = c.h.doc();
    assert_eq!(side_labels(&d, x, ".s"), ["1", "2", "3", "4"], "registry: both, plain, 4, numbers, row");
    assert_eq!(side_labels(&d, x, ".p"), ["1", "2", "3", "4"]);
    assert!(c.h.s.running.is_none(), "no prompt left open");
}
