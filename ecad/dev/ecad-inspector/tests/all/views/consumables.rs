//! What a part line says of the BOM's Consumables and of the length it is sold in is shown in the inspector's Readable
//! view; the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::loose_part::{ItemUnit, LooseDescription, LoosePart, Qty};
use ecad_model::{Author, IdAllocator, Op};

use crate::common::*;

#[test]
fn a_consumable_and_its_stock_length_are_shown_raw_and_readable() {
    let dir = TempDir::new("consumables");
    let mut l = history();
    let mut rail = LoosePart::new(LooseDescription::new("DIN rail").unwrap(), Qty(1200));
    rail.part.unit = Some(ItemUnit::Metres);
    rail.part.consumable = Some(true);
    rail.part.stock_length = Some(Qty(2000));
    l.commit(Author::User, "rail", vec![Op::CreateLoosePart { id: IdAllocator::seeded(0x38).fresh(), part: rail }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["DIN rail", "\"consumable\":true", "\"stock_length\""] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
