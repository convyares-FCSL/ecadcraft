//! What an accessory is, a built-in kind, a name of one's own and a type on the list, and the contacts it brings are shown in the inspector's Readable view; the Raw
//! view is the stored bytes.

use std::num::NonZeroU8;
use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::devices::{ContactEntry, ContactPoles, ContactSet, PoleKind};
use ecad_model::objects::parts::{Accessory, PartLine, PartRef, PartType};
use ecad_model::objects::styles::StyleBody;
use ecad_model::{Author, Device, IdAllocator, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef};

use crate::common::*;

#[test]
fn an_accessorys_type_is_shown_raw_and_readable() {
    let dir = TempDir::new("part-types");
    let mut l = history();
    let accessory = |part_number: &str, part_type: Option<PartType>| Accessory {
        part_type,
        ..Accessory::of(PartLine::one(PartRef { company: None, part_number: Some(part_number.parse().unwrap()) }))
    };
    let mut with_contacts = accessory("AB-1", Some(PartType::ContactBlock));
    with_contacts.line.contacts =
        ContactSet::new(vec![ContactEntry { poles: ContactPoles::Count(NonZeroU8::MIN), kind: PoleKind::Nc, power: false }]);
    let accessories = vec![
        with_contacts,
        accessory("BR-1", Some(PartType::named("Brake").unwrap())),
        accessory("LB-1", Some(PartType::Listed(StyleRef::Own(0x93)))),
        accessory("XX-1", None),
    ];
    let device = Op::CreateDevice { id: IdAllocator::seeded(0x93).fresh(), device: Device { accessories, ..Device::default() } };
    let listed = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::PartType,
        id: StyleRef::Own(0x93),
        before: None,
        after: Some(StyleRecord::new("Listed brake", StyleBody::empty(StyleCatalogue::PartType))),
    };
    l.commit(Author::User, "part types", vec![device, listed]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "\"type\":\"contact_block\"",
        "\"type\":{\"custom\":\"Brake\"}",
        "\"type\":{\"listed\":\"#00000000000000000000000000000093\"}",
        "Listed brake",
        "\"parttype\"",
        "\"contacts\":[",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let device = readable["ok"]["decoded"]["record"]["ops"][0]["device"].to_string();
    assert_eq!(device.matches("\"type\":").count(), 3, "a blank type is not stored: {device}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
