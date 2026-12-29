//! What a part line says of where the BOM lists it, and of the lengths and packs it is sold in, is shown in the inspector's Readable
//! view; the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::loose_part::{ItemUnit, LoosePart, Qty};
use ecad_model::objects::parts::PartDescription;
use ecad_model::{Author, IdAllocator, Op};

use crate::common::*;

#[test]
fn a_consumable_its_stock_length_and_its_packs_are_shown_raw_and_readable() {
    let dir = TempDir::new("consumables");
    let mut l = history();
    let mut rail = LoosePart::new(PartDescription::new("DIN rail").unwrap(), Qty(1200));
    rail.part.unit = Some(ItemUnit::Metres);
    rail.part.on_bom = Some(ecad_model::objects::parts::OnBom::Consumables);
    rail.part.pack_size = ecad_model::objects::bom::PackSizes::parse("1, 20").unwrap();
    rail.part.stock_length = Some(Qty(2000));
    // With it, a premade cable, and a wire type that is on the BOM, sold in reels, and names its ferrule.
    let premade = ecad_model::objects::styles::cable::Supplied::Premade;
    let cable = ecad_model::Cable { supplied: Some(premade), ..Default::default() };
    let mut sizes = ecad_model::objects::styles::wire_sizes::WireSizes::default();
    sizes
        .put(ecad_model::objects::styles::wire_sizes::SizeLine {
            ferrule: Some(ecad_model::objects::parts::PartLine {
                description: Some(PartDescription::new("Ferrule, blue").unwrap()),
                ..Default::default()
            }),
            ..ecad_model::objects::styles::wire_sizes::SizeLine::new(ecad_model::objects::wire::WireSize::parse("0.75").unwrap())
        })
        .unwrap();
    let reels = ecad_model::objects::styles::wire::WireType {
        pack_size: ecad_model::objects::bom::PackSizes::parse("25, 100").unwrap(),
        on_bom: Some(true),
        sizes,
        ..Default::default()
    };
    let mut ids = IdAllocator::seeded(0x38);
    let ops = vec![
        Op::CreateLoosePart { id: ids.fresh(), part: rail },
        Op::CreateCable { id: ids.fresh(), cable },
        Op::SetStyle {
            layer: ecad_model::objects::styles::StyleLayer::Project,
            catalogue: ecad_model::objects::styles::StyleCatalogue::Wire,
            id: ecad_model::objects::styles::StyleRef::Own(0x1abe1),
            before: None,
            after: Some(ecad_model::objects::styles::StyleRecord::new("Reels", ecad_model::objects::styles::StyleBody::Wire(reels))),
        },
    ];
    l.commit(Author::User, "rail", ops).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "DIN rail",
        "\"on_bom\":\"consumables\"",
        "\"stock_length\"",
        "\"pack_size\":[1,20]",
        "\"supplied\":\"premade\"",
        "\"pack_size\":[25,100]",
        "\"on_bom\":true",
        "\"ferrule\":{\"description\":\"Ferrule, blue\"}",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
