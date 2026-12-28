//! A gland type and what a cable's ends say about their glands are shown in the inspector's Readable view; the Raw view
//! is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::document::doc::cable::{EndGland, EndPlan};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::styles::cable::{CableVoltage, Shield};
use ecad_model::objects::styles::{CableType, GlandType, StyleBody};
use ecad_model::{Author, Cable, CableEnds, IdAllocator, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef};

use crate::common::*;

#[test]
fn a_gland_type_and_a_cables_ends_are_shown_raw_and_readable() {
    let dir = TempDir::new("glands");
    let mut l = history();
    let id = StyleRef::Own(0x91);
    let gland = GlandType {
        size: Some("M20".parse().unwrap()),
        diameter_from: Some(Mm(7.5)),
        diameter_to: Some(Mm(13.0)),
        for_shielded: Some(true),
        ..GlandType::default()
    };
    let style = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::Gland,
        id: id.clone(),
        before: None,
        after: Some(StyleRecord::new("Shield gland", StyleBody::Gland(gland))),
    };
    let ends = CableEnds {
        from: EndPlan { gland: EndGland::Type(id), shield_inside: true, ..EndPlan::default() },
        to: EndPlan { gland: EndGland::None, shield_earthed: Some(Shield::OverallAndPairs), ..EndPlan::default() },
    };
    let cable = Op::CreateCable { id: IdAllocator::seeded(0x91).fresh(), cable: Cable { ends: Box::new(ends), ..Cable::default() } };
    // The values typed for one cable: a record that says it is that cable's own.
    let own = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::Cable,
        id: StyleRef::Own(0x92),
        before: None,
        after: Some(StyleRecord::custom(StyleBody::Cable(CableType {
            rated_voltage: CableVoltage::parse("300/500 V"),
            sheath: Some("PVC".parse().unwrap()),
            approval: Some("VDE".parse().unwrap()),
            ..CableType::default()
        }))),
    };
    l.commit(Author::User, "glands", vec![style, cable, own]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "Shield gland",
        "\"kind\":\"custom\"",
        "\"diameter_from\":7.5",
        "\"diameter_to\":13",
        "\"for_shielded\":true",
        "\"shield_inside\":true",
        "\"gland\":\"none\"",
        "\"shield_earthed\":\"overall+pairs\"",
        "\"to_earth\":300",
        "\"sheath\":\"PVC\"",
        "\"approval\":\"VDE\"",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
