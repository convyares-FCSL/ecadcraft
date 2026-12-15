//! A polyline's arc segments (a revision cloud) come back the same from a record, a straight polyline's record
//! has no `bulges`, and a hostile bulge is a read error.

use crate::common::style;
use ecad_model::*;

const PAGE: PageId = PageId(0x51);
const LAYER: LayerId = LayerId(0x52);

fn cloud() -> Primitive {
    let vertices = vec![Pt::new(0.0, 0.0), Pt::new(10.0, 0.0), Pt::new(10.0, 6.0), Pt::new(0.0, 6.0)];
    Primitive::Polyline { vertices, closed: true, bulges: Bulges::from_values([0.52, 0.52, -0.3, 0.52]) }
}

fn record(prim: Primitive) -> (Op, serde_json::Value) {
    use ecad_file::records::Op as Rec;
    let op = Op::AddItem { id: ItemId(0x53), item: Item { page: PAGE, style: style(LAYER), kind: ItemKind::Primitive(prim) } };
    let v = serde_json::to_value(Rec::from(&op)).unwrap();
    (op, v)
}

/// Whether the record reads: it decodes, and the project it makes keeps the document's rules.
fn reads(v: &serde_json::Value) -> bool {
    use ecad_file::records::Op as Rec;
    let Some(op) = serde_json::from_value::<Rec>(v.clone()).ok().and_then(|r| Op::try_from(r).ok()) else { return false };
    let mut doc = Document::default();
    let setup = [
        Op::AddPage { id: PAGE, page: Page::titled("Cloud").unwrap(), index: 0 },
        Op::AddLayer { id: LAYER, layer: Layer { name: "0".parse().unwrap() } },
    ];
    for s in setup {
        s.apply(&mut doc).expect("the page and layer");
    }
    op.apply(&mut doc).is_ok() && doc.check().is_ok()
}

#[test]
fn a_clouds_arcs_come_back_from_its_record() {
    use ecad_file::records::Op as Rec;
    let (op, v) = record(cloud());
    assert!(reads(&v), "{v}");
    let back: Op = Rec::try_into(serde_json::from_value::<Rec>(v.clone()).unwrap()).unwrap();
    assert_eq!(back, op);
}

#[test]
fn a_straight_polylines_record_has_no_bulges() {
    let straight = Primitive::Polyline { vertices: vec![Pt::new(0.0, 0.0), Pt::new(5.0, 5.0)], closed: false, bulges: Bulges::STRAIGHT };
    let (_, v) = record(straight);
    assert!(!v.to_string().contains("bulges"), "{v}");
}

#[test]
fn a_hostile_bulge_is_a_read_error() {
    let (_, v) = record(cloud());
    let mutate = |b: serde_json::Value| {
        let mut x = v.clone();
        let poly = &mut x["AddItem"]["item"]["kind"]["primitive"];
        assert!(poly["bulges"].is_object(), "the bulges in the record: {v}");
        poly["bulges"] = b;
        x
    };
    let hostile = [
        // Zero (a straight segment is left out), not a number, and a segment past the closing one.
        mutate(serde_json::json!({"0": 0.0})),
        mutate(serde_json::json!({"0": "wide"})),
        mutate(serde_json::json!({"4": 0.5})),
        mutate(serde_json::json!({"-1": 0.5})),
    ];
    for h in &hostile {
        assert!(!reads(h), "read: {h}");
    }
    // An open polyline's last vertex starts no segment.
    let open = Primitive::Polyline { vertices: vec![Pt::new(0.0, 0.0), Pt::new(5.0, 0.0)], closed: false, bulges: Bulges::from_values([0.4]) };
    let (_, mut v) = record(open);
    assert!(reads(&v), "{v}");
    v["AddItem"]["item"]["kind"]["primitive"]["bulges"] = serde_json::json!({"1": 0.4});
    assert!(!reads(&v), "a bulge after an open polyline's end: {v}");
}
