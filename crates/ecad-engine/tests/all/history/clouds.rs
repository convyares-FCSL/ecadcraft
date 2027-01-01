//! Revision clouds: each names the revision it marks, and `cloudchanges` draws them round what changed since a release.
//! Every step runs with the harness's check that the page shows what the project holds.

use super::branches_and_versions::{TempDir, saved};
use crate::common::{H, id};

use ecad_canvas::doc::EntityKind;
use ecad_electrical::releases::clouds::clouds_on;
use ecad_engine::project::Mapped;
use ecad_model::{DeviceId, Item, ItemId, ItemKind, PageId, Primitive, Pt, RevisionRow, WireId};
use serde_json::json;

/// A saved project with three coils, 100 mm apart.
fn coils(tag: &str, seed: u64) -> (TempDir, H, PageId, [DeviceId; 3]) {
    let dir = TempDir::new(tag);
    let (mut h, _) = saved(&dir, seed);
    let page = h.first_page();
    let coils = [100.0, 200.0, 300.0].map(|x| id::<DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [x, 200]})).unwrap(), "device"));
    (dir, h, page, coils)
}

fn issue(h: &mut H, description: &str) {
    h.run("revision", json!({"description": description})).unwrap();
    h.run("issuerevision", json!({"drawn": "CV"})).unwrap();
}

/// The clouds the project holds on `page`, each with the row it marks.
fn held(h: &mut H, page: PageId) -> Vec<(ItemId, RevisionRow)> {
    clouds_on(&h.doc(), page).map(|(id, _, row)| (id, row)).collect()
}

/// Where the triangles on `page` stand, by their lower corners.
fn feet(h: &mut H, page: PageId) -> Vec<(f64, f64)> {
    let found = h.p(|p| ecad_electrical::releases::clouds::triangles(p.ledger.document(), page, true, 2.5));
    found.iter().map(|t| ((t.corners[0].x + t.corners[1].x) / 2.0, t.corners[0].y)).collect()
}

/// The clouds the page shows, and the revs in their triangles.
fn shown(h: &mut H, page: PageId) -> (usize, Vec<String>) {
    let clouds: Vec<ItemId> = held(h, page).into_iter().map(|(id, _)| id).collect();
    let parts = h.p(|p| ecad_engine::pages::generated::parts_as_of(p.ledger.document(), page, None, p.as_of()));
    let i = h.page_index(page).unwrap();
    let drawing = h.s.docs[i].doc.clone();
    let (mut drawn, mut revs) = (0, Vec::new());
    for e in drawing.model.iter() {
        match (h.mapped(page, e.handle), &e.kind) {
            (Some(Mapped::Item(i)), _) if clouds.contains(&i) => drawn += 1,
            (Some(Mapped::Frame(n)), EntityKind::Text(t)) if parts[n as usize].cloud.is_some() => revs.push(t.value.clone()),
            _ => {}
        }
    }
    revs.sort();
    (drawn, revs)
}

fn cloud(h: &mut H, at: (f64, f64)) {
    h.run("revcloud", json!({"p1": [at.0, at.1], "p2": [at.0 + 30.0, at.1 + 20.0], "arcLength": 5})).unwrap();
}

fn move_by(h: &mut H, page: PageId, d: DeviceId, delta: [f64; 2]) {
    let handles = h.rep_handles(page, d);
    h.run("move", json!({"handles": handles, "delta": delta})).unwrap();
}

#[test]
fn a_cloud_names_the_next_revision_moves_copies_and_goes_as_one() {
    let (_dir, mut h, page, _) = coils("cloud-hand", 0x000a_0001);
    issue(&mut h, "First issue");
    cloud(&mut h, (100.0, 100.0));
    assert_eq!(shown(&mut h, page), (1, vec!["2".to_string()]));
    let (item, row) = held(&mut h, page)[0];
    assert_eq!(row, RevisionRow(2));
    // The pending revision given another rev renames its cloud.
    h.run("revision", json!({"description": "Second issue", "rev": "5"})).unwrap();
    assert_eq!(shown(&mut h, page).1, ["5"]);
    let handle = h.handle_of(page, item).hex();
    h.run("move", json!({"handles": [handle], "delta": [20, 0]})).unwrap();
    h.run("copy", json!({"handles": [handle], "delta": [0, 60]})).unwrap();
    assert_eq!(shown(&mut h, page), (2, vec!["5".to_string(); 2]));
    h.run("erase", json!({"handles": [handle]})).unwrap();
    assert_eq!(shown(&mut h, page).0, 1);
    assert_eq!(h.doc().aids().len(), 1, "an erased cloud leaves nothing");
    for _ in 0..3 {
        h.run("u", json!({})).unwrap();
    }
    assert_eq!(held(&mut h, page), [(item, RevisionRow(2))]);
}

#[test]
fn the_triangle_stands_on_the_outline_and_a_mirrored_cloud_keeps_its_revision() {
    let (_dir, mut h, page, _) = coils("cloud-shape", 0x000a_0005);
    // An L: its top edge ends at x 40, far from the right side at x 150.
    let points = json!([[20, 20], [150, 20], [150, 40], [40, 40], [40, 120], [20, 120]]);
    h.run("revcloud", json!({"points": points, "arcLength": 5})).unwrap();
    let at = feet(&mut h, page)[0];
    assert!((at.0 - 40.0).abs() < 1e-6 && at.1 > 120.0 && at.1 < 125.0, "{at:?}");
    let cloud = held(&mut h, page)[0].0;
    let handle = h.handle_of(page, cloud).hex();
    h.run("mirror", json!({"handles": [handle], "p1": [200, 0], "p2": [200, 10], "erase": true})).unwrap();
    assert_eq!(shown(&mut h, page), (1, vec!["1".to_string()]));
}

#[test]
fn clouds_go_round_what_changed_near_ones_joined_in_one_step() {
    let (_dir, mut h, page, coils) = coils("cloud-changes", 0x000a_0002);
    assert!(h.run("cloudchanges", json!({})).unwrap_err().contains("No revision has been issued yet."));
    issue(&mut h, "First issue");
    // Two coils drawn beside each other share a cloud; the one moved far from them has its own.
    move_by(&mut h, page, coils[2], [0.0, -10.0]);
    for x in [100.0, 110.0] {
        h.run("place", json!({"symbol": "coil", "at": [x, 100]})).unwrap();
    }
    let r = h.run("cloudchanges", json!({})).unwrap();
    assert_eq!((r["from"].as_str(), r["clouds"].as_u64(), r["pages"].as_u64()), (Some("1"), Some(2), Some(1)));
    assert_eq!(shown(&mut h, page), (2, vec!["2".to_string(); 2]));
    // Clouds are no change themselves, and what has one gets no other.
    assert_eq!(h.run("cloudchanges", json!({})).unwrap()["clouds"], 0);
    // A change in the empty corner of a cloud's box is outside it.
    let points = json!([[20, 20], [150, 20], [150, 40], [40, 40], [40, 120], [20, 120]]);
    h.run("revcloud", json!({"points": points, "arcLength": 5})).unwrap();
    h.run("place", json!({"symbol": "coil", "at": [70, 70]})).unwrap();
    assert_eq!(h.run("cloudchanges", json!({})).unwrap()["clouds"], 1);
    for _ in 0..3 {
        h.run("u", json!({})).unwrap();
    }
    h.run("u", json!({})).unwrap();
    assert_eq!(shown(&mut h, page).0, 0, "one step takes them all away");
}

/// The size of the arcs is for the next clouds: those on the page stay, and what has one gets no other.
#[test]
fn the_arcs_of_the_next_clouds_are_as_long_as_the_setting_says() {
    let (_dir, mut h, page, _) = coils("cloud-arcs", 0x000a_0005);
    issue(&mut h, "First issue");
    // The number of arcs of each cloud.
    let arcs = |h: &mut H| -> Vec<usize> {
        let of = |i: &Item| if let ItemKind::Primitive(Primitive::Polyline { vertices, .. }) = &i.kind { vertices.len() } else { 0 };
        clouds_on(&h.doc(), page).map(|(_, i, _)| of(i)).collect()
    };
    let mut drawn = Vec::new();
    for size in ["5", "2.5", "6.5"] {
        h.run("setdefault", json!({"key": "revisions.cloud_arc", "value": size})).unwrap();
        assert_eq!(h.run("cloudchanges", json!({})).unwrap()["clouds"], 0, "{size}");
        h.run("place", json!({"symbol": "coil", "at": [200, 100]})).unwrap();
        assert_eq!(h.run("cloudchanges", json!({})).unwrap()["clouds"], 1, "{size}");
        drawn.push(arcs(&mut h)[0]);
        h.run("u", json!({})).unwrap();
        h.run("u", json!({})).unwrap();
    }
    let [built_in, small, large] = drawn[..] else { panic!("{drawn:?}") };
    assert_eq!(small, 2 * built_in);
    assert!(large < built_in, "{drawn:?}");
    // With a cloud of another size there, the change it marks is not clouded again.
    h.run("setdefault", json!({"key": "revisions.cloud_arc", "value": "5"})).unwrap();
    h.run("place", json!({"symbol": "coil", "at": [200, 100]})).unwrap();
    h.run("cloudchanges", json!({})).unwrap();
    let (was, feet_were) = (arcs(&mut h), feet(&mut h, page));
    for size in ["2.5", "6.5"] {
        h.run("setdefault", json!({"key": "revisions.cloud_arc", "value": size})).unwrap();
        assert_eq!(h.run("cloudchanges", json!({})).unwrap()["clouds"], 0, "{size}");
    }
    assert_eq!((arcs(&mut h), feet(&mut h, page)), (was, feet_were), "a cloud drawn already and its triangle stay as they are");
}

/// The boxes round the clouds on `page`.
fn boxes(h: &mut H, page: PageId) -> Vec<(Pt, Pt)> {
    let points = |i: &Item| if let ItemKind::Primitive(Primitive::Polyline { vertices, .. }) = &i.kind { vertices.clone() } else { vec![] };
    clouds_on(&h.doc(), page).map(|(_, i, _)| ecad_electrical::locations::bounds(&points(i))).collect()
}

fn inside((lo, hi): (Pt, Pt), p: Pt) -> bool {
    (lo.x..=hi.x).contains(&p.x) && (lo.y..=hi.y).contains(&p.y)
}

#[test]
fn a_wire_is_clouded_at_its_ends_and_one_renumbered_round_its_number() {
    let (_dir, mut h, page, coils) = coils("cloud-wire", 0x000a_0006);
    issue(&mut h, "First issue");
    // Between coils 200 mm apart, clear of the one between them: a cloud at each end and nothing along the line.
    let upper = |h: &mut H, d: DeviceId| {
        let doc = h.doc();
        let points = doc.connection_points().iter().filter(|(_, p)| p.device() == Some(d)).map(|(id, _)| *id).collect::<Vec<_>>();
        points.into_iter().map(|p| h.connection_point_pos(page, p)).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
    };
    let (a, b) = (upper(&mut h, coils[0]), upper(&mut h, coils[2]));
    let points = json!([[a.x, a.y], [a.x, a.y + 50.0], [b.x, b.y + 50.0], [b.x, b.y]]);
    h.run("wire", json!({"points": points})).unwrap();
    let w: WireId = *h.doc().wires().keys().next().expect("a wire");
    h.run("cloudchanges", json!({})).unwrap();
    let round = boxes(&mut h, page);
    assert_eq!(round.len(), 2, "{round:?}");
    assert!(round.iter().all(|(lo, hi)| hi.x - lo.x < 30.0 && hi.y - lo.y < 30.0), "{round:?}");
    assert!([a, b].iter().all(|p| round.iter().any(|r| inside(*r, *p))), "{round:?}");
    // Its number: one cloud, round the text.
    issue(&mut h, "The wire");
    h.run("wirenumber", json!({"wire": w.hex(), "value": "77"})).unwrap();
    h.run("cloudchanges", json!({})).unwrap();
    let label = ecad_engine::wires::draw::labels_on_page(&h.doc(), page).into_iter().find(|l| l.conductor == w).unwrap();
    let last = boxes(&mut h, page).into_iter().filter(|r| !round.contains(r)).collect::<Vec<_>>();
    assert!(matches!(last.as_slice(), [r] if inside(*r, label.at) && r.1.x - r.0.x < 60.0), "{last:?} round {label:?}");
}

#[test]
fn clouds_of_older_revisions_are_hidden_by_a_setting_and_kept() {
    let (_dir, mut h, page, coils) = coils("cloud-setting", 0x000a_0003);
    cloud(&mut h, (100.0, 100.0));
    issue(&mut h, "First issue");
    h.run("setdefault", json!({"key": "print.current_clouds", "level": "project", "value": "yes"})).unwrap();
    issue(&mut h, "Second issue");
    // As issued, the page shows the clouds of the revision just issued: none of the first.
    assert_eq!(shown(&mut h, page), (0, vec![]));
    move_by(&mut h, page, coils[0], [0.0, 10.0]);
    cloud(&mut h, (200.0, 100.0));
    assert_eq!(shown(&mut h, page), (1, vec!["3".to_string()]));
    assert_eq!(held(&mut h, page).len(), 2);
    h.run("setdefault", json!({"key": "print.current_clouds", "level": "project", "value": "no"})).unwrap();
    assert_eq!(shown(&mut h, page), (2, vec!["1".to_string(), "3".to_string()]));
}

#[test]
fn the_first_change_after_an_issue_marks_the_rev_box_at_once() {
    let (_dir, mut h, page, coils) = coils("cloud-star", 0x000a_0004);
    issue(&mut h, "First issue");
    move_by(&mut h, page, coils[0], [0.0, 10.0]);
    let i = h.page_index(page).unwrap();
    assert!(h.s.docs[i].doc.model.iter().any(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == "1*")));
}
